//! The keyed dispatch: WarpEvent's Dispatch on the UI thread in admitted frames runs on a word keyed by
//! (tick, the listener's portable key, its ordinal in the tick, its class) in 'split' mode, and the caller's
//! word comes back after, also when X4's dispatch unwinds (then the gate stops at its next check).
use x4::c::{Opaque, Word};
use x4::data::{component, thread_state, warp_event, warp_record};
use x4::guard::{self, Flow};
use x4::{Address, Ordering, gate, lockstep, tls};

use super::c_api;
use super::ordinal_count::ordinal;
use super::passage_note;
use super::poster_note::take_poster;
use super::state::STATE;
use super::types::{
    DISPATCH, DOMAIN, DispatchFn, KEY_NONE, KEY_SAVED, PHASE_ADMITTED, RING, ROW_WARP, SPLIT, UNKNOWN_DRAWS,
    WarpRow,
};
use super::watch_note::{self, Watched};
use crate::perf::sector_owner;

/// One more of a UI-thread counter (C's plain `++`).
fn bump(counter: &x4::Cell<u64>) {
    counter.set(counter.get().wrapping_add(1));
}

/// X4's WarpEvent::Dispatch, or the test's.
pub fn original() -> DispatchFn {
    match STATE.original_override.get() {
        Some(test) => test,
        None => x4::image::address(DISPATCH).as_c_fn::<DispatchFn>().expect("warp_rng: WarpEvent::Dispatch"),
    }
}

/// One dispatch; `rng` is the calling thread's word (None when unreadable), `block` its X4 thread block (C's
/// wr_run).
pub fn run(
    original: DispatchFn,
    rng: Option<Word<u64>>,
    block: Address,
    event: Opaque,
    listener: Opaque,
    arg: Opaque,
    time: f64,
) {
    STATE.calls.fetch_add(1, Ordering::SeqCst);
    let poster = take_poster(event.value());
    let Some(rng) = rng.filter(|_| {
        STATE.active.load(Ordering::SeqCst) != 0
            && gate::active()
            && gate::boot_phase() == PHASE_ADMITTED
            && gate::tick() != 0
    }) else {
        bump(&STATE.outside);
        original(event, listener, arg, time);
        return;
    };
    if !gate::on_frame_thread() {
        bump(&STATE.foreign);
        original(event, listener, arg, time);
        return;
    }
    if poster.event != 0 {
        bump(&STATE.attributed);
    }
    bump(&STATE.admitted);
    passage_note::comes(event, listener, &poster, false);
    let event_at = Address::new(event.value());
    let mut key = 0;
    let mut klass = KEY_NONE;
    if let Some(runtime) = Address::new(listener.value()).offset(component::RUNTIME_ID.offset).read::<u64>()
        && runtime != 0
    {
        key = c_api::world_identity_key(runtime, &mut klass);
    }
    let mut space = 0;
    let mut target = 0;
    if !event.is_null()
        && let Some(id) = event_at.offset(warp_event::TARGET_SPACE).read::<u64>()
        && id != 0
    {
        target = id;
        let mut space_klass = KEY_NONE;
        space = c_api::world_identity_key(target, &mut space_klass);
    }
    let mut record = Address::NULL;
    let mut flag = 0u8;
    let mut direction = Address::NULL;
    if !event.is_null()
        && let Some(at) = event_at.offset(warp_event::PLACEMENT).read::<Address>()
        && !at.is_null()
    {
        record = at;
        flag = at.read::<u8>().unwrap_or(0);
        direction = at.offset(warp_record::proposed::DIRECTION).read::<Address>().unwrap_or(Address::NULL);
    }
    let warp_ordinal = if key != 0 { ordinal(key) } else { 0 };
    if key == 0 {
        bump(&STATE.unmapped);
    } else if warp_ordinal == 0 {
        bump(&STATE.full);
    }
    let split = STATE.mode.get() == SPLIT && key != 0 && warp_ordinal != 0;
    let natural = rng.get();
    let mut seed = natural;
    let tick = gate::tick();
    if split {
        seed = lockstep::seed(DOMAIN, tick, key, u64::from(warp_ordinal), 0, u64::from(klass));
        rng.set(seed);
        bump(&STATE.keyed);
    }
    if key != 0 && klass == KEY_SAVED && c_api::st_key_watched(key) {
        watch_note::note(&Watched {
            event: event.value(),
            record,
            key,
            space,
            target,
            ordinal: warp_ordinal,
            klass,
            listener,
            time,
        });
    }
    guard::finally_flow(
        || {
            original(event, listener, arg, time);
            Flow::Done(())
        },
        |abnormal| {
            let exit = rng.get();
            if split {
                rng.set(natural);
            }
            let draws = c_api::actor_all_steps(seed, exit);
            if draws == UNKNOWN_DRAWS {
                bump(&STATE.unknown);
            } else if draws != 0 {
                bump(&STATE.drew);
                STATE.draws.set(STATE.draws.get().wrapping_add(u64::from(draws)));
            }
            let now = if block.is_null() {
                0
            } else {
                block.offset(thread_state::GAME_TIME).read::<u64>().unwrap_or(0)
            };
            let row = WarpRow {
                tick: gate::tick(),
                key,
                space,
                natural,
                word: seed,
                ordinal: warp_ordinal,
                draws,
                klass: klass as u8,
                flag,
                direction: u8::from(!direction.is_null()),
                keyed: u8::from(split),
                time: time.to_bits(),
                now,
                zone: target,
                posted: poster.tick,
                site: poster.site,
                thread: poster.thread,
                kind: ROW_WARP,
                ..WarpRow::ZERO
            };
            let index = STATE.rows.fetch_add(1, Ordering::SeqCst) as u64;
            STATE.ring.set_at((index % RING as u64) as usize, row);
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
        },
    );
}

/// WarpEvent's Dispatch slot: X4's dispatch through the scope, on this thread's word (C's wr_dispatch; the
/// thread block is read here, before the scope).
pub fn dispatch(event: Opaque, listener: Opaque, arg: Opaque, time: f64) {
    if sector_owner::leave::hold(Address::new(event.value()), Address::new(listener.value()), time) {
        let poster = take_poster(event.value()); // X4 frees the event now; its note would name another one
        passage_note::comes(event, listener, &poster, true);
        return;
    }
    let block = tls::x4_block();
    let rng = if block.is_null() { None } else { Word::<u64>::at(block.offset(thread_state::RNG_STATE)) };
    run(original(), rng, block, event, listener, arg, time);
}

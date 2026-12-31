//! The delivery scope: X4's delivery of one due event runs with the thread's word set to the event's key.
use x4::c::{Opaque, Word};
use x4::data::update_trade_offers_event;
use x4::{Address, Cell, Ordering, gate, guard, os};

use super::c_api;
use super::identity_find::{Identity, identity_find};
use super::rows_log::row_log;
use super::state::STATE;
use super::steps_count::steps_count;
use super::types::{DOMAIN, Mode, UNKNOWN_DRAWS};
use crate::perf::sector_owner::{late, local, wreck_ends};

/// X4's delivery of one event (DeliverEvent's call, through event_order's loop).
pub type Deliver = extern "C" fn(Opaque, Opaque, f64);

/// The word a delivery's handler draws from (C's event_rng_seed).
pub fn seed_compute(tick: u64, key: u64, key_class: u32, event_type: u32, due: u64) -> u64 {
    c_api::lockstep_seed(DOMAIN, tick, key, u64::from(event_type), due, u64::from(key_class))
}

/// One due event, delivered by X4 inside its keyed scope (C's event_rng_deliver).
/// Rides event_order's delivery: the MoveWorker in admitted frames, the loading thread at boot.
pub fn deliver(native: Deliver, source: Opaque, event: Opaque, due: f64) {
    let run = || native(source, event, due);
    if STATE.armed.load(Ordering::SeqCst) == 0 || source.is_null() {
        return run();
    }
    if !gate::active() || gate::boot_phase() != 3 {
        return boot_deliver(source, event, due, run);
    }
    if os::thread_id() != gate::frame_thread() {
        STATE.foreign.fetch_add(1, Ordering::SeqCst);
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        return run();
    }
    let Some(word) = c_api::word() else {
        STATE.failures.fetch_add(1, Ordering::SeqCst);
        STATE.stage.set(x4::CText::of(c"word"));
        return run();
    };
    let Some(found) = identity_find(source, event) else {
        // Not readable here: the native call reads it next; leave it native and count it.
        STATE.counts.unreadable.bump();
        return run();
    };
    frame_deliver(word, found, due.to_bits(), || {
        // Whose event it is (perf/sector_owner), as C's event_rng_deliver says it.
        let outer = local::event(source.value());
        let before = late::begins(event.value(), due);
        let run = || {
            // The end of a wreck in a sector with an owner goes by that one's word.
            let [source, event] = [source, event].map(|own| Address::new(own.value()));
            if !wreck_ends::waits(source, event, due) {
                run();
            }
        };
        guard::finally(run, || {
            late::over(before);
            local::event(outer);
        });
    });
}

/// A delivery before the frames (boot, loading): keyed at tick 0 in 'key' mode, the word put back after.
fn boot_deliver(source: Opaque, event: Opaque, due: f64, run: impl FnOnce()) {
    let word = if gate::active() && gate::boot_mode() != 0 && STATE.mode.get() == Mode::KEY {
        c_api::word()
    } else {
        None
    };
    STATE.counts.boot.bump();
    let Some(word) = word else {
        return run();
    };
    let Some(found) = identity_find(source, event) else {
        return run();
    };
    let entry = word.get();
    STATE.counts.boot_keyed.bump();
    guard::finally(
        || {
            word.set(seed_compute(0, found.key, found.key_class, found.event_type, due.to_bits()));
            run();
        },
        || word.set(entry),
    );
}

/// A delivery in an admitted frame on the MoveWorker: keyed (or observed), run, its draws counted and logged.
fn frame_deliver(word: Word<u64>, found: Identity, due: u64, run: impl FnOnce()) {
    let counts = &STATE.counts;
    counts.calls.bump();
    if found.key_class == c_api::world_key_none() {
        counts.local.bump();
    }
    let keyed = STATE.mode.get() == Mode::KEY;
    let entry = word.get();
    let start = if keyed {
        seed_compute(gate::tick(), found.key, found.key_class, found.event_type, due)
    } else {
        entry
    };
    if keyed {
        word.set(start);
        counts.keyed.bump();
    }
    let last = scope_run(word, start, entry, keyed, run);
    let draws = steps_count(start, last);
    draws_count(found, due, draws);
    if draws != 0 || window_holds() {
        row_log(found, due, entry, draws, keyed);
    }
}

/// Run the delivery one scope deeper; afterwards (also when X4 throws) put the caller's word back and count an
/// unwound scope as a failure. Answers the word the delivery left.
fn scope_run(word: Word<u64>, start: u64, entry: u64, keyed: bool, run: impl FnOnce()) -> u64 {
    STATE.depth.bump();
    if STATE.depth.get() > STATE.max_depth.get() {
        STATE.max_depth.set(STATE.depth.get());
    }
    // C's own flag (not AbnormalTermination): set only when the delivery returned.
    let finished = Cell::new(false);
    let last = Cell::new(start);
    guard::finally(
        || {
            run();
            finished.set(true);
        },
        || {
            STATE.depth.drop_one();
            last.set(word.get());
            if keyed {
                word.set(entry);
            }
            if !finished.get() {
                STATE.unwound.fetch_add(1, Ordering::SeqCst);
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
        },
    );
    last.get()
}

/// Count one delivery's draws: the order-free identity sums, the drawn and unknown counts, the trade-offer ones.
fn draws_count(found: Identity, due: u64, draws: u32) {
    let counts = &STATE.counts;
    let id = c_api::lockstep_mix(found.key ^ (u64::from(found.key_class) << 62))
        ^ c_api::lockstep_mix((u64::from(found.event_type) << 32) ^ due);
    counts.keyset.set(counts.keyset.get().wrapping_add(id));
    counts.drawset.set(counts.drawset.get().wrapping_add(c_api::lockstep_mix(id ^ u64::from(draws))));
    if draws == UNKNOWN_DRAWS {
        counts.unknown.bump();
    } else if draws != 0 {
        counts.drawn.bump();
        counts.draws.set(counts.draws.get().wrapping_add(u64::from(draws)));
    }
    if found.event_type == update_trade_offers_event::global::VTABLE.rva {
        counts.trade.bump();
        if draws != 0 {
            counts.trade_drawn.bump();
            if draws != UNKNOWN_DRAWS {
                counts.trade_draws.set(counts.trade_draws.get().wrapping_add(u64::from(draws)));
            }
        }
    }
}

/// The row window is on and holds this tick (every delivery of those ticks is a row; the tick read as C reads it).
fn window_holds() -> bool {
    STATE.window_to.get() != 0
        && gate::tick() >= STATE.window_from.get()
        && gate::tick() <= STATE.window_to.get()
}

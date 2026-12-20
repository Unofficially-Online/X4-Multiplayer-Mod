//! The hook in slot 7 of the active radar unit: every apply of a gated pass drawn from a keyed word (a fixture
//! actor's by tick, actor and call; any other unit's by tick and portable ID), the thread's word put back after
//! (C's gravidar_unit, gravidar_actor, gravidar_execute, gravidar_key_unit).
use x4::c::{Opaque, Word};
use x4::data::{active_gravidar_unit, component, gravidar_unit, thread_state};
use x4::guard::{self, Flow};
use x4::sync::X4Lock;
use x4::{Address, Ordering, gate, os, tls};

use super::c_api;
use super::contacts_read::{contact_span, snapshot_contacts};
use super::passes_apply::failure_count;
use super::state::STATE;
use super::types::{ACTOR_CAPACITY, FIXTURE_DOMAIN, SampleCells, UNIT_DOMAIN, UnitFn, world_key};
use super::watch_log::{watch_record, watched};

/// X4's own apply of a scan entry to an active unit.
fn x4_apply() -> UnitFn {
    active_gravidar_unit::proposed::function::APPLY_SCAN_ENTRY.as_c_fn::<UnitFn>()
}

/// An X4 pointer argument as an address.
fn address(value: Opaque) -> Address {
    Address::new(value.value())
}

/// The fixture actor (1-based) whose ship owns runtime ID `id`; 0 none. A slot whose component no longer
/// carries its ID is a failure (C's gravidar_actor).
fn actor_of_id(id: u64) -> u32 {
    if id == 0 {
        return 0;
    }
    for i in 0..ACTOR_CAPACITY as u32 {
        if id != c_api::actor_id(i) {
            continue;
        }
        let object = c_api::actor_component(i);
        if object.is_null() {
            continue;
        }
        let actual = object.offset(component::RUNTIME_ID.offset).read::<u64>();
        if actual != Some(id) {
            failure_count();
            return 0;
        }
        return i + 1;
    }
    0
}

/// X4's apply of fixture actor `actor`'s unit on a word keyed by tick, actor and call (when seeded), the words
/// around it in `sample`; the thread's word put back after, also when X4 throws (C's gravidar_execute).
pub fn execute(
    original: UnitFn,
    sample: &SampleCells,
    actor: u32,
    rng: Word<u64>,
    unit: Opaque,
    queue: Opaque,
    result: Opaque,
) {
    let saved = rng.get();
    let restore_rng = STATE.seeded.get() != 0;
    guard::finally_flow(
        || {
            if restore_rng {
                rng.set(c_api::actor_seed(FIXTURE_DOMAIN, gate::tick(), actor, 0, sample.calls.get(), 0));
            }
            sample.rng_before.set(rng.get());
            original(unit, queue, result);
            sample.rng_after.set(rng.get());
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            if restore_rng {
                rng.set(saved);
            }
            if abnormal {
                failure_count();
            }
            os::set_last_error(error);
        },
    );
}

/// The unit's portable key: its saved ID, its created ID (portable keys on) or 0; `klass` gets the kind
/// (C's gravidar_unit_key).
pub fn unit_key(runtime: u64, klass: &mut u32) -> u64 {
    c_api::world_identity_key(runtime, klass)
}

/// A gated pass's unit apply on a word keyed by tick and portable ID using a pre-read owner runtime ID.
fn key_unit_with(original: UnitFn, unit: Opaque, queue: Opaque, result: Opaque, runtime: Option<u64>) {
    let keys = &STATE.keys;
    let mut klass = world_key::NONE;
    let slots = tls::slot_array();
    let saved = match runtime {
        Some(runtime) => unit_key(runtime, &mut klass),
        None => 0,
    };
    let block =
        if runtime.is_none() || saved == 0 || slots.is_null() { 0 } else { slots.load_plain::<usize>() };
    if block == 0 {
        let prev = keys.unkeyed.load(Ordering::Relaxed);
        keys.unkeyed.store(prev.wrapping_add(1), Ordering::Relaxed);
        original(unit, queue, result);
        vision_stamp(address(unit), runtime.unwrap_or(0)); // a company's radar sees on both paths
        return;
    }
    if klass == world_key::CREATED {
        let prev = keys.created.load(Ordering::Relaxed);
        keys.created.store(prev.wrapping_add(1), Ordering::Relaxed);
    }
    let rng_at = Address::new(block).offset(thread_state::RNG_STATE);
    let prior = rng_at.load_plain::<u64>();
    let thread_rng = STATE.thread.rng.get();
    if thread_rng.is_null() {
        STATE.thread.rng.set(rng_at);
    } else if thread_rng != rng_at {
        keys.failures.fetch_add(1, Ordering::SeqCst);
    }
    // A watched saved unit: its sets before the call (read-only, under the unit's own lock).
    let watch = klass == world_key::SAVED
        && STATE.watch.count.load(Ordering::Relaxed) != 0
        && watched(saved)
        && STATE.watch.busy.swap(1, Ordering::SeqCst) == 0;
    let mut watch_ok =
        watch && snapshot_contacts(&STATE.watch.scratch, address(unit), address(result), false);
    guard::finally_flow(
        || {
            rng_at.store_plain::<u64>(c_api::lockstep_seed(UNIT_DOMAIN, gate::tick(), saved, 0, 0, 0));
            original(unit, queue, result);
            let prev = keys.keyed.load(Ordering::Relaxed);
            keys.keyed.store(prev.wrapping_add(1), Ordering::Relaxed);
            Flow::Done(())
        },
        |abnormal| {
            rng_at.store_plain::<u64>(prior);
            if abnormal {
                keys.failures.fetch_add(1, Ordering::SeqCst);
            }
            if watch && abnormal {
                STATE.watch.failures.fetch_add(1, Ordering::SeqCst);
                STATE.watch.busy.swap(0, Ordering::SeqCst);
            }
        },
    );
    // has_scanned contact changes for the post rows (gravidar_posts).
    c_api::post_note(unit, result, saved, klass);
    vision_stamp(address(unit), runtime.unwrap_or(0));
    if watch {
        watch_ok = watch_ok && snapshot_contacts(&STATE.watch.scratch, address(unit), address(result), true);
        watch_record(saved, watch_ok);
        STATE.watch.busy.swap(0, Ordering::SeqCst);
    }
}

/// A gated pass's unit apply on a word keyed by tick and portable ID (none: natural stream): a watched unit's
/// sets recorded, post rows noted, contacts stamped for faction present (C's gravidar_key_unit).
pub fn key_unit(original: UnitFn, unit: Opaque, queue: Opaque, result: Opaque) {
    let runtime = address(unit).offset(gravidar_unit::OWNER_ID).read::<u64>();
    key_unit_with(original, unit, queue, result, runtime);
}

/// The unit's contacts after its apply (both primary `CONTACTS` and optional `SECOND_CONTACTS`), read in place
/// under its lock, told to faction present as what `observer` (runtime ID; 0: none) sees; read-only (C's
/// gravidar_vision_stamp).
fn vision_stamp(unit: Address, observer: u64) {
    if observer == 0 {
        return;
    }
    X4Lock::at(unit.offset(gravidar_unit::LOCK)).plain(|| {
        if let Some((first, count)) = contact_span(unit.offset(active_gravidar_unit::CONTACTS)) {
            c_api::vision_stamp(observer, first, count);
        }
        if let Some(secondary) = unit.offset(active_gravidar_unit::SECOND_CONTACTS).read::<usize>()
            && secondary != 0
            && let Some((first, count)) = contact_span(Address::new(secondary))
        {
            c_api::vision_stamp(observer, first, count);
        }
    });
}

/// X4's call of slot 7 (the hook; C's gravidar_unit): the shadow copy, the registry, then a fixture
/// actor's apply sampled and keyed, other gated applies keyed, the rest X4's own.
pub fn unit_apply(unit: Opaque, queue: Opaque, result: Opaque) {
    // 'shadow': the unit's state copied before the pass writes it (gravidar_shadow).
    c_api::shadow_cow(unit);
    let original = x4_apply();
    let in_frame = STATE.in_frame.load(Ordering::Relaxed) != 0;
    let runtime = if in_frame { address(unit).offset(gravidar_unit::OWNER_ID).read::<u64>() } else { None };
    let actor = match runtime {
        Some(id) => actor_of_id(id),
        None => 0,
    };
    if actor == 0 {
        if in_frame
            && STATE.thread.key_all.load(Ordering::Relaxed) != 0
            && gate::active()
            && gate::boot_phase() == 3
        {
            key_unit_with(original, unit, queue, result, runtime);
        } else {
            original(unit, queue, result);
        }
        return;
    }
    let slot = actor as usize - 1;
    if STATE.initial.get() != 0 && STATE.initialized.at(slot).value() != unit.value() {
        failure_count();
        original(unit, queue, result);
        return;
    }
    let sample = &STATE.samples[slot];
    if sample.tick.get() != gate::tick() {
        sample.tick.set(gate::tick());
        sample.calls.set(0);
    }
    sample.calls.bump();
    STATE.calls.bump();
    if !sample_before(sample, address(unit), address(result)) {
        failure_count();
        original(unit, queue, result);
        return;
    }
    let block = Address::new(tls::slot_array().load_plain::<usize>());
    let rng = Word::<u64>::at(block.offset(thread_state::RNG_STATE)).expect("gravidar_unit: thread word");
    execute(original, sample, actor, rng, unit, queue, result);
    let times = address(unit).offset(active_gravidar_unit::LAST_SCAN_TIME);
    if !sample.after.with_mut(|after| times.read_slice(after))
        || !snapshot_contacts(sample, address(unit), address(result), true)
    {
        failure_count();
    }
}

/// A fixture actor's sample before the apply: the thread's clock and word, the unit's scan times and the
/// contact sets; false when the thread has no X4 block or a read fails (the C's condition in gravidar_unit).
fn sample_before(sample: &SampleCells, unit: Address, result: Address) -> bool {
    let slots = tls::slot_array();
    if slots.is_null() {
        return false;
    }
    let block = Address::new(slots.load_plain::<usize>());
    if block.is_null() {
        return false;
    }
    let Some(time) = block.offset(thread_state::GAME_TIME).read::<u64>() else {
        return false;
    };
    sample.time.set(time);
    let Some(rng) = block.offset(thread_state::RNG_STATE).read::<u64>() else {
        return false;
    };
    sample.rng_before.set(rng);
    let times = unit.offset(active_gravidar_unit::LAST_SCAN_TIME);
    sample.before.with_mut(|before| times.read_slice(before))
        && snapshot_contacts(sample, unit, result, false)
}

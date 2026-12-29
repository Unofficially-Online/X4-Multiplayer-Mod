//! The hook X4 calls through the entry's jump: a fixture ship's or dock's record runs X4's update on a keyed
//! word, a new holder made due; every other record runs X4's update as it came (C's shape_move,
//! shape_execute).
use x4::c::{Opaque, Word};
use x4::data::{component, destructible, physics_body_record, physics_shape_holder, thread_state};
use x4::guard::{self, Flow};
use x4::{Address, Ordering, gate, os, tls};

use super::c_api;
use super::lifetimes_observe::{holder_id, holder_seen, lifetime_observe};
use super::roles_resolve::extra_role;
use super::state::{STATE, failure_count, sample};
use super::types::*;

/// X4's update through the slot's copied head (C's `(shape_fn)(thunk + 384)`).
fn original_update() -> ShapeFn {
    SHAPE_SLOT.original::<ShapeFn>().expect("shape thunk slot 384")
}

/// An admitted frame on the UI thread (C's `stats.active && boot_phase == 3 && GetCurrentThreadId() ==
/// ui_thread`).
fn in_frame() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::on_frame_thread()
}

/// The object's two body records (C's object + 0x260, + 0x268); None when unreadable.
fn body_records(object: Address) -> Option<(Address, Address)> {
    let main = object.offset(destructible::PHYSICS_RECORDS).read::<Address>()?;
    let second = object.offset(destructible::PHYSICS_RECORDS + 8).read::<Address>()?;
    Some((main, second))
}

/// Record 0 or 1 of the pair, when `record` is one of them.
fn record_number(record: Address, (main, second): (Address, Address)) -> Option<u32> {
    if record == main {
        Some(0)
    } else if record == second {
        Some(1)
    } else {
        None
    }
}

/// The fixture ship whose body record `record` is: (actor, which); the slot must still hold `object` with its
/// runtime ID. Unreadable records end the search; a slot whose records are others lets it go on (C's loop).
fn ship_find(object: Address, record: Address) -> Option<(u32, u32)> {
    for i in 0..ACTOR_CAPACITY as u32 {
        if object != c_api::actor_component(i)
            || object.is_null()
            || object.offset(component::RUNTIME_ID.offset).read::<u64>() != Some(c_api::actor_id(i))
        {
            continue;
        }
        let records = body_records(object)?;
        if let Some(which) = record_number(record, records) {
            return Some((i + 1, which));
        }
    }
    None
}

/// The docking fixture's dock whose record `record` is: its two body records, else an extra role; a dock
/// whose ID or records are unreadable, or a record without a role, counts a failure.
fn dock_find(object: Address, record: Address) -> Option<(u32, u32)> {
    for i in 0..DOCKS {
        if object.is_null() || object != STATE.dock_objects.at(i) {
            continue;
        }
        let actor = FIRST_DOCK_ACTOR + i as u32;
        let id = object.offset(component::RUNTIME_ID.offset).read::<u64>();
        let records = if id == Some(STATE.dock_ids.at(i)) { body_records(object) } else { None };
        let Some(records) = records else {
            failure_count();
            return None;
        };
        if let Some(which) = record_number(record, records) {
            return Some((actor, which));
        }
        let role = extra_role(i as u32, record);
        if role.is_none() {
            failure_count();
        }
        return role.map(|which| (actor, which));
    }
    None
}

/// The objects whose records may be keyed (the fixture's ships, its docks with them) into `out`; their number.
pub(crate) fn keyed_objects(out: &mut [usize]) -> usize {
    let docks = if STATE.docking.get() != 0 { DOCKS } else { 0 };
    let objects = (0..ACTOR_CAPACITY as u32)
        .map(c_api::actor_component)
        .chain((0..docks).map(|i| STATE.dock_objects.at(i)))
        .filter(|object| !object.is_null());
    let mut count = 0;
    for (entry, object) in out.iter_mut().zip(objects) {
        *entry = object.value();
        count += 1;
    }
    count
}

/// Which keyed record `record` is: (actor, which), None for any other (C's search in shape_move).
fn record_find(record: Address) -> Option<(u32, u32)> {
    if !in_frame() {
        return None;
    }
    let object = record.offset(physics_body_record::proposed::OWNER.offset).read::<Address>()?;
    if let Some(found) = ship_find(object, record) {
        return Some(found);
    }
    if STATE.docking.get() != 0 { dock_find(object, record) } else { None }
}

/// The hook (C's shape_move): the registry sees the record's owner first; a keyed record's call is counted,
/// run keyed (no thread word, time or holder: a failure), every other one is X4's own update.
pub fn move_apply(record: Opaque, flag: u8) {
    let at = Address::new(record.value());
    let original = original_update();
    let Some((actor, which)) = record_find(at) else {
        original(record, flag);
        return;
    };
    let s = sample(actor, which);
    if s.tick.get() != gate::tick() {
        s.tick.set(gate::tick());
        s.calls.set(0);
    }
    s.calls.bump();
    s.total_calls.bump();
    STATE.calls.bump();
    s.flag.set(u32::from(flag));
    let block = tls::x4_block();
    let rng = if block.is_null() { None } else { Word::<u64>::at(tls::random_word_address()) };
    let time = block.offset(thread_state::GAME_TIME).read::<f64>().filter(|_| rng.is_some());
    let holder = at.offset(physics_body_record::proposed::SHAPE_HOLDER).read::<Address>();
    let (Some(time), Some(holder)) = (time.filter(|t| t.is_finite()), holder) else {
        failure_count();
        original(record, flag);
        return;
    };
    s.time.set(time.to_bits());
    let lifetime = lifetime_observe(actor, which, at, holder);
    execute(original, s, actor, which, rng, record, holder, time, flag);
    if let Some(i) = lifetime {
        let mut row = STATE.lifetimes.at(i);
        row.initialized = s.initialized.get();
        STATE.lifetimes.set_at(i, row);
    }
}

/// Before X4's update: a new holder (address and ID) made due now with the first refresh on, the role
/// remembered, a dock's refresh forced under the full cadence; false when the holder's ID is unreadable.
fn holder_prepare(s: &SampleCells, actor: u32, which: u32, holder: Address, time: f64) -> bool {
    let Some(id) = holder_id(holder) else {
        return false;
    };
    let due = holder.offset(physics_shape_holder::proposed::DUE);
    s.due_before.set(due.load_plain::<u64>());
    let initial = STATE.initial.get() != 0;
    if initial && !holder_seen(actor, holder, id) {
        due.store_plain::<f64>(time - c_api::step_dt());
        s.initialized.set(1);
        STATE.inits.bump();
        s.init_total.bump();
        s.last_init.set(gate::tick());
    }
    // Every role is remembered: replacing another role of a shared holder does not make it new.
    if initial {
        STATE.initialized.set_at2(actor as usize - 1, which as usize, HolderKey { holder, id });
    }
    // X4's intervals also depend on view distance and bounds; the docks' full cadence drops them.
    if STATE.dock_full.get() != 0 && c_api::actor_is_dock(actor) {
        due.store_plain::<f64>(time - c_api::step_dt());
        s.forced.set(1);
        STATE.forced_refreshes.bump();
    }
    true
}

/// X4's update of record `which` of `actor` with the keyed word and the holder made due; the caller's word
/// comes back even when X4's update unwinds (C's shape_execute).
#[allow(clippy::too_many_arguments)]
pub fn execute(
    original: ShapeFn,
    s: &SampleCells,
    actor: u32,
    which: u32,
    rng: Option<Word<u64>>,
    record: Opaque,
    holder: Address,
    time: f64,
    flag: u8,
) {
    let saved = rng.map_or(0, Word::get);
    s.initialized.set(0);
    s.forced.set(0);
    s.due_before.set(0);
    s.due_after.set(0);
    s.native_due_after.set(0);
    if !holder.is_null() && !holder_prepare(s, actor, which, holder, time) {
        failure_count();
        original(record, flag);
        return;
    }
    let restore_rng = STATE.seeded.get() != 0 && rng.is_some();
    guard::finally_flow(
        || {
            if restore_rng && let Some(word) = rng {
                word.set(c_api::actor_seed(DOMAIN, gate::tick(), actor, which, s.calls.get()));
            }
            s.rng_before.set(rng.map_or(0, Word::get));
            original(record, flag);
            s.rng_after.set(rng.map_or(0, Word::get));
            Flow::Done(())
        },
        |abnormal| {
            let error = os::last_error();
            if restore_rng && let Some(word) = rng {
                word.set(saved);
            }
            if abnormal {
                STATE.failures.fetch_add(1, Ordering::SeqCst);
            }
            os::set_last_error(error);
        },
    );
    if !holder.is_null() {
        let due = holder.offset(physics_shape_holder::proposed::DUE);
        s.native_due_after.set(due.load_plain::<u64>());
        if s.forced.get() != 0 {
            due.store_plain::<f64>(time);
        }
        s.due_after.set(due.load_plain::<u64>());
    }
}

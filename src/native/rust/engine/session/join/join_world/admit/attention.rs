//! Restore attention levels and due times. A native change also rebuilds per-level state where requested.
//! C owns the replaceable calls, event filter, admission counters and the high-level sample.
use x4::c::{CVar, c_int};
use x4::{Address, Row, image};

use super::super::c_api::{self as c, Tables};
use super::super::poses_restore::live_attention;
use super::super::records::AttnRecord;
use super::super::status_write::ATTN_IDS;
use super::super::x4_needs::{
    ATTENTION, ATTENTION_DUE, ATTN_OWN, ATTN_VIEW, ATTN_VIEW_PARENT, ATTN_VIEW_STRIDE, COMPONENT_ID,
    WATCH_PARENT,
};
use super::{ROWS, WORLD_ROWS};

/// First level included in the high-level sample.
pub const HIGH: u32 = 7;
/// First level at which a change can require the native handler.
pub const VISIBLE: u32 = 6;
/// Crossing this level requires running the handler from the loaded level.
pub const NEAR: u32 = 9;
/// The session's per-level state agreed with the level it needed.
pub const SETTLED: u32 = 2;
/// The record contains an object's attention timer.
pub const DUE: u32 = 1;
/// Failure bit from world_class_flags.
const UNKNOWN: u32 = 1 << 31;
/// Object class bit from world_class_flags.
const OBJECT: u32 = 4;

/// Add to a shared counter with C's unsigned arithmetic.
fn count(counter: &CVar<u64>, n: u64) {
    counter.set(counter.get().wrapping_add(n));
}

/// Count a high-level correction and remember the first few in admission order.
pub fn note(portable: u64, from: u32, to: u32) {
    if from < HIGH && to < HIGH {
        return;
    }
    count(&c::attn_high, 1);
    let i = c::attn_high_n.get();
    if i < ATTN_IDS {
        c::attn_high_id_c(i, portable);
        c::attn_high_was_c(i, from);
        c::attn_high_now_c(i, to);
        c::attn_high_n.set(i + 1);
    }
}

/// Ask for the current state first, then the needed state, comparing the full bytes.
pub fn settled(object: Address, level: u32) -> bool {
    c::attn_flag_c(object, level, 0) == c::attn_flag_c(object, level, 1)
}

/// A state-only repair requires a settled session and must leave level one unchanged.
fn repair_state(object: Address, level: u32, flags: u32) -> bool {
    count(&c::attn_states_apart, 1);
    if flags & SETTLED == 0 {
        count(&c::attn_states_unsettled, 1);
        return false;
    }
    if level == 1 {
        let own = c::reader().read::<u8>(object.offset(ATTN_OWN));
        if own.is_none() || (own != Some(0) && c::attn_compute_c(object) != 1) {
            count(&c::attn_states_computed, 1);
            return false;
        }
    }
    true
}

/// The native handler to run after the direct level write, with C's result codes.
#[derive(Clone, Copy)]
enum Change {
    /// Rebuild state after a visible level change.
    Visible = 1,
    /// Repair per-level state alone.
    State = 2,
    /// Descend from the near level.
    Leave = 3,
    /// Enter the near level.
    Arrive = 4,
}

/// The crossing of level nine in a direction whose switch is on. X4 computes its own answer for level one.
fn crossing(was: u32, level: u32) -> Option<Change> {
    if c::attn_set_on.get() == 0 {
        return None;
    }
    if c::attn_arrive_on.get() != 0 && was < NEAR && level >= NEAR {
        return Some(Change::Arrive);
    }
    (c::attn_leave_on.get() != 0 && was >= NEAR && level < NEAR && level != 1).then_some(Change::Leave)
}

/// Select the handler. Across level nine the state bytes alone cannot distinguish the two levels.
fn change(object: Address, was: u32, level: u32, flags: u32) -> Option<Change> {
    if c::attn_set_on.get() == 0 {
        return None;
    }
    if let Some(change) = crossing(was, level) {
        return Some(change);
    }
    let visible = was != level && level != 1 && (was >= VISIBLE || level >= VISIBLE);
    if (!visible && c::attn_states_on.get() == 0) || settled(object, level) {
        return None;
    }
    if visible { Some(Change::Visible) } else { repair_state(object, level, flags).then_some(Change::State) }
}

/// Run the selected handler with event posting intercepted and its allocations on the load list.
pub fn reconcile(object: Address, was: u32, level: u32, flags: u32) -> c_int {
    let Some(action) = change(object, was, level, flags) else {
        return 0;
    };
    if c::attn_post_c() == 0 {
        if c::attn_post_swap(1) == 0 {
            count(&c::attn_set_refused, 1);
            return 0;
        }
        c::attn_post_set_c(1);
    }
    let at = object.offset(ATTENTION);
    let before = c::join_allocs_c();
    let crossing = matches!(action, Change::Leave | Change::Arrive);
    if crossing {
        at.store_plain(was);
    }
    c::admit_load_c(1);
    c::set_attention_c(object, level);
    c::admit_load_c(0);
    let allocated = c::join_allocs_c().wrapping_sub(before);
    let (loaded, drift, calls) = match action {
        Change::Visible => {
            count(&c::attn_set_loaded, allocated);
            count(&c::attn_set_calls, 1);
            return action as c_int;
        }
        Change::State => (&c::attn_states_loaded, &c::attn_states_drift, &c::attn_states_calls),
        Change::Leave => (&c::attn_leave_loaded, &c::attn_leave_drift, &c::attn_leave_calls),
        Change::Arrive => (&c::attn_arrive_loaded, &c::attn_arrive_drift, &c::attn_arrive_calls),
    };
    count(loaded, allocated);
    // A failed read forces a rewrite only when the call started from the loaded level.
    if c::reader().read::<u32>(at).map_or(crossing, |now| now != level) {
        at.store_plain(level);
        count(drift, 1);
    }
    count(calls, 1);
    action as c_int
}

/// Publish the direct correction to both view banks.
pub fn publish(object: Address, level: u32) {
    for bank in 0..2 {
        object.offset(ATTN_VIEW + bank * ATTN_VIEW_STRIDE).store_plain(level);
    }
}

/// Set both banks' levels right where a load left one unlike the object, and count a bank's parent that is not its own
/// (a change of the parent may be waiting to be published).
fn banks(object: Address, level: u32) {
    let parent = c::reader().read::<usize>(object.offset(WATCH_PARENT));
    let (mut level_apart, mut parent_apart) = (false, false);
    for bank in 0..2 {
        let at = bank * ATTN_VIEW_STRIDE;
        level_apart |=
            c::reader().read::<u32>(object.offset(ATTN_VIEW + at)).is_some_and(|copy| copy != level);
        let above = c::reader().read::<usize>(object.offset(ATTN_VIEW_PARENT + at));
        parent_apart |= parent.is_some() && above.is_some() && above != parent;
    }
    count(&c::attn_view_parents, u64::from(parent_apart));
    if level_apart {
        publish(object, level);
        count(&c::attn_view_levels, 1);
    }
}

/// Read the loaded level and optional due time only after the class and record agree.
fn loaded(object: Address, classes: u32, flags: u32) -> Option<(u32, u64)> {
    if classes & UNKNOWN != 0 || (classes & OBJECT != 0) != (flags & DUE != 0) {
        return None;
    }
    let level = c::reader().read::<u32>(object.offset(ATTENTION))?;
    let due = if classes & OBJECT != 0 { c::reader().read::<u64>(object.offset(ATTENTION_DUE))? } else { 0 };
    Some((level, due))
}

/// Add one of the missing or incompatible object diagnostics within the shared row limits.
fn issue(rows: &mut u32, write: impl FnOnce(&mut Row<'_>)) {
    if *rows < WORLD_ROWS && c::nrows_c() < ROWS {
        *rows += 1;
        write(&mut c::admission_row());
        c::add_row_c();
    }
}

/// Sample level and state changes independently, reserving the row before formatting.
fn sample(rows: &mut u32, prefix: &str, a: AttnRecord, was: u32, vt: usize) {
    if *rows < WORLD_ROWS && c::nrows_c() < ROWS {
        *rows += 1;
        c::next_attn_row()
            .append_text(prefix)
            .append_hex64(a.portable)
            .append_text(" level=")
            .append_uint(was)
            .append_text("/")
            .append_uint(a.level)
            .append_text(" vtable=")
            .append_hex_u64(image::rva900_of(Address::new(vt)) as u64);
    }
}

/// Find the first session record with the created key, including the first of any duplicates.
fn created_attention(records: &[AttnRecord], created: u64) -> Option<&AttnRecord> {
    let index = records.partition_point(|a| a.portable < created);
    records.get(index).filter(|a| a.portable == created)
}

/// A rejoining slot first has a player and computer at T+1. A missing record leaves the object alone.
pub fn rebuilt(runtime: u64, created: u64, session: Tables) -> c_int {
    if c::pk_attn_on_c() == 0 || created == 0 || c::pk_attn_based_c() == 0 {
        return 1;
    }
    let record = created_attention(session.attn(), created);
    let object = c::object(runtime);
    let Some(a) = record.filter(|_| !object.is_null()) else {
        c::count_pk_attn_c(2);
        return 1;
    };
    let Some(level) = c::reader().read::<u32>(object.offset(ATTENTION)) else {
        c::count_pk_attn_c(2);
        return 1;
    };
    if a.flags & DUE != 0 {
        let timer = object.offset(ATTENTION_DUE);
        if c::reader().read::<u64>(timer).is_some_and(|due| due != a.due) {
            timer.store_plain(a.due);
        }
    }
    if level == a.level {
        c::count_pk_attn_c(1);
    } else {
        object.offset(ATTENTION).store_plain(a.level);
        publish(object, a.level);
        c::count_pk_attn_c(0);
    }
    1
}

/// Exact lower bound for session identities, including missing and repeated keys.
#[test]
fn rebuilt_attention_requires_an_exact_created_key() {
    let first = AttnRecord { portable: 8, due: 77, level: 11, flags: DUE };
    let rows = [first, AttnRecord { level: 1, ..first }, AttnRecord { portable: 10, ..first }];
    assert_eq!(created_attention(&rows, 8).unwrap().level, 11);
    assert_eq!(created_attention(&rows, 10).unwrap().due, 77);
    for key in [0, 9, u64::MAX] {
        assert!(created_attention(&rows, key).is_none());
    }
    assert!(created_attention(&[], 8).is_none());
}

/// Most parents of one object that cross level nine with it.
const PARENTS: usize = 16;
/// Most parents looked at.
const DEPTH: usize = 64;

/// A parent that crosses level nine: the object, its portable key and the session's level.
type Parent = (Address, u64, u32);

/// One step up from `at`: the parent above it, and `at` itself when it crosses level nine.
fn parent(session: Tables, at: Address) -> Option<(Address, Option<Parent>)> {
    let runtime = c::reader().read::<u64>(at.offset(COMPONENT_ID))?;
    let was = c::reader().read::<u32>(at.offset(ATTENTION))?;
    let next = Address::new(c::reader().read::<usize>(at.offset(WATCH_PARENT))?);
    let crosses = c::keyed(runtime).and_then(|key| {
        let level = live_attention(session, key);
        (level != u32::MAX && crossing(was, level).is_some()).then_some((at, key, level))
    });
    Some((next, crosses))
}

/// Change the parents that cross level nine too before the object, the highest first: X4 writes a ship's level
/// and only then runs its parts' handlers, and what a part adds to the ship's second collision shape depends on
/// the ship's level. Returns how many were changed.
fn parents_first(session: Tables, object: Address) -> usize {
    let mut found = [(Address::NULL, 0, 0); PARENTS];
    let (mut n, mut done) = (0, 0);
    let mut at = c::reader().read::<usize>(object.offset(WATCH_PARENT)).map_or(Address::NULL, Address::new);
    for _ in 0..DEPTH {
        if at.is_null() || n >= PARENTS {
            break;
        }
        let Some((next, crosses)) = parent(session, at) else {
            break;
        };
        if let Some(row) = crosses {
            found[n] = row;
            n += 1;
        }
        at = next;
    }
    for &(at, key, level) in found[..n].iter().rev() {
        // A higher parent's handler may have taken this one along.
        let Some(was) = c::reader().read::<u32>(at.offset(ATTENTION)) else {
            continue;
        };
        if crossing(was, level).is_none() {
            continue;
        }
        note(key, was, level);
        at.offset(ATTENTION).store_plain(level);
        c::count_attn_level_fixed_c();
        reconcile(at, was, level, 0);
        publish(at, level);
        done += 1;
    }
    done
}

/// Restore one object, reporting shape failures before making any change.
fn apply(a: AttnRecord, session: Tables, mine: Tables, rows: &mut u32, samples: &mut u32, states: &mut u32) {
    let runtime = c::runtime_of(mine, a.portable);
    let object = c::object(runtime);
    if object.is_null() {
        c::count_attn_missing_c();
        issue(rows, |row| {
            row.append_text("attn side=session id=")
                .append_hex64(a.portable)
                .append_text(" why=missing runtime=")
                .append_hex_u64(runtime);
        });
        return;
    }
    let mut bytes = [0; size_of::<usize>()];
    let read = c::reader().read_into(object, &mut bytes);
    let vt = usize::from_ne_bytes(bytes);
    let classes = if read { c::attn_classes_c(vt) } else { UNKNOWN };
    let Some((mut was, due)) = loaded(object, classes, a.flags) else {
        c::count_attn_shape_c();
        issue(rows, |row| {
            row.append_text("attn side=joiner id=")
                .append_hex64(a.portable)
                .append_text(" why=shape classes=")
                .append_hex(classes)
                .append_text(" flags=")
                .append_uint(a.flags)
                .append_text(" vtable=")
                .append_hex_u64(if vt == 0 { 0 } else { image::rva900_of(Address::new(vt)) as u64 });
        });
        return;
    };
    if crossing(was, a.level).is_some() && parents_first(session, object) != 0 {
        // As their handlers left it.
        was = c::reader().read::<u32>(object.offset(ATTENTION)).unwrap_or(was);
    }
    if was != a.level {
        note(a.portable, was, a.level);
        object.offset(ATTENTION).store_plain(a.level);
        c::count_attn_level_fixed_c();
        sample(samples, "attn side=joiner id=", a, was, vt);
    }
    if a.flags & DUE != 0 && due != a.due {
        object.offset(ATTENTION_DUE).store_plain(a.due);
        c::count_attn_due_fixed_c();
    }
    if (was != a.level || c::attn_states_on.get() != 0)
        && reconcile(object, was, a.level, a.flags) == Change::State as c_int
    {
        sample(states, "attn_state side=joiner id=", a, was, vt);
    }
    banks(object, a.level);
    c::count_attn_applied_c();
}

/// Reset admission-local measurements, leaving the join's cumulative counters alone.
fn reset() {
    c::attn_high.set(0);
    c::attn_high_n.set(0);
    c::attn_view_levels.set(0);
    c::attn_view_parents.set(0);
    c::attn_set_loaded.set(0);
    c::attn_set_refused.set(0);
    c::attn_set_kept.set(0);
    c::attn_set_dropped.set(0);
    c::attn_set_calls.set(0);
    c::attn_due_c(1, 0);
    c::attn_due_c(0, 0);
    c::attn_states_loaded.set(0);
    c::attn_states_calls.set(0);
    c::attn_states_computed.set(0);
    c::attn_states_unsettled.set(0);
    c::attn_states_apart.set(0);
    c::attn_states_drift.set(0);
    c::attn_leave_drift.set(0);
    c::attn_leave_loaded.set(0);
    c::attn_leave_calls.set(0);
    c::attn_arrive_drift.set(0);
    c::attn_arrive_loaded.set(0);
    c::attn_arrive_calls.set(0);
    c::attn_posted_reset_c();
}

/// Apply attention before flight and body restoration, then filter only the handlers' newly due events.
pub fn admit(session: Tables, mine: Tables) -> c_int {
    let (mut rows, mut samples, mut states) = (0, 0, 0);
    reset();
    if c::attn_set_on.get() != 0 {
        c::attn_due_c(0, c::attn_due_count_c());
    }
    let mut i = 0;
    while i < session.attn_count() {
        let record = session.attn()[i as usize];
        apply(record, session, mine, &mut rows, &mut samples, &mut states);
        i += 1;
    }
    if c::attn_set_on.get() != 0 {
        if c::attn_post_c() != 0 {
            c::attn_post_swap(0);
            c::attn_post_set_c(0);
        }
        if c::attn_set_calls.get() != 0
            || c::attn_states_calls.get() != 0
            || c::attn_leave_calls.get() != 0
            || c::attn_arrive_calls.get() != 0
        {
            c::attn_set_dropped.set(c::attn_drop_c());
        }
        c::attn_due_c(1, c::attn_due_count_c());
    }
    1
}

//! A lift button and its platform can live in different lists. Only the universe player's
//! listener ends the animation. Settle guest entries with no remaining work on the same tick.
use x4::c::c_int;
use x4::guard::{self, Filter};
use x4::{Address, Cell};

use super::c_api;
use super::parts_apply::{entry_rest, rest};
use super::state::{STATE, bump};

pub use super::x4_needs::{GROUP, LISTS, LOCKED, MEMORY, STRIDE};

/// Independent caps on nodes, component rows and entries.
pub const BOUND: usize = 4096;

/// A connection without a group matches only itself.
pub fn member(record: Address, other: Address, none: i32) -> bool {
    if record == other {
        return true;
    }
    if record.is_null() || other.is_null() {
        return false;
    }
    record
        .offset(GROUP)
        .read::<i32>()
        .is_some_and(|id| id != none && other.offset(GROUP).read::<i32>() == Some(id))
}

/// Only a moving part without a pending request, animation or lock can reach its destination here.
fn destination(state: i32, queued: i32, count: i32, lock: u8) -> Option<i32> {
    (matches!(state, 1 | 3) && queued == 0 && count == 0 && lock == 0).then(|| rest(state))
}

/// Take one consistent header sample before writing the new state and resetting the times.
fn settle(entry: Address) -> u32 {
    let Some(head) = entry.read::<[i32; 8]>() else {
        return 0;
    };
    let Some(state) = destination(head[4], head[5], head[6], head[7].to_ne_bytes()[0]) else {
        return 0;
    };
    entry_rest(entry, state);
    1
}

/// Walk both vectors in engine order. A row or node that disappears cuts the walk.
fn walk(player: Address, component: Address, mut visit: impl FnMut(usize, Address, Address)) -> bool {
    let Some(head) = player.offset(MEMORY).read::<Address>().filter(|p| !p.is_null()) else {
        return true;
    };
    let Some(mut node) = head.read::<Address>() else {
        return true;
    };
    let (mut nodes, mut rows, mut entries) = (0, 0, 0);
    while !node.is_null() && node != head {
        nodes += 1;
        if nodes > BOUND {
            return false;
        }
        for list in 0..2 {
            let vector = node.offset(LISTS + 8 * list).read::<Address>().filter(|p| !p.is_null());
            let Some([mut item, end]) = vector.and_then(|v| v.read::<[Address; 2]>()) else {
                continue;
            };
            while !item.is_null() && item < end {
                rows += 1;
                if rows > BOUND {
                    return false;
                }
                let Some([object, mut entry, limit]) = item.read::<[Address; 3]>() else {
                    return false;
                };
                item = item.offset(32);
                if object.is_null() || (!component.is_null() && object != component) {
                    continue;
                }
                while !entry.is_null() && entry < limit {
                    entries += 1;
                    if entries > BOUND {
                        return false;
                    }
                    visit(list, object, entry);
                    entry = entry.offset(STRIDE);
                }
            }
        }
        let Some(next) = node.read::<Address>() else {
            return false;
        };
        node = next;
    }
    true
}

/// A press can start several grouped animations. Settle every distinct guest once.
pub fn after_press(component: Address, record: Address) -> u32 {
    let mut none = 0;
    if component.is_null() || record.is_null() || c_api::group_none(&mut none) == 0 {
        return 0;
    }
    let p1 = c_api::part_player(1);
    let mut rested = 0;
    let result = guard::catch(Filter::AccessViolation, || {
        let mut seen = [Address::NULL; c_api::SLOTS as usize];
        for k in 2..=c_api::SLOTS {
            let player = c_api::part_player(k);
            if player.is_null() || player == p1 || seen.contains(&player) {
                continue;
            }
            seen[k as usize - 1] = player;
            if !walk(player, component, |_, _, entry| {
                if entry.read::<Address>().is_some_and(|rec| member(record, rec, none)) {
                    rested += settle(entry);
                }
            }) {
                c_api::group_cut();
            }
        }
    });
    if result.is_err() {
        bump(&STATE.counts.faults);
    }
    c_api::group_call();
    c_api::group_add(rested);
    rested
}

/// An entry's connection record's flags (C's UICS_RECORD_FLAGS).
const RECORD_FLAGS: usize = 0xf0;
/// trigger_nearby in a record's flags (C's UICS_RECORD_NEARBY).
const RECORD_NEARBY: u64 = 1 << 34;

/// X4LS_DOOR_REST: a guest's nearby door that nothing counts, queues or locks finishes the direction it took
/// (C's uics_door_rest); no animation asked, no lock changed.
fn door_rest(entry: Address) {
    let Some(head) = entry.read::<[i32; 8]>() else { return };
    let state = head[4];
    let nearby = entry
        .read::<Address>()
        .filter(|record| !record.is_null())
        .and_then(|record| record.offset(RECORD_FLAGS).read::<u64>())
        .is_some_and(|flags| flags & RECORD_NEARBY != 0);
    if !matches!(state, 1 | 3) || !nearby {
        return;
    }
    if settle(entry) == 0 {
        c_api::door_held();
        return;
    }
    c_api::door_rested(c_int::from(state == 1));
}

/// One non-boxed canonical entry on player 1 that is at rest (`state in {2, 4}`, `queued == 0`,
/// `count == 0`, `locked == 0`).
#[derive(Clone, Copy)]
struct RestTruth {
    /// Its component.
    component: Address,
    /// Its record.
    record: Address,
    /// Its group.
    group: i32,
    /// Its state.
    state: i32,
}

/// One `(component, group)` on player 1 that still has a moving, queued, counted or locked entry.
#[derive(Clone, Copy)]
struct BusyGroup {
    /// Its component.
    component: Address,
    /// Its group.
    group: i32,
}

/// Canonical resting entries and busy groups collected during one `update` pass on the frame thread.
static P1_REST: [Cell<RestTruth>; BOUND] = [const {
    Cell::new(RestTruth { component: Address::NULL, record: Address::NULL, group: 0, state: 0 })
}; BOUND];
/// The groups that are not at rest.
static P1_BUSY: [Cell<BusyGroup>; BOUND] =
    [const { Cell::new(BusyGroup { component: Address::NULL, group: 0 }) }; BOUND];

/// Snapshot of player 1's canonical resting state for one `update` pass.
struct TruthTable<'a> {
    /// The entries at rest.
    rest: &'a [Cell<RestTruth>],
    /// The groups that are not.
    busy: &'a [Cell<BusyGroup>],
    /// The group number that means none.
    group_none: Option<i32>,
}

/// Match the first canonical resting entry for `(component, record)` whose group is not busy on P1.
fn p1_rest_state(table: &TruthTable<'_>, component: Address, record: Address) -> Option<i32> {
    if component.is_null() || record.is_null() {
        return None;
    }
    let found = table
        .rest
        .iter()
        .map(Cell::get)
        .find(|entry| entry.component == component && entry.record == record)?;
    if let Some(none) = table.group_none
        && found.group != none
        && table.busy.iter().map(Cell::get).any(|b| b.component == component && b.group == found.group)
    {
        return None;
    }
    Some(found.state)
}

/// Target state to write for a non-boxed guest entry given optional canonical P1 resting truth.
/// Local `destination` runs first for unblocked moving entries; otherwise, when P1 is at rest
/// (`Some(p1_state)`), an unlocked guest entry stuck with leaked `count > 0`/`queued != 0` or
/// disagreeing with P1 (e.g. after `UndockCloseInteractables`) snaps to `p1_state`.
fn sync_target(state: i32, queued: i32, count: i32, lock: u8, p1_rest: Option<i32>) -> Option<i32> {
    if lock != 0 {
        return None;
    }
    if let Some(target) = destination(state, queued, count, lock) {
        return Some(target);
    }
    p1_rest.filter(|&p1_state| state != p1_state || count != 0 || queued != 0)
}

/// Settle one non-boxed guest entry, consulting `truth` when canonical P1 state is available.
fn settle_with_truth(entry: Address, component: Address, truth: Option<&TruthTable<'_>>) -> u32 {
    let Some(head) = entry.read::<[i32; 8]>() else {
        return 0;
    };
    let p1_rest = truth.and_then(|table| {
        let record = entry.read::<Address>()?;
        p1_rest_state(table, component, record)
    });
    let Some(target) = sync_target(head[4], head[5], head[6], head[7].to_ne_bytes()[0], p1_rest) else {
        return 0;
    };
    entry_rest(entry, target);
    1
}

/// Leave the second list's boxed entries to the doors pass (X4LS_DOOR_REST: a nearby door's at rest first).
pub fn update(player: Address) -> u32 {
    let p1 = c_api::part_player(1);
    if player.is_null() || c_api::group_update_on() == 0 || c_api::parts_on() == 0 || player == p1 {
        return 0;
    }
    let mut none = 0;
    let group_none = (c_api::group_none(&mut none) != 0).then_some(none);
    let mut rested = 0;
    let result = guard::catch(Filter::AccessViolation, || {
        let mut p1_count = 0usize;
        let mut busy_count = 0usize;
        let mut p1_valid = false;
        if !p1.is_null() {
            if !walk(p1, Address::NULL, |list, component, entry| {
                if list == 1
                    && !entry.offset(8).read::<Address>().is_some_and(|b| b.is_null())
                {
                    return;
                }
                let Some(head) = entry.read::<[i32; 8]>() else {
                    return;
                };
                let Some(record) = entry.read::<Address>().filter(|r| !r.is_null()) else {
                    return;
                };
                let group = group_none
                    .and_then(|_| record.offset(GROUP).read::<i32>())
                    .unwrap_or(group_none.unwrap_or(0));
                let (state, queued, count, lock) =
                    (head[4], head[5], head[6], head[7].to_ne_bytes()[0]);
                if matches!(state, 2 | 4) && queued == 0 && count == 0 && lock == 0 {
                    if p1_count < BOUND {
                        P1_REST[p1_count].set(RestTruth { component, record, group, state });
                        p1_count += 1;
                    }
                } else if let Some(none_id) = group_none
                    && group != none_id
                    && busy_count < BOUND
                {
                    P1_BUSY[busy_count].set(BusyGroup { component, group });
                    busy_count += 1;
                }
            }) {
                c_api::group_cut();
            } else {
                p1_valid = true;
            }
        }
        let table = TruthTable { rest: &P1_REST[..p1_count], busy: &P1_BUSY[..busy_count], group_none };
        let truth = p1_valid.then_some(&table);
        if !walk(player, Address::NULL, |list, component, entry| {
            let boxed = if list == 0 {
                Some(false)
            } else {
                entry.offset(8).read::<Address>().map(|b| !b.is_null())
            };
            match boxed {
                Some(false) => rested += settle_with_truth(entry, component, truth),
                Some(true) if c_api::door_rest_on() != 0 => door_rest(entry),
                _ => {}
            }
        }) {
            c_api::group_cut();
        }
    });
    if result.is_err() {
        bump(&STATE.counts.faults);
    }
    if rested != 0 {
        c_api::update_add(rested);
    }
    rested
}

#[cfg(test)]
/// Lift button and platform can finish in opposite directions.
mod tests {
    use super::{BusyGroup, RestTruth, TruthTable, destination, p1_rest_state, sync_target};
    use x4::{Address, Cell};

    /// Only entries whose engine listener will never fire advance here.
    #[test]
    fn guest_lift_finishes_once() {
        for (moving, idle) in [(1, 2), (3, 4)] {
            assert_eq!(destination(moving, 0, 0, 0), Some(idle));
            assert_eq!(destination(idle, 0, 0, 0), None);
            assert_eq!(destination(moving, 1, 0, 0), None);
            assert_eq!(destination(moving, 0, 1, 0), None);
            assert_eq!(destination(moving, 0, 0, 1), None);
        }
    }

    /// Canonical P1 resting state reconciles leaked animation counts and post-undock drift on guests.
    #[test]
    fn guest_reconciles_leaked_count_and_undock_drift_to_p1_rest() {
        // Unblocked moving entries still finish in their own direction first (destination priority)
        assert_eq!(sync_target(3, 0, 0, 0, Some(2)), Some(4));
        assert_eq!(sync_target(1, 0, 0, 0, Some(4)), Some(2));
        // Stuck in state 1/3 with leaked count > 0 while P1 is at rest -> snaps to P1's resting state
        assert_eq!(sync_target(1, 0, 2, 0, Some(2)), Some(2));
        assert_eq!(sync_target(3, 0, 1, 0, Some(4)), Some(4));
        // UndockCloseInteractables set P1=4 while guest stayed at stale state=2 -> snaps to 4
        assert_eq!(sync_target(2, 0, 0, 0, Some(4)), Some(4));
        // Already at P1's state but leaked count or queued -> clears count/queued
        assert_eq!(sync_target(4, 0, 1, 0, Some(4)), Some(4));
        assert_eq!(sync_target(4, 1, 0, 0, Some(4)), Some(4));
        // Already completely matching P1 -> no-op
        assert_eq!(sync_target(4, 0, 0, 0, Some(4)), None);
        // Locked guest entry is never overwritten
        assert_eq!(sync_target(2, 0, 0, 1, Some(4)), None);
        assert_eq!(sync_target(3, 0, 1, 1, Some(4)), None);
        // Without P1 rest truth (e.g. P1 currently animating), falls back to destination()
        assert_eq!(sync_target(3, 0, 0, 0, None), Some(4));
        assert_eq!(sync_target(3, 0, 1, 0, None), None);
        assert_eq!(sync_target(2, 0, 0, 0, None), None);
        // Table matching requires both component and record, and suppresses grouped entries while P1 group is busy
        let ship = Address::new(0x100);
        let conn = Address::new(0x200);
        let rest = [Cell::new(RestTruth { component: ship, record: conn, group: 7, state: 4 })];
        let busy = [Cell::new(BusyGroup { component: ship, group: 7 })];
        let clear = TruthTable { rest: &rest, busy: &[], group_none: Some(81) };
        let active = TruthTable { rest: &rest, busy: &busy, group_none: Some(81) };
        assert_eq!(p1_rest_state(&clear, ship, conn), Some(4));
        assert_eq!(p1_rest_state(&clear, conn, conn), None);
        assert_eq!(p1_rest_state(&clear, ship, Address::NULL), None);
        assert_eq!(p1_rest_state(&active, ship, conn), None);
    }
}

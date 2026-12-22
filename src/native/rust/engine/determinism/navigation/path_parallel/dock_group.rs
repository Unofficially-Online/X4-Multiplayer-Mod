//! Keep all dock paths in the same ordered group, after the formation unions.
use core::sync::atomic::AtomicU32;

use x4::{Address, Ordering};

use super::c_api;
use super::map_find::{find, union};

/// Lock-free capacity for dock-flagged task indices recorded during `PHASE_KEYS` (overflow falls back to full scan).
const FLAGGED_LIST_CAP: usize = 512;

/// Whether the current pass's key stage populated `PASS_FLAGGED` (0 when `walk_finish` runs standalone).
static PASS_TRACKED: AtomicU32 = AtomicU32::new(0);
/// Count of tasks classified non-zero by `key_with_mode` during the current pass (0 in the common case).
static PASS_FLAGGED: AtomicU32 = AtomicU32::new(0);
/// Task indices classified non-zero during `PHASE_KEYS`, written disjointly by key-stage workers.
static FLAGGED_LIST: [AtomicU32; FLAGGED_LIST_CAP] = [const { AtomicU32::new(0) }; FLAGGED_LIST_CAP];
/// Whether the most recent merged pass had any dock-flagged task (1 conservatively until `merge` proves 0).
static LAST_PASS_FLAGGED: AtomicU32 = AtomicU32::new(1);

/// True when the current pass may have at least one dock-flagged task.
#[inline]
pub fn last_pass_had_flagged() -> bool {
    LAST_PASS_FLAGGED.load(Ordering::Relaxed) != 0
}

/// Reset per-pass dock flag tracking on the pathing thread before `PHASE_KEYS` begins.
pub fn reset_pass_tracking() {
    PASS_FLAGGED.store(0, Ordering::Relaxed);
    PASS_TRACKED.store(1, Ordering::Release);
}

/// Record one flagged task index lock-free during `PHASE_KEYS`.
#[inline]
fn record_flagged(i: u32) {
    let slot = PASS_FLAGGED.fetch_add(1, Ordering::Relaxed) as usize;
    if slot < FLAGGED_LIST_CAP {
        FLAGGED_LIST[slot].store(i, Ordering::Release);
    }
}

/// An active behaviour wins over a waypoint request. Only steering models can start one.
fn classify(active: bool, asked: impl FnOnce() -> bool) -> u8 {
    if active {
        1
    } else if asked() {
        2
    } else {
        0
    }
}

/// Classify one task in the key stage using pre-fetched `mode` and direct `pdock_flag`/`pdock_steer` table
/// bases (eliminating ~19,660 C FFI calls per pass on non-steering/linear ships).
#[inline]
pub fn key_with_mode_direct(
    i: u32,
    agent: Address,
    mode: i32,
    known_not_steering: bool,
    flag_base: Address,
    steer_base: Address,
) {
    if mode == 0 || known_not_steering {
        if !flag_base.is_null() && !steer_base.is_null() {
            flag_base.offset(i as usize).store_plain::<u8>(0);
            steer_base.offset(i as usize).store_plain::<u8>(0);
        } else {
            c_api::dock_set(i, 0);
            c_api::dock_steer(i, 0);
        }
        return;
    }
    let model = c_api::dock_model(agent);
    let is_steer = u8::from(!model.is_null());
    let value = if model.is_null() {
        0
    } else {
        classify(c_api::dock_active(model) != 0, || c_api::dock_asked(agent) != 0)
    };
    if !flag_base.is_null() && !steer_base.is_null() {
        steer_base.offset(i as usize).store_plain::<u8>(is_steer);
        flag_base.offset(i as usize).store_plain::<u8>(value);
    } else {
        c_api::dock_steer(i, is_steer);
        c_api::dock_set(i, value);
    }
    if value != 0 {
        record_flagged(i);
    }
}

/// Classify one task in the key stage using pre-fetched `mode`, skipping `pdock_model` SEH reads when the
/// caller already verified the agent's model is not `SteeringFlightControlModel`.
#[allow(dead_code)]
#[inline]
pub fn key_with_mode_fast(i: u32, agent: Address, mode: i32, known_not_steering: bool) {
    key_with_mode_direct(i, agent, mode, known_not_steering, Address::NULL, Address::NULL);
}

/// Classify one task in the key stage using pre-fetched `mode`, skipping FFI mode queries per task.
#[allow(dead_code)]
pub fn key_with_mode(i: u32, agent: Address, mode: i32) {
    key_with_mode_fast(i, agent, mode, false);
}

/// Classify one task in the key stage. A pending waypoint can claim a slot in this very pass.
#[allow(dead_code)]
pub fn key(i: u32, agent: Address) {
    key_with_mode(i, agent, c_api::dock_mode());
}

/// Merge into the first flagged task in visit order. Observe mode counts the same risks without a union.
fn group(
    t: u32,
    enabled: bool,
    mut flagged: impl FnMut(u32) -> bool,
    root: impl Fn(u32) -> u32,
    mut join: impl FnMut(u32, u32),
) -> (u32, u32, u32) {
    let mut first = None;
    let (mut count, mut risk, mut merged) = (0, 0, 0);
    for i in 0..t {
        if !flagged(i) {
            continue;
        }
        count += 1;
        let Some(head) = first else {
            first = Some(i);
            continue;
        };
        if root(i) != root(head) {
            risk += 1;
            if enabled {
                join(head, i);
                merged += 1;
            }
        }
    }
    (count, risk, merged)
}

/// Merge sorted ascending flagged task indices identically to `group(0..t)` without scanning unflagged tasks.
fn group_sorted_indices(
    indices: &[u32],
    enabled: bool,
    mut begin: impl FnMut(u32),
    root: impl Fn(u32) -> u32,
    mut join: impl FnMut(u32, u32),
) -> (u32, u32, u32) {
    let mut first = None;
    let (mut count, mut risk, mut merged) = (0, 0, 0);
    for &i in indices {
        begin(i);
        count += 1;
        let Some(head) = first else {
            first = Some(i);
            continue;
        };
        if root(i) != root(head) {
            risk += 1;
            if enabled {
                join(head, i);
                merged += 1;
            }
        }
    }
    (count, risk, merged)
}

/// Consume key-stage tracking state: `Some(n)` when tracked and `n <= FLAGGED_LIST_CAP`, else `None` (full scan).
fn take_tracked_flagged() -> Option<usize> {
    if PASS_TRACKED.swap(0, Ordering::Acquire) == 0 {
        return None;
    }
    let n = PASS_FLAGGED.load(Ordering::Acquire) as usize;
    (n <= FLAGGED_LIST_CAP).then_some(n)
}

/// The pathing thread owns the union table and the pass counters at this point.
pub fn merge(t: u32) {
    let mode = c_api::dock_mode();
    let tracked = take_tracked_flagged();
    if mode == 0 {
        LAST_PASS_FLAGGED.store(0, Ordering::Relaxed);
        return;
    }
    if let Some(n) = tracked {
        if n == 0 {
            LAST_PASS_FLAGGED.store(0, Ordering::Relaxed);
            c_api::dock_counts(0, 0, 0);
            return;
        }
        let mut buf = [0u32; FLAGGED_LIST_CAP];
        for (dst, slot) in buf[..n].iter_mut().zip(FLAGGED_LIST.iter().take(n)) {
            *dst = slot.load(Ordering::Acquire);
        }
        // Workers wrote flagged indices in arbitrary completion order: sort ascending to match `0..t` visit order.
        buf[..n].sort_unstable();
        let (count, risk, merged) =
            group_sorted_indices(&buf[..n], mode == 1, |i| c_api::dock_begin(i), find, union);
        LAST_PASS_FLAGGED.store(count, Ordering::Relaxed);
        c_api::dock_counts(count, risk, merged);
        return;
    }
    let flagged = |i| {
        if c_api::dock_flag(i) == 0 {
            return false;
        }
        c_api::dock_begin(i);
        true
    };
    let (count, risk, merged) = group(t, mode == 1, flagged, find, union);
    LAST_PASS_FLAGGED.store(count, Ordering::Relaxed);
    c_api::dock_counts(count, risk, merged);
}

#[cfg(test)]
mod tests {
    use super::{group, group_sorted_indices, record_flagged, reset_pass_tracking, take_tracked_flagged};

    /// An active dock behaviour is sufficient even without any pending waypoints.
    #[test]
    fn active_skips_the_waypoint_scan() {
        assert_eq!(super::classify(true, || panic!()), 1);
        assert_eq!(super::classify(false, || true), 2);
        assert_eq!(super::classify(false, || false), 0);
    }

    /// Only flagged tasks from different groups need a merge.
    #[test]
    fn joins_only_distinct_roots_of_flagged_tasks() {
        let flags = [0, 2, 0, 1, 2];
        let flagged = |i: u32| flags[i as usize] != 0;
        let root = |i| if i == 3 { 1 } else { i };
        let mut joined = None;
        let counts = group(5, true, flagged, root, |a, b| joined = Some((a, b)));
        assert_eq!(counts, (3, 1, 1));
        assert_eq!(joined, Some((1, 4)));
        assert_eq!(group(5, false, flagged, root, |_, _| panic!()), (3, 1, 0));
    }

    /// Sparse sorted flagged-list merge matches full `0..t` scan identically regardless of worker recording order.
    #[test]
    fn sparse_flagged_list_matches_full_scan() {
        let flags = [0, 2, 0, 1, 2, 0, 1, 0];
        let root = |i| if i == 3 { 1 } else { i };
        let mut full_joins = [0u64; 8];
        let mut full_n = 0usize;
        let full = group(
            flags.len() as u32,
            true,
            |i| flags[i as usize] != 0,
            root,
            |a, b| {
                full_joins[full_n] = (u64::from(a) << 32) | u64::from(b);
                full_n += 1;
            },
        );
        // Simulate arbitrary worker order [6, 1, 4, 3] sorted ascending -> [1, 3, 4, 6].
        let mut sparse = [6u32, 1, 4, 3];
        sparse.sort_unstable();
        let mut sparse_joins = [0u64; 8];
        let mut sparse_n = 0usize;
        let mut began = [0u32; 8];
        let mut began_n = 0usize;
        let fast = group_sorted_indices(
            &sparse,
            true,
            |i| {
                began[began_n] = i;
                began_n += 1;
            },
            root,
            |a, b| {
                sparse_joins[sparse_n] = (u64::from(a) << 32) | u64::from(b);
                sparse_n += 1;
            },
        );
        assert_eq!(fast, full);
        assert_eq!(&sparse_joins[..sparse_n], &full_joins[..full_n]);
        assert_eq!(&began[..began_n], &[1, 3, 4, 6]);
    }

    /// Pass tracking fast-skips merge only when key stage ran and recorded within capacity.
    #[test]
    fn pass_tracking_skips_only_when_tracked_and_empty() {
        reset_pass_tracking();
        assert_eq!(take_tracked_flagged(), Some(0));
        // Consumed after one merge; standalone callers without reset never fast-skip.
        assert_eq!(take_tracked_flagged(), None);

        reset_pass_tracking();
        record_flagged(42);
        record_flagged(7);
        assert_eq!(take_tracked_flagged(), Some(2));
    }
}

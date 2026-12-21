//! Keep all dock paths in the same ordered group, after the formation unions.
use core::sync::atomic::AtomicU32;

use x4::{Address, Ordering};

use super::c_api;
use super::map_find::{find, union};

/// Whether the current pass's key stage populated `PASS_FLAGGED` (0 when `walk_finish` runs standalone).
static PASS_TRACKED: AtomicU32 = AtomicU32::new(0);
/// Count of tasks classified non-zero by `key_with_mode` during the current pass (0 in the common case).
static PASS_FLAGGED: AtomicU32 = AtomicU32::new(0);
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

/// Classify one task in the key stage using pre-fetched `mode`, skipping `pdock_model` SEH reads when the
/// caller already verified the agent's model is not `SteeringFlightControlModel`.
#[inline]
pub fn key_with_mode_fast(i: u32, agent: Address, mode: i32, known_not_steering: bool) {
    if mode == 0 || known_not_steering {
        c_api::dock_set(i, 0);
        c_api::dock_steer(i, 0);
        return;
    }
    let model = c_api::dock_model(agent);
    c_api::dock_steer(i, u8::from(!model.is_null()));
    let value = if model.is_null() {
        0
    } else {
        classify(c_api::dock_active(model) != 0, || c_api::dock_asked(agent) != 0)
    };
    c_api::dock_set(i, value);
    if value != 0 {
        PASS_FLAGGED.fetch_add(1, Ordering::Relaxed);
    }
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

/// Return true when key-stage tracking proved zero tasks were flagged in the current pass.
fn fast_skip_empty_merge() -> bool {
    PASS_TRACKED.swap(0, Ordering::Acquire) != 0 && PASS_FLAGGED.load(Ordering::Relaxed) == 0
}

/// The pathing thread owns the union table and the pass counters at this point.
pub fn merge(t: u32) {
    let mode = c_api::dock_mode();
    let skip = fast_skip_empty_merge();
    if mode == 0 {
        LAST_PASS_FLAGGED.store(0, Ordering::Relaxed);
        return;
    }
    if skip {
        LAST_PASS_FLAGGED.store(0, Ordering::Relaxed);
        c_api::dock_counts(0, 0, 0);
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
    use super::{PASS_FLAGGED, fast_skip_empty_merge, group, reset_pass_tracking};
    use x4::Ordering;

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

    /// Pass tracking fast-skips merge only when key stage ran and recorded zero flagged tasks.
    #[test]
    fn pass_tracking_skips_only_when_tracked_and_empty() {
        reset_pass_tracking();
        assert!(fast_skip_empty_merge());
        // Consumed after one merge; standalone callers without reset never fast-skip.
        assert!(!fast_skip_empty_merge());

        reset_pass_tracking();
        PASS_FLAGGED.fetch_add(1, Ordering::Relaxed);
        assert!(!fast_skip_empty_merge());
    }
}

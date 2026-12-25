//! The MoveWorker's last two departure lists. Only keep local IDs.
use x4::{Cell, Ordering};

use super::state::{STATE, stage_set};

/// Maximum ships that can undock in one step.
const LIMIT: usize = 256;

/// Unique ships that undocked in a single step.
struct Departures {
    /// Step represented by this list.
    tick: Cell<u64>,
    /// Length of the active prefix.
    count: Cell<usize>,
    /// Local ship IDs in insertion order.
    ids: [Cell<u64>; LIMIT],
}

impl Departures {
    /// Create an empty list.
    const fn new() -> Self {
        Self { tick: Cell::new(0), count: Cell::new(0), ids: [const { Cell::new(0) }; LIMIT] }
    }
}

/// One bucket for each of the last two steps.
static HISTORY: [Departures; 2] = [const { Departures::new() }; 2];

/// Clear the logical lists before the first diverted call.
pub fn reset() {
    for list in &HISTORY {
        list.tick.set(0);
        list.count.set(0);
    }
}

/// Record an undock or look up a recent departure. A full bucket returns None.
fn record(history: &[Departures; 2], id: u64, tick: u64, undock: bool) -> Option<bool> {
    if id == 0 {
        return Some(false);
    }
    for age in 0..=u64::from(!undock && tick != 0) {
        let list = &history[((tick - age) & 1) as usize];
        if list.tick.get() == tick - age && list.ids[..list.count.get()].iter().any(|x| x.get() == id) {
            return Some(true);
        }
    }
    if !undock {
        return Some(false);
    }
    let list = &history[(tick & 1) as usize];
    if list.tick.get() != tick {
        list.tick.set(tick);
        list.count.set(0);
    }
    let i = list.count.get();
    list.ids.get(i)?.set(id);
    list.count.set(i + 1);
    Some(true)
}

/// Bridge the first navigation refresh one step after an undock.
pub fn departing(id: u64, tick: u64, undock: bool) -> bool {
    record(&HISTORY, id, tick, undock).unwrap_or_else(|| {
        stage_set(c"departures");
        STATE.counts.failures.fetch_add(1, Ordering::SeqCst);
        false
    })
}

/// Copies the ships that left a dock in `tick` to `ids`, for a joiner; how many.
fn copy_of(history: &[Departures; 2], tick: u64, ids: &mut [u64]) -> usize {
    let list = &history[(tick & 1) as usize];
    let kept = if list.tick.get() == tick { list.count.get() } else { 0 };
    let from = &list.ids[..kept.min(ids.len())];
    for (to, id) in ids.iter_mut().zip(from) {
        *to = id.get();
    }
    from.len()
}

/// The ships that left a dock in `tick` (bpose_departed_at).
pub fn departed_at(tick: u64, ids: &mut [u64]) -> usize {
    copy_of(&HISTORY, tick, ids)
}

/// Two ships can hand off in the same step without carrying their speed limits past the grace tick.
#[test]
fn concurrent_departures_expire_after_the_handoff() {
    let h = [const { Departures::new() }; 2];
    assert_eq!(record(&h, 0, 0, true), Some(false));
    assert_eq!(record(&h, 11, 0, true), Some(true));
    assert_eq!(record(&h, 12, 1, true), Some(true));
    assert_eq!(record(&h, 11, 1, false), Some(true));
    assert_eq!(record(&h, 13, 1, false), Some(false));
    assert_eq!(record(&h, 11, 2, false), Some(false));
    for id in 1..=LIMIT as u64 {
        assert_eq!(record(&h, id, 2, true), Some(true));
    }
    assert_eq!(record(&h, 1, 2, true), Some(true));
    assert_eq!(record(&h, 257, 2, true), None);
}

/// A joiner gets one step's ships, and no more than it has room for.
#[test]
fn a_step_s_departures_are_copied() {
    let h = [const { Departures::new() }; 2];
    let mut ids = [0u64; 3];
    assert_eq!(copy_of(&h, 0, &mut ids), 0);
    for id in [11, 12] {
        assert_eq!(record(&h, id, 7, true), Some(true));
    }
    assert_eq!((copy_of(&h, 7, &mut ids), ids), (2, [11, 12, 0]));
    assert_eq!(copy_of(&h, 7, &mut ids[..1]), 1);
    assert_eq!((copy_of(&h, 6, &mut ids), copy_of(&h, 9, &mut ids)), (0, 0));
}

//! What our look-ups cost (a test's, X4MP_DEAD_TIME=1; off: nothing is measured, and no row has it): how many there are, and
//! how long ours take beside X4's own find. Two readings of Windows' counter are in each, so it is less than it says; the
//! jump to a door and back is not. Each PC's own; it changes nothing.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, os};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_DEAD_TIME";
/// A look-up at one of X4's calls (`doors`).
pub(super) const AT_A_DOOR: usize = 0;
/// An event that is told to a script (`told`).
pub(super) const OF_AN_EVENT: usize = 1;

/// A test wants it; read as a session begins.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// How many there were of each kind.
static CALLS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// How long they took, by Windows' counter.
static TICKS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// `TICKS` of both as the step began.
static BEFORE: AtomicU64 = AtomicU64::new(0);
/// The most of both in one step.
static MOST: AtomicU64 = AtomicU64::new(0);

/// `ticks` of a counter that makes `frequency` a second, in microseconds.
fn microseconds(ticks: u64, frequency: i64) -> u64 {
    ticks.saturating_mul(1_000_000) / frequency.max(1).unsigned_abs()
}

/// A session begins: the switch is read.
pub(super) fn forget() {
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) == Some(&b"1"[..]), Relaxed);
    CALLS.iter().chain(&TICKS).chain([&BEFORE, &MOST]).for_each(|count| count.store(0, Relaxed));
}

/// A look-up of ours begins; 0: nobody measures it.
pub(super) fn begins() -> i64 {
    if IS_ON.load(Relaxed) { os::performance_counter() } else { 0 }
}

/// The one that began at `from` is over.
pub(super) fn ends(kind: usize, from: i64) {
    if from != 0 {
        let ticks = os::performance_counter().wrapping_sub(from).max(0).unsigned_abs();
        CALLS[kind].fetch_add(1, Relaxed);
        TICKS[kind].fetch_add(ticks, Relaxed);
    }
}

/// A step begins.
pub(super) fn step_begin() {
    let all = TICKS.iter().map(|ticks| ticks.load(Relaxed)).sum::<u64>();
    MOST.fetch_max(all.saturating_sub(BEFORE.swap(all, Relaxed)), Relaxed);
}

/// `dead_doors`, `dead_events`: how many since the session began; `_us`: how long they took, all threads together;
/// `dead_most_us`: the most of both in one step.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !IS_ON.load(Relaxed) {
        return;
    }
    let time = |ticks: &AtomicU64| microseconds(ticks.load(Relaxed), os::performance_frequency());
    row.u64("dead_doors", CALLS[AT_A_DOOR].load(Relaxed)).u64("dead_doors_us", time(&TICKS[AT_A_DOOR]));
    row.u64("dead_events", CALLS[OF_AN_EVENT].load(Relaxed)).u64("dead_events_us", time(&TICKS[OF_AN_EVENT]));
    row.u64("dead_most_us", time(&MOST));
}

#[cfg(test)]
mod tests {
    use super::microseconds;

    /// Windows' counter makes 10,000,000 a second, a second of it is a million microseconds.
    #[test]
    fn ticks_are_microseconds() {
        assert_eq!(microseconds(10_000_000, 10_000_000), 1_000_000);
        assert_eq!(microseconds(25, 10_000_000), 2);
        assert_eq!(microseconds(7, 0), 7_000_000);
    }
}

//! The ships that leave a dock, after all others (X4MP_UNDOCK_LAST; default `3`, `stations`: and with no script and no
//! radar beside them, `leavers_alone`; 2 only after the others; 1 only counts them).
//!
//! A ship in a dock holds its place relative to what it lies in. The update that finds a way for it turns the place
//! round to the ship's own frame and writes it into the state every other ship READS in this pass: a neighbour on
//! another thread that asked for it saw the old form or the new one, by which thread was first. The place is the same,
//! but one form goes through one frame more, so its last bits may not be. Here such a ship waits until every group is
//! done; then the pathing thread runs them one behind the other in the order of their keys. Every neighbour reads the
//! old form, on every client. History: docs/native/history/path_parallel.md. No C twin; its test is in C's
//! determinism/navigation/tests/test_path_parallel.h (test_undock_last).
use core::ffi::CStr;
use core::sync::atomic::{
    AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::navigation_agent::{PATH_FIRST, PATH_PENDING};
use x4::{Address, Row};

use super::leavers_alone;
use super::posts_keep::rank_of;
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_UNDOCK_LAST";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's order.
pub(super) const OFF: u32 = 0;
/// X4's order, such ships counted.
const COUNT: u32 = 1;
/// They go last.
const ON: u32 = 2;
/// They go last, and the scripts and the radar keep away (`leavers_alone`).
pub(super) const ALONE: u32 = 3;

/// What the agent's place is relative to while it lies in a dock (an ID; 0: nothing).
pub(super) const AGENT_LIES_IN: usize = 0xf60;
/// A vector's end behind its begin.
const END: usize = size_of::<usize>();
/// Such ships one pass can hold: far more than a world has docks to leave in one step.
const MOST: usize = 8192;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// This pass's tasks that wait, as the threads met them.
static WAITING: [AtomicU32; MOST] = [const { AtomicU32::new(0) }; MOST];
/// Their number.
static TAKEN: AtomicU32 = AtomicU32::new(0);
/// Such ships since the start.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// Passes that had one.
static PASSES: AtomicU64 = AtomicU64::new(0);
/// The most in one pass.
static PEAK: AtomicU64 = AtomicU64::new(0);
/// The time of their updates behind the groups, in microseconds.
static TIME_US: AtomicU64 = AtomicU64::new(0);
/// Ships past `MOST`, run in their group: above 0 the threads' order decides again, a fault.
static FULL: AtomicU64 = AtomicU64::new(0);

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's own.
fn read(text: &[u8]) -> u32 {
    match text {
        b"1" => COUNT,
        b"2" => ON,
        b"3" => ALONE,
        _ => OFF,
    }
}

/// The switch.
pub(super) fn mode() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = read(text.get(..length).unwrap_or(&[]));
    SWITCHED.store(value, Relaxed);
    value
}

/// C's `x4leavers_set` (that test): another value of the switch; the one before.
mod to_c {
    x4::c_api_function! { [] x4leavers set(value: u32) -> u32 = super::set(value) }
}

/// The switch set to `value`; what it was.
fn set(value: u32) -> u32 {
    let before = mode();
    SWITCHED.store(value, Relaxed);
    before
}

/// A vector of the agent has something in it.
fn filled(agent: Address, vector: usize) -> bool {
    agent.offset(vector).load_plain::<usize>() != agent.offset(vector + END).load_plain::<usize>()
}

/// The agent lies in a dock and has a way: its update may turn the shown place round (X4 asks the same two things).
#[inline]
pub(super) fn leaves(agent: Address) -> bool {
    agent.offset(AGENT_LIES_IN).load_plain::<u64>() != 0
        && (filled(agent, PATH_FIRST) || filled(agent, PATH_PENDING))
}

/// The ship goes behind the groups.
pub(super) fn last(mode: u32, agent: usize) -> bool {
    mode >= ON && leaves(Address::new(agent))
}

/// Before task `i`'s update in its group (any thread): true when it goes last. Only the agent's own fields are read,
/// and only its own group writes them.
#[inline]
pub(super) fn waits(mode: u32, i: u32, agent: usize) -> bool {
    if !leaves(Address::new(agent)) {
        return false;
    }
    if mode < ON {
        SHIPS.fetch_add(1, Relaxed);
        return false;
    }
    let slot = TAKEN.fetch_add(1, AcqRel) as usize;
    let Some(place) = WAITING.get(slot) else {
        FULL.fetch_add(1, Relaxed);
        return false;
    };
    place.store(i, Release);
    leavers_alone::met(mode);
    true
}

/// The groups' order: by `rank` (with keyed turns the key, a ship without one last), then by the place in the pass.
fn sorted(tasks: &mut [u32], rank: impl Fn(u32) -> u64) {
    tasks.sort_unstable_by_key(|&i| (rank(i), i));
}

/// After every group is done (the pathing thread): `run` gets this pass's waiting tasks in order, if it has any, and
/// gives back its time.
pub(super) fn settle(run: impl FnOnce(&[u32]) -> u64) {
    if TAKEN.load(Acquire) == 0 {
        return;
    }
    let n = (TAKEN.swap(0, AcqRel) as usize).min(MOST);
    let mut tasks = [0u32; MOST];
    for (task, place) in tasks[..n].iter_mut().zip(&WAITING) {
        *task = place.load(Acquire);
    }
    sorted(&mut tasks[..n], rank_of);
    SHIPS.fetch_add(n as u64, Relaxed);
    PASSES.fetch_add(1, Relaxed);
    PEAK.fetch_max(n as u64, Relaxed);
    leavers_alone::wait();
    TIME_US.fetch_add(leavers_alone::beside(n as u64, || run(&tasks[..n])), Relaxed);
}

/// PATH_PARALLEL's fields: `ul_ships` is the same on every client, `ul_full` is 0; anything else is a fault.
pub(super) fn fields(row: &mut Row<'_>) {
    if mode() == OFF {
        return;
    }
    row.uint("ul_mode", mode()).u64("ul_ships", SHIPS.load(Relaxed)).u64("ul_passes", PASSES.load(Relaxed));
    row.u64("ul_most", PEAK.load(Relaxed))
        .u64("ul_us", TIME_US.load(Relaxed))
        .u64("ul_full", FULL.load(Relaxed));
    leavers_alone::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its four values, and nothing for any other text.
    #[test]
    fn the_switch_has_four_values() {
        let texts = [&b""[..], b"0", b"1", b"2", b"3", b"4", b"22"];
        assert_eq!(texts.map(read), [OFF, OFF, COUNT, ON, ALONE, OFF, OFF]);
    }

    /// An agent with a way (`path`), a waiting one (`pending`), in a dock or not.
    fn agent(path: usize, pending: usize, lies_in: u64) -> [u64; 0x200] {
        let mut words = [0; 0x200];
        words[PATH_FIRST / 8] = 0x1000;
        words[PATH_FIRST / 8 + 1] = 0x1000 + 0x90 * path as u64;
        words[PATH_PENDING / 8] = 0x8000;
        words[PATH_PENDING / 8 + 1] = 0x8000 + 0x90 * pending as u64;
        words[AGENT_LIES_IN / 8] = lies_in;
        words
    }

    /// Only a ship in a dock with a way of either kind, wherever the way is.
    #[test]
    fn who_leaves() {
        for (path, pending, lies_in, answer) in [
            (0, 0, 0, false),
            (1, 1, 0, false),
            (0, 0, 7, false),
            (1, 0, 7, true),
            (0, 1, 7, true),
            (2, 3, 7, true),
        ] {
            let words = agent(path, pending, lies_in);
            assert_eq!(leaves(Address::new(words.as_ptr() as usize)), answer, "{path} {pending} {lies_in}");
        }
    }

    /// The order does not depend on which thread met a ship first; ships without a key are the last ones.
    #[test]
    fn one_order_on_every_client() {
        let keys = [50u64, 0, 10, 40, 0, 30];
        let rank = |i: u32| keys[i as usize].wrapping_sub(1);
        for mut tasks in [[1, 0, 5, 4, 2, 3], [3, 4, 2, 1, 5, 0], [0, 1, 2, 3, 4, 5]] {
            sorted(&mut tasks, rank);
            assert_eq!(tasks, [2, 5, 3, 0, 1, 4]);
            sorted(&mut tasks, |_| 0);
            assert_eq!(tasks, [0, 1, 2, 3, 4, 5]);
        }
    }
}

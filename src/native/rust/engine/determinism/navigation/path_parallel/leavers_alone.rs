//! The ships that leave a dock, with nobody beside them (X4MP_UNDOCK_LAST=3, `leavers`; the default).
//!
//! `leavers` keeps the other ships of the pass away from the update that turns such a ship's shown place round. Two more
//! ask for places while the pass runs: X4's AI scripts on the frame thread (X4MP_V3_SCRIPTS=2) and the radar's threads
//! (X4MP_V4_RADAR=2). The turn writes the new place first and what it is relative to last. Who asks in between puts the
//! new place into the old frame: a point kilometres away, on one PC alone. A miner's first order after its undocking
//! did, and flew elsewhere there (30 December).
//!
//! The key stage sees every ship the pass will update, before the frame thread goes on. In a step with such a ship the
//! frame thread joins the radar first and starts the scripts only when the pass is over; the pathing thread, its groups
//! done, updates the ships once the frame thread has said so (`go`). Both are the order the comparisons of those two
//! switches use for "the same". Whether a step has such a ship is the world's, the same on every client.
//! History: docs/native/history/path_parallel.md. Its test: determinism/navigation/tests/test_path_parallel.h.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{AcqRel, Acquire, Relaxed, Release},
};

use x4::data::{navigation_agent, pathing_manager};
use x4::{Address, Row, image, os};

use super::leavers;
use super::update_replay::{readers_enter, readers_leave};
use crate::perf::{pipe_path, switches};

/// Spins between two looks at the time.
const SPINS: u32 = 64;
/// The frame thread has not said anything for this long: the ships are updated all the same, counted, ns.
const LIMIT_NS: u64 = 5_000_000_000;

/// The key stage of this pass met such a ship.
static FOUND: AtomicBool = AtomicBool::new(false);
/// Nobody asks for places any more in this step (or never did).
static CLEAR: AtomicBool = AtomicBool::new(true);
/// The scripts run now, beside the pass.
static SCRIPTS: AtomicBool = AtomicBool::new(false);
/// Steps whose scripts and radar kept away.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// Ships updated while scripts ran: above 0 with the switch at 3 is a fault, below 3 the fault itself.
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// Ships that left a dock and that the key stage had not seen: 0, or the scripts did not know of them.
static LATE: AtomicU64 = AtomicU64::new(0);
/// The pathing thread's wait for `go`, in microseconds.
static WAIT_US: AtomicU64 = AtomicU64::new(0);
/// Waits that ended at the limit: 0.
static LIMIT: AtomicU64 = AtomicU64::new(0);

/// Before the release of a pass that others will run beside (frame thread).
pub(crate) fn step_begins() {
    FOUND.store(false, Relaxed);
    CLEAR.store(false, Release);
}

/// The key stage (any thread of the pass) meets `agent`, a ship of this pass.
#[inline]
pub(super) fn look(mode: u32, agent: Address) {
    if mode == leavers::ALONE && leavers::leaves(agent) && !FOUND.load(Relaxed) {
        FOUND.store(true, Release);
    }
}

/// This step's pass, laid out, has such a ship (frame thread).
pub(crate) fn found() -> bool {
    FOUND.load(Acquire)
}

/// Nobody asks for places from here to the pass's end (frame thread: the radar joined, the scripts not begun; or the
/// step has none beside its pass, or the gate stops).
pub(crate) fn go() {
    CLEAR.store(true, Release);
}

/// The frame thread keeps this step's scripts back.
pub(crate) fn kept_back() {
    STEPS.fetch_add(1, Relaxed);
}

/// The scripts beside the pass begin (`on`) or are over (frame thread).
pub(crate) fn scripts(on: bool) {
    SCRIPTS.store(on, Release);
}

/// The pathing thread before the ships' updates: waits for `go`, in a step that has one coming. Meanwhile it reads no
/// view (`readers_leave`): nobody who wants to write one stands behind this wait.
pub(super) fn wait() {
    if !found() || !pipe_path::keeping() || CLEAR.load(Acquire) {
        return;
    }
    readers_leave();
    let start = os::now_ns();
    LIMIT.fetch_add(u64::from(!said(&CLEAR, start, LIMIT_NS)), Relaxed);
    WAIT_US.fetch_add(os::now_ns().saturating_sub(start) / 1000, Relaxed);
    readers_enter();
}

/// `word` comes true within `limit` ns of `start`; false: it did not.
fn said(word: &AtomicBool, start: u64, limit: u64) -> bool {
    let mut spins = 0u32;
    while !word.load(Acquire) {
        spins = spins.wrapping_add(1);
        core::hint::spin_loop();
        if spins.is_multiple_of(SPINS) {
            if os::now_ns().saturating_sub(start) > limit {
                return false;
            }
            x4::thread::yield_now();
        }
    }
    true
}

/// The updates of `ships` such ships (`run`), counted when scripts ran beside them.
pub(super) fn beside<T>(ships: u64, run: impl FnOnce() -> T) -> T {
    let before = SCRIPTS.load(Acquire);
    let answer = run();
    if before || SCRIPTS.load(Acquire) {
        BESIDE.fetch_add(ships, Relaxed);
    }
    answer
}

/// A ship leaves a dock in its group (any thread of the pass) and waits: did the frame thread know?
#[inline]
pub(super) fn met(mode: u32) {
    if mode == leavers::ALONE && !FOUND.load(Relaxed) && pipe_path::keeping() {
        LATE.fetch_add(1, Relaxed);
    }
}

/// PATH_PARALLEL's fields, behind `leavers`' own.
pub(super) fn fields(row: &mut Row<'_>) {
    for (key, count) in [
        ("ul_alone", &STEPS),
        ("ul_beside", &BESIDE),
        ("ul_late", &LATE),
        ("ul_wait_us", &WAIT_US),
        ("ul_limit", &LIMIT),
    ] {
        row.u64(key, count.load(Relaxed));
    }
    if torn::on() {
        row.u64("ul_torn", torn::HELD.load(Relaxed));
    }
}

/// X4MP_TEST_UNDOCK_TORN=1 (test only, one client): the moment between the turn's two writes lasts `HOLD_NS`.
///
/// X4's own is some nanoseconds long, so a game rarely meets it. When all such ships of a pass are done, what their shown
/// places are relative to is what it was before the turn, for that long; then it is X4's again. Without the switch at 3 a
/// script that asks in that time gets what the miner's got.
pub(super) mod torn {
    use super::*;

    /// How long.
    const HOLD_NS: u64 = 3_000_000;
    /// Ships of one pass it is done for.
    const MOST: usize = 16;
    /// The space and the frame of a state bank: the two words before its number of path points.
    const FRAME: usize = navigation_agent::BANK_PATH_POINT_COUNT - size_of::<Frame>();
    /// The setting not read yet.
    const UNREAD: u32 = u32::MAX;

    /// A place's space and what it is relative to (IDs).
    type Frame = [u64; 2];

    /// The setting, read once.
    static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
    /// Places held between.
    pub(super) static HELD: AtomicU64 = AtomicU64::new(0);

    /// The setting.
    pub(super) fn on() -> bool {
        if SWITCHED.load(Relaxed) == UNREAD {
            let mut text = [0; 4];
            let length = switches::setting(c"X4MP_TEST_UNDOCK_TORN", &mut text);
            SWITCHED.store(u32::from(length == 1 && text[0] == b'1'), Relaxed);
        }
        SWITCHED.load(Relaxed) == 1
    }

    /// The frames of `agents`' shown places before their updates.
    pub(in super::super) struct Before {
        /// Where each stands, and what it says; an address of 0: none.
        frames: [(Address, Frame); MOST],
    }

    /// Kept (None: the setting is off).
    pub(in super::super) fn before(agents: impl Iterator<Item = Address>) -> Option<Before> {
        if !on() {
            return None;
        }
        let bank = image::load_value::<u32>(&pathing_manager::global::STATE_BUFFER_INDEX_READ) as usize;
        let shown = bank * navigation_agent::proposed::STATE_BANK_SIZE as usize + FRAME;
        let mut frames = [(Address::NULL, [0; 2]); MOST];
        for (kept, agent) in frames.iter_mut().zip(agents) {
            let at = agent.offset(shown);
            *kept = (at, at.load_plain::<Frame>());
        }
        Some(Before { frames })
    }

    impl Before {
        /// After them: the turned ones say for a while what they said before.
        pub(in super::super) fn hold(self) {
            let turned = self.frames.map(|(at, old)| {
                let new = if at.is_null() { old } else { at.load_plain::<Frame>() };
                (at, old, new)
            });
            let turned = || turned.iter().filter(|(_, old, new)| old != new);
            if turned().next().is_none() {
                return;
            }
            for (at, old, _) in turned() {
                at.store_plain(*old);
                HELD.fetch_add(1, AcqRel);
            }
            let start = os::now_ns();
            while os::now_ns().saturating_sub(start) < HOLD_NS {
                core::hint::spin_loop();
            }
            for (at, _, new) in turned() {
                at.store_plain(*new);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ship in a dock (`lies_in`) with a waiting way, or without one.
    fn ship(lies_in: u64, way: bool) -> [u64; 0x200] {
        let mut words = [0; 0x200];
        words[leavers::AGENT_LIES_IN / 8] = lies_in;
        words[navigation_agent::PATH_PENDING / 8 + 1] = u64::from(way) * 0x90;
        words
    }

    /// The key stage says it for a ship that leaves, with the switch at 3 alone; the next step begins without.
    #[test]
    fn a_step_with_a_ship_that_leaves() {
        let [leaves, stays, flies] = [ship(7, true), ship(7, false), ship(0, true)];
        let meet = |mode, words: &[u64; 0x200]| look(mode, Address::new(words.as_ptr() as usize));
        step_begins();
        assert!(!found() && !CLEAR.load(Relaxed));
        meet(leavers::ALONE, &stays);
        meet(leavers::ALONE, &flies);
        meet(leavers::ALONE - 1, &leaves);
        assert!(!found());
        meet(leavers::ALONE, &leaves);
        meet(leavers::ALONE, &stays);
        assert!(found());
        go();
        assert!(CLEAR.load(Relaxed));
        step_begins();
        assert!(!found() && !CLEAR.load(Relaxed));
        go();
    }

    /// The word is there, or it does not come and the wait ends by the clock.
    #[test]
    fn the_wait_has_an_end() {
        assert!(said(&AtomicBool::new(true), 0, 0));
        assert!(!said(&AtomicBool::new(false), os::now_ns(), 50_000));
    }

    /// Ships count when scripts ran at either end of their updates.
    #[test]
    fn who_was_beside() {
        let count = || BESIDE.load(Relaxed);
        let start = count();
        assert_eq!((beside(3, || 5), count()), (5, start));
        beside(2, || scripts(true));
        assert_eq!(count(), start + 2);
        beside(1, || scripts(false));
        assert_eq!(count(), start + 3);
    }
}

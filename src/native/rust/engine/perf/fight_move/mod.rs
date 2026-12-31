//! X4's walk of the moving ships spread over cores (X4MP_FIGHT_MOVE: 0 off, 1 the same walk on the frame thread alone,
//! 2 with X4's job threads, 3 the odd players as 1 and the even ones as 2). 1 and 2 must give the same world at every
//! step; 3 is the test of that: a desync there is the number of threads deciding something.
//!
//! The galaxy's walk runs on the frame thread as X4 made it, but a ship's Move is only listed (`collect`). Then every
//! participant (the frame thread too) takes ships from the list and runs X4's own Ship::Move on them, with the world
//! standing still: whatever would change something another ship reads (its zone, its bodies, its flight, its
//! attention, the people and guns on board) is listed (`later`) and run by the frame thread after the last
//! participant has left, in the order of the walk. What a ship must get an answer from at once (a new object, a
//! sound, an effect) waits until every ship before it has finished (`batch::in_order`). Events go through
//! `perf::pipe_events`. The bullets wait for the ships as in X4's own order (`bullets`), unless `perf::fight_guns`
//! has them.
//!
//! No participant is "the frame thread" while it works: the gate's frame thread is lent out for the batch, so each of
//! the determinism hooks takes one and the same path on all of them, on the ship's own random word (tick, ship).
//! December's version kept the frame thread's identity and gave the helpers a copy of its word: 160 shots in the first
//! 20 steps drew values that depended on which thread took which ship, and the clients split.
pub(crate) mod batch;
pub(crate) mod bullets;
mod events;
pub(crate) mod later;
pub(crate) mod numbers;
pub(crate) mod owned;
mod sites;
pub(crate) mod stations;

pub use sites::{image_test, overlaps, unpatch_copy};

use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

use super::{ab, fight_guns, pose_guard, switches, walk_root};
use crate::determinism::attention::view_points::c_api::local_slot;

/// The switch.
const KEY: &core::ffi::CStr = c"X4MP_FIGHT_MOVE";
/// Helpers beside the frame thread in mode 2 (1..=7; unset 7). It may never change a result.
const HELPERS_KEY: &core::ffi::CStr = c"X4MP_FIGHT_MOVE_HELPERS";
/// Tests of the sound trees' turn (`sites`): 1 each change held longer, 2 held longer and without the turn.
const SOUND_TEST_KEY: &core::ffi::CStr = c"X4MP_FIGHT_MOVE_SOUND_TEST";
/// Tests of the bodies' turn (`sites`): 1 each change waits for a second one, 2 the same as it was before the turn.
const BODY_TEST_KEY: &core::ffi::CStr = c"X4MP_FIGHT_MOVE_BODY_TEST";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The first step that may be threaded: the boot's frame thread is settled long before.
const FIRST_TICK: u64 = 30;

/// 0 off, 1 alone, 2 with helpers, 3 alone on the odd players and with helpers on the even ones (`owned`, too).
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// Helpers asked for (`helpers` says how many this client uses).
static HELPERS: AtomicU32 = AtomicU32::new(0);
/// The sites and the walker are in.
static ARMED: AtomicBool = AtomicBool::new(false);
/// Arming failed: X4's walk for the rest of the game.
static FAILED: AtomicBool = AtomicBool::new(false);
/// This step's walk is ours (`step_begin`).
static ON: AtomicBool = AtomicBool::new(false);
/// Effects spawned inside batches.
static EFFECTS: batch::Both = batch::Both::new();
/// Steps with the switch on.
static STEPS: AtomicU64 = AtomicU64::new(0);

/// One digit in `low..=high`, else `unset`.
fn digit(text: &[u8], low: u8, high: u8, unset: u32) -> u32 {
    match *text {
        [n] if (low..=high).contains(&n) => u32::from(n - b'0'),
        _ => unset,
    }
}

/// The switch, from the environment on first use.
fn mode() -> u32 {
    let now = MODE.load(Relaxed);
    if now != UNREAD {
        return now;
    }
    let mut text = [0u8; 8];
    let n = switches::setting(KEY, &mut text) as usize;
    let mode = digit(text.get(..n).unwrap_or(&[]), b'0', b'3', 0);
    let mut text = [0u8; 8];
    let n = switches::setting(HELPERS_KEY, &mut text) as usize;
    let helpers = digit(text.get(..n).unwrap_or(&[]), b'1', b'7', batch::HELPERS);
    HELPERS.store(helpers, Relaxed);
    let test = |key: &core::ffi::CStr| {
        let mut text = [0u8; 8];
        let n = switches::setting(key, &mut text) as usize;
        digit(text.get(..n).unwrap_or(&[]), b'1', b'2', 0)
    };
    sites::set_tests(test(SOUND_TEST_KEY), test(BODY_TEST_KEY));
    MODE.store(mode, Relaxed);
    mode
}

/// The test of unlike PCs, on an odd player's: no batch here has a helper, neither the common one nor an owned sector's.
fn goes_without() -> bool {
    mode() == 3 && !local_slot().is_multiple_of(2)
}

/// The helpers this client's common batches use.
fn helpers() -> u32 {
    if mode() < 2 || goes_without() { 0 } else { HELPERS.load(Relaxed) }
}

/// The switch is on and arming failed, or there are no event queues to keep the ships' events in order.
pub(crate) fn refused() -> bool {
    mode() != 0
        && (FAILED.load(Relaxed) || stations::refused() || ARMED.load(Relaxed) && !super::pipe_events::owns())
}

/// The switch is on (the row's fields are written).
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// The sound's two entries are ours and ask `pipe_sound::turn` too.
pub(crate) fn asks_for_voices() -> bool {
    sites::hold_voices()
}

/// Frame thread, between two steps: arm once, then say whether this step's walk is ours.
pub(crate) fn step_begin(tick: u64) {
    if mode() == 0 || tick < FIRST_TICK {
        return;
    }
    if !ARMED.load(Relaxed) && !FAILED.load(Relaxed) {
        let armed = pose_guard::ensure() && sites::install() && walk_root::set_walker(Some(batch::walk));
        ARMED.store(armed, Release);
        if armed {
            fight_guns::bullets::ask(true);
        }
        FAILED.store(!armed, Release);
        if !armed {
            sites::restore();
        }
    }
    let on = ARMED.load(Relaxed) && ab::on(ab::Change::FightMove);
    ON.store(on, Release);
    STEPS.fetch_add(u64::from(on), Relaxed);
    stations::step_begin(on);
}

/// `body` (an effect's spawn) in the order of the walk; for present_rng, which owns that entry.
pub(crate) fn effect_in_order(body: impl FnOnce() -> u64) -> u64 {
    EFFECTS.add(1);
    batch::in_order(body)
}

/// This step's walk is ours.
fn on() -> bool {
    ON.load(Acquire)
}

/// The gate's stop. The walk root goes back by itself (`perf::restore`).
pub(crate) fn restore() -> bool {
    ON.store(false, Release);
    if !ARMED.swap(false, Relaxed) {
        return true;
    }
    fight_guns::bullets::ask(false);
    let stations = stations::restore();
    walk_root::set_walker(None) && sites::restore() && stations
}

/// Fields fm_*. fm_worker > 0 is the proof that ships really moved on helpers; fm_dg must be equal on all clients.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("fm_mode", u64::from(mode()));
    row.u64("fm_helpers", u64::from(helpers()));
    row.u64("fm_armed", u64::from(ARMED.load(Relaxed)));
    row.u64("fm_failed", u64::from(FAILED.load(Relaxed)));
    row.u64("fm_steps", STEPS.load(Relaxed));
    row.u64("fm_o_effect", EFFECTS.common());
    batch::fields(row);
    later::fields(row);
    sites::fields(row);
    numbers::fields(row);
    bullets::fields(row);
    stations::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset, empty, long or foreign text is the default.
    #[test]
    fn one_digit_switches() {
        assert_eq!(
            (digit(b"0", b'0', b'2', 0), digit(b"1", b'0', b'2', 0), digit(b"2", b'0', b'2', 0)),
            (0, 1, 2)
        );
        assert_eq!(
            (digit(b"", b'0', b'2', 0), digit(b"3", b'0', b'2', 0), digit(b"12", b'0', b'2', 0)),
            (0, 0, 0)
        );
        assert_eq!(
            (digit(b"0", b'1', b'7', 7), digit(b"7", b'1', b'7', 7), digit(b"1", b'1', b'7', 7)),
            (7, 7, 1)
        );
    }
}

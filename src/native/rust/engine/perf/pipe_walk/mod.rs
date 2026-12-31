//! `X4MP_PIPE_WALK`: the picture's walk over a scene's objects in parts. X4 draws a scene level (0x779a00) by asking
//! each of its children to queue itself, one after the other; in the battle the main thread waits for that at the end of
//! nearly every step. Here the drawing thread only LISTS the children, and runs the list together with X4's job threads
//! before it goes on. The way down the tree and the culling run beside each other; everything that writes what two
//! children share (the draw queue, the view's lists, materials, caches) runs under one lock (`sites::HELD`).
//! Presentation only: no simulation state, no runtime ID, no shared random stream.
//!
//! 0 off (default), 1 list and run it on the drawing thread alone (measures the shares), 2 with helpers
//! (`X4MP_PIPE_WALK_HELPERS`, 1..=4, default 2). 3 and 4 are 2 and 1 with the lock further down: an object's own draw
//! runs beside others, the functions it calls that write shared things take the turns. Comparison name `pipe_walk`.
//! For every player's view: a helper gets the drawing thread's own binding (`pres_hooks`).
//!
//! Test-only `X4MP_PIPE_WALK_SHRINK` (0/unset off): in modes 3 and 4, 1 shrinks the lock on particles (`0x74a000`,
//! highway views only) and meshes (`0xfb36d0`, `0xfb3840`) down to first-time trail ID allocation (`0xf9a2d0`) and the
//! render-queue push (`0xfb2c70`), and counts draw packets pushed out of X4's walk-item order split by opaque vs
//! transparent pass. 2 adds `0xd79d40` (`EffectObject::Draw`, pure read-only wrapper around `0x751770`) while keeping
//! inner `0xd79e60` (`EffectObject::DrawInner`) under the lock.
mod list;
mod sites;
mod turn;

use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::Row;

use super::{ab, switches};

pub(crate) use list::helping;

/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The helpers of a list.
static HELPERS: AtomicU32 = AtomicU32::new(0);
/// Test-only shrink level (`X4MP_PIPE_WALK_SHRINK`, 0 off).
static SHRINK: AtomicU32 = AtomicU32::new(0);
/// Steps of this session before X4's entries are ours. The parts that check some of the same functions' bytes once must
/// have done so: `pilot_aim` while the game loads, `foot_figure` about 130 steps in.
const FIRST_STEPS: u64 = 600;
/// The steps begun in this session.
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// X4's calls and entries are ours.
static ARMED: AtomicBool = AtomicBool::new(false);
/// They could not be taken: X4 draws alone.
static FAILED: AtomicBool = AtomicBool::new(false);
/// This step's walk is listed.
static ON: AtomicBool = AtomicBool::new(false);
/// Steps it was on.
static STEPS: AtomicU64 = AtomicU64::new(0);

/// A one-digit setting between `low` and `high`; anything else is `other`.
fn digit(text: &[u8], low: u8, high: u8, other: u32) -> u32 {
    match text {
        [n] if (low..=high).contains(n) => u32::from(n - b'0'),
        _ => other,
    }
}

/// The switch, from the environment on first use.
fn mode() -> u32 {
    let known = MODE.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let n = switches::setting(c"X4MP_PIPE_WALK_HELPERS", &mut text) as usize;
    HELPERS.store(digit(text.get(..n).unwrap_or(&[]), b'1', b'4', 2), Relaxed);
    let n = switches::setting(c"X4MP_PIPE_WALK_SHRINK", &mut text) as usize;
    SHRINK.store(digit(text.get(..n).unwrap_or(&[]), b'0', b'2', 0), Relaxed);
    let n = switches::setting(c"X4MP_PIPE_WALK", &mut text) as usize;
    let read = digit(text.get(..n).unwrap_or(&[]), b'0', b'4', 0);
    MODE.store(read, Relaxed);
    read
}

/// Lists are run with helpers.
fn helped() -> bool {
    matches!(mode(), 2 | 3)
}

/// The lock is further down (`sites::Set::Fine`).
fn fine() -> bool {
    matches!(mode(), 3 | 4)
}

/// Test-only shrink level (`X4MP_PIPE_WALK_SHRINK`, 0 off).
fn shrink() -> u32 {
    let _ = mode();
    SHRINK.load(Relaxed)
}

/// Fine lock with the test-only particle/mesh shrink active.
fn shrink_active() -> bool {
    fine() && shrink() != 0
}

/// Fine lock with `0xd79d40` (`EffectObject::Draw`) also dropped while `0xd79e60` stays held.
fn shrink_effects() -> bool {
    fine() && shrink() >= 2
}

/// The switch is on.
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// This step's walk is listed.
fn on() -> bool {
    ON.load(Acquire)
}

/// Frame thread, a step begins and nothing is drawn: arm once, then say whether this step's walk is listed.
pub(crate) fn step_begin() {
    if mode() == 0 || BEGUN.fetch_add(1, Relaxed) < FIRST_STEPS {
        return;
    }
    if !ARMED.load(Relaxed) && !FAILED.load(Relaxed) {
        let armed = sites::install();
        ARMED.store(armed, Release);
        FAILED.store(!armed, Release);
    }
    list::step_begin();
    let on = ARMED.load(Relaxed) && ab::on(ab::Change::PipeWalk);
    ON.store(on, Release);
    STEPS.fetch_add(u64::from(on), Relaxed);
}

/// X4's calls and entries back; false when one is not ours any more.
pub(crate) fn restore() -> bool {
    ON.store(false, Release);
    ARMED.store(false, Release);
    FAILED.store(false, Release);
    BEGUN.store(0, Relaxed);
    sites::restore()
}

/// The `PERF_ENGINE` row's fields.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.u64("plw", u64::from(mode()));
    row.u64("plw_helpers", u64::from(HELPERS.load(Relaxed)));
    row.u64("plw_armed", u64::from(ARMED.load(Relaxed)));
    row.u64("plw_failed", u64::from(FAILED.load(Relaxed)));
    row.u64("plw_steps", STEPS.load(Relaxed));
    list::fields(row);
    turn::fields(row);
    if shrink() != 0 {
        row.u64("plw_shrink", u64::from(shrink()));
        sites::shrink_fields(row);
    }
}

/// Where the time under the lock went, a part of the row that may be left out.
pub(crate) fn spent_fields(row: &mut Row<'_>) {
    sites::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One digit in its range is the setting, anything else the default.
    #[test]
    fn only_a_digit_in_range_counts() {
        assert_eq!(
            (digit(b"", b'0', b'2', 0), digit(b"3", b'0', b'2', 0), digit(b"2", b'0', b'2', 0)),
            (0, 0, 2)
        );
        assert_eq!(
            (digit(b"0", b'1', b'4', 2), digit(b"4", b'1', b'4', 2), digit(b"12", b'1', b'4', 2)),
            (2, 4, 2)
        );
        assert_eq!(
            (digit(b"", b'0', b'2', 0), digit(b"1", b'0', b'2', 0), digit(b"2", b'0', b'2', 0)),
            (0, 1, 2)
        );
    }
}

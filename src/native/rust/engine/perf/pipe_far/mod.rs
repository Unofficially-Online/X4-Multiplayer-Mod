//! X4MP_PIPE_FAR: a far ship whose cheap path update would write what is already there is left out of the path pass.
//!
//! X4 updates every flying ship every step. For a far ship 11 of 12 updates are "cheap": the state bank read this step
//! copied into the bank written, and the ship's place in its formation computed again. One step after a full update
//! both banks hold the same bytes and the copy changes nothing, yet it costs most of the pass: every line of every
//! ship moves to another core to be written with its own value.
//!
//! - `quiet`: the key stage proves from the ship's own memory that its cheap update writes nothing new; the walk's
//!   end leaves such a ship out of the groups.
//! - `memo`: when a formation ship's place was computed, and from which inputs (a table only the pass writes).
//! - `lists`: the controllers' walk and its plain stamps, made by the key stage's threads.
//! - `third`: X4MP_PIPE_FAR_THIRD=1, a measurement (it IS a part of the simulation): far batches every third step.
//! - `verify`: X4MP_PIPE_FAR=1, every such update is run all the same and the ship compared byte for byte.
//!
//! Exact, so no part of the simulation: a joiner without the table runs an update more, never another result. The A/B
//! switch (`X4MP_AB_OF=pipe_far`) can put it off and on within one game.
pub(crate) mod lists;
pub(crate) mod memo;
pub(crate) mod quiet;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod third;
pub(crate) mod timer;
pub(crate) mod verify;

use core::ffi::CStr;
use core::sync::atomic::{AtomicI64, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::ab::{self, Change};
use super::switches;
use crate::determinism::navigation::path_determinism::client_slot;

/// The switch: 0 off (unset), 1 verify, 2 on; "0/2": client 1's, client 2's (and every later one's), for tests: the
/// simulation is the same either way.
const SWITCH: &CStr = c"X4MP_PIPE_FAR";
/// Parts of it, for measuring (a sum of `QUIET`, `LISTS`, `STAMPS`; unset: all; a 't' behind it: `timer`).
const PARTS: &CStr = c"X4MP_PIPE_FAR_PARTS";
/// The quiet ships' updates.
const QUIET: u32 = 1;
/// The controllers' walk.
const LISTS: u32 = 2;
/// The plain stamps (with `LISTS` only).
const STAMPS: u32 = 4;
/// The key stage is timed ship by ship.
const TIMED: u32 = 8;
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// Verify: nothing is left out, every update that would be is compared.
pub(crate) const VERIFY: u32 = 1;
/// On: the quiet ships are left out.
pub(crate) const ON: u32 = 2;
/// Why a ship that may be cheap is not quiet: the fast path's nine guards, then this module's own.
pub(crate) const REASONS: usize = 15;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// The parts, read once.
static PARTED: AtomicU32 = AtomicU32::new(UNREAD);
/// The running pass's mode for the quiet ships (the pathing thread writes it before the key stage; every thread of the pass reads it).
static PASS_MODE: AtomicU32 = AtomicU32::new(0);

/// What the passes did (the status row).
struct Counters {
    /// The passes with the switch on.
    passes: AtomicU64,
    /// The ships the last pass left out (verify: would have).
    last_left: AtomicU32,
    /// The groups the last pass ran.
    last_groups: AtomicU32,
    /// The ships left out so far.
    left: AtomicU64,
    /// The far ships asked in the key stage so far.
    asked: AtomicU64,
    /// Why ships were not quiet.
    why: [AtomicI64; REASONS],
    /// The updates verify compared.
    checked: AtomicU64,
    /// The updates that changed something after all.
    wrong: AtomicU64,
    /// The first byte the last wrong one changed (an offset in the Agent).
    wrong_at: AtomicU32,
    /// The step of the first wrong one (0: none).
    wrong_tick: AtomicU64,
}

/// The one record.
static COUNTERS: Counters = Counters {
    passes: AtomicU64::new(0),
    last_left: AtomicU32::new(0),
    last_groups: AtomicU32::new(0),
    left: AtomicU64::new(0),
    asked: AtomicU64::new(0),
    why: [const { AtomicI64::new(0) }; REASONS],
    checked: AtomicU64::new(0),
    wrong: AtomicU64::new(0),
    wrong_at: AtomicU32::new(0),
    wrong_tick: AtomicU64::new(0),
};

/// Client `slot`'s '0', '1' or '2' of `text`; anything else (and unset) is off.
fn parse(text: &[u8], slot: u32) -> u32 {
    parse_to(text, slot, b'2')
}

/// `parse` with a last mode of the caller's.
pub(crate) fn parse_to(text: &[u8], slot: u32, max: u8) -> u32 {
    let last = text.iter().filter(|c| **c == b'/').count();
    let place = (slot.max(1) as usize - 1).min(last);
    match *text.split(|c| *c == b'/').nth(place).unwrap_or(&[]) {
        [n] if (b'1'..=max).contains(&n) => u32::from(n - b'0'),
        _ => 0,
    }
}

/// The switch.
pub(crate) fn mode() -> u32 {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 16];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let text = text.get(..length).unwrap_or(&[]);
    let slot = if text.contains(&b'/') { client_slot() } else { 1 };
    if slot == 0 {
        return 0; // no session yet: asked again
    }
    let read = parse(text, slot);
    SWITCHED.store(read, Relaxed);
    read
}

/// The parts that are on.
fn parts() -> u32 {
    let known = PARTED.load(Relaxed);
    if known != UNREAD {
        return known;
    }
    let mut text = [0; 4];
    let length = switches::setting(PARTS, &mut text) as usize;
    let read = match *text.get(..length).unwrap_or(&[]) {
        [n @ b'1'..=b'7'] => u32::from(n - b'0'),
        [n @ b'1'..=b'7', b't'] => u32::from(n - b'0') | TIMED,
        _ => QUIET | LISTS | STAMPS,
    };
    PARTED.store(read, Relaxed);
    read
}

/// The switch is on with the lists and the stamps and without the quiet ships' question: what `v3_register` stands on.
pub(crate) fn plain_lists() -> bool {
    mode() == ON && parts() & (QUIET | LISTS | STAMPS) == LISTS | STAMPS
}

/// The key stage is timed.
fn timed() -> bool {
    parts() & TIMED != 0
}

/// A pass begins (pathing thread, before its key stage): `keyed`, the turns go by key; `late`, its layout is announced
/// after the key stage.
pub(crate) fn pass_begin(keyed: bool, late: bool) {
    let mode = if keyed && ab::on(Change::PipeFar) { mode() } else { 0 };
    lists::pass_begin(mode, late);
    PASS_MODE.store(if parts() & QUIET != 0 { mode } else { 0 }, Relaxed);
    if mode != 0 {
        COUNTERS.passes.fetch_add(1, Relaxed);
    }
}

/// The running pass's mode for the quiet ships: 0 off, `VERIFY`, `ON`.
#[inline]
pub(crate) fn pass_mode() -> u32 {
    PASS_MODE.load(Relaxed)
}

/// The status row's fields (none while the switch is off).
pub(crate) fn fields(row: &mut Row) {
    let mode = mode();
    if mode == 0 {
        return;
    }
    let c = &COUNTERS;
    row.uint("far", mode);
    row.u64("far_passes", c.passes.load(Relaxed));
    row.uint("far_left", c.last_left.load(Relaxed));
    row.uint("far_groups", c.last_groups.load(Relaxed));
    row.u64("far_left_sum", c.left.load(Relaxed));
    row.u64("far_asked_sum", c.asked.load(Relaxed));
    lists::fields(row);
    timer::fields(row);
    third::fields(row);
    row.key("far_why");
    for (i, n) in c.why.iter().enumerate() {
        if i != 0 {
            row.append_text(":");
        }
        row.append_i64(n.load(Relaxed));
    }
    if mode == VERIFY {
        row.u64("far_checked", c.checked.load(Relaxed));
        row.u64("far_wrong", c.wrong.load(Relaxed));
        row.hex("far_wrong_at", c.wrong_at.load(Relaxed));
        row.u64("far_wrong_tick", c.wrong_tick.load(Relaxed));
    }
}

//! X4MP_OBSERVE_SPEED (default `2`, `stations`): a craft that looks at another one from behind takes that one's speed
//! from the simulation.
//!
//! X4's move "observe" (U::Path::ObserveBehaviour: the traffic police looking at a ship) flies to a place behind its
//! target, and "behind" is against the direction of the target's speed. Only a speed of exactly 0 has no direction: then
//! the craft stays behind along its own nose. X4 reads the speed from the copy that it publishes for the picture, and
//! that copy is each PC's own: far from a player a speed is published only when somebody asks. A ship that has parked
//! can keep the speed of its last flight in one PC's copy and have 0 in the other's, and the craft then flies to two
//! places.
//!
//! Here the simulation answers (`path_transforms::speed_read`): the bank that the ship's agent wrote last step, or X4's
//! live answer at the pass's time for an object without an agent. A speed nobody can tell is 0.
//!
//! 0: X4's own; 1: X4's own, and how often the simulation's was another is counted; 2: ours. The same value on every
//! client. A client that cannot put it in ends the session (`stations::refused`).
//! History: docs/native/history/observe_speed.md
mod answer;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Cell, Row};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_OBSERVE_SPEED";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's answer, the simulation's counted.
const COUNT: u32 = 1;
/// The simulation's answer.
const ON: u32 = 2;

/// X4's question for the speed of an object and its parents, live or published.
const SPEED_OF: u32 = 0x003d_ee20;
/// Its call in ObserveBehaviour's step (function 19).
static CALL: facts::Site = facts::Site::new(0x00ed_6efb, &[], None, SPEED_OF, SiteKind::Call, 0);

/// Our jump's bytes.
const PAGE: usize = 4096;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The call, patched.
static SITE: Site = Site::new();
/// Its jump (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's own.
fn read(text: &[u8]) -> u32 {
    match text {
        b"1" => COUNT,
        b"2" => ON,
        _ => 0,
    }
}

/// The switch.
fn mode() -> u32 {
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

/// A step begins (frame thread, no pathing pass runs): X4's call is ours before the first craft can ask, and still ours
/// later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if mode() != 0 => {
            answer::forget();
            ARMED.store(if arm() { 1 } else { 2 }, Relaxed);
        }
        1 if !SITE.owned() => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take the place of X4's answer, or lost it: the others go on with ours.
pub(crate) fn refused() -> bool {
    mode() == ON && ARMED.load(Relaxed) == 2
}

/// X4's call goes to `answer::speed_of` through a jump of ours; or false, and nothing is changed.
fn arm() -> bool {
    if SITE.installed() {
        return true;
    }
    let code = Code::of(answer::speed_of as answer::SpeedOf);
    SITE.aim_call(&CALL, c"observe_speed", None);
    let stub = STUB.get().or_else(|| Stub::near(&CALL, code, |start| SITE.reaches(start)));
    let Some(stub) = stub else { return false };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, c"observe_speed", Some(stub.code()));
    SITE.reaches(stub.code()) && SITE.install()
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    !SITE.installed() || SITE.restore()
}

/// The status row's fields: `os_armed` 1 ours, 2 refused; then `answer`'s.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("os_mode", mode()).uint("os_armed", ARMED.load(Relaxed));
    answer::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its three values, and nothing for any other text.
    #[test]
    fn the_switch_has_three_values() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"3", b"22"].map(read), [0, 0, COUNT, ON, 0, 0]);
    }
}

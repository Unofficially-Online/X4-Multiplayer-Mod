//! X4MP_PLOT_TRAFFIC (default `3`, `stations`): a change of a station's build plot lays the ways of the small traffic
//! round the station once, not once more with every change before it, and not at all when it moves nothing.
//!
//! X4 gives a zone a new traffic object when its build storage is put somewhere, and sets an end for the old one: it
//! starts nothing more, its craft fly home, then X4 takes it away. But the word that the storage has a new place
//! (0x831050) goes to exactly those old objects, and marks each to be switched off and on. Switched on again it has new
//! ways, and those have no end. So it stays, and the next change of the plot finds one more. Every one of them takes X4
//! half a second and more at a big station. X4 alone lets that run beside the game; here every PC waits for it, and
//! after some changes the players' games stood for ten seconds at each (`ended`).
//!
//! And X4 puts the storage somewhere at every size of the plot, also where it stands already: only the plot's near side
//! moves it. The menu's sliders send a size for each step of the mouse. A size that moves nothing leaves the station's
//! traffic alone (`still`).
//!
//! 0: X4's own; 1: X4's own, and what would be spared is counted; 2: `ended`; 3: both. The same value on every client. A
//! client that cannot put it in ends the session (`stations::refused`).
//! History: docs/native/history/plot_traffic.md
mod ended;
mod still;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Cell, Row, gate};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_PLOT_TRAFFIC";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's own, what would be spared counted.
const COUNT: u32 = 1;
/// Traffic objects with an end are not laid anew.
const ENDED: u32 = 2;
/// And a size that moves nothing leaves the traffic alone.
const STILL: u32 = 3;

/// X4's word to a zone's traffic that a component has a place.
const TELL: u32 = 0x0083_1050;
/// X4 puts a station's build storage behind the near side of its plot.
const PLACE: u32 = 0x007f_f060;

/// How many calls of X4's are ours.
const CALL_COUNT: usize = 4;
/// The first of them are the words, the last is the plot's.
const WORDS: usize = 3;
/// X4's calls that are ours: its word when a build storage was put at its place (0x3848d0), for the storage, for what is
/// built there and for the ship that holds that (the word's two other callers have a threshold of their own); and the
/// placing when a plot got a size (0x7fe600).
static CALLS: [facts::Site; CALL_COUNT] = [
    facts::Site::new(0x0038_49b6, &[], None, TELL, SiteKind::Call, 0),
    facts::Site::new(0x0038_4aaf, &[], None, TELL, SiteKind::Call, 0),
    facts::Site::new(0x0038_4b3e, &[], None, TELL, SiteKind::Call, 0),
    facts::Site::new(0x007f_e6cd, &[], None, PLACE, SiteKind::Call, 0),
];

/// Our jumps' bytes.
const PAGE: usize = 4096;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The calls, patched.
static SITES: [Site; CALL_COUNT] = [const { Site::new() }; CALL_COUNT];
/// Their jumps (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; CALL_COUNT] = [const { Cell::new(None) }; CALL_COUNT];

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's own.
fn read(text: &[u8]) -> u32 {
    match text {
        b"1" => COUNT,
        b"2" => ENDED,
        b"3" => STILL,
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

/// The frame thread, inside a step of a session: what X4 does here it does at the same step on every client.
fn in_step() -> bool {
    gate::active() && gate::boot_phase() == 3 && gate::tick() != 0 && gate::on_frame_thread()
}

/// A step begins (frame thread): X4's calls are ours before the first plot can change, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if mode() != 0 => {
            ended::forget();
            still::forget();
            let taken = (0..CALL_COUNT).all(call);
            if !taken {
                let _ = put_back();
            }
            ARMED.store(if taken { 1 } else { 2 }, Relaxed);
        }
        1 if !SITES.iter().all(Site::owned) => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take X4's calls, or lost them: its traffic would not be the others'.
pub(crate) fn refused() -> bool {
    mode() >= ENDED && ARMED.load(Relaxed) == 2
}

/// X4's call number `n` goes to ours through a jump of ours.
fn call(n: usize) -> bool {
    let (site, fact) = (&SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    site.aim_call(fact, c"plot_traffic", None);
    let code = match n {
        ..WORDS => Code::of(ended::tell as ended::Tell),
        _ => Code::of(still::place as still::Place),
    };
    let stub = STUBS[n].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUBS[n].set(Some(stub));
    site.aim_call(fact, c"plot_traffic", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// X4's calls as they were; false: one did not go back.
fn put_back() -> bool {
    SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.store(0, Relaxed);
    put_back()
}

/// The status row's fields: `pt_armed` 1 ours, 2 refused; then the parts'.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("pt_mode", mode()).uint("pt_armed", ARMED.load(Relaxed));
    ended::fields(row);
    still::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the values of the page are ours.
    #[test]
    fn the_switch() {
        assert_eq!([&b"0"[..], b"1", b"2", b"3", b"9", b""].map(read), [0, COUNT, ENDED, STILL, 0, 0]);
    }

    /// The words come first, the plot's call last.
    #[test]
    fn which_call_is_whose() {
        assert!(
            CALLS.iter().enumerate().all(|(n, call)| call.target == if n < WORDS { TELL } else { PLACE })
        );
    }
}

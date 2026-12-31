//! X4MP_WAKE_SPOT (default `2`, `stations`): a ship that wakes is given a free place by the same rule on every client.
//!
//! When something comes near a far ship, its attention rises, and X4 looks for a place where the ship stands in nothing
//! (Ship's function 701, Zone::GetSafePos). It looks only when the ship's parent is still the one in its view cache, so
//! that a ship that has just come into the zone stays where it came in. But the view cache is a client's own copy, and
//! two clients had different ones of a ship that had been far away for long. One of them looked, the other did not. The
//! look takes its direction from the thread's random word, so every ship after that one was pushed another way.
//!
//! Here the simulation answers (`answer`): a ship whose parent changed in this very step stays (and one without a parent,
//! which has no zone to look in), every other one gets its look. And each look draws from a word of its own ship and
//! step: no ship can turn another one's direction, and the caller's word stays as it was.
//!
//! The same goes for two things that touched for too long (5 s, some 30 s). From then on X4's physics step puts the
//! smaller one to a free place nearby, in every step until they are apart, two numbers of the step's common word each
//! time. A pair that only one client works out (it lies in a sector of its own) took numbers there that the others never
//! took, and of two pairs the first in X4's tree took the other's. Here each has a word of its own (`answer::apart`).
//!
//! 0: X4's own; 1: X4's own, and the ships that the two answers part are counted and named; 2: ours. The same value on
//! every client. A client that cannot put it in ends the session (`stations::refused`).
//! `published` watches the cause: whether the view cache of a ship that got another parent followed.
//! History: docs/native/history/wake_spot.md
mod answer;
mod changed;
mod published;

use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{self, Site, Stub};
use x4::{Address, Cell, Row, gate, image};

pub(super) use answer::{in_step, key_of};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_WAKE_SPOT";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// X4's answer, the other one counted.
const COUNT: u32 = 1;
/// Our answer.
const ON: u32 = 2;

/// X4's question whether the view cache holds a docking bay as the ship's parent.
const CACHED_BAY: u32 = 0x007c_fcb0;
/// X4's Zone::GetSafePos.
const SAFE_POS: u32 = 0x0083_5b80;
/// Their calls in Ship's function 701, and the look for one of two stuck things in the physics step (`XPhys::Scene::Step`).
static CALLS: [facts::Site; 3] = [
    facts::Site::new(0x007d_5366, &[], None, CACHED_BAY, SiteKind::Call, 0),
    facts::Site::new(0x007d_555e, &[], None, SAFE_POS, SiteKind::Call, 0),
    facts::Site::new(0x000b_b308, &[], None, SAFE_POS, SiteKind::Call, 0),
];
/// Between the first two: the branch around the look when the parent is not the view cache's.
const BRANCH: u32 = 0x007d_53a7;
/// It, and the same length of nothing: our answer stands in the first call.
const BRANCH_BYTES: [[u8; 6]; 2] =
    [[0x0f, 0x85, 0x09, 0x03, 0x00, 0x00], [0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00]];

/// Ship's change of its parent (function 624), and the tables that hold it: the spacesuit's, the ships' from the
/// smallest class to the largest, and the bare Ship's.
const CHANGE_PARENT: u32 = 0x007c_cdf0;
/// The tables.
const TABLES: [u32; 7] =
    [0x02b7_89b0, 0x02b7_d738, 0x02b7_feb8, 0x02b8_2440, 0x02b9_bff8, 0x02b9_9a88, 0x02b8_4a98];
/// The function's place in them.
const PLACE: u32 = 624 * size_of::<usize>() as u32;

/// Our jumps' bytes.
const PAGE: usize = 4096;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The calls, patched.
static SITES: [Site; CALLS.len()] = [const { Site::new() }; CALLS.len()];
/// Their jumps (kept across sessions).
static STUBS: [Cell<Option<Stub<PAGE>>>; CALLS.len()] = [const { Cell::new(None) }; CALLS.len()];
/// The branch is gone.
static BRANCHED: Cell<bool> = Cell::new(false);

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

/// A step begins (frame thread): X4's calls are ours before its first ship can wake, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if mode() != 0 => {
            let taken = arm();
            if !taken {
                let _ = put_back();
            }
            ARMED.store(if taken { 1 } else { 2 }, Relaxed);
        }
        1 if !owned() => ARMED.store(2, Relaxed),
        _ => {}
    }
    if ARMED.load(Relaxed) == 1 {
        published::step_begin(gate::tick());
    }
}

/// X4 was asked, outside a step's own changes, to write anew what it copies of the ship with this runtime ID, which hangs on
/// the object at `parent`: looked at as if it had just come there (`vc_asked`, `vc_left`).
pub(crate) fn watch(runtime: u64, parent: usize) {
    if ARMED.load(Relaxed) == 1 {
        published::watch(gate::tick(), runtime, parent);
    }
}

/// This client could not take the place of X4's answer, or lost it: the others go on with ours.
pub(crate) fn refused() -> bool {
    mode() == ON && ARMED.load(Relaxed) == 2
}

/// Everything ours, or false.
fn arm() -> bool {
    answer::forget();
    entries(true)
        && call(0, Code::of(answer::ask as answer::Ask))
        && call(1, Code::of(answer::look as answer::Look))
        && call(2, Code::of(answer::apart as answer::Look))
        && (mode() != ON || branch(true))
}

/// X4's call number `n` goes to `code` through a jump of ours.
fn call(n: usize, code: Code) -> bool {
    let (site, fact) = (&SITES[n], &CALLS[n]);
    if site.installed() {
        return true;
    }
    site.aim_call(fact, c"wake_spot", None);
    let stub = STUBS[n].get().or_else(|| Stub::near(fact, code, |start| site.reaches(start)));
    let Some(stub) = stub else { return false };
    STUBS[n].set(Some(stub));
    site.aim_call(fact, c"wake_spot", Some(stub.code()));
    site.reaches(stub.code()) && site.install()
}

/// The branch out (`gone`) or back.
fn branch(gone: bool) -> bool {
    if BRANCHED.get() == gone {
        return true;
    }
    let [x4, ours] = &BRANCH_BYTES;
    let (from, to) = if gone { (x4, ours) } else { (ours, x4) };
    let done = patch::cas_bytes(BRANCH, from, to);
    if done {
        BRANCHED.set(gone);
    }
    done
}

/// Every table's entry ours (`on`), or X4's again; false: one was somebody else's.
fn entries(on: bool) -> bool {
    let (x4, ours) =
        (image::address(CHANGE_PARENT), Code::of(changed::change_parent as changed::ChangeParent).address());
    let (from, to) = if on { (x4, ours) } else { (ours, x4) };
    TABLES.iter().fold(true, |all, table| {
        let entry = image::address(table + PLACE);
        let holds = entry.load_plain::<Address>();
        // on the way back an entry that never was ours stays as it is
        (holds == to || !on && holds != from || patch::swap_entry(entry, from, to)) && all
    })
}

/// All of it is still ours.
fn owned() -> bool {
    let ours = Code::of(changed::change_parent as changed::ChangeParent).address();
    SITES.iter().all(Site::owned)
        && TABLES.iter().all(|table| image::address(table + PLACE).load_plain::<Address>() == ours)
        && (!BRANCHED.get() || image::address(BRANCH).load_plain::<[u8; 6]>() == BRANCH_BYTES[1])
}

/// X4's code as it was; false: something did not go back.
fn put_back() -> bool {
    // the branch first: without it X4's own answer to the first call is not the whole one
    let back = branch(false);
    let calls = SITES.iter().fold(back, |back, site| (!site.installed() || site.restore()) && back);
    entries(false) && calls
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    if ARMED.swap(0, Relaxed) == 0 {
        return true;
    }
    put_back()
}

/// The status row's fields: `ws_armed` 1 ours, 2 refused; then `answer`'s and `published`'s.
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    row.uint("ws_mode", mode()).uint("ws_armed", ARMED.load(Relaxed));
    answer::fields(row);
    published::fields(row);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its three values, and nothing for any other text.
    #[test]
    fn the_switch_has_three_values() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"3", b"22"].map(read), [0, 0, COUNT, ON, 0, 0]);
    }

    /// The branch out and back has one length, inside one block of 16 bytes: one write each.
    #[test]
    fn the_branch_is_one_write() {
        let [x4, ours] = BRANCH_BYTES;
        assert_eq!(x4.len(), ours.len());
        assert_eq!(BRANCH / 16, (BRANCH + x4.len() as u32 - 1) / 16);
        // it leads past the look
        let to = BRANCH + 6 + u32::from_le_bytes([x4[2], x4[3], x4[4], x4[5]]);
        assert!(to > CALLS[1].rva);
    }
}

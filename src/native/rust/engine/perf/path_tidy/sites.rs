//! The three functions of X4 this module stands in front of: the path search, what takes a place out of the map of
//! gates again, and the script action "move to", which asks for most of the paths. And the two X4 takes a place out
//! with. The first bytes of all five are the same on 9.00 and 634655.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::hook::Code;
use x4::{Cell, gate, image, mem};

use super::super::entries::Entries;
use super::asked::{self, Question};
use super::index::Unlink;
use super::{COMPARED, CUT, now, tidy};

/// The path search: the map, where the path goes, from, to, with highways, with every place on the way, three filters
/// (0: none). How long the path is.
pub(super) type Search = extern "C" fn(usize, usize, usize, usize, u64, u64, usize, usize, usize) -> f32;
/// A place taken out of the map: the map, the place's number.
pub(super) type Remove = extern "C" fn(usize, u64);
/// "Move to": the action, where what it began goes, the script's state, its frame, a byte. Answers the second.
pub(super) type MoveTo = extern "C" fn(usize, usize, usize, usize, u64) -> usize;
/// Connections with a place at one end out of the row, which closes up: the row, where the place's number is. How
/// many there were.
type CloseUp = extern "C" fn(usize, usize) -> usize;

/// Entries that are ours.
const ENTRIES: usize = 3;
/// All of them, a bit each.
const ALL: u32 = (1 << ENTRIES) - 1;
/// The search, the taking out, "move to"; then the row closing up and an entry leaving its tree, which are only
/// called. The first 16 bytes, SHA-256.
const PINS: [(u32, &CStr); ENTRIES + 2] = [
    (0x5c97e0, c"b4ff3d1f554edf8c636e697e9856a8553723501bc25e650503f0ae795404b727"),
    (0x672560, c"8d1c3233747826d91bdb37e6e4b9f26b242853d22eed392650b74eef52de7444"),
    (0x109c1a0, c"c7aac4f2213af2f3a9b2c10e768a804d20e24c60637edf2ddb08e679e705a920"),
    (0x6985c0, c"45d5d7567191a49e04553097c926e0ccb662eb76c01b70d4aebb6908710cf802"),
    (0xb2cf0, c"4b98801baa096237676ef87af56b22f8814bc4ed9487f2ad93c085a34b91898b"),
];
/// Whole instructions at their beginnings: the stack kept and one register stored; one register stored; the same.
const STOLEN: [usize; ENTRIES] = [7, 5, 5];

/// X4's own functions.
#[derive(Clone, Copy)]
struct X4 {
    /// The search.
    search: Search,
    /// "Move to".
    move_to: MoveTo,
    /// The taking out.
    taking_out: TakingOut,
}

/// What X4 takes a place out of the map with.
#[derive(Clone, Copy)]
pub(super) struct TakingOut {
    /// The whole.
    pub(super) whole: Remove,
    /// The row closing up.
    pub(super) close_up: CloseUp,
    /// An entry leaving its tree.
    pub(super) unlink: Unlink,
}

/// Made once.
static HOOKS: Cell<Option<(Entries<ENTRIES>, X4)>> = Cell::new(None);
/// A bit for each entry that is ours.
static INSTALLED: AtomicU32 = AtomicU32::new(0);
/// Refused installations: after the first one nothing is tried again.
static REFUSED: AtomicU32 = AtomicU32::new(0);

/// The entries that are ours: `ALL`.
pub(super) fn installed() -> u32 {
    INSTALLED.load(Relaxed)
}

/// Refusals.
pub(super) fn refused() -> u32 {
    REFUSED.load(Relaxed)
}

/// X4's own; only called behind an entry that is ours.
fn x4() -> X4 {
    HOOKS.get().expect("path_tidy page").1
}

/// In the place of X4's search.
#[allow(clippy::too_many_arguments)]
#[rustfmt::skip]
extern "C" fn search(
    map: usize, out: usize, from: usize, to: usize, highways: u64, all: u64, faction: usize, own: usize, known: usize,
) -> f32 {
    let question = Question { map, out, from, to, highways, all, filters: [faction, own, known] };
    let counted = now() != 0 && gate::on_frame_thread();
    if counted { asked::answer(x4().search, &question) } else { question.put(x4().search) }
}

/// In the place of X4's taking out.
extern "C" fn remove(map: usize, place: u64) {
    let x4 = x4().taking_out;
    if now() == 0 || !gate::on_frame_thread() {
        return (x4.whole)(map, place);
    }
    match now() {
        CUT => tidy::direct(&x4, map, place),
        COMPARED => tidy::compared(&x4, map, place),
        _ => tidy::counted(&x4, map, place),
    }
}

/// In the place of X4's "move to".
extern "C" fn move_to(action: usize, out: usize, state: usize, frame: usize, again: u64) -> usize {
    let own = x4().move_to;
    if now() == 0 || !gate::on_frame_thread() {
        return own(action, out, state, frame, again);
    }
    asked::moving(|| own(action, out, state, frame, again))
}

/// The page made, X4's functions checked.
fn prepare() -> Option<(Entries<ENTRIES>, X4)> {
    let known = PINS.iter().all(|&(rva, digest)| {
        image::mapped(rva)
            && image::address(rva).read::<[u8; 16]>().is_some_and(|bytes| mem::hash_ok(&bytes, digest))
    });
    if !known {
        return None;
    }
    let codes = [Code::of(search as Search), Code::of(remove as Remove), Code::of(move_to as MoveTo)];
    let [ours @ .., close_up, unlink] = PINS.map(|(rva, _)| rva);
    let entries = Entries::prepare(ours, STOLEN, codes)?;
    let x4 = X4 {
        search: entries.own(0)?.as_c_fn()?,
        move_to: entries.own(2)?.as_c_fn()?,
        taking_out: TakingOut {
            whole: entries.own(1)?.as_c_fn()?,
            close_up: image::address(close_up).as_c_fn()?,
            unlink: image::address(unlink).as_c_fn()?,
        },
    };
    Some((entries, x4))
}

/// The jumps in (frame thread, between two steps); false when X4 is not as known: then nothing of ours runs.
pub(super) fn install() -> bool {
    if installed() == ALL {
        return true;
    }
    if refused() != 0 {
        return false;
    }
    if HOOKS.get().is_none() {
        HOOKS.set(prepare());
    }
    let done = HOOKS.get().is_some_and(|(entries, _)| entries.exchange(&INSTALLED, true));
    if !done {
        REFUSED.fetch_add(1, Relaxed);
        put_back();
    }
    done
}

/// X4's bytes back.
pub(super) fn put_back() -> bool {
    installed() == 0 || HOOKS.get().is_some_and(|(entries, _)| entries.exchange(&INSTALLED, false))
}

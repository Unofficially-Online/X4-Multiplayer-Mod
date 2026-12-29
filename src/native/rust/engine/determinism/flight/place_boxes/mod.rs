//! X4MP_PLACE_BOXES (default `1`, `stations`): a free place does not depend on the places looked for before it.
//!
//! X4 looks for a free place (Sector::GetSafePos, Zone::GetSafePos) with a list of boxes that nothing may stand in. A
//! sector keeps its list from the first look to the end of the game: highways and regions, which never move. The
//! solver takes the first box that is in the way, and every box it takes goes to the end of the list. So the kept
//! list has the order of all looks so far. A client that joined later begins with a list of its own, and where two
//! boxes lie across each other the next ship of a script stands somewhere else there. The same goes for a client
//! that looked for a place of its own, and for a sector that one client worked out alone.
//!
//! Here the boxes are put in order before each look, by the numbers the place depends on and nothing else
//! (`ORDER`): it matters which boxes there are, not who came first. That holds for a zone's list too, which has its
//! ships in the order of their coming. So X4 finds another place than it would without us wherever two boxes lie
//! across each other, in every game, the same one on every client.
//!
//! 0: X4's own; 1: ours. The same value on every client. A client that cannot put it in ends the session
//! (`stations::refused`).
//! History: docs/native/history/place_boxes.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::c::slice_mut;
use x4::data::safe_pos::function::SOLVE;
use x4::data::safe_pos::proposed::{
    BOX_CENTRE, BOX_POSITION, BOX_RADIUS, BOX_ROTATION_ROW0, BOX_ROTATION_ROW1, BOX_ROTATION_ROW2, BOX_SIZE,
};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, gate, image, lockstep};

use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_PLACE_BOXES";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;

/// X4's solver: where the list stands (its begin and its end), the point (read and written), the radius, the direction;
/// on the stack five more, handed on as they are.
type Solve = extern "C" fn(usize, usize, f32, usize, u64, u64, u64, u64, u64);

/// Every call of the solver in X4: the look in a sector, the one that goes round its highways, the look in a zone.
static CALLS: [facts::Site; 3] = [
    facts::Site::new(0x0078_70ae, &[], None, SOLVE.rva, SiteKind::Call, 0),
    facts::Site::new(0x0078_75c6, &[], None, SOLVE.rva, SiteKind::Call, 0),
    facts::Site::new(0x0083_7179, &[], None, SOLVE.rva, SiteKind::Call, 0),
];

/// Our jump's bytes.
const PAGE: usize = 4096;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The calls, patched.
static SITES: [Site; CALLS.len()] = [const { Site::new() }; CALLS.len()];
/// The jump they all go through (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// Looks for a free place.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// Looks whose list had another order.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// The longest list.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// The last look in a step: the step, the boxes, where it began and what it found (`sum`).
static LAST: Cell<[u64; 4]> = Cell::new([0; 4]);

/// The switch; unset (no build of ours: the native Linux X4) is X4's own.
fn requested() -> bool {
    let known = SWITCHED.load(Relaxed);
    if known != UNREAD {
        return known != 0;
    }
    let mut text = [0; 8];
    let length = switches::setting(SWITCH, &mut text) as usize;
    let value = text.get(..length) == Some(&b"1"[..]);
    SWITCHED.store(value.into(), Relaxed);
    value
}

/// A step begins (frame thread): the calls are ours before its first look, and still ours later.
pub(crate) fn step_begin() {
    match ARMED.load(Relaxed) {
        0 if requested() => {
            let is_taken = arm();
            if !is_taken {
                let _ = put_back();
            }
            ARMED.store(if is_taken { 1 } else { 2 }, Relaxed);
        }
        1 if !SITES.iter().all(Site::owned) => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take the calls, or lost one: the others go on with ours.
pub(crate) fn refused() -> bool {
    requested() && ARMED.load(Relaxed) == 2
}

/// Every call ours, or false.
fn arm() -> bool {
    for (site, fact) in SITES.iter().zip(&CALLS).filter(|(site, _)| !site.installed()) {
        site.aim_call(fact, c"place_boxes", None);
    }
    let reached = |start: Code| SITES.iter().all(|site| site.reaches(start));
    let stub = STUB.get().or_else(|| Stub::near(&CALLS[0], Code::of(solve as Solve), reached));
    let Some(stub) = stub else { return false };
    STUB.set(Some(stub));
    SITES.iter().zip(&CALLS).all(|(site, fact)| {
        if site.installed() {
            return true;
        }
        site.aim_call(fact, c"place_boxes", Some(stub.code()));
        site.reaches(stub.code()) && site.install()
    })
}

/// X4's calls as they were; false: one did not go back.
fn put_back() -> bool {
    SITES.iter().fold(true, |back, site| (!site.installed() || site.restore()) && back)
}

/// At the gate's stop.
pub(crate) fn restore() -> bool {
    ARMED.swap(0, Relaxed) == 0 || put_back()
}

/// A box as X4 keeps it: half its size, its middle, its radius, nothing, its place and how it is turned.
type Shape = [u8; BOX_SIZE as usize];

/// The numbers of a box the found place depends on, in the order they are compared: where it stands, half its size, its
/// middle, its radius, how it is turned. Where it stands comes first: ships of one model are alike in all but that.
/// Left out are the fourth numbers of the first three (X4 copies them from what stood there before, unlike on two
/// clients, and the solver sets or drops them) and what lies behind the radius (the solver never reads it).
const ORDER: [usize; 22] = {
    const ROWS: [(usize, usize); 7] = [
        (BOX_POSITION, 3),
        (0, 3),
        (BOX_CENTRE, 3),
        (BOX_RADIUS, 1),
        (BOX_ROTATION_ROW0, 4),
        (BOX_ROTATION_ROW1, 4),
        (BOX_ROTATION_ROW2, 4),
    ];
    let mut order = [0; 22];
    let (mut n, mut row) = (0, 0);
    while row < ROWS.len() {
        let mut lane = 0;
        while lane < ROWS[row].1 {
            order[n] = ROWS[row].0 + lane * size_of::<f32>();
            n += 1;
            lane += 1;
        }
        row += 1;
    }
    assert!(n == order.len());
    order
};

/// The numbers of `ORDER`, each as its bits: any order will do that is the same everywhere.
fn numbers(shape: &Shape) -> impl Iterator<Item = u32> {
    ORDER.iter().map(|&at| u32::from_le_bytes([shape[at], shape[at + 1], shape[at + 2], shape[at + 3]]))
}

/// The boxes in the one order that depends on nothing but them; false: they had it.
fn put_in_order(shapes: &mut [Shape]) -> bool {
    if shapes.is_sorted_by(|one, next| numbers(one).le(numbers(next))) {
        return false;
    }
    shapes.sort_unstable_by(|one, other| numbers(one).cmp(numbers(other)));
    true
}

/// A point's three numbers in one.
fn sum(point: usize) -> u64 {
    let at = |n: usize| u64::from(Address::new(point).offset(n * size_of::<f32>()).load_plain::<u32>());
    (0..3).fold(0, |sum, n| lockstep::mix(sum ^ at(n)))
}

/// In the place of X4's calls: the boxes in order, then X4's solver. The list is the sector's own or one of this call,
/// and the solver itself moves its boxes about: so may we, on the same thread.
#[allow(clippy::too_many_arguments)]
#[rustfmt::skip]
extern "C" fn solve(
    list: usize, point: usize, radius: f32, direction: usize, a5: u64, a6: u64, a7: u64, a8: u64, a9: u64,
) {
    let word = |n: usize| Address::new(list).offset(n * size_of::<usize>()).load_plain::<usize>();
    let (begin, end) = (word(0), word(1));
    let count = end.saturating_sub(begin) / size_of::<Shape>();
    if put_in_order(slice_mut(Address::new(begin).as_c().cast::<Shape>(), count)) {
        MOVED.fetch_add(1, Relaxed);
    }
    LOOKS.fetch_add(1, Relaxed);
    LONGEST.fetch_max(count as u64, Relaxed);
    let is_in_step = gate::active() && gate::boot_phase() == 3 && gate::tick() != 0 && gate::on_frame_thread();
    let began = if is_in_step { sum(point) } else { 0 };
    if let Some(x4s) = image::address(SOLVE.rva).as_c_fn::<Solve>() {
        x4s(list, point, radius, direction, a5, a6, a7, a8, a9);
    }
    if is_in_step {
        LAST.set([gate::tick(), count as u64, began, sum(point)]);
    }
}

/// The status row's fields: `pb_armed` 1 ours, 2 refused; the looks; those whose list had another order; the longest
/// list; the last look in a step as step:boxes:where it began:what it found (began alike and found unlike: the list).
pub(crate) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    row.uint("pb_armed", ARMED.load(Relaxed)).u64("pb_looks", LOOKS.load(Relaxed));
    row.u64("pb_moved", MOVED.load(Relaxed)).u64("pb_longest", LONGEST.load(Relaxed));
    let [step, count, began, found] = LAST.get();
    row.u64("pb_last", step);
    row.append_text(":");
    row.append_u64(count);
    for sum in [began, found] {
        row.append_text(":");
        row.append_hex64(sum);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box of model `model` that stands at `x`, with `left` in every byte no place depends on.
    fn shape(x: f32, model: f32, left: u8) -> Shape {
        let mut shape = [left; size_of::<Shape>()];
        for at in ORDER {
            shape[at..at + 4].copy_from_slice(&model.to_le_bytes());
        }
        shape[BOX_POSITION..BOX_POSITION + 4].copy_from_slice(&x.to_le_bytes());
        shape
    }

    /// Where the boxes stand, one after the other, and their models.
    fn places<const N: usize>(shapes: &[Shape; N]) -> [(f32, f32); N] {
        shapes.map(|shape| {
            let at = |at: usize| f32::from_le_bytes([shape[at], shape[at + 1], shape[at + 2], shape[at + 3]]);
            (at(BOX_POSITION), at(BOX_RADIUS))
        })
    }

    /// Left out are the fourth numbers of the half size, the middle and the place, and the three behind the radius.
    #[test]
    fn what_is_left_out() {
        let left = (0..size_of::<Shape>()).step_by(4).filter(|at| !ORDER.contains(at));
        assert!(left.eq([0x0c, 0x1c, 0x24, 0x28, 0x2c, 0x3c]));
    }

    /// A list's order is that of its boxes, whatever was looked for before.
    #[test]
    fn one_order_after_any_history() {
        let mut list = [3.0, 1.0, 4.0, 1.0, 5.0].map(|x| shape(x, 7.0, 0));
        assert!(put_in_order(&mut list));
        let fresh = places(&list);
        assert_eq!(fresh.map(|(x, _)| x), [1.0, 1.0, 3.0, 4.0, 5.0]);
        assert!(!put_in_order(&mut list), "in order already");
        // the solver takes one box after the other to the end
        for (taken, end) in [(0, 4), (2, 3), (1, 2), (0, 1)] {
            list.swap(taken, end);
        }
        assert!(put_in_order(&mut list));
        assert_eq!(places(&list), fresh);
    }

    /// Two ships of one model are told apart by where they stand, not by what X4 left between their numbers.
    #[test]
    fn what_was_left_there_does_not_count() {
        let mut here = [shape(2.0, 7.0, 0xff), shape(1.0, 7.0, 0), shape(1.5, 8.0, 3)];
        let mut there = [shape(1.0, 7.0, 0xff), shape(1.5, 8.0, 0), shape(2.0, 7.0, 1)];
        put_in_order(&mut here);
        put_in_order(&mut there);
        assert_eq!(places(&here), places(&there));
        assert_eq!(places(&here), [(1.0, 7.0), (1.5, 8.0), (2.0, 7.0)]);
        // alike in all that counts: they stay as they are
        let mut alike = [shape(1.0, 7.0, 9), shape(1.0, 7.0, 0)];
        assert!(!put_in_order(&mut alike));
    }

    /// Nothing to stand in the way, and one box: both are in order.
    #[test]
    fn short_lists() {
        assert!(!put_in_order(&mut []));
        assert!(!put_in_order(&mut [shape(1.0, 2.0, 3)]));
    }
}

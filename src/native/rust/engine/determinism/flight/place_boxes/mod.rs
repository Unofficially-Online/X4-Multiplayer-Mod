//! X4MP_PLACE_BOXES (default `3`, `stations`): a free place does not depend on the places looked for before it.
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
//! X4 cuts a highway into boxes of about 5 km, and only the stretch that lies in some bounds: for a sector 50 km round
//! the place of its FIRST look, for a zone the zone's bounds as they were at ITS first look. The boxes are cut from
//! where that stretch begins. So with another first look every box has other last digits, some millimetres, or stands
//! hundreds of metres along the highway, or is not there. A client that worked a sector out alone had another first
//! look than the others (rows 186 and 198 of the sharing work), and so has one that joined later. Here every list gets
//! the whole of each highway (`pieces`): one way to cut it, whoever looks first, and wherever.
//!
//! And X4 works a highway's points out from where the highway's frame lies, which is next to the player this client shows, or
//! where it was left. The numbers have some seven digits, so another frame gives other last ones. And it adds where the
//! highway was PUBLISHED last: since then the frame may have gone on with a player, and all boxes of that highway stand off by
//! as much, for as long as the game runs. MEASURED (row 198, boxes198-0571, with whole highways already): in nine of nine
//! looks in zones that X4 had made for ships the boxes of highways stood otherwise on one client, always player 1's;
//! in one zone by the last digits, in three others each highway by a length of its own of 670 to 780 m. The zone stood alike
//! on all. Now a highway is cut from a stand-in, whose frame lies at the beginning of its way, and whose place X4 works out
//! at once (`sector_owner::road_to_cut`).
//!
//! 0: X4's own; 1: the order; 2: the order and whole highways; 3: these from the beginning. The same value on every
//! client. A client that cannot put it in ends the session (`stations::refused`).
//! History: docs/native/history/place_boxes.md
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::c::{slice, slice_mut};
use x4::data::safe_pos::function::SOLVE;
use x4::data::safe_pos::proposed::{
    BOX_CENTRE, BOX_POSITION, BOX_RADIUS, BOX_ROTATION_ROW0, BOX_ROTATION_ROW1, BOX_ROTATION_ROW2, BOX_SIZE,
};
use x4::facts::{self, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Address, Cell, Row, float, gate, image, lockstep, math};

use crate::perf::sector_owner::{self, boxes};
use crate::perf::switches;

/// The switch.
const SWITCH: &CStr = c"X4MP_PLACE_BOXES";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// The switch's value for whole highways too,
const WHOLE: u32 = 2;
/// and for whole ones that are cut from the beginning of their way, wherever their frame lies.
const LAID: u32 = 3;

/// X4's solver: where the list stands (its begin and its end), the point (read and written), the radius, the direction;
/// on the stack five more, handed on as they are.
type Solve = extern "C" fn(usize, usize, f32, usize, u64, u64, u64, u64, u64);

/// Every call of the solver in X4: the look in a sector, the one that goes round its highways, the look in a zone.
static CALLS: [facts::Site; 3] = [
    facts::Site::new(0x0078_70ae, &[], None, SOLVE.rva, SiteKind::Call, 0),
    facts::Site::new(0x0078_75c6, &[], None, SOLVE.rva, SiteKind::Call, 0),
    facts::Site::new(0x0083_7179, &[], None, SOLVE.rva, SiteKind::Call, 0),
];

/// X4's cutting of a highway: the highway, the list its boxes go to, the sector or zone they are for, the bounds.
type Cut = extern "C" fn(usize, usize, usize, usize);
/// The question it asks the bounds for each point of the highway, 5 km apart (how the point lies): does it lie in them?
type Holds = extern "C" fn(usize, usize) -> u8;
/// Its address.
const CUT: u32 = 0x005f_7ef0;
/// The question's place in the table of the bounds.
const HOLDS: usize = size_of::<usize>();

/// Every call of it in X4: a sector's list, a zone's list.
static CUTS: [facts::Site; 2] = [
    facts::Site::new(0x0078_6ff4, &[], None, CUT, SiteKind::Call, 0),
    facts::Site::new(0x0083_6d79, &[], None, CUT, SiteKind::Call, 0),
];

/// Our jumps' bytes.
const PAGE: usize = 4096;

/// The switch, read once.
static SWITCHED: AtomicU32 = AtomicU32::new(UNREAD);
/// 0: not tried in this session; 1: ours; 2: refused, or something was changed since.
static ARMED: AtomicU32 = AtomicU32::new(0);
/// The calls, patched.
static SITES: [Site; CALLS.len()] = [const { Site::new() }; CALLS.len()];
/// The jump they all go through (kept across sessions).
static STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);
/// The calls that cut a highway, patched,
static CUT_SITES: [Site; CUTS.len()] = [const { Site::new() }; CUTS.len()];
/// and their jump.
static CUT_STUB: Cell<Option<Stub<PAGE>>> = Cell::new(None);

/// Looks for a free place.
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// Looks whose list had another order.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// The longest list.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Highways put into lists whole.
static HIGHWAYS: AtomicU64 = AtomicU64::new(0);
/// Points of them that X4's own bounds would have left out.
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);
/// Highways X4 would have given no box, whole as they are, and that got theirs at the second try,
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// and those that got none then either.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Highways cut from a stand-in,
static STOOD_IN: AtomicU64 = AtomicU64::new(0);
/// those of them whose middle X4 would have had elsewhere,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// and by how many millionths of a metre the worst.
static ELSEWHERE_UM: AtomicU64 = AtomicU64::new(0);
/// The last look in a step: the step, the boxes, where it began and what it found (`sum`).
static LAST: Cell<[u64; 4]> = Cell::new([0; 4]);

/// The switch's value for its text; unset (no build of ours: the native Linux X4) is X4's own.
fn read(text: &[u8]) -> u32 {
    match text {
        b"1" => 1,
        b"2" => WHOLE,
        b"3" => LAID,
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

/// Ours is wanted.
fn requested() -> bool {
    mode() != 0
}

/// The calls that cut a highway, if they are wanted.
fn cut_sites() -> &'static [Site] {
    if mode() >= WHOLE { &CUT_SITES } else { &[] }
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
        1 if !SITES.iter().chain(cut_sites()).all(Site::owned) => ARMED.store(2, Relaxed),
        _ => {}
    }
}

/// This client could not take the calls, or lost one: the others go on with ours.
pub(crate) fn refused() -> bool {
    requested() && ARMED.load(Relaxed) == 2
}

/// Every call ours, or false.
fn arm() -> bool {
    take(&SITES, &CALLS, &STUB, Code::of(solve as Solve))
        && take(cut_sites(), &CUTS, &CUT_STUB, Code::of(pieces as Cut))
}

/// The `sites` at the `facts` call `ours` through one jump; false: one does not.
fn take(sites: &[Site], facts: &'static [facts::Site], jump: &Cell<Option<Stub<PAGE>>>, ours: Code) -> bool {
    let Some(first) = facts.first().filter(|_| !sites.is_empty()) else { return true };
    for (site, fact) in sites.iter().zip(facts).filter(|(site, _)| !site.installed()) {
        site.aim_call(fact, c"place_boxes", None);
    }
    let reached = |start: Code| sites.iter().all(|site| site.reaches(start));
    let stub = jump.get().or_else(|| Stub::near(first, ours, reached));
    let Some(stub) = stub else { return false };
    jump.set(Some(stub));
    sites.iter().zip(facts).all(|(site, fact)| {
        if site.installed() {
            return true;
        }
        site.aim_call(fact, c"place_boxes", Some(stub.code()));
        site.reaches(stub.code()) && site.install()
    })
}

/// X4's calls as they were; false: one did not go back.
fn put_back() -> bool {
    let sites = SITES.iter().chain(&CUT_SITES);
    sites.fold(true, |back, site| (!site.installed() || site.restore()) && back)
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

/// Bounds of ours for one highway, as X4 sees them: a table, then what is ours.
#[repr(C)]
struct Whole {
    /// `EVERYWHERE`: whatever X4 asks of the bounds, the answer is `everywhere`.
    _table: *const [Holds; 2],
    /// X4's own bounds, asked too, to count what they would have left out; 0: not asked.
    x4s: usize,
    /// How many points X4 has asked for,
    asked: Cell<u32>,
    /// and the one that does not lie in the bounds (the first is 1); 0: all do.
    ends: u32,
}

/// The table of bounds that hold everything.
static EVERYWHERE: [Holds; 2] = [everywhere; 2];

/// Yes: the point lies in the bounds, unless it is the one they end at.
extern "C" fn everywhere(own: usize, point: usize) -> u8 {
    // X4 hands back what `whole` gave it, and that lives as long as its call.
    let Some(own) = slice(Address::new(own).as_c().cast::<Whole>(), 1).first() else { return 1 };
    let bounds = Address::new(own.x4s);
    if !bounds.is_null() {
        let x4s = bounds.load_plain::<Address>().offset(HOLDS).load_plain::<Address>();
        if x4s.as_c_fn::<Holds>().is_some_and(|x4s| x4s(own.x4s, point) == 0) {
            LEFT_OUT.fetch_add(1, Relaxed);
        }
    }
    own.asked.set(own.asked.get() + 1);
    u8::from(own.asked.get() != own.ends)
}

/// How many millionths of a metre lie between two places; None: they are the same to the last bit.
fn between([one, other]: [[f32; 3]; 2]) -> Option<u64> {
    let away = one.iter().zip(&other).map(|(one, other)| f64::from(*one) - f64::from(*other));
    let square: f64 = away.map(|own| own * own).sum();
    (one.map(f32::to_bits) != other.map(f32::to_bits)).then(|| float::to_u64_c(math::sqrt(square) * 1e6))
}

/// In the place of X4's calls: the whole highway is cut, and from what stands in for it.
extern "C" fn pieces(highway: usize, list: usize, space: usize, bounds: usize) {
    let is_cut = mode() >= LAID
        && sector_owner::road_to_cut(Address::new(highway), Address::new(space), |own, middles| {
            STOOD_IN.fetch_add(1, Relaxed);
            if let Some(um) = between(middles) {
                ELSEWHERE.fetch_add(1, Relaxed);
                ELSEWHERE_UM.fetch_max(um, Relaxed);
            }
            whole(own.value(), list, space, bounds);
        })
        .is_some();
    if !is_cut {
        whole(highway, list, space, bounds);
    }
}

/// A highway is cut from its beginning to its end, whatever the bounds are.
///
/// X4 closes a stretch that goes to the highway's end only at a point PAST the end. If the highway is a whole number of
/// 5 km long, its points may stop at the end itself, and it gets no box at all. Then it is cut once more, with bounds that
/// end at that last point: X4 closes the stretch there. A highway under 5 km has two points and never a box.
fn whole(highway: usize, list: usize, space: usize, bounds: usize) {
    let Some(x4s) = image::address(CUT).as_c_fn::<Cut>() else { return };
    let boxes = || {
        let [begin, end] = Address::new(list).load_plain::<[usize; 2]>();
        end.wrapping_sub(begin)
    };
    let cut = |x4s_bounds: usize, ends: u32| {
        let own = Whole { _table: &raw const EVERYWHERE, x4s: x4s_bounds, asked: Cell::new(0), ends };
        let before = boxes();
        x4s(highway, list, space, (&raw const own) as usize);
        (own.asked.get(), boxes() != before)
    };
    HIGHWAYS.fetch_add(1, Relaxed);
    let (asked, any) = cut(bounds, 0);
    if any || asked < 2 {
        return;
    }
    if cut(0, asked).1 {
        AGAIN.fetch_add(1, Relaxed);
    } else if asked > 2 {
        NONE.fetch_add(1, Relaxed);
    }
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
    if is_in_step && boxes::is_watched() {
        let shapes = slice_mut(Address::new(begin).as_c().cast::<Shape>(), count);
        shapes.iter().for_each(|shape| boxes::stands(numbers(shape)));
    }
    if let Some(x4s) = image::address(SOLVE.rva).as_c_fn::<Solve>() {
        x4s(list, point, radius, direction, a5, a6, a7, a8, a9);
    }
    if is_in_step {
        LAST.set([gate::tick(), count as u64, began, sum(point)]);
    }
}

/// The status row's fields: `pb_armed` 1 ours, 2 refused; the looks; those whose list had another order; the longest
/// list; highways put into lists whole, and the points of them X4 would have left out, 5 km apart (each PC's own: a list is
/// made at the first look there); those that got their boxes at the second try, and those of 5 km and more without one all
/// the same (0 wanted); highways cut from a stand-in, those of them whose middle X4 would have had elsewhere, and by how
/// many millionths of a metre the worst (each PC's own; above 0 the case was there); the last look in a step as
/// step:boxes:where it began:what it found (began alike and found unlike: the list).
pub(crate) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    row.uint("pb_armed", ARMED.load(Relaxed)).u64("pb_looks", LOOKS.load(Relaxed));
    row.u64("pb_moved", MOVED.load(Relaxed)).u64("pb_longest", LONGEST.load(Relaxed));
    row.u64("pb_highways", HIGHWAYS.load(Relaxed)).u64("pb_left_out", LEFT_OUT.load(Relaxed));
    row.u64("pb_again", AGAIN.load(Relaxed)).u64("pb_none", NONE.load(Relaxed));
    row.u64("pb_stood_in", STOOD_IN.load(Relaxed)).u64("pb_elsewhere", ELSEWHERE.load(Relaxed));
    row.u64("pb_elsewhere_um", ELSEWHERE_UM.load(Relaxed));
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

    /// X4's bounds hold what they hold; ours hold every point, and count what X4's would have left out.
    #[test]
    fn bounds_that_hold_everything() {
        extern "C" fn near(own: usize, point: usize) -> u8 {
            let at = |of: usize, n: usize| Address::new(of).offset(n * size_of::<usize>()).load_plain::<usize>();
            u8::from(at(point, 0) <= at(own, 1))
        }
        let table: [Holds; 2] = [everywhere, near];
        let x4s = [(&raw const table) as usize, 50];
        let bounds = |x4s: usize, ends: u32| Whole { _table: &raw const EVERYWHERE, x4s, asked: Cell::new(0), ends };
        let ask = |own: &Whole, far: usize| EVERYWHERE[1](core::ptr::from_ref(own) as usize, (&raw const far) as usize);
        let before = LEFT_OUT.load(Relaxed);
        let own = bounds((&raw const x4s) as usize, 0);
        assert_eq!((ask(&own, 10), LEFT_OUT.load(Relaxed) - before), (1, 0));
        assert_eq!((ask(&own, 51), LEFT_OUT.load(Relaxed) - before, own.asked.get()), (1, 1, 2));
        // the second try: the last point alone lies outside, and X4's bounds are not asked again
        let own = bounds(0, 3);
        assert_eq!([10, 51, 52].map(|far| ask(&own, far)), [1, 1, 0]);
        assert_eq!(LEFT_OUT.load(Relaxed) - before, 1);
    }

    /// The switch's values.
    #[test]
    fn the_switch() {
        assert_eq!([&b""[..], b"0", b"1", b"2", b"3", b"4", b"12"].map(read), [0, 0, 1, WHOLE, LAID, 0, 0]);
    }

    /// Alike to the last bit, or how far apart.
    #[test]
    fn how_far_apart() {
        let here = [40_000.0_f32, 1.0, -9000.0];
        assert_eq!(between([here, here]), None);
        assert_eq!(between([here, [40_003.0, 1.0, -9004.0]]), Some(5_000_000));
        assert_eq!(between([[0.0; 3], [-0.0, 0.0, 0.0]]), Some(0), "other bits, and the boxes go by bits");
    }

    /// X4's sum for a point of a highway: from the frame, which lies at `frame`, to where the highway was published last, with its
    /// frame at `published` then, and from there to the zone.
    fn seen(point: f32, frame: f32, published: f32) -> f32 {
        const HIGHWAY: f32 = -20_811.37;
        const ZONE: f32 = 7_390.126;
        (point - frame) + (HIGHWAY + published) - ZONE
    }

    /// Two clients look first in different steps, a player rides there on one: the boxes stand some millimetres apart by where
    /// the frame lies, and by all of the way since the last publishing if it went on. From the beginning they stand alike.
    #[test]
    fn a_highway_from_its_beginning() {
        let apart = |frame: f32, published: f32| {
            let points = (1..60_u8).map(|n| f32::from(n) * 1_234.567);
            points
                .map(|point| (seen(point, frame, published) - seen(point, 0.0, 0.0)).abs())
                .fold(0.0, f32::max)
        };
        assert!((0.0001..0.02).contains(&apart(71_333.37, 71_333.37)));
        assert!((699.0..701.0).contains(&apart(71_333.37, 70_633.37)));
        assert_eq!(apart(0.0, 0.0), 0.0);
    }

    /// Nothing to stand in the way, and one box: both are in order.
    #[test]
    fn short_lists() {
        assert!(!put_in_order(&mut []));
        assert!(!put_in_order(&mut [shape(1.0, 2.0, 3)]));
    }
}

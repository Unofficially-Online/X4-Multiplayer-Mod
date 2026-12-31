//! Where a way goes on behind a highway, for the pilots of every PC.
//!
//! X4's move lays a point at each gate of the way. Where in the gate it lies comes from the point before: X4 takes that one's place
//! as the gate sees it, and flies through beside the middle on that side (0x109c1a0; READING). When the point before is the
//! end of a highway, its place is worked out in the two calls that `exits` has taken over in X4's search, but these stand in another
//! function (0xa30900): how far along the highway becomes a place in the highway's frame, and that one in the frame of
//! the gate. The highway's frame lies next to the player this PC shows, so the place came out a step of a seven-digit number
//! apart on two PCs, and with it the point in this gate, the one behind it, and the way to the next gate.
//! MEASURED (docks45-own1-ways, 0545, with `exits` at work: both saves of step 2,745): of a freighter's 32 points the end of the highway
//! was the same on both PCs, the gate behind it at -500 on PC 1 and at -499.969 on PC 2, and the first two points behind that gate were
//! apart by as much.
//!
//! Now both calls count from the beginning of the highway here, too (`roads::for_ways`), whoever asks and whoever owns the sector.
//! X4 asks here for places on other things as well: these stay as they are.
//!
//! Which way the point in the gate faces is worked out later, elsewhere: `facing`.
//! Not covered: how long X4 takes a way to be (0xa30ef0 and 0xa32480), which has calls of its own for a highway.
//! In `PERF_NEWEST`: `sown_rd_beyond`, points of the moves of every PC that lie behind a highway, and `sown_rd_beyond_sum`, made of
//! which highways these were and where the gate saw their ends, are the same on every PC. `sown_rd_beyond_else`, each PC's own: how many of
//! them this PC's own frame would have moved, as it lay elsewhere. Above 0 on any PC: the case has come up.
//! `sown_rd_beyond_own`: such points of moves this PC alone made.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{OwnPage, Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image};

use super::climbs::{FROM, FromFn};
use super::events::count;
use super::exits::{CALL, POINT, PointFn, bits_of};
use super::{attention, laid_out, moves, roads};
use crate::determinism::navigation::tempzone_local;

/// Where a point of a way lies as something else sees it: the point, the place that comes out, who sees it, nothing, when,
/// and one thing more. The answer is where the place stands.
type SeenFn = extern "C" fn(usize, usize, usize, usize, f64, usize) -> usize;
const SEEN: Function = Function::new(0xa3_0900, 0, c"", c"way.point_seen_from");

/// X4's move asks that of the point before a gate.
static MOVES: facts::Site = facts::Site::new(0x109_def0, &[], None, SEEN.rva, SiteKind::Call, 0);
/// In there: how far along becomes a place in the frame of what the point is on,
static POINTS: facts::Site = facts::Site::new(0xa3_0b3d, &CALL, None, 0, SiteKind::CallThrough, 0);
/// and that one a place as the other sees it.
static PLACES: facts::Site = facts::Site::new(0xa3_0b63, &[], None, FROM.rva, SiteKind::Call, 0);

/// See `sown_rd_beyond`,
static ALL: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_beyond_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_beyond_else`,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// and `sown_rd_beyond_own`.
static OWN: AtomicU64 = AtomicU64::new(0);
/// On the frame thread: the highway that got a stand-in last.
static HIGHWAY: Cell<Option<Address>> = Cell::new(None);

/// The live `on`, or what stands in for it when it is a highway and the PCs share the sectors out.
fn counted_from(on: Address) -> Address {
    let is_shared = super::may_decide() && gate::on_frame_thread();
    if is_shared && laid_out::is_highway(on) { roads::for_ways(on) } else { on }
}

/// X4 asks for a place on `on` in the frame of that.
extern "C" fn point(on: Address, place: usize) {
    let by = counted_from(on);
    vtable_entry_of_live::<PointFn>(by.as_c().cast(), POINT)(by, place);
}

/// And for the same place as `space` sees it.
extern "C" fn in_space(on: usize, place: usize, time: f64, space: usize, more: usize) {
    let on = Address::new(on);
    let by = counted_from(on);
    FROM.as_c_fn::<FromFn>()(by.value(), place, time, space, more);
    if by != on {
        HIGHWAY.set(Some(on));
    }
}

/// X4's move asks where the point before lies as the gate `by` sees it.
extern "C" fn seen(point: usize, place: usize, by: usize, none: usize, time: f64, more: usize) -> usize {
    let go = || SEEN.as_c_fn::<SeenFn>()(point, place, by, none, time, more);
    if !gate::on_frame_thread() {
        return go();
    }
    HIGHWAY.set(None);
    let answer = go();
    if let Some(highway) = HIGHWAY.get() {
        note(highway, Address::new(answer).load_plain::<[f32; 3]>());
    }
    answer
}

/// The live `highway` ends at `place` as the gate behind it sees it.
fn note(highway: Address, place: [f32; 3]) {
    if tempzone_local::is_interface() || !moves::is_everyones() {
        count(&OWN);
        return;
    }
    count(&ALL);
    SUM.fetch_add(attention::mark(attention::runtime_of(highway), bits_of(place)), Relaxed);
    ELSEWHERE.fetch_add(roads::lies_elsewhere(highway).into(), Relaxed);
}

/// The owner of the calls.
const NAME: &CStr = c"sector_owner_beyond";
/// X4's three calls, all ours or none.
static SITES: [Site; 3] = [const { Site::new() }; 3];
/// The page with the address of `point`, kept for good,
static PAGE: Cell<Option<OwnPage<4096>>> = Cell::new(None);
/// the way to `in_space`,
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// and the one to `seen`.
static STUB_SEEN: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The calls are ours.
const OURS: u32 = 1;
/// One could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// All three calls are ours, or none.
fn install() -> bool {
    if !image::mapped(FROM.rva) || !image::mapped(SEEN.rva) {
        return false;
    }
    let [moves, points, places] = &SITES;
    moves.aim_call(&MOVES, NAME, None);
    points.aim_call_through(&POINTS, NAME, None);
    places.aim_call(&PLACES, NAME, None);
    let page = || OwnPage::near(&POINTS, |page| points.reaches(page.word::<0>()));
    let stub = || Stub::near(&PLACES, Code::of(in_space as FromFn), |code| places.reaches(code));
    let stub_seen = || Stub::near(&MOVES, Code::of(seen as SeenFn), |code| moves.reaches(code));
    let page = PAGE.get().or_else(page);
    let stubs = STUB.get().or_else(stub).zip(STUB_SEEN.get().or_else(stub_seen));
    let (Some(page), Some((stub, stub_seen))) = (page, stubs) else {
        return false;
    };
    PAGE.set(Some(page));
    STUB.set(Some(stub));
    STUB_SEEN.set(Some(stub_seen));
    let word = page.word::<0>();
    word.store_code(Code::of(point as PointFn));
    moves.aim_call(&MOVES, NAME, Some(stub_seen.code()));
    points.aim_call_through(&POINTS, NAME, Some(word));
    places.aim_call(&PLACES, NAME, Some(stub.code()));
    Set::all_or_none(&SITES).install()
}

/// At the start of a step, on the frame thread: the calls are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(&SITES).restore()
}

/// Ways go on behind a highway from where this PC's own frame has it, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &SUM, &ELSEWHERE, &OWN].into_iter().for_each(|own| own.store(0, Relaxed));
    HIGHWAY.set(None);
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rd_beyond", ALL.load(Relaxed)).hex64("sown_rd_beyond_sum", SUM.load(Relaxed));
    row.u64("sown_rd_beyond_else", ELSEWHERE.load(Relaxed)).u64("sown_rd_beyond_own", OWN.load(Relaxed));
}

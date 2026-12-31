//! Which way a point of a way faces that comes behind a highway.
//!
//! `exits` and `beyond` see to it that the places on a way behind a highway are the same on every PC. A point that X4 lays without
//! a direction gets one later: when the pass over all pilots takes it into the ship's way, X4 lets it face away from the point before
//! (0xe8dfc0, 0xe8e4ff; READING). It asks where that one lies in the space of the new one, and for the end of a highway that goes by the
//! highway's frame, which lies next to the player this PC shows. So the direction is a rounding apart on two PCs.
//! MEASURED (docks49-own1-ways, 0549f, with `exits` and `beyond` at work: every word of the freighter b4032 in 2,480): of the 17 points of
//! its way every place is the same on both PCs, and one direction is not, 0.139046073 and 0.139045492. That point lies in the
//! mouth of a super highway, and the one before it at 0.989 of a highway.
//!
//! Now the end of the highway counts from the beginning of the highway there, too. X4 does this on the threads that work out the
//! ways, several at once, so each question has a stand-in of its own (`roads::from_beginning`). Points before that are not on a
//! highway, and new ones that are, stay as they are: X4 gives the latter no direction.
//! In `PERF_NEWEST`: `sown_rd_facing`, such points of ships that every PC flies, and `sown_rd_facing_sum`, made of which highways these were
//! and where their ends lay as the new point has it, are the same on every PC. `sown_rd_facing_else`, each PC's own: how many of them this
//! PC's own frame would have turned otherwise, as it lay elsewhere. Above 0 on any PC: the case has come up.
//! `sown_rd_facing_own`: such points of ships this PC alone flies.
//! `sown_rd_facing_after`, the same on every PC: points of ships that every PC flies which hang on a ship in a sector with an owner, for
//! a pilot that is after it. That one lies elsewhere on each PC between two turns, and with it the end of the highway as it sees it, so
//! these are in no sum. MEASURED (seen-0564-borders-steer): 53 of 815 points faced otherwise so, and `sown_rd_facing_sum`, which had
//! them in it, was unlike.
//! `sown_rd_facing_last` in `PERF_YOUNG` names the last of the first kind: `step:ship:highway:place`. Within one step they stand in
//! whatever order the threads came.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::data::{flight_point, nav_point, pathing_agent, pathing_manager};
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image, registry};

use super::climbs::{FROM, FromFn};
use super::events::count;
use super::exits::{POINT, PointFn, bits_of};
use super::lasts::Lasts;
use super::{attention, chased, laid_out, leave, local, owner_now, roads};
use crate::determinism::navigation::path_transforms;

/// Where a point of a way lies in a space: the place that comes out, the point, the space. The answer is where the place stands.
type LiesFn = extern "C" fn(usize, usize, usize) -> usize;
const LIES: Function = pathing_agent::proposed::function::POINT_TO_FRAME;

/// X4 takes a new point into a way and asks that of the point before, for one kind of point,
static KIND: facts::Site = facts::Site::new(0xe8_e30d, &[], None, LIES.rva, SiteKind::Call, 0);
/// and for all others.
static BEFORE: facts::Site = facts::Site::new(0xe8_e4ff, &[], None, LIES.rva, SiteKind::Call, 0);

/// See `sown_rd_facing`,
static ALL: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_facing_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_facing_else`,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_facing_own`,
static OWN: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_facing_after`,
static AFTER: AtomicU64 = AtomicU64::new(0);
/// and `sown_rd_facing_last`.
static LAST: Lasts<4, 8> = Lasts::new();

/// A place and how it is turned, as X4 keeps it with a point.
type Pose = [f32; 16];

/// The live highway the point at `point` lies on, when it is asked for in a `space` that is none.
fn highway_under(point: Address, space: Address) -> Option<Address> {
    if !super::may_decide() || space.is_null() {
        return None;
    }
    let on = registry::find(point.offset(nav_point::REFERENCE).load_plain()).map(Address::of)?;
    let is_sought = laid_out::is_highway(on) && !laid_out::is_highway(space);
    is_sought.then_some(on)
}

/// X4 asks where the point before lies, on any thread that works out ways.
extern "C" fn before(place: usize, point: usize, space: usize) -> usize {
    let x4s = || LIES.as_c_fn::<LiesFn>()(place, point, space);
    let (own, to) = (Address::new(point), Address::new(place));
    let Some(highway) = highway_under(own, Address::new(space)) else {
        return x4s();
    };
    if own.offset(flight_point::CONNECTION).load_plain::<usize>() != 0 {
        return x4s();
    }
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    let lies = |by: Address| {
        to.store_plain(own.offset(flight_point::proposed::DATA as usize).load_plain::<Pose>());
        vtable_entry_of_live::<PointFn>(by.as_c().cast(), POINT)(by, place);
        let time = manager.offset(pathing_manager::PASS_TIME).load_plain::<f64>();
        FROM.as_c_fn::<FromFn>()(by.value(), place, time, space, 0);
    };
    if manager.is_null() || roads::from_beginning(highway, lies).is_none() {
        return x4s();
    }
    note(highway, attention::runtime_of(Address::new(space)), to.load_plain::<[f32; 3]>());
    place
}

/// The live `highway` ends at `place` as the point behind it has it, which hangs on `on`, a runtime ID.
fn note(highway: Address, on: u64, place: [f32; 3]) {
    let asks = path_transforms::asking_ship();
    let ship = registry::find(asks).map(Address::of);
    if ship.is_none_or(|ship| owner_now(local::sector_key(ship.value())) != 0) {
        count(&OWN);
        return;
    }
    if chased::flown_after(on).is_some_and(|own| owner_now(local::sector_key(own.value())) != 0) {
        count(&AFTER);
        return;
    }
    count(&ALL);
    let (runtime, bits) = (attention::runtime_of(highway), bits_of(place));
    SUM.fetch_add(attention::mark(runtime, bits), Relaxed);
    let [ship, highway_key] = [asks, runtime].map(|own| leave::key_by_all(own).unwrap_or(0));
    LAST.add([gate::tick(), ship, highway_key, u64::from(bits.cast_unsigned())]);
    ELSEWHERE.fetch_add(roads::lies_elsewhere(highway).into(), Relaxed);
}

/// The owner of the calls.
const NAME: &CStr = c"sector_owner_facing";
/// X4's two calls, both ours or none.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// The way to `before`, kept for good.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The calls are ours.
const OURS: u32 = 1;
/// One could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Both calls are ours, or none.
fn install() -> bool {
    if !image::mapped(FROM.rva) || !image::mapped(LIES.rva) {
        return false;
    }
    let calls = || SITES.iter().zip([&KIND, &BEFORE]);
    calls().for_each(|(own, call)| own.aim_call(call, NAME, None));
    let reaches = |code| SITES.iter().all(|own| own.reaches(code));
    let stub = || Stub::near(&BEFORE, Code::of(before as LiesFn), reaches);
    let Some(stub) = STUB.get().or_else(stub) else {
        return false;
    };
    STUB.set(Some(stub));
    calls().for_each(|(own, call)| own.aim_call(call, NAME, Some(stub.code())));
    Set::all_or_none(&SITES).install()
}

/// At the start of a step, on the frame thread, when no way is being worked out: the calls are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(&SITES).restore()
}

/// Points behind a highway face as this PC's own frame has it, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &SUM, &ELSEWHERE, &OWN, &AFTER].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    LAST.field(row, "sown_rd_facing_last");
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rd_facing", ALL.load(Relaxed)).hex64("sown_rd_facing_sum", SUM.load(Relaxed));
    row.u64("sown_rd_facing_else", ELSEWHERE.load(Relaxed)).u64("sown_rd_facing_own", OWN.load(Relaxed));
    row.u64("sown_rd_facing_after", AFTER.load(Relaxed));
}

//! Where a way comes off a highway, for the pilots of every PC.
//!
//! X4's search for a way works that place out in two calls: how far along the highway becomes a place in the highway's frame,
//! and that one in the sector (0x5c97e0; READING). The frame lies next to the player this PC shows (`roads`), and both calls
//! count from there in numbers of some seven digits: far out on a ring of a sector with an owner the place comes out a step
//! of those digits apart on two PCs. The points at the gate behind it are made from that one, and every PC flies the way.
//! MEASURED (docks40-own1-heads, 0540): a freighter's thirteenth point lay at -500 on PC 1 and at -499.96875 on PC 2, behind the
//! ring of player 1's sector, and all of its way at that gate was apart by as much. MEASURED (near41-shots, 0541): of 106 highways
//! the two in the sector only player 1 was near had their frames elsewhere on PC 1, at 0.548 and 0.456 of the way, not at 0.
//!
//! Now both calls get a stand-in of the highway whose frame lies at the beginning of the way (`roads::for_ways`), whoever asks
//! and whoever owns the sector: the same on every PC, and on one that joined later. X4 has the frame there itself as long as
//! no player was near. The highway keeps its own, for the picture and for those who ride there.
//!
//! The points at the gates behind it X4's move lays by itself: `beyond`.
//! Not covered: a way to somebody who is on a highway. It begins from where this PC has them.
//! In `PERF_NEWEST`: `sown_rd_ways`, places on the ways every PC looks for, and `sown_rd_ways_sum`, made of which highways and
//! places these were, are the same on every PC, but where a mod keeps ways in a table of its own (`moves`, `sown_mz_way`).
//! `sown_rd_ways_else`, each PC's own: how many of them this PC's own frame would have moved, as it lay elsewhere. Above 0
//! on any PC: the case has come up. `sown_rd_ways_own`: places on ways this PC alone looked for.
//! `sown_rd_ways_last` in `PERF_YOUNG` names the last of the first kind: `step:who:highway:place`, who as in `moves`, the place
//! as one number of its last bits. The sum says only that one of some hundred was another one (MEASURED, s3-0553h-01-far: alike
//! up to 2,480 and unlike in 2,540, four places later, and nothing in either log says whose).
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::call::vtable_entry_of_live;
use x4::facts::{self, SiteKind, Slot};
use x4::hook::Code;
use x4::patch::{OwnPage, Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image};

use super::climbs::{FROM, FromFn};
use super::events::count;
use super::lasts::Lasts;
use super::{attention, leave, moves, roads};
use crate::determinism::navigation::tempzone_local;

/// How far along a highway, and where beside its middle, becomes a place in its frame: the highway, the place before and after.
pub(super) type PointFn = extern "C" fn(highway: Address, place: usize);
/// Where that stands in the table of a highway's functions.
pub(super) const POINT: Slot = Slot(676);

/// `call [rax+0x1520]`: X4's call of that,
pub(super) const CALL: [u8; 6] = [0xff, 0x90, 0x20, 0x15, 0x00, 0x00];

/// The search asks for that,
static POINTS: facts::Site = facts::Site::new(0x5c_adb4, &CALL, None, 0, SiteKind::CallThrough, 0);
/// and then for the same place in the sector.
static PLACES: facts::Site = facts::Site::new(0x5c_adfa, &[], None, FROM.rva, SiteKind::Call, 0);

/// See `sown_rd_ways`,
static ALL: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_ways_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_ways_else`,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// `sown_rd_ways_own`,
static OWN: AtomicU64 = AtomicU64::new(0);
/// and `sown_rd_ways_last`.
static LAST: Lasts<4, 8> = Lasts::new();

/// The live `highway`, or what stands in for it while the PCs share the sectors out.
fn counted_from(highway: Address) -> Address {
    let is_shared = super::may_decide() && gate::on_frame_thread();
    if is_shared { roads::for_ways(highway) } else { highway }
}

/// X4's search asks for a place along `highway` in the highway's frame.
extern "C" fn point(highway: Address, place: usize) {
    let by = counted_from(highway);
    vtable_entry_of_live::<PointFn>(by.as_c().cast(), POINT)(by, place);
}

/// And for the same place in the sector `space`.
extern "C" fn in_space(highway: usize, place: usize, time: f64, space: usize, more: usize) {
    let highway = Address::new(highway);
    let by = counted_from(highway);
    FROM.as_c_fn::<FromFn>()(by.value(), place, time, space, more);
    if by != highway {
        note(highway, Address::new(place).load_plain::<[f32; 3]>());
    }
}

/// One number of a place, to the last bit.
pub(super) fn bits_of(place: [f32; 3]) -> i32 {
    let [x, y, z] = place.map(f32::to_bits);
    (x ^ y.rotate_left(11) ^ z.rotate_left(22)) as i32
}

/// A way comes off the live `highway` at `place` of its sector.
fn note(highway: Address, place: [f32; 3]) {
    if tempzone_local::is_interface() || !moves::is_everyones() {
        count(&OWN);
        return;
    }
    count(&ALL);
    let (runtime, bits) = (attention::runtime_of(highway), bits_of(place));
    SUM.fetch_add(attention::mark(runtime, bits), Relaxed);
    let key = leave::key_by_all(runtime).unwrap_or(0);
    LAST.add([gate::tick(), moves::whose(), key, u64::from(bits.cast_unsigned())]);
    ELSEWHERE.fetch_add(roads::lies_elsewhere(highway).into(), Relaxed);
}

/// The owner of the calls.
const NAME: &CStr = c"sector_owner_exits";
/// X4's two calls, both ours or none.
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// The page with the address of `point`, kept for good,
static PAGE: Cell<Option<OwnPage<4096>>> = Cell::new(None);
/// and the way to `in_space`.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// Both calls are ours.
const OURS: u32 = 1;
/// One could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Both calls are ours, or none.
fn install() -> bool {
    if !image::mapped(FROM.rva) {
        return false;
    }
    let [points, places] = &SITES;
    points.aim_call_through(&POINTS, NAME, None);
    places.aim_call(&PLACES, NAME, None);
    let page = || OwnPage::near(&POINTS, |page| points.reaches(page.word::<0>()));
    let stub = || Stub::near(&PLACES, Code::of(in_space as FromFn), |code| places.reaches(code));
    let (Some(page), Some(stub)) = (PAGE.get().or_else(page), STUB.get().or_else(stub)) else {
        return false;
    };
    PAGE.set(Some(page));
    STUB.set(Some(stub));
    let word = page.word::<0>();
    word.store_code(Code::of(point as PointFn));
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

/// Ways come off a highway where this PC's own frame has it, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &SUM, &ELSEWHERE, &OWN].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    LAST.field(row, "sown_rd_ways_last");
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rd_ways", ALL.load(Relaxed)).hex64("sown_rd_ways_sum", SUM.load(Relaxed));
    row.u64("sown_rd_ways_else", ELSEWHERE.load(Relaxed)).u64("sown_rd_ways_own", OWN.load(Relaxed));
}

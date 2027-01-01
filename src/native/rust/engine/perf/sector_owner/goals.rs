//! Where the way to a ship of a sector with an owner ends, for the pilots of every PC.
//!
//! X4's search for a way climbs from what it is to lead to, by what that hangs on HERE, to the zone and the sector, and works
//! out from there which highways and gates lie on the way (0x5c97e0; READING). A ship of a sector with an owner hangs in
//! another zone and lies elsewhere on each PC between two turns. A pilot every PC runs who is sent after it gets another way
//! on each then, with other places on it, and X4 draws shared numbers for each of these. MEASURED (chase41-dn, 0541, a test's thirty
//! ships that fly after those of the sector next door): in 1,118 one move drew 61 numbers on PC 1 and 65 on PC 2, in 1,122 the
//! same ship's search came off a highway at two places of one zone; 9 of 357 steps were so. chase30c-dn (0530) had it in 1,114.
//!
//! So the search for a pilot of every PC gets another goal: the zone of the map next to where the ship was told to be, and that
//! place in it, as for a pilot who is sent to a place. The last point of the way it finds hangs on the ship again before
//! X4 looks at it (it compares that point with what the pilot was sent after), so he still flies after the ship and not to
//! where it was.
//! A PART OF A SHIP is where the ship was told to be, and so is a ship in a dock.
//! SO IT IS WITH THE WRECK OF A SHIP, told or not (`on_ropes`, row 564): its owner can have it on a tug's rope since, and where nothing was
//! told of it every PC but that one has it at the same place.
//!
//! WHAT IS OTHERWISE THAN IN X4: when the ship is on a highway the way leads next to it, not onto the highway (`_road`).
//! Not covered: the two questions of scripts that search a way and do not fly it (get_global_path 0xc0811b, estimate_travel_time
//! 0xa33d56): they measure it up to the ship as it is here; a way that begins at such a ship; the autopilot of a player's ship.
//! In `PERF_NEWEST`: `sown_wg_told`, goals that were told, `sown_wg_sum`, made of the ships, the zones and the places, and
//! `sown_wg_road` are the same on every PC. Each PC's own: `sown_wg_else`, how many of these ships lay more than a metre from there
//! here, above 0 says that the case came up; `sown_wg_lost`, ways that did not end at that goal, and `sown_wg_none`, sectors
//! without a zone of the map, where X4's goal stayed: both goal 0.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image, registry};

use super::events::count;
use super::told::Flight;
use super::{climbs, exits, hangs, laid_out, leave, local, moves, on_ropes, share, told};
use crate::determinism::navigation::tempzone_local;

/// X4's search: all sectors, the points it finds, where from, where to, and what the way may use.
type SearchFn = extern "C" fn(Address, Address, Address, Address, u8, u8, usize, usize, usize) -> f32;
const SEARCH: Function = Function::new(0x5c_97e0, 0, c"", c"universe.search_way");

/// A move asks for a way.
static CALL: facts::Site = facts::Site::new(0x109_cfb0, &[], None, SEARCH.rva, SiteKind::Call, 0);

/// A point of a way, in words.
pub(super) const WORDS: usize = 12;
pub(super) type Point = [u64; WORDS];
/// In it: the runtime ID of what it hangs on, by which connection, 0 for none, and from where on it says where it is there.
pub(super) const ON: usize = 2;
const BY: usize = 3;
pub(super) const POSE: usize = 4;
/// In the points of a way: how many there is room for, as many as this when they are in the list itself; and how many there are.
pub(super) const ROOM: usize = 0x600;
pub(super) const OWN_ROOM: u64 = 0x10;
pub(super) const COUNT: usize = 0x610;
/// Square metres: a ship that lies further from there than this lies elsewhere.
const FAR: f64 = 1.0;

/// See `sown_wg_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_wg_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_wg_road`,
static ROAD: AtomicU64 = AtomicU64::new(0);
/// `sown_wg_else`,
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);
/// `sown_wg_lost`
static LOST: AtomicU64 = AtomicU64::new(0);
/// and `sown_wg_none`.
static NONE: AtomicU64 = AtomicU64::new(0);

/// `at`, a place of the sector, as the zone that lies there as `zone` says sees it.
pub(super) fn seen_from(zone: &[f32; 16], at: [f32; 3]) -> [f32; 3] {
    let away: [f32; 3] = core::array::from_fn(|i| at[i] - zone[i]);
    core::array::from_fn(|row| (0..3).map(|i| away[i] * zone[4 * (row + 1) + i]).sum())
}

/// The point `own` hangs on the object with the runtime ID `on`, at `place` and not turned.
pub(super) fn laid(mut own: Point, on: u64, place: [f32; 3]) -> Point {
    let mut pose = Flight::MIDDLE;
    pose[..3].copy_from_slice(&place);
    own[ON] = on;
    for (to, two) in own[POSE..].iter_mut().zip(pose.as_chunks::<2>().0) {
        *to = u64::from(two[0].to_bits()) | u64::from(two[1].to_bits()) << 32;
    }
    own
}

/// The last of the `points` X4 found, if there is any.
fn last_of(points: Address) -> Option<Address> {
    let many = points.offset(COUNT).load_plain::<u64>() as usize;
    let is_own = points.offset(ROOM).load_plain::<u64>() == OWN_ROOM;
    let first = if is_own { points } else { points.load_plain::<Address>() };
    (many != 0 && !first.is_null()).then(|| first.offset((many - 1) * size_of::<Point>()))
}

/// The way of these `points` ended at the goal that `stood` in and leads to `goal` from now on. False: it ended elsewhere, and
/// nothing is written. None: there is no way.
pub(super) fn leads_to(points: Address, stood: &Point, goal: &Point) -> Option<bool> {
    let last = last_of(points)?;
    let mut own = last.load_plain::<Point>();
    // What it hangs on, and its place there: three numbers of 32 bits.
    let same = |own: &Point| [own[ON], own[POSE], own[POSE + 1] & u64::from(u32::MAX)];
    let is_it = same(&own) == same(stood);
    if is_it {
        own[ON..].copy_from_slice(&goal[ON..]);
        last.store_plain(own);
    }
    Some(is_it)
}

/// The point that stands in for `goal`, the same on every PC; None: X4's is good.
fn for_all(goal: &Point) -> Option<Point> {
    if !super::may_decide()
        || !gate::on_frame_thread()
        || tempzone_local::is_interface()
        || !moves::is_everyones()
    {
        return None;
    }
    let target = registry::find(goal[ON]).map(Address::of).filter(|_| goal[BY] == 0)?;
    let ship = hangs::told_over(target).or_else(|| Some(target).filter(|&own| on_ropes::is_wreck(own)))?;
    let key = local::sector_key(target.value());
    if super::owner_now(key) == 0 {
        return None;
    }
    let sector = local::sector_of(target.value())?;
    let at = climbs::as_everybody(target, pose_of(goal), sector)?;
    let near = moves::of_the_map(sector, at)
        .and_then(|zone| Some((zone, climbs::as_here(zone, Flight::MIDDLE, sector)?)));
    let Some((zone, lies)) = near else {
        count(&NONE);
        return None;
    };
    let here = climbs::as_here(target, pose_of(goal), sector);
    let is_there = here.is_some_and(|[x, y, z, ..]| share::distance([x, y, z], at) <= FAR);
    ELSEWHERE.fetch_add((!is_there).into(), Relaxed);
    let on_road = told::parent_told(ship, key).flatten().is_some_and(laid_out::is_highway);
    ROAD.fetch_add(on_road.into(), Relaxed);
    count(&TOLD);
    let runtime = hangs::runtime_of(zone);
    let whom = [hangs::runtime_of(ship), runtime].map(|own| leave::key_of(own).unwrap_or(0));
    let place = u64::from(exits::bits_of(at) as u32);
    let sum = whom.into_iter().chain([place]).fold(SUM.load(Relaxed), moves::more);
    SUM.store(sum, Relaxed);
    Some(laid(*goal, runtime, seen_from(&lies, at)))
}

/// Where the point is on what it hangs on: its place, then the turned rows.
pub(super) fn pose_of(own: &Point) -> [f32; 16] {
    core::array::from_fn(|i| f32::from_bits((own[POSE + i / 2] >> (32 * (i % 2))) as u32))
}

/// X4 searches a way from `from` to `to` for a move.
extern "C" fn search(
    all: Address,
    points: Address,
    from: Address,
    to: Address,
    by_road: u8,
    flies: u8,
    ship: usize,
    size: usize,
    more: usize,
) -> f32 {
    let go =
        |to: Address| SEARCH.as_c_fn::<SearchFn>()(all, points, from, to, by_road, flies, ship, size, more);
    let goal = to.load_plain::<Point>();
    let Some(mut stands_in) = for_all(&goal) else {
        return go(to);
    };
    let stood = stands_in;
    let time = go(Address::new(core::ptr::from_mut(&mut stands_in).expose_provenance()));
    if leads_to(points, &stood, &goal) == Some(false) {
        count(&LOST);
    }
    time
}

/// The owner of the call.
const NAME: &CStr = c"sector_owner_goals";
/// X4's call,
static SITE: Site = Site::new();
/// and the way to `search`, kept for good.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The call is ours.
const OURS: u32 = 1;
/// It could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// The call is ours.
fn install() -> bool {
    if !image::mapped(SEARCH.rva) {
        return false;
    }
    SITE.aim_call(&CALL, NAME, None);
    let near = || Stub::near(&CALL, Code::of(search as SearchFn), |code| SITE.reaches(code));
    let Some(stub) = STUB.get().or_else(near) else {
        return false;
    };
    STUB.set(Some(stub));
    SITE.aim_call(&CALL, NAME, Some(stub.code()));
    Set::all_or_none(core::slice::from_ref(&SITE)).install()
}

/// At the start of a step, on the frame thread: the call is ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(core::slice::from_ref(&SITE)).restore()
}

/// A way to a ship leads to where this PC has it, though its sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &SUM, &ROAD, &ELSEWHERE, &LOST, &NONE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEWEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wg_told", TOLD.load(Relaxed)).hex64("sown_wg_sum", SUM.load(Relaxed));
    row.u64("sown_wg_road", ROAD.load(Relaxed)).u64("sown_wg_else", ELSEWHERE.load(Relaxed));
    row.u64("sown_wg_lost", LOST.load(Relaxed)).u64("sown_wg_none", NONE.load(Relaxed));
}

//! What a ship has in tow stays on its rope when a crossing or a hand-over ends the scripts of its pilot.
//! X4's order that fetches a wreck lets go of whatever the ship tows when it is broken off; the one that takes the wreck to
//! a furnace does not (READING). A pilot's scripts run on the owner alone, and on another PC they stand where that PC last
//! worked the sector out: at the first of the two when the owner is long at the second. MEASURED in s76-long, step 5,077:
//! the other PC was told the tow and began it, a moment before it ended the old scripts there. A step later the pilot began
//! its order anew on both, found nothing in tow on that PC alone, and the worlds parted.
//! X4 itself ends no script when a ship crosses. So what a script does to a rope while we end it counts on no PC, the
//! owner too: the tow is as told (session/own_snap/tows_of.h).
//! And what a ship tows crosses with it. X4 lets it follow within the call that moves the ship; for us that was a crossing
//! of its own, kept back and told like any other, and the ship stood in the new sector for some 20 steps (MEASURED, the
//! same game) with a rope into the old one. Now the record of the ship has the thing in it, and X4 does the rest on every
//! PC in that very call. Between two sectors of one owner, too: there no PC but the owner knew of the rope, so such a ship is
//! written down like any other.
//! WHAT A LOAD BEGINS WITH comes from its tug, but for the spin, which a tug that has just changed space keeps from
//! before (determinism/flight/solver_init/tow_state.h has what was measured). `sown_tow_begun`: loads that began so, `_spun`:
//! those of them whose tug had answered with more than ships turn, so that this was needed, and `_most`: the most of it, in
//! thousandths of a radian a second. Each PC's own, for a load begins where its tug is worked out.
//! And behind a crossing that every PC delivers a load begins from its tug anew: its owner may have flown it on from a state no
//! other PC has. MEASURED (s5-0562-13-walk, 7,603): the owner's had flown 36 steps through a highway, the other PC put it on the
//! rope in that very crossing, and 19 steps later the worlds parted by its turn. The first cure of this stood where X4 asks for a
//! way inside one sector, and never came up: 16 such crossings in that game, `sown_tow_told` 0. `sown_tow_told`: loads that began
//! so, the same on every PC and as many as `sown_tow_along` of ships alone; `sown_tow_flew`: those that had flown by themselves
//! here before it, each PC's own: unlike says that this was needed.
//! WHAT A PLAYER SEES OF THAT: a load that flew here swings behind its ship, and in that step it is put straight behind it.
//! `sown_tow_jump`: how far the most, in mm, and `sown_tow_turn`: how much the most, in thousandths of a round; `.._own` of
//! ships a player flies. Each PC's own. By the owner's rule nothing at a player's ship may jump: is it to be seen, the PC that
//! flew the load has to tell its place, turn, speed and spin with the crossing instead.
//! AND AT EVERY GATE AND HIGHWAY of X4's own, in a sector that is everybody's: a load that hung on a tug far from every player is put
//! there with the speed and spin it had when it last flew, each PC's own, and flew on with them (ring12-0582, 9,757; tow_state.h).
//! It begins from its tug instead. `sown_tow_put`: loads put somewhere while they answered from their tugs, `_put_spin`: the most
//! any of them would have turned, in thousandths of a radian a second, and `_put_last`: step, load and spin of the last four that
//! would have turned at all. Unlike spins there on two PCs: this was needed.
//! A LOAD ON A HIGHWAY THAT COMES NEAR STOOD ELSEWHERE ON ONE PC (row 523, tow_state.h; the witness alone, no cure yet). `sown_tow_ways`:
//! how often something put a load on a highway to a place, and `sown_tow_way_last` the last six: step, load, what it was, and where it
//! is then, across the way and along it, as the bits of two numbers. What it was: 1 it began from its tug in a step, 2 it changed its
//! space, 3 it was put and waits for its tug, 4 it was put and flies on from there; with 10 its clock was 0 before, with 20 its tug is
//! near a player, with 40 it was due to begin. Along the way is 0 to 1: a larger number there is a place of the sector. Each PC's own.
//! A SHIP WHOSE LOAD ANOTHER ONE TOOK KEPT ITS OLD ROPE HERE, and X4 sends the thing on a ship's first rope after it (row 646; what it is
//! and what was measured stands in session/own_snap/tows_of.h). `sown_tow_old`, each PC's own: old ropes that went, above 0 THAT CASE
//! CAME AND THE CURE STANDS; `_last`: step, ship, load and how of the last four (0 a second ship's rope ended the first one's, 1 it was
//! cut, 2 X4 did not cut it); `_stay`: that kind alone, goal 0. `_left`, goal 0, too, and 3 in `_last`: how often the owner wrote
//! a ship's record and left a rope that moves nothing, for it may be a good one (share-audit); the others cut that one. Is it above 0,
//! X4 gives a load another mover while it is on its rope. `X4MP_TOW_OLD=0`: as before. Not covered: an old rope out of a
//! save in a sector that never gets an owner: there every PC has it, and the ship drags along what it let go of.
//! Not covered: a script broken off also takes back that its ship has claimed a wreck, and no turn tells who claims one.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::positional;
use x4::{Address, Row, float, guard, image, math};

use super::events::count;
use super::lasts::Lasts;
use super::wanted::x4s;
use super::{pieces, pilot};

/// (the ship, 1: what it towed drifts on).
pub(super) type LetGoFn = extern "C" fn(Address, u8);
/// `LetGoFn`: a ship lets go of what it tows. A script's action ends with it.
pub(super) const LET_GO: u32 = 0x7e_1470;

/// The table of X4's TowingMovementController, which holds a thing on a rope,
const ROPE: u32 = 0x2b9_6cc8;
/// and in it the runtime ID of the ship that tows.
const TOWED_BY: usize = 0xb0;

/// The runtime ID of the ship whose crossing every PC delivers at this moment, 0: none.
static CROSSES: AtomicU64 = AtomicU64::new(0);
/// Things that crossed on a ship's rope, the same on every PC.
static ALONG: AtomicU64 = AtomicU64::new(0);
/// Ropes a script was to let go of while we ended it, asked for by ships with and without one.
static KEPT: AtomicU64 = AtomicU64::new(0);

/// Loads that began here from what their tugs were doing, without the spin,
static BEGUN: AtomicU64 = AtomicU64::new(0);
/// those of them whose tug had answered with a spin above `TURNS`,
static SPUN: AtomicU64 = AtomicU64::new(0);
/// and the most of all.
static MOST: AtomicU64 = AtomicU64::new(0);
/// Loads that begin from their tug because every PC delivered its crossing, the same on every PC,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and those of them that had flown by themselves here before it.
static FLEW: AtomicU64 = AtomicU64::new(0);
/// How far such a load was put in that step (mm) and how much it was turned (thousandths of a round), the most here,
static JUMP: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// and the most on the rope of a ship a player flies.
static JUMP_OWN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// What C said of the load of the crossing that is being done: the same two.
static JUMPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Loads put somewhere by X4 while they answered from their tugs, each PC's own where sectors have owners,
static PUT: AtomicU64 = AtomicU64::new(0);
/// the most one of them would have turned,
static PUT_SPIN: AtomicU64 = AtomicU64::new(0);
/// and the last ones that would have turned at all: the step, the load's key and the spin.
static PUT_LAST: Lasts<3, 4> = Lasts::new();
/// What put loads on highways to a place, see the head,
static WAYS: AtomicU64 = AtomicU64::new(0);
/// and the last of it.
static WAY_LAST: Lasts<5, 6> = Lasts::new();
/// Old ropes that went here, see the head,
static OLD: AtomicU64 = AtomicU64::new(0);
/// those X4 did not cut,
static OLD_STAY: AtomicU64 = AtomicU64::new(0);
/// how often the owner left one that moves nothing,
static OLD_LEFT: AtomicU64 = AtomicU64::new(0);
/// and the last of all: the step, the ship, what was on it, and how.
static OLD_LAST: Lasts<4, 4> = Lasts::new();
/// `own_snap/tows_of.h` OWN_SNAP_TOW_OLD_STAYS
const STAYS: u32 = 2;
/// and OWN_SNAP_TOW_OLD_LEFT.
const LEFT: u32 = 3;
/// In thousandths of a radian a second: no ship that is steered turned so fast in 517 rows.
const TURNS: u32 = 400;

/// A load begins from its tug, which had answered with the spin `spin`, in thousandths of a radian a second.
pub(super) fn begins(spin: u32) {
    count(&BEGUN);
    if spin > TURNS {
        count(&SPUN);
    }
    MOST.fetch_max(spin.into(), Relaxed);
}

/// Another session begins.
pub(super) fn forget() {
    PUT.store(0, Relaxed);
    PUT_SPIN.store(0, Relaxed);
    PUT_LAST.clear();
    WAYS.store(0, Relaxed);
    WAY_LAST.clear();
    OLD.store(0, Relaxed);
    OLD_STAY.store(0, Relaxed);
    OLD_LEFT.store(0, Relaxed);
    OLD_LAST.clear();
}

/// In step `tick` the ship with the key `ship` lost or kept an old rope, on which `thing` was; `what`: how, see the head.
pub(super) fn old(tick: u64, ship: u64, thing: u64, what: u32) {
    count(match what {
        STAYS => &OLD_STAY,
        LEFT => &OLD_LEFT,
        _ => &OLD,
    });
    OLD_LAST.add([tick, ship, thing, what.into()]);
}

/// C, on any thread: the load `named` (the step and its key) on a highway was put to a place by `what`, see the head.
pub(super) fn tells(named: [u64; 2], what: u32, across: u32, along: u32) {
    count(&WAYS);
    WAY_LAST.add([named[0], named[1], what.into(), across.into(), along.into()]);
}

/// X4 put a load somewhere, and it would have flown on with the spin `spin`, in thousandths of a radian a second; `named`: the
/// step and the load's key.
pub(super) fn put(named: impl FnOnce() -> [u64; 2], spin: u32) {
    count(&PUT);
    PUT_SPIN.fetch_max(spin.into(), Relaxed);
    if spin > 0 {
        let [tick, key] = named();
        PUT_LAST.add([tick, key, spin.into()]);
    }
}

/// How far the place `flown` is from `from_tug`, in mm, and how much it is turned otherwise, in thousandths of a round. A
/// place: where, then its three axes, four floats each.
pub(super) fn jump(flown: &[f32; 16], from_tug: &[f32; 16]) -> [u64; 2] {
    let pairs = |from: usize, to: usize| {
        let both = flown[from..to].iter().zip(&from_tug[from..to]).enumerate();
        both.filter(|(at, _)| at % 4 != 3).map(|(_, (&a, &b))| (f64::from(a), f64::from(b)))
    };
    let way = math::sqrt(pairs(0, 4).map(|(a, b)| (a - b) * (a - b)).sum::<f64>());
    let cosine = (pairs(4, 16).map(|(a, b)| a * b).sum::<f64>() - 1.0) / 2.0;
    let round = math::acos(cosine.clamp(-1.0, 1.0)) / core::f64::consts::TAU;
    [float::to_u64_c(way * 1000.0), float::to_u64_c(round * 1000.0)]
}

/// C, in the crossing: the load flew here by itself, at `flown`, and its ship would have it at `from_tug`.
fn jumps(flown: &[f32; 16], from_tug: &[f32; 16]) {
    JUMPS.iter().zip(jump(flown, from_tug)).for_each(|(own, now)| own.store(now, Relaxed));
}

/// The crossing is about to put the load straight: what C said is counted, `is_flown`: a player flies the ship.
fn note_jump(is_flown: bool) {
    for (at, own) in JUMPS.iter().enumerate() {
        let now = own.swap(0, Relaxed);
        JUMP[at].fetch_max(now, Relaxed);
        if is_flown {
            JUMP_OWN[at].fetch_max(now, Relaxed);
        }
    }
}

/// What `pieces::load_anew` said `before` a told crossing and `behind` it: there is a load, and it had flown by itself here.
pub(super) fn told(before: i32, behind: i32) -> [bool; 2] {
    [behind >= 0, behind >= 0 && before > 0]
}

/// A script lets go of what `ship` tows.
pub(super) extern "C" fn on_let_go(ship: Address, drifts: u8) {
    unless(pilot::stops(), || x4s::<LetGoFn>(LET_GO)(ship, drifts));
}

/// `lets_go`, but for a script that we end (`stops`).
pub(super) fn unless(stops: bool, lets_go: impl FnOnce()) {
    if stops { count(&KEPT) } else { lets_go() }
}

/// `delivers` the told crossing of the ship with the runtime ID `ship`, on every PC in the same step. What it tows begins from it
/// anew: before, for X4 asks where the load is beside the ship, and behind it, for X4 sets the load's clock there.
pub(super) fn crosses(ship: u64, is_flown: bool, delivers: impl FnOnce()) {
    let before = pieces::load_anew(ship);
    note_jump(is_flown);
    names(ship);
    guard::finally(delivers, || names(0));
    let [is_told, had_flown] = told(before, pieces::load_anew(ship));
    JUMPS.iter().for_each(|own| own.store(0, Relaxed)); // behind it X4 has it beside the ship as before
    TOLD.fetch_add(is_told.into(), Relaxed);
    FLEW.fetch_add(had_flown.into(), Relaxed);
}

/// The ship with the runtime ID `ship` crosses from now on; 0: none does.
pub(super) fn names(ship: u64) {
    CROSSES.store(ship, Relaxed);
}

/// X4 is about to move `thing` into another sector: it follows the ship that crosses at this moment.
pub(super) fn follows(thing: Address) -> bool {
    let is_along = CROSSES.load(Relaxed) != 0 && is_with(towed_by(thing));
    if is_along {
        count(&ALONG);
    }
    is_along
}

/// A thing towed `by` the ship with this runtime ID, None: by nobody, is on the rope of the one that crosses.
pub(super) fn is_with(by: Option<u64>) -> bool {
    by.is_some_and(|by| by != 0 && by == CROSSES.load(Relaxed))
}

/// Somebody tows `thing`.
pub(super) fn is_on_a_rope(thing: Address) -> bool {
    towed_by(thing).is_some_and(|by| by != 0)
}

/// The runtime ID of the ship that tows `thing`.
pub(super) fn towed_by(thing: Address) -> Option<u64> {
    let controller = thing.offset(positional::MOVEMENT_CONTROLLER).read::<Address>()?;
    if controller.is_null() || controller.read::<usize>()? != image::address(ROPE).value() {
        return None;
    }
    controller.offset(TOWED_BY).read::<u64>()
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tow_along", ALONG.load(Relaxed));
    row.u64("sown_tow_kept", KEPT.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_tow_begun", BEGUN.load(Relaxed)).u64("sown_tow_spun", SPUN.load(Relaxed));
    row.u64("sown_tow_most", MOST.load(Relaxed));
    row.u64("sown_tow_told", TOLD.load(Relaxed)).u64("sown_tow_flew", FLEW.load(Relaxed));
    row.u64("sown_tow_jump", JUMP[0].load(Relaxed)).u64("sown_tow_turn", JUMP[1].load(Relaxed));
    row.u64("sown_tow_jump_own", JUMP_OWN[0].load(Relaxed))
        .u64("sown_tow_turn_own", JUMP_OWN[1].load(Relaxed));
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_tow_put", PUT.load(Relaxed)).u64("sown_tow_put_spin", PUT_SPIN.load(Relaxed));
    PUT_LAST.field(row, "sown_tow_put_last");
    row.u64("sown_tow_old", OLD.load(Relaxed)).u64("sown_tow_old_stay", OLD_STAY.load(Relaxed));
    row.u64("sown_tow_old_left", OLD_LEFT.load(Relaxed));
    OLD_LAST.field(row, "sown_tow_old_last");
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_tow_ways", WAYS.load(Relaxed));
    WAY_LAST.field(row, "sown_tow_way_last");
}

/// What C calls (determinism/flight/solver_init/tow_state.h).
mod to_c {
    use x4::data::component;
    use x4::{Address, gate};

    use crate::determinism::creation::world_identity;

    x4::c_api_function! { [] x4sown tow_begins(spin: u32) = super::begins(spin) }
    x4::c_api_function! {
        [] x4sown tow_old(ship: u64, thing: u64, what: u32) = super::old(gate::tick(), ship, thing, what)
    }
    x4::c_api_function! {
        [] x4sown tow_put(load: Address, spin: u32) =
            {
            let key = || load.offset(component::RUNTIME_ID.offset).read().map_or(0, world_identity::portable_key);
            super::put(|| [gate::tick(), key()], spin);
        }
    }
    x4::c_api_function! {
        [] x4sown tow_tells(load: Address, what: u32, across: u32, along: u32) =
            {
            let key = load.offset(component::RUNTIME_ID.offset).read().map_or(0, world_identity::portable_key);
            super::tells([gate::tick(), key], what, across, along);
        }
    }
    x4::c_api_function! {
        [] x4sown tow_jumps(flown: *const [f32; 16], from_tug: *const [f32; 16]) =
            {
            if let (Some(flown), Some(from_tug)) = (x4::c::refer(flown), x4::c::refer(from_tug)) {
                super::jumps(flown, from_tug);
            }
        }
    }
}

//! A super highway's own scene, while the PCs share the sectors out by the rule `near` (`highways::apart`).
//! Such a highway is in no sector, so the table of scenes has none for it, and X4 answers with A when its player flies there or is
//! in the sector it leads to. With shared sectors A is each PC's own player's, so a ship there got its body on some PCs only, and
//! beside what lies in that player's sector.
//! From now on a highway that a player flies on has one of these scenes, and nothing else is in it: from the first latch at which
//! that player is a view point there, which is in the same step on every PC, to the first at which nobody is. Its middle is the
//! highway itself, whose frame goes along with who flies there (region_camera's highway part). Any other has none, and X4's own
//! answer does not count. A player who is in a sector gives none: the PCs have that ship at different places.
//! One for each player there can be, made with the others, so there is always a free one. Only those in use are stepped.
//! The table of scenes (determinism/attention/view_scenes) is taken from C or from Rust, as modules.txt says: the rule is here, in
//! the library either way, and both halves ask it at the same places. They give what is X4's: a new scene, a scene's middle.
//! A PC that joins has none before its first step in the session: its view points are latched without a word to the scenes. So
//! the highways get theirs where the scenes are made, too.
//! `sown_hy_rides`: how often a highway got one or lost it, and `sown_hy_no_room`, which must be 0, are equal on all PCs, but for
//! one that joined later. `sown_hy_made`: the scenes there are, one for each player there can be; 0 with the rule `near` says that
//! nobody asks this file. `sown_hy_apart`: how often X4 would have given a scene and there was none; each PC's own number, and
//! above 0 where ships come over such a highway into a player's sector. `sown_hy_refused`: how often X4 asked for a ship no view
//! point is near to, which its own second test would have given a body (determinism/attention/ship_bodies); each PC's own number.
//! `sown_hy_beyond`: of these, how often a player was near enough who is in another sector of the same cluster, or on a highway.
//! Such a one does not count (`whereabouts`): there is no scene the two could meet in, and where that sector is one player's their
//! view is one on their own PC alone, so a ship near the border would have a body there and on no other PC (READING).
//!
//! WHERE THE FRAME OF A HIGHWAY LIES THAT SOMEBODY FLIES ON (`lay`). By that frame X4 keeps the ships on it, and turns the
//! way points of others over into it and back, so by another frame each comes out a rounding apart. X4 lays it next to its
//! one player, at the end of the step's work on the world, and region_camera next to the other view points that have a
//! stand-in. With shared sectors those are each PC's own: who flies on a super highway is in no sector and has no stand-in
//! unless the first of them, so with player 1 elsewhere his PC never laid the frame of player 2's, and player 2's own PC laid
//! it from the very step on in which the ship came onto it, all others one step later, when it was a view point there too
//! (READING). MEASURED in sr11b-ride and sr12-ride: `sown_hy_cuts` 2 on PC 1 and 3 on the others, three values of
//! `sown_hy_cut_sum` on four PCs, and a freighter on that same highway, alike until then, was otherwise in its nav, its way
//! and its speed by a last bit at the reading some 90 steps later.
//! Now one rule lays them all, on every PC in the same step, the first player in the order of the slots: on a super highway from
//! the latch on that gave it its scene, in a sector nobody owns where that player's view counts on every PC. In a sector with an
//! owner a PC lays its own player's too, for the picture. X4's own block and region_camera's rule rest as long as this one holds.
//! `sown_hy_laid`, how many frames were laid at places that are everybody's, and `sown_hy_laid_sum`, made of which and where, are
//! equal on all PCs, but for one that joined later; `sown_hy_laid_own` is each PC's own.
//!
//! Not covered: a PC that joins while player 1 flies on such a highway. X4 made the bodies there with the save, in A, and there
//! they stay (`sown_hy_elsewhere`).
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed, Ordering::SeqCst};

use x4::data::{component, highway};
use x4::{Address, Row, gate, lockstep};

use super::{attention, events, highways, laid_out, leave, local, owner_now, pilot};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// One for each player.
pub(crate) const RIDES: usize = PLAYERS_MAX;
/// X4's level of a highway from which on it lays the frame where its player is; below, `highways` and `roads`.
const FROM: i32 = 8;

/// A scene, and the highway that has it, 0: none. X4 asks on any thread.
struct Ride {
    scene: AtomicUsize,
    highway: AtomicUsize,
}

/// The scenes.
static ALL: [Ride; RIDES] =
    [const { Ride { scene: AtomicUsize::new(0), highway: AtomicUsize::new(0) } }; RIDES];
/// See `sown_hy_rides`,
static RIDDEN: AtomicU64 = AtomicU64::new(0);
/// `sown_hy_no_room`,
static NO_ROOM: AtomicU64 = AtomicU64::new(0);
/// `sown_hy_apart`,
static APART: AtomicU64 = AtomicU64::new(0);
/// and `sown_hy_refused`.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// See the head.
static BEYOND: AtomicU64 = AtomicU64::new(0);
/// See `sown_hy_laid`,
static LAID: AtomicU64 = AtomicU64::new(0);
/// `sown_hy_laid_sum`,
static LAID_SUM: AtomicU64 = AtomicU64::new(0);
/// and `sown_hy_laid_own`.
static LAID_OWN: AtomicU64 = AtomicU64::new(0);

/// A highway that is flown on, and by whom.
pub(super) type Flown = (Address, Address);

/// With the other scenes, before the first step: one for each of `many` players, if the rule holds. `new` makes one, null: X4 made
/// none, and then this is false. `put` gets each with its place behind the table's.
pub(crate) fn make(many: usize, new: impl Fn() -> Address, put: impl Fn(usize, Address)) -> bool {
    for ride in &ALL {
        ride.highway.store(0, SeqCst);
        ride.scene.store(0, Relaxed);
    }
    let sums = [&RIDDEN, &NO_ROOM, &APART, &REFUSED, &BEYOND, &LAID, &LAID_SUM, &LAID_OWN];
    sums.iter().for_each(|sum| sum.store(0, Relaxed));
    let many = if super::is_near() { many } else { 0 };
    for (at, ride) in ALL.iter().enumerate().take(many) {
        let scene = new();
        if scene.is_null() {
            return false;
        }
        ride.scene.store(scene.value(), Relaxed);
        put(at, scene);
    }
    true
}

/// No highway has the scene at the place `at`: X4 need not step it.
pub(crate) fn is_idle(at: usize) -> bool {
    ALL.get(at).is_some_and(|ride| ride.highway.load(SeqCst) == 0)
}

/// The scene of `highway`, null: none.
pub(crate) fn scene(highway: Address) -> Address {
    let own = ALL.iter().find(|ride| !highway.is_null() && ride.highway.load(SeqCst) == highway.value());
    own.map_or(Address::NULL, |ride| Address::new(ride.scene.load(Relaxed)))
}

/// X4 asks for the scene of the live `highway`, on any thread. None: X4's `own` answer counts.
pub(crate) fn answer(highway: Address, own: impl Fn() -> Address) -> Option<Address> {
    highways::apart(highway)?;
    let scene = scene(highway);
    if scene.is_null() && !own().is_null() {
        APART.fetch_add(1, Relaxed);
    }
    Some(scene)
}

/// Each highway of `seen` once, with the first who is there.
pub(super) fn firsts(seen: impl Iterator<Item = Flown>) -> [Option<Flown>; RIDES] {
    let mut all = [None; RIDES];
    for flown in seen {
        let same = |own: &&mut Option<Flown>| own.is_none_or(|(highway, _)| highway == flown.0);
        if let Some(own) = all.iter_mut().find(same) {
            own.get_or_insert(flown);
        }
    }
    all
}

/// No view point is near a ship that X4 asks for, on any thread, while the PCs share the sectors. `is_beyond`: one in another
/// place is.
pub(crate) fn refused(is_beyond: bool) {
    REFUSED.fetch_add(1, Relaxed);
    BEYOND.fetch_add(is_beyond.into(), Relaxed);
}

/// The place the live `object` is in, of those that have a scene of their own: the highway it is on, or its sector.
pub(crate) fn whereabouts(object: Address) -> Option<Address> {
    highways::apart(object).or_else(|| local::sector_of(object.value()))
}

/// Every PC in the same step, before the levels are worked out: `points` are the live view points just latched, in the order of
/// the slots. `anchor` lays a scene's middle where a view point is. `joins`: see `highways::bodies_anew`.
pub(crate) fn latch(points: &[Address], joins: bool, anchor: impl Fn(Address, Address)) {
    let there = |&point: &Address| Some((highways::apart(point)?, point));
    let now = firsts(points.iter().filter(|point| !point.is_null()).filter_map(there));
    for ride in &ALL {
        let highway = Address::new(ride.highway.load(SeqCst));
        if highway.is_null() || now.iter().flatten().any(|own| own.0 == highway) {
            continue;
        }
        ride.highway.store(0, SeqCst);
        RIDDEN.fetch_add(1, Relaxed);
        highways::bodies_anew(highway, Address::NULL, false);
    }
    for &(highway, point) in now.iter().flatten() {
        let is_new = scene(highway).is_null();
        if is_new {
            let is_free = |own: &&Ride| own.highway.load(SeqCst) == 0 && own.scene.load(Relaxed) != 0;
            let Some(free) = ALL.iter().find(is_free) else {
                NO_ROOM.fetch_add(1, Relaxed);
                continue;
            };
            free.highway.store(highway.value(), SeqCst);
            RIDDEN.fetch_add(1, Relaxed);
        }
        anchor(scene(highway), point);
        if is_new {
            highways::bodies_anew(highway, scene(highway), joins);
        }
    }
}

/// Where the live `zone` is that lies in no sector: the highway, if that is a place of its own, else null. A stays with those who
/// stay where view point 1 was, and does not go along on the highway.
pub(crate) fn place_of(zone: Address) -> Address {
    highways::apart(zone).unwrap_or(Address::NULL)
}

/// Where a highway is that somebody flies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lies {
    /// In no sector, and it has a scene of its own, or not yet.
    Apart(bool),
    /// In the sector of the PC in this slot; 0: nobody's.
    In(u32),
}

/// The frame of such a highway goes along with the player in a slot, who `is_own`, this PC's, or not, and whose view `counts`
/// on every PC, or not. The same on every PC but where the sector has an owner.
pub(super) const fn goes_along(lies: Lies, is_own: bool, counts: bool) -> bool {
    match lies {
        Lies::Apart(has_scene) => has_scene,
        Lies::In(0) => counts,
        Lies::In(_) => is_own || counts,
    }
}

/// The highway the live `ship` flies on, and what flies there: the ship, or the one it is aboard.
fn flown_on(ship: Address) -> Option<Flown> {
    let highway = attention::chain(ship).find(|&at| laid_out::is_space(at))?;
    let aboard = attention::chain(ship).take_while(|&at| at != highway);
    let flies = aboard.filter(|&at| pilot::is_ship(at)).last()?;
    laid_out::is_highway(highway).then_some((highway, flies))
}

/// The frame thread, every PC at the end of a step's work on the world, where X4 lays the frame of the highway its one player
/// flies on. `put` lays that of a highway where somebody who flies there is; false: it could not. False: the rule does not hold,
/// and X4's own does.
pub(crate) fn lay(put: impl Fn(Address, Address) -> bool) -> bool {
    if !super::is_near() {
        return false;
    }
    let mut done = [Address::NULL; RIDES];
    for (to, slot) in (1..=PLAYERS_MAX as u32).enumerate() {
        let ship = view_points::player_ship(slot).map(Address::of);
        let Some((highway, flies)) = ship.and_then(flown_on) else { continue };
        if done.contains(&highway) || attention::here(highway) < FROM {
            continue;
        }
        let lies = match highways::apart(highway) {
            Some(_) => Lies::Apart(!scene(highway).is_null()),
            None => Lies::In(owner_now(local::sector_key(highway.value()))),
        };
        let is_own = slot == view_points::local_slot_now();
        if !goes_along(lies, is_own, super::view_counts(slot) == Some(true)) {
            continue;
        }
        done[to] = highway;
        if put(flies, highway) {
            note(highway, slot, matches!(lies, Lies::Apart(_) | Lies::In(0)));
        }
    }
    true
}

/// The frame of the live `highway` was laid by the player in `slot`; `is_everybodys`: on every PC in this step.
fn note(highway: Address, slot: u32, is_everybodys: bool) {
    if !is_everybodys {
        events::count(&LAID_OWN);
        return;
    }
    let runtime = highway.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let at = highway.offset(highway::SPLINE_PARAMETER).load_plain::<u32>();
    let key = leave::key_by_all(runtime).unwrap_or(0);
    events::count(&LAID);
    let sum = lockstep::seed(LAID_SUM.load(Relaxed), gate::tick(), key, at.into(), slot.into(), 0);
    LAID_SUM.store(sum, Relaxed);
}

/// Add the counters of the frames to theirs, `PERF_HANDS`.
pub(super) fn player_fields(row: &mut Row<'_>) {
    row.u64("sown_hy_laid", LAID.load(Relaxed));
    row.hex64("sown_hy_laid_sum", LAID_SUM.load(Relaxed));
    row.u64("sown_hy_laid_own", LAID_OWN.load(Relaxed));
}

/// Add these counters to their row.
pub(super) fn fields(row: &mut Row<'_>) {
    let made = ALL.iter().filter(|ride| ride.scene.load(Relaxed) != 0).count();
    row.u64("sown_hy_made", made as u64);
    row.u64("sown_hy_rides", RIDDEN.load(Relaxed));
    row.u64("sown_hy_no_room", NO_ROOM.load(Relaxed));
    row.u64("sown_hy_apart", APART.load(Relaxed));
    row.u64("sown_hy_refused", REFUSED.load(Relaxed)).u64("sown_hy_beyond", BEYOND.load(Relaxed));
}

/// What C asks (determinism/attention/view_scenes/rides.h, and determinism/attention/region_camera/answers.h for the frames).
mod to_c {
    use x4::Address;

    /// A new scene of X4's, null: none.
    type NewFn = extern "C" fn() -> Address;
    /// X4's own answer for a highway.
    type OwnFn = extern "C" fn(Address) -> Address;
    /// The scene, the view point its middle goes to.
    type AnchorFn = extern "C" fn(Address, Address);

    x4::c_api_function! { [] x4sown rides_make(many: u32, new: NewFn, out: Address) -> i32 = {
        let put = |at: usize, scene: Address| out.offset(at * size_of::<usize>()).store_plain::<Address>(scene);
        i32::from(super::make(many as usize, || new(), put))
    } }
    x4::c_api_function! { [] x4sown rides_latch(points: Address, count: u32, joins: i32, anchor: AnchorFn) = {
        let mut all = [Address::NULL; super::RIDES];
        let of = |at: usize| points.offset(at * size_of::<usize>()).load_plain::<Address>();
        all.iter_mut().enumerate().take(count as usize).for_each(|(at, own)| *own = of(at));
        super::latch(&all, joins != 0, |scene, point| anchor(scene, point));
    } }
    x4::c_api_function! { [] x4sown ride_answer(highway: Address, own: OwnFn, out: Address) -> i32 = {
        let scene = super::answer(highway, || own(highway));
        out.store_plain::<Address>(scene.unwrap_or(Address::NULL));
        i32::from(scene.is_some())
    } }
    x4::c_api_function! { [] x4sown ride_scene(highway: Address) -> Address = super::scene(highway) }
    x4::c_api_function! { [] x4sown ride_idle(at: u32) -> i32 = i32::from(super::is_idle(at as usize)) }
    /// Lays the frame of a highway: who flies there, the highway. Not 0: it did.
    type LayFn = extern "C" fn(Address, Address) -> i32;
    x4::c_api_function! { [] x4sown rides_lay(put: LayFn) -> i32 = {
        i32::from(super::lay(|flies, highway| put(flies, highway) != 0))
    } }
    x4::c_api_function! { [] x4sown ride_place(zone: Address) -> Address = super::place_of(zone) }
}

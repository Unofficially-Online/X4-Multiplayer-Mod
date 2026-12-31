//! How near players are to what is on a super highway, by the rule `near`. Such a highway lies in a cluster and in no sector:
//! nobody owns it, every PC works it out with the ships on it, and so every PC must have them at the same level. But a PC
//! counts its own player's view alone while nothing near that player is nobody's, and X4 gives a highway its level by the
//! viewer: whose zone it leads to, or how far away it is; and a ship on it that of the highway, and 9 to those next to the
//! viewer (READING). So the ships beside a player at a gate would fly in full detail on one PC alone, and what a mission's
//! script does when a ship comes into view would be done there alone.
//! From now on, for what is on such a highway:
//! - the highway is `VISIBLE` while a player is, or is about to be, in a sector of its cluster, and else `ELSEWHERE`. Which
//!   sectors these are every PC knows in the same step (`travel`);
//! - a player who is in a sector is no viewer of it, on their own PC neither: the PCs have that ship at different places;
//! - who flies on it is a viewer on every PC, for that ship is at the same place everywhere (`near::is_between`), and it is
//!   `NEARBY` from the step on in which it gets there.
//!
//! So a ship that passes close to a player at a gate is at 7 there and not at 9: it is seen, and X4 leaves out what it does for
//! ships one could touch. The sectors of such a cluster have owners as any other.
//! By a join everybody's view counts and X4's rule is the same everywhere as soon as nobody owns a sector (`holds`).
//! X4 also lays the frame of such a highway, by which it keeps the ships on it, at the end where its player is: at the
//! beginning by a player in the sector it leads from, at the end by one in the sector it leads to, and else it stays. Each PC
//! asked for its own player, and by two frames a ship that came onto the highway was some millimetres apart. Now X4 is told
//! the same sector on every PC (`world_for`): that of the first player, in the order of the slots, in the highway's cluster.
//! While somebody flies on it X4 does not ask (it does by the levels 5 to 7, and then the highway has 8 or more): the frame
//! goes along with who flies there, by one rule on every PC (`rides::lay`).
//! And X4 gives a ship there a body to be touched by, in the scene of its own player, when it is within 250 km of that scene's
//! middle, or of the player: each PC's own again. Two ships on their way between two sectors had bodies on three PCs and none on
//! the fourth (MEASURED, n4-on-03, which parted at step 2,121 by a touch). Now such a highway is a place `apart`:
//! it has a scene of its own while a player flies on it, the same on every PC, and else none
//! (determinism/attention/view_scenes/rides), and a ship there has a body when one of those who fly on it is near
//! (determinism/attention/ship_bodies/near_resolve).
//!
//! Not covered: the level of the cluster itself, of its suns, planets and regions. The frame of a highway inside a sector,
//! which X4 lays next to the player's camera: `roads`.
//! `sown_hy_sum` is made of the level of every ship on the highways in view, look by look: equal on all PCs, as are all but
//! `sown_hy_full`, which must be 0. A PC that joined late counts `sown_hy_turns` and this number from its own beginning, and so
//! has others with no fault. Rows in `PERF_UNLIKE`. In `PERF_MORE`: `sown_hy_cuts`, highways in view whose frame is not at the
//! beginning, and `sown_hy_cut_sum`, made of where each has it, look by look, are equal on all PCs, the sum as `sown_hy_sum`.
//! `sown_hy_shown`, how often X4 was shown such a world, is each PC's own number, and above 0 wherever there is a super highway.
//! In `PERF_NEWER`: `sown_hy_bodies`, ships on the highways in view with a body at the last look, and `sown_hy_body_sum`, made of
//! which these are, look by look: equal on all PCs, the sum as `sown_hy_sum`. `sown_hy_elsewhere`: how often a look found one of
//! them in another scene than its highway's own. MUST STAY 0: such a ship touches none of the others.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{class_id, component, destructible, physics_body_record, sector, universe};
use x4::{Address, Component, Row, gate, lockstep};

use super::attention::{self, Kind, NEARBY, chain};
use super::events::count;
use super::{PLAN, built, laid_out, leave, near, pilot, rides, travel};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::perf::pipe_path;

/// See `CAN_HAVE`: the ship. Not 0: yes.
type CanHaveFn = extern "C" fn(Address) -> u8;
/// See `IS_TO_HAVE`: the ship, its level. Not 0: yes.
type IsToHaveFn = extern "C" fn(Address, i32) -> u8;
/// See `GETS` and `LOSES`: the ship.
type ChangeFn = extern "C" fn(Address);

/// X4's levels: somewhere in the galaxy,
const ELSEWHERE: i32 = 2;
/// in view,
const VISIBLE: i32 = 7;
/// and the least that X4 gives a highway by its viewer: next to them. Below that it answers with the level of the cluster.
const NEXT: i32 = 6;
/// X4's level that means: work it out.
const ANEW: i32 = 1;
/// Clusters with players at most: where each is, waits to arrive and is about to fly to, and those of a test.
const CLUSTERS: usize = 32;
/// Things on one highway at most.
const THINGS: usize = 512;
/// How far along a highway its frame is, from 0 to 1.
const CUT: usize = 0x560;
/// Functions of a ship by their place in its list: whether it can have bodies at all, whether it is to have them at a level;
/// it gets them, it loses them. X4 asks and calls them so when a ship's level changes (0x51aa10).
const CAN_HAVE: usize = 0x1b50;
const IS_TO_HAVE: usize = 0x1b60;
const GETS: usize = 0x1c40;
const LOSES: usize = 0x1c48;
/// X4 finds the player's sector by two words: its world's for the player, and the player's for what they hang in. One block that
/// is its own player has both; all zeros, it has none.
const WORDS: usize = universe::PLAYER.offset / 8 + 1;

/// The rule above holds, not X4's own.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// Somebody joined at the last look.
static WAS_CLOSED: AtomicBool = AtomicBool::new(true);
/// Where the clusters with a player are in memory, in order, behind as many zeros as there is room.
static SEEN: [AtomicUsize; CLUSTERS] = [const { AtomicUsize::new(0) }; CLUSTERS];
/// For each of them the world X4 is shown, whose player is in the sector of the first player there. The last: nobody.
static WORLDS: [[AtomicUsize; WORDS]; CLUSTERS + 1] =
    [const { [const { AtomicUsize::new(0) }; WORDS] }; CLUSTERS + 1];

/// Looks at which other clusters had players, or the rule came or went.
static TURNS: AtomicU64 = AtomicU64::new(0);
/// Ships and highways in view at the last look,
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// and one number made of their levels, look by look.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Highways in view whose frame was not at the beginning at the last look,
static CUTS: AtomicU64 = AtomicU64::new(0);
/// and one number made of where each had it, look by look.
static CUT_SUM: AtomicU64 = AtomicU64::new(0);
/// Ships in view with a body at the last look,
static BODIES: AtomicU64 = AtomicU64::new(0);
/// and one number made of which, look by look.
static BODY_SUM: AtomicU64 = AtomicU64::new(0);
/// See `sown_hy_elsewhere`.
static STRAY: AtomicU64 = AtomicU64::new(0);
/// How often X4 was shown one of `WORLDS`.
static SHOWN: AtomicU64 = AtomicU64::new(0);
/// Clusters and things there was no room for: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);

/// What holds for a thing on every PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Least {
    /// Its level, if nobody who flies there is nearer.
    pub(crate) level: i32,
    /// It is the highway itself: X4's rule, asked with nobody near as the viewer, answers with the level of the cluster, and that
    /// is each PC's own.
    pub(crate) is_highway: bool,
}

impl Least {
    /// The level where X4's rule gives `seen` for those who fly on such a highway, be it another one far away.
    pub(crate) const fn with(self, seen: i32) -> i32 {
        let is_clusters = self.is_highway && seen < NEXT;
        if is_clusters || seen < self.level { self.level } else { seen }
    }
}

/// A new game.
pub(super) fn forget() {
    IS_ON.store(false, Relaxed);
    WAS_CLOSED.store(true, Relaxed);
    SEEN.iter().for_each(|seen| seen.store(0, Relaxed));
    WORLDS.iter().for_each(|world| show(world, 0));
    for sum in [&TURNS, &SHIPS, &SUM, &CUTS, &CUT_SUM, &BODIES, &BODY_SUM, &STRAY, &SHOWN, &FULL] {
        sum.store(0, Relaxed);
    }
}

/// The cluster the live `space` lies in, if that is a super highway: one in no sector.
fn cluster_of(space: Address) -> Option<Address> {
    if !laid_out::is_highway(space) {
        return None;
    }
    let is_cluster = |own: Address| laid_out::is(own, class_id::proposed::CLUSTER as i32);
    let around = chain(space).skip(1).find(|&own| is_cluster(own) || laid_out::is(own, sector::CLASS_ID))?;
    is_cluster(around).then_some(around)
}

/// The super highway the live `object` is, or is on, if that is a place of its own: from the first to the last step of a session
/// with the rule `near`, on every PC.
pub(crate) fn apart(object: Address) -> Option<Address> {
    if !super::is_near() {
        return None;
    }
    let space = chain(object).find(|&at| laid_out::is_space(at))?;
    cluster_of(space).map(|_| space)
}

/// See `Least`: of a highway or of a thing on it, with players in the highway's cluster or not; the thing is a player's ship or
/// not.
pub(super) const fn level(is_highway: bool, is_seen: bool, is_players: bool) -> Least {
    let level = match (is_highway, is_seen, is_players) {
        (true, true, _) => VISIBLE,
        (true, false, _) => ELSEWHERE,
        (false, _, true) => NEARBY,
        (false, _, false) => 0,
    };
    Least { level, is_highway }
}

/// X4 works out the level of `object`. None: it is on no super highway, or X4's own rule holds.
pub(crate) fn least(object: Option<Component>) -> Option<Least> {
    if !IS_ON.load(Relaxed) {
        return None;
    }
    let own = Address::of(object?);
    let space = chain(own).find(|&at| laid_out::is_space(at))?;
    let cluster = cluster_of(space)?.value();
    let is_seen = SEEN.iter().any(|seen| seen.load(Relaxed) == cluster);
    let is_players = (1..=PLAYERS_MAX as u32).any(|slot| view_points::player_ship_addr(slot) == Some(own));
    Some(level(own == space, is_seen, is_players))
}

/// The player in `slot` looks at what is on such a highway, on every PC.
pub(crate) fn looks_there(slot: u32) -> bool {
    near::is_between(slot)
}

/// The rule holds: by `near`, and by a join until X4's own is the same everywhere, for which no sector may have an owner and
/// everybody's view must count. That it does from the step after the look that found somebody joining.
pub(super) const fn holds(is_near: bool, is_owned: bool, is_closed: bool, was_closed: bool) -> bool {
    is_near && (is_owned || !is_closed || !was_closed)
}

/// `all`, those of `clusters` and no other, in order behind as many zeros as there is room. False: there was none for some.
pub(super) fn gather(all: &mut [usize; CLUSTERS], clusters: impl Iterator<Item = usize>) -> bool {
    *all = [0; CLUSTERS];
    let mut is_whole = true;
    for cluster in clusters.filter(|&own| own != 0) {
        if !all.contains(&cluster) {
            // The least is a zero as long as there is room.
            is_whole &= all[0] == 0;
            all[0] = cluster;
            all.sort_unstable();
        }
    }
    is_whole
}

/// `sector` is that of a player in `cluster`: the first one named counts.
pub(super) fn keep_first(all: &mut [(usize, usize); CLUSTERS], cluster: usize, sector: usize) {
    if let Some(own) = all.iter_mut().find(|own| own.0 == 0 || own.0 == cluster).filter(|own| own.0 == 0) {
        *own = (cluster, sector);
    }
}

/// The player of `world` is in the live `sector`, or in none with 0.
pub(super) fn show(world: &[AtomicUsize; WORDS], sector: usize) {
    world[component::PARENT.offset / 8].store(sector, Relaxed);
    let player = if sector == 0 { 0 } else { world.as_ptr() as usize };
    world[universe::PLAYER.offset / 8].store(player, Relaxed);
}

/// X4 is about to lay the frame of the live `highway` where its player is: the world it finds the player in. Null: its own, for
/// that is the same on every PC, or the highway is in a sector.
pub(crate) fn world_for(highway: Address) -> Address {
    if !IS_ON.load(Relaxed) || highway.is_null() {
        return Address::NULL;
    }
    let Some(cluster) = cluster_of(highway) else {
        return Address::NULL;
    };
    count(&SHOWN);
    let at = SEEN.iter().position(|seen| seen.load(Relaxed) == cluster.value()).unwrap_or(CLUSTERS);
    Address::new(WORLDS[at].as_ptr() as usize)
}

/// The sector at `place` of the plan.
fn sector_at(place: usize) -> Option<Address> {
    let (key, _) = PLAN.named(place)?;
    leave::here(key)
}

/// The cluster of that sector.
fn cluster_at(place: usize) -> Option<Address> {
    chain(sector_at(place)?).find(|&own| laid_out::is(own, class_id::proposed::CLUSTER as i32))
}

/// The super highways of the live `cluster`.
fn highways(cluster: Address) -> impl Iterator<Item = Address> {
    built::children(cluster).filter(|&own| laid_out::is_highway(own))
}

/// Every PC in the same step, behind each look at where the players are: `homes` are the places of the sectors they are in or
/// about to be in, in the order of the slots; `is_closed`: somebody joins.
pub(super) fn look(homes: impl Iterator<Item = usize>, is_closed: bool) {
    let is_owned = (0..PLAN.count()).any(|place| PLAN.named(place).is_some_and(|(_, slot)| slot != 0));
    let is_on = holds(super::is_near(), is_owned, is_closed, WAS_CLOSED.swap(is_closed, Relaxed));
    let mut now = [0; CLUSTERS];
    let mut first = [(0, 0); CLUSTERS];
    let homes = homes
        .filter(|_| is_on)
        .filter_map(|home| Some((cluster_at(home)?.value(), sector_at(home)?.value())));
    let homes = homes.inspect(|&(cluster, sector)| keep_first(&mut first, cluster, sector));
    if !gather(&mut now, homes.map(|(cluster, _)| cluster)) {
        count(&FULL);
    }
    for (world, own) in WORLDS.iter().zip(now) {
        let sector =
            first.iter().find(|&&(cluster, _)| own != 0 && cluster == own).map_or(0, |&(_, sector)| sector);
        show(world, sector);
    }
    let before: [usize; CLUSTERS] = core::array::from_fn(|at| SEEN[at].load(Relaxed));
    if IS_ON.load(Relaxed) {
        sum_up(&before);
    }
    let is_turned = IS_ON.swap(is_on, Relaxed) != is_on;
    if !is_turned && now == before {
        return;
    }
    SEEN.iter().zip(now).for_each(|(seen, own)| seen.store(own, Relaxed));
    count(&TURNS);
    let is_first = |&place: &usize| (0..place).all(|other| PLAN.cluster(other) != PLAN.cluster(place));
    let changes = |own: &Address| is_turned || now.contains(&own.value()) != before.contains(&own.value());
    let clusters = (0..PLAN.count()).filter(is_first).filter_map(cluster_at).filter(changes);
    pipe_path::before_lock(); // a pass at work goes over what makes ships fly
    travel::between_steps(|| clusters.flat_map(highways).for_each(renew));
}

/// What is on the live `highway`: in it, or in the scene X4 makes there while a player flies on it, to which it gives the other
/// ships (0x5f0320).
fn on(highway: Address) -> impl Iterator<Item = Address> {
    let scene = highway.offset(x4::data::highway::SCENE).load_plain::<Address>();
    let in_scene = (!scene.is_null()).then(|| built::children(scene));
    built::children(highway).chain(in_scene.into_iter().flatten())
}

/// The live `highway` and all on it, and how many: what X4 does with them may change its own list.
fn all_on(highway: Address) -> ([Address; THINGS], usize) {
    let mut things = [Address::NULL; THINGS];
    let mut many = 0;
    for own in core::iter::once(highway).chain(on(highway)) {
        match things.get_mut(many) {
            Some(to) => {
                *to = own;
                many += 1;
            }
            None => count(&FULL),
        }
    }
    (things, many)
}

/// Every PC between the same two steps: the live `highway` got a scene, or lost it. X4 asks for a ship's bodies when its level
/// changes, and else by its flight when somebody is next to it, so one that stays in view would keep a body in a scene that
/// another place has later. All there are asked now, as X4 does it when the level changes.
/// `scene`: that scene, null: none. A body that X4 made in another one before is made again there, but for `stays`: this PC joins
/// just now, and a body it makes takes a number that the others gave long ago.
pub(crate) fn bodies_anew(highway: Address, scene: Address, stays: bool) {
    let (things, many) = all_on(highway);
    pipe_path::before_lock();
    travel::between_steps(|| {
        for &ship in things[..many].iter().filter(|&&own| pilot::is_ship(own)) {
            ask_for_bodies(ship, |own| own.value() == scene.value() || stays);
        }
    });
}

/// X4 is asked whether the live `ship` is to have bodies, as it asks itself when the ship's level changes, and they come or go.
/// `is_right`: a body in this scene can stay. Whether it lost some, and whether it got some; None: it can have none at all.
pub(super) fn ask_for_bodies(ship: Address, is_right: impl FnOnce(Address) -> bool) -> Option<[bool; 2]> {
    let list = ship.load_plain::<Address>();
    let can_have = list.offset(CAN_HAVE).load_plain::<Address>().as_c_fn::<CanHaveFn>();
    let is_to_have = list.offset(IS_TO_HAVE).load_plain::<Address>().as_c_fn::<IsToHaveFn>();
    can_have.filter(|can_have| can_have(ship) != 0)?;
    let is_to_have = is_to_have.is_some_and(|ask| ask(ship, attention::here(ship)) != 0);
    let change = |at: usize| {
        if let Some(change) = list.offset(at).load_plain::<Address>().as_c_fn::<ChangeFn>() {
            change(ship);
        }
    };
    let [goes, comes] = body_steps(is_to_have, body_scene(ship).map(is_right));
    if goes {
        change(LOSES);
    }
    if comes {
        change(GETS);
    }
    Some([goes, comes])
}

/// X4 takes away what the live `ship` has of bodies.
pub(super) fn takes_bodies(ship: Address) {
    let list = ship.load_plain::<Address>();
    if let Some(change) = list.offset(LOSES).load_plain::<Address>().as_c_fn::<ChangeFn>() {
        change(ship);
    }
}

/// Whether a ship loses the bodies it has, and gets some: `is_to_have` them, and whether those it has are at the right place;
/// None: it has none.
pub(super) const fn body_steps(is_to_have: bool, is_right: Option<bool>) -> [bool; 2] {
    match is_right {
        Some(is_right) => [!is_to_have || !is_right, is_to_have && !is_right],
        None => [false, is_to_have],
    }
}

/// The scene the body of the live `ship` is in; None: it has none.
pub(super) fn body_scene(ship: Address) -> Option<Address> {
    let record = ship.offset(destructible::PHYSICS_RECORDS).load_plain::<Address>();
    (!record.is_null()).then(|| record.offset(physics_body_record::proposed::SCENE).load_plain::<Address>())
}

/// X4 works out the level of the live `highway` anew, and then of all on it: what X4 passes on by itself has no second effect.
fn renew(highway: Address) {
    let (things, many) = all_on(highway);
    for own in things[..many].iter().filter_map(|own| own.component()) {
        // One without a level of its own would be given this number for one.
        if own.in_universe().is_some_and(|is_in| is_in != 0) {
            own.set_attention(ANEW);
        }
    }
}

/// The levels of what is on the highways of these clusters go into the number.
fn sum_up(clusters: &[usize; CLUSTERS]) {
    let (mut sum, mut many) = (0u64, 0u64);
    let (mut cut_sum, mut cuts) = (0u64, 0u64);
    let (mut body_sum, mut bodies) = (0u64, 0u64);
    for cluster in clusters.iter().filter(|&&own| own != 0) {
        for highway in highways(Address::new(*cluster)) {
            let cut = highway.offset(CUT).load_plain::<u32>();
            cut_sum = cut_sum.wrapping_add(attention::mark(attention::runtime_of(highway), cut as i32));
            cuts += u64::from(cut != 0);
            let scene = rides::scene(highway);
            let ships = on(highway).filter(|&own| attention::kind_of(own) == Kind::Outer);
            for own in core::iter::once(highway).chain(ships) {
                sum = sum.wrapping_add(attention::mark(attention::runtime_of(own), attention::here(own)));
                many += 1;
                if let Some(own_scene) = Some(own).filter(|&own| pilot::is_ship(own)).and_then(body_scene) {
                    STRAY.fetch_add(u64::from(own_scene.value() != scene.value()), Relaxed);
                    body_sum = body_sum.wrapping_add(attention::mark(attention::runtime_of(own), 1));
                    bodies += 1;
                }
            }
        }
    }
    SHIPS.store(many, Relaxed);
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), sum, many, 0, 0), Relaxed);
    CUTS.store(cuts, Relaxed);
    CUT_SUM.store(lockstep::seed(CUT_SUM.load(Relaxed), gate::tick(), cut_sum, cuts, 0, 0), Relaxed);
    BODIES.store(bodies, Relaxed);
    BODY_SUM.store(lockstep::seed(BODY_SUM.load(Relaxed), gate::tick(), body_sum, bodies, 0, 0), Relaxed);
}

/// Add this file's counters to their row.
pub(super) fn fields(row: &mut Row<'_>) {
    let clusters = SEEN.iter().filter(|seen| seen.load(Relaxed) != 0).count();
    row.u64("sown_hy_on", IS_ON.load(Relaxed).into());
    row.u64("sown_hy_clusters", clusters as u64);
    row.u64("sown_hy_turns", TURNS.load(Relaxed));
    row.u64("sown_hy_ships", SHIPS.load(Relaxed));
    row.hex64("sown_hy_sum", SUM.load(Relaxed));
    row.u64("sown_hy_full", FULL.load(Relaxed));
}

/// The newest ones.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_hy_cuts", CUTS.load(Relaxed));
    row.hex64("sown_hy_cut_sum", CUT_SUM.load(Relaxed));
    row.u64("sown_hy_shown", SHOWN.load(Relaxed));
}

/// Those of the bodies.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_hy_bodies", BODIES.load(Relaxed));
    row.hex64("sown_hy_body_sum", BODY_SUM.load(Relaxed));
    row.u64("sown_hy_elsewhere", STRAY.load(Relaxed));
    rides::fields(row);
}

/// What C asks: X4's own setting of a highway's frame (determinism/attention/region_camera).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown highway_world(highway: Address) -> Address = super::world_for(highway) }
}

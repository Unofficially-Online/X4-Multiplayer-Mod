//! A player whose view this PC leaves out (`near`) still holds the physics scene of the sector they are in. X4 gives the room
//! a player is in, and what it lies in, its highest level (11, "in a room"), here for every player and whoever's view counts.
//! What has that level keeps its bodies, and X4 never asks again which scene they are to be in. The table of scenes
//! (determinism/attention/view_scenes) went by the view points alone: with the view it gave the sector's scene away, and when
//! the view came back the sector got another one. All else there had lost its bodies and got new ones in that; the ship a
//! player walked in stayed behind in the old one.
//! MEASURED (docks12-floor2, 0512): player 2 walked in a docked ship, whose sector gave its scene D up on player 1's PC in
//! step 1,220 and got B in 1,640. Player 1 came aboard in 1,820: they stood in B, the ship was in D, and they fell through
//! its floor onto the dock below, on their own PC alone. On the other PC, which kept one scene, the floor was there.
//! So whoever is there counts for the table, as in a session without owners: it keeps the scene, A stays with a sector where
//! such a player is, and their ship takes the scene along into another sector if nothing else is in it. Nothing else asks here:
//! the levels, and with them what X4 works out in full, go by the views as before.
//! `sown_lo_held`: steps of players left out whose sector has a scene; each PC's own number, above 0 where players are apart.
//! `sown_lo_without`: such steps without one, for none was free; the goal is 0. `sown_lo_apart`: steps of a player, left out
//! or not, whose ship has its body in another scene than its sector's, and had it so in the step before; the goal is 0. (One
//! step is right: a ship that comes into another sector gets its bodies anew behind the table.)
//!
//! A SCENE DOES NOT GO TO ANOTHER SECTOR WHILE SOMETHING STANDS IN IT. When the last player had left a sector, its scene went to
//! another one in the same latch: X4's first scene back to this PC's own player, one of the table along with the player who
//! left. In a session without owners the levels of all that player left behind fall in that latch, and its bodies are gone
//! before the physics runs. Here they stay for a while. A body knows its place only from the middle of its scene, and in the
//! first step behind that X4 begins the movement of whatever the physics has just pushed anew from where its body is by the
//! scene's middle (0xbfb00, 0xbed10, READING): that lay in the other sector by then.
//! MEASURED (shipped82, kit 0582, both saves of 5,222): player 1 left 9e573 in about 4,139. On player 2's PC seven of the 218
//! ships of that sector's fight lay 382,700 km out behind it, each where it would be an ordinary place in player 2's own sector.
//! X4 made a zone for them there (4,213), which the owner's PC never had, and no turn came before 5,471. battle3-0582 has such
//! zones on both PCs that do not own the sector, in one step; in decks308-0582 a scene went along six times.
//! So the scene rests with its sector until it is empty (`rests`), and the other sector has one of its own meanwhile.
//! `sown_lo_rests`, in `PERF_NOW`: how often a latch found it so, each PC's own number; above 0 says that this was needed.
//! And a scene of the table that was given back 600 steps ago is free for the next sector, whatever still stands in it. So who
//! needs one gets an empty or unused one, or a new one (`may_take`), and one with something in it only when there is no other:
//! `sown_lo_full`, how often that was, each PC's own number, goal 0. That it ever happened was not seen: READING.
//! X4'S OWN FIRST SCENE goes along with the first view, whoever's that is on this PC, when that leaves a sector where nobody
//! stays, and it asks nobody. MEASURED (shipped84, kit 0584 with all of the above, both saves of 5,232): on player 2's PC it
//! went along with player 1's view out of 9e573 in 1,339 and back in 2,579, and seven ships of that sector, which player 1's PC
//! works out, lay 258,600 km out behind it, off by just the way between the two sectors; X4 made a zone for them there in 3,136.
//! INFERENCE: they had kept their bodies in it. So where another PC works out the sector that is left, that scene stays there, too,
//! until it is empty (`home_rests`), and the view gets one of the table, as it does when another player stays behind. In a
//! sector this PC works out, or every PC, what the view leaves loses its bodies in that very latch, as in X4: nothing changes.
//! `sown_lo_homes`, in `PERF_NOW`: how often it stayed so, each PC's own number; above 0 says that this was needed.
//! WHEN SUCH A SCENE IS FREE AGAIN: when nothing stands in it any more, or when the sector opens or a player comes into it, who gets
//! that very scene. X4 looks at how near a thing is only where it moves it, so what stands in a sector another PC works out keeps
//! its body until then (MEASURED: in every step from 4,139 to 5,180 at least). So each sector keeps one at most, and only one that was
//! left with bodies on this PC, which is where a meeting has ended: where players fly alone, no other PC gives the sector's things
//! bodies. There is room for 16 beside the first. `sown_lo_resting`: how many rest so now, `sown_lo_most`: the most at once, each
//! PC's own.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row};

use super::{Decides, highways, local, pilot};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// `sown_lo_held`,
static HELD: AtomicU64 = AtomicU64::new(0);
/// `sown_lo_without`,
static WITHOUT: AtomicU64 = AtomicU64::new(0);
/// `sown_lo_apart`,
static APART: AtomicU64 = AtomicU64::new(0);
/// `sown_lo_rests`,
static RESTS: AtomicU64 = AtomicU64::new(0);
/// `sown_lo_full`,
static FULL: AtomicU64 = AtomicU64::new(0);
/// `sown_lo_homes`,
static HOMES: AtomicU64 = AtomicU64::new(0);
/// `sown_lo_resting`,
static RESTING: AtomicU64 = AtomicU64::new(0);
/// and `sown_lo_most`.
static MOST: AtomicU64 = AtomicU64::new(0);
/// For each who holds a scene, by the place in the table's list: the ship that was apart from its sector at the last latch,
/// 0: none.
static WAS_APART: [AtomicU64; PLAYERS_MAX] = [const { AtomicU64::new(0) }; PLAYERS_MAX];

/// A new game.
pub(super) fn forget() {
    [&HELD, &WITHOUT, &APART, &RESTS, &FULL, &HOMES, &RESTING, &MOST]
        .into_iter()
        .chain(&WAS_APART)
        .for_each(|own| own.store(0, Relaxed));
}

/// The ship or station of the player at the place `at` among those whose view this PC left out at the last latch, in the
/// order of the slots; null: there are no more. X4 asks on any thread.
pub(crate) fn point(at: usize) -> Address {
    if !super::is_near() {
        return Address::NULL;
    }
    (1..=PLAYERS_MAX as u32).filter_map(view_points::left_out).nth(at).unwrap_or(Address::NULL)
}

/// Every latch, before the levels are worked out: who is at the place `at` in the table's list is in the ship or station
/// `point`, and the sector it lies in has the scene `scene` (null: none). `is_out`: this PC leaves that player's view out.
pub(crate) fn holds(at: usize, point: Address, scene: Address, is_out: bool) {
    if !super::is_near() {
        return;
    }
    if is_out {
        (if scene.is_null() { &WITHOUT } else { &HELD }).fetch_add(1, Relaxed);
    }
    let Some(was) = WAS_APART.get(at) else { return };
    let ship = point.offset(component::RUNTIME_ID.offset).read::<u64>().filter(|_| pilot::is_ship(point));
    let own = ship.and_then(|_| highways::body_scene(point)).filter(|own| !own.is_null());
    let (now, is_apart) = apart(was.load(Relaxed), ship.unwrap_or(0), own.is_some_and(|own| own != scene));
    was.store(now, Relaxed);
    APART.fetch_add(is_apart.into(), Relaxed);
}

/// Whether the scene of a sector no player is in any more stays with it for now; `is_empty`: nothing has a body in it.
pub(crate) fn rests(is_empty: bool) -> bool {
    let is_so = rests_by(super::is_near(), is_empty);
    RESTS.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// Whether X4's own first scene stays with `sector`, which the first view leaves and where no other player is; `is_empty`: nothing
/// has a body in it.
pub(crate) fn home_rests(sector: Address, is_empty: bool) -> bool {
    let is_elsewhere = || super::decides(local::sector_key(sector.value())) == Decides::Elsewhere;
    let is_so = rests_by(super::is_near(), is_empty) && is_elsewhere();
    HOMES.fetch_add(is_so.into(), Relaxed);
    is_so
}

/// Every latch: `many` scenes stand with something in them and with no player in their sector.
pub(crate) fn resting(many: u64) {
    if super::is_near() {
        RESTING.store(many, Relaxed);
        MOST.fetch_max(many, Relaxed);
    }
}

/// Whether a sector that needs a scene takes this free one, or looks for another first; `is_empty`: nothing has a body in it.
pub(crate) fn may_take(is_empty: bool) -> bool {
    !rests_by(super::is_near(), is_empty)
}

/// There was no other: a scene goes to a sector with something of another one in it.
pub(crate) fn taken_full() {
    FULL.fetch_add(1, Relaxed);
}

/// The rule of `rests`: only while the PCs share the sectors out, and only while something stands in it.
pub(super) const fn rests_by(is_near: bool, is_empty: bool) -> bool {
    is_near && !is_empty
}

/// The ship `ship` has its body in another scene, or not; at the last latch `was` had (0: none). What is kept for the next
/// one, and whether this step counts.
pub(super) const fn apart(was: u64, ship: u64, is_elsewhere: bool) -> (u64, bool) {
    if is_elsewhere && ship != 0 { (ship, was == ship) } else { (0, false) }
}

/// The part of the `PERF_HANDS` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_lo_held", HELD.load(Relaxed));
    row.u64("sown_lo_without", WITHOUT.load(Relaxed));
    row.u64("sown_lo_apart", APART.load(Relaxed));
}

/// Its part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_lo_rests", RESTS.load(Relaxed));
    row.u64("sown_lo_full", FULL.load(Relaxed));
    row.u64("sown_lo_homes", HOMES.load(Relaxed));
    row.u64("sown_lo_resting", RESTING.load(Relaxed)).u64("sown_lo_most", MOST.load(Relaxed));
}

/// What C asks (determinism/attention/view_scenes/left_out.h).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown left_out_view(at: u32) -> Address = super::point(at as usize) }
    x4::c_api_function! { [] x4sown scene_held(at: u32, point: Address, scene: Address, is_out: i32) = {
        super::holds(at as usize, point, scene, is_out != 0);
    } }
    x4::c_api_function! { [] x4sown scene_rests(is_empty: i32) -> i32 = i32::from(super::rests(is_empty != 0)) }
    x4::c_api_function! { [] x4sown scene_home_rests(sector: Address, is_empty: i32) -> i32 = {
        i32::from(super::home_rests(sector, is_empty != 0))
    } }
    x4::c_api_function! { [] x4sown scene_may_take(is_empty: i32) -> i32 = i32::from(super::may_take(is_empty != 0)) }
    x4::c_api_function! { [] x4sown scene_taken_full() = super::taken_full() }
    x4::c_api_function! { [] x4sown scenes_resting(many: u32) = super::resting(many.into()) }
}

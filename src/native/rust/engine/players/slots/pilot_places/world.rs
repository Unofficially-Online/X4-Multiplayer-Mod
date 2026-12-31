//! X4's side: where a ship is in its sector, and the ship put elsewhere through X4's own calls, so that its controller,
//! its physics body and X4's zones all follow.
use x4::data::{
    class_id, component, docking_bay, entity, linear_flight_control_model, navigation_agent,
    navigation_controller, pathing_manager, player_controller, positional, sector, space,
    spline_flight_control_model, thread_state, zone,
};
use x4::facts::Slot;
use x4::{Address, Component, image, pin_ok, registry, tls};

use super::carry::{Again, Flies};
use super::place::{Place, dot};
use super::road::{self, Frame, Way, ride_on};
use crate::determinism::attention::view_points::{player_ship, sector_find, zone_find};
use crate::determinism::creation::world_identity;
use crate::determinism::navigation::{nav_player, path_transforms};
use crate::determinism::physics::hit_native::access_read;
use crate::perf::sector_owner;
use crate::players::missions::mission_owners;

/// Four numbers a row, laid out as X4's vector loads want them.
#[derive(Clone, Copy)]
#[repr(C, align(16))]
pub(super) struct Rows<const N: usize>(pub(super) [[f32; 4]; N]);
/// A place and three axes.
pub(super) type Pose = Rows<4>;
/// A speed and a spin.
pub(super) type Motion = Rows<2>;

impl<const N: usize> Default for Rows<N> {
    fn default() -> Self {
        Self([[0.0; 4]; N])
    }
}

/// (object, in and out: a pose, game time, seen from this one, 0): the pose carried from the one frame to the other.
type Relative = extern "C" fn(usize, *mut [f32; 4], f64, usize, u8);
/// The same with the motion; the last: with the frames' own motion.
type RelativeMotion = extern "C" fn(usize, *mut [f32; 4], *mut [f32; 4], f64, usize, u8, u8);
/// (object, a pose or a motion in its parent's frame, game time).
type SetLocal = extern "C" fn(usize, *const [f32; 4], f64);
/// (sector, out: the zone or 0, the place).
type FindZone = extern "C" fn(usize, *mut usize, *const [f32; 4]) -> usize;
/// (space, object, its pose there): the object moves there, with X4's events for another zone and sector.
type AddChild = extern "C" fn(usize, usize, *const [f32; 4]) -> u8;
/// (pathing manager, the ship's runtime ID, a flight model's kind): behind the orders that wait, the ship gets it.
type QueueModel = extern "C" fn(usize, u64, u32);
/// (docking bay, ship): the ship lies in the bay from now on, without asking for leave; 0: the bay does not take it.
type PutShipIn = extern "C" fn(usize, usize) -> u8;

/// The flight models that fly a way planned before, by their tables: far from every player, and on autopilot.
const PLANNERS: [(u32, u32); 2] = [
    (linear_flight_control_model::global::VTABLE.rva, 3),
    (spline_flight_control_model::global::VTABLE.rva, 5),
];
/// The flight model that does nothing (X4's Forced one). Not none (0): then X4 copies the agent's whole bank of before
/// over the one just written, and 'arrived', the time of 'approaching' and an ordered flight behaviour are lost.
const FORCED: u32 = 1;

/// A docking bay.
const BAY: i32 = docking_bay::proposed::CLASS_DOCKING_BAY as i32;

/// Nothing: at the origin, straight.
const HERE: [[f32; 4]; 4] = [[0.0; 4], [1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];

/// The first three numbers of a row.
fn three(row: [f32; 4]) -> [f32; 3] {
    [row[0], row[1], row[2]]
}

/// The row of three numbers.
fn row(three: [f32; 3]) -> [f32; 4] {
    [three[0], three[1], three[2], 0.0]
}

/// X4's functions here are the ones this module knows. Asked once a session, before anything is told.
pub(super) fn is_known() -> bool {
    pin_ok(&component::function::TRANSFORM_RELATIVE_TO)
        && pin_ok(&space::proposed::function::ADD_CHILD)
        && pin_ok(&sector::proposed::pin::FIND_ZONE_AT_WHOLE)
        && pin_ok(&pathing_manager::function::QUEUE_SET_FLIGHT_CONTROL_MODEL)
        && road::is_known()
}

/// This thread's game time.
pub(super) fn now() -> f64 {
    tls::block_load(thread_state::GAME_TIME).unwrap_or(0.0)
}

/// The key every PC knows `object` by; 0: none.
fn key_of(object: Component) -> u64 {
    object.runtime_id().map_or(0, world_identity::portable_key)
}

/// This PC's object with that key.
fn object(key: u64) -> Option<Component> {
    let runtime = access_read::runtime_of(key);
    if runtime == 0 { None } else { registry::find(runtime) }
}

/// This PC has the object with that key.
pub(super) fn is_here(key: u64) -> bool {
    object(key).is_some()
}

/// `body` with X4's words about its player set to player `player`'s, who flies `ship`: its controller asks them
/// (autopilot or by hand) where the place is kept. None: refused.
fn as_pilot<R>(player: u32, ship: Component, body: impl FnOnce() -> R) -> Option<R> {
    if path_transforms::has_player_controller(Address::of(ship)) {
        mission_owners::as_player(player, body)
    } else {
        Some(body())
    }
}

/// The ship or station of player `player`, where it is now.
pub(super) fn place_of(player: u32) -> Option<Place> {
    let ship = player_ship(player)?;
    let flown = access_read::slot_of(Address::of(ship)) == player;
    let place = if flown { place_flown(player, ship) } else { place(ship) };
    place.map(|place| Place { flown, ..place })
}

/// The ship with key `ship` that player `player` flies, where it is now.
pub(super) fn place_of_key(player: u32, ship: u64) -> Option<Place> {
    place_flown(player, object(ship)?)
}

/// Where the ship that player `player` flies is now, and whether X4 flies it on a planned way.
pub(super) fn place_flown(player: u32, ship: Component) -> Option<Place> {
    let look = || place(ship).map(|place| Place { planned: is_by_order(ship), ..place });
    as_pilot(player, ship, look).unwrap_or_else(look)
}

/// `ship` flies free in space: it lies in a zone, and in no dock.
pub(super) fn is_free(ship: Component) -> bool {
    ship.parent().is_some_and(|parent| parent.is_class(zone::CLASS_ID) == Some(true))
}

/// The docking bay `ship` lies in.
fn bay_of(ship: Component) -> Option<Component> {
    ship.parent().filter(|parent| parent.is_class(BAY) == Some(true))
}

/// Where `ship` is now.
fn place(ship: Component) -> Option<Place> {
    let sector = sector_find(Some(ship))?;
    let time = now();
    let (mut pose, mut motion) = (Rows(HERE), Rows([[0.0; 4]; 2]));
    let relative = component::function::GET_TRANSFORM_AND_VELOCITY_RELATIVE_TO.as_c_fn::<RelativeMotion>();
    relative(
        Address::of(ship).value(),
        pose.0.as_mut_ptr(),
        motion.0.as_mut_ptr(),
        time,
        Address::of(sector).value(),
        0,
        1,
    );
    let place = Place {
        ship: key_of(ship),
        sector: key_of(sector),
        time,
        at: three(pose.0[0]),
        turn: [three(pose.0[1]), three(pose.0[2]), three(pose.0[3])],
        speed: three(motion.0[0]),
        spin: three(motion.0[1]),
        free: is_free(ship),
        dock: bay_of(ship).map_or(0, key_of),
        flown: false,
        planned: false,
    };
    place.is_possible().then_some(place)
}

/// `pose` seen from `from`, now seen from `to`.
fn carried(pose: &mut Pose, from: Address, to: Address, time: f64) {
    let relative = component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<Relative>();
    relative(from.value(), pose.0.as_mut_ptr(), time, to.value(), 0);
}

/// The zone of `sector` that holds `pose`; X4 makes one where there is none, as for any ship that comes into empty
/// space.
fn zone_at(sector: Component, pose: &Pose) -> Option<Component> {
    let mut found = 0;
    let sector = Address::of(sector).value();
    sector::function::FIND_ZONE_AT.as_c_fn::<FindZone>()(sector, &raw mut found, pose.0.as_ptr());
    if found == 0 {
        let make = image::address(sector::site::CREATE_TEMP_ZONE_POST_NOW.rva).as_c_fn::<FindZone>()?;
        make(sector, &raw mut found, pose.0.as_ptr());
    }
    Component::from_ptr(found as *const u8)
}

/// What became of a ship that had to be elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Done {
    /// It is there.
    Moved,
    /// It is there, in another sector.
    Crossed,
    /// It lies in a dock here: X4 alone lets it go.
    Docked,
    /// This PC has no such ship or sector, or X4 did not take it.
    Lost,
    /// It could not be set as its pilot's ship now.
    Refused,
}

/// Puts the ship of `new`, which player `player` flies, where `new` says; `step`: the seconds of a step.
pub(super) fn set(player: u32, new: &Place, step: f32) -> Done {
    let (Some(ship), Some(sector)) = (object(new.ship), object(new.sector)) else {
        return Done::Lost;
    };
    if ship.is_class(class_id::proposed::SHIP as i32) != Some(true)
        || sector.is_class(sector::CLASS_ID) != Some(true)
    {
        return Done::Lost;
    }
    if !is_free(ship) {
        return Done::Docked;
    }
    as_pilot(player, ship, || set_flown(ship, sector, new, step, (0, step))).unwrap_or(Done::Refused)
}

/// `ship` is on a highway.
pub(super) fn rides(ship: Component) -> bool {
    zone_find(Some(ship)).is_some_and(|zone| Frame::of(zone).is_road)
}

/// The same for `ship`, which stays in its sector: it is free here, flew as `told` says so many `steps` of `step` seconds ago, and
/// flies on from where it would be by now, `gain` metres a second faster in each step than in the one before, on a highway
/// along that. What X4 is told by this is carried out in the same step (perf/sector_owner/carried.rs), so the next one moves
/// the ship on from there.
pub(super) fn put(player: u32, ship: Component, told: &Place, (steps, gain): (u64, f32), step: f32) -> bool {
    let Some(sector) = sector_find(Some(ship)).filter(|_| is_free(ship)) else { return false };
    let rides = rides(ship);
    let Some(new) = told.flown_on(if rides { 0 } else { steps }, step, gain) else { return false };
    let rides = if rides { (steps, step) } else { (0, step) };
    as_pilot(player, ship, || set_flown(ship, sector, &new, 0.0, rides)) == Some(Done::Moved)
}

/// `flies`, which is seen from `frame`, as it is seen from the sector of `ship`.
pub(super) fn from_sector(ship: Component, frame: Component, flies: Flies) -> Option<Flies> {
    let sector = sector_find(Some(ship))?;
    if frame == sector {
        return Some(flies);
    }
    let [at, right, up, ahead, speed, spin] = flies;
    let (mut pose, mut axes) = (Rows([row(at), row(right), row(up), row(ahead)]), Rows(HERE));
    let mut motion: Motion = Rows([row(speed), row(spin)]);
    let (time, frame, sector) = (now(), Frame::of(frame), Address::of(sector));
    road::is_told(&frame);
    frame.to_metres(&mut pose, &mut motion);
    carried(&mut pose, frame.at, sector, time);
    carried(&mut axes, frame.at, sector, time);
    let [speed, spin] = motion.0.map(three);
    let [_, x, y, z] = axes.0;
    let along =
        |motion: [f32; 3]| core::array::from_fn(|i| motion[0] * x[i] + motion[1] * y[i] + motion[2] * z[i]);
    let [at, right, up, ahead] = pose.0.map(three);
    Some([at, right, up, ahead, along(speed), along(spin)])
}

/// Puts the ship with key `ship`, which player `player` flies and which is free here, into the docking bay with key `bay`.
/// False: this PC has no such bay or an X4 we do not know, or X4 says no, as when another ship lies there here.
pub(super) fn dock(player: u32, ship: u64, bay: u64) -> bool {
    let (Some(ship), Some(bay)) = (object(ship), object(bay)) else { return false };
    let fits = ship.is_class(class_id::proposed::SHIP as i32) == Some(true)
        && bay.is_class(BAY) == Some(true)
        && is_free(ship)
        && pin_ok(&docking_bay::function::PUT_SHIP_IN);
    if !fits {
        return false;
    }
    // X4 tells its scripts of it at once, and they may draw. We are between two steps, where the thread's random word is
    // every PC's common one: it stays as it was.
    let word = tls::random_word();
    let put_in = docking_bay::function::PUT_SHIP_IN.as_c_fn::<PutShipIn>();
    let put = || put_in(Address::of(bay).value(), Address::of(ship).value()) != 0;
    let done = sector_owner::docks_a_copy(player, || as_pilot(player, ship, put)) == Some(true);
    if let Some(word) = word {
        tls::set_random_word(word);
    }
    done
}

/// The path pass flies `ship`: on autopilot, with parked controls, or without a player's controller. X4 keeps a place it
/// is given as an order then.
fn is_by_order(ship: Component) -> bool {
    let ship = Address::of(ship);
    let controller = ship.offset(positional::MOVEMENT_CONTROLLER).read::<Address>();
    !path_transforms::has_player_controller(ship) || !controller.is_some_and(nav_player::is_by_hand)
}

/// The kind of the flight model whose table is at `table` when it flies a way planned before; `at`: where a table of
/// X4's is.
fn planner(table: usize, at: impl Fn(u32) -> usize) -> Option<u32> {
    PLANNERS.iter().find(|&&(own, _)| at(own) == table).map(|&(_, kind)| kind)
}

/// The kind of the flight model of `ship` when it flies a way planned before.
fn planner_of(ship: Component) -> Option<u32> {
    let ship = Address::of(ship);
    let controller = ship.offset(positional::MOVEMENT_CONTROLLER).read::<Address>()?;
    let agent = controller.offset(navigation_controller::AGENT).read::<Address>()?;
    if agent.offset(navigation_agent::COMPONENT).read::<Address>()? != ship {
        return None;
    }
    let table = agent.offset(navigation_agent::FLIGHT_MODEL).read::<Address>()?.read::<usize>()?;
    planner(table, |rva| image::address(rva).value())
}

/// Behind the orders of its new place, the way of `ship` is planned anew from there: X4 plans when a ship has jumped,
/// but it looks where its own set has written already, finds no jump and flies on along the old way. The flight model
/// is changed for the one that does nothing and back, as X4 does when a ship comes near a player. Not a model that
/// draws when it is made (steering): it flies on from the new place by itself. Whether it was: false for a ship that
/// flies no planned way.
fn plan_anew(ship: Component) -> bool {
    let (Some(kind), Some(id)) = (planner_of(ship), ship.runtime_id()) else { return false };
    let manager = image::load_global(&pathing_manager::global::INSTANCE).value();
    if manager == 0 {
        return false;
    }
    let queue = pathing_manager::function::QUEUE_SET_FLIGHT_CONTROL_MODEL.as_c_fn::<QueueModel>();
    for kind in [FORCED, kind] {
        queue(manager, id, kind);
    }
    true
}

/// The ship with key `ship`, which player `player` flies, stays where it is; its way is planned anew from there, when
/// it flies one free in space. Whether it is.
pub(super) fn plan_from_here(player: u32, ship: u64) -> bool {
    let Some(ship) = object(ship) else { return false };
    is_free(ship) && as_pilot(player, ship, || is_by_order(ship) && plan_anew(ship)) == Some(true)
}

/// `set`, with X4's words set to the pilot's. `waits`: the seconds until X4 carries out what it is told by this. `rides`: on a
/// highway it goes on along that for so many steps of so many seconds.
fn set_flown(ship: Component, sector: Component, new: &Place, waits: f32, rides: (u64, f32)) -> Done {
    let time = now();
    let [right, up, ahead] = new.turn;
    let by_order = is_by_order(ship);
    // An order takes the place of the way the ship makes in this step; by hand it flies on from the new place.
    let at = if by_order { new.later(new.time + f64::from(waits)).at } else { new.at };
    let pose = || Rows([row(at), row(right), row(up), row(ahead)]);
    let crossing = sector_find(Some(ship)) != Some(sector);
    if crossing {
        let mut there = pose();
        let Some(zone) = zone_at(sector, &there) else { return Done::Lost };
        carried(&mut there, Address::of(sector), Address::of(zone), time);
        let add = space::proposed::function::ADD_CHILD.as_c_fn::<AddChild>();
        add(Address::of(zone).value(), Address::of(ship).value(), there.0.as_ptr());
        if sector_find(Some(ship)) != Some(sector) {
            return Done::Lost;
        }
    }
    // After a crossing too: the zone took the ship, its controller may still have the old place.
    let Some(zone) = zone_find(Some(ship)) else { return Done::Lost };
    let mut there = pose();
    let frame = Frame::of(zone);
    carried(&mut there, Address::of(sector), frame.at, time);
    if frame.is_road {
        let (told, mut motion) = (there, motion_in(&frame, sector, new, time));
        frame.to_way(&mut there, &mut motion);
        frame.note(&told, &there);
        ride_on(&frame, &mut there, &motion, rides.0, rides.1);
    }
    set_local(ship, entity::slot::SET_PLACE, &there.0, time);
    set_speed(ship, sector, new, time);
    if by_order {
        plan_anew(ship);
    }
    if crossing { Done::Crossed } else { Done::Moved }
}

/// The speed and spin of `new`, which are seen from `sector`, along the axes of `frame`: in metres.
fn motion_in(frame: &Frame, sector: Component, new: &Place, time: f64) -> Motion {
    let mut axes = Rows(HERE);
    carried(&mut axes, frame.at, Address::of(sector), time);
    let along = |motion| row(core::array::from_fn(|i| dot(motion, three(axes.0[i + 1]))));
    Rows([along(new.speed), along(new.spin)])
}

/// The same for the zone the ship hangs in now, as X4 keeps it there.
fn set_speed(ship: Component, sector: Component, new: &Place, time: f64) {
    let Some(zone) = zone_find(Some(ship)) else { return };
    let frame = Frame::of(zone);
    let mut motion = motion_in(&frame, sector, new, time);
    if frame.is_road {
        let [right, up, ahead] = new.turn;
        let mut there = Rows([row(new.at), row(right), row(up), row(ahead)]);
        carried(&mut there, Address::of(sector), frame.at, time);
        frame.to_way(&mut there, &mut motion);
    }
    set_local(ship, entity::proposed::slot::SET_VELOCITY, &motion.0, time);
}

/// What of a ship X4 has moved into another space is set once more. `by_order`: its path pass flies it; `by_hand`: X4, which moved
/// it outside its player's scope, took it for one that is flown by hand.
const fn again(by_order: bool, by_hand: bool) -> Again {
    match (by_order, by_hand) {
        (true, _) => Again::Flight,
        (false, false) => Again::Place,
        (false, true) => Again::Nothing,
    }
}

/// See `carry::comes_out`. The controller has the place and the speed X4 gave the ship, whichever way it took: those are set by
/// the same calls, in the scope of player `player`.
pub(super) fn comes_out(player: u32, ship: Component) -> Option<(Again, [[f32; 4]; 6])> {
    let controller = Address::of(ship).offset(positional::MOVEMENT_CONTROLLER).read::<Address>()?;
    let by_hand = nav_player::is_by_hand(controller);
    let pose = Rows(controller.offset(player_controller::TRANSFORM_COPY).read::<[[f32; 4]; 4]>()?);
    let motion: Motion = Rows(controller.offset(player_controller::VELOCITY).read::<[[f32; 4]; 2]>()?);
    let done = as_pilot(player, ship, || {
        let what = again(is_by_order(ship), by_hand);
        let time = now();
        if what != Again::Nothing {
            set_local(ship, entity::slot::SET_PLACE, &pose.0, time);
        }
        if what == Again::Flight {
            set_local(ship, entity::proposed::slot::SET_VELOCITY, &motion.0, time);
        }
        what
    })?;
    let ([at, right, up, ahead], [speed, spin]) = (pose.0, motion.0);
    Some((done, [at, right, up, ahead, speed, spin]))
}

/// X4's own way to set `what` of `ship` in its zone.
fn set_local(ship: Component, slot: Slot, what: &[[f32; 4]], time: f64) {
    if let Some(set) = x4::call::vtable_entry::<SetLocal>(ship, slot) {
        set(Address::of(ship).value(), what.as_ptr(), time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the models that fly a planned way are made anew; the steering one draws two random numbers when it is made.
    #[test]
    fn only_a_planner_is_made_anew() {
        let at = |rva: u32| 0x7ff6_0000_0000 + rva as usize;
        assert_eq!(planner(at(0x2c4_f480), at), Some(5));
        assert_eq!(planner(at(0x2c4_f610), at), Some(3));
        assert_eq!(planner(at(0x2c4_e9c8), at), None);
        assert_eq!(planner(0, at), None);
    }

    /// On autopilot the place and the speed are set once more, whatever X4 took the ship for. Flown by hand it stands already,
    /// but where X4 took it for one on autopilot, as while player 1 is on theirs.
    #[test]
    fn a_ship_on_autopilot_is_set_once_more() {
        assert_eq!([again(true, true), again(true, false)], [Again::Flight; 2]);
        assert_eq!(again(false, false), Again::Place);
        assert_eq!(again(false, true), Again::Nothing);
    }
}

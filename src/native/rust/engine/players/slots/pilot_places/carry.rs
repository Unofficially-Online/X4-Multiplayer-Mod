//! What a piece of `perf/sector_owner/level.rs` tells of the ship a player flies, which every PC puts anew in one step: how
//! it flies, and the ship set so by the calls that set a told place, so that X4's controller, the physics' body and the
//! zone follow. The books of what was before are closed with it.
use x4::{Address, Component, registry};

use super::place::{Place, Three};
use super::{steps_run, world};

/// How a ship flies: its place, its three axes, its speed and its spin.
pub(crate) type Flies = [Three; 6];

/// `ship` flies free in space, in no dock.
pub(crate) fn is_free(ship: Address) -> bool {
    ship.component().is_some_and(world::is_free)
}

/// How `ship` flies now, which player `player` flies, seen from its sector; None: it lies in none, or its numbers are none.
pub(crate) fn flies(player: u32, ship: Address) -> Option<Flies> {
    let Place { at, turn: [right, up, ahead], speed, spin, .. } =
        world::place_flown(player, ship.component()?)?;
    Some([at, right, up, ahead, speed, spin])
}

/// `flies`, seen from the object with this PC's runtime ID `frame`, seen from the sector of `ship`.
pub(crate) fn from_sector(ship: Address, frame: u64, flies: Flies) -> Option<Flies> {
    world::from_sector(ship.component()?, registry::find(frame)?, flies)
}

/// Every PC in the same step: `ship`, which player `player` flies, is free and flew as `flies` says so many steps of `step`
/// seconds ago, seen from its sector, and from step to step so many metres a second faster (`on`). It flies on from where it
/// would be by now. Whether X4 did it.
pub(crate) fn put(player: u32, ship: Address, flies: Flies, on: (u64, f32), step: f32) -> bool {
    let Some(ship) = ship.component() else { return false };
    let Some(told) = told(player, ship, flies) else { return false };
    world::put(player, ship, &told, on, step)
}

/// Where `put` would have it if it had flown on as fast as it was told, for a count. None: on a highway, or it is none.
pub(crate) fn steady(player: u32, ship: Address, flies: Flies, steps: u64, step: f32) -> Option<Three> {
    let ship = ship.component().filter(|&ship| !world::rides(ship))?;
    told(player, ship, flies)?.flown_on(steps, step, 0.0).map(|own| own.at)
}

/// `flies` as a place of `ship`, which player `player` flies.
fn told(player: u32, ship: Component, flies: Flies) -> Option<Place> {
    let [at, right, up, ahead, speed, spin] = flies;
    Some(Place { at, turn: [right, up, ahead], speed, spin, ..world::place_flown(player, ship)? })
}

/// What `comes_out` had to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Again {
    /// Nothing: X4 has it where its player's controller looks for it.
    Nothing,
    /// The place of a ship that is flown by hand.
    Place,
    /// The place and the speed of one that X4's path pass flies.
    Flight,
}

/// Right behind X4's own move of `ship`, which player `player`, one of 2 to 8, flies, into another space: it is there for their
/// controller, too, on autopilot as well (perf/sector_owner/comes_out.rs says why). What was set, and the place, the axes,
/// the speed and the spin the ship has now, in its zone; None: it has no controller, or its player could not be asked.
pub(crate) fn comes_out(player: u32, ship: Address) -> Option<(Again, [[f32; 4]; 6])> {
    world::comes_out(player, ship.component()?)
}

/// In the step of `put`: nothing that was known of the ship of player `player` before counts any more on this PC. Where it would
/// be here by now, had nobody put it, None: nobody noted it. What was noted last is where it was a step ago: MEASURED
/// (turns309-0582), a suit that flew 22.7 cm in every step was said to have jumped 22 cm, and it had flown 22.7 cm in that step, too.
pub(crate) fn close(player: u32, step: f32) -> Option<Three> {
    steps_run::was_put(player)?.flown_on(1, step, 0.0).map(|was| was.at)
}

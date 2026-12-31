//! Whether people give up a ship that a player's ship shoots at. X4's mission script `Notifications.PlayerOwnedShipAttacks`
//! hears of the shot, looks at hull, shields and crew, and throws dice. It runs on every PC. For a ship in an owned sector
//! it hears with the sector's next turn, and X4 works a script's actions out right behind its conditions: so what it sees
//! of the ship then is the same everywhere, but for one thing. It leaves a ship alone whose order is at a point from which
//! X4 lets nobody take it away, one that flees or trades. A turn brings no orders: the owner has the true one, the other
//! PCs the one from before the sector had an owner, and the script would go on here and not there.
//! So the owner asks that when it hears of the shot, as X4 does, and tells nobody of a shot at such a ship. When the
//! script asks then, the ship has no order, on every PC.
//! Not covered: a ship whose order comes to such a point between the shot and the turn. Its people can give up all the same.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::script_property_number::proposed as property;
use x4::data::{script_event_handler, script_event_record, value};
use x4::{Address, Row, registry};

use super::asks::NAME;
use super::events::count;
use super::values::VALUE;
use super::{Decides, decides, local, looks, orders, pilot};

/// The script, as `looks::name_of` names it.
pub(super) const SCRIPT: &[u8] = b"Notifications.PlayerOwnedShipAttacks";
/// Where the event has the ship that is shot at: its object and who shot stand before it.
const SHOT_AT: usize = script_event_handler::EVENT_ID + script_event_record::FIRST_VALUE_TYPE + 2 * VALUE;

/// Shots nobody is told of,
static SPARED: AtomicU64 = AtomicU64::new(0);
/// and orders the script did not get.
static NONE: AtomicU64 = AtomicU64::new(0);

/// The mission script `name` is that one.
pub(super) fn is_named(name: &[u8; NAME]) -> bool {
    name.strip_prefix(SCRIPT).is_some_and(|rest| rest.iter().all(|&letter| letter == 0))
}

/// The ship in the event the mission script `script` was to hear.
fn shot_at(script: Address) -> Option<Address> {
    let kind = script.offset(SHOT_AT).read::<u32>()?;
    let runtime = script.offset(SHOT_AT + value::SCRIPT_VALUE_PAYLOAD).read::<u64>()?;
    let ship = Some(runtime).filter(|_| kind == value::TYPE_COMPONENT).and_then(registry::find)?;
    Some(Address::of(ship)).filter(|&own| pilot::is_ship(own))
}

/// This PC, as the owner, is to tell what the mission script `script` was to hear. True: nobody is told, for X4 would
/// leave the ship alone.
pub(super) fn is_spared(script: Address) -> bool {
    let is_so = shot_at(script).is_some_and(orders::is_critical) && is_named(&looks::name_of(script));
    if is_so {
        count(&SPARED);
    }
    is_so
}

/// The mission script `script` asks the thing at `object` for the property `number`, while the sectors with an owner are
/// the same everywhere. What X4 reads it from; nothing (0) for the order of a ship that is shot at in one of them.
pub(super) fn seen(object: usize, number: u32, script: usize) -> usize {
    let is_apart = number == property::ORDER
        && script != 0
        && decides(local::sector_key(object)) != Decides::Everyone
        && is_named(&looks::name_of(Address::new(script)));
    if is_apart {
        count(&NONE);
    }
    if is_apart { 0 } else { object }
}

/// Its part of the row. `sown_ba_none` is the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ba_spared", SPARED.load(Relaxed));
    row.u64("sown_ba_none", NONE.load(Relaxed));
}

//! X4's side: hull and shields of a player's ship.
use x4::data::{destructible, shield_group, thread_state};
use x4::{Address, Component, tls};

use super::book::Health;
use crate::determinism::physics::shield_state;
use crate::players::slots::ship_lost::world as ships;

/// How `ship` is, by the key `key`. Shields that have come back are full, also when nobody has looked at them yet: X4
/// writes that down only when somebody asks, and the pilot's display does, another PC's does not.
fn health(ship: Component, key: u64) -> Health {
    let now = tls::block_load(thread_state::GAME_TIME).unwrap_or(0.0);
    let (shield, changed) = shield_state::value_at(Address::of(ship), now).unwrap_or((0.0, 0.0));
    Health { ship: key, hull: Address::of(ship).offset(destructible::HULL).load_plain(), shield, changed }
}

/// How the ship player `player` flies is; None when they fly none, or it has no hull left.
pub(super) fn of_player(player: u32) -> Option<Health> {
    let (ship, runtime) = ships::ship_of(player)?;
    Some(health(ship, ships::key_of(runtime)))
        .filter(|health| health.is_possible() && health.hull >= ships::NONE)
}

/// How the ship with this key is; None when it is not here, or has no hull left.
pub(super) fn of_ship(key: u64) -> Option<Health> {
    Some(health(ships::ship(key)?, key)).filter(|health| health.hull >= ships::NONE)
}

/// The ship is as `new` from now on. Its last point stays: whether it ends is its own PC's to say. (More shield than this
/// ship can have becomes its maximum when X4 looks at it next.)
pub(super) fn set(new: &Health) {
    let Some(ship) = ships::ship(new.ship) else { return };
    Address::of(ship).offset(destructible::HULL).store_plain(new.hull.max(ships::FLOOR));
    let group: Address = Address::of(ship).offset(destructible::SHIELD_GROUP).load_plain();
    if !group.is_null() {
        group.offset(shield_group::proposed::VALUE).store_plain(new.shield);
        group.offset(shield_group::proposed::CHANGED_TIME).store_plain(new.changed);
    }
}

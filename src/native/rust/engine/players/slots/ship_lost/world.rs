//! X4's side: a player's ship, the floor of its hull, and its end.
use x4::data::{class_id, destructible, space_suit};
use x4::{Address, Component, pin_ok, registry, tls};

use crate::determinism::attention::view_points::player_ship;
use crate::determinism::creation::world_identity;
use crate::determinism::physics::hit_native::access_read;

/// (destructible, points): takes the hull down to its floor and posts what follows; the points it took.
type DamageHull = extern "C" fn(usize, f64) -> f64;

/// Our floor, in points of hull: a number no script sets, so that ours is known from another's.
pub(in crate::players::slots) const FLOOR: f64 = 1.000_976_562_5;
/// Less hull than this is none (X4's own limit).
pub(in crate::players::slots) const NONE: f64 = 1e-7;

/// X4's function here is the one this module knows.
pub(super) fn is_known() -> bool {
    pin_ok(&destructible::proposed::function::DAMAGE_HULL)
}

/// The key every PC knows the object with this runtime ID by; 0: none.
pub(in crate::players::slots) fn key_of(runtime: u64) -> u64 {
    if runtime == 0 { 0 } else { world_identity::portable_key(runtime) }
}

/// This PC's ship with that key.
pub(in crate::players::slots) fn ship(key: u64) -> Option<Component> {
    let runtime = access_read::runtime_of(key);
    let object = if runtime == 0 { None } else { registry::find(runtime) };
    object.filter(|object| object.is_class(class_id::proposed::SHIP as i32) == Some(true))
}

/// The ship player `player` flies, with its runtime ID. A spacesuit is none.
pub(in crate::players::slots) fn ship_of(player: u32) -> Option<(Component, u64)> {
    let ship = player_ship(player)?;
    let at = Address::of(ship);
    let flown = ship.is_class(class_id::proposed::SHIP as i32) == Some(true)
        && access_read::slot_of(at) == player
        && !access_read::vtable_is(at, space_suit::global::SPACESUIT_VTABLE.rva);
    let runtime = ship.runtime_id()?;
    flown.then_some((ship, runtime))
}

/// A number of `ship`.
fn number(ship: Component, field: usize) -> f64 {
    Address::of(ship).offset(field).load_plain()
}

/// Puts our floor under the hull of `ship`, unless it has a higher one or no hull is left.
pub(super) fn hold(ship: Component) {
    if number(ship, destructible::HULL) >= NONE && number(ship, destructible::proposed::MIN_HULL) < FLOOR {
        Address::of(ship).offset(destructible::proposed::MIN_HULL).store_plain(FLOOR);
    }
}

/// Takes our floor away from `ship`; another's stays.
fn let_go(ship: Component) {
    if number(ship, destructible::proposed::MIN_HULL) == FLOOR {
        Address::of(ship).offset(destructible::proposed::MIN_HULL).store_plain(0.0f64);
    }
}

/// Takes our floor away from the ship with this runtime ID, if it is still there.
pub(super) fn let_go_of(runtime: u64) {
    if let Some(ship) = registry::find(runtime) {
        let_go(ship);
    }
}

/// `ship` has only the point our floor keeps: its key, its killer's key and X4's kill method.
pub(super) fn is_down(ship: Component, runtime: u64) -> Option<(u64, u64, u32)> {
    let hull = number(ship, destructible::HULL);
    let down = number(ship, destructible::proposed::MIN_HULL) == FLOOR && (NONE..=FLOOR).contains(&hull);
    if !down {
        return None;
    }
    let at = Address::of(ship);
    let killer = key_of(at.offset(destructible::ATTACKER).load_plain());
    let method = at.offset(destructible::ATTACK_METHOD).load_plain();
    Some((key_of(runtime), killer, method)).filter(|&(ship, ..)| ship != 0)
}

/// What became of a ship that is lost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum End {
    /// X4 took the last point: the rest follows in this step.
    Down,
    /// It was gone on this PC already.
    Gone,
    /// X4 left it whole.
    Whole,
}

/// The ship with key `ship` is lost to the object with key `killer`, by `method`.
pub(super) fn end(ship: u64, killer: u64, method: u32) -> End {
    let Some(ship) = self::ship(ship) else { return End::Gone };
    let hull = number(ship, destructible::HULL);
    if hull < NONE {
        return End::Gone;
    }
    let_go(ship);
    // X4 names the killer from these two when the hull is at zero; here others may have shot at it last.
    let at = Address::of(ship);
    let killer = if killer == 0 { 0 } else { access_read::runtime_of(killer) };
    at.offset(destructible::ATTACKER).store_plain(killer);
    at.offset(destructible::ATTACK_METHOD).store_plain(method);
    // Below 30 percent X4 may draw for a flicker in the cockpit, by what this PC knows of the cockpit. We are between two
    // steps, where the thread's random word is every PC's common one: it stays as it was.
    let word = tls::random_word_address();
    let kept: u64 = word.load_plain();
    destructible::proposed::function::DAMAGE_HULL.as_c_fn::<DamageHull>()(at.value(), hull + 1.0);
    word.store_plain(kept);
    if number(ship, destructible::HULL) < NONE { End::Down } else { End::Whole }
}

//! The seat's take: in slot k's scope, a PlayerController for its ship, under C_k's vtable copy.
use x4::Address;
use x4::data::{movement_controller, player, player_controller, positional};
use x4::guard::{self, Filter};

use super::c_api;
use super::state::{STATE, bump};
use super::types::{CHAIN_STEPS, FIRST_SLOT, LAST_SLOT};
use super::{fail_with, read_object, read_pointer};

/// What a take did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Take {
    /// Failed (the module stopped).
    Failed = 0,
    /// Taken.
    Taken = 1,
    /// The ship is held by another controller: nothing taken.
    Held = 2,
}

/// The take's start reads this client's input object for the new controller's flight control: for the take the
/// byte holds the slot's own flight control, then this client's again. The byte and its old value when changed.
fn hold_flight_flag() -> Option<(Address, u8)> {
    let object = read_object(c_api::take_input_at())?;
    let flag = c_api::take_flight_flag(object);
    let was = flag.read::<u8>()?;
    let want = u8::from(c_api::own_flight() != 0);
    if (was != 0) != (want != 0) {
        flag.store_plain(want);
        c_api::count_take_flag();
        return Some((flag, was));
    }
    None
}

/// The original controller must point back at the ship being taken.
fn stock_controller(controller: Address, ship: Address, vtable: Address) -> bool {
    !controller.is_null()
        && controller.read::<Address>() == Some(vtable)
        && controller.offset(player_controller::proposed::CONTROLLED.offset).read::<Address>() == Some(ship)
}

/// Find the only player controller on this ship. A second match leaves the ship held.
fn sole_controller(ship: Address) -> Option<Address> {
    let mut current = read_pointer(ship.offset(positional::MOVEMENT_CONTROLLER))?;
    let mut found = None;
    for _ in 0..CHAIN_STEPS {
        if current.is_null() {
            break;
        }
        let vt = current.load_plain::<Address>();
        let offset = movement_controller::slot::IS_CLASS.offset();
        if c_api::class_test(vt, offset, current, c_api::player_controller_class()) {
            if found.is_some() {
                return None;
            }
            found = Some(current);
        }
        current = c_api::controller_next(vt, current);
    }
    found
}

/// Only a temporary controller can be released. Every slot retains its assigned controller.
fn unclaimed(controller: Address, mut assigned: impl Iterator<Item = Address>) -> bool {
    !controller.is_null() && !assigned.any(|held| held == controller)
}

/// A give-back left by X4 at undock must be a stock controller, outside the local ship and all slots.
fn giveback(ship: Address) -> bool {
    if ship.is_null() || ship == c_api::local_ship() {
        return false;
    }
    let Some(found) = sole_controller(ship) else { return false };
    if found == c_api::local_controller() || !stock_controller(found, ship, c_api::controller_vtable()) {
        return false;
    }
    unclaimed(found, (FIRST_SLOT..=LAST_SLOT).map(|k| c_api::slot_controller(k)))
}

/// Release the temporary controller in the slot's scope. Any mismatch stops the take.
fn drop_giveback(k: u32, ship: Address, vtable: Option<Address>) -> Result<(), Take> {
    if !giveback(ship) {
        return Err(Take::Held);
    }
    let entry = if c_api::scope_slot() == k {
        vtable.and_then(|vt| read_pointer(c_api::release_entry(vt)))
    } else {
        None
    };
    let Some(release) = entry.filter(|at| *at == c_api::release_function()) else {
        fail_with(c"slot_giveback_release");
        return Err(Take::Failed);
    };
    let call = || c_api::call_with_ship(release, ship);
    if guard::catch(Filter::AccessViolation, call).is_err() {
        fail_with(c"slot_giveback_fault");
        return Err(Take::Failed);
    }
    if c_api::ship_held(ship) != 0 {
        fail_with(c"slot_giveback_kept");
        return Err(Take::Failed);
    }
    bump(&STATE.giveback_drops);
    Ok(())
}

/// In scope k: X4's take of slot k's ship, then its new controller under C_k's vtable copy (pfslot_take).
pub fn take(k: u32) -> Take {
    let ship = c_api::slot_ship(k);
    let table = read_object(ship);
    let entry = table.and_then(|vtable| read_pointer(c_api::take_entry(vtable)));
    if entry != Some(c_api::take_function()) {
        fail_with(c"slot_take_vtable");
        return Take::Failed;
    }
    let take_entry = entry.unwrap_or(Address::NULL);
    if c_api::ship_held(ship) != 0
        && let Err(result) = drop_giveback(k, ship, table)
    {
        return result;
    }
    let position = match c_api::pilot_position_at().read::<i32>() {
        Some(position) if position != 0 => position,
        _ => {
            fail_with(c"slot_pilot_position");
            return Take::Failed;
        }
    };
    c_api::slot_player(k).offset(player::CONTROL_POSITION).store_plain(position);
    c_api::seat_vector(k);
    let held = hold_flight_flag();
    let mut controller = Address::NULL;
    let faulted = guard::catch(Filter::AccessViolation, || {
        c_api::call_with_ship(take_entry, ship);
        controller = c_api::canonical_controller();
    })
    .is_err();
    if let Some((flag, was)) = held {
        flag.store_plain(was);
    }
    if faulted {
        fail_with(c"slot_take_fault");
        return Take::Failed;
    }
    let vtable = c_api::controller_vtable();
    if !stock_controller(controller, ship, vtable) || c_api::ship_holds(ship, controller) != 1 {
        fail_with(c"slot_take_controller");
        return Take::Failed;
    }
    let copy = c_api::slot_vtable_copy(k);
    if controller.compare_exchange_u64(vtable.value() as u64, copy.value() as u64) != vtable.value() as u64 {
        fail_with(c"slot_controller_vtable");
        return Take::Failed;
    }
    c_api::set_slot_controller(k, controller);
    c_api::slot_set_routes(k);
    c_api::seat_vector(k);
    Take::Taken
}

#[cfg(test)]
/// Tests for the ownership check on a controller left by undocking.
mod tests {
    use super::{Address, unclaimed};

    /// Skip empty pointers and every controller already in a player slot.
    #[test]
    fn a_controller_held_by_any_slot_is_never_released() {
        let held = Address::new(1);
        let stock = Address::new(2);
        assert!(!unclaimed(Address::NULL, [].into_iter()));
        assert!(!unclaimed(held, [Address::NULL, held].into_iter()));
        assert!(unclaimed(stock, [Address::NULL, held].into_iter()));
    }
}

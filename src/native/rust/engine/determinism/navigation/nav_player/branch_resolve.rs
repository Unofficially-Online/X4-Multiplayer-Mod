//! X4's authority test of the controller's frame update (0xd981bb..0xd98201), re-stated in its order
//! (C: nav_player_branch_of).
use x4::Address;
use x4::c::Opaque;
use x4::data::{component, navigation_controller, player, player_controller};

use super::state::STATE;
use super::types::{ASSIST_ARGUMENT, Branch};

/// The controller's assist query (its vfunc49, or the test's override); None when its vtable is unreadable.
fn assist_of(controller: Address) -> Option<u8> {
    if let Some(assist) = STATE.assist_override.get() {
        return Some(assist(Opaque::of_value(controller.value()), ASSIST_ARGUMENT));
    }
    let vtable = controller.read::<Address>().filter(|vtable| !vtable.is_null())?;
    let entry =
        vtable.offset(player_controller::proposed::slot::ASSIST_ACTIVE.offset()).load_plain::<Address>();
    let query = entry.as_c_fn::<super::c_api::AssistFn>().expect("assist query");
    Some(query(Opaque::of_value(controller.value()), ASSIST_ARGUMENT))
}

/// The branch X4's test takes for `controller`; None when a flag or the ship is unreadable.
pub fn branch_of(controller: Address) -> Option<Branch> {
    let autopilot = x4::image::read_global::<u64>(&player::global::AUTOPILOT_SHIP_ID)?;
    if autopilot != 0 {
        return Some(Branch::Autopiloted);
    }
    let flight = x4::image::read_global::<u8>(&player_controller::global::INPUT_FLIGHT_CONTROL)?;
    if flight == 0 && assist_of(controller)? != 0 {
        let highway = x4::image::read_global::<u8>(&player::global::ON_HIGHWAY)?;
        if highway == 0 {
            return Some(Branch::Parked);
        }
    }
    let ship =
        controller.offset(navigation_controller::OWNER).read::<Address>().filter(|ship| !ship.is_null())?;
    let own = ship.offset(component::IN_UNIVERSE.offset).read::<u8>()?;
    Some(if own != 0 { Branch::Manual } else { Branch::Parked })
}

/// The pilot flies `controller`'s ship by hand: neither the autopilot nor parked controls leave it to X4's Agent.
pub(crate) fn is_by_hand(controller: Address) -> bool {
    branch_of(controller) == Some(Branch::Manual)
}

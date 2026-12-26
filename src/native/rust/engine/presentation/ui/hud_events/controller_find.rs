//! The UI's controller: X4's game client -> its root controller holder -> the controller, if it is X4's class with
//! X4's raise in its slot.
use x4::data::{game_client, ui_controller};
use x4::{Address, Component, image};

use super::c_api;

/// The pointer at `at` when readable and not null (C: `read_local(at, &p, 8) && p`).
fn pointer_at(at: Address) -> Option<Address> {
    at.read::<usize>().filter(|&p| p != 0).map(Address::new)
}

/// The `controller` is X4's class with X4's radar event in its slot (C: hudev_radar's first test).
pub fn tells_radar(controller: Component) -> bool {
    let slot = ui_controller::proposed::slot::TELL_RADAR.offset();
    let tell = pointer_at(Address::of(controller)).and_then(|vtable| pointer_at(vtable.offset(slot)));
    tell == Some(image::address(ui_controller::proposed::function::TELL_RADAR.rva))
}

/// The UI controller, or None (C: hudev_controller).
pub fn controller() -> Option<Component> {
    let controller = match c_api::controller_of_test() {
        Some(controller) => controller,
        None => {
            let client = pointer_at(image::address(game_client::global::INSTANCE.rva))?;
            let holder = pointer_at(client.offset(x4::data::game_client::UI_CONTROLLER_CELL))?;
            // C reads the controller without a NULL test here; the check below refuses NULL.
            Address::new(holder.read::<usize>()?)
        }
    };
    if controller.value() == 0 {
        return None;
    }
    let vtable = controller.read::<usize>()?;
    if vtable != image::address(ui_controller::global::VTABLE.rva).value() {
        return None;
    }
    let raise = Address::new(vtable)
        .offset(ui_controller::proposed::slot::RAISE_LUA_EVENT.offset())
        .read::<usize>()?;
    if raise != image::address(ui_controller::proposed::function::RAISE_LUA_EVENT.rva).value() {
        return None;
    }
    controller.component()
}

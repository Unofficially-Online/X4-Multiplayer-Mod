//! Traffic's network layout, view records and the X4 calls that do not come from the region camera.
use x4::Address;
use x4::data::{
    class_id, component, cutscene_manager, mass_traffic, mass_traffic_member, mass_traffic_network,
    mass_traffic_object, mass_traffic_view, traffic_object, universe, zone_traffic_container,
};
use x4::image;

use super::c_api as c;

/// First object, separate from the network's vector.
pub fn first(network: Address) -> Option<Address> {
    network.offset(zone_traffic_container::proposed::FIRST_OBJECT).read()
}

/// Inline vector for capacity 100, otherwise a pointer to the backing array.
pub fn vector(network: Address) -> Option<(Address, u64)> {
    use zone_traffic_container::proposed::{
        OBJECTS, OBJECTS_CAPACITY, OBJECTS_COUNT, OBJECTS_INLINE_CAPACITY,
    };

    let capacity: u64 = network.offset(OBJECTS_CAPACITY).read()?;
    let count = network.offset(OBJECTS_COUNT).read()?;
    let storage = network.offset(OBJECTS);
    let base = if capacity == u64::from(OBJECTS_INLINE_CAPACITY) { storage } else { storage.read()? };
    (!base.is_null()).then_some((base, count))
}

/// Address of the object containing a pending tree.
pub fn owner(tree: Address) -> Address {
    if tree.is_null() {
        return Address::NULL;
    }
    Address::new(tree.value().wrapping_sub(mass_traffic_object::proposed::PENDING))
}

/// The member's unguarded IsTracked call (slot 9), including non-boolean char results.
pub fn tracked(member: Address) -> i8 {
    let table = member.load_plain::<Address>();
    let slot = mass_traffic_member::proposed::slot::IS_TRACKED;
    let entry = table.offset(slot.offset()).load_plain::<Address>();
    entry.as_c_fn::<extern "C" fn(Address) -> i8>().expect("IsTracked")(member)
}

/// The actor's runtime ID on a successful guarded read.
pub fn runtime(zone: Address) -> Option<u64> {
    zone.offset(component::RUNTIME_ID.offset).read()
}

/// One of the picture's two copies of the object's attention level is not the level it has.
pub fn level_copy_apart(object: Address) -> bool {
    let level = object.offset(component::ATTENTION.offset).load_plain::<i32>();
    (0..2).any(|bank| {
        let copy = object.offset(component::VIEW_ATTENTION + bank * component::VIEW_CACHE_STRIDE);
        copy.load_plain::<i32>() != level
    })
}

/// The sector used to filter latched views.
pub fn sector(zone: Address) -> Address {
    c::ancestor(zone, component::CLASS_SECTOR as i32)
}

/// The common cluster for a pair of transforms.
pub fn cluster(object: Address) -> Address {
    c::ancestor(object, class_id::proposed::CLUSTER as i32)
}

/// Camera in the cutscene manager, falling back to the player camera in the universe.
pub fn camera() -> Address {
    let routed = !c::page().is_null() && c::views_installed() != 0;
    let manager = if routed { c::manager() } else { image::load_global(&cutscene_manager::global::INSTANCE) };
    let mut camera = Address::NULL;
    if !manager.is_null() {
        c::read_camera(manager, &mut camera);
    }
    if camera.is_null() {
        let universe = if routed { c::shadow() } else { image::load_global(&universe::global::INSTANCE) };
        if !universe.is_null() {
            c::read_into(universe.offset(universe::proposed::PLAYER_CAMERA), &mut camera);
        }
    }
    camera
}

/// Clear the stable C view and aligned eye buffer, then publish their three pointers in order.
pub fn prepare_view(index: u32, point: Address, camera: Address) -> Address {
    let view = c::clear_view(index);
    let eye = c::clear_eye(index);
    view.store_plain(eye);
    view.offset(size_of::<Address>()).store_plain(point);
    let camera_slot = mass_traffic_view::proposed::SLOTS as usize - 1;
    view.offset(camera_slot * size_of::<Address>()).store_plain(camera);
    view
}

/// X4's render pass update, or the test callback in its place.
pub fn update(network: Address, zone: Address, view: Address) {
    let update =
        c::traffic_override().unwrap_or_else(|| mass_traffic::proposed::function::RENDER_NETWORK.as_c_fn());
    update(network, zone, view);
}

/// The switch-on function, resolved once for the entire retry loop.
pub fn switch_on() -> extern "C" fn(Address) {
    c::switch_override().unwrap_or_else(|| traffic_object::proposed::function::SWITCH_ON.as_c_fn())
}

/// Switch off the whole network during a quiet window.
pub fn switch_off(network: Address) {
    let off =
        c::off_override().unwrap_or_else(|| mass_traffic_network::proposed::function::SWITCH_OFF.as_c_fn());
    off(network);
}

/// The transform preceding the native arrival result holds the member's requested place.
pub fn arrival_place(out: Address) -> Address {
    Address::new(out.value().wrapping_sub(size_of::<[f32; 16]>()))
}

//! Ships, highways and slots as X4 holds them: a ship's runtime ID, the highway an object is in, whether a ship is
//! in a highway, and which player slot 2..N a ship is seated in. Guarded reads, as C reads them.
use x4::Address;
use x4::data::{component, highway};

use super::c_api::{PLAYER_SLOTS, seated_ship};
use super::state::STATE;
use super::types::DEPTH;

/// The object's runtime ID; 0 for NULL or unreadable.
pub fn read_id(object: Address) -> u64 {
    if object.is_null() {
        return 0;
    }
    object.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0)
}

/// The first U::Highway at `object` or up its parents (at most DEPTH); None for none or unreadable.
pub fn find_highway(object: Address) -> Option<Address> {
    let highway_vtable = STATE.functions.get().highway_vt();
    let mut at = object;
    let mut depth = 0;
    while !at.is_null() && depth < DEPTH {
        let vtable = at.read::<usize>()?;
        if vtable == highway_vtable {
            return Some(at);
        }
        at = at.offset(component::PARENT.offset).read::<Address>()?;
        depth += 1;
    }
    None
}

/// The ship's parent; None for a NULL, a parentless or an unreadable ship.
fn read_parent(ship: Address) -> Option<Address> {
    if ship.is_null() {
        return None;
    }
    ship.offset(component::PARENT.offset).read::<Address>().filter(|parent| !parent.is_null())
}

/// The highway's scene when the ship hangs in it, as its traffic does; None: it does not.
pub fn find_scene(ship: Address, highway_object: Address) -> Option<Address> {
    if highway_object.is_null() {
        return None;
    }
    let parent = read_parent(ship)?;
    highway_object.offset(highway::SCENE).read::<Address>().filter(|&scene| scene == parent)
}

/// The ship is in the highway: its parent is the highway or the highway's scene.
pub fn is_in_highway(ship: Address, highway_object: Address) -> bool {
    !highway_object.is_null()
        && read_parent(ship)
            .is_some_and(|parent| parent == highway_object || find_scene(ship, highway_object).is_some())
}

/// The ship hangs in its highway's scene (no answer while the rules are off).
pub fn hangs_in_scene(ship: Address) -> bool {
    STATE.installed.is_set() && find_highway(ship).is_some_and(|at| find_scene(ship, at).is_some())
}

/// The player slot 2..N the ship is seated in, 0 none.
pub fn find_slot(ship: Address) -> u32 {
    if ship.is_null() {
        return 0;
    }
    (2..=PLAYER_SLOTS).find(|&k| seated_ship(k) == ship).unwrap_or(0)
}

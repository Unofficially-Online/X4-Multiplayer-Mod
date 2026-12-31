//! Ships, highways and slots as X4 holds them: a ship's runtime ID, the highway an object is in, whether a ship is
//! in a highway, and which player slot 2..N a ship is seated in. Guarded reads, as C reads them.
use core::ffi::c_void;

use x4::data::{component, highway, movement_controller, navigation_controller, positional};
use x4::{Address, Component, call};

use super::c_api::{PLAYER_SLOTS, seated_ship};
use super::state::STATE;
use super::types::DEPTH;

/// X4's question whether a controller is of a class.
type IsClassFn = extern "C" fn(*mut c_void, i32) -> u8;
/// X4's next controller behind one.
type NextFn = extern "C" fn(*mut c_void) -> *mut c_void;

/// What steers `ship` along a way, as X4 finds it for its own player's (0x9fc6f0): the first of its controllers of that
/// class; NULL: none, or unreadable.
pub fn find_navigation(ship: Address) -> Address {
    let mut at = ship.offset(positional::MOVEMENT_CONTROLLER).read::<Address>();
    for _ in 0..DEPTH {
        let Some(own) = at.and_then(|own| Component::from_ptr(own.value() as *const u8)) else {
            return Address::NULL;
        };
        let is_class = call::vtable_entry::<IsClassFn>(own, movement_controller::slot::IS_CLASS);
        let next = call::vtable_entry::<NextFn>(own, movement_controller::slot::NEXT);
        let (Some(is_class), Some(next)) = (is_class, next) else {
            return Address::NULL;
        };
        if is_class(own.ptr().cast(), navigation_controller::CLASS_NAVIGATION_CONTROLLER as i32) != 0 {
            return at.unwrap_or(Address::NULL);
        }
        at = Some(Address::new(next(own.ptr().cast()) as usize)).filter(|own| !own.is_null());
    }
    Address::NULL
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// A controller here: its table, the next one, 1: it steers along a way.
    type Link = [usize; 3];

    extern "C" fn is_class(own: *mut c_void, class: i32) -> u8 {
        let steers = Address::new(own as usize).offset(16).load_plain::<usize>();
        u8::from(steers == 1 && class == navigation_controller::CLASS_NAVIGATION_CONTROLLER as i32)
    }

    extern "C" fn next(own: *mut c_void) -> *mut c_void {
        Address::new(own as usize).offset(8).load_plain::<usize>() as *mut c_void
    }

    /// Which of a ship's controllers is found, when each `steers` or not and the last one's next is `last`.
    fn found(steers: [usize; 3], last: Option<usize>) -> Option<usize> {
        let mut table = [0_usize; 21];
        table[3] = is_class as *const () as usize;
        table[20] = next as *const () as usize;
        let mut links: [Link; 3] = [[0; 3]; 3];
        let place = |all: &[Link; 3], i: usize| all.as_ptr() as usize + i * size_of::<Link>();
        for i in 0..3 {
            let behind = if i < 2 { Some(i + 1) } else { last };
            links[i] = [table.as_ptr() as usize, behind.map_or(0, |i| place(&links, i)), steers[i]];
        }
        let mut ship = [0_usize; positional::MOVEMENT_CONTROLLER / 8 + 1];
        ship[positional::MOVEMENT_CONTROLLER / 8] = place(&links, 0);
        let own = find_navigation(Address::new(ship.as_ptr() as usize)).value();
        (0..3).find(|&i| own == place(&links, i))
    }

    #[test]
    fn the_first_controller_that_steers_along_a_way() {
        assert_eq!(found([1, 0, 0], None), Some(0));
        assert_eq!(found([0, 0, 1], None), Some(2)); // behind those of a scene and a player's own
        assert_eq!(found([0, 1, 1], None), Some(1));
        assert_eq!(found([0, 0, 0], None), None);
        assert_eq!(found([0, 0, 0], Some(0)), None); // a chain that never ends
    }
}

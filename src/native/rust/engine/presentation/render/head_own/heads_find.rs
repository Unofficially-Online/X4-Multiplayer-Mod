//! The camera's head links, walked with X4's own vtable calls: the head made for a controller and the first head.
use core::ffi::c_int;

use x4::Address;
use x4::data::{camera, camera_controller, cockpit_head_camera_movement_controller as head};

use super::types::{IsOfClass, LINKS, NextLink};

/// The heads found on a camera's chain: `mine` the one made for the asked controller, `first` the first one, `cut` when
/// the walk ended before both the asked head and the chain's end.
#[derive(Clone, Copy)]
pub struct Heads {
    /// The head made for the asked controller, None when none (or none asked).
    pub mine: Option<Address>,
    /// The first head on the chain, None when none.
    pub first: Option<Address>,
    /// Links are left that nobody looked at (behind an unreadable one, or behind LINKS of them).
    pub cut: bool,
    /// Links looked at.
    pub links: u32,
}

/// A value of X4's memory; in a unit test, of the test's own.
#[inline]
fn read_guarded<T: x4::mem::Plain>(addr: Address) -> Option<T> {
    #[cfg(not(test))]
    {
        addr.read::<T>()
    }
    #[cfg(test)]
    {
        (!addr.is_null()).then(|| addr.load_plain::<T>())
    }
}

/// X4's function in the link's vtable at `slot`, read through guarded memory (`None` when NULL or unreadable).
fn vtable_entry<F: x4::facts::CFn>(vtable: Address, slot: x4::facts::Slot) -> Option<F> {
    read_guarded::<Address>(vtable.offset(slot.offset()))?.as_c_fn::<F>()
}

/// The camera's heads: the one whose owner is `controller` (None: none asked) and the first one (hown_heads).
/// The walk stops at the asked head or at the chain's end; before them only at a NULL/unreadable vtable or link, or
/// after LINKS links (`cut`).
pub fn heads(camera_at: Address, controller: Option<Address>) -> Heads {
    let mut found = Heads { mine: None, first: None, cut: true, links: 0 };
    let Some(mut link) = read_guarded::<Address>(camera_at.offset(camera::MOVEMENT_CONTROLLER)) else {
        return found;
    };
    let class = c_int::try_from(camera_controller::proposed::CLASS_COCKPIT_HEAD).expect("HOWN_HEAD_CLASS");
    let mut n = 0;
    while !link.is_null() && n < LINKS {
        found.links = n + 1;
        let Some(vtable) = read_guarded::<Address>(link).filter(|vt| !vt.is_null()) else {
            return found;
        };
        let Some(is_of_class) =
            vtable_entry::<IsOfClass>(vtable, camera_controller::proposed::slot::IS_OF_CLASS)
        else {
            return found;
        };
        if is_of_class(link, class) != 0 {
            if found.first.is_none() {
                found.first = Some(link);
            }
            if let Some(controller) = controller
                && read_guarded::<Address>(link.offset(head::PLAYER_CONTROLLER)) == Some(controller)
            {
                found.mine = Some(link);
                found.cut = false;
                return found;
            }
        }
        let Some(next) = vtable_entry::<NextLink>(vtable, camera_controller::proposed::slot::NEXT) else {
            return found;
        };
        link = next(link);
        n += 1;
    }
    found.cut = !link.is_null();
    found
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::*;

    /// A camera controller link with a NULL vtable (e.g. concurrently zeroed on free) must stop the walk safely
    /// instead of faulting when loading vtable slots `+0x18` / `+0xa0`.
    #[test]
    fn heads_stops_safely_on_null_vtable() {
        let mut cam = [0u8; 0x40];
        let mut dead_link = [0u8; 0xa0]; // vtable at +0 is NULL (0)
        let link_addr = dead_link.as_mut_ptr() as usize;
        cam[camera::MOVEMENT_CONTROLLER..camera::MOVEMENT_CONTROLLER + 8]
            .copy_from_slice(&link_addr.to_ne_bytes());
        let found = heads(Address::new(cam.as_mut_ptr() as usize), None);
        assert!(found.first.is_none());
        assert!(found.mine.is_none());
        assert!(found.cut);
    }

    /// A link of a test's chain: a shake, or a head with its controller.
    #[repr(C)]
    struct Link {
        /// Its table.
        table: usize,
        /// Not 0: a head.
        is_head: usize,
        /// Up to the next link's place.
        room: [usize; 14],
        /// The next link.
        next: usize,
        /// Up to the controller's place.
        state: usize,
        /// A head's controller.
        owner: usize,
    }

    /// The test table's IsOfClass.
    extern "C" fn class_of(link: Address, class: c_int) -> u8 {
        let is_head = link.offset(core::mem::offset_of!(Link, is_head)).load_plain::<usize>() != 0;
        u8::from(is_head && class == camera_controller::proposed::CLASS_COCKPIT_HEAD as c_int)
    }

    /// The test table's next link.
    extern "C" fn next_of(link: Address) -> Address {
        link.offset(core::mem::offset_of!(Link, next)).load_plain::<Address>()
    }

    /// The head of a controller that ends is found behind the shakes of a long fight (about 170 links in a players' game:
    /// X4 puts a new link in front, and its own drop has no bound).
    #[test]
    fn the_head_is_found_behind_a_long_fight() {
        assert_eq!(core::mem::offset_of!(Link, owner), head::PLAYER_CONTROLLER);
        let mut table = [0usize; 32];
        table[camera_controller::proposed::slot::IS_OF_CLASS.offset() / 8] =
            class_of as extern "C" fn(Address, c_int) -> u8 as usize;
        table[camera_controller::proposed::slot::NEXT.offset() / 8] =
            next_of as extern "C" fn(Address) -> Address as usize;
        let table = table.as_ptr() as usize;
        for shakes in [0usize, 1, 63, 64, 65, 170, 1000] {
            let mut links: Vec<Link> = (0..=shakes)
                .map(|_| Link { table, is_head: 0, room: [0; 14], next: 0, state: 0, owner: 0 })
                .collect();
            for i in 0..shakes {
                links[i].next = &raw const links[i + 1] as usize;
            }
            links[shakes].is_head = 1;
            links[shakes].owner = 0x7000;
            let mut camera_room = [0usize; 8];
            camera_room[camera::MOVEMENT_CONTROLLER / 8] = links.as_ptr() as usize;
            let camera_at = Address::new(camera_room.as_ptr() as usize);
            let at = Address::new(&raw const links[shakes] as usize);
            let found = heads(camera_at, Some(Address::new(0x7000)));
            assert!(found.mine == Some(at) && found.first == Some(at) && !found.cut, "{shakes} shakes");
            assert_eq!(found.links as usize, shakes + 1);
            let found = heads(camera_at, Some(Address::new(0x8000)));
            assert!(found.mine.is_none() && found.first == Some(at) && !found.cut, "{shakes} shakes");
        }
    }
}

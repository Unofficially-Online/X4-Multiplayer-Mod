//! The camera's head links, walked with X4's own vtable calls: the head made for a controller and the first head.
use core::ffi::c_int;

use x4::Address;
use x4::data::{camera, camera_controller, cockpit_head_camera_movement_controller as head};

use super::types::{IsOfClass, LINKS, NextLink};

/// The heads found on a camera's chain: `mine` the one made for the asked controller, `first` the first one.
#[derive(Clone, Copy)]
pub struct Heads {
    /// The head made for the asked controller, None when none (or none asked).
    pub mine: Option<Address>,
    /// The first head on the chain, None when none.
    pub first: Option<Address>,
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
/// The walk stops at the asked head, at a NULL/unreadable vtable or link, or after LINKS links.
pub fn heads(camera_at: Address, controller: Option<Address>) -> Heads {
    let mut found = Heads { mine: None, first: None };
    let Some(mut link) = read_guarded::<Address>(camera_at.offset(camera::MOVEMENT_CONTROLLER)) else {
        return found;
    };
    let class = c_int::try_from(camera_controller::proposed::CLASS_COCKPIT_HEAD).expect("HOWN_HEAD_CLASS");
    let mut n = 0;
    while !link.is_null() && n < LINKS {
        let Some(vtable) = read_guarded::<Address>(link).filter(|vt| !vt.is_null()) else {
            return found;
        };
        let Some(is_of_class) = vtable_entry::<IsOfClass>(vtable, camera_controller::proposed::slot::IS_OF_CLASS)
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
                return found;
            }
        }
        let Some(next) = vtable_entry::<NextLink>(vtable, camera_controller::proposed::slot::NEXT) else {
            return found;
        };
        link = next(link);
        n += 1;
    }
    found
}

#[cfg(test)]
mod tests {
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
    }
}

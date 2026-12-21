//! Reading the camera's chain of movement controllers with guarded reads: which classes are on it, and where the
//! head link sits.
use x4::Address;
use x4::data::camera_movement_controller as link;

use super::state::{STATE, TRANSLATION_VTABLE};
use super::types::{Chain, LINKS_BOUND, known};

/// The word at `at` as C's `read_local(at, &word, 8)` leaves it in a word that held 0: the bytes read before a fault
/// stay (the answer is false then).
fn read_word(at: Address) -> (bool, Address) {
    let mut bytes = [0u8; 8];
    let ok = at.read_into(&mut bytes);
    (ok, Address::new(usize::from_le_bytes(bytes)))
}

/// Whether `vtable` is an effect link (shake or combat hit translation jolt).
fn is_effect_link(vtable: Address, shake: Address, translation: Address) -> bool {
    (!shake.is_null() && vtable == shake) || (!translation.is_null() && vtable == translation)
}

/// Whether `vtable` is one of the known link classes' (UI anchor, head, shake, or hit translation).
fn is_known(vtable: Address, vtables: &[Address; 3], translation: Address) -> bool {
    vtable == vtables[known::UI_ANCHOR]
        || vtable == vtables[known::HEAD]
        || is_effect_link(vtable, vtables[known::SHAKE], translation)
}

/// Walks the chain from `head` (pwcam_seated_chain): Seated when every link is a UI anchor, head, shake, or
/// translation link, else the first other vtable as read.
pub fn seated_chain(head: Address) -> Chain {
    let vtables = STATE.vtables.get();
    let translation = TRANSLATION_VTABLE.get();
    let mut link = head;
    let mut shake = false;
    let mut n = 0;
    while !link.is_null() && n < LINKS_BOUND {
        let (read, vtable) = read_word(link);
        if !read || !is_known(vtable, &vtables, translation) {
            return Chain::Other(vtable);
        }
        if is_effect_link(vtable, vtables[known::SHAKE], translation) {
            shake = true;
        }
        let (read, next) = read_word(link.offset(link::proposed::NEXT));
        if !read {
            return Chain::Other(Address::new(0));
        }
        link = next;
        n += 1;
    }
    // On client k a long chain comes off whole: its shakes would land on the UI.
    Chain::Seated { shake, longer: !link.is_null() }
}

/// The head link's place on the chain from `head`: 0 the first, 1.. later, -1 none or unreadable (pwcam_head_at).
pub fn head_at(head: Address) -> i32 {
    let head_vtable = STATE.vtables.get()[known::HEAD];
    let mut link = head;
    let mut n: i32 = 0;
    while !link.is_null() && n < LINKS_BOUND as i32 {
        let Some(vtable) = link.read::<usize>() else {
            return -1;
        };
        let Some(next) = link.offset(link::proposed::NEXT).read::<usize>() else {
            return -1;
        };
        if Address::new(vtable) == head_vtable {
            return n;
        }
        link = Address::new(next);
        n += 1;
    }
    -1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A combat hit-translation controller (`U::TranslationCameraMovementController`) must be recognized as an
    /// effect link alongside `ShakingCameraMovementController` so P1's combat hit jolts never leak to P2.
    #[test]
    fn translation_vtable_counts_as_effect_link() {
        let vtables = [Address::new(0x1000), Address::new(0x2000), Address::new(0x3000)];
        let trans = Address::new(0x4000);
        let foreign = Address::new(0x5000);
        assert!(is_known(trans, &vtables, trans));
        assert!(is_effect_link(trans, vtables[known::SHAKE], trans));
        assert!(!is_known(foreign, &vtables, trans));
        assert!(!is_known(trans, &vtables, Address::NULL));
    }
}

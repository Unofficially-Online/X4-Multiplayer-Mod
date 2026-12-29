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
/// translation link, else the first other vtable as read, and where the chain goes on behind its first effects
/// (X4 puts every effect's link in front).
pub fn seated_chain(head: Address) -> Chain {
    chain_of(head, &STATE.vtables.get(), TRANSLATION_VTABLE.get())
}

/// `seated_chain` with the classes' vtables given.
fn chain_of(head: Address, vtables: &[Address; 3], translation: Address) -> Chain {
    let mut link = head;
    let mut shake = false;
    let mut jolt = false;
    let mut in_front = true;
    let mut behind_effects = None;
    let mut n = 0;
    while !link.is_null() && n < LINKS_BOUND {
        let (read, vtable) = read_word(link);
        let effect = read && is_effect_link(vtable, vtables[known::SHAKE], translation);
        if read && !effect && in_front {
            in_front = false;
            behind_effects = (n != 0).then_some(link);
        }
        if !read || !is_known(vtable, vtables, translation) {
            return Chain::Other { vtable, behind_effects };
        }
        shake |= effect;
        jolt |= effect && vtable == translation;
        let (read, next) = read_word(link.offset(link::proposed::NEXT));
        if !read {
            return Chain::Other { vtable: Address::NULL, behind_effects };
        }
        link = next;
        n += 1;
    }
    // On client k a long chain comes off whole: its shakes would land on the UI.
    Chain::Seated { shake, jolt, longer: !link.is_null() }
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
    extern crate std;

    use std::vec;
    use std::vec::Vec;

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

    /// The word of a link that names the next one.
    const NEXT: usize = link::proposed::NEXT / 8;

    /// Links of these classes in memory, each naming the next (never moved: a chain is its links' addresses).
    fn links(classes: &[usize]) -> Vec<[usize; NEXT + 1]> {
        let mut links = vec![[0; NEXT + 1]; classes.len()];
        for n in (0..classes.len()).rev() {
            links[n][0] = classes[n];
            links[n][NEXT] = links.get(n + 1).map_or(0, |next| next.as_ptr() as usize);
        }
        links
    }

    /// A hit jolt in front of slot 1's head is an effect like a shake: the whole chain is known, so all of it comes
    /// off client k's camera (0.29.5 took it for a foreign link and left every link of slot 1 on, the map moving).
    #[test]
    fn hit_jolt_belongs_to_the_seated_chain() {
        let (anchor, head, shake, jolt, zoom) = (0x1000, 0x2000, 0x3000, 0x4000, 0x5000);
        let vtables = [Address::new(anchor), Address::new(head), Address::new(shake)];
        let walk = |links: &[[usize; NEXT + 1]], jolt: usize| {
            chain_of(Address::new(links[0].as_ptr() as usize), &vtables, Address::new(jolt))
        };
        let at = |links: &[[usize; NEXT + 1]], n: usize| Some(Address::new(links[n].as_ptr() as usize));

        let hit = links(&[jolt, head, anchor]);
        assert!(matches!(walk(&hit, jolt), Chain::Seated { shake: true, jolt: true, longer: false }));
        assert!(
            matches!(walk(&hit, 0), Chain::Other { vtable, behind_effects: None } if vtable.value() == jolt)
        );
        let shaken = links(&[shake, head, anchor]);
        assert!(matches!(walk(&shaken, jolt), Chain::Seated { shake: true, jolt: false, longer: false }));

        // A foreign link stays, slot 1's effects in front of it do not; an effect behind another link stays put.
        let zoomed = links(&[jolt, shake, zoom, head, anchor]);
        let Chain::Other { vtable, behind_effects } = walk(&zoomed, jolt) else { panic!("a known zoom") };
        assert!(vtable.value() == zoom && behind_effects == at(&zoomed, 2));
        let behind = links(&[jolt, head, zoom]);
        let Chain::Other { vtable, behind_effects } = walk(&behind, jolt) else { panic!("a known zoom") };
        assert!(vtable.value() == zoom && behind_effects == at(&behind, 1));
        let late = links(&[head, jolt, zoom]);
        assert!(matches!(walk(&late, jolt), Chain::Other { behind_effects: None, .. }));
    }
}

//! A hold on an object given back, in memory laid out as X4's.
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};

use x4::Address;
use x4::data::component;

use super::in_zone::let_go;

/// How often the last hold was given back.
static LAST: AtomicU32 = AtomicU32::new(0);

extern "C" fn last(_: Address) {
    LAST.fetch_add(1, SeqCst);
}

/// X4 ends an object when its last hold goes, and no sooner: one that hangs in a zone has the zone's as well as ours.
#[test]
fn only_the_last_hold_ends_an_object() {
    let code = [last as *const () as usize];
    let mut object = [0u64; 16];
    object[7] = code.as_ptr().expose_provenance() as u64;
    let at = Address::new(object.as_mut_ptr().expose_provenance());
    at.offset(component::REFERENCE_COUNT).store_plain::<[i32; 2]>([2, 2]);
    let_go(at);
    assert_eq!(
        (at.offset(component::REFERENCE_COUNT).load_plain::<[i32; 2]>(), LAST.load(SeqCst)),
        ([1, 2], 0)
    );
    let_go(at);
    assert_eq!(
        (at.offset(component::REFERENCE_COUNT).load_plain::<[i32; 2]>(), LAST.load(SeqCst)),
        ([0, 3], 1)
    );
}

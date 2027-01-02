//! A hold on an object given back, in memory laid out as X4's, and what X4's function that makes one in another is given.
use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering::SeqCst};

use x4::Address;
use x4::data::component;

use super::in_zone::{CreateFn, Pose, let_go, unfitted};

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

/// What the last call gave as the seventh of X4's fourteen arguments and as the last one.
static GIVEN: [AtomicUsize; 2] = [const { AtomicUsize::new(usize::MAX) }; 2];

extern "C" fn create(
    _: Address,
    to: Address,
    _: Address,
    _: Address,
    _: Address,
    _: Address,
    pose: *const Pose,
    _: usize,
    _: usize,
    _: usize,
    _: usize,
    _: usize,
    _: usize,
    fitted_with: Address,
) -> Address {
    GIVEN[0].store(pose.addr(), SeqCst);
    GIVEN[1].store(fitted_with.value(), SeqCst);
    to
}

/// X4 takes its fourteenth argument from the stack and copies what it points at, if it is not nothing. So it is given, and is nothing.
#[test]
fn a_ship_made_in_a_zone_is_fitted_with_nothing() {
    let pose = Pose([1.0; 16]);
    unfitted(create as CreateFn, [Address::new(8); 6], &pose);
    assert_eq!(GIVEN.each_ref().map(|own| own.load(SeqCst)), [(&raw const pose).addr(), 0]);
}

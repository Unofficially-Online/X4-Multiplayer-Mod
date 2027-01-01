//! Tests of the boxes of shapes, in memory laid out as X4's.
extern crate std;

use std::boxed::Box;

use x4::Address;
use x4::data::shape_holder;

use super::box_sizes::{Raw, of, worked_out};
use super::poses;

/// A holder with this box.
fn holder(own: Raw) -> Address {
    let at = Address::new(Box::leak(Box::new([0_u64; 32])).as_mut_ptr() as usize);
    at.offset(shape_holder::proposed::BOX).store_plain(own);
    at
}

/// Not done.
const NOT: Option<fn()> = None;

/// X4 never writes the fourth float of a row, nor the three behind the diagonal: two PCs with the same box have the same number.
#[test]
fn what_x4_never_writes_does_not_count() {
    let one = holder([1, 2, 3, 4, 5, 6]);
    let other = holder([1, 2 | 7 << 32, 3, 4 | 8 << 32, 5 | 9 << 32, 10]);
    assert_eq!(of(one), of(other));
    assert_eq!(worked_out(one, [9, 5], NOT), worked_out(other, [9, 5], NOT));
    for at in 0..5 {
        let mut words = [1, 2, 3, 4, 5, 6];
        words[at] += 1;
        assert_ne!(of(one), of(holder(words)));
    }
}

/// The number is of the box X4 works out, not of the one that was there; a thing not all PCs know has none.
#[test]
fn an_old_box_is_gone() {
    let (old, new) = (holder([1, 1, 1, 1, 1, 1]), holder([2, 2, 2, 2, 2, 2]));
    let anew = || old.offset(shape_holder::proposed::BOX).store_plain::<Raw>([2, 2, 2, 2, 2, 7]);
    assert_eq!(worked_out(old, [9, 5], Some(anew)), worked_out(new, [9, 5], NOT));
    assert_ne!(worked_out(new, [9, 6], NOT), worked_out(new, [9, 5], NOT));
    assert_eq!(worked_out(new, [9, poses::NAMELESS], NOT), None);
}

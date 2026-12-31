//! What a record says of the kind of a piece, how X4 finds that kind, and the two lists X4 keeps such things in.
extern crate std;
use std::vec;

use x4::Address;

use super::broken_off::{first_with, goes_into, half, leaves, room_after};

/// Made up memory of X4's.
fn words(own: &[u64]) -> Address {
    Address::new(own.to_vec().leak().as_ptr().expose_provenance())
}

/// A place in the tree: what comes before it, what behind it, its number and its thing.
fn place(before: Address, behind: Address, number: u64, thing: u64) -> Address {
    words(&[0, before.value() as u64, behind.value() as u64, 0, number, thing])
}

/// A kind is found by the upper half of its number, and of two with one half always the first, on every PC. One that is not there
/// is not found as another one.
#[test]
fn a_kind_is_found_by_half_its_number() {
    let none = Address::NULL;
    let first = place(none, none, 0x7000_0001_0000_0005, 1);
    let second = place(first, none, 0x7000_0001_0000_0009, 2);
    let last = place(none, none, 0xffff_ffff_0000_0001, 4);
    let root = place(second, last, 0x8000_0000_0000_0000, 3);
    let all = words(&[0, root.value() as u64]);
    assert_eq!(first_with(all, half(0x7000_0001_0000_0009)), Some(first));
    assert_eq!([0x8000_0000, 0xffff_ffff].map(|own| first_with(all, own)), [Some(root), Some(last)]);
    assert_eq!([0, 0x7000_0000, 0x7000_0002, 0x8000_0001].map(|own| first_with(all, own)), [None; 4]);
    assert_eq!(first_with(words(&[0, 0]), 1), None);
}

/// The scene of row 182: the field has made a rock, and then the piece. The piece leaves its list and the rock stays; what does not
/// stand at the end stays too, and out of an empty list nothing goes.
#[test]
fn a_piece_leaves_the_list_of_its_field() {
    let end = words(&[0; 3]);
    let rock = words(&[end.value() as u64, end.value() as u64, 0x111]);
    let piece = words(&[end.value() as u64, rock.value() as u64, 0x222]);
    rock.store_plain(piece);
    end.store_plain(rock);
    end.offset(8).store_plain(piece);
    let mut own = vec![0_u64; 0x14];
    own[0x90 / 8] = end.value() as u64;
    own[0x98 / 8] = 2;
    let field = words(&own);
    let many = || field.offset(0x98).load_plain::<u64>();
    assert_eq!((leaves(field, Address::new(0x111)), many()), (None, 2));
    assert_eq!((leaves(field, Address::new(0x222)), many()), (Some(piece), 1));
    assert_eq!(end.load_plain::<[usize; 2]>(), [rock.value(); 2]);
    assert_eq!(rock.load_plain::<[usize; 2]>(), [end.value(); 2]);
    assert_eq!((leaves(field, Address::new(0x111)), many()), (Some(rock), 0));
    assert_eq!(end.load_plain::<[usize; 2]>(), [end.value(); 2]);
    assert_eq!((leaves(field, Address::new(0x111)), many()), (None, 0));
}

/// It goes behind those that stand in the region's list, and never beyond the room there is.
#[test]
fn a_piece_goes_to_the_end_of_its_regions_list() {
    let all = words(&[7, 0, 0]);
    let at = |nth: usize| (all.value() + nth * 8) as u64;
    let list = words(&[at(0), at(1), at(2)]);
    assert!(goes_into(list, 8) && !goes_into(list, 9));
    assert_eq!(all.load_plain::<[u64; 3]>(), [7, 8, 0]);
    assert_eq!(list.load_plain::<[u64; 3]>(), [at(0), at(2), at(2)]);
    assert!(!goes_into(words(&[0; 3]), 9));
}

/// A full list gets room for twice as many, at first for a few, and never so much that X4 would keep it in another way.
#[test]
fn a_regions_list_grows_to_a_page_at_most() {
    assert_eq!([0, 3, 8, 100].map(room_after), [Some(8), Some(8), Some(16), Some(200)]);
    assert_eq!([300, 510, 511, 900].map(room_after), [Some(511), Some(511), None, None]);
    assert!(room_after(510).unwrap() * 8 < 0x1000);
}

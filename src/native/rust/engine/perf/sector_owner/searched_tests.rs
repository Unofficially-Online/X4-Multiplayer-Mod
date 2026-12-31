//! Tests of the lists a script's search goes through; X4's own walk is a copy that does what 9.00 was read to do.
extern crate std;

use std::vec::Vec;

use x4::Address;

use super::searched::{Way, by, comes_to_all, is_walking, keep, stand_in};

/// What X4 finds on the space at `space`: its lists from the one before `kind` on, 0: all of them, and what is counted.
fn walk(space: Address, kind: usize) -> (Vec<Address>, usize, usize) {
    let word = |at: Address, offset: usize| at.offset(offset).load_plain::<usize>();
    let children = Address::new(word(space, 0xa8));
    let (first, end) = (word(children, 8), word(children, 0x10));
    assert!((end - first) / 0x20 >= kind);
    let lists = (first + kind.saturating_sub(1) * 0x20..end).step_by(0x20).map(Address::new);
    let of = |list: Address| {
        let (first, end) = (word(list, 0), word(list, 8));
        (first..end).step_by(8).map(|at| Address::new(at).load_plain::<Address>())
    };
    let all = children.offset(0x20).load_plain::<u32>() as usize;
    let kinds = Address::new(first + kind.saturating_sub(1) * 0x20).offset(0x18).load_plain::<u32>();
    (lists.flat_map(of).collect(), all, kinds as usize)
}

/// X4 finds on a stand-in the ships that were given it, whether it asks for ships or for anything, and counts them right.
#[test]
fn a_stand_in_has_its_ships() {
    let ships = [0x1000, 0x2000, 0x3000].map(Address::new);
    for count in 1..=ships.len() {
        let own = &ships[..count];
        stand_in(own, |zone| {
            assert_eq!(walk(zone, 2), (own.to_vec(), count, count));
            let (all, counted, _) = walk(zone, 0);
            assert_eq!((all.as_slice(), counted), (own, count));
        });
    }
}

/// While X4 goes through a zone, or a stand-in, where the ships are goes into no sum; before and after it does.
#[test]
fn what_a_search_asks_on_its_way_is_not_noted() {
    let mut seen = Vec::new();
    let mut note = |walk: Option<Way>| match walk {
        Some(way) => by(way, || seen.push(is_walking())),
        None => seen.push(is_walking()),
    };
    [None, Some(Way::Here), Some(Way::Told), None].into_iter().for_each(&mut note);
    assert_eq!(seen, [false, true, true, false]);
}

/// A ship only one PC has is in no number of everybody's, whichever way a search comes to it and whatever that PC was told of it
/// (off179b-0586, 2,930: three police ships of the owner's). Any other counts where every PC comes to it.
#[test]
fn a_ship_one_pc_has_alone_is_not_counted() {
    for way in [Way::Told, Way::Here, Way::Other] {
        assert!(!comes_to_all(way, true, || true, || true), "{way:?}");
        assert!(comes_to_all(way, false, || true, || true), "{way:?}");
    }
    let counts = [Way::Told, Way::Here, Way::Other].map(|way| comes_to_all(way, false, || false, || false));
    assert_eq!(counts, [true, false, false]);
}

/// Of X4's list only what was found last is looked at, and its end says how many are left.
#[test]
fn what_is_told_elsewhere_goes_out_of_the_list() {
    let mut own = [2usize, 4, 5, 6, 7].map(Address::new);
    let first = own.as_mut_ptr().expose_provenance();
    let mut list = [first, first + 5 * 8, first + 5 * 8];
    let found = Address::new(list.as_mut_ptr().expose_provenance());
    assert_eq!(keep(found, 1, |object| object.value() % 2 == 1), 2);
    assert_eq!(found.load_plain::<[usize; 3]>(), [first, first + 3 * 8, first + 5 * 8]);
    assert_eq!(Address::new(first).load_plain::<[Address; 3]>(), [2, 5, 7].map(Address::new));
    assert_eq!(keep(found, 3, |_| false), 0);
}

/// X4's filters go up from what a ship was told to hang on: it is on the highway there, and here it is not.
#[test]
fn a_ship_goes_up_from_what_was_told() {
    const PARENT: usize = 0x70;
    let thing = |parent: usize| {
        let mut words = std::vec![0usize; 0x100];
        words[PARENT / 8] = parent;
        words
    };
    let place = |words: &Vec<usize>| words.as_ptr().expose_provenance();
    let up = |object: usize| Address::new(object).offset(PARENT).load_plain::<usize>();
    let sector = thing(0);
    let (zone, highway) = (thing(place(&sector)), thing(place(&sector)));
    let ship = thing(place(&zone));
    let own = super::told::hang(Address::new(place(&ship)), Address::new(place(&highway)));
    let ways = [place(&ship), own].map(|from| {
        let above = |at: usize| Some(up(at)).filter(|&at| at != 0);
        core::iter::successors(above(from), |&at| above(at)).collect::<Vec<usize>>()
    });
    assert_eq!(ways, [[place(&zone), place(&sector)], [place(&highway), place(&sector)]]);
}

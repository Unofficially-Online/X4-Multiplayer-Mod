//! Who is tied to a place, in a list laid out as X4 has it.
extern crate std;

use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use x4::Address;

use super::vacant::{Tied, WALK, counts, is_tied, tied};

/// Words of an object, of a tie, of its other end and of a place, as far as they are looked at.
const WORDS: usize = 0xc8 / 8;

/// Something of X4's: so many words.
type Thing = [usize; WORDS];

/// Where `own` stands.
fn at(own: &Thing) -> usize {
    own.as_ptr().expose_provenance()
}

/// A place of a person that takes so much room, and that person in the state `state`, tied by it with a tie of the kind `kind`:
/// the person, the end.
fn person(takes: i32, state: usize, kind: u32) -> (&'static Thing, &'static Thing) {
    let (mut by, mut who, mut end) = ([0; WORDS], [0; WORDS], [0; WORDS]);
    by[7] = takes as usize & 0xffff_ffff;
    who[0x68 / 8] = state;
    let who: &Thing = Box::leak(Box::new(who));
    end[3] = at(who);
    end[4] = at(Box::leak(Box::new(by)));
    end[6] = kind as usize;
    (who, Box::leak(Box::new(end)))
}

/// A ring of ties, each the place here and the other end (0: none): where it stands.
fn ring(all: &[(usize, usize)]) -> usize {
    let ring: &mut [Thing] = Box::leak(vec![[0; WORDS]; all.len() + 1].into_boxed_slice());
    let places: Vec<usize> = ring.iter().map(at).collect();
    for (i, own) in ring.iter_mut().enumerate() {
        own[0] = places[(i + 1) % places.len()];
        if let Some(&(place, other)) = i.checked_sub(1).and_then(|i| all.get(i)) {
            (own[4], own[6]) = (other, place);
        }
    }
    places[0]
}

/// An object with a list of ties for each kind, the first of the kind 1.
fn object(kinds: &[&[(usize, usize)]]) -> Address {
    let lists: Vec<[usize; 3]> = kinds.iter().map(|all| [ring(all), all.len(), 0]).collect();
    let lists: &'static [[usize; 3]] = Box::leak(lists.into_boxed_slice());
    let first = lists.as_ptr().expose_provenance();
    let end = first + size_of_val(lists);
    let ties: &'static [usize; 3] = Box::leak(Box::new([first, end, end]));
    let mut own = [0; WORDS];
    own[0xc0 / 8] = ties.as_ptr().expose_provenance();
    Address::new(at(Box::leak(Box::new(own))))
}

/// Those at the place are found in every list with what they take, and nobody at another one, without an end or in a state that
/// does not count.
#[test]
fn who_is_tied_to_a_place_is_found() {
    let (here, there) = (0x1000, 0x2160);
    let [(one, end), (_, far), (other, second), (_, gone)] =
        [person(1, 1, WALK), person(1, 1, WALK), person(2, 1, 5), person(1, 3, WALK)];
    let own = object(&[
        &[],
        &[(here, at(end)), (there, at(far)), (here, 0)],
        &[],
        &[],
        &[(here, at(second)), (here, at(gone))],
    ]);
    let found: Vec<Tied> = tied(own, Address::new(here), 0b10).collect();
    let expected = [(one, WALK, 1), (other, 5, 2)].map(|(who, kind, takes)| Tied {
        who: Address::new(at(who)),
        kind,
        takes,
    });
    assert_eq!(found, expected);
    assert_eq!(tied(own, Address::new(here), 0).count(), 3, "every state counts");
    assert_eq!(tied(own, Address::new(0x3000), 0).count(), 0);
}

/// A place for people has the one it is kept for and the one who walks there in ONE list, the second (0x76e050): only the
/// walker's own end tells them apart.
#[test]
fn a_walker_lies_beside_the_one_a_place_is_kept_for() {
    let here = 0x1000;
    let [(_, kept), (walker, walks)] = [person(1, 1, 2), person(1, 1, WALK)];
    let own = object(&[&[], &[(here, at(kept)), (here, at(walks))], &[]]);
    let all: Vec<Tied> = tied(own, Address::new(here), 0).collect();
    assert_eq!(all.len(), 2);
    let left: Vec<Address> = all.iter().filter(|own| own.kind == WALK).map(|own| own.who).collect();
    assert_eq!(left, [Address::new(at(walker))]);
}

/// Lists without a tie, and an object without any list, have nobody.
#[test]
fn nobody_is_tied_where_there_is_no_tie() {
    assert_eq!(tied(object(&[&[], &[], &[]]), Address::new(0), 0).count(), 0);
    assert_eq!(tied(object(&[]), Address::new(0), 0).count(), 0);
    let bare: &Thing = Box::leak(Box::new([0; WORDS]));
    assert_eq!(tied(Address::new(at(bare)), Address::new(0), 0).count(), 0);
}

/// A state counts by its bit; with no bit at all each does.
#[test]
fn a_state_counts_by_its_bit() {
    assert!(counts(0, 5) && counts(0b10, 1) && !counts(0b10, 0));
    assert!(!counts(0xff, 8), "X4 has eight bits");
}

/// Somebody has a tie of one kind and none of another, and whoever has none at all has no list either.
#[test]
fn a_kind_of_tie_is_there_or_not() {
    let (_, end) = person(1, 1, 2);
    let place = [0; WORDS];
    let who = object(&[&[], &[(at(&place), at(end))], &[]]);
    assert_eq!([1, 2, 3, 4, 5].map(|kind| is_tied(who, kind)), [false, true, false, false, false]);
    assert!(!is_tied(Address::new(at(Box::leak(Box::new([0; WORDS])))), 2));
}

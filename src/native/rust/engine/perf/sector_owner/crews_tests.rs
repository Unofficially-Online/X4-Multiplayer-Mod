//! Which character an answer of X4's is, which descriptions are told, and what of them is not. X4's own part runs in the game only.
extern crate std;

use std::vec;

use x4::Address;

use super::crews::{character_name, is_told_kind, makes_of, says_more};
use super::values;

/// Words of a node of X4's tree of characters: the one above, those before and behind, the colour, the key; further on how
/// a person of this character is made.
const NODE: usize = 0x21;
/// Words of a description.
const DESCRIPTION: usize = 0x2c;

/// The address of a list of words.
fn at(words: &mut [u64]) -> Address {
    Address::new(words.as_mut_ptr().expose_provenance())
}

#[test]
fn a_character_is_known_by_how_it_makes_people() {
    // The anchor, then three characters in the order of their names.
    let mut all = vec![0; 4 * NODE];
    let first = all.as_mut_ptr().expose_provenance();
    let node = |i: usize| (first + i * NODE * 8) as u64;
    (all[1], all[4]) = (node(1), node(1));
    for (i, (name, makes)) in [(0x11, 0x5000), (0x22, 0x4000), (0x33, 0x6000)].into_iter().enumerate() {
        let own = &mut all[(i + 1) * NODE..][..NODE];
        own[0] = node(i);
        own[2] = if i < 2 { node(i + 2) } else { 0 };
        (own[4], own[0x20]) = (name, makes);
    }
    let tree = at(&mut all);
    assert_eq!(character_name(tree, Address::new(0x4000)), Some(0x22));
    assert_eq!(character_name(tree, Address::new(0x6000)), Some(0x33));
    assert_eq!(character_name(tree, Address::new(0x7000)), None);
}

/// THE FAULT (row 508): a yard's script says only whom to look for, and X4 marks that with 5; 0 was taken for it, so no ship of an
/// owned sector got its pilot. Somebody who is there, a macro and a group stay refused, and so does a line X4 has not read.
#[test]
fn whom_to_look_for_is_told() {
    assert_eq!([0, 1, 2, 3, 4, 5, 6].map(is_told_kind), [false, false, false, false, true, true, false]);
}

#[test]
fn a_name_or_skills_of_a_scripts_own_are_seen() {
    // Whom to look for and whose the person is: that is told.
    let mut plain = [0u64; DESCRIPTION];
    for word in [0x4a, 0x4e, 0x52, 0x38] {
        plain[word / 2] = 0x5b;
    }
    assert!(!says_more(at(&mut plain)));
    // A vector of skills that is not empty, then a name.
    let mut skills = plain;
    (skills[0xf0 / 8], skills[0xf8 / 8]) = (0x9000, 0x9070);
    assert!(says_more(at(&mut skills)));
    let mut named = plain;
    named[0x18 / 8] = 0x54;
    assert!(says_more(at(&mut named)));
}

/// THE FAULT (row 575): the pilot of a drone that fetches was another character on each PC. The owner tells his macro, and the character
/// is the first one that names it; one that names a group of that name is none.
#[test]
fn a_character_is_found_by_the_macro_it_names() {
    // What a value holds: the letters of a short text stand in it, behind them how many, and how many have room.
    let held = |name: &[u8]| {
        let mut own = vec![0u64; 8];
        for (i, &byte) in name.iter().enumerate() {
            own[4 + i / 8] |= u64::from(byte) << (i % 8 * 8);
        }
        (own[6], own[7]) = (name.len() as u64, 15);
        own
    };
    let mut names = [held(b"trade"), held(b"engineer"), held(b"engineer"), held(b"engineer")];
    let names = names.each_mut().map(|own| at(own).value() as u64);
    // How they make people: by a macro, by a group, by a macro, which a value of that type holds, and by a macro again.
    let mut makes = [[2, 0x54, names[0]], [3, 0x54, names[1]], [2, 0x50, names[2]], [2, 0x54, names[3]]];
    let makes = makes.each_mut().map(|own| at(own));
    let mut all = vec![0; 5 * NODE];
    let first = all.as_mut_ptr().expose_provenance();
    let node = |i: usize| (first + i * NODE * 8) as u64;
    (all[1], all[4]) = (node(1), node(1));
    for (i, own) in makes.iter().enumerate() {
        let at = &mut all[(i + 1) * NODE..][..NODE];
        at[0] = node(i);
        at[2] = if i < 3 { node(i + 2) } else { 0 };
        (at[4], at[0x20]) = (i as u64 + 1, own.value() as u64);
    }
    let tree = at(&mut all);
    let found = |name: &[u8]| makes_of(tree, values::hash(name)).map(Address::value);
    assert_eq!(found(b"trade"), Some(makes[0].value()));
    assert_eq!(found(b"engineer"), Some(makes[2].value()));
    assert_eq!(found(b"drone"), None);
}

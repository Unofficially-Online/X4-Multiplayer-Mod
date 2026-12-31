//! Which notes of what a side has learned are told, and what is in the owner's list then.
extern crate std;

use x4::Address;
use x4::data::{value, value_text};

use super::boards::{TABLES, held};
use super::boards_tests::person;
use super::firsts::NAME;
use super::learned::{NOTE, READER, is_hidden};
use super::values;

/// `text` as a script's name.
fn name(text: &str) -> [u8; NAME] {
    let mut name = [0; NAME];
    name[..text.len()].copy_from_slice(text.as_bytes());
    name
}

/// THE FAULT: a ship in an owned sector wrote a thing down for its side on its owner's PC alone. Who is about to write finds no
/// list, so that it makes a new one, which is seen; who chooses gets the true one, and so does who asks its own pilot.
#[test]
fn who_writes_finds_no_list() {
    const AT: usize = value_text::proposed::TEXT / size_of::<u64>();
    const OWN: usize = 0x10;
    const OTHER: usize = 0x20;
    let asks = |script: &str, whose: usize, note: &[u8]| {
        let mut text = [0_u64; AT + 4];
        text[AT..].copy_from_slice(&values::string(note));
        let asked = [u64::from(value::proposed::TYPE_TEXT), text.as_ptr() as u64];
        is_hidden([OWN, whose], Address::new(asked.as_ptr() as usize), || name(script))
    };
    let writers =
        ["fight.attack.object.bigtarget", "fight.attack.object.fighter", "move.attack.object.capital"];
    for script in writers {
        assert!(asks(script, OTHER, NOTE), "{script}");
        assert!(!asks(script, OWN, NOTE) && !asks(script, OTHER, b"$attacktarget"), "{script}");
    }
    assert!(!asks(READER, OTHER, NOTE) && !asks(READER, OWN, NOTE));
}

/// It goes with nobody's notes at a hand-over: then a side would have it on some PCs and not on others.
#[test]
fn the_list_goes_at_a_hand_over() {
    assert!(TABLES.contains(&NOTE));
}

/// What somebody has under a name is found among others, and nothing where there is none.
#[test]
fn a_note_is_found_by_its_name() {
    let note = core::str::from_utf8(NOTE).expect("letters");
    let own = person(&[("$fleet", [1, 2]), (note, [1, 7]), ("$goattack", [1, 3]), ("$a", [1, 4])]);
    assert_eq!(held(own, NOTE).load_plain::<[u64; 2]>(), [1, 7]);
    assert_eq!(held(own, b"$a").load_plain::<[u64; 2]>(), [1, 4]);
    assert!(held(own, b"$b").is_null() && held(person(&[]), NOTE).is_null());
}

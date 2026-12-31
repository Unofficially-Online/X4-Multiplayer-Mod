//! Tests of the lines every PC says.
extern crate std;

use std::vec;
use std::vec::Vec;

use x4::{Address, Cell};

use super::spoken::{Lines, Speech, ended, go, lines_of, read_line, read_request, write_line, write_request};
use super::values::{Reader, Writer};

/// A line is known by who says it and by its two numbers.
#[test]
fn a_line_is_known_by_its_speaker_and_its_numbers() {
    let said = Lines::<4>::new();
    said.asked((7, [10301, 2005]), true);
    assert!(said.has((7, [10301, 2005])));
    assert!(!said.has((8, [10301, 2005])));
    assert!(!said.has((7, [10301, 2006])));
    assert!(!said.has((0, [0, 0])));
}

/// What an owner's script has somebody say is said on one PC, also when it was once said on all.
#[test]
fn a_line_of_an_owners_script_is_not_everybodys() {
    let said = Lines::<4>::new();
    said.asked((7, [1, 2]), false);
    assert!(!said.has((7, [1, 2])));
    said.asked((7, [1, 2]), true);
    said.asked((7, [1, 2]), false);
    assert!(!said.has((7, [1, 2])));
}

/// The oldest goes when there is no room, and a line asked for again takes no second place.
#[test]
fn the_oldest_goes_first() {
    let said = Lines::<2>::new();
    for line in [1, 1, 1, 2] {
        said.asked((7, [1, line]), true);
    }
    assert!(said.has((7, [1, 1])) && said.has((7, [1, 2])));
    said.asked((7, [1, 3]), true);
    assert!(!said.has((7, [1, 1])) && said.has((7, [1, 2])) && said.has((7, [1, 3])));
}

/// A request is a list of places of 0x30 bytes, the silence before a line one of them.
#[test]
fn silence_is_no_line() {
    let mut places = [0u32; 24];
    places[..2].copy_from_slice(&[u32::MAX, 450]);
    places[12..14].copy_from_slice(&[10301, 11201]);
    let begin = places.as_ptr() as usize;
    let list = [begin, begin + size_of_val(&places)];
    let at = Address::new(list.as_ptr() as usize);
    assert_eq!(lines_of(at).collect::<Vec<_>>(), vec![[10301, 11201]]);
}

/// The event's form: its keyword at 0x18, then four values of 16 bytes, who spoke, the page, the line, whether it was cut
/// short. Another keyword is no end of a line.
#[test]
fn the_end_of_a_line_names_it() {
    let mut form = [0u32; 32];
    form[6] = 0x512;
    form[14] = 10301;
    form[18] = 2005;
    let handler = Address::new(form.as_ptr() as usize);
    assert_eq!(ended(handler, || Some(7)), Some((7, [10301, 2005])));
    assert_eq!(ended(handler, || None), None);
    form[6] = 0x4ac;
    let handler = Address::new(form.as_ptr() as usize);
    assert_eq!(ended(handler, || Some(7)), None);
}

/// A request comes back as it was told, whoever it is for, and so does each of its lines, without its list of moments and what
/// stands in the byte X4 does not write.
#[test]
fn a_request_is_read_as_it_was_told() {
    let none = Address::NULL;
    let speech = Speech {
        speaker: 0,
        lines: none,
        priority: -50,
        cuts: true,
        to: none,
        about: none,
        marks: 5,
        text: none,
        slots: [8, 3],
        scope: 7,
    };
    let keys = [1 << 63 | 9, 0, 7];
    let line: [u32; 12] = core::array::from_fn(|i| 0xa500_0000 + i as u32);
    let room = [const { Cell::new(0) }; 32];
    let mut out = Writer::new(&room, |_| None, |_| ());
    write_request(&mut out, keys, &speech);
    write_line(&mut out, &line);
    let words = out.end().expect("it fits");
    let bytes: Vec<u8> = room[..words].iter().flat_map(|word| word.get().to_le_bytes()).collect();
    let mut from = Reader(&bytes);
    let (its, own) = read_request(&mut from).expect("it is whole");
    assert_eq!(its, keys);
    assert_eq!((own.priority, own.cuts, own.marks, own.slots, own.scope), (-50, true, 5, [8, 3], 7));
    let mut told = line;
    told[2..8].fill(0);
    told[8] = 8;
    assert_eq!(read_line(&mut from), Some(told));
    assert!(from.0.is_empty() && go(Reader(&bytes[..20])).is_none());
}

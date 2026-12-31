//! Tests of what a piece says of a ship a player flies: it comes out as it went in, and half of it is none.
extern crate std;
use std::vec::Vec;

use x4::Address;

use super::level::{
    ALL, Aim, BANK, Gun, Heat, LAST_UPDATE, Later, To, beyond, by_bank, keeps, mode_from, next, number_of,
    put_beyond, read_flies, waits, write_flies,
};
use crate::players::slots::pilot_places::carry::Flies;

/// What `write` puts into a room of `most` bytes; None: there was no room.
fn written(most: usize, write: impl FnOnce(&mut To<'_>) -> Option<()>) -> Option<Vec<u8>> {
    let mut room = std::vec::Vec::from([0xee; 256]);
    let mut to = To::new(&mut room[..most]);
    write(&mut to)?;
    let used = to.used;
    Some(room[..used].to_vec())
}

/// Place, axes, speed and spin come out to the last bit, whatever they are, and nothing is left behind.
#[test]
fn how_a_ship_flies_comes_out_as_it_went_in() {
    let mut flies = Flies::default();
    for (own, number) in flies.iter_mut().flatten().zip(1u8..) {
        *own = f32::from(number) * -1_234.567_8;
    }
    let bytes = written(72, |to| write_flies(to, &flies)).expect("its bytes");
    assert_eq!(bytes.len(), 72);
    let mut left = &bytes[..];
    assert_eq!(read_flies(&mut left), Some(flies));
    assert!(left.is_empty());
    assert!(written(71, |to| write_flies(to, &flies)).is_none());
    assert_eq!(read_flies(&mut &bytes[..71]), None);
}

/// A player who travels does so on every PC, and one who does not, does not; who scans is left to it, and so is who is told what
/// they do already.
#[test]
fn a_player_travels_everywhere_or_nowhere() {
    assert_eq!([0, 1].map(|was| mode_from(was, true)), [Some(1), None]);
    assert_eq!([0, 1].map(|was| mode_from(was, false)), [None, Some(0)]);
    assert!((2..5).all(|was| [true, false].map(|travels| mode_from(was, travels)) == [None; 2]));
}

/// Guns come out one behind the other, each with what it has; one that is cut off, or says what nobody knows, is none.
#[test]
fn guns_come_out_as_they_went_in() {
    let aim = Some(Aim(0.75f32.to_bits(), 12.5f64.to_bits(), (-1.0f64).to_bits(), 1));
    let heat = Some(Heat(9_400, 13.0f64.to_bits(), 14.25f64.to_bits()));
    let guns = [
        Gun { key: 7, aim, heat },
        Gun { key: 8, aim: None, heat },
        Gun { key: 9, aim, heat: None },
        Gun { key: u64::MAX, aim: None, heat: None },
    ];
    let bytes = written(256, |to| guns.iter().try_for_each(|own| own.write(to))).expect("their bytes");
    let mut left = &bytes[..];
    for own in guns {
        assert_eq!(Gun::read(&mut left), Some(own));
    }
    assert!(left.is_empty() && Gun::read(&mut left).is_none());
    assert_eq!(Gun::read(&mut &bytes[..20]), None);
    let mut other = bytes;
    other[8] = 4;
    assert_eq!(Gun::read(&mut &other[..]), None);
}

/// A gun waits for its heat until it has one, is gone, or has waited long enough; the last that was told counts, and a newer one
/// that was set ends the wait.
#[test]
fn a_heat_waits_for_its_gun() {
    let own = Later::<2>::new();
    let heat = |value| Heat(value, 1, 2);
    assert_eq!([own.put(5, heat(10), 100), own.put(5, heat(20), 101), own.put(6, heat(30), 101)], [true; 3]);
    assert!(!own.put(7, heat(40), 101), "there is no room");
    let step = |tick, has: Option<bool>| {
        let (mut asked, mut ended) = (Vec::new(), Vec::new());
        let sets = |key, Heat(value, ..)| {
            asked.push((key, value));
            if key == 5 { has } else { Some(false) }
        };
        own.step(tick, sets, |has| ended.push(has));
        (asked, ended)
    };
    assert_eq!(step(102, Some(false)), (Vec::from([(5, 20), (6, 30)]), Vec::new()));
    assert_eq!(step(103, Some(true)), (Vec::from([(5, 20), (6, 30)]), Vec::from([true])));
    assert_eq!(step(300, None), (Vec::from([(6, 30)]), Vec::new()));
    assert_eq!(step(301, None), (Vec::from([(6, 30)]), Vec::from([false])));
    assert!(own.put(5, heat(50), 400) && own.put(6, heat(60), 400));
    assert_eq!(step(401, None), (Vec::from([(5, 50), (6, 60)]), Vec::new()), "that gun is gone");
    own.ends(6);
    assert_eq!(step(402, None), (Vec::new(), Vec::new()));
}

/// The next bytes, and none when there are fewer.
#[test]
fn bytes_come_one_behind_the_other() {
    let mut left = &[1u8, 2, 3][..];
    assert_eq!(
        (next::<2>(&mut left), next::<2>(&mut left), next::<1>(&mut left)),
        (Some([1, 2]), None, Some([3]))
    );
}

/// Each word of a controller is in the number of them all, and in one byte: the first in the lowest, the last in the highest.
#[test]
fn every_word_of_the_hands_is_in_their_number() {
    let words: [u64; ALL] = core::array::from_fn(|own| own as u64 * 0x0101_0101);
    let (sum, groups) = number_of(words.into_iter());
    assert_eq!(number_of(words.into_iter()), (sum, groups));
    let mut seen = [false; 8];
    for own in 0..ALL {
        let mut others = words;
        // A small change may leave a byte of its group as it was: that of the whole does not.
        let bytes = (1..=4u64).fold(0, |bytes, change| {
            others[own] = words[own] ^ change;
            let (now, now_groups) = number_of(others.into_iter());
            assert_ne!(now, sum, "word {own}");
            bytes | (now_groups ^ groups)
        });
        let byte = bytes.trailing_zeros() as usize / 8;
        assert_eq!(bytes & !(0xff << (8 * byte)), 0, "word {own} is in one byte only");
        seen[byte] = true;
    }
    assert_eq!(seen, [true; 8]);
}

/// THE FAULT: the collision assist of the player's PC pushed the ship upwards in the step behind its crossing, and that of the PC
/// with the copy did not, for the copy had been elsewhere. What is told is what both have then, and their number says so.
#[test]
fn both_push_a_ship_alike() {
    let hands = |rises: f32, touched: f64| {
        let mut own = std::vec![0u64; 0x19510 / 8];
        own[0x194d8 / 8] = u64::from(rises.to_bits()) << 32;
        own[0x19320 / 8] = touched.to_bits();
        own
    };
    let (mut theirs, mut here) = (hands(0.5, 71.25), hands(0.0, -1.0));
    let [theirs, here] = [&mut theirs, &mut here].map(|own| Address::new(own.as_mut_ptr() as usize));
    let sum = |own: Address| number_of(beyond(own).into_iter()).0;
    assert_ne!(sum(theirs), sum(here));
    let told = [0, u64::from(0.5f32.to_bits()) << 32, 71.25f64.to_bits(), 0, 0];
    assert_eq!(put_beyond(here, told), (true, [0, 0, (-1.0f64).to_bits(), 0, 0]));
    assert_eq!(put_beyond(theirs, told), (true, told));
    assert_eq!(sum(theirs), sum(here));
    assert_eq!(here.offset(0x194dc).load_plain::<f32>(), 0.5);
    assert_eq!(put_beyond(here, [0, 0, 7, 8, 9]), (false, told));
    assert_eq!(beyond(here), [0, 0, 7, 8, 9]);
}

/// Behind a ship's way into another zone X4 does not look for the next one for 0.2 s, on the PC whose ship flew there alone. In the
/// word of the wait stands the update's length too, which says nothing.
#[test]
fn a_ship_that_came_into_a_zone_waits_before_it_looks_for_the_next() {
    let length = u64::from(0.05f32.to_bits()) << 32;
    let came = [0, 0, 0, 80.2f64.to_bits(), u64::from(0.2f32.to_bits()) | length];
    let copy = [0, 0, 0, 80.2f64.to_bits(), length];
    assert!(waits(&came, 80.25) && waits(&came, 80.35) && !waits(&came, 80.45));
    assert!(waits(&copy, 80.2) && !waits(&copy, 80.25));
}

/// Two PCs may read the two banks of X4's pathing the other way round. A controller that took the one its PC reads has taken the
/// one that is read on the other PC, too, and one that did not has not. None yet stays none, and no other word is touched.
#[test]
fn whether_a_controller_took_what_is_read_is_told_and_not_which() {
    for (told_in, put_in) in [(0u32, 0u32), (0, 1), (1, 0), (1, 1)] {
        for word in [0u64, 1] {
            let put = by_bank(BANK, by_bank(BANK, word, told_in), put_in);
            assert_eq!(put == u64::from(put_in), word == u64::from(told_in), "{told_in} {put_in} {word}");
            assert!(put < 2);
        }
        assert_eq!([by_bank(BANK, 2, told_in), by_bank(LAST_UPDATE, 1, told_in)], [2, 1]);
        // MEASURED (test-meets-0517): in the upper half of the word stood 0x458f2ddb on one PC and 0x4665c73a on the other.
        let upper = 0x458f_2ddb_u64 << 32;
        let put = by_bank(BANK, by_bank(BANK, upper | u64::from(told_in), told_in), put_in);
        assert_eq!(put, upper | u64::from(put_in), "the lower half alone is the number of a bank");
    }
}

/// An answer of X4's list as it lies in memory: a word, the one with a lesser time, the one with a greater, a word, its time.
type Node = [usize; 5];

/// A kept answer is found by its time alone, wherever it stands in the tree, and in no empty list.
#[test]
fn a_kept_answer_is_found_by_its_time() {
    let times = [10.0f64, 5.0, 20.0, 15.0];
    let mut nodes: [Node; 4] = times.map(|time| [0, 0, 0, 0, time.to_bits() as usize]);
    let at = |own: &Node| own.as_ptr() as usize;
    let [first, less, more, inner] = nodes.each_ref().map(at);
    nodes[0][1] = less;
    nodes[0][2] = more;
    nodes[2][1] = inner;
    let list = [0usize, first];
    let list = Address::new(list.as_ptr() as usize);
    for time in times {
        assert!(keeps(list, time), "{time}");
    }
    for time in [0.0, 7.0, 12.0, 16.0, 30.0] {
        assert!(!keeps(list, time), "{time}");
    }
    let empty = [0usize; 2];
    assert!(!keeps(Address::new(empty.as_ptr() as usize), 10.0));
}

//! Tests of `joiners`.
extern crate std;
use std::{vec, vec::Vec};

use super::joiners::{About, FIRST_WORDS, Said, about, packed, read_words, unlike, unpacked, write_words};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// Slots 1 and 3.
const THERE: u32 = 0b101;

#[test]
fn all_have_said_it_when_everybody_there_has_said_it_about_this_step() {
    let said = Said::new();
    let all = |said: &Said| said.all(THERE).map(|all| all.map(|[first, ..]| first).collect::<Vec<_>>());
    said.hear(1, 0, [5; 3]);
    assert!(all(&said).is_none(), "it is about no step");
    assert!(said.is_about(700) && !said.is_about(700));
    said.hear(1, 699, [5; 3]);
    said.hear(3, 700, [6; 3]);
    assert!(all(&said).is_none(), "the first one spoke about another step");
    said.hear(1, 700, [7; 3]);
    assert_eq!(all(&said), Some(vec![7, 6]));
    assert!(said.all(0b111).is_none() && said.all(0).is_none(), "slot 2 has not said it; nobody plays");
    said.hear(0, 700, [1; 3]);
    said.hear(9, 700, [1; 3]);
    assert!(said.is_about(800));
    assert!(all(&said).is_none());
}

#[test]
fn each_pc_says_it_once_and_again_when_there_was_no_room() {
    let said = Said::new();
    said.say(|_| panic!("it is about no step"));
    said.is_about(40);
    said.say(|_| false);
    let mut told = 0;
    said.say(|since| {
        told = since;
        true
    });
    assert_eq!(told, 40);
    said.say(|_| panic!("it has said it"));
}

#[test]
fn a_list_that_is_another_on_one_pc_is_named() {
    let [same, other] = [[1, 2, 3], [1, 9, 3]];
    assert_eq!(unlike([same, same, same].into_iter()), 0);
    assert_eq!(unlike([same, other, [1, 2, 4]].into_iter()), 0b110);
    assert_eq!((unlike([same].into_iter()), unlike([].into_iter())), (0, 0));
}

/// Behind the first words each player's slot has one, from slot 1 on, and the rest counts from there.
#[test]
fn each_player_has_a_word_in_a_join() {
    let all: Vec<About> = (0..FIRST_WORDS + 2).map(about).collect();
    let first = FIRST_WORDS - PLAYERS_MAX;
    assert_eq!((all[0], all[first - 1]), (About::Head(0), About::Head(first - 1)));
    assert_eq!((all[first], all[FIRST_WORDS - 1]), (About::Home(1), About::Home(PLAYERS_MAX)));
    assert_eq!(all[FIRST_WORDS..], [About::Rest(0), About::Rest(1)]);
}

#[test]
fn words_come_out_as_they_went_in_whatever_the_room() {
    let all: Vec<u64> = vec![0, 1, 0xf, 0x10, u64::MAX, 0x8000_0000_0000_0000, 0x38001, 7];
    let word = |at: usize| all.get(at).copied();
    for room in [18, 19, 40, 200] {
        let (mut text, mut from) = (vec![], 0);
        loop {
            let mut part = vec![0; room];
            let length = write_words(from, word, &mut part);
            if length == 0 {
                break;
            }
            from += part[..length].iter().filter(|&&letter| letter == b'.').count();
            text.extend_from_slice(&part[..length]);
        }
        let mut read = vec![];
        let done = read_words(&text, |word| {
            read.push(word);
            Some(())
        });
        assert_eq!((done, &read), (Some(()), &all), "with room for {room} letters");
    }
    assert_eq!(write_words(0, |_| Some(u64::MAX), &mut [0; 16]), 0, "no room for one");
}

#[test]
fn another_text_is_refused() {
    let read = |text: &[u8]| read_words(text, |_| Some(()));
    assert!(read(b"1f.").is_some());
    for text in [&b"1f"[..], b"", b"1..2.", b"g.", b"+1.", b"11112222333344445."] {
        assert!(read(text).is_none());
    }
    assert!(read_words(b"1.2.", |word| (word != 2).then_some(())).is_none(), "one too many");
}

#[test]
fn how_the_lists_were_put_in_order_goes_into_one_number() {
    let lists = [[1, 23], [7, 0x1fff]];
    assert_eq!(unpacked(packed(lists.map(Some))), lists);
    assert_eq!(packed([Some([1, 1]), Some([1, 1])]), 0x9_0009);
    for odd in [None, Some([0, 1]), Some([8, 1]), Some([1, 0x2000])] {
        assert_eq!([packed([odd, Some([1, 1])]), packed([Some([1, 1]), odd])], [0; 2], "{odd:?}");
    }
}

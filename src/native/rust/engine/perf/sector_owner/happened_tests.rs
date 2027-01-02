//! What happens in a player's place, on its way into news.
extern crate std;

use std::vec::Vec;

use x4::Cell;

use super::events::{Event, HEAD, HEARER, OVER, have_room};
use super::happened::{at_once, fits, goes, in_parts};
use super::hearers::Lists;
use super::news;
use super::rolls::Roll;

/// No event of these tests has its scripts in a list.
static NO_LISTS: Lists<0> = Lists::new();

/// The bytes of an event of the sector 7 with `values` words and `scripts` scripts, without its first word.
fn event(values: u32, scripts: u32) -> Vec<u8> {
    let head = [7, 0, 0x580, 77, values];
    let all = head.into_iter().chain(100..100 + values).chain(1000..1000 + scripts * HEARER as u32);
    all.flat_map(u32::to_le_bytes).collect()
}

/// The parts of `own` for a PC whose lists nobody knows.
fn parts(own: &[u8]) -> Option<Vec<[Vec<u8>; 2]>> {
    static NONE: Roll = Roll::new();
    let mut all = Vec::new();
    in_parts(own, &NONE, |event, whom| {
        assert_eq!(whom.lists, 0);
        all.push([event.to_vec(), whom.scripts.to_vec()]);
        true
    })?;
    Some(all)
}

/// An event with a few scripts goes in one part, one with many in several: each has room in one piece of news and is an
/// event by itself, and together they name every script once, in the order they were in.
#[test]
fn an_event_goes_in_parts_that_have_room() {
    for (values, scripts, many) in
        [(16, 1, 1), (16, 40, 1), (16, 41, 2), (195, 25, 3), (195, 45, 5), (0, 0, 0), (4, 500, 13)]
    {
        let own = event(values, scripts);
        let all = parts(&own).expect("an event");
        assert_eq!(all.len(), many, "{values} words, {scripts} scripts");
        let mut heard = Vec::new();
        for part in all {
            let whole = part.concat();
            assert!(whole.len() / 4 + 6 <= news::WORDS);
            let read = Event::read(&whole).expect("each is an event");
            assert_eq!((read.keyword, read.values.len()), (0x580, values as usize * 4));
            heard.extend_from_slice(read.hearers.0);
        }
        assert_eq!(heard, own[(HEAD - 1 + values as usize) * 4..]);
    }
}

/// What is no event has no parts.
#[test]
fn what_is_no_event_has_no_parts() {
    assert!(parts(&[]).is_none());
    assert!(parts(&event(16, 1)[..20]).is_none(), "its values are not all there");
    assert!(parts(&event(300, 1)).is_none(), "no room beside its values");
}

/// The end of a transfer has its own way, and what is too long waits for the turn.
#[test]
fn some_events_wait_for_the_turn() {
    assert!(goes(0x580, 20));
    assert!(goes(0x580, 200) && !goes(0x580, 201));
    assert!(OVER.iter().all(|&over| !goes(over, 20)));
}

/// What a record's work raises on its owner's PC has no sector's name, and goes at once like the rest; none waits with the
/// switch on, and a sector that is another PC's by now tells nothing.
#[test]
fn an_event_of_no_named_sector_goes_at_once() {
    assert!(at_once(0, true, false, false));
    assert!(!at_once(0, false, true, true), "as before, for a comparison");
    assert!(at_once(7, true, false, true) && at_once(7, false, true, true));
    assert!(!at_once(7, true, true, false) && !at_once(7, false, false, true));
}

/// Of the events that go so many as have room, from the oldest on; what stays does not count.
#[test]
fn as_many_go_as_have_room() {
    let kept = [3, 7, 0, 100, 5, 8, 0, 101, 1, 1, 3, 7, 0, 102, 3, 7, 0, 103].map(Cell::new);
    let up_to = |room| have_room(&kept, &NO_LISTS, room, |own| own[1].get() == 7);
    assert_eq!([0, 15, 16, 31, 32, 47, 48, 500].map(up_to), [0, 0, 10, 10, 14, 14, 18, 18]);
    assert_eq!(have_room(&kept[..0], &NO_LISTS, 64, |_| true), 0);
}

/// One that very many scripts hear goes alone when the records it needs are free and as many stay as always: by its words and
/// its scripts, and never one that is longer than the room for it.
#[test]
fn one_goes_alone_only_whole() {
    // 30 words, 40 scripts and what stands ahead: 236 words, 15 records for each list
    let needs = |scripts: usize| 2048 + scripts.div_ceil(40) * 15;
    for scripts in [801, 2_000, 4_800] {
        assert!(fits(30, scripts, needs(scripts)) && !fits(30, scripts, needs(scripts) - 1), "{scripts}");
    }
    assert!(!fits(30, 4_920, 4096), "longer than the room");
    // 150 words leave room for 20 scripts: two pieces of 16 records for each list
    assert!(fits(150, 800, 2048 + 20 * 2 * 16) && !fits(150, 800, 2048 + 20 * 2 * 16 - 1));
    assert!(!fits(30, 801, 2048), "nothing goes while only the spare ones are free");
}

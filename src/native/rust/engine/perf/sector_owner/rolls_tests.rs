//! Lists of scripts under a number, on the PC that tells and on one that hears.
extern crate std;

use std::vec;
use std::vec::Vec;

use super::events::HEARER;
use super::rolls::{Hearers, NAMED_BYTES, Roll, is_any};

/// Bytes of a script's name.
const NAME: usize = HEARER * 4;
/// Words of names a usual event leaves room for.
const ROOM: usize = 215;

/// The names of `count` scripts of which the first is `first`.
fn names(first: u32, count: u32) -> Vec<u8> {
    let name = |script: u32| [script, 0, 1, script ^ 0x55, 7];
    (first..first + count).flat_map(name).flat_map(u32::to_le_bytes).collect()
}

/// The PC that tells, one that hears, and what is on its way between them.
struct Two {
    /// The teller's roll there,
    teller: Roll,
    /// and on the other PC.
    other: Roll,
    /// Each piece of news on its way: its lists, its new one, its names, all who are to hear it.
    on_way: Vec<(u32, u32, Vec<u8>, Vec<u8>)>,
    /// The step.
    now: u64,
}

impl Two {
    /// Two PCs that know no list.
    fn new() -> Self {
        Self { teller: Roll::new(), other: Roll::new(), on_way: vec![], now: 0 }
    }

    /// An event for `scripts` is told: for each piece its lists, whether one is new, how many names.
    fn tell(&mut self, scripts: &[u8], room: usize) -> Vec<(u32, bool, usize)> {
        self.now += 1;
        let (mut at, mut told, mut all) = (0, vec![], vec![]);
        while let Some(whom) = self.teller.next(scripts, &mut at, room) {
            assert!(whom.scripts.len() <= room * 4);
            let own = heard(&self.teller, whom).expect("the teller has its own lists");
            self.teller.told(whom, self.now);
            all.extend_from_slice(&own);
            told.push((whom.lists, whom.new != 0, whom.scripts.len() / NAME));
            self.on_way.push((whom.lists, whom.new, whom.scripts.to_vec(), own));
        }
        assert_eq!(all, scripts, "every script once, in its order");
        told
    }

    /// The oldest `count` pieces on their way are done on both PCs.
    fn done(&mut self, count: usize) {
        for (lists, new, scripts, all) in self.on_way.drain(..count) {
            let whom = Hearers { lists, new, scripts: &scripts };
            assert_eq!(heard(&self.other, whom).as_ref(), Some(&all), "as the teller meant it");
            assert_eq!(heard(&self.teller, whom).as_ref(), Some(&all), "still, on its own PC");
            self.other.done(whom, false);
            self.teller.done(whom, true);
        }
    }
}

/// The names of all `whom` says, as `roll` has them.
fn heard(roll: &Roll, whom: Hearers<'_>) -> Option<Vec<u8>> {
    let mut out = vec![0; NAMED_BYTES + ROOM * 4];
    let length = roll.names(whom, &mut out)?;
    out.truncate(length);
    Some(out)
}

/// A list goes by its names until every PC has it, then by its number; a longer one in several.
#[test]
fn a_list_goes_by_its_names_once() {
    let mut two = Two::new();
    let long = names(100, 62);
    assert_eq!(two.tell(&long, ROOM), [(0, true, 40), (0, true, 22)]);
    assert_eq!(two.tell(&long, ROOM), [(0, false, 40), (0, false, 22)], "on its way");
    two.done(1);
    assert_eq!(two.tell(&long, ROOM), [(1, false, 22)], "half of it is known");
    two.done(4);
    assert_eq!(two.tell(&long, ROOM), [(0x0201, false, 0)]);
    let more = names(100, 63);
    assert_eq!(two.tell(&more, ROOM), [(1, true, 23)], "another end");
    two.done(2);
    assert_eq!(two.tell(&more, ROOM), [(0x0301, false, 0)]);
}

/// A few scripts go by their names, and one piece says four lists at most.
#[test]
fn few_go_by_their_names_and_many_in_several_pieces() {
    let mut two = Two::new();
    let few = names(5, 7);
    for _ in 0..2 {
        assert_eq!(two.tell(&few, ROOM), [(0, false, 7)]);
        two.done(1);
    }
    let many = names(100, 230);
    assert_eq!(two.tell(&many, ROOM).len(), 6);
    two.done(6);
    assert_eq!(two.tell(&many, ROOM), [(0x0403_0201, false, 0), (0x0605, false, 0)]);
    assert!(two.tell(&[], ROOM).is_empty());
}

/// Beside long values only some names have room: they get no number, but a list with one goes by it.
#[test]
fn a_long_event_makes_no_list() {
    let mut two = Two::new();
    let long = names(100, 62);
    assert_eq!(
        two.tell(&long, 50),
        [(0, false, 10); 4]
            .into_iter()
            .chain([(0, false, 10), (0, false, 10), (0, false, 2)])
            .collect::<Vec<_>>()
    );
    two.done(7);
    two.tell(&long, ROOM);
    two.done(2);
    assert_eq!(two.tell(&long, 50), [(0x0201, false, 0)]);
}

/// With more lists than numbers the one that was not said for the longest time goes, but none that is on its way.
#[test]
fn a_number_gets_another_list_only_when_nothing_says_it() {
    let mut two = Two::new();
    let list = |i: u32| names(1000 * (i + 1), 10);
    for i in 0..64 {
        assert_eq!(two.tell(&list(i), ROOM), [(0, true, 10)]);
    }
    assert_eq!(two.tell(&list(64), ROOM), [(0, false, 10)], "all numbers are on their way");
    two.done(65);
    assert_eq!(two.tell(&list(0), ROOM), [(1, false, 0)]);
    assert_eq!(two.tell(&list(2), ROOM), [(3, false, 0)]);
    assert_eq!(two.tell(&list(64), ROOM), [(0, true, 10)], "in the place of the second");
    assert_eq!(two.on_way.last().expect("told").1, 2);
    assert_eq!(two.tell(&list(1), ROOM), [(0, true, 10)], "in that of the fourth");
    assert_eq!(two.on_way.last().expect("told").1, 4);
    two.done(4);
    assert_eq!(two.tell(&list(64), ROOM), [(2, false, 0)]);
    assert_eq!(two.tell(&list(0), ROOM), [(1, false, 0)]);
    two.done(2);
}

/// All numbers have a list, and an event is for the one not said for the longest time and for a new one behind it: the new one
/// gets the number of another, not the one the same news says.
#[test]
fn news_gives_away_no_number_it_says_itself() {
    let mut two = Two::new();
    let known = names(100, 40);
    two.tell(&known, ROOM);
    for i in 1..64 {
        two.tell(&names(1000 * i, 10), ROOM);
    }
    two.done(64);
    let both = names(100, 60);
    assert_eq!(two.tell(&both, ROOM), [(1, true, 20)]);
    assert_eq!(two.on_way.last().expect("told").1, 2);
    two.done(1);
    assert_eq!(two.tell(&both, ROOM), [(0x0201, false, 0)]);
}

/// Whatever is told and however long it is on its way, all hear what the teller meant.
#[test]
fn lists_that_change_all_the_time_are_heard_as_told() {
    let mut two = Two::new();
    let mut dice = 7u64;
    let mut roll = |sides: u64| {
        dice = dice.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
        (dice >> 33) % sides
    };
    for _ in 0..4000 {
        let own = names(100 * roll(90) as u32, 1 + roll(120) as u32);
        two.tell(&own, if roll(4) == 0 { 60 } else { ROOM });
        let ready = roll(two.on_way.len() as u64 + 1) as usize;
        two.done(ready);
    }
    two.done(two.on_way.len());
}

/// Who has no such list, as somebody who joined, can not say who hears; all begin anew together.
#[test]
fn a_number_without_a_list_is_known_as_such() {
    let mut two = Two::new();
    let own = names(100, 20);
    two.tell(&own, ROOM);
    two.done(1);
    let whom = Hearers { lists: 1, new: 0, scripts: &[] };
    assert!(heard(&two.other, whom).is_some() && heard(&Roll::new(), whom).is_none());
    assert!(heard(&two.other, Hearers { lists: 0x41, ..whom }).is_none(), "beyond the last number");
    two.teller.clear();
    two.other.clear();
    assert_eq!(two.tell(&own, ROOM), [(0, true, 20)]);
}

/// Which lists a script is in.
#[test]
fn the_lists_of_a_script_are_found() {
    let mut two = Two::new();
    two.tell(&names(100, 20), ROOM);
    two.tell(&names(110, 20), ROOM);
    let with = |script: u64| two.teller.with(|name| name == script);
    assert_eq!([99, 100, 115, 129, 130].map(with), [0, 0b1, 0b11, 0b10, 0]);
    assert_eq!(
        [0, 1, 0x0200, 0x0201, 0x40, 0xff].map(|lists| is_any(lists, 0b10)),
        [false, false, true, true, false, false]
    );
}

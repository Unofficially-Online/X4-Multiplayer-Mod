//! What a pilot keeps, from the owner to another PC that has older values, in memory laid out as X4's.
extern crate std;

use std::string::String;
use std::vec::Vec;

use x4::{Address, Cell};

use super::boards::{self, Boards, Name};
use super::bound_for::{self, Told};
use super::events_tests::{SHIP, SHIP_THERE, THERE, stays, string};
use super::groups_tests::{self, GROUPS, group, key, object};
use super::numbers::OWN_FIRST;
use super::rests::{self, End, NOTED};
use super::sent_out;
use super::values::{Reader, Writer, hash, letters};
use crate::determinism::creation::runtime_ids::types::{BLOCK_SHIFT, LOCAL_VIEW_BLOCK};

/// Bytes from a person to the map, and from there to the root of the tree.
pub(super) const ROOT: usize = 0x330 + 8;
/// Bytes from a node to the smaller ones, the greater ones, its hash, its name and its value.
const LEFT: usize = 8;
/// See `LEFT`.
const RIGHT: usize = 0x10;
/// See `LEFT`.
const HASH: usize = 0x20;
/// See `LEFT`.
const NAME: usize = 0x28;
/// See `LEFT`.
const VALUE: usize = 0x48;

/// The place in the tree of `map` that leads to the node `hash`, or would.
pub(super) fn place(map: Address, hash: u64) -> Address {
    let mut at = map.offset(LEFT);
    loop {
        let node = at.load_plain::<Address>();
        if node.is_null() || node.offset(HASH).load_plain::<u64>() == hash {
            return at;
        }
        at = node.offset(if node.offset(HASH).load_plain::<u64>() < hash { RIGHT } else { LEFT });
    }
}

/// X4's place of a name's value.
extern "C" fn entry(map: Address, name: *const Name) -> Address {
    let [hash, text @ ..] = Address::new(name.addr()).load_plain::<[u64; 5]>();
    let at = place(map, hash);
    if at.load_plain::<Address>().is_null() {
        let long = text[3] > 15;
        let copy: Vec<u64> = if long {
            let bytes = Address::new(text[0] as usize);
            let own: Vec<u8> = (0..=text[2] as usize).map(|i| bytes.offset(i).load_plain::<u8>()).collect();
            assert_eq!(own.last(), Some(&0), "X4 copies the end too");
            own.chunks(8)
                .map(|eight| eight.iter().rev().fold(0, |word, &byte| word << 8 | u64::from(byte)))
                .collect()
        } else {
            Vec::new()
        };
        let first = if long { stays(&copy).value() as u64 } else { text[0] };
        at.store_plain::<Address>(stays(&[0, 0, 0, 0, hash, first, text[1], text[2], text[3], 0]));
    }
    at.load_plain::<Address>().offset(VALUE)
}

/// X4 takes a name away.
pub(super) extern "C" fn remove(map: Address, name: *const Name) {
    let at = place(map, Address::new(name.addr()).load_plain::<u64>());
    let node = at.load_plain::<Address>();
    let [left, right] = [LEFT, RIGHT].map(|side| node.offset(side).load_plain::<Address>());
    at.store_plain::<Address>(right);
    let mut smallest = at;
    while !smallest.load_plain::<Address>().is_null() {
        smallest = smallest.load_plain::<Address>().offset(LEFT);
    }
    smallest.store_plain::<Address>(left);
}

/// A name holds a value.
extern "C" fn hold(at: Address, value: Address) -> Address {
    at.store_plain::<Address>(stays(&value.load_plain::<[u64; 2]>()));
    value.store_plain::<[u64; 2]>([0; 2]);
    at
}

/// X4's functions.
pub(super) const BOARDS: Boards = Boards { entry, remove, hold, groups: GROUPS };

/// A person who keeps these.
pub(super) fn person(kept: &[(&str, [u64; 2])]) -> Address {
    let own = stays(&[0; 0x360 / 8]);
    for (name, value) in kept {
        let [a, b, c, d] = string(name);
        let at = place(own.offset(ROOT - LEFT), hash(name.as_bytes()));
        let node = [0, 0, 0, 0, hash(name.as_bytes()), a, b, c, d, stays(value).value() as u64];
        at.store_plain::<Address>(stays(&node));
    }
    own
}

/// The words the owner writes for `person`.
fn sent(person: Address) -> Vec<u8> {
    let room = [const { Cell::new(0) }; 512];
    let mut to = Writer::new(&room, key, |_| ());
    boards::write(person, boards::NOTED, &mut to).expect("names");
    room[..to.end().expect("room")].iter().flat_map(|word| word.get().to_le_bytes()).collect()
}

/// Every name below the node at `at` with what it holds, the smallest hash first.
pub(super) fn kept(at: Address) -> Vec<(String, [u64; 2])> {
    let node = at.load_plain::<Address>();
    if node.is_null() {
        return Vec::new();
    }
    let name = letters(node, NAME).expect("a name");
    let own = String::from_utf8(name.bytes().to_vec()).expect("letters");
    let mut all = kept(node.offset(LEFT));
    all.push((own, node.offset(VALUE).load_plain::<Address>().load_plain::<[u64; 2]>()));
    all.extend(kept(node.offset(RIGHT)));
    all
}

/// The other PC has an older value, a name the owner no longer has, and a table of its own, which stays.
#[test]
fn a_pilot_keeps_what_the_owners_kept() {
    let long = "$a_name_of_more_than_fifteen";
    let owner = person(&[("$count", [1, 5]), (long, [5, 9]), ("$table", [0x58, 1]), ("$empty", [0, 0])]);
    let other = person(&[("$table", [0x58, 2]), ("$count", [1, 4]), ("$old", [1, 3])]);
    let words = sent(owner);
    for one in [other, owner] {
        let mut from = Reader(&words);
        assert_eq!(BOARDS.make(one, &THERE, &mut from), Some(()));
        assert!(from.0.is_empty());
    }
    let [here, mut there] = [owner, other].map(|one| kept(one.offset(ROOT)));
    assert_eq!(here.len(), 4);
    for (name, value) in &mut there {
        if name == "$table" {
            assert_eq!(core::mem::replace(&mut value[1], 1), 2);
        }
    }
    assert_eq!(here, there);
}

/// When a rest ends is told beside the owner's own notes, and what they say of a rest it does not know of any longer goes.
#[test]
fn the_ends_of_rests_go_with_the_notes() {
    let time = |seconds: f64| [8, seconds.to_bits()];
    let [begins, looks] = rests::NAMES.map(|name| core::str::from_utf8(name).expect("letters"));
    let owner = person(&[("$count", [1, 5]), (begins, time(3.0)), (looks, time(4.0))]);
    for (ends, expected) in [
        ([End::At(9.5), End::Noted], &[(begins, time(9.5)), (looks, time(4.0))][..]),
        ([End::No, End::At(8.0)], &[(looks, time(8.0))]),
        ([End::No; 2], &[]),
        (NOTED, &[(begins, time(3.0)), (looks, time(4.0))]),
    ] {
        let room = [const { Cell::new(0) }; 512];
        let mut to = Writer::new(&room, key, |_| ());
        boards::write(owner, (ends, Told::Noted, sent_out::Told::Noted), &mut to).expect("names");
        let words: Vec<u8> =
            room[..to.end().expect("room")].iter().flat_map(|word| word.get().to_le_bytes()).collect();
        let other = person(&[(looks, time(1.0)), ("$old", [1, 3])]);
        assert_eq!(BOARDS.make(other, &THERE, &mut Reader(&words)), Some(()));
        let mut all = kept(other.offset(ROOT));
        all.retain(|(name, _)| name != "$count");
        all.sort();
        let expected: Vec<_> = expected.iter().map(|&(name, held)| (String::from(name), held)).collect();
        assert_eq!(all, expected);
    }
}

/// Where a pilot was on its way to is told beside its notes, and an older goal goes.
#[test]
fn a_goal_goes_with_the_notes() {
    let [of, to] = bound_for::NAMES.map(|name| core::str::from_utf8(name).expect("letters"));
    let [here, there] = [[0xa, SHIP.1], [0xa, SHIP_THERE]];
    let owner = person(&[("$count", [1, 5]), (of, [1, 2]), (to, here)]);
    let count = ("$count", [1, 5]);
    for (told, expected) in [
        (Told::Is { script: 0, goal: SHIP.1 }, &[count, (to, there), (of, [1, 1])][..]),
        (Told::Is { script: 0, goal: 0 }, &[count, (of, [1, 1])]),
        (Told::No, &[count]),
        (Told::Noted, &[count, (to, there), (of, [1, 2])]),
    ] {
        let room = [const { Cell::new(0) }; 512];
        let mut to = Writer::new(&room, key, |_| ());
        boards::write(owner, (NOTED, told, sent_out::Told::Noted), &mut to).expect("names");
        let words: Vec<u8> =
            room[..to.end().expect("room")].iter().flat_map(|word| word.get().to_le_bytes()).collect();
        let other = person(&[(of, [1, 5]), ("$old", [1, 3])]);
        assert_eq!(BOARDS.make(other, &THERE, &mut Reader(&words)), Some(()));
        let mut all = kept(other.offset(ROOT));
        all.sort();
        let expected: Vec<_> = expected.iter().map(|&(name, held)| (String::from(name), held)).collect();
        assert_eq!(all, expected, "{told:?}");
    }
}

/// A leader's escorts are the owner's everywhere, also where he had none or something else under that name; a table of the
/// scripts' own is nowhere.
#[test]
fn a_leader_keeps_his_escorts() {
    let (a, b) = (object(true), object(true));
    let held = |objects: &[u64]| [0x57, group(objects).value() as u64];
    let table = ("$sellpricetable", [0x58, 1]);
    let queue = ("$parkingqueue", [0x58, 2]);
    let owner = person(&[("$escortgroup", held(&[b, a])), table, queue]);
    let words = sent(owner);
    let others = [
        person(&[("$escortgroup", held(&[a, object(true)])), table, queue]),
        person(&[("$escortgroup", [1, 4]), ("$fleet", held(&[a]))]),
        person(&[table]),
        owner,
    ];
    for one in others {
        assert_eq!(BOARDS.make(one, &THERE, &mut Reader(&words)), Some(()));
        let all = kept(one.offset(ROOT));
        let [(name, [kind, escorts])] = all.as_slice() else { panic!("{} names", all.len()) };
        assert_eq!((name.as_str(), kind), ("$escortgroup", &0x57));
        assert_eq!(groups_tests::of(Address::new(*escorts as usize)), [b, a]);
    }
}

/// Whose turn it is at a station is nobody's behind a hand-over, whoever the owner, or another PC, had there.
#[test]
fn nobody_keeps_a_turn() {
    let [looks, docks] = boards::TURNS.map(|name| core::str::from_utf8(name).expect("letters"));
    let count = ("$count", [1, 5]);
    let owner = person(&[count, (looks, [1, 7]), (docks, [0, 0])]);
    let words = sent(owner);
    for one in [person(&[(looks, [1, 7])]), person(&[count, (docks, [1, 9])]), person(&[]), owner] {
        assert_eq!(BOARDS.make(one, &THERE, &mut Reader(&words)), Some(()));
        assert_eq!(kept(one.offset(ROOT)), [(String::from(count.0), count.1)]);
    }
}

/// What the mission scripts note while somebody walks is each PC's own, whatever the owner had when it wrote: one that has gone
/// here does not come back, and one that is here stays.
#[test]
fn a_mark_of_a_walk_stays_as_it_is_here() {
    let [critical, blocking, _] = boards::MARKS.map(|name| core::str::from_utf8(name).expect("letters"));
    let count = ("$count", [1, 5]);
    let told = [sent(person(&[count, (critical, [1, 1])])), sent(person(&[count]))];
    let list = (blocking, [0x54, 0x7000]);
    let kinds: [&[(&str, [u64; 2])]; 5] =
        [&[], &[(critical, [1, 0])], &[(critical, [1, 1])], &[(critical, [1, 1]), list], &[list]];
    for (words, mine) in told.iter().flat_map(|words| kinds.map(|mine| (words, mine))) {
        let other = person(&[mine, &[("$old", [1, 3])]].concat());
        assert_eq!(BOARDS.make(other, &THERE, &mut Reader(words)), Some(()));
        let mut all = kept(other.offset(ROOT));
        all.sort();
        let mut expected: Vec<_> = [mine, &[count]].concat();
        expected.sort();
        assert_eq!(all, expected.iter().map(|&(name, held)| (String::from(name), held)).collect::<Vec<_>>());
    }
}

/// The cue that leads a person has no key: it goes by its number, which all PCs know, also where an order with that number
/// would be one PC's own. One only the owner knows is nothing.
#[test]
fn a_person_keeps_the_cue_that_leads_them() {
    let like_an_order = 7 << 18 | (u64::from(OWN_FIRST) + 5);
    let own = u64::from(LOCAL_VIEW_BLOCK << BLOCK_SHIFT) + 5;
    for (cue, there) in [(1, [0x12, 1]), (like_an_order, [0x12, like_an_order]), (own, [0, 0]), (0, [0, 0])] {
        let words = sent(person(&[("$StateMachine", [0x12, cue])]));
        let other = person(&[("$StateMachine", [0x12, 1])]);
        assert_eq!(BOARDS.make(other, &THERE, &mut Reader(&words)), Some(()));
        assert_eq!(kept(other.offset(ROOT)), [(String::from("$StateMachine"), there)]);
    }
}

/// Words that end too early, or count more than there can be, are no names.
#[test]
fn half_a_board_is_none() {
    let words = sent(person(&[("$count", [1, 5])]));
    for length in (0..words.len()).step_by(4) {
        assert_eq!(BOARDS.make(person(&[]), &THERE, &mut Reader(&words[..length])), None, "{length}");
    }
    assert_eq!(BOARDS.make(person(&[]), &THERE, &mut Reader(&[200, 0, 0, 0])), None);
    assert_eq!(BOARDS.make(person(&[]), &THERE, &mut Reader(&sent(person(&[])))), Some(()));
}

/// A name that holds something else has another number, and no other name has.
#[test]
fn each_name_has_a_number_of_its_own() {
    let room = [const { Cell::new(0) }; 64];
    let of = |count: u64| {
        let mut all = Vec::new();
        let own = person(&[("$count", [1, count]), ("$empty", [0, 0]), ("$other", [1, 7])]);
        boards::each(own, || Writer::new(&room, key, |_| ()), |name, sum| all.push((name, sum)));
        all
    };
    let [own, other] = [of(4), of(5)];
    assert_eq!(own.len(), 3);
    let apart: Vec<_> = own.iter().zip(&other).filter(|(own, other)| own != other).collect();
    assert_eq!(apart.len(), 1);
    assert_eq!((apart[0].0.0, apart[0].1.0), (hash(b"$count"), hash(b"$count")));
}

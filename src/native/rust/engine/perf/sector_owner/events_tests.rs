//! The values of an event on their way from the owner to every PC, in memory laid out as X4's.
extern crate std;

use std::borrow::ToOwned;
use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use x4::data::md_keyword::proposed::EVENT_NPC_CREATED;
use x4::data::{
    assignment_table, faction_tree_node, r#macro, purpose_table, script_event_handler, script_event_record,
    value,
};
use x4::{Address, Cell};

use super::events::{
    Event, FIRST, Kinds, OVER, VALUES, add, as_named, first_from, is_its_end, is_told, join, settle, split,
    thing, tidy, while_telling,
};
use super::hearers::Lists;
use super::local;
use super::numbers::OWN_FIRST;
use super::shared_tables_tests::table_of;
use super::travel::is_room_free;
use super::values::{Maker, Place, Reader, VALUE, Writer, hash};

/// Eight bytes of a text.
const ARGON: u64 = u64::from_le_bytes(*b"argon\0\0\0");
/// THE FAULT (shipped58, 3,229): a hit named an attacker that was dead; one PC had forgotten its key by then, the other had not. Now
/// both name nobody, and before that, while all hold it, both name it. What the save had keeps its number.
#[test]
fn the_dead_are_named_alike() {
    let made = 0x8004_1e20_b82a_e89d;
    assert_eq!([0x1dd9b2, 0].map(|runtime| as_named(made, runtime, false)), [0, 0]);
    assert_eq!(as_named(made, 0x1dd9b2, true), 0x1dd9b2);
    assert_eq!(as_named(0x5189b, 0xb69a6, false), 0xb69a6);
    assert_eq!(as_named(0, 0, true), 0);
}

/// A ship's runtime ID on this PC, and its portable key.
pub(super) const SHIP: (u64, u64) = (5, 0x1234_5678_9abc);
/// The same ship's runtime ID on the other PC.
pub(super) const SHIP_THERE: u64 = 77;

/// Memory that stays, holding `words`; its address.
pub(super) fn stays(words: &[u64]) -> Address {
    Address::new(Box::leak(words.to_vec().into_boxed_slice()).as_ptr() as usize)
}

/// A std::string with these letters, as X4 lays it out.
pub(super) fn string(letters: &str) -> [u64; 4] {
    let mut inline = [0u8; 16];
    match inline.get_mut(..letters.len()) {
        Some(room) if letters.len() < 16 => {
            room.copy_from_slice(letters.as_bytes());
            let [first, second] =
                [0, 8].map(|at| u64::from_le_bytes(inline[at..at + 8].try_into().expect("eight bytes")));
            [first, second, letters.len() as u64, 15]
        }
        _ => {
            let own = Box::leak(letters.to_owned().into_boxed_str());
            [own.as_ptr() as u64, 0, own.len() as u64, own.len() as u64]
        }
    }
}

/// What an event is about stands in its first value, but for a person who came into the physics and for what a player has
/// repaired: X4 leaves that one empty.
#[test]
fn an_event_says_whom_it_is_about() {
    let hears = |keyword: u32, values: [(u32, u64); VALUES]| {
        let script = stays(&[0; (FIRST + VALUES * VALUE).div_ceil(8)]);
        script.offset(script_event_handler::EVENT_ID).store_plain(keyword);
        for (i, (kind, held)) in values.into_iter().enumerate() {
            script.offset(FIRST + i * VALUE).store_plain(kind);
            script.offset(FIRST + i * VALUE + 8).store_plain(held);
        }
        thing(script)
    };
    let (none, ship, other) = ((0, 0), (value::TYPE_COMPONENT, SHIP.0), (value::TYPE_COMPONENT, SHIP_THERE));
    let killed = script_event_record::proposed::DESTROYED;
    assert_eq!(hears(killed, [ship, other, none, none]), Some(SHIP.0));
    assert_eq!(hears(killed, [none, other, none, none]), None);
    assert_eq!(hears(EVENT_NPC_CREATED, [none, ship, none, none]), Some(SHIP.0));
    assert_eq!(hears(EVENT_NPC_CREATED, [none; VALUES]), None, "the person is gone");
    for repaired in [0x5e8, 0x5e9] {
        assert_eq!(hears(repaired, [none, ship, other, none]), Some(SHIP.0), "the leak, not what it is on");
    }
}

/// X4's allocation.
extern "C" fn allocate(size: usize, _: usize, _: usize, _: usize, _: u32) -> Address {
    stays(&vec![0; size.div_ceil(8)])
}

/// X4's new text in an empty value.
extern "C" fn set_text(value: Address, text: Address) {
    let [first, second, length, capacity] = text.load_plain::<[u64; 4]>();
    let at = if capacity > 15 { Address::new(first as usize) } else { text };
    assert_eq!(at.offset(length as usize).load_plain::<u8>(), 0, "X4 copies the end too");
    let letters: Vec<u8> = (0..length as usize).map(|i| at.offset(i).load_plain::<u8>()).collect();
    assert!(capacity > 15 || second >> 56 == 0, "the end of a short text is its length's");
    let [a, b, c, d] = string(core::str::from_utf8(&letters).expect("letters"));
    value.offset(8).store_plain::<u64>(stays(&[1, 0, 0, 0, a, b, c, d]).value() as u64);
    value.store_plain::<u32>(0x54);
}

/// X4's new position in an empty value.
extern "C" fn set_position(value: Address, place: *const Place) {
    let place = Address::new(place.addr()).load_plain::<[u64; 2]>();
    value.offset(8).store_plain::<u64>(stays(&[1, 0, 0, 0, place[0], place[1]]).value() as u64);
    value.store_plain::<u32>(0x63);
}

/// A table of X4's, empty or not: the number of its holders, the anchor of its tree and its first node.
pub(super) fn a_table(is_full: bool) -> Address {
    let own = stays(&[0; 12]);
    let first = if is_full { stays(&[0; 8]) } else { own.offset(0x20) };
    own.store_plain::<u64>(1);
    own.offset(0x40).store_plain::<u64>(first.value() as u64);
    own
}

/// X4 makes the value an empty table.
extern "C" fn set_table(value: Address) -> Address {
    let own = a_table(false);
    value.offset(8).store_plain::<u64>(own.value() as u64);
    value.store_plain::<u32>(0x58);
    own.offset(0x20)
}

/// X4's vector of values gets `count` empty ones.
extern "C" fn resize(vector: Address, count: usize) {
    let first = stays(&vec![0; count * 2 + 1]).value() as u64;
    let last = first + (count * VALUE) as u64;
    vector.store_plain::<[u64; 3]>([first, last, last]);
}

/// X4's list takes the vector over.
extern "C" fn list(list: Address, vector: Address) -> Address {
    list.offset(0x18).store_plain::<[u64; 3]>(vector.load_plain::<[u64; 3]>());
    vector.store_plain::<[u64; 3]>([0; 3]);
    list
}

std::thread_local! {
    /// What was written into tables: the table, the key and what stands there, as `shown`.
    static WRITTEN: core::cell::RefCell<Vec<[std::string::String; 3]>> = const { core::cell::RefCell::new(Vec::new()) };
}

/// A value to look at: a text's letters, else its type and number; which table it is does not count.
fn shown(at: Address) -> std::string::String {
    let [kind, held] = at.load_plain::<[u64; 2]>();
    match kind as u32 {
        0x54 => {
            let text = Address::new(held as usize).offset(0x20);
            let letters = super::values::first_letters(text, 64);
            core::str::from_utf8(letters.bytes()).expect("letters").to_owned()
        }
        0x58 => "table".to_owned(),
        own => std::format!("{own:x}:{held}"),
    }
}

/// X4's place in a table is written, but in none with one holder alone.
extern "C" fn write(whose: Address, key: Address, held: Address) -> usize {
    if whose.offset(8).load_plain::<Address>().load_plain::<u32>() == 1 {
        return 0;
    }
    WRITTEN.with_borrow_mut(|all| all.push([whose, key, held].map(shown)));
    1
}

/// A value's text or table has one holder less.
extern "C" fn release(at: Address) {
    let holders = at.offset(8).load_plain::<Address>();
    holders.store_plain::<u32>(holders.load_plain::<u32>() - 1);
}

/// A table with one entry: the tree's anchor.
fn table() -> Address {
    let [a, b, c, d] = string("argon");
    let node = stays(&[0, 0, 0, 0, hash(b"argon"), 0, 0, 0, a, b, c, d]);
    let above = stays(&[0, node.value() as u64, 0, 0, hash(b"argon") + 1, 0]);
    stays(&[0, above.value() as u64, 0])
}

/// The other PC.
pub(super) const THERE: Maker = Maker {
    runtime: |key| if key == SHIP.1 { SHIP_THERE } else { 0 },
    tables: || [Address::NULL, table()],
    named: |kind, name| if name == hash(b"defence") { u64::from(kind) << 8 } else { 0 },
    tag: |name| [&b""[..], b"dock_s"].iter().position(|own| *own == name).map(|at| at as u32),
    allocate,
    set_text,
    set_position,
    set_table,
    resize,
    list,
    write,
    release,
};

/// The words of the value at `at`; what could not be sent is a table, or an object without a name.
fn words(at: Address, key: fn(u64) -> Option<u64>) -> Vec<u32> {
    let room = [const { Cell::new(0) }; 64];
    let mut out = Writer::new(&room, key, |kind| assert!([0x58, 10, 0x63].contains(&kind)));
    out.value(at);
    room[..out.end().expect("room")].iter().map(Cell::get).collect()
}

/// What a leader says to a yard: a text, and ships in a list by their runtime IDs; the third value is a list with nothing in it.
/// Each is let go of by the one who has made it.
#[test]
fn a_request_lists_ships_by_their_numbers() {
    let own = stays(&[0; 6]);
    let [text, ships, none] = [0, 1, 2].map(|i| own.offset(i * VALUE));
    THERE.letters(text, c"longer than fifteen letters");
    THERE.objects(ships, &[SHIP.0, SHIP_THERE]);
    THERE.objects(none, &[]);
    assert_eq!(shown(text), "longer than fifteen letters");
    let held = |at: Address| {
        let [kind, held] = at.load_plain::<[u64; 2]>();
        assert_eq!(kind, value::proposed::TYPE_LIST as u64);
        Address::new(held as usize)
    };
    let within = |at: Address| held(at).offset(0x18).load_plain::<[usize; 2]>();
    let [first, end] = within(ships);
    let object = value::TYPE_COMPONENT.into();
    assert_eq!(end - first, 2 * VALUE);
    assert_eq!(Address::new(first).load_plain::<[u64; 4]>(), [object, SHIP.0, object, SHIP_THERE]);
    let [first, end] = within(none);
    assert_eq!(first, end);
    [text, ships, none].into_iter().for_each(|at| THERE.let_go(at));
    assert_eq!([ships, none].map(|at| held(at).load_plain::<u32>()), [0, 0]);
    THERE.let_go(stays(&[1, 42])); // a number is held by nobody
}

/// A list as a pilot's signal has it: whose it is, a text, a ship, numbers in a list of their own, and a table, which is
/// "nothing" on the other side unless it is empty; a ship the others do not have is "nothing" too.
#[test]
fn a_signals_list_reaches_the_other_pc() {
    let text = |letters| {
        let [a, b, c, d] = string(letters);
        stays(&[1, 0, 0, 0, a, b, c, d]).value() as u64
    };
    let list = |values: &[u64]| {
        let first = stays(values).value() as u64;
        stays(&[1, 0, 0, first, first + values.len() as u64 * 8, 0]).value() as u64
    };
    let [a, b, c, d] = string("argon");
    let faction = stays(&[0, 0, a, b, c, d]).value() as u64;
    let numbers = list(&[3, 42, 7, 0.5f64.to_bits(), 0, 0]);
    let long = "a text that is longer than fifteen letters..";
    let all = [
        [0x49, faction],
        [0x54, text("recon update")],
        [0x54, text(long)],
        [0x55, text("")],
        [10, SHIP.0],
        [10, 6],
        [0x56, numbers],
        [0x58, a_table(true).value() as u64],
        [0x58, a_table(false).value() as u64],
        [0x1e, 7],
        [0x63, stays(&[1, 0, 0, 0, 0x4000_0000_3f80_0000, 0x4040_0000]).value() as u64],
        [0x63, 0],
    ];
    let from = stays(&[0x56, list(all.as_flattened())]);
    let sent = words(from, |runtime| (runtime == SHIP.0).then_some(SHIP.1));
    let bytes: Vec<u8> = sent.iter().flat_map(|word| word.to_le_bytes()).collect();
    let to = stays(&[0, 0]);
    let mut reader = Reader(&bytes);
    assert_eq!(THERE.value(&mut reader, to), Some(()));
    assert!(reader.0.is_empty());
    let there = |runtime| (runtime == SHIP_THERE).then_some(SHIP.1);
    assert_eq!(words(to, there), sent);
    let made = to.offset(8).load_plain::<Address>();
    assert_eq!(made.load_plain::<u32>(), 1);
    let first = made.offset(0x18).load_plain::<Address>();
    let kinds: Vec<u32> = (0..all.len()).map(|i| first.offset(i * VALUE).load_plain::<u32>()).collect();
    assert_eq!(kinds, [0x49, 0x54, 0x54, 0x55, 10, 0, 0x56, 0, 0x58, 0x1e, 0x63, 0]);
    let name = first.offset(8).load_plain::<Address>().offset(0x10).load_plain::<u64>();
    assert_eq!(name, ARGON);
}

/// THE FAULT: the wings a patrol may send out, what the ships it hunts are for, and the post or role somebody is to have (row 507) were
/// "nothing" on every PC. All go by their name, and so does a macro; one the other PC has none of is "nothing".
#[test]
fn an_assignment_goes_by_its_name() {
    let named = |kind: u64, name: &[u8]| {
        let node = stays(&[0; 16]);
        node.offset(faction_tree_node::proposed::KEY).store_plain::<u64>(hash(name));
        let in_node = [assignment_table::proposed::NODE_VALUE, purpose_table::proposed::NODE_VALUE];
        [kind, node.offset(in_node[usize::from(kind == 0x4f)] as usize).value() as u64]
    };
    let kind = stays(&[0; 16]);
    kind.offset(r#macro::NAME).store_plain(string("defence"));
    let all = [
        named(0x4e, b"defence"),
        named(0x4e, b"attack"),
        [0x4e, 0],
        named(0x4f, b"defence"),
        [0x4f, 0],
        [0x50, kind.value() as u64],
        [0x50, 0],
        [1, 5],
        named(0x4c, b"defence"),
        named(0x4c, b"attack"),
        [0x4c, 0],
        named(0x4d, b"defence"),
        named(0x4d, b"attack"),
        [0x4d, 0],
    ];
    let first = stays(all.as_flattened()).value() as u64;
    let list = stays(&[1, 0, 0, first, first + (all.len() * VALUE) as u64, 0]);
    let room = [const { Cell::new(0) }; 64];
    let mut out = Writer::new(&room, |_| None, |kind| assert!((0x4c..=0x50).contains(&kind)));
    out.value(stays(&[0x56, list.value() as u64]));
    let sent = out.end().expect("room");
    let bytes: Vec<u8> = room[..sent].iter().flat_map(|word| word.get().to_le_bytes()).collect();
    let (mut reader, to) = (Reader(&bytes), stays(&[0, 0]));
    assert_eq!(THERE.value(&mut reader, to), Some(()));
    assert!(reader.0.is_empty());
    let made = to.offset(8).load_plain::<Address>().offset(0x18).load_plain::<Address>();
    let made: [_; 14] = core::array::from_fn(|i| made.offset(i * VALUE).load_plain::<[u64; 2]>());
    let [none, five] = [[0; 2], [1, 5]];
    assert_eq!(made[..8], [[0x4e, 0x4e00], none, none, [0x4f, 0x4f00], none, [0x50, 0x5000], none, five]);
    assert_eq!(made[8..], [[0x4c, 0x4c00], none, none, [0x4d, 0x4d00], none, none]);
}

/// Who boards says in a table who sends how many marines, and of which kinds in a table of its own. In an event it reaches the
/// other PC with all that is in it, but for a place whose key only the owner has; elsewhere it is "nothing".
#[test]
fn a_table_goes_with_what_is_in_it() {
    let text = |letters| {
        let [a, b, c, d] = string(letters);
        [0x54, stays(&[1, 0, 0, 0, a, b, c, d]).value() as u64]
    };
    let kinds = table_of(&[(text("$elite"), [1, 2]), (text("$veteran"), [1, 5])]);
    let own = table_of(&[
        ([10, 6], [1, 1]),
        (text("$launcher"), [10, SHIP.0]),
        (text("$marinetieramounts"), kinds),
        (text("$nummarineslaunching"), [1, 7]),
    ]);
    let room = [const { Cell::new(0) }; 128];
    let key = |runtime| (runtime == SHIP.0).then_some(SHIP.1);
    let mut out = Writer::new(&room, key, |kind| assert_eq!(kind, 10)).for_event();
    out.value(stays(&own));
    let sent = out.end().expect("room");
    let bytes: Vec<u8> = room[..sent].iter().flat_map(|word| word.get().to_le_bytes()).collect();
    let (mut reader, to) = (Reader(&bytes), stays(&[0, 0]));
    assert_eq!(THERE.value(&mut reader, to), Some(()));
    assert!(reader.0.is_empty());
    assert_eq!(shown(to), "table");
    assert_eq!(to.offset(8).load_plain::<Address>().load_plain::<u32>(), 1, "one holder, as X4 makes it");
    let written = WRITTEN.take();
    let ship = std::format!("a:{SHIP_THERE}");
    let places = [
        ["$launcher", &ship],
        ["$elite", "1:2"],
        ["$veteran", "1:5"],
        ["$marinetieramounts", "table"],
        ["$nummarineslaunching", "1:7"],
    ];
    assert_eq!(written, places.map(|[key, held]| ["table", key, held].map(str::to_owned)));
    let cut = &bytes[..bytes.len() - 4];
    assert_eq!(THERE.value(&mut Reader(cut), stays(&[0, 0])), None, "it ends too early");
    assert_eq!(words(stays(&own), key), [0], "only an event takes it along");
}

/// A boarding every PC knows and an order go by their number in an event, and nowhere else; no number is nothing.
#[test]
fn an_operation_goes_by_its_number() {
    let room = [const { Cell::new(0) }; 32];
    let mut out = Writer::new(&room, |_| None, |kind| assert_eq!(kind, 0xd)).for_event();
    for own in [[0xd, 4711], [0x10, 4712], [0xd, 0]] {
        out.value(stays(&own));
    }
    let sent = out.end().expect("room");
    let bytes: Vec<u8> = room[..sent].iter().flat_map(|word| word.get().to_le_bytes()).collect();
    let mut reader = Reader(&bytes);
    let mut next = || {
        let to = stays(&[0, 0]);
        assert_eq!(THERE.value(&mut reader, to), Some(()));
        to.load_plain::<[u64; 2]>()
    };
    assert_eq!([next(), next(), next()], [[0xd, 4711], [0x10, 4712], [0, 0]]);
    let mut out = Writer::new(&room, |_| None, |kind| assert_eq!(kind, 0xd));
    out.value(stays(&[0xd, 4711]));
    assert_eq!((out.end(), room[0].get()), (Some(1), 0));
}

/// THE FAULT: the orders a leader gave to its wing are a list of numbers, and each was "nothing" behind a hand-over. One that
/// all PCs know goes by it, one that only its owner has is "nothing", and so are all in what the PCs compare.
#[test]
fn orders_in_a_list_go_by_their_number() {
    let all = [[0x10, 4712], [0x10, u64::from(OWN_FIRST) + 5], [0x10, 0], [0xd, 4711], [1, 5]];
    let first = stays(all.as_flattened()).value() as u64;
    let list = stays(&[1, 0, 0, first, first + (all.len() * VALUE) as u64, 0]);
    let room = [const { Cell::new(0_u32) }; 32];
    let made = |mut out: Writer<'_>| {
        out.value(stays(&[0x56, list.value() as u64]));
        let sent = out.end().expect("room");
        let bytes: Vec<u8> = room[..sent].iter().flat_map(|word| word.get().to_le_bytes()).collect();
        let to = stays(&[0, 0]);
        assert_eq!(THERE.value(&mut Reader(&bytes), to), Some(()));
        let made = to.offset(8).load_plain::<Address>().offset(0x18).load_plain::<Address>();
        [0, 1, 2, 3, 4].map(|i| made.offset(i * VALUE).load_plain::<[u64; 2]>())
    };
    let writer = || Writer::new(&room, |_| None, |kind| assert!([0x10, 0xd].contains(&kind)));
    let [none, five] = [[0; 2], [1, 5]];
    assert_eq!(made(writer()), [[0x10, 4712], none, none, none, five]);
    assert_eq!(made(writer().for_comparing()), [none, none, none, none, five]);
}

/// Words that are no value, or end too early, make none; a value without room is not sent.
#[test]
fn half_a_value_is_none() {
    for wrong in [&[][..], &[3, 1], &[0x54, 5, 0], &[0x56, 2, 0], &[0x58], &[0x56, 100_000]] {
        let bytes: Vec<u8> = wrong.iter().flat_map(|word: &u32| word.to_le_bytes()).collect();
        assert_eq!(THERE.value(&mut Reader(&bytes), stays(&[0, 0])), None, "{wrong:?}");
    }
    let room = [const { Cell::new(0) }; 2];
    let mut out = Writer::new(&room, |_| None, |_| ());
    out.value(stays(&[3, 1]));
    assert_eq!(out.end(), None);
}

/// Lists in lists in lists come to an end, on both sides.
#[test]
fn a_list_in_itself_ends() {
    let inner = stays(&[0x56, 0]);
    let at = inner.value() as u64;
    let own = stays(&[1, 0, 0, at, at + 16, 0]);
    inner.offset(8).store_plain::<u64>(own.value() as u64);
    let room = [const { Cell::new(0) }; 16];
    let mut out = Writer::new(&room, |_| None, |kind| assert_eq!(kind, 0x56));
    out.value(inner);
    let sent = out.end().expect("room");
    let bytes: Vec<u8> = room[..sent].iter().flat_map(|word| word.get().to_le_bytes()).collect();
    assert_eq!(THERE.value(&mut Reader(&bytes), stays(&[0, 0])), Some(()));
}

/// Each kind is counted for itself, in the order they came.
#[test]
fn kinds_are_counted() {
    let kinds = Kinds::new();
    for kind in [0x580, 0x4ac, 0x580] {
        kinds.add(kind);
    }
    let mut room = [0u8; 64];
    let mut row = x4::Row::begin(&mut room);
    kinds.show(&mut row, "k");
    let length = row.finish();
    assert_eq!(&room[..length], b"k=580:2+4ac:1");
}

/// Room for no list: every event keeps its scripts behind it.
static NO_LISTS: Lists<0> = Lists::new();

/// `split` by the sector.
fn part<const N: usize>(
    kept: &[Cell<u32>],
    lists: &Lists<N>,
    out: &mut [u8],
    of: impl Fn(u64) -> bool,
) -> Option<(usize, usize)> {
    split(kept, lists, out, |own| of(u64::from(own[1].get()) | u64::from(own[2].get()) << 32))
}

/// One sector's events go, in their order, the others stay in theirs; without room for them none is lost.
#[test]
fn a_sectors_events_go_alone() {
    let words = [3, 7, 0, 100, 2, 9, 1, 4, 7, 0, 101, 102, 2, 7, 1];
    let kept = words.map(Cell::new);
    let mut out = [0u8; 64];
    let taken = part(&kept, &NO_LISTS, &mut out, |sector| sector == 7);
    assert_eq!(taken, Some((6, 9 * 4)));
    let sent: Vec<u32> =
        out[..9 * 4].chunks_exact(4).map(|word| u32::from_le_bytes(word.try_into().expect("4"))).collect();
    assert_eq!(sent, [3, 7, 0, 100, 4, 7, 0, 101, 102]);
    assert_eq!([0, 1, 2, 3, 4, 5].map(|at| kept[at].get()), [2, 9, 1, 2, 7, 1]);
    assert_eq!(part(&kept[..6], &NO_LISTS, &mut out[..23], |_| true), None);
    let two = [2, 9, 1, 2, 7, 1, 2, 7, 1].map(Cell::new);
    assert_eq!(part(&two, &NO_LISTS, &mut out[..23], |sector| sector as u32 == 7), None);
    assert_eq!(two.map(|word| word.get()), [2, 9, 1, 2, 7, 1, 2, 7, 1], "nothing moved");
    assert_eq!(part(&kept[..6], &NO_LISTS, &mut out, |_| true), Some((0, 24)));
    assert_eq!(part(&kept[..0], &NO_LISTS, &mut out, |_| true), Some((0, 0)));
}

/// Transfers that are over go before the rest of their sector, which stays in its order.
#[test]
fn transfers_that_are_over_go_first() {
    let kept =
        [3, 7, 0, 100, 3, 7, 0, OVER[0], 3, 8, 0, OVER[1], 3, 7, 0, OVER[1], 3, 7, 0, 101].map(Cell::new);
    let mut out = [0u8; 64];
    let goes = |own: &[Cell<u32>]| own[1].get() == 7 && OVER.contains(&own[3].get());
    assert_eq!(split(&kept, &NO_LISTS, &mut out, goes), Some((12, 32)));
    let sent = out[..32].chunks_exact(4).map(|word| u32::from_le_bytes(word.try_into().expect("4")));
    assert!(sent.eq([3, 7, 0, OVER[0], 3, 7, 0, OVER[1]]));
    let left = kept[..12].iter().map(Cell::get);
    assert!(left.eq([3, 7, 0, 100, 3, 8, 0, OVER[1], 3, 7, 0, 101]));
}

/// While events are handed over, and in a record's step, no other piece is written into the room they are read from.
#[test]
fn the_room_is_not_free_while_somebody_reads_in_it() {
    assert!(is_room_free());
    while_telling(|| {
        assert!(!is_room_free());
        while_telling(|| assert!(!is_room_free()));
        assert!(!is_room_free(), "the outer one goes on");
    });
    assert!(is_room_free());
    local::records(true);
    let is_free = is_room_free();
    while_telling(|| ());
    let is_free_after = is_room_free();
    local::records(false);
    assert!(!is_free && !is_free_after, "a record's step");
    assert!(is_room_free());
}

/// What is left of a sector that was handed over is found, whatever stands before it; what came from no sector is not meant.
#[test]
fn what_is_left_of_a_sector_is_found() {
    let kept = [2, 0, 0, 3, 9, 0, 100, 2, 7, 1, 2, 7, 0].map(Cell::new);
    assert_eq!(first_from(&kept, |_| true), Some(9));
    assert_eq!(first_from(&kept, |sector| sector != 9), Some(1 << 32 | 7));
    assert_eq!(first_from(&kept, |sector| sector == 7), Some(7));
    assert_eq!(first_from(&kept, |sector| sector == 8), None);
    assert_eq!(first_from(&kept[..3], |_| true), None);
    assert_eq!(first_from(&kept[..0], |_| true), None);
}

/// One signal to many scripts is written once, with the scripts behind it in their order; another sector, keyword or value,
/// or another event in between, begins anew; what is read is what each script was to hear.
#[test]
fn a_signal_to_many_is_written_once() {
    let long = [0x54, 4, u32::from_le_bytes(*b"help"), 0, 0, 10, 5, 6];
    let events: [(u64, u32, &[u32], &[u64]); 7] = [
        (7, 0x580, &long, &[100, 101, 100, 102]),
        (7, 0x580, &[0; 4], &[100]),
        (7, 0x580, &long, &[101]),
        (8, 0x580, &long, &[101, 103]),
        (8, 0x4ac, &long, &[103]),
        (8, 0x4ac, &long[..7], &[103]),
        (8, 0x4ac, &[0; 4], &[1 << 40, 104]),
    ];
    let kept = [const { Cell::new(0) }; 200];
    let (mut last, mut used, mut alone) = (usize::MAX, 0, 0);
    for (sector, keyword, values, scripts) in events {
        for &script in scripts {
            let mut own = vec![0, sector as u32, 0, keyword, 77, values.len() as u32];
            own.extend(values);
            own.extend([script as u32, (script >> 32) as u32, 1, 9, 0]);
            own[0] = own.len() as u32 - 1;
            kept[used..].iter().zip(&own).for_each(|(to, &word)| to.set(word));
            (last, used) = join(&kept, last, used, own.len());
            alone += own.len();
        }
    }
    assert!(used < alone, "{used} {alone}");
    let mut out = [0u8; 800];
    assert_eq!(part(&kept[..used], &NO_LISTS, &mut out, |_| true), Some((0, used * 4)));
    let mut from = Reader(&out[..used * 4]);
    for (_, keyword, values, scripts) in events {
        let words = from.word().expect("an event") as usize;
        let mut event = from.bytes(words * 4).and_then(Event::read).expect("whole");
        assert_eq!((event.keyword, event.since), (keyword, 77));
        assert!(event.values.chunks_exact(4).eq(values.iter().map(|word| word.to_le_bytes())));
        for &script in scripts {
            assert_eq!([event.hearers.long(), event.hearers.word().map(u64::from)], [Some(script), Some(1)]);
            assert_eq!(event.hearers.long(), Some(9));
        }
        assert!(event.hearers.0.is_empty());
    }
    assert!(from.0.is_empty());
}

/// The words of one event for one script, as `write` leaves them.
fn one(sector: u32, value: u32, script: u32) -> [u32; 12] {
    [11, sector, 0, 0x580, 77, 1, value, script, 0, 1, 9, 0]
}

/// The events kept with their lists, as `keep` keeps them.
struct Store<const N: usize> {
    /// The events.
    kept: Vec<Cell<u32>>,
    /// The lists.
    lists: Lists<N>,
    /// Where the last event begins, and the words in use.
    at: (usize, usize),
}

impl<const N: usize> Store<N> {
    /// Nothing kept.
    fn new() -> Self {
        Self { kept: (0..4000).map(|_| Cell::new(0)).collect(), lists: Lists::new(), at: (usize::MAX, 0) }
    }

    /// `scripts` are to hear the event `value` from `sector`.
    fn keep(&mut self, sector: u32, value: u32, scripts: &[u32]) {
        for &script in scripts {
            let own = one(sector, value, script);
            self.kept[self.at.1..].iter().zip(own).for_each(|(to, word)| to.set(word));
            self.at = add(&self.kept, &self.lists, self.at.0, self.at.1, own.len());
        }
    }

    /// What goes with a carry of `sector`: event and script, in their order.
    fn take(&mut self, sector: u64) -> Vec<(u32, u32)> {
        let used = settle(&self.kept, &self.lists, self.at.0, self.at.1);
        let mut out = vec![0u8; 40000];
        let gone = part(&self.kept[..used], &self.lists, &mut out, |of| of == sector);
        let (left, bytes) = gone.expect("room");
        self.at = (usize::MAX, left);
        let (mut from, mut heard) = (Reader(&out[..bytes]), vec![]);
        while let Some(words) = from.word() {
            let mut event = from.bytes(words as usize * 4).and_then(Event::read).expect("whole");
            let value = u32::from_le_bytes(event.values.try_into().expect("one"));
            while let Some(script) = event.hearers.long() {
                assert_eq!([event.hearers.word().map(u64::from), event.hearers.long()], [Some(1), Some(9)]);
                heard.push((value, script as u32));
            }
        }
        heard
    }
}

/// Event and script, for every script of every event.
fn all(events: &[(u32, &[u32])]) -> Vec<(u32, u32)> {
    events.iter().flat_map(|&(value, scripts)| scripts.iter().map(move |&script| (value, script))).collect()
}

/// Many signals to the same scripts take the list once; a carry sends every event with its scripts, in their order, and
/// what stays goes with a later one.
#[test]
fn the_same_scripts_are_listed_once() {
    let many: Vec<u32> = (100..164).collect();
    let mut store = Store::<700>::new();
    for value in 0..50 {
        store.keep(7 + value % 2, value, &many);
    }
    store.keep(7, 50, &[100]);
    store.keep(7, 51, &many[1..]);
    store.keep(8, 52, &many);
    // 51 events of 8 words, one of 12 and one that is not complete
    assert_eq!(store.lists.counts(), [2, 321 + 316]);
    assert!(store.at.1 < 800, "{}", store.at.1);
    let of = |odd: u32| (0..50).filter(move |value| value % 2 == odd).map(|value| (value, &many[..]));
    let first: Vec<_> = of(0).chain([(50, &[100][..]), (51, &many[1..])]).collect();
    assert_eq!(store.take(7), all(&first));
    let second: Vec<_> = of(1).chain([(52, &many[..])]).collect();
    assert_eq!(store.take(8), all(&second));
    assert_eq!(store.at.1, 0);
    assert_eq!(store.lists.counts(), [2, 637]);
}

/// Without room for another list an event keeps its scripts behind it; lists nobody names go, and those that move are
/// found where they are.
#[test]
fn lists_nobody_names_make_room() {
    let lists: [Vec<u32>; 4] = [100, 200, 300, 400].map(|from| (from..from + 10).collect());
    let mut store = Store::<160>::new();
    for (value, list) in lists.iter().enumerate() {
        store.keep(7 + value as u32 % 3, value as u32, list);
    }
    store.keep(8, 4, &lists[1]);
    assert_eq!(store.lists.counts(), [3, 153], "the fourth has no room");
    assert!(store.lists.is_half_full());
    assert_eq!(store.take(7), all(&[(0, &lists[0]), (3, &lists[3])]));
    tidy(&store.kept[..store.at.1], &store.lists);
    store.keep(7, 5, &lists[3]);
    store.keep(7, 6, &lists[2]);
    store.keep(7, 7, &[1]);
    assert_eq!(store.lists.counts(), [4, 153], "there is room again, and the third is still known");
    assert_eq!(store.take(8), all(&[(1, &lists[1]), (4, &lists[1])]));
    assert_eq!(store.take(9), all(&[(2, &lists[2])]));
    assert_eq!(store.take(7), all(&[(5, &lists[3]), (6, &lists[2]), (7, &[1])]));
    tidy(&store.kept[..store.at.1], &store.lists);
    assert!(!store.lists.is_half_full() && store.lists.at(0).is_empty());
}

/// Words that are no event are none.
#[test]
fn half_an_event_is_none() {
    for wrong in [&[][..], &[7, 0, 0x580, 9], &[7, 0, 0x580, 9, 2, 0], &[7, 0, 0x580, 9, 1, 0, 100, 0, 1, 9]]
    {
        let bytes: Vec<u8> = wrong.iter().flat_map(|word: &u32| word.to_le_bytes()).collect();
        assert!(Event::read(&bytes).is_none(), "{wrong:x?}");
    }
}

/// THE FAULT, by reading, on the line of 25 December: what a record handed over went to X4's handler past the watch. Its
/// conditions passed for a script at work, and were told of a far sector what each PC had.
#[test]
fn whoever_hands_an_event_over_has_its_looks_watched() {
    let source = include_str!("events.rs");
    let handed = source.matches("hand_to_cue(").count();
    assert_eq!(handed, 1);
    assert_eq!(
        source.matches("looks::watch(script.value(), || script_rng_hooks::hand_to_cue(script))").count(),
        handed
    );
}

/// How near a player is to a thing in a sector with an owner is the owner's to tell, whatever X4 was at when it raised it.
#[test]
fn nearness_is_the_owners_to_tell() {
    use super::Decides::{Elsewhere, Everyone, Here};
    for who in [Here, Elsewhere] {
        for keyword in [0x4ed, 0x5d2, 0x4da, 0x4db] {
            assert!(is_told(keyword, true, who), "in a record's step, too, no script hears of it at once");
            assert!(!is_told(keyword, false, who), "by the rule `far` every PC counts all players' views");
        }
        assert!(!is_told(0x4af, true, who), "that a thing came into a space every PC raises alike");
    }
    assert!(!is_told(0x4ed, true, Everyone));
}

/// THE FAULT, by what test-goon-0503 did at step 7,581: the look at a mined rock was put off like any other look into an owned
/// sector, and when the conditions were checked again X4 had taken the rock away on one of the two PCs.
#[test]
fn the_look_at_what_ended_does_not_wait() {
    // The sector and the rock, or what died and who killed it.
    let hears = |keyword: u32, values: [u64; 2]| {
        let script = stays(&[0; (FIRST + VALUES * VALUE).div_ceil(8)]);
        script.offset(script_event_handler::EVENT_ID).store_plain(keyword);
        for (i, held) in values.into_iter().enumerate() {
            script.offset(FIRST + i * VALUE).store_plain(value::TYPE_COMPONENT);
            script.offset(FIRST + i * VALUE + 8).store_plain(held);
        }
        script
    };
    let killed = script_event_record::proposed::DESTROYED;
    assert_eq!(is_its_end(hears(0x52d, [4, 5]), 5), Some(true), "the rock whose end it hears of");
    assert_eq!(is_its_end(hears(killed, [5, 4]), 5), Some(false), "the ship that dies");
    for (keyword, values) in [(0x52d, [5, 4]), (killed, [4, 5]), (0x4ed, [5, 5])] {
        assert_eq!(is_its_end(hears(keyword, values), 5), None, "another thing waits as before");
    }
    let looks = include_str!("looks.rs");
    let [rock, touched] =
        ["events::looks_at_what_ended(", "truths::looked_into(sector)"].map(|own| looks.find(own));
    assert!(rock.is_some() && rock < touched, "asked before the check is put off");
}

//! A script value of X4 in a form every PC can read, and made anew from it. A number goes as it is, an object by its
//! portable key, a ware, a faction, a macro, an assignment, a purpose, a post or a role of the crew by the hash of its name, a
//! text by its letters, a tag by those of its name (`tags`), a list by its values.
//! A cue of a mission goes by its number: missions run on every PC, so all know it by the same one, and it has no key. (MEASURED, s73-busy: 6,186 of 7,217 people had lost the cue that leads them, `$StateMachine`, in the save
//! of a Resync.) What is none of these (a table, a group, a script, the number of an order or a trade) goes as
//! "nothing", the same on every PC.
//! A table a mission script lent a ship has a name every PC knows (`lent`), and goes by that.
//! In an event (`for_event`) any other table goes with what is in it, and a deal, a building task, an operation or an order by
//! its number, when every PC has it by the same one or knows the deal by a name (`trade`). A ship that boards another one far
//! away tells the mission script Boarding.Launch_Pod_Helper which operation it is and, in a table, who sends how many marines.
//! An empty table is an empty one there too: a script may ask what is in it, and finds nothing (an order to repair has one,
//! MEASURED, all 45 of the busy save).
//! X4 writes nothing into a table with ONE holder (0xccb200: that is one nobody keeps), and says so only by its answer. So a
//! table is held once more while it is filled. Before that every table with something in it came EMPTY to those who were told:
//! found in near90-first, where a save was asked for with one.
//! AN ASSIGNMENT WAS "NOTHING" ON EVERY PC, the owner's too, for a ship's orders are made anew on all of them. A patrol's order
//! has a list of the four kinds of wings it may send out to defend something. MEASURED in the two saves of near18-long, 18,532
//! steps: 44 of 844 such lists were four nothings, those of the same 44 ships on both PCs, and none in the save the game began
//! with. By X4's script such a leader leaves out every wing of those kinds, for good. No look at the two PCs could show it.
//! WHAT A SHIP IS FOR WAS "NOTHING", TOO: a patrol that hunts for some kinds of ships alone has a list of these. MEASURED in the two
//! saves of near19-save: 4 of 6 such words on one PC and 2 of 6 on the other, none of 12 when the game began. READING: X4 leaves
//! out every ship that is for something not in the list, so such a patrol finds nobody any more.
//! WHO GETS WHICH POST WAS "NOTHING", TOO, for every PC's scripts, and no player could make anybody a captain in an owned sector
//! (`hired`). A post and a role of the crew are addresses in X4's tables, laid out like that of the assignments (READING, X4's
//! load 0xcce9a0), and go by their name wherever a value is sent. Somebody aboard who has no body is the seed of face and name,
//! eight bytes that X4 looks for in the list of the ship's people (READING, 0xcd3f10 and 0x45c400): the same number on every PC.
//! It goes in an event alone (`for_event`). Elsewhere it stays "nothing", so what the PCs compare has it as before.
//! `sown_vn_made`: macros, assignments, purposes, posts and roles found here by their name, above 0 says that this stands;
//! `sown_vn_lost`: names this PC does not know, which must be none.
//! ONE CUE IN EIGHT WAS "NOTHING" FOR THE OTHERS. A cue's number is a runtime ID, as a ship's; whether it is this PC's own was
//! asked as if it were an order's, which has another layout: every eighth ID looks like an order of one PC's own. MEASURED in
//! the two saves of near19-save, 20,181 steps: 218 of 7,123 people on one PC and 426 on the other had no `$StateMachine`, and
//! none in the save the game began with; and the manager of a player's station had lost the mission his notes name, on one PC
//! alone. `sown_vn_cues`: cues taken from a record that were "nothing" before; above 0 says that this stands.
//! THE ORDERS IN A LIST: a ship that starts or flees calls its wing out of the dock by the orders it gave to them, a list of
//! their numbers. MEASURED, the same two saves: 18 of 19 such numbers were "nothing" on one PC, 1 of 19 on the other. In a list
//! an order that all PCs know by one number goes by it, and one that only its owner knows stays "nothing", the same on every PC
//! (READING: it gets its shared number in the same hand-over, but maybe behind this list). `sown_vn_orders`: orders in lists that
//! were taken from a record, above 0 says that this stands. What the PCs compare has them as nothing, as before.
//! The values are read as X4 reads them, without a guard: X4 wrote them the moment before.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{
    blackboard, control_position_names, faction, faction_table, faction_tree_node, memory, purpose_table,
    std_string, value, value_list, value_text, value_vector, ware, ware_db, ware_tree_node, zone,
};
use x4::facts::Function;
use x4::{Address, Cell, Row, image, lockstep, registry, require};

use super::events::count as tally;
use super::wanted::x4s;
use super::wing_notes::{WRITE, WriteFn};
use super::{doings, gives, leaders, lent, numbers, questions, reached, shared_tables, stores, tags, trade};
use crate::determinism::creation::runtime_ids::routes_resolve;

/// Bytes of a value: its type, then what it holds.
pub(super) const VALUE: usize = 16;
/// Letters of a text that is sent, at most.
const TEXT_MAX: usize = 1024;
/// Values of a list that is sent, at most.
const LIST_MAX: usize = 256;
/// Lists within lists, at most.
const DEPTH: usize = 4;
/// Steps down a table's tree, at most.
const TREE: usize = 64;
/// X4 lays its values out on this boundary.
pub(super) const ALIGNMENT: u32 = 0x10;
/// The four numbers in a counted position.
const PLACE: usize = 0x20;
/// The type of a place where wares are dug, by its runtime ID (X4 looks it up as any object: 0xcebd20). A miner whose order
/// lost it at a hand-over stopped digging at once.
const RESOURCE_AREA: u32 = 0xf;
/// The type of "nothing".
pub(super) const NOTHING: u32 = 0;
/// The type of a long whole number; the handle of a picture is one.
const WHOLE: u32 = 3;
/// The type of a deal by its number.
pub(super) const DEAL: u32 = 0xb;
/// The type of an operation, such as a boarding, by its number (X4 looks it up where its deals are: 0xc15190).
pub(super) const OPERATION: u32 = 0xd;
/// The type of an order by its number.
const ORDER: u32 = 0x10;
/// The type of somebody aboard who has no body: the seed of face and name, as in the list of the ship's people.
pub(super) const PERSON: u32 = 0x14;
/// The type of a role of the crew, such as service, by its place in X4's table of them,
pub(super) const ROLE: u32 = 0x4c;
/// and of a post, such as the pilot's.
pub(super) const POST: u32 = 0x4d;
/// The type of a tag, by this PC's number of its name (`tags`).
pub(super) const TAG: u32 = 0x53;

/// Places of tables X4 has written here for us,
static PLACES: AtomicU64 = AtomicU64::new(0);
/// and those it refused, which must be none: who hears of the table does not find them.
static SHUT: AtomicU64 = AtomicU64::new(0);
/// What goes by its name (`Form::Named`) and was found here by the one that was told,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// and those there are none of here, which must be none.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// Cues with a number that would be one PC's own if it were an order's. See the file's head.
static CUES: AtomicU64 = AtomicU64::new(0);
/// Orders in lists, by their numbers. See the file's head.
static ORDERS: AtomicU64 = AtomicU64::new(0);

/// How a type of value is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// Nothing.
    Nothing,
    /// The eight bytes as they are, or the four that count (`is_half`).
    Plain,
    /// The portable key of a runtime ID.
    Object,
    /// The runtime ID of a cue.
    Cue,
    /// The hash of the name of a ware or a faction.
    Entry,
    /// The hash of the name of a macro, an assignment, a purpose, a post or a role.
    Named,
    /// The letters.
    Text,
    /// The letters of the name of a tag.
    Tag,
    /// The values.
    List,
    /// The four numbers of a place.
    Position,
    /// Not at all, but for a table with a name, and in an event for some more (`Writer::nested`).
    Refused,
}

/// How type `kind` is sent.
pub(super) fn form(kind: u32) -> Form {
    match kind {
        NOTHING => Form::Nothing,
        value::TYPE_COMPONENT | RESOURCE_AREA => Form::Object,
        value::SCRIPT_VALUE_TYPE_CUE => Form::Cue,
        value::SCRIPT_VALUE_TYPE_WARE | value::proposed::TYPE_FACTION => Form::Entry,
        value::SCRIPT_VALUE_TYPE_MACRO
        | value::proposed::TYPE_ASSIGNMENT
        | value::proposed::TYPE_PURPOSE
        | ROLE
        | POST => Form::Named,
        value::proposed::TYPE_TEXT | value::proposed::TYPE_TEXT_OTHER => Form::Text,
        value::proposed::TYPE_LIST => Form::List,
        value::proposed::SCRIPT_VALUE_TAG_POSITION => Form::Position,
        // numbers, times, money; then X4's fixed words (a class, a reason, a colour of a button), which are numbers too
        1..=value::proposed::SCRIPT_VALUE_TAG_NUMERIC_MAX | 0x15..=0x46 => Form::Plain,
        TAG => Form::Tag,
        _ => Form::Refused,
    }
}

/// Of a value of this type X4 writes and reads the lower four bytes alone, its load too (0xcce9a0, 0x325610): a whole number,
/// a short fraction, a fixed word. What stands behind them was in the memory before, another thing on every PC.
pub(super) const fn is_half(kind: u32) -> bool {
    matches!(kind, 1 | 4..=6 | 0x15..=0x46 | TAG)
}

/// An empty table goes by this name, which no ship has.
const EMPTY: u64 = u64::MAX;
/// A table that goes with what is in it: how many places follow, then each key and what stands there.
const CONTENT: u64 = u64::MAX - 1;

/// The name the table at `own` goes by: that of the ship it was lent to, or that of an empty one; None: it is not sent.
fn table_name(own: Address) -> Option<u64> {
    lent::name_of(own).or_else(|| (!own.is_null() && gives::is_empty(own)).then_some(EMPTY))
}

/// The value at `at` is a table that goes by a name: one a ship was lent, or an empty one.
pub(super) fn is_named_table(at: Address) -> bool {
    let own = Address::new(at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>() as usize);
    at.load_plain::<u32>() == value::proposed::TYPE_TABLE && table_name(own).is_some()
}

/// A value of this type is the number of something in X4's one table of deals, tasks, operations and orders.
fn is_numbered(kind: u32) -> bool {
    matches!(kind, DEAL | value::proposed::TYPE_BUILD_TASK | OPERATION | ORDER)
}

/// What every PC knows the `kind` with this PC's number `number` by; None: only this PC has it.
fn number_name(kind: u32, number: u64) -> Option<u64> {
    let known =
        if kind == DEAL { trade::name(number) } else { Some(number).filter(|&own| !numbers::is_own(own)) };
    known.filter(|_| number != 0)
}

/// See `number_name`: this PC's number, 0: it has none.
fn number_of(kind: u32, name: u64) -> u64 {
    if kind == DEAL { trade::heard_of(name).unwrap_or(0) } else { name }
}

/// The hash of the name of what stands at `own`, a value of the type `kind` that goes by it (`Form::Named`); None: it has none.
pub(super) fn given_name(kind: u32, own: Address) -> Option<u64> {
    let name = match kind {
        value::SCRIPT_VALUE_TYPE_MACRO => return stores::name_of(own),
        value::proposed::TYPE_PURPOSE if own.is_null() => 0,
        value::proposed::TYPE_PURPOSE => {
            let node = Address::new(own.value() - purpose_table::proposed::NODE_VALUE as usize);
            node.offset(faction_tree_node::proposed::KEY).load_plain::<u64>()
        }
        _ => leaders::name_of(own), // a post and a role stand in the nodes of their tables as an assignment does
    };
    Some(name).filter(|&name| name != 0)
}

/// What ships are for: the one whose name has this hash.
pub(super) fn purpose_named(name: u64) -> Option<Address> {
    let all = &purpose_table::proposed::global::INSTANCE;
    let all = Some(all).filter(|all| image::mapped(all.rva)).map(image::load_global);
    let anchor = all.filter(|all| !all.is_null())?.offset(purpose_table::proposed::TREE_ANCHOR as usize);
    entry(anchor, name).map(|node| node.offset(purpose_table::proposed::NODE_VALUE as usize))
}

/// A value of this type can be sent.
pub(super) fn is_sent(kind: u32) -> bool {
    form(kind) != Form::Refused
}

/// A value of this type is held by a count of those who hold it.
pub(super) fn is_counted(kind: u32) -> bool {
    (value::proposed::TYPE_TEXT..=value::proposed::SCRIPT_VALUE_TYPE_SCRIPT_CONTEXT).contains(&kind)
}

/// Words written one after the other. Those past the room are only counted.
pub(super) struct Writer<'a> {
    /// The room.
    room: &'a [Cell<u32>],
    /// Words written.
    count: usize,
    /// The portable key of a runtime ID.
    key: fn(u64) -> Option<u64>,
    /// A value of this type could not be sent.
    refused: fn(u32),
    /// It is for an event: tables without a name go with what is in them, things by their number, people aboard by their seed.
    is_event: bool,
    /// It is for a number the PCs compare: how far something has come is left out.
    is_compared: bool,
    /// It is for what players of other PCs see: an order goes with the state it has.
    is_shown: bool,
    /// The object with this runtime ID and this key goes as nothing.
    is_gone: fn(u64, u64) -> bool,
}

/// One number for what a writer wrote; 0 for nothing.
pub(super) fn sum(words: &[Cell<u32>]) -> u64 {
    words
        .iter()
        .fold(lockstep::mix(words.len() as u64), |sum, word| lockstep::mix(sum ^ u64::from(word.get())))
}

impl<'a> Writer<'a> {
    /// A writer at the start of `room`.
    pub(super) fn new(room: &'a [Cell<u32>], key: fn(u64) -> Option<u64>, refused: fn(u32)) -> Self {
        let is_gone = |_, _| false;
        Self { room, count: 0, key, refused, is_event: false, is_compared: false, is_shown: false, is_gone }
    }

    /// See `is_event`.
    pub(super) fn for_event(self) -> Self {
        Self { is_event: true, ..self }
    }

    /// See `is_compared`.
    pub(super) fn for_comparing(self) -> Self {
        Self { is_compared: true, ..self }
    }

    /// See `is_compared`.
    pub(super) fn is_compared(&self) -> bool {
        self.is_compared
    }

    /// See `is_shown`.
    pub(super) fn for_showing(self) -> Self {
        Self { is_shown: true, ..self }
    }

    /// See `is_shown`.
    pub(super) fn is_shown(&self) -> bool {
        self.is_shown
    }

    /// What is `gone` by its runtime ID and its key goes as nothing.
    pub(super) fn without(self, gone: fn(u64, u64) -> bool) -> Self {
        Self { is_gone: gone, ..self }
    }

    /// From here on what is gone goes by its key, too.
    pub(super) fn with_all(&mut self) {
        self.is_gone = |_, _| false;
    }

    /// What gives an object its portable key; None: it goes as nothing.
    pub(super) fn namer(&self) -> impl Fn(u64) -> Option<u64> + Copy + use<> {
        let (key, is_gone) = (self.key, self.is_gone);
        move |runtime| key(runtime).filter(|&name| !is_gone(runtime, name))
    }

    /// One word.
    pub(super) fn word(&mut self, word: u32) {
        if let Some(to) = self.room.get(self.count) {
            to.set(word);
        }
        self.count += 1;
    }

    /// Two words.
    pub(super) fn long(&mut self, long: u64) {
        self.word(long as u32);
        self.word((long >> 32) as u32);
    }

    /// The words written; None when they had no room.
    pub(super) fn end(&self) -> Option<usize> {
        (self.count <= self.room.len()).then_some(self.count)
    }

    /// The words written, those without room too.
    pub(super) fn count(&self) -> usize {
        self.count
    }

    /// One number for what was written; for more than there is room for how many words it is.
    pub(super) fn sum(&self) -> u64 {
        self.end().map_or(self.count as u64, |words| sum(&self.room[..words]))
    }

    /// The portable key of the object with this runtime ID; None: only this PC has it.
    pub(super) fn key(&self, runtime: u64) -> Option<u64> {
        (self.key)(runtime)
    }

    /// The value at `at`.
    pub(super) fn value(&mut self, at: Address) {
        self.nested(at, 0);
    }

    /// The value at `at` as in an event: the number of a boarding goes, too, when every PC has it by the same one.
    pub(super) fn numbered(&mut self, at: Address) {
        let before = core::mem::replace(&mut self.is_event, true);
        self.value(at);
        self.is_event = before;
    }

    /// The value at `at`, `depth` lists deep.
    fn nested(&mut self, at: Address, depth: usize) {
        let kind = at.load_plain::<u32>();
        let held = at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
        let object = Address::new(held as usize);
        let sent = match form(kind) {
            Form::Nothing => {
                self.word(NOTHING);
                true
            }
            Form::Plain => {
                self.word(kind);
                self.long(match kind {
                    WHOLE => questions::handle_told(held),
                    half if is_half(half) => held & u64::from(u32::MAX),
                    _ => held,
                });
                true
            }
            Form::Object if kind == value::TYPE_COMPONENT => self.short(kind, self.namer()(held)),
            Form::Object => self.short(kind, (self.key)(held)),
            Form::Cue => self.short(kind, Some(held).filter(|&cue| cue != 0 && !routes_resolve::is_own(cue))),
            Form::Entry => self.short(kind, name_hash(object)),
            Form::Named => self.short(kind, given_name(kind, object)),
            Form::Text => self.text(kind, letters(object, value_text::proposed::TEXT)),
            Form::Tag => self.text(kind, tags::name(held as u32)),
            Form::List => self.list(object, depth),
            Form::Position => self.position(object),
            Form::Refused if kind == value::proposed::TYPE_TABLE => {
                self.short(kind, table_name(object)) || self.is_event && self.table(object, depth)
            }
            Form::Refused if kind == PERSON => {
                self.is_event && self.short(kind, Some(held).filter(|&seed| seed != 0))
            }
            Form::Refused => {
                let in_list = kind == ORDER && depth != 0 && !self.is_compared;
                if in_list {
                    reached::reached(reached::Place::Orders);
                }
                (self.is_event || in_list) && is_numbered(kind) && self.short(kind, number_name(kind, held))
            }
        };
        if !sent {
            self.word(NOTHING);
            (self.refused)(kind);
        }
    }

    /// A type and a key; false, and nothing written, when there is none.
    fn short(&mut self, kind: u32, key: Option<u64>) -> bool {
        if let Some(key) = key {
            self.word(kind);
            self.long(key);
        }
        key.is_some()
    }

    /// A text; false, and nothing written, when there is none or it is too long.
    fn text(&mut self, kind: u32, text: Option<Letters>) -> bool {
        let Some(text) = text else {
            return false;
        };
        self.word(kind);
        self.letters(text.bytes());
        true
    }

    /// Letters: how many, then four to a word, and always a 0 behind the last one: X4 copies a text with its end.
    pub(super) fn letters(&mut self, letters: &[u8]) {
        self.word(letters.len() as u32);
        let (fours, rest) = letters.as_chunks::<4>();
        for four in fours {
            self.word(u32::from_le_bytes(*four));
        }
        self.word(rest.iter().rev().fold(0, |word, &byte| word << 8 | u32::from(byte)));
    }

    /// A place; false, and nothing written, when there is none.
    fn position(&mut self, place: Address) -> bool {
        if place.is_null() {
            return false;
        }
        self.word(value::proposed::SCRIPT_VALUE_TAG_POSITION);
        for own in place_in(place) {
            self.word(own);
        }
        true
    }

    /// A table with what is in it, a key that can not be sent as "nothing"; false, and nothing written, when there is none
    /// or it is too long or too deep.
    fn table(&mut self, own: Address, depth: usize) -> bool {
        if own.is_null() || depth >= DEPTH {
            return false;
        }
        let places = shared_tables::places(own);
        let count = places.clone().take(LIST_MAX + 1).count();
        if count > LIST_MAX {
            return false;
        }
        self.word(value::proposed::TYPE_TABLE);
        self.long(CONTENT);
        self.word(count as u32);
        for (key, held) in places {
            self.nested(key, depth + 1);
            self.nested(held, depth + 1);
        }
        true
    }

    /// A list; false, and nothing written, when there is none or it is too long or too deep.
    fn list(&mut self, list: Address, depth: usize) -> bool {
        if list.is_null() || depth >= DEPTH {
            return false;
        }
        let [first, last] = list.offset(value_list::proposed::VALUES).load_plain::<[usize; 2]>();
        let count = last.wrapping_sub(first) / VALUE;
        if count > LIST_MAX {
            return false;
        }
        self.word(value::proposed::TYPE_LIST);
        self.word(count as u32);
        for i in 0..count {
            self.nested(Address::new(first).offset(i * VALUE), depth + 1);
        }
        true
    }
}

/// The value number `at` in the list the value `own` holds; None: it holds none, or a shorter one.
pub(super) fn item_of(own: Address, at: usize) -> Option<Address> {
    let [kind, list] = own.load_plain::<[u64; 2]>();
    if kind as u32 != value::proposed::TYPE_LIST || list == 0 {
        return None;
    }
    let ends = Address::new(list as usize).offset(value_list::proposed::VALUES);
    let [first, last] = ends.load_plain::<[usize; 2]>();
    (at < last.wrapping_sub(first) / VALUE).then(|| Address::new(first).offset(at * VALUE))
}

/// The letters of a text of X4's.
pub(super) struct Letters {
    /// The letters, then what was there before.
    room: [u8; TEXT_MAX],
    /// How many.
    length: usize,
}

impl Letters {
    /// No letter.
    pub(super) const fn none() -> Self {
        Self { room: [0; TEXT_MAX], length: 0 }
    }

    /// The letters.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.room[..self.length]
    }
}

/// The letters of the std::string at `at` in `object`; None when there is none or it is too long.
pub(super) fn letters(object: Address, at: usize) -> Option<Letters> {
    let text = Some(object).filter(|object| !object.is_null())?.offset(at);
    let length = text.offset(std_string::SIZE).load_plain::<usize>();
    (length <= TEXT_MAX).then(|| first_letters(text, TEXT_MAX))
}

/// The letters of the std::string at `text`, `most` bytes of them at most, and none of them cut in two.
pub(super) fn first_letters(text: Address, most: usize) -> Letters {
    let whole = text.offset(std_string::SIZE).load_plain::<usize>();
    let capacity = text.offset(std_string::CAPACITY).load_plain::<usize>();
    let short = capacity <= std_string::proposed::INLINE_CAPACITY as usize;
    let first = if short { text } else { text.load_plain::<Address>() };
    let byte = |i: usize| first.offset(i).load_plain::<u8>();
    let mut length = whole.min(most).min(TEXT_MAX);
    // The bytes of a letter after its first one begin with the bits 10.
    while length > 0 && length < whole && byte(length) & 0xc0 == 0x80 {
        length -= 1;
    }
    let mut own = Letters { room: [0; TEXT_MAX], length };
    for (i, letter) in own.room[..length].iter_mut().enumerate() {
        *letter = byte(i);
    }
    own
}

/// A std::string as X4 lays it out, with these letters, which stay where they are; a 0 stands behind them.
pub(super) fn string(letters: &[u8]) -> [u64; 4] {
    let length = letters.len();
    let inline = std_string::proposed::INLINE_CAPACITY as usize;
    let mut text = [0u64; 4];
    if length <= inline {
        for (word, eight) in text.iter_mut().zip(letters.chunks(size_of::<u64>())) {
            *word = eight.iter().rev().fold(0, |word, &byte| word << 8 | u64::from(byte));
        }
    } else {
        text[0] = letters.as_ptr() as u64;
    }
    text[std_string::SIZE / size_of::<u64>()] = length as u64;
    text[std_string::CAPACITY / size_of::<u64>()] = length.max(inline) as u64;
    text
}

/// One value on its way to X4, aligned as X4 lays it out: nothing yet.
#[repr(C, align(16))]
pub(super) struct Fresh([u64; 2]);

impl Fresh {
    /// Nothing yet.
    pub(super) const fn new() -> Self {
        Self([0; 2])
    }

    /// What the value at `place` holds, to be read while that one stays: it is not counted.
    pub(super) fn like(place: Address) -> Self {
        Self(place.load_plain::<[u64; 2]>())
    }

    /// The game time `seconds`.
    pub(super) const fn time(seconds: f64) -> Self {
        Self([blackboard::proposed::VALUE_KIND_TIME as u64, seconds.to_bits()])
    }

    /// The whole number `number`.
    pub(super) const fn number(number: u32) -> Self {
        Self([1, number as u64])
    }

    /// The object with this runtime ID.
    pub(super) const fn object(runtime: u64) -> Self {
        Self([value::TYPE_COMPONENT as u64, runtime])
    }

    /// X4's property with the number `number`.
    pub(super) const fn property(number: u32) -> Self {
        Self([value::proposed::TYPE_PROPERTY as u64, number as u64])
    }

    /// Where it stands.
    pub(super) fn at(&mut self) -> Address {
        Address::new(self.0.as_mut_ptr() as usize)
    }
}

/// The four numbers in the counted position at `place`.
pub(super) fn place_in(place: Address) -> [u32; 4] {
    place.offset(PLACE).load_plain::<[u32; 4]>()
}

/// X4's hash of the name of a ware or a faction, the key in its tables.
pub(super) fn hash(name: &[u8]) -> u64 {
    name.iter().fold(0x811c_9dc5, |hash: u64, &letter| {
        hash.wrapping_mul(0x0100_0193) ^ i64::from(letter as i8) as u64
    })
}

/// See `hash`: of the name of the ware or faction `entry`.
pub(super) fn name_hash(entry: Address) -> Option<u64> {
    letters(entry, ware::ID).map(|name| hash(name.bytes()))
}

/// The entry with key `key` in the tree below `anchor`.
pub(super) fn entry(anchor: Address, key: u64) -> Option<Address> {
    let mut at = anchor.offset(faction_tree_node::proposed::LEFT).load_plain::<Address>();
    for _ in 0..TREE {
        if at.is_null() {
            return None;
        }
        let own = at.offset(faction_tree_node::proposed::KEY).load_plain::<u64>();
        if own == key {
            return Some(at);
        }
        let next =
            if own < key { faction_tree_node::proposed::RIGHT } else { faction_tree_node::proposed::LEFT };
        at = at.offset(next).load_plain::<Address>();
    }
    None
}

/// Words read one after the other.
pub(super) struct Reader<'a>(pub(super) &'a [u8]);

impl<'a> Reader<'a> {
    /// `count` bytes.
    pub(super) fn bytes(&mut self, count: usize) -> Option<&'a [u8]> {
        let (own, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(own)
    }

    /// One word.
    pub(super) fn word(&mut self) -> Option<u32> {
        let (own, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*own))
    }

    /// Letters, as `Writer::letters` writes them.
    pub(super) fn letters(&mut self) -> Option<&'a [u8]> {
        let length = self.word()? as usize;
        self.bytes((length / size_of::<u32>() + 1) * size_of::<u32>())?.get(..length)
    }

    /// Two words.
    pub(super) fn long(&mut self) -> Option<u64> {
        Some(u64::from(self.word()?) | u64::from(self.word()?) << 32)
    }
}

/// X4's SMem::Allocate: size, three it does not use here, alignment.
type AllocateFn = extern "C" fn(usize, usize, usize, usize, u32) -> Address;
/// A value lets go what it held and holds a new text: value, std::string.
type SetTextFn = extern "C" fn(Address, Address);
/// A value lets go what it held and holds a new counted position: value, four numbers.
type SetPositionFn = extern "C" fn(Address, *const Place);
/// A vector of values gets this many, the new ones empty.
pub(super) type ResizeFn = extern "C" fn(Address, usize);
/// A new list in this memory takes the values of this vector over.
type ListFn = extern "C" fn(Address, Address) -> Address;

/// The object is held once more, or once less.
type KeepFn = extern "C" fn(Address);

/// `value::proposed::function::SET_EMPTY_TABLE`: the value.
type SetTableFn = extern "C" fn(Address) -> Address;

/// A counted value lets go what it held: the value.
type ReleaseFn = extern "C" fn(Address);

/// What makes X4's values.
#[derive(Clone, Copy)]
pub(super) struct Maker {
    /// The runtime ID of a portable key, 0: none.
    pub(super) runtime: fn(u64) -> u64,
    /// The anchors of the ware table's and the faction table's tree.
    pub(super) tables: fn() -> [Address; 2],
    /// What goes by its name (`Form::Named`), by the type of its value and the hash of that name; 0: there is none.
    pub(super) named: fn(u32, u64) -> u64,
    /// The number of the tag with this name; None: there is no table of them.
    pub(super) tag: fn(&[u8]) -> Option<u32>,
    /// See `AllocateFn`.
    pub(super) allocate: AllocateFn,
    /// See `SetTextFn`.
    pub(super) set_text: SetTextFn,
    /// See `SetPositionFn`.
    pub(super) set_position: SetPositionFn,
    /// See `SetTableFn`.
    pub(super) set_table: SetTableFn,
    /// See `ResizeFn`.
    pub(super) resize: ResizeFn,
    /// See `ListFn`.
    pub(super) list: ListFn,
    /// See `WriteFn`.
    pub(super) write: WriteFn,
    /// See `ReleaseFn`.
    pub(super) release: ReleaseFn,
}

/// X4's functions that make a value.
const MAKING: [&Function; 7] = [
    &value::proposed::function::SET_TEXT,
    &value::proposed::function::SET_POSITION,
    &value::proposed::function::SET_EMPTY_TABLE,
    &value_vector::proposed::function::RESIZE,
    &value_list::proposed::function::CONSTRUCT,
    &memory::function::ALLOCATE,
    &control_position_names::proposed::function::NUMBER_OF,
];

/// They are those we know.
pub(super) fn prepared() -> bool {
    MAKING.into_iter().all(require::pin_ok)
}

/// The four numbers of a place, as X4 lays them out.
#[repr(C, align(16))]
pub(super) struct Place(pub(super) [u32; 4]);

/// The object the value at `at` names is kept from now on (`on`), or no longer: X4 counts who holds a zone it makes and
/// takes away by itself.
pub(super) fn keep(at: Address, on: bool) {
    let held = at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
    if at.load_plain::<u32>() != value::TYPE_COMPONENT || held == 0 {
        return;
    }
    if let Some(object) = registry::find(held).map(Address::of) {
        keep_zone(object, on);
    }
}

/// See `keep`: the object at `object`.
pub(super) fn keep_zone(object: Address, on: bool) {
    let slot = if on { zone::slot::HOLD } else { zone::slot::RELEASE };
    let class = object.load_plain::<Address>();
    if let Some(keep) = class.offset(slot.offset()).load_plain::<Address>().as_c_fn::<KeepFn>() {
        keep(object);
    }
}

impl Maker {
    /// X4's own functions; `runtime` finds an object.
    pub(super) fn of_x4(runtime: fn(u64) -> u64) -> Self {
        Self {
            runtime,
            tables: || {
                [
                    image::load_global(&ware_db::global::DATABASE).offset(ware_db::DATABASE_MAP),
                    image::load_global(&faction_table::global::INSTANCE)
                        .offset(faction_table::proposed::TREE_ANCHOR),
                ]
            },
            named: |kind, held| doings::here(doings::Told { kind, held }).unwrap_or(0),
            tag: tags::number,
            allocate: memory::function::ALLOCATE.as_c_fn(),
            set_text: value::proposed::function::SET_TEXT.as_c_fn(),
            set_position: value::proposed::function::SET_POSITION.as_c_fn(),
            set_table: value::proposed::function::SET_EMPTY_TABLE.as_c_fn(),
            resize: value_vector::proposed::function::RESIZE.as_c_fn(),
            list: value_list::proposed::function::CONSTRUCT.as_c_fn(),
            write: x4s(WRITE),
            release: value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn(),
        }
    }

    /// Make the next value of `from` in the empty value at `to`; what this PC does not have is "nothing". None when the
    /// words are no value.
    pub(super) fn value(&self, from: &mut Reader<'_>, to: Address) -> Option<()> {
        self.nested(from, to, 0)
    }

    /// See `value`, `depth` lists deep.
    fn nested(&self, from: &mut Reader<'_>, to: Address, depth: usize) -> Option<()> {
        let kind = from.word()?;
        let held = match form(kind) {
            Form::Nothing => return Some(()),
            Form::Plain if kind == WHOLE => questions::handle_here(from.long()?),
            Form::Plain => from.long()?,
            Form::Cue => {
                let cue = from.long()?;
                CUES.fetch_add(numbers::is_own(cue).into(), Relaxed);
                cue
            }
            Form::Object => (self.runtime)(from.long()?),
            Form::Entry => self.entry(kind, from.long()?).map_or(0, |entry| entry.value() as u64),
            Form::Named => {
                let own = (self.named)(kind, from.long()?);
                tally(if own == 0 { &NAMELESS } else { &NAMED });
                own
            }
            Form::Text => return self.text(kind, from, to),
            Form::Tag => {
                // Its number may be 0.
                if let Some(own) = (self.tag)(from.letters()?) {
                    to.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(own.into());
                    to.store_plain::<u32>(kind);
                }
                return Some(());
            }
            Form::Position => {
                let place = Place([from.word()?, from.word()?, from.word()?, from.word()?]);
                (self.set_position)(to, &place);
                return Some(());
            }
            Form::List if depth < DEPTH => self.list(from, depth)?.value() as u64,
            Form::Refused if kind == value::proposed::TYPE_TABLE => match from.long()? {
                EMPTY => {
                    (self.set_table)(to);
                    return Some(());
                }
                CONTENT if depth < DEPTH => return self.table(from, to, depth),
                CONTENT => return None,
                name => lent::hold(name),
            },
            Form::Refused if kind == PERSON => from.long()?,
            Form::Refused if is_numbered(kind) => {
                ORDERS.fetch_add((kind == ORDER && depth != 0).into(), Relaxed);
                number_of(kind, from.long()?)
            }
            Form::List | Form::Refused => return None,
        };
        if form(kind) != Form::Plain && held == 0 {
            return Some(());
        }
        to.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(held);
        to.store_plain::<u32>(kind);
        Some(())
    }

    /// The ware or faction with this hash.
    fn entry(&self, kind: u32, key: u64) -> Option<Address> {
        let [wares, factions] = (self.tables)();
        if kind == value::SCRIPT_VALUE_TYPE_WARE {
            return Some(entry(wares, key)?.offset(ware_tree_node::proposed::WARE).load_plain::<Address>());
        }
        Some(entry(factions, key)?.offset(faction_tree_node::proposed::FACTION))
    }

    /// The next text of `from`, in the value at `to`.
    fn text(&self, kind: u32, from: &mut Reader<'_>, to: Address) -> Option<()> {
        let text = string(from.letters()?);
        (self.set_text)(to, Address::new(text.as_ptr() as usize));
        if to.load_plain::<u32>() != NOTHING {
            to.store_plain::<u32>(kind);
        }
        Some(())
    }

    /// The next table of `from`, in the value at `to`. A key this PC does not have is no place.
    fn table(&self, from: &mut Reader<'_>, to: Address, depth: usize) -> Option<()> {
        let count = Some(from.word()? as usize).filter(|&count| count <= LIST_MAX)?;
        (self.set_table)(to);
        let own = Address::new(to.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>() as usize);
        let hold = |more: bool| {
            if !own.is_null() {
                let holders = own.load_plain::<u32>();
                own.store_plain::<u32>(if more { holders + 1 } else { holders - 1 });
            }
        };
        hold(true);
        let is_whole = self.places(from, to, count, depth);
        hold(false);
        is_whole
    }

    /// The next `count` places of `from`, in the table of the value at `to`, which X4 lets be written (`table`).
    fn places(&self, from: &mut Reader<'_>, to: Address, count: usize, depth: usize) -> Option<()> {
        for _ in 0..count {
            let (mut key, mut held) = (Fresh::new(), Fresh::new());
            let own = [key.at(), held.at()];
            let is_whole = own.into_iter().all(|at| self.nested(from, at, depth + 1).is_some());
            if is_whole && own[0].load_plain::<u32>() != NOTHING {
                let is_written = (self.write)(to, own[0], own[1]) & 0xff != 0;
                tally(if is_written { &PLACES } else { &SHUT });
            }
            own.into_iter().filter(|at| is_counted(at.load_plain::<u32>())).for_each(|at| (self.release)(at));
            is_whole.then_some(())?;
        }
        Some(())
    }

    /// The next list of `from`, counted once.
    fn list(&self, from: &mut Reader<'_>, depth: usize) -> Option<Address> {
        let count = Some(from.word()? as usize).filter(|&count| count <= LIST_MAX)?;
        self.list_of(count, |_, at| self.nested(from, at, depth + 1))
    }

    /// A list of `count` values, counted once: `put` makes each of them in the empty value it is given.
    fn list_of(&self, count: usize, mut put: impl FnMut(usize, Address) -> Option<()>) -> Option<Address> {
        let mut vector = [0u64; 3];
        let values = Address::new(vector.as_mut_ptr() as usize);
        (self.resize)(values, count);
        let first = values.load_plain::<Address>();
        for i in 0..count {
            put(i, first.offset(i * VALUE))?;
        }
        let list = (self.allocate)(value_list::proposed::SIZE as usize, 0, 0, 0, ALIGNMENT);
        (self.list)(list, values);
        list.store_plain::<u32>(1);
        Some(list)
    }

    /// The empty value at `to` holds the text `letters` from now on.
    pub(super) fn letters(&self, to: Address, letters: &CStr) {
        let text = string(letters.to_bytes()); // behind them stands a 0
        (self.set_text)(to, Address::new(text.as_ptr() as usize));
    }

    /// The empty value at `to` holds a list of the objects with the runtime IDs `all` from now on.
    pub(super) fn objects(&self, to: Address, all: &[u64]) {
        let list = self.list_of(all.len(), |i, at| {
            at.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(all[i]);
            at.store_plain::<u32>(value::TYPE_COMPONENT);
            Some(())
        });
        if let Some(list) = list {
            to.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(list.value() as u64);
            to.store_plain::<u32>(value::proposed::TYPE_LIST);
        }
    }

    /// The value at `at` lets go what it holds.
    pub(super) fn let_go(&self, at: Address) {
        if is_counted(at.load_plain::<u32>()) {
            (self.release)(at);
        }
    }
}

/// The part of the `PERF_UNLIKE` row: each this PC's own, the second and `sown_vn_lost` must be 0.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_tp_written", PLACES.load(Relaxed));
    row.u64("sown_tp_refused", SHUT.load(Relaxed));
    row.u64("sown_vn_made", NAMED.load(Relaxed));
    row.u64("sown_vn_lost", NAMELESS.load(Relaxed));
    row.u64("sown_vn_cues", CUES.load(Relaxed));
    row.u64("sown_vn_orders", ORDERS.load(Relaxed));
}

const _: () = assert!(ware::ID == faction::proposed::ID, "a ware's and a faction's name stand at one place");

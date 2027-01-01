//! Who a script puts at a post of a ship: the pilot, the gunnery officer, the engineer. A ship a yard builds for a player,
//! or from a plan alone, comes out empty, and the yard's script fills its posts; then it gives the ship its radar, without
//! which no script finds it, nor it anybody. In an owned sector that script runs on the owner's PC alone: only there had
//! the ship a pilot and a radar.
//!
//! So the owner tells it (`records`), and the script goes on as if nobody had been found. Whom X4 looks for (by race,
//! faction and skills) it finds in its table of characters, with the script's own dice; told is that character, by the
//! hash of its name, the post, and whose the person is. In the record's step every PC, the owner too, runs X4's whole
//! action with these. Face, name and skills come from the record's own random word, the same on every PC.
//!
//! X4's script asks a second time, for any race, when the first ask found nobody. That ask comes in the same step for the
//! same post and is not told.
//!
//! What X4's scripts name is told: a character by what is looked for, and the owner. A person that is there already, a
//! macro or a group of them is refused and counted: then nobody is put there. A name or skills of a script's own are left
//! out and counted.
//!
//! NOBODY CAME BY SUCH A RECORD IN ANY KIT UP TO 0595u (row 508). X4 marks a description with what it goes by, and here stood 0
//! for one that says only whom to look for. Its parser writes 5 then (READING, 0xd2b3f0, by 0xc75350 from the action's own
//! constructor 0xbec8a0); 0 stands there before it has read the line. So every pilot, gunnery officer and engineer a yard's
//! script asked for was refused, and it heard that nobody was found. MEASURED (a game of players, 0.29.9.2, three ships ordered
//! at one yard in an owned sector): about when they came out `sown_cr_refused` went from 0 to 6 and to 9 on the owner's PC,
//! `sown_cr_put` was 0 on both PCs to the end, and X4 asked the player for three captains. NOT SHOWN: that what the record does
//! holds to its end, for no game had done one.
//!
//! `sown_cr_refused`, goal 0: descriptions that go by something else, `sown_cr_refused_kind`: by what the last one went;
//! `sown_cr_no_owner`, goal 0: those whose owner could not be read. Until then both were one number. Each PC's own.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::control_post::proposed::VECTOR_INDEX;
use x4::data::control_post_entry::proposed as entry;
use x4::data::{faction_tree_node, r#macro, ship, thread_state, value};
use x4::{Address, Cell, Row, gate, image, tls};

use super::commands::Runs;
use super::events::count;
use super::gives::{ExecuteFn, key_at, nodes_of, seen};
use super::records::{self, Numbers};
use super::values::{self, Fresh, Maker};
use super::wanted::{as_its, who, x4s};
use super::wishes::Asks;
use super::{built, leave};

/// X4 makes a person as a script describes it: the description, where it goes, the frame, whose it is, dice. Where it
/// went.
pub(super) type PersonFn = extern "C" fn(Address, Address, usize, Address, Address) -> Address;
/// X4 looks a character up for a description: the description, the frame, dice. The character.
pub(super) type LookFn = extern "C" fn(Address, usize, Address) -> Address;
/// An object gets a radar: all radars, the object, how far it reaches.
pub(super) type RadarFn = extern "C" fn(Address, Address, f32);
/// One of a script's choices: the choices, two it does not read, dice. What stands there.
type ChoiceFn = extern "C" fn(Address, usize, usize, Address) -> Address;
/// What such a choice gives: the choice, the frame, an empty value, whether it is to be a number, of which type, dice.
type ChosenFn = extern "C" fn(Address, usize, Address, u8, u32, Address);

/// See `PersonFn`,
pub(super) const PERSON: u32 = 0xc7_7720;
/// `LookFn`,
pub(super) const LOOK: u32 = 0xc7_6e40;
/// `RadarFn`,
pub(super) const RADAR: u32 = 0x10b_2820;
/// `ChoiceFn`
const CHOICE: u32 = 0x47_6cf0;
/// and `ChosenFn`.
const CHOSEN: u32 = 0xc5_8da0;
/// X4's actions: `create_control_entity`
const PUTS: u32 = 0xbe_cad0;
/// and `create_ai_unit`.
const LOOKS: u32 = 0xc1_b070;
/// X4's table of characters
const CHARACTERS: u32 = 0x6cf_1800;
/// and that of posts.
const POSTS: u32 = 0x6cf_1610;

/// The table of characters: the end of its tree.
const TREE: usize = 0x10;
/// A node of it: how a person of this character is made.
const MAKES: usize = 0x100;
/// The table of posts: a vector of them.
const ALL_POSTS: usize = 0x88;

/// The action that puts somebody at a post: the description of the person,
const DESCRIBED: usize = 0x30;
/// the object
const OBJECT: usize = 0x190;
/// and the post.
const POST: usize = 0x1a0;
/// The type of a value that holds a post.
const TYPE_POST: u32 = 0x4d;
/// The other action: the object.
const SEES: usize = 0x28;
/// Words of either action, and more than X4 reads of them.
const WORDS: usize = 0x3c;

/// A description says what it goes by, as X4's parser has found it (0xd2b3f0): 1 somebody who is there, 2 a macro, 3 a group,
/// 4 the name of a character;
const BY_NAME: u32 = 4;
/// see there: a macro,
const BY_MACRO: u32 = 2;
/// the value that is it, and the letters of its name in what that holds, be it a text or a macro;
const NAMED: usize = 0x8;
/// See `NAMED`.
const LETTERS: usize = r#macro::NAME;
/// or, when its line names none of these, by what is looked for.
const BY_LOOKS: u32 = 5;
/// Whose the person is: the choices, and how many kinds there are.
const OWNERS: usize = 0xa0;
/// See `OWNERS`.
const OWNERS_KIND: usize = 0xe0;
/// What else it may say: a name, a skill for all, a page of names, a stock, a dress,
const MORE: [usize; 5] = [0x18, 0x30, 0x90, 0x108, 0x118];
/// and a vector of skills.
const SKILLS: usize = 0xf0;
/// A person: the first of the skills it has.
const HAS: usize = 0x3d4;
/// Those are three bytes. Nobody writes the one behind them. MEASURED: buyers-0497-own, unlike in it alone.
const ALL_SKILLS: u32 = u32::MAX >> 8;

/// What scripts ask for.
static ASKS: Asks = Asks::new();
/// The character and the owner of the person the record's action makes.
static NOW: Cell<Option<(Address, Address)>> = Cell::new(None);

/// X4 knows no such character: nobody comes to that post.
static NOBODY: AtomicU64 = AtomicU64::new(0);
/// A person that can not be told for what the description goes by: nobody comes to that post.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// What the last one of them went by.
static REFUSED_KIND: AtomicU64 = AtomicU64::new(0);
/// The script says whose the person is to be, and that is no faction: nobody comes to that post.
static NO_OWNER: AtomicU64 = AtomicU64::new(0);
/// Told without the name or the skills the script gave.
static PLAIN: AtomicU64 = AtomicU64::new(0);
/// People at a post on every PC, by a record or because all of them run the script: the same on every PC.
static PUT: AtomicU64 = AtomicU64::new(0);
/// Radars, likewise.
static RADARS: AtomicU64 = AtomicU64::new(0);
/// Those people, each with the skills and the dice after it, and the ships with a radar: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    SUM.store(0, Relaxed);
    NOW.set(None);
}

/// A script has a person made, for a post.
pub(super) extern "C" fn on_person(
    from: Address,
    to: Address,
    frame: usize,
    owner: Address,
    dice: Address,
) -> Address {
    let own = Address::new(from.value() - DESCRIBED);
    let is_x4s = match who() {
        Runs::Everyone => true,
        Runs::Elsewhere => false,
        // Only this PC has the ship: X4 does it, as it always did.
        Runs::Here => !tell(own, from, frame),
    };
    if is_x4s {
        let owner = NOW.get().map_or(owner, |(_, owner)| owner);
        x4s::<PersonFn>(PERSON)(from, to, frame, owner, dice);
        note(own, frame, to.load_plain::<Address>());
    } else {
        to.store_plain::<Address>(Address::NULL);
    }
    to
}

/// The action `own` of this PC's script puts the person described at `from` at a post. False: only this PC has the ship.
fn tell(own: Address, from: Address, frame: usize) -> bool {
    let ship = ship_of(own, frame);
    let post = seen(own.offset(POST), frame, |kind, held| post_at(kind, held).and_then(values::name_hash));
    let Some((ship, post)) = ship.zip(post) else {
        ASKS.ask(records::POST, None);
        return false;
    };
    let by = from.load_plain::<u32>();
    if !is_told_kind(by) {
        count(&REFUSED);
        REFUSED_KIND.store(by.into(), Relaxed);
        return true;
    }
    let Some(owner) = owner(from, frame) else {
        count(&NO_OWNER);
        return true;
    };
    let Some(character) = character_for(from, frame) else {
        count(&NOBODY); // X4 wrote it in its log
        return true;
    };
    if says_more(from) {
        count(&PLAIN);
    }
    ASKS.ask(records::POST, Some([ship, post, character, owner]));
    true
}

/// Whom a description that goes by `kind` means can be told: X4 finds a character for it.
pub(super) const fn is_told_kind(kind: u32) -> bool {
    matches!(kind, BY_NAME | BY_LOOKS)
}

/// The key of the ship the action `own` is about. None: only this PC has it.
fn ship_of(own: Address, frame: usize) -> Option<u64> {
    seen(own.offset(OBJECT), frame, |kind, held| {
        Some(held).filter(|_| kind == value::TYPE_COMPONENT).and_then(leave::key_of)
    })
}

/// The post in a value of type `kind` that holds `held`.
fn post_at(kind: u32, held: u64) -> Option<Address> {
    Some(Address::new(held as usize)).filter(|post| kind == TYPE_POST && !post.is_null())
}

/// The description at `from` says something that is not told.
pub(super) fn says_more(from: Address) -> bool {
    let [first, end] = from.offset(SKILLS).load_plain::<[u64; 2]>();
    first != end || MORE.into_iter().any(|at| from.offset(at).load_plain::<u32>() != 0)
}

/// Whose the person described at `from` is to be, by the hash of the faction's name, 0: the character's. None: it says
/// so, and it is no faction.
fn owner(from: Address, frame: usize) -> Option<u64> {
    if from.offset(OWNERS_KIND).load_plain::<u32>() == 0 {
        return Some(0);
    }
    let choice = x4s::<ChoiceFn>(CHOICE)(from.offset(OWNERS), 0, 0, Address::NULL);
    if choice.is_null() {
        return Some(0);
    }
    let mut own = Fresh::new();
    let to = own.at();
    let kind = value::proposed::TYPE_FACTION;
    x4s::<ChosenFn>(CHOSEN)(choice, frame, to, 0, kind, Address::NULL);
    let held = Address::new(to.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<usize>());
    // What X4 counts holders of is no faction; a script that names one here is an error, and X4 says so in its log.
    if to.load_plain::<u32>() == kind && !held.is_null() { values::name_hash(held) } else { None }
}

/// The hash of the name of the character X4 finds for the description at `from`.
fn character_for(from: Address, frame: usize) -> Option<u64> {
    let found = x4s::<LookFn>(LOOK)(from, frame, Address::NULL);
    (!found.is_null()).then(|| character_name(characters(), found)).flatten()
}

/// The end of X4's tree of characters.
fn characters() -> Address {
    image::address(CHARACTERS).load_plain::<Address>().offset(TREE)
}

/// The key in the tree `all` of the character that makes people as `makes` says.
pub(super) fn character_name(all: Address, makes: Address) -> Option<u64> {
    nodes_of(all)
        .find(|node| node.offset(MAKES).load_plain::<Address>() == makes)
        .map(|node| node.offset(faction_tree_node::proposed::KEY).load_plain::<u64>())
}

/// How a person of the character with this name is made.
fn character(name: u64) -> Option<Address> {
    let node = values::entry(characters(), name)?;
    Some(node.offset(MAKES).load_plain::<Address>()).filter(|makes| !makes.is_null())
}

/// How a person is made whose macro's name has the hash `name`: by the first character of X4's list that names it. One that names a
/// group is none, for who comes of it is drawn.
pub(super) fn of_macro(name: u64) -> Option<Address> {
    makes_of(characters(), name)
}

/// See `of_macro`: in the tree `all`.
pub(super) fn makes_of(all: Address, name: u64) -> Option<Address> {
    nodes_of(all)
        .map(|node| node.offset(MAKES).load_plain::<Address>())
        .find(|&makes| !makes.is_null() && macro_in(makes) == Some(name))
}

/// The hash of the name of the macro the character that makes people as `makes` says names.
fn macro_in(makes: Address) -> Option<u64> {
    let named = makes.offset(NAMED);
    let is_name = matches!(
        named.load_plain::<u32>(),
        value::SCRIPT_VALUE_TYPE_MACRO | value::proposed::TYPE_TEXT | value::proposed::TYPE_TEXT_OTHER
    );
    let held = named.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<Address>();
    let letters =
        (is_name && makes.load_plain::<u32>() == BY_MACRO).then(|| values::letters(held, LETTERS))??;
    Some(values::hash(letters.bytes()))
}

/// X4's table of posts.
pub(super) fn posts() -> Address {
    image::address(POSTS).load_plain::<Address>()
}

/// The post whose name has this hash.
fn post(name: u64) -> Option<Address> {
    let all = posts().offset(ALL_POSTS);
    let [first, end] = all.load_plain::<[usize; 2]>();
    (first..end)
        .step_by(size_of::<usize>())
        .map(|at| Address::new(at).load_plain::<Address>())
        .find(|&post| values::name_hash(post) == Some(name))
}

/// The faction whose name has this hash.
fn faction(name: u64) -> Option<Address> {
    let [_, factions] = (Maker::of_x4(leave::runtime_of).tables)();
    Some(values::entry(factions, name)?.offset(faction_tree_node::proposed::FACTION))
}

/// X4 looks a character up for a person it makes: for one of a record that is known already.
pub(super) extern "C" fn on_look(from: Address, frame: usize, dice: Address) -> Address {
    if gate::on_frame_thread()
        && let Some((character, _)) = NOW.get()
    {
        NOW.set(None);
        return character;
    }
    x4s::<LookFn>(LOOK)(from, frame, dice)
}

/// Every PC made `person` with the action `own`: note the ship, the person, the skills and the dice.
fn note(own: Address, frame: usize, person: Address) {
    if person.is_null() {
        return;
    }
    count(&PUT);
    let ship = ship_of(own, frame).unwrap_or(0);
    let block = tls::x4_block();
    let dice = if block.is_null() { 0 } else { block.offset(thread_state::RNG_STATE).load_plain::<u64>() };
    let skills = person.offset(HAS).load_plain::<u32>() & ALL_SKILLS;
    let sum = built::more(SUM.load(Relaxed), ship, key_at(person).unwrap_or(0) ^ u64::from(skills), dice);
    SUM.store(sum, Relaxed);
}

/// A script gives `object` a radar that reaches as far as `range`.
pub(super) extern "C" fn on_radar(radars: Address, object: Address, range: f32) {
    let key = key_at(object);
    match who() {
        Runs::Elsewhere => return,
        Runs::Here if key.is_some() => {
            return ASKS.ask(records::RADAR, key.map(|key| [key, 0, 0, 0]));
        }
        // All PCs do it, or only this one has the object, as with a laser tower.
        Runs::Here => {}
        Runs::Everyone => {
            count(&RADARS);
            let sum = built::more(SUM.load(Relaxed), key.unwrap_or(0), u64::from(range.to_bits()), 0);
            SUM.store(sum, Relaxed);
        }
    }
    x4s::<RadarFn>(RADAR)(radars, object, range);
}

/// Every PC, in the record's step: the person comes to the post, or the ship gets its radar.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |numbers| {
        if kind == records::RADAR { radar(numbers[0]) } else { put(numbers).unwrap_or(false) }
    });
}

/// See `go`: a person at a post, by X4's whole action, which comes to `on_person` and `on_look`. False: nobody new is
/// there; None: this PC lacks something of it.
fn put(&[ship, name, who, whose, ..]: &Numbers) -> Option<bool> {
    let here = leave::here(ship)?;
    let post = post(name)?;
    let owner = if whose == 0 { Address::NULL } else { faction(whose)? };
    let character = character(who)?;
    let mut own = Action([0; WORDS]);
    own.put(OBJECT, value::TYPE_COMPONENT, leave::runtime_of(ship));
    own.put(POST, TYPE_POST, post.value() as u64);
    let before = at_post(here, post);
    NOW.set(Some((character, owner)));
    own.run(PUTS, here);
    NOW.set(None);
    let after = at_post(here, post);
    Some(!after.is_null() && after != before)
}

/// See `go`: the object with the key `key` gets its radar, by X4's whole action, which comes to `on_radar`.
fn radar(key: u64) -> bool {
    let Some(here) = leave::here(key) else {
        return false;
    };
    let mut own = Action([0; WORDS]);
    own.put(SEES, value::TYPE_COMPONENT, leave::runtime_of(key));
    own.run(LOOKS, here);
    true
}

/// Who is at `post` of the ship at `ship`; null: nobody.
fn at_post(ship: Address, post: Address) -> Address {
    let place = post.offset(VECTOR_INDEX).load_plain::<usize>() * entry::SIZE as usize;
    let all = ship.offset(ship::CONTROL_POSTS).load_plain::<Address>();
    all.offset(place + entry::ENTITY.offset).load_plain::<Address>()
}

/// One of X4's actions, with values in the places of a script's expressions.
#[repr(C, align(16))]
struct Action([u64; WORDS]);

impl Action {
    /// The place at `at` holds `held` of type `kind`.
    fn put(&mut self, at: usize, kind: u32, held: u64) {
        self.0[at / 8] = u64::from(kind);
        self.0[at / 8 + 1] = held;
    }

    /// X4 does it, as the action at `rva`, for `object`.
    fn run(&self, rva: u32, object: Address) {
        as_its(object, || {
            let mut frame = Fresh::new(); // X4 only asks it for its name, for a line in its log
            let at = Address::new(self.0.as_ptr().expose_provenance());
            x4s::<ExecuteFn>(rva)(at, 0, frame.at());
        });
    }
}

/// The part of the `PERF_REST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_cr_told", &ASKS.told),
        ("sown_cr_late", &ASKS.late),
        ("sown_cr_strangers", &ASKS.strangers),
        ("sown_cr_unsent", &ASKS.unsent),
        ("sown_cr_nobody", &NOBODY),
        ("sown_cr_refused", &REFUSED),
        ("sown_cr_refused_kind", &REFUSED_KIND),
        ("sown_cr_no_owner", &NO_OWNER),
        ("sown_cr_plain", &PLAIN),
        ("sown_cr_done", &ASKS.done),
        ("sown_cr_void", &ASKS.void),
        ("sown_cr_put", &PUT),
        ("sown_cr_radars", &RADARS),
        ("sown_cr_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_cr_sum", SUM.load(Relaxed));
}

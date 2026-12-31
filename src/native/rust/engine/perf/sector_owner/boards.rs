//! What a pilot's scripts keep under names of their own (`this.$name`), from the owner of the sector its ship leaves to
//! every PC. The scripts of the ship's orders read it when they begin anew in the next sector.
//! A table can not be told. Those of X4's own ship scripts go on every PC, the owner's too: the scripts make them anew.
//! WHOSE TURN IT IS goes, too (`TURNS`). A ship that looks for trades, or that is about to dock, writes itself down at an officer
//! of its station, the others wait while it stands there, and the ship takes its name away when it is done, also when its
//! script is ended. A hand-over tells the people of a sector in several records, and in the step of each the scripts of its people
//! end on every PC: the ship may be in a later one than the officer. Then all PCs had just written the ship down again as the
//! owner told it, and the end of its script took it away on the owner's PC alone, for on the others that ship was not at it.
//! MEASURED (docks23-three, three players): people of the sector 18653 were otherwise on the owner's PC than on both others from
//! its opening in 2,248 on, nothing else was; in 3,298 a trader there began to look for trades on the owner's PC and waited on
//! the two others, three times 5 to 8 s as X4's script does while another one has its turn, and the game was apart in 3,744.
//! That it was this note is INFERENCE. The looks do not see it: of a station they count only that it is there (`equal::THING`).
//! Whoever had a turn begins anew with everybody else, so nobody has one: what X4 does when a script ends. `sown_bo_turns`:
//! how often such a name was told and went, the same on every PC.
//! Not covered: a ship that has its turn at a station that is nobody's as its own sector gets an owner. It keeps it on every PC
//! until the station is told or it has its next one, and the others wait as long as X4 lets them, 30 times 3 to 11 s.
//! WHAT THE MISSION SCRIPTS NOTE WHILE SOMEBODY WALKS STAYS EACH PC'S OWN (`MARKS`). They run on every PC, so each has the note
//! right by itself, and the owner's is some steps old when its record is done. MEASURED (s4-0557b-08-gate-hand, two players):
//! a pilot had sat down in 14,776 on both PCs, and X4 took away its note that he can not be asked now. The save of 14,832 has
//! the note again on the PC that has a copy of his sector, and none on the owner's; there his next state was still waited for,
//! which the owner's PC began in 14,778, and the game was apart. That the round before the save (`saves`) brought the note back
//! is INFERENCE: it told the people of his sector around then. READING: a hand-over did it on every PC alike, so nothing
//! parted, but X4 waits without an end for the note to go, and only his next walk, which is a state too, takes it away.
//! `sown_bo_marks`: such notes found here or told, `sown_bo_marks_kept`: those told otherwise than they are here, which
//! stayed; above 0 says that this stands. Each PC has its own numbers of both. Not covered: what missions note for longer
//! (`$casual`, `$donotscan`, `$StateMachine`), for a person a PC makes anew by a record needs that.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{blackboard, entity, std_string, value};
use x4::{Address, Row, require};

use super::bound_for;
use super::groups::{self, Groups};
use super::learned;
use super::rests::{self, End, Ends};
use super::sent_out;
use super::values::{self, Maker, Reader, Writer};

/// Names of one pilot that are sent, at most.
const NAMES: usize = 128;
/// Steps down a pilot's tree of names, at most.
const TREE: usize = 64;
/// What follows a name: X4's value stays as it is on every PC, or it is sent.
const STAYS: u32 = 0;
/// See `STAYS`.
const SENT: u32 = 1;
/// Or what follows is a group (`groups`).
const GROUP: u32 = 2;
/// Or no PC has the name any longer.
const GOES: u32 = 3;
/// Or it is one of `MARKS`, which each PC keeps as it has it: whether the owner's says yes follows.
const MARK: u32 = 4;
/// The names of the tables and lists that go, what X4's scripts of ships and stations keep there and make anew when it is
/// gone: the prices a trader found before, what a ship looks for on its way, who waits for which module of a station and
/// where a tug waits, who waits for a place at a station, how far two ships are with their exchange, where bombs stick at
/// a station, how many drones have left, where a fleet flees to from the tide, which yards sent a ship away, and what can
/// not be destroyed. Read in X4's scripts, name by name: each looks whether it is there. (MEASURED, s59-long: one tug's
/// on one PC only.) What is left are settings and the notes of missions: `$config_supply_..`, `$cutscenekey`,
/// `$UpkeepMissions`. A player's own amounts of drones and missiles, less by what has come, are the one that is not told.
pub(super) const TABLES: [&[u8]; 14] = [
    b"$sellpricetable",
    b"$ProcessorQueue",
    b"$ReservedProcessingModules",
    b"$police_cleared",
    b"$police_cleared2",
    b"$gatherdata",
    b"$QueuedAt",
    b"$parkingqueue",
    b"$readyexchange",
    b"$bombpositions",
    b"$launchedunitcount",
    b"$fleetide",
    b"$restock_blackliststations",
    learned::NOTE,
];

/// The names an officer of a station keeps a ship under while it has its turn: to look for trades (X4's `trade.find.commander`),
/// and to dock (`order.dock`, `order.fight.escort`). Those scripts alone write and read them, but for the one of a station's
/// manager, which takes the first away when that ship has left the station.
pub(super) const TURNS: [&[u8]; 2] = [b"$lookingfortrades", b"$blockingdockapproach"];

/// The names X4's mission script of the people (`npc_state_machines`) gives somebody while it moves him about, and takes away
/// again: he can not be asked now, as on a ladder or while he turns in his chair (`PerformPath` sets it, its end takes it
/// away); who sits on his seat, and since when (`STATE_ai_pilot_move_to_post` sets it, its end takes it away); he uses a
/// machine or a locker (`STATE_idle_prop_interaction` sets it, `ENTER_idle` takes it away). No script of a ship or a station
/// writes or reads them.
pub(super) const MARKS: [&[u8]; 3] =
    [b"$state_machine_critical", b"$BlockingEntity", b"$interacting_with_prop_slot"];

/// (map, name): where the pointer to its value stands.
pub(super) type EntryFn = extern "C" fn(Address, *const Name) -> Address;
/// (map, name).
pub(super) type RemoveFn = extern "C" fn(Address, *const Name);
/// (the place of the pointer, a value).
pub(super) type HoldFn = extern "C" fn(Address, Address) -> Address;

/// A name as X4's maps take it: its hash, then a std::string.
#[repr(C)]
pub(super) struct Name([u64; 5]);

impl Name {
    /// These letters, which stay where they are; a 0 stands behind them.
    fn new(letters: &[u8]) -> Self {
        let [a, b, c, d] = values::string(letters);
        Self([values::hash(letters), a, b, c, d])
    }
}

/// Names set.
static SET: AtomicU64 = AtomicU64::new(0);
/// Names only this PC had: gone.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Values that can not be sent: each PC keeps what it has.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// Names of `TURNS` that were told and went.
static TURNS_WENT: AtomicU64 = AtomicU64::new(0);
/// Names of `MARKS` that said yes here or at the owner's.
static MARKED: AtomicU64 = AtomicU64::new(0);
/// Those of them that said something else here than at the owner's: each PC kept its own.
static MARKS_KEPT: AtomicU64 = AtomicU64::new(0);

/// X4's functions this needs are those we know.
pub(super) fn prepared() -> bool {
    [
        &blackboard::proposed::function::ENTRY,
        &blackboard::proposed::function::REMOVE,
        &blackboard::proposed::function::HOLD,
    ]
    .into_iter()
    .all(require::pin_ok)
        && groups::prepared()
}

/// What the owner tells beside a pilot's notes: when its rests end, where it is on its way to, and what it was sent out for.
pub(super) type Keeps = (Ends, bound_for::Told, sent_out::Told);

/// What the notes say goes for all of it.
pub(super) const NOTED: Keeps = (rests::NOTED, bound_for::Told::Noted, sent_out::Told::Noted);

/// The names in a pilot's map.
struct Names {
    /// The nodes, in the order of their hashes.
    list: [Address; NAMES],
    /// How many.
    count: usize,
    /// There are more, or the tree is none.
    more: bool,
}

impl Names {
    /// Those of `person`.
    fn of(person: Address) -> Self {
        let mut own = Self { list: [Address::NULL; NAMES], count: 0, more: false };
        let root = map(person).offset(blackboard::proposed::NODE_LEFT).load_plain::<Address>();
        own.look(root, TREE);
        own
    }

    /// Add those below `node`.
    fn look(&mut self, node: Address, depth: usize) {
        if node.is_null() {
            return;
        }
        if depth == 0 || self.count == NAMES {
            self.more = true;
            return;
        }
        self.look(node.offset(blackboard::proposed::NODE_LEFT).load_plain::<Address>(), depth - 1);
        if let Some(own) = self.list.get_mut(self.count) {
            *own = node;
            self.count += 1;
        }
        self.look(node.offset(blackboard::proposed::NODE_RIGHT).load_plain::<Address>(), depth - 1);
    }

    /// The nodes.
    fn nodes(&self) -> &[Address] {
        &self.list[..self.count]
    }
}

/// The map of `person`.
fn map(person: Address) -> Address {
    person.offset(entity::BLACKBOARD)
}

/// Write the names of `person` and what they hold, when the rests of its routine end (`ends`), where it was on its way to
/// (`goal`), and what it was sent out for (`sent`). None: more than are sent.
pub(super) fn write(person: Address, (ends, goal, sent): Keeps, to: &mut Writer<'_>) -> Option<()> {
    let names = Names::of(person);
    let told = |end: End| if let End::At(time) = end { Some(time) } else { None };
    let of_rests = rests::NAMES.map(values::hash);
    let of_goals = bound_for::NAMES.map(values::hash);
    let of_sent = sent_out::NAMES.map(values::hash);
    let is_noted = |node: &&Address| {
        let hash = node.offset(blackboard::proposed::NODE_KEY).load_plain::<u64>();
        of_rests.iter().position(|&own| own == hash).is_none_or(|at| ends[at] == End::Noted)
            && (goal == bound_for::Told::Noted || !of_goals.contains(&hash))
            && (sent == sent_out::Told::Noted || !of_sent.contains(&hash))
    };
    let noted = || names.nodes().iter().filter(is_noted);
    let of_ends = ends.into_iter().filter_map(told).count();
    let count = noted().count() + of_ends + goal.notes().count() + sent.notes().count();
    if names.more || count > NAMES {
        return None;
    }
    to.word(count as u32);
    for (name, time) in rests::NAMES.into_iter().zip(ends) {
        if let Some(time) = told(time) {
            to.letters(name);
            to.word(SENT);
            to.value(values::Fresh::time(time).at());
        }
    }
    for (name, mut held) in goal.notes() {
        to.letters(name);
        to.word(SENT);
        to.value(held.at());
    }
    for (name, mut held) in sent.notes() {
        to.letters(name);
        to.word(SENT);
        to.numbered(held.at());
    }
    noted().try_for_each(|&node| write_mark(node, to).or_else(|| write_node(node, to)))
}

/// Write the name at `node` when it is one of `MARKS`, and whether it says yes. None: it is none of them.
fn write_mark(node: Address, to: &mut Writer<'_>) -> Option<()> {
    let name = values::letters(node, blackboard::proposed::NODE_NAME)?;
    MARKS.contains(&name.bytes()).then(|| {
        to.letters(name.bytes());
        to.word(MARK);
        to.word(says_yes(node.offset(blackboard::proposed::NODE_VALUE).load_plain::<Address>()).into());
    })
}

/// The value at `held` is something, and neither 0 nor "no".
fn says_yes(held: Address) -> bool {
    if held.is_null() {
        return false;
    }
    let kind = held.load_plain::<u32>();
    let payload = held.offset(value::SCRIPT_VALUE_PAYLOAD);
    let is_none =
        if values::is_half(kind) { payload.load_plain::<u32>() == 0 } else { payload.load_plain::<u64>() == 0 };
    kind != values::NOTHING && !is_none
}

/// Write the name at `node` and what it holds. None: it has no letters.
fn write_node(node: Address, to: &mut Writer<'_>) -> Option<()> {
    let name = values::letters(node, blackboard::proposed::NODE_NAME)?;
    to.letters(name.bytes());
    let held = node.offset(blackboard::proposed::NODE_VALUE).load_plain::<Address>();
    let group = group_in(held);
    if !held.is_null() && sent_out::NAMES.contains(&name.bytes()) {
        to.word(SENT);
        to.numbered(held);
    } else if !held.is_null() && values::is_sent(held.load_plain::<u32>()) {
        to.word(SENT);
        to.value(held);
    } else if groups::is_told(group) {
        to.word(GROUP);
        groups::write(group, to);
    } else if !held.is_null() && TABLES.contains(&name.bytes()) {
        to.word(GOES);
    } else {
        STAYED.fetch_add(1, Relaxed);
        to.word(STAYS);
    }
    Some(())
}

/// What `write` writes of the names of `person`, each by itself, as a `writer` writes it: `note` gets the name's hash and one
/// number for it and what it holds.
pub(super) fn each<'a>(person: Address, writer: impl Fn() -> Writer<'a>, mut note: impl FnMut(u64, u64)) {
    for &node in Names::of(person).nodes() {
        let mut to = writer();
        let is_written = write_node(node, &mut to).is_some();
        let hash = node.offset(blackboard::proposed::NODE_KEY).load_plain::<u64>();
        note(hash, if is_written { to.sum() } else { 0 });
    }
}

/// What the value at `held` holds when it is a group; null: it is none.
fn group_in(held: Address) -> Address {
    if held.is_null() || held.load_plain::<u32>() != groups::GROUP {
        return Address::NULL;
    }
    held.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<Address>()
}

/// X4's functions that change a map.
#[derive(Clone, Copy)]
pub(super) struct Boards {
    /// See `EntryFn`.
    pub(super) entry: EntryFn,
    /// See `RemoveFn`.
    pub(super) remove: RemoveFn,
    /// See `HoldFn`.
    pub(super) hold: HoldFn,
    /// Its functions for groups.
    pub(super) groups: Groups,
}

impl Boards {
    /// X4's own.
    pub(super) fn ours() -> Self {
        Self {
            entry: blackboard::proposed::function::ENTRY.as_c_fn(),
            remove: blackboard::proposed::function::REMOVE.as_c_fn(),
            hold: blackboard::proposed::function::HOLD.as_c_fn(),
            groups: Groups::ours(),
        }
    }

    /// Give `person` the names in `from` with what they hold, and no others. None: the words are no names.
    pub(super) fn make(&self, person: Address, maker: &Maker, from: &mut Reader<'_>) -> Option<()> {
        let count = from.word().map(|count| count as usize).filter(|&count| count <= NAMES)?;
        let mut sent = [0; NAMES];
        let mut marked = [false; MARKS.len()];
        for own in sent.iter_mut().take(count) {
            let letters = from.letters()?;
            let name = Name::new(letters);
            let how = from.word()?;
            if how == GOES {
                continue; // it is none of those that are sent
            }
            // What goes is made all the same, and X4 takes it away with its name below.
            let is_turn = TURNS.contains(&letters);
            TURNS_WENT.fetch_add(is_turn.into(), Relaxed);
            [*own, ..] = if is_turn { [0; 5] } else { name.0 };
            let mut new = values::Fresh::new();
            let made = new.at();
            match how {
                STAYS => continue,
                MARK => {
                    let says = from.word()? != 0;
                    if let Some(at) = MARKS.iter().position(|&mark| mark == letters) {
                        marked[at] = says;
                    }
                    continue;
                }
                SENT => {
                    maker.value(from, made)?;
                    (self.hold)((self.entry)(map(person), &name), made);
                }
                GROUP => {
                    let place = (self.entry)(map(person), &name);
                    let before = group_in(place.load_plain::<Address>());
                    let group = self.groups.make(before, maker, from)?;
                    if group != before {
                        made.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<Address>(group);
                        made.store_plain::<u32>(groups::GROUP);
                        (self.hold)(place, made);
                    }
                }
                _ => return None,
            }
            SET.fetch_add(1, Relaxed);
        }
        for (mark, told) in MARKS.into_iter().zip(marked) {
            let here = says_yes(held(person, mark));
            MARKED.fetch_add((here || told).into(), Relaxed);
            MARKS_KEPT.fetch_add((here != told).into(), Relaxed);
        }
        let of_marks = MARKS.map(values::hash);
        let names = Names::of(person);
        for node in names.nodes() {
            let hash = node.offset(blackboard::proposed::NODE_KEY).load_plain::<u64>();
            if !sent[..count].contains(&hash) && !of_marks.contains(&hash) {
                // X4 looks for the hash alone.
                (self.remove)(
                    map(person),
                    &Name([hash, 0, 0, 0, std_string::proposed::INLINE_CAPACITY.into()]),
                );
                GONE.fetch_add(1, Relaxed);
            }
        }
        Some(())
    }
}

/// What `person` has under the name `letters`: where the value stands; null: it has no such name.
pub(super) fn held(person: Address, letters: &[u8]) -> Address {
    let hash = values::hash(letters);
    let mut at = map(person).offset(blackboard::proposed::NODE_LEFT).load_plain::<Address>();
    for _ in 0..TREE {
        if at.is_null() {
            break;
        }
        let own = at.offset(blackboard::proposed::NODE_KEY).load_plain::<u64>();
        if own == hash {
            return at.offset(blackboard::proposed::NODE_VALUE).load_plain::<Address>();
        }
        let next =
            if own < hash { blackboard::proposed::NODE_RIGHT } else { blackboard::proposed::NODE_LEFT };
        at = at.offset(next).load_plain::<Address>();
    }
    Address::NULL
}

/// `person` has the value `made` under the name `letters` from now on.
pub(super) fn hold(person: Address, letters: &[u8], made: Address) {
    let own = Boards::ours();
    (own.hold)((own.entry)(map(person), &Name::new(letters)), made);
}

/// X4's function that takes a name away.
pub(super) fn ours_to_remove() -> RemoveFn {
    blackboard::proposed::function::REMOVE.as_c_fn()
}

/// `person` no longer has the name `letters`; `remove` is X4's.
pub(super) fn take_away(person: Address, letters: &[u8], remove: RemoveFn) {
    remove(map(person), &Name::new(letters));
}

/// What this file counts, but for `MARKS`, which each PC counts for itself.
pub(super) const fn counters() -> [&'static AtomicU64; 4] {
    [&SET, &GONE, &STAYED, &TURNS_WENT]
}

/// Its part of the row of the last values.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_bo_turns", TURNS_WENT.load(Relaxed));
}

/// Its part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_bo_marks", MARKED.load(Relaxed));
    row.u64("sown_bo_marks_kept", MARKS_KEPT.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_bo_set", SET.load(Relaxed));
    row.u64("sown_bo_gone", GONE.load(Relaxed));
    row.u64("sown_bo_stayed", STAYED.load(Relaxed));
}

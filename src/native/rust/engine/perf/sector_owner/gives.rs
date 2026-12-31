//! A ship that is short of missiles, flares or drones has them made at a yard: its script gives the yard a build task
//! and the ship the order to fly there. In an owned sector that script runs on one PC alone, and the yard, mostly in
//! another sector, had the task on that PC only. (MEASURED: a yard every PC works out had two fighters of an owned
//! sector in its list on one PC; there its own script read them, on the other it did not, and the next thing it did
//! was unequal.)
//! So the owner tells the task (`records`): the ship, the yard, the wares, the price. X4's action finds no yard, and
//! does nothing, as with a yard that is gone. In the step of the record every PC, the owner too, runs the same action
//! of X4's with these values in the places of the script's. The task and the order get their numbers from the lists
//! all PCs share, so what becomes of the task later (`built`, `yards`) is about the same one everywhere.
//! X4 takes the task back when that order is over before the yard has begun: the ship was attacked, or got other
//! orders. The order ends in the same script, on the owner alone, so the owner tells that too, and every PC does it.
//! An order can end in a record's step as well, when the ship is given another one. X4 only marks an order at its critical
//! point then and takes any other away at once, and the copy of a ship whose scripts stand still is at no such point: its
//! PC took the task back alone, the owner's record came 120 steps later (MEASURED, s88-save from step 2,457 on: the yard
//! had one build more on the owner's PC). So the ship's sector says who tells, whoever ends the order (`end_of`). When the
//! ship is gone nobody can say whose it was: every PC tells, and the first record does it for all.
//! X4 makes a task only of what the ship lacks when it looks: the least it asks for against what it carries. In a sector with an
//! owner a ship uses that up on the owner's PC alone, and nobody is told of it before the ship leaves. MEASURED (the recorded
//! game H on kit 0534, step 18,375): the owner's X4 made the task and the order, the other's made none and said 'BuildTask was
//! not able to be successfully created', as X4 does where the ship has all of it (READING): one number more was taken of those
//! all PCs share, and the yard had one task more on one PC. So the owner tells what the ship carries with the task
//! (`stores::tell_with_a_task`), X4 finds that on every PC while it makes the task, and each ship has what it had behind it.
//! `sown_gv_has` counts these, the same on every PC; `sown_gv_has_else`, each PC's own, those where another number was here; and
//! `sown_gv_void` stays 0.
//! Told is what X4's scripts ask for with this action: wares and how many of each. A whole loadout, paint or software
//! is refused and counted: then nobody gives the task. What only this PC has, X4 does as it always did.
//! A ship that is to be taken apart is such a task as well, from another action of X4's: the ship, the yard, whose task it is.
//! X4 gives a ship that order at the end of its job, when a faction gives it up, and when a player sells it. Its script asks one
//! yard after the other, hears yes from the first and waits: X4 makes the order that flies it there in the step of the record, so
//! it does not leave before every PC's yard knows of it. The yard begins it like any other build (`built`), and in the step of its
//! last stage the ship is gone on all PCs and the yard has what comes back of it, by the hull all know of (`hurt`). When no yard
//! is left the ship flies off and ends, X4's own way out; so it does where a yard was asked and nothing came of it, for its
//! script waits for ever once it has heard yes (`sown_gv_sent_off`, the same on every PC). One that somebody else has by then, a
//! player who claimed it, is left alone: nobody takes it apart nor sends it off, and the claim has ended that script
//! (`sown_gv_owned`, the same on every PC, as for missiles and drones). A yard that is about to begin with a player's ship gives the
//! task back instead (`sown_gv_spared`). No fault: the owner's PC alone writes
//! X4's line 'no new order created. about to wait indefinitely' for each such ship, some steps before it has its order.
//! The script asks right after whether it got a task. For one that is told it hears yes, a 1 in the place of the task's
//! number, which nobody has yet; X4's scripts look no further. The one that has a ship taken apart asks whether it exists: it
//! hears the ship itself. (MEASURED: they complained of each, 6 to 33 times a game.)
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::add_build_to_modify_object_action::proposed as action;
use x4::data::add_build_to_recycle_ship_action::proposed as recycle;
use x4::data::container::proposed::function::{CANCEL_BUILD_TASK, DROP_BUILD_TASK, MAY_CANCEL_BUILD_TASK};
use x4::data::script_ask::proposed::function::{FLAG, STATION, VALUE as EVALUATE};
use x4::data::value::proposed::function::SCRIPT_VALUE_RELEASE;
use x4::data::value_table::proposed as table;
use x4::data::value_table_node::proposed as node;
use x4::data::{
    build_task, component, container, faction_tree_node, object, ship_loadout, value, ware_tree_node,
};
use x4::facts::{CFn, Function};
use x4::{Address, Cell, Row, float, gate, guard, require};

use super::commands::{Runs, runs, tells};
use super::events::count;
use super::records::{self, Numbers};
use super::stores::{self, Things};
use super::values::{self, Fresh, Maker, VALUE};
use super::wanted::x4s;
use super::yards::NO_KEY;
use super::{Decides, built, decides, hands, lacks, leave, local, newer, numbers, orders, supplied};
use crate::determinism::attention::view_points;
use crate::players::factions::faction_present;

/// X4's action: the action, the script's state, its frame.
pub(super) type ExecuteFn = extern "C" fn(Address, usize, Address);
/// X4's question for a station: the expression, where the answer goes, the frame and two more.
type AskFn = extern "C" fn(usize, Address, usize, usize, usize) -> usize;
/// What an expression gives: the expression, the frame, an empty value. Whether it gives anything.
type EvaluateFn = extern "C" fn(Address, usize, Address) -> u8;
/// The expression, the frame, the answer when there is no expression.
type FlagFn = extern "C" fn(Address, usize, u8) -> u8;
/// X4 gives a script the answer of an action: the place that says where to, the frame, the name there, the value.
pub(super) type AnswerFn = extern "C" fn(Address, usize, Address, Address);
/// The yard, a task: a byte, whether X4 may take it back, or whether it has.
pub(super) type TaskFn = extern "C" fn(Address, u64) -> u8;
/// A value lets go what it holds.
type ReleaseFn = extern "C" fn(Address);

/// Wares of one task, at most: a ship has a dozen kinds of missiles, flares and drones together.
pub(super) const WARES: usize = 32;
/// Wares in one record.
const TOGETHER: usize = 3;
/// Slots with a player, and none.
const SLOTS: usize = 9;
/// The kind of a task that takes a ship apart.
const TAKES_APART: u32 = 4;
/// X4's order to fly away and end, which its script gives a ship no yard takes apart.
const FLIES_OFF: &[u8] = b"MoveDie";

/// In a record's marks: the type of the price, then these,
const IMMEDIATE: u64 = 1 << 8;
/// this,
const INTERNAL: u64 = 1 << 9;
/// this: the ship is taken apart,
const RECYCLES: u64 = 1 << 10;
/// this: the first bit of the hash that says whose task it is, for `NO_KEY` stands in its place,
const WHOSE_TOP: u64 = 1 << 11;
/// and how many wares the first table has, and the second.
const COUNTS_AT: [u32; 2] = [16, 24];

/// A ware in a table, by the hash of its name, and how many.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Ware {
    /// The hash.
    pub(super) name: u64,
    /// How many.
    pub(super) amount: u32,
}

/// The wares of both tables, one after the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Wares {
    /// The wares.
    all: [Ware; WARES],
    /// How many the first table has, and the second.
    pub(super) counts: [usize; 2],
}

impl Wares {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [Ware { name: 0, amount: 0 }; WARES], counts: [0; 2] }
    }

    /// How many there are.
    fn count(&self) -> usize {
        self.counts[0] + self.counts[1]
    }

    /// One more, of the second table when `second`; None: there is no room.
    pub(super) fn add(&mut self, second: bool, ware: Ware) -> Option<()> {
        let count = self.count();
        *self.all.get_mut(count)? = ware;
        self.counts[usize::from(second)] += 1;
        Some(())
    }

    /// Those of each table.
    pub(super) fn tables(&self) -> [&[Ware]; 2] {
        let (first, rest) = self.all[..self.count()].split_at(self.counts[0]);
        [first, rest]
    }
}

/// What a script asks for, beside the wares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Given {
    /// The ship's key.
    pub(super) ship: u64,
    /// The yard's.
    pub(super) yard: u64,
    /// The price: its type and what it holds.
    pub(super) price: [u64; 2],
    /// `IMMEDIATE`, `INTERNAL`.
    pub(super) how: [bool; 2],
    /// The ship is taken apart; else it is given wares.
    pub(super) is_apart: bool,
    /// Whose task it is, or whose ship: the hash of the faction's name; 0: nobody says.
    pub(super) whose: u64,
}

impl Given {
    /// The numbers of the record, told in step `tick`; None: the price has no room in it.
    pub(super) fn told(&self, counts: [usize; 2], tick: u64) -> Option<Numbers> {
        let [kind, held] = self.price;
        if kind > u64::from(value::proposed::SCRIPT_VALUE_TAG_NUMERIC_MAX) || held & NO_KEY != 0 {
            return None;
        }
        let how = [IMMEDIATE, INTERNAL].into_iter().zip(self.how).filter(|own| own.1).map(|own| own.0);
        let counts = counts.into_iter().zip(COUNTS_AT).map(|(count, at)| (count as u64) << at);
        let marks = how.chain(counts).fold(kind, |all, own| all | own);
        let marks = marks
            | if self.is_apart { RECYCLES } else { 0 }
            | if self.whose & NO_KEY != 0 { WHOSE_TOP } else { 0 };
        let whose = self.whose | NO_KEY;
        Some([self.ship, self.yard, held | NO_KEY, marks | NO_KEY, tick | NO_KEY, whose, 0, 0])
    }

    /// The same read back, with how many wares each table has and the step it was told in.
    pub(super) fn of(numbers: &Numbers) -> (Self, [usize; 2], u64) {
        let [ship, yard, held, marks, tick, whose, ..] = *numbers;
        let how = [IMMEDIATE, INTERNAL].map(|own| marks & own != 0);
        let counts = COUNTS_AT.map(|at| (marks >> at & 0xff) as usize);
        let top = if marks & WHOSE_TOP != 0 { NO_KEY } else { 0 };
        let (is_apart, whose) = (marks & RECYCLES != 0, whose & !NO_KEY | top);
        let price = [marks & 0xff, held & !NO_KEY];
        (Self { ship, yard, price, how, is_apart, whose }, counts, tick & !NO_KEY)
    }
}

/// The numbers of a record about a task say that the ship with the key `ship` is taken apart.
pub(super) fn takes_apart(numbers: &Numbers, ship: u64) -> bool {
    let (given, ..) = Given::of(numbers);
    given.ship == ship && given.is_apart
}

/// The numbers of the records that tell `wares` for the ship `ship`.
pub(super) fn parts(ship: u64, wares: &Wares) -> impl Iterator<Item = Numbers> + '_ {
    wares.all[..wares.count()].chunks(TOGETHER).enumerate().map(move |(i, some)| {
        let mut own = [0; 8];
        (own[0], own[1]) = (ship, (i * TOGETHER) as u64);
        for (to, ware) in own[2..].chunks_exact_mut(2).zip(some) {
            to.copy_from_slice(&[ware.name, u64::from(ware.amount)]);
        }
        own
    })
}

/// The wares a slot has told so far.
pub(super) struct Heard {
    /// For this ship.
    ship: Cell<u64>,
    /// How many.
    count: Cell<usize>,
    /// The wares.
    all: [Cell<Ware>; WARES],
}

impl Heard {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            ship: Cell::new(0),
            count: Cell::new(0),
            all: [const { Cell::new(Ware { name: 0, amount: 0 }) }; WARES],
        }
    }

    /// A record of `parts`.
    pub(super) fn hear(&self, numbers: &Numbers) {
        let [ship, first, wares @ ..] = numbers;
        if *first == 0 {
            self.ship.set(*ship);
            self.count.set(0);
        }
        if self.ship.get() != *ship || self.count.get() as u64 != *first {
            return self.ship.set(0); // one before it is missing
        }
        for ware in wares.chunks_exact(2).filter(|ware| ware[0] != 0) {
            let count = self.count.get();
            let Some(to) = self.all.get(count) else {
                return self.ship.set(0);
            };
            to.set(Ware { name: ware[0], amount: ware[1] as u32 });
            self.count.set(count + 1);
        }
    }

    /// The wares for `ship`, `counts` of them; None: others were told.
    pub(super) fn take(&self, ship: u64, counts: [usize; 2]) -> Option<Wares> {
        let is_whole = self.ship.get() == ship && self.count.get() == counts[0] + counts[1];
        self.ship.set(0);
        let mut own = Wares::new();
        for (i, ware) in self.all.iter().enumerate().take(self.count.get()).filter(|_| is_whole) {
            own.add(i >= counts[0], ware.get())?;
        }
        is_whole.then_some(own)
    }

    /// The wares that go with what was `given`, `counts` of them: none with a ship that is taken apart. None: they are not here.
    pub(super) fn with(&self, given: &Given, counts: [usize; 2]) -> Option<Wares> {
        if given.is_apart { Some(Wares::new()) } else { self.take(given.ship, counts) }
    }
}

/// What a slot tells of the ship it has a yard asked for: what that carries (`stores::told`).
pub(super) struct Carried {
    /// The ship.
    ship: Cell<u64>,
    /// What it carries.
    things: Cell<Things>,
}

impl Carried {
    /// None.
    pub(super) const fn new() -> Self {
        Self { ship: Cell::new(0), things: Cell::new(Things::new()) }
    }

    /// One of these records.
    pub(super) fn hear(&self, numbers: &Numbers) {
        let mut some = Things::new();
        if stores::things_in(numbers, &mut some) {
            self.ship.set(numbers[0]);
            return self.things.set(some);
        }
        if self.ship.get() != numbers[0] {
            return self.ship.set(0); // the first of them is missing
        }
        let mut all = self.things.get();
        for own in some.all() {
            if let Some(to) = all.thing(own.name) {
                *to = *own;
            }
        }
        self.things.set(all);
    }

    /// What `ship` carries, once; None: another was told of, or none.
    pub(super) fn take(&self, ship: u64) -> Option<Things> {
        let is_it = ship != 0 && self.ship.get() == ship;
        self.ship.set(0);
        is_it.then(|| self.things.get())
    }
}

/// How many the value of type `kind` that holds `held` says, as X4 reads it there; None: it is no number.
pub(super) fn amount(kind: u32, held: u64) -> Option<u32> {
    match kind {
        1..=3 => Some(held as u32),
        4..=6 => Some(float::to_i32_c(f64::from(f32::from_bits(held as u32))) as u32),
        7..=9 => Some(float::to_i32_c(f64::from_bits(held)) as u32),
        _ => None,
    }
}

/// The node behind `at` in a table's tree, the anchor behind the last one.
fn next(at: Address) -> Address {
    let link = |from: Address, to: usize| from.offset(to).load_plain::<Address>();
    let mut own = link(at, node::RIGHT);
    if own.is_null() {
        let mut from = at;
        own = link(from, node::PARENT);
        while link(own, node::LEFT) != from {
            from = own;
            own = link(from, node::PARENT);
        }
        return own;
    }
    while !link(own, node::LEFT).is_null() {
        own = link(own, node::LEFT);
    }
    own
}

/// The nodes of X4's table at `own`, in its order.
pub(super) fn nodes(own: Address) -> impl Iterator<Item = Address> + Clone {
    nodes_of(own.offset(table::ANCHOR))
}

/// Nothing is in X4's table at `own`.
pub(super) fn is_empty(own: Address) -> bool {
    own.offset(table::FIRST).load_plain::<Address>() == own.offset(table::ANCHOR)
}

/// The nodes of X4's tree with its anchor at `end`, in its order. All its trees are laid out alike.
pub(super) fn nodes_of(end: Address) -> impl Iterator<Item = Address> + Clone {
    let first = end.offset(table::FIRST - table::ANCHOR).load_plain::<Address>();
    let node = move |at: Address| Some(at).filter(|&at| at != end); // the anchor itself has none behind it
    core::iter::successors(node(first), move |&at| node(next(at)))
}

/// Add the wares of the table at `own` to `wares`; None: something else is in it, or too much.
fn add_all(wares: &mut Wares, second: bool, own: Address) -> Option<()> {
    for at in nodes(own) {
        let [key, held] = [node::KEY, node::HELD].map(|part| at.offset(part).load_plain::<[u64; 2]>());
        let ware = Some(Address::new(key[1] as usize))
            .filter(|ware| key[0] as u32 == value::SCRIPT_VALUE_TYPE_WARE && !ware.is_null())?;
        wares
            .add(second, Ware { name: values::name_hash(ware)?, amount: amount(held[0] as u32, held[1])? })?;
    }
    Some(())
}

/// A table as X4 reads it, made here: each node stands to the right of the one before, which is the order X4 goes in.
/// Nobody but us holds it, so X4 never lets it go.
#[repr(C, align(16))]
pub(super) struct Table {
    /// The table.
    own: [u64; TABLE],
    /// Its nodes.
    nodes: [[u64; NODE]; WARES],
}

/// Words of a table, a whole number of values.
const TABLE: usize = (table::SIZE as usize).next_multiple_of(VALUE) / 8;
/// Words of a node.
const NODE: usize = (node::HELD + VALUE) / 8;

impl Table {
    /// An empty one.
    pub(super) const fn new() -> Self {
        Self { own: [0; TABLE], nodes: [[0; NODE]; WARES] }
    }

    /// It holds these from now on, a ware by address and how many of it each, and stays where it is.
    pub(super) fn hold(&mut self, wares: impl ExactSizeIterator<Item = (Address, u32)>) -> Address {
        let own = Address::new(core::ptr::from_mut(self).expose_provenance());
        let nodes = own.offset(core::mem::offset_of!(Self, nodes));
        let end = own.offset(table::ANCHOR);
        let count = wares.len();
        let node = |i: usize| if i < count { nodes.offset(i * NODE * 8) } else { end };
        own.store_plain::<u32>(1); // its one holder
        for at in [table::ANCHOR + node::PARENT, table::ANCHOR + node::LEFT, table::FIRST] {
            own.offset(at).store_plain::<Address>(node(0));
        }
        for (i, (ware, amount)) in wares.enumerate().take(WARES) {
            let right = if i + 1 < count { node(i + 1) } else { Address::NULL };
            let above = if i == 0 { end } else { node(i - 1) };
            node(i).offset(node::PARENT).store_plain::<Address>(above);
            node(i).offset(node::RIGHT).store_plain::<Address>(right);
            let key = [u64::from(value::SCRIPT_VALUE_TYPE_WARE), ware.value() as u64];
            node(i).offset(node::KEY).store_plain::<[u64; 2]>(key);
            let held = [u64::from(value::proposed::TYPE_INTEGER), u64::from(amount)];
            node(i).offset(node::HELD).store_plain::<[u64; 2]>(held);
        }
        own
    }
}

/// X4's action, with values in the places of a script's expressions.
#[repr(C, align(16))]
struct Action([u64; action::SIZE as usize / 8]);

impl Action {
    /// The place at `at` holds `held` of type `kind`.
    fn put(&mut self, at: usize, kind: u32, held: u64) {
        self.0[at / 8] = u64::from(kind);
        self.0[at / 8 + 1] = held;
    }
}

/// The action that runs now is a record's.
static DOING: AtomicBool = AtomicBool::new(false);
/// See `known`: they were.
static KNOWN: AtomicBool = AtomicBool::new(false);
/// What each slot has told of the wares of its next task.
static HEARD: [Heard; SLOTS] = [const { Heard::new() }; SLOTS];
/// What each slot has told of the ship of its next task.
static CARRIED: [Carried; SLOTS] = [const { Carried::new() }; SLOTS];
/// Tasks X4 made by what the owner told of the ship: the same on every PC;
static HAS: AtomicU64 = AtomicU64::new(0);
/// where the ship carries something else here: each PC has its own.
static HAS_ELSE: AtomicU64 = AtomicU64::new(0);
/// The tasks this PC has given for a record: the ship, the step it was told in.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();
/// The tasks taken back because their orders were over.
static TAKEN: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();

/// Tasks this PC's scripts asked for and told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Records done, on every PC the same;
static DONE: AtomicU64 = AtomicU64::new(0);
/// those of them by which a ship is to be taken apart, on every PC the same;
static RECYCLED: AtomicU64 = AtomicU64::new(0);
/// Ships whose yard was asked in vain, or is gone: they fly off and end. The same on every PC.
static SENT_OFF: AtomicU64 = AtomicU64::new(0);
/// Ships that were somebody else's by then: nothing is done with them. The same on every PC.
static OWNED: AtomicU64 = AtomicU64::new(0);
/// Ships that were a player's when the yard was to begin taking them apart: it does not. The same on every PC.
static SPARED: AtomicU64 = AtomicU64::new(0);
/// tasks they gave, on every PC the same;
static MADE: AtomicU64 = AtomicU64::new(0);
/// X4 gave none, on every PC the same.
static VOID: AtomicU64 = AtomicU64::new(0);
/// The task was made, and no order of the ship is about it: none is expected.
static ORDERLESS: AtomicU64 = AtomicU64::new(0);
/// An order: the number of the build task it is about.
const ORDERS_TASK: usize = 0x68;
/// Every task given: its number, time, price and wares, on every PC the same.
static SUM: AtomicU64 = AtomicU64::new(0);
/// The action whose task was told just now, until X4 answers its script; 0: none.
static ANSWERS: Cell<Option<(usize, [u64; 2])>> = Cell::new(None);
/// See `AnswerFn`. The action calls it at one place, where `trade::sites` stands,
pub(super) const ANSWER: u32 = 0xcc_6710;
/// with the place in the action that says where its answer goes.
const RESULT: usize = 0x238;
/// Tasks whose order was over on this PC, told;
static TOLD_OVER: AtomicU64 = AtomicU64::new(0);
/// tasks taken back for that, on every PC the same.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Told by more than one PC, and taken back already: the same on every PC.
static TWICE: AtomicU64 = AtomicU64::new(0);
/// Orders of ships in owned sectors that ended on this PC in a record's step: X4 took their tasks back at once before.
static HELD: AtomicU64 = AtomicU64::new(0);
/// Asked for again while the first was on its way: not told.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Tasks scripts of all PCs gave a yard in an owned sector: the same on every PC.
static INWARD: AtomicU64 = AtomicU64::new(0);
/// Tasks for a ship or a yard only this PC knows: X4 gave them.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Tasks with more in them than wares: nobody gave them.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// The ship or the yard was not there in the record's step; the PCs do not say so here, they say it by `lacks`.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Another PC lacks the ship or the yard of a task this one has given. More than 0: out of step.
static APART: AtomicU64 = AtomicU64::new(0);
/// A record without its wares, or with one X4 does not know here. More than 0: out of step.
static BROKEN: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    APART.load(Relaxed) + BROKEN.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    DOING.store(false, Relaxed);
    DID.clear();
    TAKEN.clear();
    APART.store(0, Relaxed);
    BROKEN.store(0, Relaxed);
    for own in &HEARD {
        own.ship.set(0);
    }
    for own in &CARRIED {
        own.ship.set(0);
    }
    HAS.store(0, Relaxed);
    HAS_ELSE.store(0, Relaxed);
}

/// X4's functions are those we know. Asked once: afterwards a call of ours stands in the first of them (`ANSWER`), which
/// stays there when the gate stops, and the next session in the same X4 asks again.
pub(super) fn known() -> bool {
    KNOWN.load(Relaxed) || {
        let is_known = are_known();
        KNOWN.store(is_known, Relaxed);
        is_known
    }
}

/// See `known`: they are so now.
fn are_known() -> bool {
    [
        &action::function::EXECUTE,
        &recycle::function::EXECUTE,
        &STATION,
        &EVALUATE,
        &FLAG,
        &SCRIPT_VALUE_RELEASE,
        &MAY_CANCEL_BUILD_TASK,
        &CANCEL_BUILD_TASK,
        &DROP_BUILD_TASK,
    ]
    .into_iter()
    .all(require::pin_ok)
}

/// X4's function.
fn of_x4<F: CFn>(own: &Function) -> F {
    own.as_c_fn::<F>()
}

/// What the expression at `at` gives: `run` sees its type and what it holds.
pub(super) fn seen<T: Default>(at: Address, frame: usize, run: impl FnOnce(u32, u64) -> T) -> T {
    let mut own = Fresh::new();
    let to = own.at();
    of_x4::<EvaluateFn>(&EVALUATE)(at, frame, to);
    let kind = to.load_plain::<u32>();
    let held = to.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
    guard::finally(
        || run(kind, held),
        || {
            if values::is_counted(kind) {
                of_x4::<ReleaseFn>(&SCRIPT_VALUE_RELEASE)(to);
            }
        },
    )
}

/// X4's action asks for the yard, that which has the ship taken apart when `RECYCLES`. It finds none when the task is told, or
/// is not this PC's to give.
pub(super) extern "C" fn on_station<const RECYCLES: bool>(
    expression: usize,
    to: Address,
    frame: usize,
    more: usize,
    last: usize,
) -> usize {
    let answer = of_x4::<AskFn>(&STATION)(expression, to, frame, more, last);
    ANSWERS.set(None);
    let yard = to.load_plain::<Address>();
    let place = if RECYCLES { recycle::STATION } else { action::STATION };
    if super::requested()
        && !yard.is_null()
        && !DOING.load(Relaxed)
        && is_not_x4s::<RECYCLES>(Address::new(expression - place), frame, yard)
    {
        to.store_plain::<Address>(Address::NULL);
    }
    answer
}

/// The portable key of the object at `object`; None: it has none, or only this PC has it.
pub(super) fn key_at(object: Address) -> Option<u64> {
    object.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_of)
}

/// See `on_station`: the script's action `own` in `frame` gives `yard` a task.
fn is_not_x4s<const RECYCLES: bool>(own: Address, frame: usize, yard: Address) -> bool {
    match runs() {
        Runs::Elsewhere => return true, // the owner's script tells it
        Runs::Everyone => {
            if decides(local::sector_key(yard.value())) != Decides::Everyone {
                count(&INWARD);
            }
            return false;
        }
        Runs::Here => {}
    }
    let object = if RECYCLES { recycle::OBJECT } else { action::OBJECT };
    let runtime =
        seen(own.offset(object), frame, |kind, held| if kind == value::TYPE_COMPONENT { held } else { 0 });
    let ship = Some(runtime).filter(|&own| own != 0).and_then(leave::key_of);
    let Some((yard, ship)) = key_at(yard).zip(ship) else {
        count(&STRANGERS);
        return false;
    };
    let is_told = if RECYCLES {
        // Any other record about it is no reason to say yes: only this one has an order for the ship, or sends it off.
        let is_on_its_way = records::is_taken_apart(ship);
        LATE.fetch_add(is_on_its_way.into(), Relaxed);
        is_on_its_way || tell_recycling(own, frame, yard, ship).is_some()
    } else if records::are_about(ship) {
        count(&LATE);
        return true;
    } else {
        tell(own, frame, yard, ship).is_some()
    };
    if is_told {
        ANSWERS.set(Some(if RECYCLES {
            (own.value() + recycle::RESULT, [u64::from(value::TYPE_COMPONENT), runtime])
        } else {
            (own.value() + RESULT, [u64::from(value::proposed::TYPE_INTEGER), 1])
        }));
    }
    count(if is_told { &TOLD } else { &REFUSED });
    true
}

/// See `AnswerFn`: the script whose task was told hears that there is one.
pub(super) extern "C" fn on_answer(place: Address, frame: usize, name: Address, own: Address) {
    let answer = ANSWERS.get().filter(|(at, _)| *at == place.value() && own.load_plain::<u32>() == 0);
    if let Some((_, answer)) = answer {
        own.store_plain::<[u64; 2]>(answer);
    }
    ANSWERS.set(None);
    x4s::<AnswerFn>(ANSWER)(place, frame, name, own);
}

/// Tell what the action `own` gives `yard` to do for `ship`; None: that can not be told.
fn tell(own: Address, frame: usize, yard: u64, ship: u64) -> Option<()> {
    let is_given = |at: usize| own.offset(at).load_plain::<u32>() != 0;
    let extras = (action::EXTRAS..=action::EXTRAS_LAST).step_by(VALUE);
    if is_given(action::LOADOUT) || extras.into_iter().any(is_given) {
        return None;
    }
    let mut wares = Wares::new();
    for (second, at) in [(false, action::AMMUNITION), (true, action::UNITS)] {
        seen(own.offset(at), frame, |kind, held| match kind {
            0 => Some(()),
            value::proposed::TYPE_TABLE => add_all(&mut wares, second, Address::new(held as usize)),
            _ => None,
        })?;
    }
    let price = seen(own.offset(action::PRICE), frame, |kind, held| [u64::from(kind), held]);
    let flag = |at: usize| of_x4::<FlagFn>(&FLAG)(own.offset(at), frame, 0) != 0;
    let how = [action::IMMEDIATE, action::INTERNAL].map(flag);
    let here = leave::here(ship);
    let whose = here.map_or(0, hands::whose);
    let given = Given { ship, yard, price, how, is_apart: false, whose };
    let told = given.told(wares.counts, gate::tick())?;
    if records::free() <= stores::RECORDS + WARES.div_ceil(TOGETHER) + 1 {
        return None;
    }
    if !here.is_none_or(|own| stores::tell_with_a_task(ship, own)) {
        return None;
    }
    for part in parts(ship, &wares) {
        records::tell(records::WARES, &part);
    }
    records::tell(records::GIVEN, &told).then_some(())
}

/// Tell that the action `own` has `ship` taken apart at `yard`; None: that can not be told.
fn tell_recycling(own: Address, frame: usize, yard: u64, ship: u64) -> Option<()> {
    let whose = seen(own.offset(recycle::FACTION), frame, |kind, held| match kind {
        0 => Some(0),
        value::proposed::TYPE_FACTION if held != 0 => values::name_hash(Address::new(held as usize)),
        _ => None,
    })?;
    let price = seen(own.offset(recycle::PRICE), frame, |kind, held| [u64::from(kind), held]);
    let flag = |at: usize| of_x4::<FlagFn>(&FLAG)(own.offset(at), frame, 0) != 0;
    let how = [recycle::IMMEDIATE, recycle::INTERNAL].map(flag);
    let told = Given { ship, yard, price, how, is_apart: true, whose }.told([0; 2], gate::tick())?;
    records::tell(records::GIVEN, &told).then_some(())
}

/// What becomes of a yard's task when the order about it ends on this PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    /// X4 takes it back at once: it does so on every PC in this step.
    X4s,
    /// This PC tells it, and all take it back in the record's step.
    Told,
    /// Another PC tells it.
    Left,
}

/// See `End`: `runs` says who does what ends the order, `lies` who decides for the ship's sector; None: the ship is not
/// here any more.
pub(super) fn end_of(runs: Runs, lies: Option<Decides>) -> End {
    match (runs, lies) {
        (Runs::Elsewhere, _) | (Runs::Everyone, Some(Decides::Elsewhere)) => End::Left,
        (Runs::Everyone, Some(Decides::Everyone)) => End::X4s,
        (Runs::Here, _) | (Runs::Everyone, Some(Decides::Here) | None) => End::Told,
    }
}

/// A ship's order to have something built is over: may X4 take `task` from the list of `yard`?
pub(super) extern "C" fn on_over(yard: Address, task: u64) -> u8 {
    let may = of_x4::<TaskFn>(&MAY_CANCEL_BUILD_TASK);
    let is_work = super::requested() && gate::active() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || numbers::is_own(task) {
        return may(yard, task);
    }
    let about = built::about(task);
    let ship = about.filter(|&key| key != 0).and_then(leave::here);
    // In no sector, as one that is dying may be: nobody can say whose it was.
    let lies = ship.map(|ship| local::sector_key(ship.value())).filter(|&sector| sector != 0).map(decides);
    if leave::is_as_is() && lies.is_some_and(|who| who != Decides::Everyone) {
        count(&HELD);
    }
    // What an owner does in a record's step it tells, wherever the ship is by then: the others leave it to that PC.
    let who = match tells() {
        Runs::Everyone if leave::is_owners_work() => Runs::Here,
        who => who,
    };
    match end_of(who, lies) {
        End::X4s => return may(yard, task),
        End::Left => return 0,
        End::Told => {}
    }
    let Some(key) = key_at(yard) else {
        count(&STRANGERS);
        return may(yard, task);
    };
    if may(yard, task) != 0 && !records::are_about(task | NO_KEY) {
        let what = about.unwrap_or(NO_KEY); // what has no name for all is known by the task's number alone
        records::tell(records::OVER, &[key, task | NO_KEY, what, gate::tick() | NO_KEY, 0, 0, 0, 0]);
        count(&TOLD_OVER);
    }
    0
}

/// Every PC, in the record's step: the task whose order is over is taken back, as X4 does it there.
pub(super) fn is_over(slot: u32, _: u8, numbers: &Numbers) {
    let [key, own, what, tick, ..] = *numbers;
    if lacks::is_lacking(numbers) {
        if DID.has(lacks::what(slot, numbers), tick) {
            count(&APART);
        }
        return;
    }
    count(&DONE);
    let number = own & !NO_KEY;
    if TAKEN.has(number, 0) {
        return count(&TWICE);
    }
    // The ship may have died since; nobody else has a task of this number.
    let is_it = what == NO_KEY || built::about(number).is_none_or(|own| own == what);
    let yard = leave::here(key).filter(|_| is_it);
    let Some((yard, task)) = yard.zip(built::task_of(number)) else {
        lacks::tell(records::OVER, (slot, numbers), slot == view_points::local_slot_now());
        return count(&MISSING);
    };
    DID.add_to(lacks::what(slot, numbers), tick, yard);
    let may = of_x4::<TaskFn>(&MAY_CANCEL_BUILD_TASK)(yard, number) != 0;
    if may {
        take_back(yard, task, number, key);
        count(&OVER);
    }
    SUM.store(built::more(SUM.load(Relaxed), key, number, u64::from(may)), Relaxed);
}

/// Every PC in the same step: X4 takes the task `number` at `task` back from `yard`, which has the key `key`.
fn take_back(yard: Address, task: Address, number: u64, key: u64) {
    task.offset(build_task::proposed::BY_ORDER).store_plain::<u8>(1);
    built::with_word(key, number | NO_KEY, || {
        if of_x4::<TaskFn>(&CANCEL_BUILD_TASK)(yard, number) == 0 {
            of_x4::<TaskFn>(&DROP_BUILD_TASK)(yard, number);
        }
        0
    });
    if let Some(task) = built::task_of(number) {
        task.offset(build_task::proposed::BY_ORDER).store_plain::<u8>(0);
    }
    TAKEN.add(number, 0);
}

/// Every PC, in a record's step: wares of the task slot `slot` tells next.
pub(super) fn hears(slot: u32, _: u8, numbers: &Numbers) {
    match HEARD.get(slot as usize) {
        Some(own) => own.hear(numbers),
        None => count(&BROKEN),
    }
}

/// Every PC, in a record's step: what the ship of the task slot `slot` tells next carries.
pub(super) fn carries(slot: u32, numbers: &Numbers) {
    match CARRIED.get(slot as usize) {
        Some(own) => own.hear(numbers),
        None => count(&BROKEN),
    }
}

/// Every PC, in the record's step: the yard is given the task, the ship the order.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let (given, counts, tick) = Given::of(numbers);
    if lacks::is_lacking(numbers) {
        if DID.has(lacks::what(slot, numbers), tick) {
            count(&APART);
        }
        return;
    }
    count(&DONE);
    let gives = || give(slot, numbers, &given, counts, tick);
    let Some(ship) = leave::here(given.ship) else {
        gives();
        return;
    };
    match does(is_still_theirs(ship, &given), given.is_apart, gives, || {
        newer::one_more(ship, given.ship, FLIES_OFF);
    }) {
        Fate::Done => {}
        Fate::SentOff => count(&SENT_OFF),
        Fate::LeftAlone => count(&OWNED),
    }
}

/// What the record did with its ship.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fate {
    /// The yard was asked. One that is to be taken apart has the order to fly there.
    Done,
    /// It was to be taken apart and has no order: it flies off and ends.
    SentOff,
    /// It is somebody else's by now.
    LeftAlone,
}

/// Every PC in the record's step: when the ship is still theirs whose script asked, the yard gets the task (`gives`: whether the
/// ship has an order then). One that `is_apart` is sent off without an order.
pub(super) fn does(
    is_theirs: bool,
    is_apart: bool,
    gives: impl FnOnce() -> bool,
    sends_off: impl FnOnce(),
) -> Fate {
    if !is_theirs {
        return Fate::LeftAlone;
    }
    if gives() || !is_apart {
        return Fate::Done;
    }
    sends_off();
    Fate::SentOff
}

/// `ship` still belongs to the faction the record names, and is no player's when it is to be taken apart.
fn is_still_theirs(ship: Address, given: &Given) -> bool {
    let factions = (Maker::of_x4(leave::runtime_of).tables)()[1];
    let faction =
        values::entry(factions, given.whose).map(|own| own.offset(faction_tree_node::proposed::FACTION));
    let is_theirs = given.whose == 0 || faction.is_some_and(|faction| belongs_to(ship, faction));
    is_theirs && !(given.is_apart && is_a_players(ship))
}

/// `ship` is one of the players'.
fn is_a_players(ship: Address) -> bool {
    faction_present::is_a_players(Opaque::of_value(ship.value()))
}

/// Every PC in the step a yard is to begin with its task `number`: it is to take `ship` apart, and that is a player's by now. Then
/// the task is taken back, and nothing begins.
pub(super) fn is_spared(yard: Address, number: u64, work: u32, ship: Address) -> bool {
    let is_spared = work == TAKES_APART && !ship.is_null() && is_a_players(ship);
    if let Some(task) = built::task_of(number).filter(|_| is_spared) {
        count(&SPARED);
        take_back(yard, task, number, key_at(yard).unwrap_or(0));
    }
    is_spared
}

/// `faction` is the true owner of `ship`, whatever flag it flies.
pub(super) fn belongs_to(ship: Address, faction: Address) -> bool {
    ship.offset(object::TRUE_OWNER).load_plain::<Address>() == faction
}

/// See `go`: the ship has an order about the yard's new task.
fn give(slot: u32, numbers: &Numbers, given: &Given, counts: [usize; 2], tick: u64) -> bool {
    let Some(wares) = HEARD.get(slot as usize).and_then(|own| own.with(given, counts)) else {
        count(&BROKEN);
        return false;
    };
    let [yard, ship] = [given.yard, given.ship].map(leave::runtime_of);
    let Some((yard_here, ship_here)) = leave::here(given.yard).zip(leave::here(given.ship)) else {
        lacks::tell(records::GIVEN, (slot, numbers), slot == view_points::local_slot_now());
        count(&MISSING);
        return false;
    };
    let [anchor, factions] = (Maker::of_x4(leave::runtime_of).tables)();
    let mut tables = [Table::new(), Table::new()];
    let mut own = Action([0; action::SIZE as usize / 8]);
    for ((table, wares), at) in tables.iter_mut().zip(wares.tables()).zip([action::AMMUNITION, action::UNITS])
    {
        let mut known = [(Address::NULL, 0); WARES];
        for (to, ware) in known.iter_mut().zip(wares) {
            let Some(entry) = values::entry(anchor, ware.name) else {
                count(&BROKEN);
                return false;
            };
            *to = (entry.offset(ware_tree_node::proposed::WARE).load_plain::<Address>(), ware.amount);
        }
        if !wares.is_empty() {
            let held = table.hold(known[..wares.len()].iter().copied());
            own.put(at, value::proposed::TYPE_TABLE, held.value() as u64);
        }
    }
    let (execute, places, how) = if given.is_apart {
        if given.whose != 0 {
            let Some(entry) = values::entry(factions, given.whose) else {
                count(&BROKEN);
                return false;
            };
            let faction = entry.offset(faction_tree_node::proposed::FACTION);
            own.put(recycle::FACTION, value::proposed::TYPE_FACTION, faction.value() as u64);
        }
        count(&RECYCLED);
        let places = [recycle::STATION, recycle::OBJECT, recycle::PRICE];
        (&recycle::function::EXECUTE, places, [recycle::IMMEDIATE, recycle::INTERNAL])
    } else {
        let places = [action::STATION, action::OBJECT, action::PRICE];
        (&action::function::EXECUTE, places, [action::IMMEDIATE, action::INTERNAL])
    };
    own.put(places[0], value::TYPE_COMPONENT, yard);
    own.put(places[1], value::TYPE_COMPONENT, ship);
    own.put(places[2], given.price[0] as u32, given.price[1]);
    for (at, is) in how.into_iter().zip(given.how) {
        if is {
            own.put(at, value::proposed::TYPE_INTEGER, 1);
        }
    }
    if !lacks::is_over(ship_here) {
        DID.add_to(lacks::what(slot, numbers), tick, yard_here);
    }
    let before = task_for(yard_here, ship);
    let work = || {
        let mut frame = Fresh::new(); // X4 only asks it for its name, for a line in its log
        let at = Address::new(own.0.as_ptr().expose_provenance());
        of_x4::<ExecuteFn>(execute)(at, 0, frame.at());
        0
    };
    let carried = CARRIED.get(slot as usize).filter(|_| !given.is_apart).and_then(|own| own.take(given.ship));
    let run = || match &carried {
        Some(told) => {
            count(&HAS);
            supplied::with(ship_here, told, &HAS_ELSE, work)
        }
        None => work(),
    };
    DOING.store(true, Relaxed);
    // What a player's own ship asks for is done as that player's, as its script does it.
    let is_players = faction_present::sim_enter(Opaque::of_value(ship_here.value()));
    guard::finally(
        || built::with_word(given.yard, tick, run),
        || {
            if is_players {
                faction_present::sim_leave();
            }
            DOING.store(false, Relaxed);
        },
    );
    let after = task_for(yard_here, ship);
    count(if after == before { &VOID } else { &MADE });
    // X4 makes no order where our copy of the ship has a hundred already: then it would never come for its things.
    // Without a new task there is nothing to look for, and how far the ship's orders are is not the same on every PC.
    let is_new = after != before;
    let has_order =
        is_new && orders::queue(ship_here).any(|own| own.offset(ORDERS_TASK).load_plain::<u64>() == after);
    ORDERLESS.fetch_add(u64::from(is_new && !has_order), Relaxed);
    let what = built::task_of(after).map_or(0, digest) ^ u64::from(has_order);
    SUM.store(built::more(SUM.load(Relaxed), given.ship, after, what), Relaxed);
    has_order
}

/// The number of the last task of `yard` that is about the object with runtime ID `ship`, 0: none.
pub(super) fn task_for(yard: Address, ship: u64) -> u64 {
    let list = yard.offset(container::proposed::BUILD_TASKS).load_plain::<Address>();
    if list.is_null() {
        return 0;
    }
    let [first, end] = list.load_plain::<[usize; 2]>();
    let is_its = |task: &u64| {
        built::task_of(*task).is_some_and(|own| own.offset(built::ABOUT).load_plain::<u64>() == ship)
    };
    (first..end).step_by(8).map(|at| Address::new(at).load_plain::<u64>()).rfind(is_its).unwrap_or(0)
}

/// One number for the task at `task`: when it was made, its price, and how many of each ware it is about.
fn digest(task: Address) -> u64 {
    let parts = task.offset(build_task::proposed::PARTS).load_plain::<u32>();
    let numbers = [build_task::proposed::ASKED_AT, build_task::proposed::PRICE]
        .map(|at| task.offset(at).load_plain::<u64>());
    let mut sum = built::more(0, u64::from(parts), numbers[0], numbers[1]);
    let loadout = task.offset(build_task::proposed::LOADOUT);
    for (part, vector) in [
        (build_task::proposed::AMMUNITION, ship_loadout::proposed::AMMUNITION),
        (build_task::proposed::UNITS, ship_loadout::proposed::UNITS),
    ] {
        let [first, end] = loadout.offset(vector).load_plain::<[usize; 2]>();
        for at in (first..end).step_by(ship_loadout::proposed::ENTRY as usize) {
            if parts & part != 0 {
                let least = Address::new(at).offset(ship_loadout::proposed::LEAST);
                sum = built::more(sum, u64::from(part), u64::from(least.load_plain::<u32>()), 0);
            }
        }
    }
    sum
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_gv_has", HAS.load(Relaxed));
    row.u64("sown_gv_has_else", HAS_ELSE.load(Relaxed));
}

/// The part of the `PERF_NEWER` row: the same on every PC.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_gv_recycles", RECYCLED.load(Relaxed));
    row.u64("sown_gv_sent_off", SENT_OFF.load(Relaxed));
    row.u64("sown_gv_owned", OWNED.load(Relaxed));
    row.u64("sown_gv_spared", SPARED.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_gv_twice", TWICE.load(Relaxed));
    row.u64("sown_gv_held", HELD.load(Relaxed));
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gv_told", TOLD.load(Relaxed));
    row.u64("sown_gv_done", DONE.load(Relaxed));
    row.u64("sown_gv_made", MADE.load(Relaxed));
    row.u64("sown_gv_void", VOID.load(Relaxed));
    row.u64("sown_gv_orderless", ORDERLESS.load(Relaxed));
    row.hex64("sown_gv_sum", SUM.load(Relaxed));
    row.u64("sown_gv_told_over", TOLD_OVER.load(Relaxed));
    row.u64("sown_gv_over", OVER.load(Relaxed));
    row.u64("sown_gv_late", LATE.load(Relaxed));
    row.u64("sown_gv_inward", INWARD.load(Relaxed));
    row.u64("sown_gv_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_gv_refused", REFUSED.load(Relaxed));
    row.u64("sown_gv_missing", MISSING.load(Relaxed));
    row.u64("sown_gv_apart", APART.load(Relaxed));
    row.u64("sown_gv_broken", BROKEN.load(Relaxed));
}

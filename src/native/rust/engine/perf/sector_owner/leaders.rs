//! A script of an owned sector gives a ship another leader, or takes it from its own: a wing whose leader has flown on
//! chooses a new one. X4 keeps who leads whom in both of them, and the leader may be in a sector every PC works out. Done
//! on the owner's PC alone it was told to nobody, and two or three ships of a game had another leader on the two PCs
//! afterwards (MEASURED in four games of five, all of them in wings whose leader had left the sector).
//! So X4's action finds no ship when the script comes to it. The owner works out what the script asks for, tells it
//! (`records`), and in the step of the record X4's own action does it on every PC, the owner's too, with constants in place
//! of the script's expressions. Until then the scripts of the owner's sectors get the answer X4 will give then, for they
//! look at once whether it has worked; the scripts every PC runs see what is. What X4 would refuse is told to nobody and
//! done by nobody. When a script every PC runs changes the leader meanwhile, that counts, as it does for a claim
//! (`claims`), and what was on its way is void.
//! A ship made while its sector had an owner, a drone above all, has no number all PCs share, but a name they all know once it
//! is told (`leave::key_told`). It was taken for one only this PC has, so X4 gave it its leader here alone and nobody was told.
//! MEASURED in near12-shots (0512): 15 such on player 1's PC (`sown_ld_strangers`), none on the other's. Behind the opening of
//! their sector the scripts of its station went over more ships there, and twelve steps later one PC alone made a group and
//! ordered an attack with it; that this hangs on those ships is INFERENCE. `sown_ld_by_name` counts those that are told now.
//! One nobody was told of yet goes with its leader in the record of its making (`launched`).
//! Not covered: a list of a leader's ships does not name the new one before the step of the record.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::assignment_table::proposed as table;
use x4::data::controllable::proposed as controllable;
use x4::data::controllable::proposed::function as asks;
use x4::data::r#macro::proposed::function::PROPERTIES;
use x4::data::macro_properties::proposed as kind;
use x4::data::script_ask::proposed::function as evaluates;
use x4::data::set_object_commander_action::proposed as action;
use x4::data::{component, faction_tree_node, value};
use x4::facts::{CFn, Function};
use x4::{Address, Cell, Row, gate, guard, image, lockstep, registry, require};

use super::claims::Commons;
use super::commands::{Runs, runs};
use super::events::count;
use super::records::{self, Numbers};
use super::{hands, lacks, leave, values};
use crate::determinism::attention::view_points;

/// X4's question which object an expression names: the expression, where the answer goes, the frame and two more.
type ObjectFn = extern "C" fn(Address, Address, usize, usize, usize) -> Address;
/// Its question for an assignment: the expression, the frame.
type AssignmentFn = extern "C" fn(Address, usize) -> Address;
/// Its question for a whole number.
type NumberFn = extern "C" fn(Address, usize) -> u32;
/// Its question for yes or no, and what counts without an expression.
type FlagFn = extern "C" fn(Address, usize, u32) -> u8;
/// X4's action: the action, the state of the script, the frame.
type ExecuteFn = extern "C" fn(Address, usize, Address);
/// `.commander` of an object: where the answer goes, which is the result.
pub(super) type LeaderFn = extern "C" fn(Address, Address) -> Address;
/// The properties of a kind of object, from its macro.
type KindFn = extern "C" fn(Address) -> Address;
/// `.assignment` of an object.
pub(super) type RoleFn = extern "C" fn(Address) -> Address;
/// The leader can have the ship for an assignment.
type HaveFn = extern "C" fn(Address, Address, Address) -> u8;
/// The leader has the group, and can have the ship in it.
type JoinFn = extern "C" fn(Address, u32, Address) -> u8;
/// The ship can follow the leader.
type FollowFn = extern "C" fn(Address, Address, u8) -> u8;
/// The ship has no leader any longer.
type LeaveFn = extern "C" fn(Address, u8, u8);

/// What of X4's is called here, but for `PROPERTIES`, of which only the place is known.
const CALLED: [&Function; 11] = [
    &action::function::EXECUTE,
    &evaluates::OBJECT,
    &evaluates::ASSIGNMENT,
    &evaluates::NUMBER,
    &evaluates::FLAG,
    &asks::COMMANDER,
    &asks::ASSIGNMENT_OF,
    &asks::CAN_HAVE,
    &asks::CAN_JOIN,
    &asks::CAN_FOLLOW,
    &asks::LEAVE_COMMANDER,
];

/// They are those we know.
pub(super) fn known() -> bool {
    CALLED.into_iter().all(require::pin_ok) && image::mapped(PROPERTIES.rva)
}

/// `function` of X4 as `F`.
fn of_x4<F: CFn>(function: &'static Function) -> F {
    function.as_c_fn::<F>()
}

/// Ships with something on their way at one time, at most.
const OPEN: usize = 256;
/// What the scripts all PCs run did last: more than they do in the steps a record is on its way.
const COMMON: usize = 256;
/// A record's number of a group, when the script names one.
const GROUP: u64 = 0x100;
/// The random word's domain of `SUM`, "X4LLEADS".
const DOMAIN: u64 = 0x5834_4c4c_4541_4453;

/// What a script asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Change {
    /// The portable key of the ship,
    pub(super) ship: u64,
    /// and of its new leader, 0: none.
    pub(super) leader: u64,
    /// X4's hash of the name of its assignment, 0: the script names none.
    pub(super) assignment: u64,
    /// The number of its group, when the script names that and no assignment.
    pub(super) group: Option<u32>,
    /// X4's fleet lists hear of it.
    pub(super) is_heard: bool,
    /// The step of the script.
    pub(super) tick: u64,
    /// Whose the ship was then (`hands`).
    pub(super) whose: u64,
}

impl Change {
    /// As a record.
    pub(super) fn numbers(&self) -> Numbers {
        let group = self.group.map_or(0, |group| GROUP | u64::from(group));
        [self.ship, self.leader, self.assignment, group, u64::from(self.is_heard), self.tick, 0, self.whose]
    }

    /// From one.
    pub(super) fn of(numbers: &Numbers) -> Self {
        let [ship, leader, assignment, group, is_heard, tick, _, whose] = *numbers;
        let group = (group & GROUP != 0).then_some((group & !GROUP) as u32);
        Self { ship, leader, assignment, group, is_heard: is_heard != 0, tick, whose }
    }
}

/// The words of X4's action, up to its last expression.
const WORDS: usize = (action::INFORM + size_of::<values::Fresh>()) / size_of::<u64>();

/// X4's action, as far as X4 reads it to do it. An expression that is a value itself stands for that value.
#[repr(C, align(16))]
pub(super) struct Action(pub(super) [u64; WORDS]);

impl Action {
    /// One that sets a leader, or takes it.
    pub(super) fn new(sets: bool) -> Self {
        let mut own = Self([0; WORDS]);
        own.0[action::KIND / size_of::<u64>()] = u64::from(if sets { action::SETS } else { action::TAKES });
        own
    }

    /// Its expression at `place` is a value of type `kind`.
    pub(super) fn set(&mut self, place: usize, kind: u32, payload: u64) {
        self.0[place / size_of::<u64>()] = u64::from(kind);
        self.0[(place + value::SCRIPT_VALUE_PAYLOAD) / size_of::<u64>()] = payload;
    }

    /// Where it stands.
    fn at(&self) -> Address {
        Address::new(self.0.as_ptr().expose_provenance())
    }
}

/// Who leads a ship, for the scripts of its owner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Answer {
    /// The runtime ID of its leader, 0: none.
    pub(super) leader: u64,
    /// Its assignment, by address, 0: none.
    pub(super) assignment: usize,
}

/// A ship that is to get another leader.
#[derive(Clone, Copy, Default)]
struct Open {
    /// Its portable key.
    ship: u64,
    /// What it will have when all its records are done.
    answer: Answer,
    /// The step of the first of them.
    since: u64,
    /// How many are to come.
    left: u32,
}

/// All of these.
pub(super) struct Opens<const N: usize> {
    /// The first `count` are in use.
    all: [Cell<Open>; N],
    /// How many.
    count: AtomicUsize,
}

impl<const N: usize> Opens<N> {
    /// None.
    pub(super) const fn new() -> Self {
        const NOTHING: Open =
            Open { ship: 0, answer: Answer { leader: 0, assignment: 0 }, since: 0, left: 0 };
        Self { all: [const { Cell::new(NOTHING) }; N], count: AtomicUsize::new(0) }
    }

    /// Nothing is on its way.
    pub(super) fn is_empty(&self) -> bool {
        self.count.load(Relaxed) == 0
    }

    /// The place of `ship`.
    fn place(&self, ship: u64) -> Option<usize> {
        self.all[..self.count.load(Relaxed)].iter().position(|own| own.get().ship == ship)
    }

    /// What `ship` will have; None: what it has.
    pub(super) fn of(&self, ship: u64) -> Option<Answer> {
        self.place(ship).map(|at| self.all[at].get().answer)
    }

    /// In step `tick` a script has asked for `answer`, and it is told. False: no room.
    pub(super) fn add(&self, ship: u64, answer: Answer, tick: u64) -> bool {
        if let Some(at) = self.place(ship) {
            let own = self.all[at].get();
            self.all[at].set(Open { answer, left: own.left + 1, ..own });
            return true;
        }
        let count = self.count.load(Relaxed);
        let Some(free) = self.all.get(count) else {
            return false;
        };
        free.set(Open { ship, answer, since: tick, left: 1 });
        self.count.store(count + 1, Relaxed);
        true
    }

    /// The record of what a script asked for in step `tick` is here.
    pub(super) fn done(&self, ship: u64, tick: u64) {
        let Some(at) = self.place(ship).filter(|&at| tick >= self.all[at].get().since) else {
            return; // one that was void when the next one began
        };
        let own = self.all[at].get();
        if own.left <= 1 {
            self.remove(ship);
        } else {
            self.all[at].set(Open { left: own.left - 1, ..own });
        }
    }

    /// Nothing of `ship` is on its way any longer.
    pub(super) fn remove(&self, ship: u64) {
        if let Some(at) = self.place(ship) {
            let last = self.count.load(Relaxed) - 1;
            self.all[at].set(self.all[last].get());
            self.count.store(last, Relaxed);
        }
    }

    /// None.
    fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// This PC's.
static ON_ITS_WAY: Opens<OPEN> = Opens::new();
/// Every PC's; whether it was a claim says nothing here.
static DONE_BY_ALL: Commons<COMMON> = Commons::new();
/// What X4's action does now is a record's.
static RECORD: AtomicBool = AtomicBool::new(false);

/// Changes this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Of these, those of a ship that was made while its sector had an owner.
static BY_NAME: AtomicU64 = AtomicU64::new(0);
/// Changes X4 would have refused: nobody does them, as in X4 alone. No fault, so the row has no word for them
/// that the log takes for one.
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC;
static DONE: AtomicU64 = AtomicU64::new(0);
/// of these, those that were void,
static VOID: AtomicU64 = AtomicU64::new(0);
/// and those whose ship, leader or assignment is not here: every PC hears of it (`lacks`).
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Those X4 did not do though everything is here, told in the same way.
static UNDONE: AtomicU64 = AtomicU64::new(0);
/// Changes done here that another PC could not do. More than 0: out of step.
static APART: AtomicU64 = AtomicU64::new(0);
/// Changes of scripts every PC runs.
static BY_ALL: AtomicU64 = AtomicU64::new(0);
/// Only this PC has the ship or its new leader: X4 does it at once, and nobody is told.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Questions answered with what is on its way.
static ANSWERS: AtomicU64 = AtomicU64::new(0);
/// No room to remember what was asked for: the scripts see what is.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Made of what every record left behind, and of what scripts every PC runs changed: the same number everywhere.
static SUM: AtomicU64 = AtomicU64::new(0);

/// The changes this PC has done.
static DID: lacks::Did<{ lacks::CHANGES }> = lacks::Did::new();

/// How often a ship has another leader on this PC than on another. More than 0: out of step.
pub(super) fn lost() -> u64 {
    APART.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    DID.clear();
    APART.store(0, Relaxed);
    ON_ITS_WAY.clear();
    DONE_BY_ALL.clear();
    RECORD.store(false, Relaxed);
    SUM.store(0, Relaxed);
}

/// X4's action that runs now is a record's: every PC does it.
pub(super) fn is_doing() -> bool {
    RECORD.load(Relaxed)
}

/// The portable key of the object at `object`; None: it has none, or only this PC has it.
fn key_at(object: Address) -> Option<u64> {
    object.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_of)
}

/// The name of the object at `object` for what this PC tells now (`leave::key_told`); None: only this PC has it.
fn name_at(object: Address) -> Option<u64> {
    object.offset(component::RUNTIME_ID.offset).read::<u64>().and_then(leave::key_told)
}

/// Who leads the object at `object` on this PC, NULL: nobody.
pub(super) fn leader_of(object: Address) -> Address {
    let mut own = values::Fresh::new();
    let to = own.at();
    of_x4::<LeaderFn>(&asks::COMMANDER)(object, to);
    to.load_plain::<Address>()
}

/// X4's hash of the name of `assignment`, 0: none. An assignment stands in its node of the table's tree.
pub(super) fn name_of(assignment: Address) -> u64 {
    if assignment.is_null() {
        return 0;
    }
    let node = Address::new(assignment.value() - table::NODE_VALUE as usize);
    node.offset(faction_tree_node::proposed::KEY).load_plain::<u64>()
}

/// The assignment whose name has this hash, in the tree below `anchor`.
pub(super) fn named(anchor: Address, name: u64) -> Option<Address> {
    values::entry(anchor, name).map(|node| node.offset(table::NODE_VALUE as usize))
}

/// The assignment of the group `group` of the leader at `leader`, NULL: none.
pub(super) fn role_in(leader: Address, group: u32) -> Address {
    let groups = leader.offset(controllable::GROUPS).load_plain::<Address>();
    if groups.is_null() || !(1..controllable::GROUP_COUNT).contains(&group) {
        return Address::NULL;
    }
    let own = groups.offset(group as usize * controllable::GROUP_BYTES as usize);
    own.offset(controllable::GROUP_ASSIGNMENT as usize).load_plain::<Address>()
}

/// One number for a ship or station with the key `key`: who leads it (its key, 0: nobody), as what, and the roles of the
/// groups of its own followers, by their names.
pub(super) fn sum_of(key: u64, leader: u64, role: u64, groups: impl Iterator<Item = u64>) -> u64 {
    [leader, role].into_iter().chain(groups).fold(lockstep::mix(key), |sum, own| lockstep::mix(sum ^ own))
}

/// See `sum_of`: the ships and stations with these runtime IDs, in whatever order. One that is not here counts nothing.
pub(super) fn sum(runtimes: impl Iterator<Item = u64>) -> u64 {
    let each = |runtime| {
        let object = registry::find(runtime).map(Address::of)?;
        let leader = leader_of(object);
        let role = of_x4::<RoleFn>(&asks::ASSIGNMENT_OF)(object);
        let groups = (1..controllable::GROUP_COUNT).map(|group| name_of(role_in(object, group)));
        let leader = if leader.is_null() { 0 } else { key_at(leader).unwrap_or(0) };
        Some(sum_of(leave::key_of(runtime)?, leader, name_of(role), groups))
    };
    runtimes.filter_map(each).fold(0, u64::wrapping_add)
}

/// The leader at `leader` has a group with this assignment, or one that is free for it. No assignment needs none.
pub(super) fn has_room(leader: Address, role: Address) -> bool {
    let groups = leader.offset(controllable::GROUPS).load_plain::<Address>();
    let fits = |own: Address| own.is_null() || own.value() == role.value();
    groups.is_null()
        || role.is_null()
        || (1..controllable::GROUP_COUNT).any(|group| fits(role_in(leader, group)))
}

/// The assignment X4 gives the ship at `ship` with the leader at `leader` when the script names none.
fn usual_role(leader: Address, ship: Address) -> Address {
    let own = ship.offset(component::MACRO).load_plain::<Address>();
    let own = of_x4::<KindFn>(&PROPERTIES)(own);
    let marks = [kind::FOLLOWS_WITHOUT_ROLE, kind::FOLLOWS_WITHOUT_ROLE_TOO];
    if marks.into_iter().any(|mark| own.offset(mark).load_plain::<u8>() != 0) {
        return Address::NULL;
    }
    let slot = leader.load_plain::<Address>().offset(controllable::slot::DEFAULT_ASSIGNMENT.offset());
    slot.load_plain::<Address>().as_c_fn::<RoleFn>().map_or(Address::NULL, |usual| usual(leader))
}

/// Note for `SUM` who leads `ship`, and as what, on every PC.
fn note(ship: u64, leader: u64, assignment: u64) {
    let sum = lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), ship, leader, assignment, 0);
    SUM.store(sum, Relaxed);
}

/// X4's action that sets or takes a leader has found the ship at `ship` by the expression at `expression`, in `frame`.
/// True: X4 must find none.
pub(super) fn is_late(expression: usize, frame: usize, ship: Address) -> bool {
    let is_ours = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_ours || is_doing() || ship.is_null() {
        return false;
    }
    let key = name_at(ship);
    match (runs(), key) {
        (Runs::Elsewhere, _) => true, // the owner's script does it, and tells
        (Runs::Everyone, Some(key)) => {
            count(&BY_ALL);
            ON_ITS_WAY.remove(key);
            DONE_BY_ALL.add(key, gate::tick(), true);
            note(key, 0, 0);
            false
        }
        (Runs::Everyone, None) => false,
        (Runs::Here, Some(key)) => tell(Address::new(expression - action::OBJECT), frame, ship, key),
        (Runs::Here, None) => {
            count(&STRANGERS);
            false
        }
    }
}

/// A script that runs on this PC alone does X4's action at `own` in `frame`, for the ship at `ship`. True: it is told, or
/// refused, and X4 does nothing now.
fn tell(own: Address, frame: usize, ship: Address, key: u64) -> bool {
    let tick = gate::tick();
    let (change, answer) = if own.offset(action::KIND).load_plain::<u32>() == action::TAKES {
        let is_led = match ON_ITS_WAY.of(key) {
            Some(answer) => answer.leader != 0,
            None => !leader_of(ship).is_null(),
        };
        if !is_led {
            return true; // nor does X4 do anything
        }
        let whose = hands::whose(ship);
        (Change { ship: key, tick, is_heard: true, whose, ..Change::default() }, Answer::default())
    } else {
        let mut leader = values::Fresh::new();
        let to = leader.at();
        of_x4::<ObjectFn>(&evaluates::OBJECT)(own.offset(action::COMMANDER), to, frame, 0, 0);
        let leader = to.load_plain::<Address>();
        if leader.is_null() {
            return true; // nor does X4
        }
        let Some(leader_key) = name_at(leader) else {
            count(&STRANGERS);
            return false;
        };
        let is_given = |place: usize| own.offset(place).load_plain::<u32>() != 0;
        let role = is_given(action::ASSIGNMENT)
            .then(|| of_x4::<AssignmentFn>(&evaluates::ASSIGNMENT)(own.offset(action::ASSIGNMENT), frame));
        let group = (role.is_none() && is_given(action::GROUP))
            .then(|| of_x4::<NumberFn>(&evaluates::NUMBER)(own.offset(action::GROUP), frame));
        let gets = match (role, group) {
            (_, Some(group)) => role_in(leader, group),
            (Some(role), None) if !role.is_null() => role,
            _ => usual_role(leader, ship),
        };
        if !lets(leader, ship, role, group) || group.is_none() && !has_room(leader, gets) {
            count(&REFUSED);
            return true;
        }
        let change = Change {
            ship: key,
            leader: leader_key,
            assignment: name_of(role.unwrap_or(Address::NULL)),
            group,
            is_heard: of_x4::<FlagFn>(&evaluates::FLAG)(own.offset(action::INFORM), frame, 1) != 0,
            tick,
            whose: hands::whose(ship),
        };
        let leader = leader.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        (change, Answer { leader, assignment: gets.value() })
    };
    if records::tell(records::LEADER, &change.numbers()) {
        count(&TOLD);
        BY_NAME.fetch_add(key_at(ship).is_none().into(), Relaxed);
        if !ON_ITS_WAY.add(key, answer, tick) {
            count(&FULL);
        }
    }
    true
}

/// X4 would let the ship at `ship` follow the one at `leader`, with this assignment or in this group.
fn lets(leader: Address, ship: Address, role: Option<Address>, group: Option<u32>) -> bool {
    let fits = match (role, group) {
        (Some(role), _) => of_x4::<HaveFn>(&asks::CAN_HAVE)(leader, ship, role) != 0,
        (None, Some(group)) => of_x4::<JoinFn>(&asks::CAN_JOIN)(leader, group, ship) != 0,
        (None, None) => true,
    };
    fits && (leader_of(ship).value() == leader.value()
        || of_x4::<FollowFn>(&asks::CAN_FOLLOW)(leader, ship, 0) != 0)
}

/// What is on its way for the object at `object`, when a script of this PC's own sectors asks.
fn answer(object: Address) -> Option<Answer> {
    if ON_ITS_WAY.is_empty() || object.is_null() || !gate::on_frame_thread() || runs() != Runs::Here {
        return None;
    }
    let runtime = object.offset(component::RUNTIME_ID.offset).read::<u64>();
    let own = runtime.and_then(leave::key_by_all).and_then(|key| ON_ITS_WAY.of(key));
    if own.is_some() {
        count(&ANSWERS);
    }
    own
}

/// A script asks for `.commander` of the object at `object`.
pub(super) extern "C" fn on_leader(object: Address, to: Address) -> Address {
    let place = of_x4::<LeaderFn>(&asks::COMMANDER)(object, to);
    if let Some(own) = answer(object) {
        place.store_plain::<Address>(registry::find(own.leader).map_or(Address::NULL, Address::of));
    }
    place
}

/// A script asks for `.assignment` of the object at `object`.
pub(super) extern "C" fn on_role(object: Address) -> Address {
    match answer(object) {
        Some(own) => Address::new(own.assignment),
        None => of_x4::<RoleFn>(&asks::ASSIGNMENT_OF)(object),
    }
}

/// Every PC: do the record of what a script of slot `slot` asked for.
pub(super) fn go(slot: u32, _: u8, numbers: &Numbers) {
    let change = Change::of(numbers);
    if lacks::is_lacking(numbers) {
        if DID.has(lacks::what(slot, numbers), change.tick) {
            count(&APART);
        }
        return;
    }
    count(&DONE);
    let is_own = slot == view_points::local_slot_now();
    if is_own {
        ON_ITS_WAY.done(change.ship, change.tick);
    }
    let has_changed = |ship| hands::has_changed(hands::Takes::Leader, change.ship, ship, change.whose);
    if DONE_BY_ALL.since(change.ship, change.tick).is_some()
        || leave::here(change.ship).is_some_and(has_changed)
    {
        count(&VOID);
    } else if is_over(&change) {
        // Nothing to do and nothing to tell: it is gone on every PC soon.
    } else if put(&change).is_none() {
        count(&MISSING);
        lacks::tell(records::LEADER, (slot, numbers), is_own);
    } else if is_so(&change) {
        DID.add(lacks::what(slot, numbers), change.tick);
    } else {
        count(&UNDONE);
        // Also when this PC's own script asked: the others may have done it.
        lacks::tell(records::LEADER, (slot, numbers), false);
    }
    let Some(ship) = leave::here(change.ship).filter(|&ship| !registry::is_dead(ship)) else {
        return note(change.ship, 0, 0);
    };
    let leader = Some(leader_of(ship)).filter(|leader| !leader.is_null()).and_then(key_at);
    let role = of_x4::<RoleFn>(&asks::ASSIGNMENT_OF)(ship);
    note(change.ship, leader.unwrap_or(0), name_of(role));
}

/// X4's action does it. None: something of it is not here.
fn put(change: &Change) -> Option<()> {
    let object = |key: u64| {
        Some(leave::runtime_of(key)).filter(|&runtime| runtime != 0 && registry::find(runtime).is_some())
    };
    let mut own = Action::new(change.leader != 0);
    own.set(action::OBJECT, value::TYPE_COMPONENT, object(change.ship)?);
    if change.leader != 0 {
        own.set(action::COMMANDER, value::TYPE_COMPONENT, object(change.leader)?);
        own.set(action::INFORM, value::proposed::TYPE_INTEGER, u64::from(change.is_heard));
    }
    if change.assignment != 0 {
        let anchor = image::load_global(&table::global::INSTANCE).offset(table::TREE_ANCHOR as usize);
        let role = named(anchor, change.assignment)?;
        own.set(action::ASSIGNMENT, value::proposed::TYPE_ASSIGNMENT, role.value() as u64);
    } else if let Some(group) = change.group {
        own.set(action::GROUP, value::proposed::TYPE_INTEGER, u64::from(group));
    }
    RECORD.store(true, Relaxed);
    // X4 asks the frame whose script this is when it writes in its log that an object is no ship or station any longer:
    // without one it ends there (MEASURED: p73-land-seat, step 2,585).
    let mut frame = values::Fresh::new();
    guard::finally(
        || of_x4::<ExecuteFn>(&action::function::EXECUTE)(own.at(), 0, frame.at()),
        || RECORD.store(false, Relaxed),
    );
    Some(())
}

/// X4 has ended the ship of `change` or its new leader here, and still finds it (`lacks::is_over`).
fn is_over(change: &Change) -> bool {
    [change.ship, change.leader].into_iter().filter_map(leave::here).any(lacks::is_over)
}

/// The ship of `change` has the leader now that it was to get, and the assignment. X4's action asks the leader itself
/// whether it has the group and room there, and leaves everything as it is when not.
fn is_so(change: &Change) -> bool {
    let leader = leave::here(change.leader).unwrap_or(Address::NULL);
    let role = |ship| name_of(of_x4::<RoleFn>(&asks::ASSIGNMENT_OF)(ship));
    leave::here(change.ship).is_some_and(|ship| {
        leader_of(ship).value() == leader.value()
            && (change.assignment == 0 || role(ship) == change.assignment)
    })
}

/// The runtime ID of who leads the ship at `ship`, 0: nobody. X4 notes it in a claim.
pub(super) fn leader_id(ship: Address) -> u64 {
    let leader = leader_of(ship);
    if leader.is_null() { 0 } else { leader.offset(component::RUNTIME_ID.offset).load_plain::<u64>() }
}

/// The ship at `ship` has no leader any longer, as when X4 lets a claimed ship go; its leader hears of it.
pub(super) fn leave(ship: Address) {
    of_x4::<LeaveFn>(&asks::LEAVE_COMMANDER)(ship, 0, 1);
}

/// The part of the PERF_HANDS row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_ld_by_name", BY_NAME.load(Relaxed));
    row.u64("sown_ld_ended", lacks::ended());
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ld_told", &TOLD),
        ("sown_ld_as_x4", &REFUSED),
        ("sown_ld_done", &DONE),
        ("sown_ld_void", &VOID),
        ("sown_ld_missing", &MISSING),
        ("sown_ld_undone", &UNDONE),
        ("sown_ld_apart", &APART),
        ("sown_ld_by_all", &BY_ALL),
        ("sown_ld_strangers", &STRANGERS),
        ("sown_ld_answers", &ANSWERS),
        ("sown_ld_full", &FULL),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_ld_sum", SUM.load(Relaxed));
}

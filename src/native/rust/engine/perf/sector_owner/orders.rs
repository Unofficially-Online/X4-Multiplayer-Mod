//! The orders of a ship that crosses out of an owned sector. Its scripts ran on the owner alone, so the queue of the
//! ship, what it does without an order, and what its orders have noted down are old on the other PCs. The owner sends
//! them with the crossing; every PC, the owner too, takes the ship's orders away and makes them anew, between the end of
//! its pilot's scripts and their new start. So the queues are not compared and mended: they are made in one way.
//! An order made anew is the same order: it keeps its number, by which missions know it, and nobody hears that the old
//! one was called off. One the owner's scripts gave has a number no other PC knows; it gets a new one, the same on all.
//! A trade belongs to more than its order (`trade`): it is taken out of the old order and put into the new one.
//! WHAT IS GONE COUNTS AS NOTHING WHERE THE PCS COMPARE ORDERS (`is_gone`). X4 leaves the number of a target in an order's list when the
//! target ends, and a name of ours outlives its object. A PC that is told such an order finds no object by that name and has
//! nothing in its place. MEASURED (yardmaimed-0595w14-1 and -2, both logs, and both saves of the first): a fighting drone's order to
//! attack named eight turrets and engines of a big ship that had been shot off on both PCs, on its owner's by their numbers and as
//! nothing on the other, so all eight looks at its sector found that drone otherwise in this, no put could help, and it opened loud. X4's script asks each
//! of them only whether it can be attacked. Each PC leaves out what has ended there and no more: what one PC still has, and the
//! other not, is otherwise as before. Not left out: a rock or what hangs on it, which goes back into its field on one PC alone, what came
//! with the save, whose number all PCs know for good, and what a pilot's scripts keep in mind.
//! WHO IS DEAD MAY STILL BE FOUND. X4 finds an object by its number as long as anybody holds it, and an explosion or a message of
//! one PC can hold what was shot off for minutes (`dead_objects`). MEASURED (born642-0595wsp9h, both logs): the same drone opened its
//! sector loud again in 4,745, and nothing had been left out on either PC (`sown_or_gone` 0). INFERENCE: its owner's X4 still found
//! the turrets, for the other two questions of `is_gone` are answered with yes. So whoever is dead and off the world has ended here,
//! too, as for every script on every PC. `sown_or_gone_held`, each PC's own: how often one was left out that X4 still found; above 0
//! that is so, and this half was needed and stands.
//! `X4MP_GONE_IS_NOTHING=0`, the host's, as before. `sown_or_gone`, each PC's own: how often one was left out; above 0 this was needed and
//! stands. `sown_or_gone_last`: the last one's key and the kind of the order, `-` for one that was left out as a whole (`Fate::Lone`).
//! NOT MENDED: behind the opening the old owner's order still has the dead numbers, and the others' nothing. A script that asks whether
//! there is anything in such a place, and not only what it can do with it, hears another answer on one PC: the kind says which.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{ai_order, component, controllable, order, std_string, value, value_vector};
use x4::{Address, Cell, Row, gate, lockstep, registry, require};

use super::called_off::{self, Kind};
use super::events::{Kinds, uncounted};
use super::trade::sites;
use super::values::{self, Maker, Reader, VALUE, Writer};
use super::wanted::x4s;
use super::{
    Decides, asks, boards, bound_for, decides, failed, leave, lent, local, newer, numbers, order_names,
    pilot, points, rests, sent_out, trade, travel, turns,
};
use crate::determinism::creation::{dead_objects, world_created};

/// See the file's head.
const GONE: &CStr = c"X4MP_GONE_IS_NOTHING";
/// Words of one ship's orders, at most: a busy trader has some 200.
const ROOM: usize = 1 << 14;
/// Orders of one ship, at most.
const ORDERS: u32 = 64;
/// Parameters of one order, at most: X4's largest has 70.
const PARAMETERS: u32 = 256;
/// Letters of an order's name, at most.
const NAME: usize = 64;
/// The line of answers that names an order whose script has left it before it was done: no property has this number.
const LEFT_EARLY: u32 = 0x4001;
/// The same for the orders of a ship that were made anew, with their sum: the ship one PC has other orders of shows there.
const MADE_ANEW: u32 = 0x4002;
/// No order of the queue is done again and again.
const NO_LOOP: u64 = u64::MAX;

/// An order's states: ready to run,
pub(super) const READY: u32 = 4;
/// ending, or later: its script has nothing more to do.
pub(super) const ENDING: u32 = 7;
/// One whose ship must not be taken away from what it does: a trader sets it just before its goods move.
const CRITICAL: u32 = 6;
/// In the word behind a written order's state, above its two turns: it has come to such a point. The state does not say so, for
/// it is made as one that is ready, and its script begins anew.
const AT_CRITICAL: u32 = 1 << 16;
/// In the same word: it is marked as one that has failed (`ai_order::proposed::FAILED`). See `is_marked`.
const HAS_FAILED: u32 = 1 << 17;
/// From this bit of that word on: the state it has, when it is told to be shown (`shown`); 0: it is not.
const SHOWN: u32 = 20;
/// The order a ship carries a promised deal out with.
const TRADES: &[u8] = b"TradePerform";
/// The order a ship takes a big wreck apart with; the wreck is its first parameter.
const CRUSHES: &[u8] = b"SalvageCrush";

/// `CREATE_ORDER`: at the end of the queue,
pub(super) const LAST: u32 = 0;
/// or what the ship does without an order.
pub(super) const DEFAULT: u32 = 3;

/// How a parameter is sent: X4's own first value stays,
const AS_MADE: u32 = 0;
/// a value follows,
const SENT: u32 = 1;
/// it is the order's own trade,
const OWN_TRADE: u32 = 2;
/// the order's own build task,
const OWN_TASK: u32 = 3;
/// an order of the same ship, by its place among those that are sent, the default one behind the queue's,
const OWN_ORDER: u32 = 4;
/// any other order, by its number, which all PCs share,
const OTHER_ORDER: u32 = 5;
/// or a trade that is not the order's own, by its name.
const OTHER_TRADE: u32 = 6;

/// The type of a value that names a deal, by its number. X4 itself writes such a value as "trade" (0xcc3180), and an order's
/// parameters are of no other type that means one. Taken for 0x11, X4's context of an order, no trade order got its deal
/// back at a hand-over: its pilot, who asks that parameter first, found no deal and undocked with the full hold (MEASURED:
/// 1,181 of 1,323 orders in the save behind a hand-over, s73-busy).
const DEAL: u32 = 0xb;
/// The same for an order, by its number.
const AN_ORDER: u32 = 0x10;
/// Parameters of one ship's orders that name an order of its own, at most: `ORDERS` trades have four each.
const LINKS: usize = 4 * ORDERS as usize;

/// The name of an order as X4 takes it: where its letters are and how many. X4 reads both at once, and only from an
/// address that divides by 16: anywhere else it crashes.
#[repr(C, align(16))]
pub(super) struct Called([usize; 2]);

impl Called {
    /// These letters, which stay where they are.
    pub(super) fn of(letters: &[u8]) -> Self {
        Self([letters.as_ptr() as usize, letters.len()])
    }

    /// Where X4 reads it.
    pub(super) fn at(&self) -> *const Self {
        self.0.as_ptr().cast()
    }
}

/// (ship, the name, where, override).
pub(super) type CreateFn = extern "C" fn(Address, *const Called, u32, u8) -> Address;
/// (ship, 0, 0): all of them. The second not 0: only those with a trade; the third: only those that went in front.
pub(super) type RemoveAllFn = extern "C" fn(Address, u8, u8) -> u64;
/// (ship, the order, 0, 0, 0). X4 writes into the place of the fifth before it does anything else. That place is on the stack
/// of who calls: called with four, X4 took half an address away from us there (MEASURED: 0475 crashed at its first told turn).
pub(super) type RemoveFn = extern "C" fn(Address, Address, u8, u64, u32) -> u64;
/// (the order, 1: its script did not come to its end).
pub(super) type CalledOffFn = extern "C" fn(Address, u8);
/// `CalledOffFn`: X4 tells everybody that an order was called off.
pub(super) const CALLED_OFF: u32 = 0x107_a2b0;
/// (value).
pub(super) type ReleaseFn = extern "C" fn(Address);

/// See `GONE`.
static LEAVES_GONE: AtomicBool = AtomicBool::new(true);
/// Objects that have ended here, left out of what the PCs compare,
static GONE_OUT: AtomicU64 = AtomicU64::new(0);
/// Those of them that X4 still found. See the file's head.
static GONE_HELD: AtomicU64 = AtomicU64::new(0);
/// the key of the last one,
static GONE_LAST: AtomicU64 = AtomicU64::new(0);
/// and the kind of its order, zeros behind it.
static GONE_IN: Cell<[u8; NAME]> = Cell::new([0; NAME]);
/// Plans of mines and towers (`lent`) that went with the orders of this PC's own ships.
static PLANS: AtomicU64 = AtomicU64::new(0);
/// Types of the values in lists, and of the things only this PC has, that went as "nothing" with the orders of this PC's own
/// ships.
static REFUSED: Kinds = Kinds::new();
/// The words of the ship that is written, on the frame thread.
static WORDS: [Cell<u32>; ROOM] = [const { Cell::new(0) }; ROOM];
/// One number for the orders of the ships made anew, as they are then: the same on every PC.
static AFTER: AtomicU64 = AtomicU64::new(0);
/// Orders of this PC's own ships that were not sent because their goods move: the deal goes on without the order.
static RUNNING: AtomicU64 = AtomicU64::new(0);
/// Orders of this PC's own ships that were not sent because they are done.
static OVER: AtomicU64 = AtomicU64::new(0);
/// Orders of this PC's own ships that were not sent because no other PC has the wreck they are about.
static LONE: AtomicU64 = AtomicU64::new(0);
/// Orders that were sent and not made, for their goods began to move while the list was on its way: the same on every PC.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Which ships', and in which step: the same on every PC.
static MOVED_SUM: AtomicU64 = AtomicU64::new(0);
/// Ships a player flies whose orders were made anew when they crossed or were put (`pilot::Pilots`): the same on every PC.
static FLOWN: AtomicU64 = AtomicU64::new(0);
/// Those of them that had other orders before, or whose pilot kept something else in mind: each PC's own. On the PC that
/// told them it is one only when an order got its number for all PCs.
static FLOWN_OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Orders made anew that their owner had marked as failed: the same on every PC.
static MARKED: AtomicU64 = AtomicU64::new(0);
/// Orders made anew that kept their number and were marked otherwise here than at their owner: each PC's own.
static MARKED_OTHERWISE: AtomicU64 = AtomicU64::new(0);
/// Parameters that name an order of the same ship, and do so again: the same on every PC.
static LINKED: AtomicU64 = AtomicU64::new(0);
/// Ships made anew, on every PC the same.
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// Their orders.
static MADE: AtomicU64 = AtomicU64::new(0);
/// Those that kept their number,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// got a new one, on every PC the same,
static RENAMED: AtomicU64 = AtomicU64::new(0);
/// or got one of this PC's own, as no order here had the number the owner named: a mission that asks for it hears another
/// answer here.
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// The last of these: the step, the ship and the number its owner named. On this PC that order had ended before.
static NAMELESS_BY: [Cell<(u64, u64, u64)>; NAMELESS_KEPT] = [const { Cell::new((0, 0, 0)) }; NAMELESS_KEPT];
/// How many of them.
const NAMELESS_KEPT: usize = 4;
/// Orders whose script ended for a pilot's new start: nobody heard that they were called off.
static QUIET: AtomicU64 = AtomicU64::new(0);
/// Orders X4 did not make: a name it does not know.
static UNKNOWN: AtomicU64 = AtomicU64::new(0);
/// Parameters that name a boarding, written down on this PC. See `write_order`.
static BOARDINGS: AtomicU64 = AtomicU64::new(0);
/// Parameters that keep X4's first value: what they hold can not be sent.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// The last type of these.
static KEPT_TYPE: AtomicU64 = AtomicU64::new(0);
/// Orders about a trade this PC does not have yet: the trade is on its way and brings its order.
static EARLY: AtomicU64 = AtomicU64::new(0);
/// Orders about a build or an operation only the owner has.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// Ships whose orders the owner could not send: they have none on any PC.
static TOO_LONG: AtomicU64 = AtomicU64::new(0);
/// Ships aboard one that crossed whose owner did not send them: they are not aboard there. They keep their orders.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Ships here the owner did not send, or words that are no orders. More than 0: out of step.
static LOST: AtomicU64 = AtomicU64::new(0);

/// X4's functions this needs are those we know.
pub(crate) fn prepared() -> bool {
    [
        &controllable::proposed::function::CREATE_ORDER,
        &value::proposed::function::SCRIPT_VALUE_RELEASE,
        &value_vector::proposed::function::RESIZE,
        &controllable::proposed::function::REMOVE_ORDER,
    ]
    .into_iter()
    .all(require::pin_ok)
        // One of our entries stands there from the first sector with an owner on.
        && (sites::stand() || require::pin_ok(&controllable::proposed::function::REMOVE_ORDERS))
        && boards::prepared()
        && points::prepared()
        && travel::prepared()
}

/// Another session begins.
pub(super) fn forget() {
    LOST.store(0, Relaxed);
    LEAVES_GONE.store(turns::number(GONE) != Some(0), Relaxed);
}

/// What could not be done. More than 0: out of step.
pub(super) fn lost() -> u64 {
    LOST.load(Relaxed)
}

/// See `UNTOLD`.
pub(super) fn count_untold() {
    UNTOLD.fetch_add(1, Relaxed);
}

/// The orders in the queue of `ship`.
pub(super) fn queue(ship: Address) -> impl Iterator<Item = Address> {
    let [first, end] = ship.offset(controllable::ORDERS).load_plain::<[usize; 2]>();
    (first..end).step_by(size_of::<Address>()).map(|at| Address::new(at).load_plain::<Address>())
}

/// What `ship` does without an order.
pub(super) fn default_of(ship: Address) -> Option<Address> {
    Some(ship.offset(controllable::DEFAULT_ORDER).load_plain::<Address>()).filter(|own| !own.is_null())
}

/// The order `ship` is at, as X4 has it for a script's `.order`: the current one of its queue, else the one by default, while
/// its script is about to run or runs.
pub(super) fn at_work(ship: Address) -> Option<Address> {
    let now = ship.offset(controllable::CURRENT_ORDER_INDEX).load_plain::<u64>();
    let is_at_work = |own: &Address| !own.is_null() && (READY..=ENDING).contains(&state(*own));
    queue(ship).nth(now as usize).filter(is_at_work).or_else(|| default_of(ship).filter(is_at_work))
}

/// `order` has come to a point from which X4 lets nobody take it away.
pub(super) fn is_critical(order: Address) -> bool {
    state(order) == order::proposed::STATE_CRITICAL
}

/// The number `order` has on this PC.
pub(super) fn number_here(order: Address) -> u64 {
    order.offset(ai_order::ID).load_plain::<u64>()
}

/// The number all PCs know `order` by; 0: only its owner knows it.
pub(super) fn number(order: Address) -> u64 {
    let own = number_here(order);
    if numbers::is_own(own) { 0 } else { own }
}

/// What stands before the orders in the words of a ship.
pub(super) struct Head {
    /// Orders of the queue,
    pub(super) count: u32,
    /// and whether one follows for when it is empty.
    has_default: bool,
    /// Which of the queue is at work,
    current: u64,
    /// and where those done again and again end.
    end: u64,
    /// The numbers of all these, in the order they stand in.
    names: [Name; ORDERS as usize],
}

/// The parameters of a ship's new orders that name an order of the same ship: a dock order says for which other it docks.
pub(super) struct Links {
    /// The new orders in the order they were sent; null: it was not made here.
    orders: [Address; ORDERS as usize + 1],
    /// How many.
    count: usize,
    /// The order that has the parameter, which one it is, and the place of the order it names.
    all: [(Address, usize, u32); LINKS],
    /// How many.
    used: usize,
}

impl Links {
    /// None.
    pub(super) const fn new() -> Self {
        let all = [(Address::NULL, 0, 0); LINKS];
        Self { orders: [Address::NULL; ORDERS as usize + 1], count: 0, all, used: 0 }
    }

    /// The next order.
    pub(super) fn made(&mut self, order: Address) {
        if let Some(to) = self.orders.get_mut(self.count) {
            *to = order;
            self.count += 1;
        }
    }

    /// The parameter `at` of `order` names the order at `place`. None: no room.
    fn add(&mut self, order: Address, at: usize, place: u32) -> Option<()> {
        *self.all.get_mut(self.used)? = (order, at, place);
        self.used += 1;
        Some(())
    }

    /// All orders are made: each parameter gets the number its order has here. It stays as X4 made it when that is not here.
    pub(super) fn tie(&self) {
        for &(order, at, place) in &self.all[..self.used] {
            let named = self.orders[..self.count].get(place as usize).filter(|named| !named.is_null());
            let Some(&named) =
                named.filter(|_| self.orders[..self.count].contains(&order) && !order.is_null())
            else {
                continue;
            };
            let to = Address::new(parameters(order)[0]).offset(at * VALUE);
            to.store_plain::<[u64; 2]>([u64::from(AN_ORDER), number_here(named)]);
            LINKED.fetch_add(1, Relaxed);
        }
    }
}

/// The number of an order that is made anew.
#[derive(Clone, Copy, Default)]
pub(super) struct Name {
    /// See `number`.
    number: u64,
    /// The order that had it here is gone, and the number waits for the new one.
    stands: bool,
    /// See `ai_order::proposed::FAILED`: what that order had.
    failed: u8,
    /// When only its owner knows the number: what its owner calls it (`order_names`).
    its: u64,
}

impl Name {
    /// What the others call an order that is made with this name.
    const fn called(&self) -> u64 {
        if self.number != 0 { self.number } else { self.its }
    }
}

impl Head {
    /// Read it. None: these are no orders.
    pub(super) fn read(from: &mut Reader<'_>) -> Option<Self> {
        let count = from.word().filter(|&count| count < ORDERS)?;
        let has_default = from.word()? != 0;
        let [current, end] = [from.long()?, from.long()?];
        let mut names = [Name::default(); ORDERS as usize];
        for name in names.iter_mut().take(count as usize + usize::from(has_default)) {
            name.number = from.long()?;
            if name.number == 0 {
                name.its = from.long()?;
            }
        }
        Some(Self { count, has_default, current, end, names })
    }

    /// One of its orders has the number `number`, which all PCs know.
    pub(super) fn has(&self, number: u64) -> bool {
        self.names.iter().any(|name| name.number == number)
    }
}

/// The state of `order`.
fn state(order: Address) -> u32 {
    order.offset(ai_order::STATE).load_plain::<u32>()
}

/// The script of `order` has nothing more to do.
pub(super) fn is_ending(order: Address) -> bool {
    state(order) >= ENDING
}

/// What becomes of an order when its ship's orders are made anew.
#[derive(PartialEq, Eq)]
enum Fate {
    /// It is sent, and its script begins anew.
    Sent,
    /// It is not, and its deal goes on without it.
    LeftOut,
    /// It is not, and every PC ends its deal.
    Ended,
    /// It is not: what it is about is on this PC alone.
    Lone,
}

/// The fate of `order`; `course` says how far a deal has come. A trader at the critical point of its order has begun to load:
/// anew the order finds a deal X4 will not begin a second time, fails, and takes the deal with it, the goods go back and the
/// trip is lost (READING; 31 of 1,408 traders at any moment of the busy save). So the deal goes on alone: X4 takes it away
/// with its booking when the goods are there and no order names it (0x40fc20), and a ship that leaves its dock waits for its
/// drones first.
/// Not covered: a big ship that has loaded nothing yet has nothing to sell for its next order, which ends then.
///
/// When the deal of an order at that point ends, X4 lets the order stand without it (0x10808e0), and `end_trades` ends it some
/// steps before the orders are written. Anew such an order asks for a deal nobody has, and takes the sale behind it out of the
/// queue (MEASURED, 14 traders in the save of s76-busy's resync). It is done.
///
/// A ship that takes a wreck apart may have one the others know no name of (`key`): X4 makes a wreck of a scrap field for the
/// ship that asks for it, on its PC alone (READING). The script of its order begins with a look at the wreck, finds none, X4
/// complains, and the order is done (MEASURED, two ships at the hand-over of s76-new, on both PCs). So the order is left out
/// at once, and the ship looks for its next wreck.
/// Not covered: a player's ship told to take one wreck of a far scrap field apart forgets it when that sector changes hands.
fn fate(order: Address, key: impl Fn(u64) -> Option<u64>, course: impl Fn(u64) -> trade::Course) -> Fate {
    let state = state(order);
    if state >= ENDING {
        return Fate::Ended;
    }
    let deal = order.offset(ai_order::proposed::TRADE).load_plain::<u64>();
    let is = |asked: &[u8]| {
        let name = order.offset(ai_order::proposed::DEFINITION).load_plain::<Address>();
        !name.is_null()
            && name.offset(std_string::SIZE).load_plain::<usize>() == asked.len()
            && values::letters(name, 0).is_some_and(|name| name.bytes() == asked)
    };
    if deal == 0 && is(CRUSHES) && about(order).and_then(key).is_none() {
        return Fate::Lone;
    }
    if state != CRITICAL || !is(TRADES) {
        return Fate::Sent;
    }
    if deal == 0 {
        return Fate::Ended;
    }
    match course(deal) {
        trade::Course::Promised => Fate::Sent,
        trade::Course::UnderWay => Fate::LeftOut,
        trade::Course::Done => Fate::Ended,
    }
}

/// `order` is written down with its ship's orders.
pub(super) fn is_sent(order: Address) -> bool {
    fate(order, leave::key_told, trade::course) == Fate::Sent
}

/// The runtime ID of the object `order` names first; None: it names none.
fn about(order: Address) -> Option<u64> {
    let [first, end] = parameters(order);
    let first = Address::new(first);
    (end.wrapping_sub(first.value()) >= VALUE && first.load_plain::<u32>() == value::TYPE_COMPONENT)
        .then(|| first.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>())
        .filter(|&runtime| runtime != 0)
}

/// The first and the last parameter's end of `order`.
pub(super) fn parameters(order: Address) -> [usize; 2] {
    let vector = order.offset(ai_order::proposed::PARAMETERS).load_plain::<Address>();
    if vector.is_null() { [0; 2] } else { vector.load_plain::<[usize; 2]>() }
}

/// The ship `ship` is to be written down: an order that ends is not, so nothing would end the trade it is about. Every PC
/// is told to. So is one whose goods have come, for X4 left the deal to its order.
pub(super) fn end_trades(ship: Address) {
    for order in queue(ship).filter(|&order| fate(order, leave::key_told, trade::course) == Fate::Ended) {
        trade::over(ship, order.offset(ai_order::proposed::TRADE).load_plain::<u64>());
    }
}

/// An order of `ship` is at such a point: `end_trades` has something to end.
pub(super) fn has_ended(ship: Address) -> bool {
    queue(ship).any(|order| fate(order, leave::key_told, trade::course) == Fate::Ended)
}

/// Write the orders of the ships `ships` (their keys), one after the other, into `out`; the bytes, None without room. `name` has
/// the name of what they are about, by its runtime ID.
pub(super) fn take(
    out: &mut [u8],
    ships: impl Iterator<Item = u64>,
    name: fn(u64) -> Option<u64>,
) -> Option<usize> {
    let mut at = 0;
    for key in ships {
        let Some(ship) = leave::here(key) else {
            continue;
        };
        for (fate_asked, count) in [(Fate::LeftOut, &RUNNING), (Fate::Ended, &OVER), (Fate::Lone, &LONE)] {
            let alone =
                queue(ship).filter(|&order| fate(order, leave::key_told, trade::course) == fate_asked);
            count.fetch_add(alone.count() as u64, Relaxed);
        }
        let mut words = 0;
        let mut to = Writer::new(&WORDS, name, |kind| REFUSED.add(kind));
        let keeps = |pilot| (rests::told(pilot), bound_for::told(pilot), sent_out::told(ship, pilot));
        match write_all(ship, keeps, &mut to).and_then(|()| to.end()) {
            Some(own) => words = own,
            None => {
                TOO_LONG.fetch_add(1, Relaxed);
            }
        }
        let head = [key as u32, (key >> 32) as u32, words as u32];
        let own = head.into_iter().chain(WORDS[..words].iter().map(Cell::get));
        let end = at + (head.len() + words) * size_of::<u32>();
        for (bytes, word) in out.get_mut(at..end)?.chunks_exact_mut(size_of::<u32>()).zip(own) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
        at = end;
    }
    Some(at)
}

/// `key` is a name of ours for what was made in this session, and a PC finds nothing by it once that has ended. A rock's stays.
pub(super) const fn ends_with_it(key: u64) -> bool {
    key & world_created::CREATED_BIT != 0 && !world_created::is_by_place(key)
}

/// An object has ended here: X4 finds none by its number, or one that `is_nobody` any more.
pub(super) fn has_gone(found: Option<Address>, is_nobody: impl FnOnce(Address) -> bool) -> bool {
    found.is_none_or(is_nobody)
}

/// The object with this runtime ID and key has ended here. See the file's head.
fn is_gone(runtime: u64, key: u64) -> bool {
    if !LEAVES_GONE.load(Relaxed) || !ends_with_it(key) {
        return false;
    }
    let found = registry::find(runtime).map(Address::of);
    let is_out = has_gone(found, dead_objects::is_nobody);
    if is_out {
        GONE_HELD.fetch_add(found.is_some().into(), Relaxed);
        GONE_OUT.fetch_add(1, Relaxed);
        GONE_LAST.store(key, Relaxed);
        GONE_IN.set([0; NAME]);
    }
    is_out
}

/// An order's `name` for a row: a mod may have given it any letters.
pub(super) fn kind_shown(name: &[u8]) -> [u8; NAME] {
    let mut kind = [0; NAME];
    for (to, &letter) in kind.iter_mut().zip(name) {
        *to = if letter.is_ascii_alphanumeric() { letter } else { b'_' };
    }
    kind
}

/// A writer into `room` of orders the PCs compare.
pub(super) fn comparing(room: &[Cell<u32>]) -> Writer<'_> {
    Writer::new(room, leave::key_by_all, |_| ()).for_comparing().without(is_gone)
}

/// One number for the orders of `ship`; 0: more than are sent.
pub(super) fn sum(ship: Address) -> u64 {
    let mut to = comparing(&WORDS);
    let words = write_all(ship, |_| boards::NOTED, &mut to).and_then(|()| to.end()).unwrap_or(0);
    values::sum(&WORDS[..words])
}

/// Write the orders of `ship`; `course` says how far a deal has come. None: more than are sent.
pub(super) fn write(ship: Address, to: &mut Writer<'_>, course: impl Fn(u64) -> trade::Course) -> Option<()> {
    let key = to.namer();
    let sent = |order: &Address| fate(*order, key, &course) == Fate::Sent;
    let place = |at: usize| ship.offset(at).load_plain::<u64>();
    let [current, end] =
        [controllable::CURRENT_ORDER_INDEX, controllable::proposed::ORDERS_LOOP_END].map(place);
    // An index counts orders; those that are not sent are not counted.
    let before = |index: u64| queue(ship).take(index as usize).filter(sent).count() as u64;
    let count = queue(ship).filter(sent).count() as u32;
    let all = queue(ship).count() as u64;
    if count >= ORDERS {
        return None;
    }
    let last = default_of(ship);
    let orders = || queue(ship).filter(sent).chain(last);
    to.word(count);
    to.word(u32::from(last.is_some()));
    to.long(before(current.min(all)));
    to.long(if end > all { NO_LOOP } else { before(end) });
    for order in orders() {
        let own = number(order);
        to.long(own);
        if own == 0 && !to.is_compared() {
            to.long(order_names::of_mine(number_here(order)));
        }
    }
    let place = |asked: u64| orders().position(|order| number_here(order) == asked);
    orders().try_for_each(|order| write_order(order, place, to))
}

/// What `write` writes of the orders of `ship` for a comparison, each by itself, as a `writer` writes it, the one by default
/// last: `note` gets the number all PCs know it by and one for what it says.
pub(super) fn each<'a>(ship: Address, writer: impl Fn() -> Writer<'a>, mut note: impl FnMut(u64, u64)) {
    let key = writer().namer();
    let sent = |order: &Address| fate(*order, key, trade::course) == Fate::Sent;
    let orders = || queue(ship).filter(sent).chain(default_of(ship));
    let place = |asked: u64| orders().position(|order| number_here(order) == asked);
    for order in orders() {
        let mut to = writer();
        let is_written = write_order(order, place, &mut to).is_some();
        note(number(order), if is_written { to.sum() } else { 0 });
    }
}

/// Write the orders of `ship` and what its pilot's scripts keep; `keeps` says what goes beside that. None: more than are sent.
fn write_all(ship: Address, keeps: impl Fn(Address) -> boards::Keeps, to: &mut Writer<'_>) -> Option<()> {
    write(ship, to, trade::course)?;
    to.with_all();
    let pilot = pilot::of(ship)?;
    boards::write(pilot, keeps(pilot), to)
}

/// See `BOARDINGS`.
pub(super) fn boardings() -> u64 {
    BOARDINGS.load(Relaxed)
}

/// Write one order. `place`: which of those that are sent has a number.
/// THE BOARDING AN ORDER TO BOARD BELONGS TO goes by its number, for it is made on every PC in the same step. It was left as X4
/// makes it: none. MEASURED (board50-ways, board50-eyes on 0550f, board53-ways on 0553f): behind the opening X4's script could not
/// read `$boardingoperation` at any ship made anew, never heard that it was to let its pods go, and the boarding stood for good.
pub(super) fn write_order(
    order: Address,
    place: impl Fn(u64) -> Option<usize>,
    to: &mut Writer<'_>,
) -> Option<()> {
    let name = values::letters(order.offset(ai_order::proposed::DEFINITION).load_plain::<Address>(), 0)?;
    if name.bytes().len() > NAME {
        return None;
    }
    to.letters(name.bytes());
    let left_out = GONE_OUT.load(Relaxed);
    to.word(state(order).min(READY));
    let byte = |at: usize| u32::from(order.offset(at).load_plain::<u8>());
    let critical = if is_critical(order) && !to.is_compared() { AT_CRITICAL } else { 0 };
    let failed = byte(ai_order::proposed::FAILED) != 0 && !to.is_compared();
    let failed = if failed { HAS_FAILED } else { 0 };
    let shown = if to.is_shown() { state(order).min(CRITICAL) << SHOWN } else { 0 };
    to.word(
        byte(ai_order::proposed::ACTIVE) | byte(ai_order::proposed::LOOPED) << 8 | critical | failed | shown,
    );
    to.word(order.offset(ai_order::proposed::MARKS).load_plain::<u32>());
    let about = |at: usize| order.offset(at).load_plain::<u64>();
    let own_trade = about(ai_order::proposed::TRADE);
    to.long(trade::name(own_trade).unwrap_or(0));
    let own_task = about(ai_order::proposed::BUILD_TASK);
    for other in [own_task, about(ai_order::proposed::OPERATION)] {
        let here = numbers::is_own(other);
        if here {
            STRANGERS.fetch_add(1, Relaxed);
        }
        to.long(if here { 0 } else { other });
    }
    to.word(if to.is_compared() { 0 } else { points::told(order, to.is_shown()) });
    let [first, end] = parameters(order);
    let count = end.wrapping_sub(first) / VALUE;
    if count > PARAMETERS as usize {
        return None;
    }
    to.word(count as u32);
    for i in 0..count {
        let at = Address::new(first).offset(i * VALUE);
        let kind = at.load_plain::<u32>();
        let held = at.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u64>();
        let ordered = Some(held).filter(|&held| kind == AN_ORDER && held != 0);
        if kind == DEAL && held != 0 && held == own_trade {
            to.word(OWN_TRADE);
        } else if let Some(place) = ordered.and_then(&place) {
            to.word(OWN_ORDER);
            to.word(place as u32);
        } else if let Some(other) = ordered.filter(|&other| !numbers::is_own(other)) {
            to.word(OTHER_ORDER);
            to.long(other);
        } else if let Some(name) = Some(held).filter(|&held| kind == DEAL && held != 0).and_then(trade::name)
        {
            to.word(OTHER_TRADE);
            to.long(name);
        } else if kind == value::proposed::TYPE_BUILD_TASK && held != 0 && held == own_task {
            to.word(OWN_TASK);
        } else if kind == values::OPERATION && held != 0 && !numbers::is_own(held) {
            BOARDINGS.fetch_add(1, Relaxed);
            to.word(SENT);
            to.numbered(at);
        } else if values::is_sent(kind) || values::is_named_table(at) {
            let is_plan = kind == value::proposed::TYPE_TABLE && !to.is_compared();
            if is_plan && lent::name_of(Address::new(held as usize)).is_some() {
                PLANS.fetch_add(1, Relaxed);
            }
            to.word(SENT);
            to.value(at);
        } else {
            to.word(AS_MADE);
            KEPT.fetch_add(1, Relaxed);
            KEPT_TYPE.store(u64::from(kind), Relaxed);
        }
    }
    if GONE_OUT.load(Relaxed) != left_out {
        GONE_IN.set(kind_shown(name.bytes()));
    }
    Some(())
}

/// The ships in an owner's bytes, by their keys.
pub(super) fn ships(bytes: &[u8]) -> impl Iterator<Item = u64> + '_ {
    let mut from = Reader(bytes);
    core::iter::from_fn(move || {
        let own = from.long()?;
        let words = from.word()? as usize;
        from.bytes(words * size_of::<u32>()).map(|_| own)
    })
}

/// What an owner wrote of the orders of its ships.
#[derive(Clone, Copy)]
pub(super) struct Written<'a> {
    /// See `words_of`.
    pub(super) bytes: &'a [u8],
    /// They are as they were after this step.
    pub(super) behind: u64,
}

/// The promised deal of the order of `ship` that has come to a point where nobody may end it, but for one whose number
/// `is_newer` says yes to; 0: none. X4 leaves that order in the queue when all are called off, and its deal with it.
pub(super) fn promised(
    ship: Address,
    is_newer: impl Fn(u64) -> bool,
    course: impl Fn(u64) -> trade::Course,
) -> u64 {
    let critical = queue(ship).find(|&own| state(own) == CRITICAL && !is_newer(number(own)));
    let deal = critical.map_or(0, |own| own.offset(ai_order::proposed::TRADE).load_plain::<u64>());
    if deal != 0 && course(deal) == trade::Course::Promised { deal } else { 0 }
}

/// An order of `ship` is about the deal `deal`.
pub(super) fn is_about(ship: Address, deal: u64) -> bool {
    queue(ship).any(|own| own.offset(ai_order::proposed::TRADE).load_plain::<u64>() == deal)
}

/// The words of the ship `key` in an owner's bytes.
pub(super) fn words_of(bytes: &[u8], key: u64) -> Option<&[u8]> {
    let mut from = Reader(bytes);
    loop {
        let own = from.long()?;
        let words = from.word()? as usize;
        let block = from.bytes(words * size_of::<u32>())?;
        if own == key {
            return Some(block);
        }
    }
}

/// A script has ended before `order`, which it was at, was done. When it is we who end it, the order goes on.
pub(super) extern "C" fn on_called_off(order: Address, early: u8) {
    if pilot::stops() {
        QUIET.fetch_add(1, Relaxed);
    } else {
        note_end(order);
        x4s::<CalledOffFn>(CALLED_OFF)(order, early);
    }
}

/// For the log of a test: the script of `order` has left it before it was done, on a ship every PC works out. The order of
/// one PC alone shows there, with its step, its ship and its number.
fn note_end(order: Address) {
    if !asks::wanted() || order.is_null() {
        return;
    }
    let ship = registry::find(order.offset(ai_order::proposed::SHIP).load_plain::<u64>()).map(Address::of);
    if let Some(ship) = ship.filter(|ship| decides(local::sector_key(ship.value())) == Decides::Everyone) {
        asks::answered(0, ship.value(), LEFT_EARLY, number(order) << 4 | u64::from(state(order)));
    }
}

/// An order about a promised deal, which stood in an owner's list, has done its work by the step the list is carried out in. `now`:
/// how far the deal has come by then, None: there is none any more. `is_critical`: the order had come to its critical point.
/// WHAT IS ON ITS WAY WITH THE LIST: the owner's word that the goods move is a record of its own. Written down between that word
/// and its step the deal is promised still, the order goes into the list, and when that is carried out the goods are aboard.
/// The order was made again, and each PC that had it in its ship's queue had just ended its deal; one whose copy of the ship had
/// lost it kept the deal. MEASURED (s4-0557b-25-ring): a trader with its goods aboard was handed over with the order it had bought
/// them by. On the owner's PC the deal of that order was gone (`sown_td_ended_here` 2 there and 1 on the other): the ship took off
/// in 9,255, found no deal and forgot its sale. The other PC had the deal still, tried to buy once more, and took off 8 steps
/// later. Where every PC had ended the deal they went on alike, and the trader forgot its sale on all of them.
/// The start of a transfer is a record, so every PC gives the same answer; how far it is does not matter. An order that had not
/// come to that point, and whose deal is gone, is made: its script says that the trade was called off.
pub(super) const fn is_done(now: Option<trade::Course>, is_critical: bool) -> bool {
    match now {
        None => is_critical,
        Some(trade::Course::Promised) => false,
        Some(trade::Course::UnderWay | trade::Course::Done) => true,
    }
}

/// `count` orders of the ship `key` were not made because of `is_done`.
fn note_moved(key: u64, count: u64) {
    if count > 0 {
        MOVED.fetch_add(count, Relaxed);
        MOVED_SUM.fetch_add(lockstep::mix(lockstep::mix(key ^ gate::tick()) ^ count), Relaxed);
    }
}

/// Take the orders of `ship` (its key `key`) away and make those the owner sent in `bytes`, then give its pilot what the
/// owner's scripts kept. The pilot's scripts have ended. On every PC the same is done, so what X4 gives to an order is the same: its number, its random words.
pub(super) fn rebuild(ship: Address, key: u64, pilot: Address, written: Written<'_>) {
    let Some(words) = words_of(written.bytes, key) else {
        LOST.fetch_add(1, Relaxed);
        return;
    };
    newer::note(ship, key, words);
    let deal = promised(ship, |own| numbers::given_in(own) > written.behind, trade::course);
    let x4 = X4::ours();
    let mut from = Reader(words);
    let mut left = 0;
    let mut moved = 0;
    let is_off = |order: Kind, deal: u64| {
        let is_done = trade::now(deal).is_some_and(|now| is_done(now, order.is_critical));
        moved += u64::from(is_done);
        is_done || called_off::takes(key, written.behind, order)
    };
    let had = points::had(ship);
    let made = x4.anew_without(ship, &mut from, is_off, &mut left);
    points::has(ship, had);
    note_moved(key, moved);
    let left = left - moved;
    called_off::left(key, left);
    // Its owner tells the end of a deal, as when X4 takes the order away: the others leave it to that PC (`trade::on_end`).
    if left > 0
        && deal != 0
        && !is_about(ship, deal)
        && decides(local::sector_key(ship.value())) == Decides::Here
    {
        trade::over(ship, deal);
    }
    if called_off::ends_loop(key, written.behind) {
        ship.offset(controllable::proposed::ORDERS_LOOP_END).store_plain::<u64>(NO_LOOP);
    }
    SHIPS.fetch_add(1, Relaxed);
    let made = made.and_then(|()| boards::Boards::ours().make(pilot, &x4.maker, &mut from));
    if made.is_some() {
        bound_for::goes_on(ship, pilot);
    }
    if !words.is_empty() && made.is_none() {
        LOST.fetch_add(1, Relaxed);
    }
    let after = lockstep::seed(gate::tick(), key, sum(ship), queue(ship).count() as u64, 0, 0);
    AFTER.fetch_add(after, Relaxed);
    if asks::wanted() {
        asks::answered(0, ship.value(), MADE_ANEW, after);
    }
}

/// The orders of a ship a player flies are made anew: `sum` of it was `before`, and is `now`.
pub(super) fn note_flown(before: u64, now: u64) {
    FLOWN.fetch_add(1, Relaxed);
    FLOWN_OTHERWISE.fetch_add(u64::from(before != now), Relaxed);
}

/// Every PC in the step of a record with these `bytes` of an owner, whoever of their ships is here, and before any order of
/// theirs is made anew: the orders they name go on, also one that has ended here since (`numbers::go_on`).
pub(super) fn go_on(bytes: &[u8]) {
    numbers::go_on(named(bytes));
}

/// The same when the orders are made. A ship is not here, or stays as it is: its numbers that nobody has are given back.
pub(super) fn went_on(bytes: &[u8]) {
    numbers::give_waiting(named(bytes));
}

/// The numbers all PCs share of the orders in an owner's bytes.
fn named(bytes: &[u8]) -> impl Iterator<Item = u64> + '_ {
    let heads = ships(bytes).filter_map(move |key| Head::read(&mut Reader(words_of(bytes, key)?)));
    heads.flat_map(|head| head.names).map(|name| name.number).filter(|&number| number != 0)
}

/// Behind step `step` a player or a mission gave `ship`, with the key `key`, an order, which has a number all PCs share then,
/// or called its orders off.
pub(super) fn is_ordered_since(ship: Address, key: u64, step: u64) -> bool {
    let mut orders = queue(ship).chain(default_of(ship));
    orders.any(|order| numbers::given_in(number(order)) > step) || called_off::has(key, step)
}

/// A PC that does not work out the sector of `ship`, for a save (`saves`): as `rebuild`, but a deal whose goods have come is
/// not ended here, and this file counts nothing. How many orders were left out, for this PC has not heard of their deal yet;
/// None: the owner could not write the orders, or they are none.
pub(super) fn copy(ship: Address, key: u64, pilot: Address, bytes: &[u8]) -> Option<u64> {
    let mut made = None;
    if let Some(words) = words_of(bytes, key).filter(|words| !words.is_empty()) {
        let x4 = X4::for_a_copy();
        let mut from = Reader(words);
        let mut make = || {
            x4.anew(ship, &mut from)?;
            boards::Boards::ours().make(pilot, &x4.maker, &mut from)?;
            bound_for::goes_on_here(ship, pilot);
            Some(())
        };
        uncounted(OF_COPIES, || {
            let before = EARLY.load(Relaxed);
            made = make().map(|()| EARLY.load(Relaxed).wrapping_sub(before));
        });
    }
    made
}

/// The queue of `ship` at a glance: it is another number when something in it has changed.
pub(super) fn glance(ship: Address) -> u64 {
    let long = |at: Address| at.load_plain::<u64>();
    let more = |sum: u64, own: u64| lockstep::mix(sum ^ own);
    let whole = |sum: u64, order: Address| {
        let turns = [ai_order::proposed::ACTIVE, ai_order::proposed::LOOPED]
            .map(|at| u64::from(order.offset(at).load_plain::<u8>()));
        let sum =
            more(more(sum, number_here(order)), u64::from(state(order)) << 16 | turns[0] << 8 | turns[1]);
        let sum = more(sum, points::told(order, true).into());
        let [first, end] = parameters(order);
        (first..end).step_by(size_of::<u64>()).fold(sum, |sum, at| more(sum, long(Address::new(at))))
    };
    let places = [controllable::CURRENT_ORDER_INDEX, controllable::proposed::ORDERS_LOOP_END];
    let sum = places.into_iter().fold(1, |sum, at| more(sum, long(ship.offset(at))));
    let sum = queue(ship).fold(sum, whole);
    default_of(ship).map_or(sum, |order| whole(more(sum, 2), order))
}

/// This PC works `ship` out: its orders as the others' players are to see them. An order whose deal is under way, which
/// nobody makes anew at a hand-over (`fate`), is among them. None: more than are sent. They stand until the next ship is
/// written.
pub(super) fn shown(ship: Address) -> Option<&'static [Cell<u32>]> {
    let course = |deal: u64| match trade::course(deal) {
        trade::Course::UnderWay => trade::Course::Promised,
        other => other,
    };
    let mut words = None;
    uncounted([&PLANS, &KEPT, &BOARDINGS, &STRANGERS], || {
        let mut to = Writer::new(&WORDS, leave::key_told, |_| ()).for_showing();
        words = write(ship, &mut to, course).and_then(|()| to.end());
    });
    WORDS.get(..words?)
}

/// A PC that does not work `ship` out: its copy gets the orders in `words`, as `shown` wrote them. Its pilot does not hear
/// of it, and this file counts nothing. False: they are no orders.
pub(super) fn show(ship: Address, words: &[u8]) -> bool {
    let mut is_shown = false;
    let had = points::had(ship);
    uncounted(OF_COPIES, || {
        is_shown = X4::for_a_copy().anew(ship, &mut Reader(words)).is_some();
    });
    points::has_here(ship, had);
    is_shown
}

/// Orders made on some PCs alone are not among these.
static OF_COPIES: [&AtomicU64; 9] =
    [&LINKED, &MADE, &NAMED, &RENAMED, &NAMELESS, &UNKNOWN, &EARLY, &MARKED, &MARKED_OTHERWISE];

/// The part of `PERF_MORE`: equal on every PC, or a ship's orders were not made anew alike.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.hex_u64("sown_or_after", AFTER.load(Relaxed));
    row.u64("sown_or_linked", LINKED.load(Relaxed));
    row.u64("sown_or_running", RUNNING.load(Relaxed));
    row.u64("sown_or_over", OVER.load(Relaxed));
    row.u64("sown_or_lone", LONE.load(Relaxed));
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_or_moved", MOVED.load(Relaxed));
    row.hex_u64("sown_or_moved_sum", MOVED_SUM.load(Relaxed));
    row.u64("sown_or_flown", FLOWN.load(Relaxed));
    row.u64("sown_or_flown_otherwise", FLOWN_OTHERWISE.load(Relaxed));
    row.u64("sown_or_marked", MARKED.load(Relaxed));
    row.u64("sown_or_marked_otherwise", MARKED_OTHERWISE.load(Relaxed));
}

/// Words between the name of an order and the number of its parameters: its state, its turns and its marks, its trade, its
/// task and its operation, two each, and its point (`points::told`).
const ABOUT: usize = 10;

/// What the next order in `from`, which stays where it is, is, and the name of the promised deal it carries out, 0: none. None:
/// it is no order.
fn kind(from: &Reader<'_>) -> Option<(Kind, u64)> {
    let mut ahead = Reader(from.0);
    let carries_out = ahead.letters()? == TRADES;
    let [_, turns, marks] = [ahead.word()?, ahead.word()?, ahead.word()?];
    let [_, urgent, ..] = marks.to_le_bytes();
    let is_critical = turns & AT_CRITICAL != 0;
    let deal = ahead.long()?;
    let kind = Kind { trades: deal != 0, is_urgent: urgent != 0, is_critical };
    Some((kind, if carries_out { deal } else { 0 }))
}

/// Is an order that is made anew marked as one that has failed? `turns`: that word of its owner's. X4 marks an order of any ship
/// so, once for each time it fails, and takes the mark away when it is tried again (0x107fd50): the scripts of a ship in an owned
/// sector run at the owner alone, so it is the owner's to say. Every PC gave the new order the mark its own old one had.
/// MEASURED (tx-build-save, X4's whole save of 21 opened sectors, kit 0565): 4 orders in 3 of them were marked on one PC only.
/// READING, what it can do: no script asks for it; X4 writes no second line for a marked order, and only a player's ships have lines.
/// So where this PC's list has a line of that order the mark stays, for by it X4 takes the line away.
fn is_marked(ship: Address, turns: u32, own: &Name) -> bool {
    let was = own.failed != 0;
    if turns >> SHOWN != 0 {
        return was;
    }
    let is_told = turns & HAS_FAILED != 0;
    if is_told {
        MARKED.fetch_add(1, Relaxed);
    }
    if own.stands && was != is_told {
        MARKED_OTHERWISE.fetch_add(1, Relaxed);
    }
    is_told || was && failed::names(ship, own.number)
}

/// X4's functions that take orders away and make them.
#[derive(Clone, Copy)]
pub(super) struct X4 {
    /// What makes the values.
    pub(super) maker: Maker,
    /// See `CreateFn`.
    pub(super) create: CreateFn,
    /// See `RemoveAllFn`.
    pub(super) remove_all: RemoveAllFn,
    /// See `RemoveFn`.
    pub(super) remove: RemoveFn,
    /// See `ReleaseFn`.
    pub(super) release: ReleaseFn,
    /// See `points::GiveFn`.
    pub(super) point: points::GiveFn,
    /// See `leave::key_with_drones`.
    pub(super) key: fn(u64) -> Option<u64>,
    /// This PC's number of a trade; None: it is not here yet.
    pub(super) trade: fn(u64) -> Option<u64>,
    /// See `trade::course`.
    pub(super) course: fn(u64) -> trade::Course,
    /// See `trade::end_left`.
    pub(super) end: fn(Address, u64),
    /// See `numbers::stand`.
    pub(super) stand: fn(u64) -> bool,
    /// See `numbers::waits`.
    pub(super) waits: fn(u64) -> bool,
    /// See `numbers::name_next`.
    pub(super) name_next: fn(u64),
    /// See `numbers::named`.
    pub(super) named: fn(),
    /// See `name_nameless`.
    pub(super) nameless: fn(u64, u64),
    /// See `order_names::note`.
    pub(super) called: fn(u64, u64),
}

impl X4 {
    /// X4's own.
    pub(super) fn ours() -> Self {
        Self {
            maker: Maker::of_x4(leave::runtime_of),
            create: controllable::proposed::function::CREATE_ORDER.as_c_fn(),
            remove_all: controllable::proposed::function::REMOVE_ORDERS.as_c_fn(),
            remove: controllable::proposed::function::REMOVE_ORDER.as_c_fn(),
            release: value::proposed::function::SCRIPT_VALUE_RELEASE.as_c_fn(),
            point: x4s(points::GIVE),
            key: leave::key_with_drones,
            trade: trade::number,
            course: trade::course,
            end: trade::end_left,
            stand: numbers::stand,
            waits: numbers::waits,
            name_next: numbers::name_next,
            named: numbers::named,
            nameless: name_nameless,
            called: order_names::note,
        }
    }

    /// X4's own for a copy, which this PC alone makes anew: a number that has ended here stays laid aside, and its owner
    /// ends its deals.
    fn for_a_copy() -> Self {
        Self { end: |_, _| {}, waits: |_| false, nameless: |_, _| {}, ..Self::ours() }
    }

    /// Take the orders of `ship` away and make those in `from`. None: these are no orders, and it has none.
    pub(super) fn anew(&self, ship: Address, from: &mut Reader<'_>) -> Option<()> {
        self.anew_without(ship, from, |_, _| false, &mut 0)
    }

    /// The same, but the orders of the queue `is_off` says yes to have been called off since they were written, or are done: they
    /// are not made. It is asked with the name of the deal an order carries out, 0: none. How many goes into `left`.
    pub(super) fn anew_without(
        &self,
        ship: Address,
        from: &mut Reader<'_>,
        is_off: impl FnMut(Kind, u64) -> bool,
        left: &mut u64,
    ) -> Option<()> {
        let mut head = Head::read(from);
        local::luck_kept(|| self.remove(ship, head.as_mut().map_or(&mut [], |head| &mut head.names)));
        self.make(ship, &head?, from, is_off, left)
    }

    /// Take every order of `ship` away. X4 would end the trade or the build an order is about, which is not ours to say,
    /// tell everybody that the order at work was called off, which is another one on each PC, and leave one that has
    /// come to a critical point in the queue. The numbers in `names` stay in use.
    /// Only a trade whose goods have come ends, as it does with its order in X4: when they came while the ship was
    /// being handed over, X4 left the trade to an order that is not made again, and nobody would end it or its booking. Its
    /// owner tells that end (`trade::end_left`), and none ends before the orders are made: they ask how far theirs has come.
    fn remove(&self, ship: Address, names: &mut [Name]) {
        for order in queue(ship).chain(default_of(ship)) {
            let deal = order.offset(ai_order::proposed::TRADE).load_plain::<u64>();
            if deal != 0 && (self.course)(deal) == trade::Course::Done {
                (self.end)(ship, deal);
            }
            for at in
                [ai_order::proposed::TRADE, ai_order::proposed::BUILD_TASK, ai_order::proposed::OPERATION]
            {
                order.offset(at).store_plain::<u64>(0);
            }
            if state(order) > READY {
                order.offset(ai_order::STATE).store_plain::<u32>(READY);
            }
            let number = number(order);
            let name = names.iter_mut().find(|name| number != 0 && name.number == number);
            if let Some(name) = name.filter(|_| (self.stand)(number)) {
                let failed = order.offset(ai_order::proposed::FAILED);
                *name = Name { number, stands: true, failed: failed.load_plain::<u8>(), its: 0 };
                failed.store_plain::<u8>(0);
                order.offset(ai_order::ID).store_plain::<u64>(0);
            }
        }
        // An order that has ended here since they were written goes on (`numbers::go_on`).
        for name in names.iter_mut().filter(|name| !name.stands && name.number != 0) {
            name.stands = (self.waits)(name.number);
        }
        ship.offset(controllable::CURRENT_ORDER_INDEX).store_plain::<u64>(0);
        ship.offset(controllable::proposed::ORDERS_LOOP_END).store_plain::<u64>(NO_LOOP);
        called_off::by_us(|| (self.remove_all)(ship, 0, 0));
        if let Some(last) = default_of(ship) {
            (self.remove)(ship, last, 0, 0, 0);
        }
    }

    /// Make the orders in `from`, behind their `head`. None: the words are no orders.
    /// `is_off` and `left`: see `anew_without`.
    fn make(
        &self,
        ship: Address,
        head: &Head,
        from: &mut Reader<'_>,
        mut is_off: impl FnMut(Kind, u64) -> bool,
        left: &mut u64,
    ) -> Option<()> {
        let (of_queue, others) = head.names.split_at(head.count as usize);
        let last = others.first().filter(|_| head.has_default);
        let mut links = Links::new();
        let [mut current, mut end] = [head.current, head.end];
        for (at, name) in (0u64..).zip(of_queue) {
            let (kind, deal) = kind(from)?;
            let made = if is_off(kind, deal) {
                // As X4 has it: the next one takes its place.
                current -= u64::from(at < head.current);
                end -= u64::from(at < head.end && head.end != NO_LOOP);
                *left += 1;
                self.pass(name, from, &mut links)?;
                Address::NULL
            } else {
                self.order(ship, from, LAST, name, &mut links)?
            };
            links.made(made);
        }
        if let Some(name) = last {
            let made = self.order(ship, from, DEFAULT, name, &mut links)?;
            links.made(made);
        }
        links.tie();
        // Fewer than sent, when a trade is still on its way.
        let made = queue(ship).count() as u64;
        let current = if current < made { current } else { 0 };
        // X4's own removal leaves the mark at the first place, also of an empty queue: what comes into it is done again and again.
        ship.offset(controllable::CURRENT_ORDER_INDEX).store_plain::<u64>(current);
        ship.offset(controllable::proposed::ORDERS_LOOP_END).store_plain::<u64>(end);
        if let Some(order) = queue(ship).nth(current as usize) {
            order.offset(ai_order::proposed::ACTIVE).store_plain::<u8>(1);
        }
        Some(())
    }

    /// The next order in `from` is not made. When its number waits for it, it is given back.
    fn pass(&self, name: &Name, from: &mut Reader<'_>, links: &mut Links) -> Option<()> {
        from.letters()?;
        from.bytes(ABOUT * size_of::<u32>())?;
        let count = from.word().filter(|&count| count <= PARAMETERS)?;
        self.fill(Address::NULL, from, count, [0; 2], links)?;
        if name.stands {
            (self.name_next)(name.number);
            (self.named)();
        }
        Some(())
    }

    /// Make the next order in `from` and give it its state and parameters.
    pub(super) fn order(
        &self,
        ship: Address,
        from: &mut Reader<'_>,
        whither: u32,
        own: &Name,
        links: &mut Links,
    ) -> Option<Address> {
        let name = from.letters().filter(|name| name.len() <= NAME)?;
        let [state, turns, marks] = [from.word()?, from.word()?, from.word()?];
        let [trade, task, operation] = [from.long()?, from.long()?, from.long()?];
        let point = from.word()?;
        let count = from.word().filter(|&count| count <= PARAMETERS)?;
        let trade = if trade == 0 { Some(0) } else { (self.trade)(trade) };
        let (next, counter) = match (own.stands, own.number) {
            (true, number) => (number, &NAMED),
            (false, 0) => (0, &RENAMED),
            (false, number) => {
                let runtime = ship.offset(component::RUNTIME_ID.offset).read::<u64>().unwrap_or(0);
                (self.nameless)((self.key)(runtime).unwrap_or(0), number);
                (numbers::OWN_NEXT, &NAMELESS)
            }
        };
        counter.fetch_add(1, Relaxed);
        (self.name_next)(next);
        let order = self.create(ship, name, whither, marks);
        (self.named)();
        self.fill(order, from, count, [trade.unwrap_or(0), task], links)?;
        if order.is_null() {
            UNKNOWN.fetch_add(1, Relaxed);
            return Some(order);
        }
        if trade.is_none() {
            // The number it had is given back on every PC once the owner's order has ended too.
            EARLY.fetch_add(1, Relaxed);
            (self.remove)(ship, order, 0, 0, 0);
            return Some(Address::NULL);
        }
        MADE.fetch_add(1, Relaxed);
        (self.called)(number_here(order), own.called());
        let [active, looped, ..] = turns.to_le_bytes();
        let shown = turns >> SHOWN;
        points::give(self.point, order, point); // before it may be at work: X4 would take it back from there
        order.offset(ai_order::STATE).store_plain::<u32>(if shown == 0 { state } else { shown });
        order.offset(ai_order::proposed::ACTIVE).store_plain::<u8>(active);
        order.offset(ai_order::proposed::LOOPED).store_plain::<u8>(looped);
        let is_marked = is_marked(ship, turns, own);
        order.offset(ai_order::proposed::FAILED).store_plain::<u8>(is_marked.into());
        order.offset(ai_order::proposed::MARKS).store_plain::<u32>(marks);
        order.offset(ai_order::proposed::TRADE).store_plain::<u64>(trade.unwrap_or(0));
        order.offset(ai_order::proposed::BUILD_TASK).store_plain::<u64>(task);
        order.offset(ai_order::proposed::OPERATION).store_plain::<u64>(operation);
        points::comes(order, point);
        Some(order)
    }

    /// `ship` gets the order `name` with its first parameters behind all others; it does not begin yet. Null: X4 makes none.
    pub(super) fn last(&self, ship: Address, name: &[u8]) -> Address {
        self.create(ship, name, LAST, 0)
    }

    /// X4 makes an order `name` with its first parameters. A default order it makes as one that is only planned, in a
    /// place of its own: from there it goes to where the ship looks for it.
    fn create(&self, ship: Address, name: &[u8], whither: u32, marks: u32) -> Address {
        let [.., skip] = marks.to_le_bytes();
        let called = Called::of(name);
        let name = called.at();
        if whither != DEFAULT {
            return (self.create)(ship, name, whither, skip);
        }
        let planned = ship.offset(controllable::proposed::PLANNED_DEFAULT_ORDER);
        let before = planned.load_plain::<Address>();
        planned.store_plain::<Address>(Address::NULL);
        let order = (self.create)(ship, name, whither, skip);
        ship.offset(controllable::DEFAULT_ORDER).store_plain::<Address>(order);
        planned.store_plain::<Address>(before);
        order
    }

    /// Give `order` the `count` parameters in `from`; without an order they are only read. `own`: its trade, its task. What
    /// names an order of the same ship goes into `links`, for that one may not be made yet.
    fn fill(
        &self,
        order: Address,
        from: &mut Reader<'_>,
        count: u32,
        own: [u64; 2],
        links: &mut Links,
    ) -> Option<()> {
        let vector = if order.is_null() {
            Address::NULL
        } else {
            order.offset(ai_order::proposed::PARAMETERS).load_plain::<Address>()
        };
        if !vector.is_null() {
            let [first, end] = vector.load_plain::<[usize; 2]>();
            if (end - first) / VALUE < count as usize {
                (self.maker.resize)(vector, count as usize);
            }
        }
        for i in 0..count as usize {
            let mut new = values::Fresh::new();
            let made = new.at();
            match from.word()? {
                AS_MADE => continue,
                SENT => self.maker.value(from, made)?,
                OWN_TRADE => {
                    made.store_plain::<u32>(DEAL);
                    made.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(own[0]);
                }
                OWN_ORDER => {
                    links.add(order, i, from.word()?)?;
                    continue;
                }
                OTHER_TRADE => match (self.trade)(from.long()?) {
                    None => continue, // it is still on its way
                    Some(trade) => {
                        made.store_plain::<u32>(DEAL);
                        made.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(trade);
                    }
                },
                OTHER_ORDER => {
                    made.store_plain::<u32>(AN_ORDER);
                    made.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(from.long()?);
                }
                OWN_TASK if own[1] == 0 => {} // only the owner has it
                OWN_TASK => {
                    made.store_plain::<u32>(value::proposed::TYPE_BUILD_TASK);
                    made.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<u64>(own[1]);
                }
                _ => return None,
            }
            if vector.is_null() {
                self.let_go(made);
                continue;
            }
            let to = Address::new(vector.load_plain::<usize>()).offset(i * VALUE);
            // X4 keeps an object that a parameter names, as long as it does.
            values::keep(to, false);
            self.let_go(to);
            to.store_plain::<[u64; 2]>(made.load_plain::<[u64; 2]>());
            values::keep(to, true);
        }
        Some(())
    }

    /// The value at `at` lets go what it holds, as X4 has it: only what is counted.
    fn let_go(&self, at: Address) {
        if values::is_counted(at.load_plain::<u32>()) {
            (self.release)(at);
        }
    }
}

/// Keep the name of an order that is not here any longer, before it is counted.
pub(super) fn name_nameless(ship: u64, number: u64) {
    let before = NAMELESS.load(Relaxed) as usize;
    let tick = if cfg!(test) { 0 } else { gate::tick() }; // a unit test has no gate
    NAMELESS_BY[before % NAMELESS_KEPT].set((tick, ship, number));
}

/// The part of `PERF_NEXT`, each PC's own numbers. See the file's head.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_or_gone", GONE_OUT.load(Relaxed));
    row.hex_u64("sown_or_gone_last", GONE_LAST.load(Relaxed)).append_char(b':');
    let kind = GONE_IN.get();
    let letters = kind.iter().take_while(|&&letter| letter != 0).count();
    row.append_chars(if letters == 0 { b"-" } else { &kind[..letters] });
    row.u64("sown_or_gone_held", GONE_HELD.load(Relaxed));
}

/// The part of the PERF_FRESH row: STEP:SHIP:NUMBER of the last orders that had ended here before their owner named them, the
/// oldest first. What parted two PCs lies before it.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    let all = NAMELESS.load(Relaxed) as usize;
    row.key("sown_or_nameless_by");
    for (i, at) in (all.saturating_sub(NAMELESS_KEPT)..all).enumerate() {
        let (tick, ship, number) = NAMELESS_BY[at % NAMELESS_KEPT].get();
        if i > 0 {
            row.append_char(b'+');
        }
        row.append_u64(tick).append_char(b':').append_hex_u64(ship).append_char(b':').append_hex_u64(number);
    }
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_or_ships", SHIPS.load(Relaxed));
    row.u64("sown_or_made", MADE.load(Relaxed));
    row.u64("sown_or_named", NAMED.load(Relaxed));
    row.u64("sown_or_renamed", RENAMED.load(Relaxed));
    row.u64("sown_or_nameless", NAMELESS.load(Relaxed));
    row.u64("sown_or_quiet", QUIET.load(Relaxed));
    row.u64("sown_or_unknown", UNKNOWN.load(Relaxed));
    row.u64("sown_or_kept", KEPT.load(Relaxed));
    row.u64("sown_or_kept_type", KEPT_TYPE.load(Relaxed));
    row.u64("sown_or_plans", PLANS.load(Relaxed));
    REFUSED.show(row, "sown_or_refused");
    row.u64("sown_or_early", EARLY.load(Relaxed));
    row.u64("sown_or_strangers", STRANGERS.load(Relaxed));
    row.u64("sown_or_too_long", TOO_LONG.load(Relaxed));
    row.u64("sown_or_untold", UNTOLD.load(Relaxed));
    row.u64("sown_or_lost", LOST.load(Relaxed));
    boards::fields(row);
}

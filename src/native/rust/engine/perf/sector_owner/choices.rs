//! One PC chooses for all. X4's mission script `job_helper` gives each new ship a yard, and it runs on every PC. It goes by
//! what a yard pays, which X4 works out from what the yard holds at that moment; by its free slots and the orders that wait
//! there; and by where the ship's commander is. Of a yard in an owned sector the owner has all that some steps before the
//! others hear of it (`records`). So the yard could be another one on each PC, and each owner told that the ship begins
//! there (MEASURED: five games of five stopped by that, the first choice made at steps 1,211 to 1,657).
//! So what the script chooses counts on one PC only, that of the lowest slot somebody plays in: the same one for all. It
//! tells the order: the ship, whose it is to be, the yard, the price. X4 leaves the action out, there too. In the step of
//! the record every PC runs X4's own whole action with these values in the places of the script's, and gives the task the
//! same number.
//! The script does not look at what came of its order: it only counts the yard's free slots down in tables of its own,
//! throws them away, and begins anew 20 to 40 seconds later. When it finds no yard, nothing is told and nobody waits. Its
//! dice are its own (`script_rng`), so that one PC may draw more often than another.
//! A ship whose order is on its way is not told again. Should the PC that chooses leave in that time, the next one may tell
//! a ship that has its order by then: every PC sees that in the record's step, and leaves it out.
//! Other mission scripts that order a ship go on with the task they get: X4 does them at once, as before.
//! WHAT A YARD'S OWN SCRIPT ORDERS ITS OWNER TELLS, THE SAME WAY. A leader who has ships made for his fleet asks the yard he has
//! come to for them (`wanted::ask`), and its script takes as many as its places and wares allow. It runs on the yard's owner's
//! PC alone, so its order would be there alone. The script gets no task, as when X4 makes none, and adds that nothing to the
//! answer, which nobody reads.
//! A ship that waits for its yard lies in no sector. MEASURED in q89-first: from step 3,680 on one order in every round of the
//! script could not be told (`sown_ch_strangers`), and X4 never did it. READING: the ship was made while a sector had an owner, so it
//! has a number of this PC's own list on every PC, and what lies in no sector counts as a stranger with that. It waited for
//! ever. The script that found it runs on every PC, so all have it, by its key. Should one not, `sown_ch_apart` says so.
//! WHICH ORDER COULD NOT BE TOLD (row 606). MEASURED (rslong-0595w22-1, player 1's PC): two between 16,340 and 16,400, and the log did not
//! say what had no name, nor whether the ship was asked for again and told then: no third one came up to the end. So
//! `sown_ch_strange_last` (`PERF_NEXT`, each PC's own) has the last four: the step, what had none (1 the ship, 2 whose it is to be,
//! 4 the yard, added up), X4's type of what stands in the ship's place, and the runtime IDs of the ship and the yard here. An order
//! that is counted and not named there was not a plain one (`EMPTY`).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{faction_tree_node, value};
use x4::{Address, Row, gate};

use super::commands::{Runs, tells};
use super::doings::{ActFn, Node, Place};
use super::events::count;
use super::gives::seen;
use super::lasts::Lasts;
use super::records::{self, Numbers};
use super::trade::sites::{Site, original};
use super::values::{self, Fresh, Maker};
use super::wanted::x4s;
use super::wishes::{self, Asks};
use super::{built, hulls, leave, looks};
use crate::determinism::attention::view_points;
use crate::determinism::scripts::md::script_rng::{self, Running};

/// X4's number of the action, `add_build_to_construct_ship`.
const NUMBER: u32 = 0x669;
/// Its places: the yard,
const YARD: usize = 0x28;
/// the ship,
const SHIP: usize = 0x48;
/// whose it is to be,
const FACTION: usize = 0x58;
/// what it costs,
const PRICE: usize = 0x78;
/// and the script's name for the task.
const TASK_NAME: usize = 0xa8;
/// Those the script leaves empty: a kind of ship, a loadout, wares, for how long.
const EMPTY: [usize; 4] = [0x38, 0x68, 0x88, 0x98];
/// X4 works out a number a script gives, as a whole one: the expression, the script's frame. READING of its machine code: it
/// leaves the number where whole ones go. It was read as a fraction before, from a register X4 had left something else in: a
/// player whose yard builds a ship for somebody was paid by chance.
type NumberFn = extern "C" fn(Address, usize) -> i64;
/// See `NumberFn`.
const AS_NUMBER: u32 = 0xcc_7bc0;
/// X4's type of such a number.
const WHOLE: u32 = 2;
/// In X4's ship: the number of the task that builds it, 0: none. X4's scripts ask for it as `hasbuildingtask`.
const TASK: usize = 0xa60;
/// Which number of the record says that a yard's own script ordered the ship: the one where others say whose a ship was.
const BY_YARD: usize = wishes::FROM;
/// The scripts whose choice is one PC's, by their own names.
const CHOOSES: &[u8] = b".Process_Ships";

/// What this PC chose.
static ASKS: Asks = Asks::new();
/// Left to the PC that chooses.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Orders of other mission scripts that all PCs run: X4 does them at once.
static OTHERS: AtomicU64 = AtomicU64::new(0);
/// The ship had its order already, in a record's step: the same on every PC.
static TWICE: AtomicU64 = AtomicU64::new(0);
/// Ships ordered by a yard's own script: the same on every PC.
static OF_YARDS: AtomicU64 = AtomicU64::new(0);
/// Ships and yards that are told by a key `leave::key_told` does not give.
static BY_ALL: AtomicU64 = AtomicU64::new(0);
/// Orders done, with the ship, the yard and the task's number: the same on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See the head of the file: the orders with something in them that has no name for all.
static STRANGE: Lasts<5, 4> = Lasts::new();

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    STRANGE.clear();
    [&LEFT, &OTHERS, &TWICE, &OF_YARDS, &BY_ALL, &SUM].iter().for_each(|own| own.store(0, Relaxed));
}

/// A script orders a ship at a yard: the action, the script's state, its frame.
pub(super) extern "C" fn on_order(own: Address, state: usize, frame: usize) {
    if !is_held(own, frame) {
        original::<ActFn>(Site::OrderShip)(own, state, frame);
    }
}

/// See `on_order`; true: X4 does nothing now.
fn is_held(own: Address, frame: usize) -> bool {
    let is_work = super::is_shared() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || leave::is_everybodys() {
        return false;
    }
    let is_given = |at: usize| own.offset(at).load_plain::<u32>() != 0;
    let runs = tells();
    if runs != Runs::Everyone {
        if runs == Runs::Here {
            let is_plain = !EMPTY.into_iter().any(is_given);
            ASKS.ask_from(records::CHOICE, order(own, frame).filter(|_| is_plain), 1);
        }
        hulls::gives_nothing(own.offset(TASK_NAME), frame);
        return true;
    }
    let Some(Running::Mission(script)) = script_rng::running() else {
        return false;
    };
    let first = records::first_there();
    if first == 0
        || !chooses(&looks::name_of(Address::new(script)))
        || !is_given(SHIP)
        || EMPTY.into_iter().any(is_given)
    {
        count(&OTHERS);
        return false;
    }
    if first == view_points::local_slot_now() {
        ASKS.ask(records::CHOICE, order(own, frame));
    } else {
        count(&LEFT);
    }
    true
}

/// The choice of the script `file.cue` is one PC's.
pub(super) fn chooses(name: &[u8]) -> bool {
    let length = name.iter().position(|&letter| letter == 0).unwrap_or(name.len());
    name[..length].ends_with(CHOOSES)
}

/// The key of what the script has found, the runtime ID `own`: it runs on every PC, and all have it. So they have a ship that
/// waits to be built, which a yard's own script is asked for.
fn key_of_found(own: u64) -> Option<u64> {
    leave::key_told(own).or_else(|| leave::key_by_all(own).inspect(|_| count(&BY_ALL)))
}

/// What the action `own` of the script in `frame` orders: the ship, whose, the yard, the price. None: something in it can
/// not be told.
fn order(own: Address, frame: usize) -> Option<[u64; 4]> {
    let object = |at: usize| {
        seen(own.offset(at), frame, |kind, held| {
            Some(held).filter(|_| kind == value::TYPE_COMPONENT).and_then(key_of_found)
        })
    };
    let faction = seen(own.offset(FACTION), frame, |kind, held| {
        let own = Address::new(held as usize);
        if kind == value::proposed::TYPE_FACTION && !own.is_null() { values::name_hash(own) } else { None }
    });
    let price = own.offset(PRICE);
    let is_free = price.load_plain::<u32>() == 0;
    let price = if is_free { 0 } else { x4s::<NumberFn>(AS_NUMBER)(price, frame) };
    let (ship, yard) = (object(SHIP), object(YARD));
    let lacks = nameless([ship, faction, yard]);
    if lacks != 0 {
        let [(kind, ship), (_, yard)] =
            [SHIP, YARD].map(|at| seen(own.offset(at), frame, |kind, held| (kind, held)));
        STRANGE.add([gate::tick(), lacks, kind.into(), ship, yard]);
    }
    Some([ship?, faction?, yard?, price.cast_unsigned()])
}

/// Which of the ship, its faction and the yard have no name for all: a number with a bit for each.
pub(super) fn nameless(names: [Option<u64>; 3]) -> u64 {
    names.iter().enumerate().fold(0, |all, (at, name)| all | u64::from(name.is_none()) << at)
}

/// The faction whose name has this hash, as a script's value holds it.
fn faction(name: u64) -> Option<Address> {
    let [_, factions] = (Maker::of_x4(leave::runtime_of).tables)();
    values::entry(factions, name).map(|node| node.offset(faction_tree_node::proposed::FACTION))
}

/// Every PC, in the record's step: the ship is ordered.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |numbers| {
        let &[ship, whose, yard, price, ..] = numbers;
        let Some((at, whose)) = leave::here(ship).filter(|_| leave::here(yard).is_some()).zip(faction(whose))
        else {
            return false;
        };
        let task = || at.offset(TASK).load_plain::<u64>();
        if task() != 0 {
            count(&TWICE);
            return false;
        }
        let mut node = Node::new(NUMBER);
        node.put(Place::Asked(YARD), value::TYPE_COMPONENT, leave::runtime_of(yard));
        node.put(Place::Asked(SHIP), value::TYPE_COMPONENT, leave::runtime_of(ship));
        node.put(Place::Asked(FACTION), value::proposed::TYPE_FACTION, whose.value() as u64);
        node.put(Place::Asked(PRICE), WHOLE, price);
        built::with_word(ship, yard, || {
            let mut frame = Fresh::new(); // X4 only asks it for its name, for a line in its log
            let action = Address::new(node.0.as_ptr().expose_provenance());
            original::<ActFn>(Site::OrderShip)(action, 0, frame.at().value());
            0
        });
        let sum = built::more(SUM.load(Relaxed), ship, yard, task());
        SUM.store(sum, Relaxed);
        let is_ordered = task() != 0;
        OF_YARDS.fetch_add((is_ordered && numbers[BY_YARD] != 0).into(), Relaxed);
        is_ordered
    });
}

/// The part of the row with the youngest counters.
pub(super) fn next_fields(row: &mut Row<'_>) {
    STRANGE.field(row, "sown_ch_strange_last");
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ch_of_yards", OF_YARDS.load(Relaxed));
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ch_told", &ASKS.told),
        ("sown_ch_left", &LEFT),
        ("sown_ch_late", &ASKS.late),
        ("sown_ch_others", &OTHERS),
        ("sown_ch_strangers", &ASKS.strangers),
        ("sown_ch_by_all", &BY_ALL),
        ("sown_ch_unsent", &ASKS.unsent),
        ("sown_ch_done", &ASKS.done),
        ("sown_ch_void", &ASKS.void),
        ("sown_ch_twice", &TWICE),
        ("sown_ch_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_ch_sum", SUM.load(Relaxed));
}

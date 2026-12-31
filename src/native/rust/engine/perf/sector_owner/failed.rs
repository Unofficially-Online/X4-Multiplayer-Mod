//! WHAT A SHIP COULD NOT DO. When an order of a player's ship fails, its script notes that at the ship, and the map shows a red
//! line with the reason until the player takes it away or the order succeeds. In a sector with an owner that script runs on
//! one PC alone. MEASURED (failures.py on both saves of near27-save and near24-save): three of the player's ships had such a
//! line on PC 1 and none on PC 2. A player whose trader stopped in a friend's sector was not told why.
//!
//! X4 notes it at once where the script runs, for the script goes on by it, and the owner tells it: the ship, the order by the
//! name the others know it by (`order_names`), the reason, and the number the line got. In the record's step every other PC
//! lets X4 note the same at its copy of the ship, and gives the line that number: a click that takes it away names it so.
//! X4 takes a line away when its order is tried again, succeeds or is made anew. All that is the owner's work, too. So which
//! lines a ship has goes with its list of orders (`order_lists`), and a copy lets go of all others. X4 makes the copy's orders
//! anew for each such list, and would forget lines with that: they are put aside for so long (`kept`).
//! X4 keeps such lines for the ships of its player alone (READING: 0x107fd50). A ship of another player's company is shown to
//! it as that player's while it does so, as for whatever else a ship does for its player (`faction_present`).
//!
//! `sown_fd_sum` is the same on every PC. Each PC's own: `sown_fd_told`, lines it told; `_done` and `_gone`, those of other PCs
//! that it wrote and took away, above 0 where this stands; `_missed`: the ship or the order is not here; `_unsent`, no room
//! among the records, has the goal 0.
//! Not covered: the reason is in the owner's language. An order that came and failed before the others heard of it
//! (`order_lists`: half a second) leaves no line there. A line about what a ship did without an order goes at a hand-over, on
//! every PC: X4 takes it away where that is made anew.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{ai_order, component, controllable};
use x4::{Address, Row, gate, guard, lockstep};

use super::commands::{Runs, tells};
use super::events::count;
use super::values::{self, Reader};
use super::wanted::x4s;
use super::{leave, news, order_names, pilot};
use crate::determinism::attention::view_points;
use crate::players::factions::faction_present;

/// X4 notes that an order has failed: its ship, the order, the reason, whether it is one of those that come again and again.
/// The line's number, 0: it keeps none.
pub(super) type NoteFn = extern "C" fn(Address, Address, Address, u8) -> u32;
/// X4 takes the line of an order away: the ship's orders, the order, whether the line goes, too, not only its tie to the order.
type ClearFn = extern "C" fn(Address, Address, u8) -> u64;

/// See `NoteFn`. A script comes to it at one place, where `trade::sites` stands.
pub(super) const NOTE: u32 = 0x46_3f20;
/// See `ClearFn`.
const CLEAR: u32 = 0x108_00f0;

/// The first word of such news, where that for a script has its `news::Ear`.
pub(super) const CODE: u32 = 22;
/// Letters of a reason, at most.
const LETTERS: usize = 400;
/// A ship: the first and the end of its lines, and the end of their room.
const LINES: usize = controllable::ORDERS + 0x18;
/// More than X4 keeps of one ship.
const LINES_MAX: usize = 64;
/// A line: its number,
const NUMBER: usize = 8;
/// and the number of its order.
const OF_ORDER: usize = 0x18;
/// The state of an order that is at work: X4 notes nothing of one that has not begun.
const AT_WORK: u32 = 6;
/// The random word's domain of `SUM`, "X4LFAILD".
const DOMAIN: u64 = 0x5834_4c46_4149_4c44;

/// See above: `sown_fd_told`,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// `sown_fd_done`,
static DONE: AtomicU64 = AtomicU64::new(0);
/// `sown_fd_gone`,
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// `sown_fd_missed`,
static MISSED: AtomicU64 = AtomicU64::new(0);
/// `sown_fd_unsent`
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// and `sown_fd_sum`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// News of this PC's own that came back: nothing is left to do.
static OWN: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&TOLD, &DONE, &TAKEN, &MISSED, &UNSENT, &SUM, &OWN].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The lines of the live `ship`.
fn lines(ship: Address) -> impl Iterator<Item = Address> {
    let [first, end] = ship.offset(LINES).load_plain::<[usize; 2]>();
    let places = (first..end).step_by(size_of::<Address>()).take(LINES_MAX);
    places.map(|at| Address::new(at).load_plain::<Address>())
}

/// The number of the live `line`.
fn number_of(line: Address) -> u32 {
    line.offset(NUMBER).load_plain::<u32>()
}

/// The live `ship` has a line of its order with this `number`.
pub(super) fn names(ship: Address, number: u64) -> bool {
    number != 0 && lines(ship).any(|line| line.offset(OF_ORDER).load_plain::<u64>() == number)
}

/// The bit of the line with this `number` in `held`. X4 gives the lowest number that is free, from 1 on; 0: there is none for
/// so high a one, which stays.
pub(super) const fn bit(number: u32) -> u64 {
    if number < u64::BITS { 1 << number } else { 0 }
}

/// Which lines the live `ship` has: a bit for each.
pub(super) fn held(ship: Address) -> u64 {
    lines(ship).fold(0, |all, line| all | bit(number_of(line)))
}

/// A line with this `number` goes from a copy when its owner has those in `held`.
pub(super) const fn goes(number: u32, held: u64) -> bool {
    bit(number) != 0 && bit(number) & held == 0
}

/// Another PC than the owner: `run` makes the orders of its copy of `ship` anew, and the lines stay, but those that are not in
/// `held`, which the owner has no longer.
pub(super) fn kept<T: Default>(ship: Address, held: u64, run: impl FnOnce() -> T) -> T {
    let room = ship.offset(LINES);
    let own = room.load_plain::<[usize; 3]>();
    room.store_plain::<[usize; 3]>([0; 3]);
    let done = guard::finally(run, || room.store_plain::<[usize; 3]>(own));
    // The orders they were of are gone.
    lines(ship).for_each(|line| line.offset(OF_ORDER).store_plain::<u64>(0));
    for _ in 0..LINES_MAX {
        let Some(line) = lines(ship).find(|&line| goes(number_of(line), held)) else { break };
        if !take_away(ship, line) {
            break;
        }
        count(&TAKEN);
    }
    done
}

/// X4 does `run` for `ship`, which it takes for one of its player's when it is any player's.
fn as_its_players<T: Default>(ship: Address, run: impl FnOnce() -> T) -> T {
    let is_open = faction_present::sim_enter(Opaque::of_value(ship.value()));
    guard::finally(run, || {
        if is_open {
            faction_present::sim_leave();
        }
    })
}

/// A script says that the live `order` of the live `ship` has failed, and why.
pub(super) extern "C" fn on_failed(ship: Address, order: Address, reason: Address, again: u8) -> u32 {
    let note = || x4s::<NoteFn>(NOTE)(ship, order, reason, again);
    if !super::requested() || !gate::on_frame_thread() || ship.is_null() || order.is_null() {
        return note();
    }
    match tells() {
        Runs::Everyone => as_its_players(ship, note),
        Runs::Elsewhere => 0,
        Runs::Here => {
            let number = as_its_players(ship, note);
            if number != 0 {
                tell(ship, order, [number, again.into()], reason);
            }
            number
        }
    }
}

/// Tell the others the line `number` of `ship`.
fn tell(ship: Address, order: Address, [number, again]: [u32; 2], reason: Address) {
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    let letters = values::first_letters(reason, LETTERS);
    let is_sent = leave::key_with_drones(runtime).is_some_and(|key| {
        news::send(|out| {
            out.word(CODE);
            [key, order_names::called_here(order)].into_iter().for_each(|long| out.long(long));
            [number, again].into_iter().for_each(|word| out.word(word));
            out.letters(letters.bytes());
        })
    });
    count(if is_sent { &TOLD } else { &UNSENT });
}

/// Every PC in the record's step: the PC in `slot` tells of a line. None: the news are not whole.
pub(super) fn go(slot: u32, mut from: Reader<'_>) -> Option<&'static AtomicU64> {
    let (key, called, number, again) = (from.long()?, from.long()?, from.word()?, from.word()?);
    let reason = from.letters()?;
    let what = lockstep::seed(called, number.into(), again.into(), values::hash(reason), 0, 0);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, what, 0, 0), Relaxed);
    if slot == view_points::local_slot_now() {
        return Some(&OWN);
    }
    let ship = leave::here(key).filter(|&ship| pilot::is_ship(ship));
    let is_done = ship.is_some_and(|ship| write(ship, called, [number, again], reason));
    Some(if is_done { &DONE } else { &MISSED })
}

/// X4 notes at this PC's copy of `ship` that its order which is `called` so has failed, in a line with this `number`.
fn write(ship: Address, called: u64, [number, again]: [u32; 2], reason: &[u8]) -> bool {
    let Some(order) = order_names::find(ship, called) else {
        return false;
    };
    // The copy may not have heard yet that the order is at work, or have heard already that it has failed.
    let state = order.offset(ai_order::STATE);
    let was = state.load_plain::<u32>();
    state.store_plain::<u32>(AT_WORK);
    order.offset(ai_order::proposed::FAILED).store_plain::<u8>(0);
    let text = values::string(reason);
    let text = Address::new(text.as_ptr().expose_provenance());
    let note = || as_its_players(ship, || x4s::<NoteFn>(NOTE)(ship, order, text, again as u8));
    let own = guard::finally(note, || state.store_plain::<u32>(was));
    if own == 0 {
        return false;
    }
    if own != number && lines(ship).all(|line| number_of(line) != number) {
        let line = lines(ship).find(|&line| number_of(line) == own);
        line.into_iter().for_each(|line| line.offset(NUMBER).store_plain::<u32>(number));
    }
    true
}

/// What X4 reads of an order when it takes its line away: its number and that it has failed.
#[repr(C, align(16))]
struct Failed([u64; 16]);

/// X4 takes `line` away from this PC's copy of `ship`: by an order of ours that it is tied to for that.
fn take_away(ship: Address, line: Address) -> bool {
    let mut order = Failed([0; 16]);
    let at = Address::new(order.0.as_mut_ptr().expose_provenance());
    at.offset(ai_order::ID).store_plain::<u64>(u64::MAX);
    at.offset(ai_order::proposed::FAILED).store_plain::<u8>(1);
    line.offset(OF_ORDER).store_plain::<u64>(u64::MAX);
    x4s::<ClearFn>(CLEAR)(ship.offset(controllable::ORDERS), at, 1) != 0
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_fd_told", &TOLD),
        ("sown_fd_done", &DONE),
        ("sown_fd_gone", &TAKEN),
        ("sown_fd_missed", &MISSED),
        ("sown_fd_unsent", &UNSENT),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex64("sown_fd_sum", SUM.load(Relaxed));
}

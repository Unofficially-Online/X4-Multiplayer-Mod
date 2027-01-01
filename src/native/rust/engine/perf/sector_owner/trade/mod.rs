//! What a script of an owned sector does to trade reaches every PC. The script runs on the owner alone, but a promise it
//! makes stands in the lists of a station that may be sectors away, and a transfer X4 carries out with events of its own,
//! which run on every PC. So the owner's script makes its trade and its order at once, because it goes on with them; what
//! touches anybody else is held back, told (`records`), and done on every PC, the owner too, in one step.
//! A deal is told by what it is about, never by a pointer or a runtime ID; its number is paired (`pairs`).
pub(super) mod air;
#[cfg(test)]
mod air_tests;
pub(super) mod deal;
pub(crate) mod follows;
#[cfg(test)]
mod follows_tests;
pub(super) mod freights;
pub(super) mod holds;
#[cfg(test)]
mod holds_tests;
mod lowered;
mod pairs;
pub(super) mod purges;
pub(super) mod refits;
#[cfg(test)]
mod purges_tests;
mod searches;
pub(super) mod sites;
pub(super) mod stowed;
#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, guard, lockstep};

use super::commands::{Runs, tells};
use super::events::Kinds;
use super::gives::{End, end_of};
use super::records::{self, Numbers};
use super::{Decides, decides, dug, leave, local, numbers, pilot, purse, stock, supplied, travel, undone};
use crate::determinism::attention::view_points;
pub(super) use deal::Course;
use deal::{AT_START, NOT_BOOKED, Source, Terms, Trade, WRECK};
use pairs::Pairs;
use sites::Site;

/// Kinds: a script made a deal and the ship's order for it,
pub(super) const MADE: u8 = 1;
/// or a deal without an order;
pub(super) const NEW: u8 = 2;
/// a transfer starts;
pub(super) const START: u8 = 3;
/// the ship's order about a deal is over;
pub(super) const END: u8 = 4;
/// a booking by hand, or its end;
pub(super) const HAND: u8 = 5;
/// ore, gas or scrap was taken from a field;
pub(super) const FIELD: u8 = 6;
/// a station is to renew its offers;
pub(super) const RENEW: u8 = 7;
/// a miner tells a field that it comes, or no longer does.
pub(super) const CLAIM: u8 = 8;
/// a station's wares are to be made that are due.
pub(super) const STOCK: u8 = 9;
/// a deal is about less than it was (`lowered`).
pub(super) const LOWERED: u8 = 10;
/// A station is to make its drones and missiles,
pub(super) const SUPPLY: u8 = 11;
/// or has taken some apart (both: `supplied`).
pub(super) const APART: u8 = 12;
/// A ship took ore or a crate aboard beside a player (`stowed`).
pub(super) const STOWED: u8 = 13;
/// A load of a deal by drones landed or was lost, or nobody is left to bring the rest (`air`).
pub(super) const AIR: u8 = 14;
/// The kinds of the trade door (`records::DOORS`).
pub(super) const KINDS: [u8; 2] = [MADE, 31];

/// Trades with two numbers at one time, at most: X4 has some 3,000 running deals in a busy save.
const PAIRS_MAX: usize = 4096;
/// Deals whose end is told and not done, at most: a few steps' worth.
const ENDS_MAX: usize = 256;
/// Stations remembered for `RENEWED`.
const STATIONS: usize = 64;
/// Steps in which a station is told to renew its offers once: one second of the game.
const RENEW_EVERY: u64 = 30;
/// Steps after which the names of trades have another round (`name_anew`): a join takes longer.
const ROUND_STEPS: u64 = 16;
/// In what `how_told` says: the offers are to be made anew. None of the marks it tells.
pub(super) const RENEWS: u32 = 0x100;
/// There: on the owner's PC X4 would do it by drones. No such mark either.
pub(super) const BY_DRONES: u32 = 0x200;
/// Yes or no of X4's order function, beside the ship, the offer, the amount and the price.
const ANSWERS: usize = 7;
/// Where they stand above the marks in one number.
const ANSWERS_AT: u32 = 32;
/// There: the station is the buyer.
const BUYER_AT: u32 = 40;
/// There: a station makes the ware or needs it (`Source::Production`).
const PRODUCTION_AT: u32 = 41;

/// See `PAIRS_MAX`.
static PAIRS: Pairs<PAIRS_MAX> = Pairs::new();
/// The round of the names given now, the same on every PC.
static ROUND: AtomicU32 = AtomicU32::new(0);
/// Trades of this PC whose end it has told; until that is done X4 must believe that the order still stands. The name is
/// not used.
static ENDS: Pairs<ENDS_MAX> = Pairs::new();
/// The last stations told to renew, each with the step.
static RENEWED: [Cell<[u64; 2]>; STATIONS] = [const { Cell::new([0; 2]) }; STATIONS];

/// X4 makes a trade and its order for a script: the station is not to know yet.
static MAKING: AtomicBool = AtomicBool::new(false);
/// The action that takes from a field runs for a script.
static TAKING: AtomicBool = AtomicBool::new(false);
/// A told transfer starts: the owner has looked whether the ship is docked, and this is what X4 hears here (`Look`).
static AGREED: AtomicU8 = AtomicU8::new(Look::Nothing as u8);
/// What X4 found in the last look of a script's transfer (`Look`).
static LOOKED: AtomicU8 = AtomicU8::new(Look::Nothing as u8);
/// What X4 reads as "docked", and as "not docked".
static ANSWER: [AtomicU64; 2] = [AtomicU64::new(1), AtomicU64::new(0)];
/// X4's code is not as known: the session ends.
static REFUSED: AtomicBool = AtomicBool::new(false);

/// Which kinds of records `Count::Strangers` counts.
static UNTOLD: Kinds = Kinds::new();
/// Transfers this PC started for its sectors with no script: a scrap work that takes a thing apart. Nobody is told.
static SCRAPS: AtomicU64 = AtomicU64::new(0);
/// Wrecks that were sold to a station by a record: the same on every PC.
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// See `heard_of`: trades that were done, had not begun, were under way, were gone.
static HEARD: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// What they said of their goods, in any order: the same on every PC, or a mission counts another delivery there.
static HEARD_SUM: AtomicU64 = AtomicU64::new(0);
/// The pilot whose scripts end now, on the owner of its sector; 0: none.
static ENDED: AtomicUsize = AtomicUsize::new(0);
/// The end of a trade is done, on every PC (`go_end`).
static ENDING: AtomicBool = AtomicBool::new(false);
/// Orders about trades of ships in owned sectors that ended on this PC in a record's step: X4 ended their trades at once
/// before.
static HELD: AtomicU64 = AtomicU64::new(0);
/// The scripts of a pilot end on a PC where they stood still: what they clean up is old, and the owner tells what is
/// not.
static MUTED: AtomicBool = AtomicBool::new(false);
/// Times a script of another PC's sector was to do something here, and did not.
static STILL: AtomicU64 = AtomicU64::new(0);

/// Whether the two of a transfer are docked, as X4's questions (`Question`) had it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(super) enum Look {
    /// It did not ask.
    Nothing,
    /// They are.
    Docked,
    /// They are not, and it sends drones.
    Drones,
    /// They are not, the second time neither: nothing would go.
    Neither,
}

/// Which of its three questions X4 asks in a transfer (0x40bac0). A big ship is one of class L or XL (their slot 0x2320).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Question {
    /// Neither of the two is a big ship: this is the only one, and drones bring nothing there.
    Only,
    /// One is: the first. For two big ones a no is enough, and X4 sends drones.
    First,
    /// And the second, less strict: whether drones can bring it.
    Second,
}

/// Where X4 asks them (9.00). They are the first of `sites`' calls, in this order.
pub(super) const QUESTIONS: [(u32, Question); 3] =
    [(0x40_c11b, Question::Only), (0x40_c1fb, Question::First), (0x40_c256, Question::Second)];

/// What is counted.
#[derive(Clone, Copy)]
enum Count {
    /// Records done, by kind (`MADE` is the first), the same on every PC.
    Kinds,
    /// Held back and not told: only this PC has the ship or the station.
    Strangers = 9,
    /// Told, but the trade, a party or the ware is not here.
    Missing,
    /// X4 did not start a transfer the owner had started.
    NotStarted,
    /// The people of a deal, or that its ware comes from no production, which a record does not say.
    Extras,
    /// Transfers of this PC's scripts that X4 does by drones (`air`).
    Drones,
    /// The end of a trade that came while its order's end was on its way.
    Stays,
    /// The end of a trade asked for by a script that ends because its ship leaves the sector: the order stays, so does it.
    Kept,
    /// A field was not the one the owner meant.
    Moved,
    /// A ship's holds were not the owner's when it crossed into another sector.
    CargoApart,
    /// A script booked in a way that is not told.
    Untold,
    /// The end of an order of a ship another PC decides for: that PC tells it.
    EndLeft,
    /// A trade whose goods had come ended when the orders of its ship were made anew.
    EndedHere,
    /// No room for a trade: the session stops.
    Lost,
}

/// How many there are.
const COUNTS: usize = Count::Lost as usize + 1;
/// Their names in the row.
const NAMES: [&str; COUNTS] = [
    "sown_td_made",
    "sown_td_new",
    "sown_td_start",
    "sown_td_end",
    "sown_td_hand",
    "sown_td_field",
    "sown_td_renew",
    "sown_td_claim",
    "sown_td_stock",
    "sown_td_strangers",
    "sown_td_missing",
    "sown_td_not_started",
    "sown_td_extras",
    "sown_td_drones",
    "sown_td_stays",
    "sown_td_kept",
    "sown_td_moved",
    "sown_td_cargo_apart",
    "sown_td_untold",
    "sown_td_end_left",
    "sown_td_ended_here",
    "sown_td_lost",
];
/// See `Count`.
static COUNTERS: [AtomicU64; COUNTS] = [const { AtomicU64::new(0) }; COUNTS];

impl Count {
    /// One more.
    fn add(self) {
        COUNTERS[self as usize].fetch_add(1, Relaxed);
    }
}

/// The ship whose script runs now, when this PC decides for its sector and what the script does has to be told.
pub(super) fn script() -> Option<Address> {
    if !super::requested() || !gate::active() || gate::boot_phase() != 3 || leave::is_as_is() {
        return None;
    }
    let ended = Some(ENDED.load(Relaxed)).filter(|&pilot| pilot != 0 && gate::on_frame_thread());
    ended.or_else(local::own_script).map(Address::new)
}

/// The scripts of somebody in this PC's own sector end now (`ending`).
pub(super) fn is_ending() -> bool {
    ENDED.load(Relaxed) != 0 && gate::on_frame_thread()
}

/// Nothing is done or told now, see `MUTED`; nor when X4 ends the scripts of somebody who died in another PC's sector, a
/// step after the death's record: they stood still here, and the owner tells what its own do then. What they do in a
/// record's step (`leave::is_as_is`), every PC does: an order from outside ends the one before it, on each alike.
pub(super) fn muted() -> bool {
    if !gate::on_frame_thread() {
        return false;
    }
    if MUTED.load(Relaxed) {
        return true;
    }
    let still = super::requested()
        && gate::boot_phase() == 3
        && stands_still(leave::is_as_is(), local::is_still_script);
    STILL.fetch_add(still.into(), Relaxed);
    still
}

/// Whether what a script does now is another PC's to tell; `is_as_is`: every PC does it, in a record's step.
pub(super) fn stands_still(is_as_is: bool, is_still_script: impl FnOnce() -> bool) -> bool {
    !is_as_is && is_still_script()
}

/// `stop` ends the scripts of `pilot`, whose ship leaves an owned sector. Where the scripts ran (`own`), what they clean
/// up is told to every PC as all they did before; elsewhere it is not done.
pub(super) fn ending(pilot: Address, own: bool, stop: impl FnOnce()) {
    MUTED.store(!own, Relaxed);
    ENDED.store(if own { pilot.value() } else { 0 }, Relaxed);
    guard::finally(stop, || {
        MUTED.store(false, Relaxed);
        ENDED.store(0, Relaxed);
    });
}

/// Tell `numbers`, when every part of them has a key. False: only this PC knows one of them.
fn tell(kind: u8, numbers: Option<Numbers>) -> bool {
    match numbers {
        Some(numbers) => {
            records::tell(kind, &numbers);
            true
        }
        None => {
            Count::Strangers.add();
            UNTOLD.add(kind.into());
            false
        }
    }
}

/// Keep the pair; without room this PC would name another trade than it means.
fn pair(name: u64, number: u64) {
    if !PAIRS.add(name, number, |number| Trade::find(number).is_some()) {
        Count::Lost.add();
    }
}

/// The key of `object`, 0 for none; None: only this PC has it.
fn key_or_none(object: Address) -> Option<u64> {
    if object.is_null() { Some(0) } else { deal::key(object) }
}

/// Two halves in one number.
fn halves(low: u32, high: u32) -> u64 {
    u64::from(low) | u64::from(high) << 32
}

/// They apart again.
const fn apart(both: u64) -> [u32; 2] {
    [both as u32, (both >> 32) as u32]
}

/// The marks of a trade, and in the same number where its ware comes from.
fn marks_of(terms: &Terms) -> u64 {
    u64::from(terms.marks) | u64::from(terms.source == Source::Production) << PRODUCTION_AT
}

/// What `marks_of` says of the source.
fn source_of(marks: u64) -> Source {
    if marks >> PRODUCTION_AT & 1 != 0 { Source::Production } else { Source::Unsaid }
}

/// The name of this PC's trade `number` for all PCs. One that has no name yet, because a script made it without an
/// order, is told now. None: a party in it is only here.
fn named(number: u64) -> Option<u64> {
    if let Some(name) = PAIRS.name(number) {
        return Some(name);
    }
    if !numbers::is_own(number) {
        return Some(number);
    }
    let trade = Trade::find(number)?;
    let terms = trade.terms()?;
    let partner = trade.partner();
    let partner = if partner == 0 { 0 } else { leave::key_of(partner)? };
    let name = own_name(number)?;
    if trade.has_more() {
        Count::Extras.add();
    }
    pair(name, number);
    let [seller, buyer] = terms.parties;
    let amounts = halves(terms.amount, terms.desired);
    let marks = marks_of(&terms);
    records::tell(NEW, &[name, seller, buyer, terms.ware, terms.price, amounts, marks, partner]);
    Some(name)
}

/// The name of a trade this PC has made now with the number `number`.
fn own_name(number: u64) -> Option<u64> {
    pairs::name_of(view_points::local_slot_now(), ROUND.load(Relaxed) as u16, number)
}

/// Every PC in step `tick`, in which the sectors may have owners again behind a join: who plays in a slot from now on may be
/// somebody else than before, so what they name has another round.
pub(super) fn name_anew(tick: u64) {
    ROUND.store((tick / ROUND_STEPS) as u32, Relaxed);
}

/// How many trades with two numbers this PC keeps.
pub(super) fn pair_count() -> usize {
    PAIRS.count()
}

/// The name and the number here of the trade at `at` among them.
pub(super) fn pair_at(at: usize) -> Option<[u64; 2]> {
    PAIRS.at(at)
}

/// On the PC that joins: the trade `name` has the number `number` on the PC that saved, and so here. False: no room.
pub(super) fn take_pair(name: u64, number: u64) -> bool {
    PAIRS.add(name, number, |_| true)
}

/// One number made of the names of all trades with two numbers that still go on: the same on every PC.
pub(super) fn names_sum() -> u64 {
    let all = (0..PAIRS.count()).filter_map(|at| PAIRS.at(at));
    let goes_on = all.filter(|&[_, number]| Trade::find(number).is_some());
    goes_on.fold(0, |sum, [name, _]| sum.wrapping_add(lockstep::mix(name)))
}

/// The name of this PC's trade `number`; None: no other PC has been told of it.
pub(super) fn name(number: u64) -> Option<u64> {
    if numbers::is_own(number) { PAIRS.name(number) } else { Some(number) }
}

/// How far the trade `number` of this PC has come.
pub(super) fn course(number: u64) -> Course {
    Trade::find(number).map_or(Course::Done, Trade::course)
}

/// The goods of the trade `number` have come and the order of `ship` it was left to goes: X4 ends it with its booking here,
/// and leaves the ship's money alone, for its list of orders is not the same on every PC now.
fn end_here(ship: Address, number: u64) {
    if Trade::find(number).is_some() {
        Count::EndedHere.add();
        purse::held(|| sites::original::<sites::EndFn>(Site::End)(ship, number));
    }
}

/// The goods of the trade `number` had come when the orders of `ship` were made anew, and the order X4 left it to goes. Its owner
/// tells the end, so it ends on every PC in one step, whether the copy of the ship there has that order or not. Each PC whose
/// copy had it ended it by itself, and on the others it stood for 200 steps behind the opening (`purges`; MEASURED,
/// s4-0557b-20-starts: `sown_td_ended_here` 1 and 0 from 3,500 on, `sown_pg_left` 0 and 1 from 3,800 on). In a sector that is
/// everybody's nobody tells it: there each PC ends it, as before.
/// Not covered: a ship that crosses into the sector of another owner in the second its goods have come (a docked ship does not).
pub(super) fn end_left(ship: Address, number: u64) {
    match decides(local::sector_key(ship.value())) {
        Decides::Here => over(ship, number),
        Decides::Elsewhere => {}
        Decides::Everyone => end_here(ship, number),
    }
}

/// How far the trade `name` has come here, Some(None): there is none any more. None: it is not made here yet, or `name` is 0.
pub(super) fn now(name: u64) -> Option<Option<Course>> {
    let number = Some(name).filter(|&name| name != 0).and_then(number)?;
    Some(Trade::find(number).map(Trade::course))
}

/// This PC's number of the trade `name`; None: the trade is not made here yet.
pub(super) fn number(name: u64) -> Option<u64> {
    if name & pairs::MADE == 0 { Some(name) } else { PAIRS.number(name) }
}

/// The same for a mission script that hears of it in a told event. How far the trade has come here is counted: one that is
/// gone says nothing, and one whose goods still move says another amount than on its owner's PC. X4 says that a transfer
/// is over when all goods have come, and marks the trade: it stands for a second more.
pub(super) fn heard_of(name: u64) -> Option<u64> {
    let own = number(name);
    let trade = own.and_then(Trade::find);
    match trade.map(|trade| (trade.is_ending(), trade.course())) {
        Some((true, _) | (_, Course::Done)) => &HEARD[0],
        Some((_, Course::Promised)) => &HEARD[1],
        Some((_, Course::UnderWay)) => &HEARD[2],
        None => &HEARD[3],
    }
    .fetch_add(1, Relaxed);
    if let Some(trade) = trade {
        let [to_come, come] = trade.amounts();
        HEARD_SUM.fetch_add(x4::lockstep::mix(x4::lockstep::mix(name) ^ halves(to_come, come)), Relaxed);
    }
    own
}

/// The keys of the two sides of this PC's trade `number`, for `passing`; 0: nobody, or nobody all PCs know.
fn sides(number: u64) -> [u64; 2] {
    Trade::find(number).and_then(Trade::terms).map_or([0; 2], |terms| terms.parties)
}

/// The sector in which this PC's trade `number` is worked out (`sector_of`); None: there is none, or it is nowhere.
pub(super) fn sector(number: u64) -> Option<u64> {
    let sides = Trade::find(number)?.sides();
    sector_of(
        sides.map(|side| side.map_or((true, 0), |at| (pilot::is_ship(at), local::sector_key(at.value())))),
    )
}

/// See `sector`, of the two in it whether each is a ship and the sector it lies in, 0: in none. Where the station is: a ship
/// that is still to come may be somewhere else. Of two ships the first that is anywhere.
pub(super) fn sector_of(sides: [(bool, u64); 2]) -> Option<u64> {
    let is_there = |own: &&(bool, u64)| own.1 != 0;
    let station = sides.iter().filter(is_there).find(|own| !own.0);
    station.or_else(|| sides.iter().find(is_there)).map(|own| own.1)
}

/// This PC's number of the trade `name`, and who beside the live `ship` is in it: what X4 writes into its books for money.
pub(super) fn other_side(name: u64, ship: Address) -> (u64, Address) {
    let own = number(name).and_then(Trade::find);
    let other = own.and_then(|own| own.other_than(ship));
    (own.map_or(0, Trade::number), other.unwrap_or(Address::NULL))
}

/// A script orders a ship to trade: X4 makes the trade and the order at once, the station's booking is told, and what the
/// ship is to pay with (`purse`).
extern "C" fn on_order(
    ship: Address,
    offer: u64,
    amount: u32,
    price: u64,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
) -> Address {
    if muted() {
        return Address::NULL;
    }
    let make =
        || sites::original::<sites::OrderFn>(Site::Order)(ship, offer, amount, price, a, b, c, d, e, f, g);
    let by_company = f as u8 != 0;
    if script().is_none() {
        if !purse::is_told(ship) {
            return make();
        }
        // A click: every PC makes this order in the same step, but for the money each has its own list of the ship's orders.
        let (order, would) = purse::held(make);
        if !order.is_null()
            && purse::is_ours(ship)
            && let Some(name) = name(deal::trade_of(order))
        {
            purse::pays(ship, name, would, by_company);
        }
        return order;
    }
    MAKING.store(true, Relaxed);
    let (order, would) = guard::finally(|| purse::held(make), || MAKING.store(false, Relaxed));
    if order.is_null() {
        return order;
    }
    let number = deal::trade_of(order);
    if tell(MADE, made(ship, number, [a, b, c, d, e, f, g]))
        && let Some(name) = name(number)
    {
        purse::pays(ship, name, would, by_company);
    }
    order
}

/// The record of the trade `number` a script of `ship` has just made.
fn made(ship: Address, number: u64, answers: [usize; ANSWERS]) -> Option<Numbers> {
    let trade = Trade::find(number)?;
    let terms = trade.terms()?;
    let ship = deal::key(ship)?;
    let name = own_name(number)?;
    if trade.has_more() {
        Count::Extras.add();
    }
    pair(name, number);
    let [seller, buyer] = terms.parties;
    // X4 passes one byte for each; what stands above it is anything.
    let yes = answers.iter().zip(0..).fold(0, |all, (&yes, i)| all | u64::from(yes as u8 != 0) << i);
    let marks = marks_of(&terms) | yes << ANSWERS_AT | u64::from(seller == 0) << BUYER_AT;
    let station = if seller == 0 { buyer } else { seller };
    Some([name, station, ship, terms.ware, terms.price, halves(terms.amount, terms.desired), marks, 0])
}

/// Do `MADE`: the owner books what its script has made; the others make the same from an offer that says the same.
fn go_made(slot: u32, numbers: &Numbers) -> Option<()> {
    let [name, station, ship, ware, price, amounts, marks, _] = *numbers;
    let (station_key, station, ship) = (station, deal::object(station)?, deal::object(ship)?);
    if slot == view_points::local_slot_now() {
        let trade = Trade::find(PAIRS.number(name)?)?;
        if marks as u32 & NOT_BOOKED == 0 {
            sites::original::<sites::BookFn>(Site::Book)(station, trade.number(), deal::runtime(ship));
        }
        return Some(());
    }
    let [amount, desired] = apart(amounts);
    let parties = if marks >> BUYER_AT & 1 != 0 { [0, station_key] } else { [station_key, 0] };
    let source = source_of(marks);
    let offer = Trade::make(&Terms { parties, ware, price, amount, desired, marks: marks as u32, source })?;
    let yes = |i: u32| usize::from(marks >> (ANSWERS_AT + i) & 1 != 0);
    let make = || {
        sites::original::<sites::OrderFn>(Site::Order)(
            ship,
            offer.number(),
            amount,
            price,
            yes(0),
            yes(1),
            yes(2),
            yes(3),
            yes(4),
            yes(5),
            yes(6),
        )
    };
    let (order, _) = purse::held(make); // the owner tells of the money
    offer.destroy();
    (!order.is_null()).then(|| pair(name, deal::trade_of(order)))
}

/// Do `NEW`: the others make the trade the owner's script has made.
fn go_new(slot: u32, numbers: &Numbers) -> Option<()> {
    let [name, seller, buyer, ware, price, amounts, marks, partner] = *numbers;
    if slot == view_points::local_slot_now() {
        return Some(());
    }
    let [amount, desired] = apart(amounts);
    let parties = [seller, buyer];
    let source = source_of(marks);
    let trade = Trade::make(&Terms { parties, ware, price, amount, desired, marks: marks as u32, source })?;
    trade.set_partner(leave::runtime_of(partner));
    pair(name, trade.number());
    Some(())
}

/// X4 books a trade at a station.
extern "C" fn on_book(station: Address, number: u64, ship: u64) {
    if MAKING.load(Relaxed) || muted() {
        return;
    }
    if script().is_some() {
        Count::Untold.add();
    }
    sites::original::<sites::BookFn>(Site::Book)(station, number, ship);
}

/// A ship's order about a trade is over. X4 takes an order that is done away when no script and no Move runs any more,
/// so it is the ship's sector that says whose order it was: its owner tells the end, and nobody else ends the trade
/// before. That holds in a record's step, too, in which the ship is given another order. X4 only marks an order at its
/// critical point then and takes any other away at once, and the copy of a ship whose scripts stand still is at no such
/// point: its PC would end the trade alone, and the owner tells the end later (READING; the same with a yard's task was
/// MEASURED in s88-save, `gives`).
/// Not covered: X4's own event for a trade that lasts too long, on a PC whose copy has lost the order already.
extern "C" fn on_end(ship: Address, number: u64) {
    let end = || sites::original::<sites::EndFn>(Site::End)(ship, number);
    if ENDING.load(Relaxed) && gate::on_frame_thread() {
        return end();
    }
    if muted() {
        return;
    }
    if ENDED.load(Relaxed) != 0 && gate::on_frame_thread() {
        // The ship gets the order back and goes on with it (`orders`).
        return Count::Kept.add();
    }
    let is_work = super::requested() && gate::active() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || MAKING.load(Relaxed) || Trade::find(number).is_none() {
        return end();
    }
    let lies = decides(local::sector_key(ship.value()));
    if leave::is_as_is() && lies != Decides::Everyone {
        HELD.fetch_add(1, Relaxed);
    }
    // The Move of an owned sector is its owner's, and so is what an owner does in a record's step.
    let is_owners = leave::is_owners_work() || !leave::is_as_is() && local::in_move();
    let who = match tells() {
        Runs::Everyone if is_owners => Runs::Here,
        who => who,
    };
    match end_of(who, Some(lies)) {
        End::X4s => end(),
        End::Told => {
            let settles = Trade::find(number).and_then(Trade::settles);
            over(ship, number);
            // Of another sector's ship its owner tells, in the record's step.
            if let Some(by_company) = settles.filter(|_| lies == Decides::Here) {
                purse::settles(ship, by_company);
            }
        }
        End::Left => Count::EndLeft.add(),
    }
}

/// A script ran and does no more now.
pub(super) fn script_ends() {
    lowered::tell();
}

/// In the trade `number` the ship with the runtime ID `ship` sells, or nobody does, or it is there no longer.
pub(super) fn sells(number: u64, ship: u64) -> bool {
    Trade::find(number).is_none_or(|own| [0, ship].contains(&own.seller()))
}

/// The trade `number` of `ship`, whose sector this PC decides for, is over: every PC ends it.
pub(super) fn over(ship: Address, number: u64) {
    lowered::tell();
    // Told already: the others end it once.
    if number == 0 || ENDS.name(number).is_some() || Trade::find(number).is_none() {
        return;
    }
    // A trade nobody was told of ends here alone.
    let Some((name, ship_key)) = name(number).zip(deal::key(ship)) else {
        return sites::original::<sites::EndFn>(Site::End)(ship, number);
    };
    if !ENDS.add(name, number, |_| true) {
        Count::Lost.add();
    }
    let [seller, buyer] = sides(number);
    travel::say_over();
    tell(END, Some([name, ship_key, seller, buyer, follows::booked(number), 0, 0, 0]));
}

/// Do `END`: an order that still stands takes its trade with it, as it did on the owner. Behind that somebody looks what the
/// ship has too much in money.
fn go_end(numbers: &Numbers) -> Option<()> {
    let [name, ship, ..] = *numbers;
    let number = number(name)?;
    let settles = Trade::find(number).and_then(Trade::settles);
    ENDS.remove(number);
    PAIRS.remove(number);
    let Some(ship) = deal::object(ship) else {
        // The ship is gone since, with its order: X4's own event lets the station's booking go and the trade with it.
        if let Some(left) = Trade::find(number).and_then(Trade::left) {
            sites::original::<sites::PurgeFn>(Site::Purge)(left, left, 0, number);
        }
        return Some(());
    };
    purse::held(|| {
        if deal::has_order(ship, number) {
            ENDING.store(true, Relaxed);
            guard::finally(|| deal::drop_order(ship, number), || ENDING.store(false, Relaxed));
        } else {
            sites::original::<sites::EndFn>(Site::End)(ship, number);
        }
    });
    if let Some(by_company) = settles {
        purse::settles(ship, by_company);
    }
    Some(())
}

/// The event that ends a trade. X4 lets the trade stand while the ship has an order about it; on the owner that order may
/// be gone some steps before the others know, and on the others before the owner's (`purges`).
extern "C" fn on_purge(object: Address, source: Address, time: usize, number: u64) {
    if super::requested()
        && gate::on_frame_thread()
        && let Some(trade) = Trade::find(number).filter(|trade| trade.runs())
        && (ENDS.name(number).is_some() || purges::stays(trade, number))
    {
        Count::Stays.add();
        return trade.stays(object);
    }
    sites::original::<sites::PurgeFn>(Site::Purge)(object, source, time, number);
}

/// A transfer starts. A script of an owned sector only asks X4 whether it would; the answer is what its action gives it.
#[allow(clippy::too_many_arguments, reason = "X4's")]
extern "C" fn on_start(
    object: Address,
    reasons: Address,
    out: Address,
    number: u64,
    other: Address,
    amount: u32,
    price: u64,
    renew: u8,
    ask: u8,
    counts: Address,
) -> u8 {
    if ask == 0 && muted() {
        return 0;
    }
    let original = sites::original::<sites::StartFn>(Site::Start);
    if ask == 0 && script().is_none() && local::whose_order(object) == Decides::Here {
        SCRAPS.fetch_add(1, Relaxed);
    }
    if ask != 0 || script().is_none() {
        return original(object, reasons, out, number, other, amount, price, renew, ask, counts);
    }
    LOOKED.store(Look::Nothing as u8, Relaxed);
    let agreed = original(object, reasons, out, number, other, amount, price, renew, 1, counts);
    if agreed == 0 {
        return 0;
    }
    lowered::tell(); // a script lowers a deal right before
    let by_drones = LOOKED.load(Relaxed) == Look::Drones as u8;
    let record = || {
        let [object, other] = [deal::key(object)?, key_or_none(other)?];
        let how = halves(amount, how_told(Trade::find(number)?.marks(), renew != 0, by_drones));
        let [seller, buyer] = sides(number);
        Some([named(number)?, object, other, how, price, seller, buyer, 0])
    };
    if !tell(START, record()) {
        return 0;
    }
    if by_drones {
        Count::Drones.add();
    }
    agreed
}

/// What a record of a transfer says of its trade: the marks it has now, whether the offers are to be made anew, and whether
/// drones do it. A tug's wreck was sold without its marks: X4 put what it gives into the station's holds on every PC but the
/// owner's, too, and its offers were others there from then on (MEASURED, s80-pairs and s80-long: 835 and 1,227 of raw scrap).
pub(super) const fn how_told(marks: u32, renews: bool, by_drones: bool) -> u32 {
    marks & AT_START | if renews { RENEWS } else { 0 } | if by_drones { BY_DRONES } else { 0 }
}

/// Do `START`: X4 starts the transfer, whatever it would have against it here.
fn go_start(numbers: &Numbers) -> Option<()> {
    let [name, object, other, how, price, ..] = *numbers;
    let number = number(name)?;
    let trade = Trade::find(number)?;
    let object = deal::object(object)?;
    let other = if other == 0 { Address::NULL } else { deal::object(other)? };
    let [amount, how] = apart(how);
    let marks = trade.marks() & !AT_START | how & AT_START;
    trade.set_marks(marks);
    let (mut reasons, mut out, counts) = (0u64, 0u64, 0u64);
    let by_drones = how & BY_DRONES != 0 && air::begins(object, [name, number]);
    AGREED.store(if by_drones { Look::Drones } else { Look::Docked } as u8, Relaxed);
    let started = guard::finally(
        || {
            sites::original::<sites::StartFn>(Site::Start)(
                object,
                Address::new(core::ptr::from_mut(&mut reasons) as usize),
                Address::new(core::ptr::from_mut(&mut out) as usize),
                number,
                other,
                amount,
                price,
                u8::from(how & RENEWS != 0),
                0,
                Address::new(core::ptr::from_ref(&counts) as usize),
            )
        },
        || AGREED.store(Look::Nothing as u8, Relaxed),
    );
    if started == 0 {
        Count::NotStarted.add();
        air::fails(number);
    } else if marks & WRECK == WRECK {
        WRECKS.fetch_add(1, Relaxed);
    } else {
        air::begun(number);
    }
    Some(())
}

/// What X4 hears to its `question`, and every PC does as the owner had it.
pub(super) const fn is_docked(agreed: Look, question: Question) -> bool {
    !matches!((agreed, question), (Look::Drones, Question::First))
}

/// What the owner's PC has seen behind the answer to `question`.
pub(super) const fn seen(is_docked: bool, question: Question) -> Look {
    match (question, is_docked) {
        // A no is the end here, but for a tug's wreck beside the station: that goes the way of those that are docked.
        (Question::Only, _) | (Question::First, true) => Look::Docked,
        (Question::First, false) | (Question::Second, true) => Look::Drones,
        (Question::Second, false) => Look::Neither,
    }
}

/// X4 asks in a transfer whether the two are docked: the question with this number of `QUESTIONS`.
extern "C" fn on_docked<const NUMBER: usize>(
    object: Address,
    answer: Address,
    other: Address,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
) -> Address {
    let agreed = match AGREED.load(Relaxed) {
        own if own == Look::Docked as u8 => Some(Look::Docked),
        own if own == Look::Drones as u8 => Some(Look::Drones),
        _ => None,
    };
    if let Some(agreed) = agreed.filter(|_| gate::on_frame_thread()) {
        let is_docked = is_docked(agreed, QUESTIONS[NUMBER].1);
        return Address::new(ANSWER[usize::from(!is_docked)].as_ptr() as usize);
    }
    let answer = sites::docked()(object, answer, other, a, b, c, d);
    if gate::on_frame_thread() {
        let is_docked = answer.read::<u64>().is_some_and(|dock| dock != 0);
        LOOKED.store(seen(is_docked, QUESTIONS[NUMBER].1) as u8, Relaxed);
    }
    answer
}

/// A script books at a station by hand.
#[allow(clippy::too_many_arguments, reason = "X4's")]
extern "C" fn on_reserve(
    station: Address,
    kinds: Address,
    who: u64,
    ware: Address,
    amount: u32,
    time: f64,
    replace: u8,
    a: u8,
    b: u8,
    c: u8,
) {
    if muted() {
        return;
    }
    if script().is_none() {
        let original = sites::original::<sites::ReserveFn>(Site::Reserve);
        return original(station, kinds, who, ware, amount, time, replace, a, b, c);
    }
    let marks = [a, b, c, replace].map(|yes| u8::from(yes != 0));
    tell(
        HAND,
        by_hand(station, kinds, who, ware, amount, time.to_bits(), halves(u32::from_le_bytes(marks), 1)),
    );
}

/// A script takes such a booking back.
extern "C" fn on_unreserve(
    station: Address,
    kinds: Address,
    who: u64,
    ware: Address,
    amount: u32,
    a: u8,
    b: u8,
    c: u8,
) {
    if muted() {
        return;
    }
    if script().is_none() {
        let original = sites::original::<sites::UnreserveFn>(Site::Unreserve);
        return original(station, kinds, who, ware, amount, a, b, c);
    }
    let marks = [a, b, c, 0].map(|yes| u8::from(yes != 0));
    tell(HAND, by_hand(station, kinds, who, ware, amount, 0, halves(u32::from_le_bytes(marks), 0)));
}

/// The record of a booking by hand.
fn by_hand(
    station: Address,
    kinds: Address,
    who: u64,
    ware: Address,
    amount: u32,
    time: u64,
    marks: u64,
) -> Option<Numbers> {
    let who = if who == 0 { 0 } else { leave::key_of(who)? };
    let ware = if ware.is_null() { 0 } else { deal::ware_key(ware)? };
    Some([deal::key(station)?, who, ware, halves(amount, kinds.read::<u32>()?), time, marks, 0, 0])
}

/// Do `HAND`.
fn go_hand(numbers: &Numbers) -> Option<()> {
    let [station, who, ware, amount, time, marks, ..] = *numbers;
    let station = deal::object(station)?;
    let runtime = leave::runtime_of(who);
    if who != 0 && runtime == 0 {
        return None;
    }
    let ware = if ware == 0 { Address::NULL } else { deal::ware_of(ware)? };
    let [amount, kinds] = apart(amount);
    let kinds = Address::new(core::ptr::from_ref(&kinds) as usize);
    let [marks, add] = apart(marks);
    let [a, b, c, replace] = marks.to_le_bytes();
    if add != 0 {
        let reserve = sites::original::<sites::ReserveFn>(Site::Reserve);
        reserve(station, kinds, runtime, ware, amount, f64::from_bits(time), replace, a, b, c);
    } else {
        let unreserve = sites::original::<sites::UnreserveFn>(Site::Unreserve);
        unreserve(station, kinds, runtime, ware, amount, a, b, c);
    }
    Some(())
}

/// A script's action takes from a field and gives it to the ship.
extern "C" fn on_deplete(action: usize, state: usize, frame: usize, more: usize) -> usize {
    let original = sites::original::<sites::DepleteFn>(Site::Deplete);
    TAKING.store(script().is_some(), Relaxed);
    guard::finally(|| original(action, state, frame, more), || TAKING.store(false, Relaxed))
}

/// The field gives what it has; for an owned script it keeps it until every PC takes it.
extern "C" fn on_yield(field: Address, amount: u32) -> u64 {
    if muted() {
        return 0;
    }
    if !gate::on_frame_thread() || !TAKING.load(Relaxed) {
        return sites::original::<sites::YieldFn>(Site::Yield)(field, amount);
    }
    let given = deal::left_in(field).min(u64::from(amount));
    let ship = script().and_then(deal::ship_of).and_then(deal::key);
    let ware = deal::ware_in(field).and_then(deal::ware_key);
    let record = || {
        let [sector, index] = place(field)?;
        Some([sector, index, given, ship?, ware?, deal::now()?.to_bits(), 0, 0])
    };
    if given == 0 || !tell(FIELD, record()) {
        return 0;
    }
    if let Some((ship, ware)) = ship.zip(ware) {
        dug::digs(ship, ware, given as u32); // it is in the hold at once, and nobody else knows of it yet
    }
    given
}

/// The field of such a name (`place`) on this PC.
pub(super) fn field([sector, index]: [u64; 2]) -> Option<Address> {
    deal::object(sector).and_then(|sector| deal::field_at(sector, index as usize))
}

/// Where `field` is: the key of its sector and its place there.
pub(super) fn place(field: Address) -> Option<[u64; 2]> {
    let sector = deal::sector_of(field)?;
    Some([deal::key(sector)?, deal::field_index(sector, field)? as u64])
}

/// Do `FIELD`: the field has less, and on the others the ship has what its script gave it on the owner.
fn go_field(slot: u32, numbers: &Numbers) -> Option<()> {
    let [sector, index, given, ship, ware_key, at, ..] = *numbers;
    let ware = deal::ware_of(ware_key)?;
    let field = self::field([sector, index]).filter(|&field| deal::ware_in(field) == Some(ware));
    match field {
        Some(field) => {
            sites::original::<sites::YieldFn>(Site::Yield)(field, given as u32);
        }
        None => Count::Moved.add(),
    }
    if slot != view_points::local_slot_now() || dug::comes(ship, ware_key, given as u32) {
        let took = deal::collect(deal::object(ship)?, ware, given as u32, f64::from_bits(at));
        undone::goods(ship, given as u32, took);
    }
    Some(())
}

/// A miner tells a field that it comes.
extern "C" fn on_claim(field: Address, ship: Address) {
    claim(field, ship, Site::Claim);
}

/// A miner tells a field that it no longer comes.
extern "C" fn on_unclaim(field: Address, ship: Address) {
    claim(field, ship, Site::Unclaim);
}

/// Both.
fn claim(field: Address, ship: Address, site: Site) {
    if muted() {
        return;
    }
    if script().is_none() {
        return sites::original::<sites::ClaimFn>(site)(field, ship);
    }
    let record = || {
        let [sector, index] = place(field)?;
        Some([sector, index, deal::key(ship)?, u64::from(site == Site::Claim), 0, 0, 0, 0])
    };
    tell(CLAIM, record());
}

/// Do `CLAIM`.
fn go_claim(numbers: &Numbers) -> Option<()> {
    let [sector, index, ship, comes, ..] = *numbers;
    let field = deal::field_at(deal::object(sector)?, index as usize)?;
    let Some(ship) = deal::object(ship) else {
        // X4 took the claim of a ship that is gone back itself, with the ship's end.
        return (comes == 0).then_some(());
    };
    let site = if comes != 0 { Site::Claim } else { Site::Unclaim };
    sites::original::<sites::ClaimFn>(site)(field, ship);
    Some(())
}

/// X4 is about to renew the offers of `station`. True: only an owned sector's work asks for it, and it is told when it is
/// due.
fn renew(station: Address, now: bool) -> bool {
    if follows::is_told() {
        return false;
    }
    if muted() {
        return true;
    }
    if script().is_none() {
        match local::alone() {
            Some(true) if deal::key(station).is_some() => {}
            Some(false) => return true, // its owner tells it
            _ => return false,
        }
    }
    if now || deal::due(station) {
        tell_renewal(station, now);
    }
    true
}

/// Every PC is to renew the offers of `station`, unless that was told a moment ago.
pub(super) fn tell_renewal(station: Address, now: bool) {
    let step = gate::tick();
    let told = |key: u64| {
        let kept = &RENEWED[key as usize % STATIONS];
        let [last, at] = kept.get();
        let told = last == key && step.wrapping_sub(at) < RENEW_EVERY;
        if !told {
            kept.set([key, step]);
        }
        told
    };
    match deal::key(station) {
        Some(key) if told(key) => {}
        key => {
            tell(RENEW, key.map(|key| [key, u64::from(now), 0, 0, 0, 0, 0, 0]));
        }
    }
}

/// Do `RENEW`.
fn go_renew(numbers: &Numbers) -> Option<()> {
    let [station, now, ..] = *numbers;
    let station = deal::object(station)?;
    follows::renew(station, now != 0);
    Some(())
}

/// The wares due in the station `key` are to be made, on every PC.
pub(super) fn restock(key: u64) {
    tell(STOCK, Some([key, 0, 0, 0, 0, 0, 0, 0]));
}

/// Do `STOCK`.
fn go_stock(numbers: &Numbers) -> Option<()> {
    let station = deal::object(numbers[0])?;
    follows::bring_up_to_date(station);
    stock::renewed(station);
    Some(())
}

/// See `deal::offers`.
pub(super) fn offers(station: Address) -> (u32, u64) {
    deal::offers(station)
}

/// Each offer of the live `station`: it buys (or else sells), the ware's key, how much, how much it wanted, and the price.
pub(super) fn each_offer(station: Address, mut each: impl FnMut(bool, u64, [u32; 2], u64)) {
    deal::each_offer(station, |own| {
        each(own.parties[0] == 0, own.ware, [own.amount, own.desired], own.price);
    });
}

/// See `holds::booked`.
pub(super) fn booked(station: Address) -> u64 {
    holds::booked(station)
}

/// The keys of whose holds or bookings the record `numbers` changes; 0: nobody. Not among them: what a station makes when it
/// is renewed says X4 itself, and the ship that dug had its ore on its owner's PC before it was told.
fn holders(kind: u8, numbers: &Numbers) -> [u64; holds::HOLDERS] {
    let [a, b, c, ..] = *numbers;
    let sides = || number(a).and_then(Trade::find).and_then(Trade::terms).map_or([0; 2], |own| own.parties);
    match kind {
        MADE | NEW | AIR => [b, c, 0, 0],
        START => [b, c, sides()[0], sides()[1]],
        END => [b, 0, sides()[0], sides()[1]],
        HAND => [a, b, 0, 0],
        SUPPLY | APART => [a, 0, 0, 0],
        STOWED if refits::is_its(numbers) => [a, 0, 0, 0],
        _ => [0; holds::HOLDERS],
    }
}

/// Do one record, told by `slot`: every PC, between two steps.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    follows::before(kind, numbers);
    let done = holds::through(holders(kind, numbers), || match kind {
        MADE => go_made(slot, numbers),
        NEW => go_new(slot, numbers),
        START => go_start(numbers),
        END => go_end(numbers),
        HAND => go_hand(numbers),
        FIELD => go_field(slot, numbers),
        RENEW => go_renew(numbers),
        CLAIM => go_claim(numbers),
        STOCK => go_stock(numbers),
        LOWERED => lowered::go(numbers),
        SUPPLY => supplied::go_make(numbers),
        APART => supplied::go_apart(numbers),
        STOWED if refits::is_its(numbers) => refits::go(numbers),
        STOWED => stowed::go(slot, numbers),
        AIR => air::record(numbers),
        _ => None,
    });
    follows::behind(kind, numbers);
    if (MADE..=STOCK).contains(&kind) {
        COUNTERS[Count::Kinds as usize + usize::from(kind - MADE)].fetch_add(1, Relaxed);
    }
    if done.is_none() {
        Count::Missing.add();
    }
}

/// A number made of what the holds of `ship` hold, in one half.
pub(super) fn cargo(ship: Address) -> u32 {
    let [low, high] = apart(holds::cargo(ship));
    low ^ high
}

/// A ship crossed into another sector with other wares than the owner's.
pub(super) fn cargo_apart() {
    Count::CargoApart.add();
}

/// X4's code is as known: asked at the session's arm.
pub(crate) fn prepared() -> bool {
    sites::prepared() && holds::prepared()
}

/// At the start of a step, on the frame thread: X4's entries lead to us when some sector has an owner. They stay so:
/// without an owner every one of them goes on to X4.
pub(crate) fn step_begin() {
    if super::requested() && !(prepared() && sites::install() && super::touched::install()) {
        REFUSED.store(true, Relaxed);
    }
}

/// It was asked for and could not be put in: this PC would part from the others without a word.
pub(crate) fn refused() -> bool {
    REFUSED.load(Relaxed)
}

/// Trades that could not be kept. More than 0: out of step.
pub(super) fn lost() -> u64 {
    COUNTERS[Count::Lost as usize].load(Relaxed)
}

/// Another session begins: X4's trades are made anew at its load.
pub(super) fn forget() {
    PAIRS.clear();
    ENDS.clear();
    ROUND.store(0, Relaxed);
    holds::forget();
    lowered::forget();
    stowed::forget();
    refits::forget();
    freights::forget();
    purges::forget();
    air::forget();
    for kept in &RENEWED {
        kept.set([0; 2]);
    }
    REFUSED.store(false, Relaxed);
    COUNTERS[Count::Lost as usize].store(0, Relaxed);
}

/// What C asks (presentation/ui/replay/ui_lazy/detours.h).
mod to_c {
    x4::c_api_function! { [] x4sown trade_renew(station: usize, now: u64) -> i32 =
    i32::from(super::renew(super::Address::new(station), now & 0xff != 0)) }
}

/// The part of the `PERF_MORE` row.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_td_scraps", SCRAPS.load(Relaxed));
    UNTOLD.show(row, "sown_td_untold_kinds");
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, counter) in NAMES.iter().zip(&COUNTERS) {
        row.u64(name, counter.load(Relaxed));
    }
    row.u64("sown_td_still", STILL.load(Relaxed));
    let names = ["sown_td_heard_done", "sown_td_heard_early", "sown_td_heard_moving", "sown_td_heard_gone"];
    for (name, counter) in names.iter().zip(&HEARD) {
        row.u64(name, counter.load(Relaxed));
    }
    row.hex64("sown_td_heard_sum", HEARD_SUM.load(Relaxed));
    row.u64("sown_td_pairs", PAIRS.count() as u64);
    row.u64("sown_td_ending", ENDS.count() as u64);
    sites::fields(row);
    holds::fields(row);
}

/// The part of the `PERF_UNLIKE` row: each PC's own.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_td_held", HELD.load(Relaxed));
    holds::unlike_fields(row);
}

/// The part of the `PERF_LAST` row.
pub(super) fn last_fields(row: &mut Row<'_>) {
    row.u64("sown_td_wrecks", WRECKS.load(Relaxed));
    lowered::fields(row);
}

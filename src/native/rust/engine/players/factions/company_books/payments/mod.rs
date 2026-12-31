//! A company's payments: the transactions page and the graph of its money, for players 2 to 8 too.
//!
//! X4 writes down every change of an account, but only for its player faction and that one's stations, in one log for "the
//! player". So player 2 read what player 1 was paid, and what their own company paid stood nowhere. Now each other company
//! has a log of its own in X4's economy log. X4 asks whoever a log belongs to by virtual functions, so an object of ours
//! stands for the company (`stand_in.rs`): X4 writes for it, and reads for it when the page asks for "the player". The log
//! itself is kept as X4 keeps that of a station that is gone, by a name of ours, and so goes through saves (`logs.rs`).
//! Stations of the other companies get their own logs the way player 1's have them. Who is told of a payment: `told.rs`.
//! What a company's ships and stations are paid for by themselves goes into its account past the company's own door: they
//! have a door of theirs (`thing_paid`).
//!
//! In one shared company nothing of this is touched. Every PC writes the same rows in the same step.
//! Not covered: what a company paid before this, and the row of a payment to player 1's company while X4's player faction
//! is another company (as before).
mod logs;
mod stand_in;
mod told;

use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use x4::data::faction;
use x4::patch::{Door, Doors};
use x4::{Address, Row, gate, hook::Code, image};

use super::companies;
use crate::players::factions::account_door::{self, Change, account_of, shared_account};
use crate::players::factions::faction_present::player_faction;
use crate::presentation::ui::menus::md_presentation::own_slot;
use stand_in::StandIn;

/// (object) -> 1: its account is written down.
type IsLogged = extern "C" fn(usize) -> usize;
/// (economy log, where to, whose, from, to): the rows of the transactions page.
type Rows = extern "C" fn(usize, usize, usize, f64, f64);
/// (economy log, where to, whose, from, to, how many): the points of a graph.
type Points = extern "C" fn(usize, usize, usize, f64, f64, usize);
/// (economy log, kind of payment, whose, the account now, the other party, detail) -> the row's number.
type Write = extern "C" fn(usize, u32, usize, i64, usize, usize) -> usize;

/// The doors by number; that of the payments itself is shared (`account_door.rs`).
const IS_LOGGED: usize = 0;
/// The rows of the transactions page.
const ROWS: usize = 1;
/// The points of a graph.
const POINTS: usize = 2;
/// How many.
const DOORS: usize = 3;

/// Where X4 keeps the address of its economy log.
const ECONOMY_LOG: u32 = 0x6cf_1868;
/// X4's writer of a payment, and the economy log's byte that keeps it from writing.
const WRITE: u32 = 0x6a_7b30;
/// That byte: 1, and it writes nothing.
const WRITES_NOTHING: usize = 0x48;
/// X4's kind of a log's first row: the account as it was when the log began.
const INIT: u32 = 2;
/// 1 in a container that has an account of its own.
const HAS_ACCOUNT: usize = 0x708;

/// The doors.
static TAKEN: Doors<DOORS> = Doors::untaken();
/// Who stands for a company while X4 writes its payment, and while a page reads (that can be another thread).
static PAYER: StandIn = StandIn::new();
/// The one of the reading page.
static READER: StandIn = StandIn::new();
/// Payments written, logs made, payments that found no place to be written, reads of a page.
static COUNTS: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];
/// The count of payments written.
const WRITTEN: usize = 0;
/// The count of logs made.
const MADE: usize = 1;
/// The count of payments that found no place.
const LOST: usize = 2;
/// The count of a page's reads.
const READS: usize = 3;

/// The doors, where they are and X4's first instructions there.
fn doors() -> [Door; DOORS] {
    let door = |at: u32, head: &'static [u8], ours: Code| Door { at, head, ours };
    [
        door(0x6a_4650, &[0x40, 0x53, 0x48, 0x83, 0xec, 0x20], Code::of::<IsLogged>(is_logged)),
        door(0x6a_8bd0, &[0x40, 0x53, 0x55, 0x56, 0x57], Code::of::<Rows>(rows)),
        door(0x6a_83a0, &[0x4c, 0x8b, 0xdc, 0x49, 0x89, 0x53, 0x10], Code::of::<Points>(points)),
    ]
}

/// One more of `what`.
fn count(what: usize) {
    COUNTS[what].fetch_add(1, Relaxed);
}

/// Once a step, behind it, when the companies are known: the doors as soon as there is more than one.
pub(super) fn step() {
    if companies::are_several() && account_door::take() {
        TAKEN.take(&faction::proposed::function::SET_RELATION, doors);
    }
}

/// The gate stops: X4's functions back.
pub(super) fn restore() -> bool {
    TAKEN.give_back(doors)
}

/// The status row's field, in a game of more than one company: the doors (1: ours); payments written, logs made, payments
/// that found no place (must stay 0), reads of a page.
pub(super) fn fields(row: &mut Row<'_>) {
    if TAKEN.state() != 0 {
        row.key("own_money").append_uint(TAKEN.state());
        for count in &COUNTS {
            row.append_text("/").append_u64(count.load(Relaxed) as u64);
        }
        told::fields(row);
    }
}

/// X4's economy log.
fn economy_log() -> Option<Address> {
    image::address(ECONOMY_LOG).read::<Address>().filter(|at| !at.is_null())
}

/// A company's account has changed; `x4` is X4's own work. X4 writes a row and tells its scripts, both only for its player
/// faction. That is another company while a player's own act runs or a building of theirs is worked on, and the row would
/// stand in player 1's log. So another company's row is written here, and its player is told here (`told.rs`): nothing is
/// left for X4 to do. Where that cannot be, X4 tells its scripts and writes no row meanwhile.
pub(in super::super) fn account_changed(change: &Change, x4: impl FnOnce() -> i64) -> i64 {
    let company = Address::new(change.whose);
    let number = companies::number_of_known(company);
    if number == 0 || change.more == 0 || TAKEN.state() != 1 {
        return x4();
    }
    if number == 1 {
        let is_x4s = player_faction() == company;
        let more = x4();
        if !is_x4s && gate::on_frame_thread() {
            told::tell(number, change);
        }
        return more;
    }
    let economy = write_down(number, change);
    if economy.is_some() && told::tell(number, change) {
        return change.more;
    }
    unwritten(economy, x4)
}

/// The account a ship or station pays from has changed; `x4` is X4's own work. X4 tells the ship or station, and when it is
/// its player faction's its player too, with a row in that one's log. A ship without an account of its own pays from its
/// company's: then the company's row is written here, and its player is told here. With an account of its own it is X4's to
/// write down, in its own log (`is_logged`).
pub(in super::super) fn thing_paid(change: &Change, x4: impl FnOnce() -> i64) -> i64 {
    if change.more == 0 || TAKEN.state() != 1 {
        return x4();
    }
    let thing = Address::new(change.whose);
    let company = stand_in::owner_of(thing);
    let number = companies::number_of_known(company);
    if number == 0 || !is_same_account(shared_account(thing), account_of(company)) {
        return x4();
    }
    let is_x4s = player_faction() == company;
    if number == 1 && is_x4s {
        return x4();
    }
    let economy = if number == 1 { None } else { write_down(number, change) };
    if !is_x4s {
        let more = x4(); // the ship is told; nothing for a player, no row
        if gate::on_frame_thread() {
            told::tell(number, change);
        }
        return more;
    }
    // X4 would tell its player of the moment, who need not be of this company, and write in player 1's log
    if economy.is_some() && told::tell_thing(thing, change) {
        told::tell(number, change);
        return change.more;
    }
    unwritten(economy, x4)
}

/// Whether a ship pays from its company's account; nobody's is not the same as nobody's.
fn is_same_account(ship: Option<u64>, company: Option<u64>) -> bool {
    company.is_some() && ship == company
}

/// The row of a change in company `number`'s log, counted. X4's economy log; None where nothing can be written.
fn write_down(number: u8, change: &Change) -> Option<Address> {
    let economy = economy_log().filter(|_| gate::on_frame_thread());
    let is_written = economy.is_some_and(|economy| write(economy, number, change));
    count(if is_written { WRITTEN } else { LOST });
    economy
}

/// X4's own work, but no row in `economy`.
fn unwritten(economy: Option<Address>, x4: impl FnOnce() -> i64) -> i64 {
    let Some(quiet) = economy.map(|economy| economy.offset(WRITES_NOTHING)) else { return x4() };
    let was = quiet.load_plain::<u8>();
    quiet.store_plain(1_u8);
    let more = x4();
    quiet.store_plain(was);
    more
}

/// What a row says: the kind of payment, the account behind it, the other party, detail.
type Said = (u32, i64, usize, usize);

/// The rows of a change. A row holds the account, and a page shows how far it is from the row before; so a new log begins
/// as X4's own do, with the account before the change, or its first row would show the whole of it.
fn rows_of(change: &Change, is_new: bool) -> impl Iterator<Item = Said> {
    let first = is_new.then_some((INIT, change.before, 0, 0));
    let row = (change.kind, change.before + change.more, change.other, change.detail);
    first.into_iter().chain([row])
}

/// A row in company `number`'s log, which is made when there is none.
fn write(economy: Address, number: u8, change: &Change) -> bool {
    let Some(write) = image::address(WRITE).as_c_fn::<Write>() else { return false };
    let found = logs::find(economy, number);
    let log = found.or_else(|| {
        let made = logs::make(economy, number, &PAYER);
        made.inspect(|_| count(MADE))
    });
    let Some(log) = log else { return false };
    for (kind, account, other, detail) in rows_of(change, found.is_none()) {
        write(economy.value(), kind, PAYER.with(number, log), account, other, detail);
    }
    PAYER.with(number, Address::NULL);
    true
}

/// A station or ship with an account of its own: another company's like player 1's.
extern "C" fn is_logged(object: usize) -> usize {
    let logged = TAKEN.x4::<IsLogged>(IS_LOGGED).map_or(0, |x4| x4(object));
    let at = Address::new(object);
    // X4's answer is one byte
    if logged & 0xff != 0 || object == 0 || !companies::are_several() || !stand_in::is_container(at) {
        return logged;
    }
    let is_ours = companies::number_of_known(stand_in::owner_of(at)) >= 2;
    usize::from(is_ours && at.offset(HAS_ACCOUNT).load_plain::<u8>() != 0)
}

/// Whose log a page gets that asks for `whose`: this PC's company's in the player's place.
fn read_for(whose: usize) -> usize {
    let own = companies::of(own_slot());
    if own < 2 || whose == 0 || !companies::are_several() || !stand_in::is_player(Address::new(whose)) {
        return whose;
    }
    count(READS);
    let log = economy_log().and_then(|economy| logs::find(economy, own));
    READER.with(own, log.unwrap_or(Address::NULL))
}

/// The transactions page reads its rows: this PC's company's.
extern "C" fn rows(economy: usize, place: usize, whose: usize, from: f64, to: f64) {
    if let Some(x4) = TAKEN.x4::<Rows>(ROWS) {
        x4(economy, place, read_for(whose), from, to);
    }
}

/// A graph reads its points: this PC's company's.
extern "C" fn points(economy: usize, place: usize, whose: usize, from: f64, to: f64, many: usize) {
    if let Some(x4) = TAKEN.x4::<Points>(POINTS) {
        x4(economy, place, read_for(whose), from, to, many);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::vec::Vec;

    use super::*;

    /// 4,000 credits for a company that has 15,000: the page shows 4,000, not 19,000.
    #[test]
    fn a_new_log_begins_with_the_account_as_it_was() {
        let change = Change { whose: 0, before: 1_500_000, more: 400_000, kind: 5, other: 7, detail: 9 };
        let shown = |is_new| {
            let mut before = 0;
            let more = |(_, account, ..): Said| account - core::mem::replace(&mut before, account);
            rows_of(&change, is_new).map(more).collect::<Vec<_>>()
        };
        assert_eq!(shown(true), [1_500_000, 400_000]);
        assert_eq!(rows_of(&change, true).next(), Some((INIT, 1_500_000, 0, 0)));
        assert_eq!(rows_of(&change, false).collect::<Vec<_>>(), [(5, 1_900_000, 7, 9)]);
    }

    /// A freighter of company 2 has no account of its own; a station of it has one; a company without one owns nothing.
    #[test]
    fn a_ship_pays_from_its_company_or_from_its_own() {
        assert!(is_same_account(Some(7), Some(7)));
        assert!(!is_same_account(None, Some(7)));
        assert!(!is_same_account(Some(5), Some(7)));
        assert!(!is_same_account(None, None));
    }
}

//! The two ends of every change of an account: a company's (0x9dc7a0), and that of a ship or station (0x3f8b30), which
//! pays from its company's account unless it has one of its own. What ships and stations earn by themselves passes the
//! second alone. One door at each for all of ours who want to know, in a fixed order, then X4's own work. Two doors at one
//! place would shut each other out.
use x4::Address;
use x4::data::{container, faction, faction_data};
use x4::hook::Code;
use x4::patch::{Door, Doors};

use super::{company_books, players_property};

/// (company, or ship or station, the account before, by how much, kind of payment, the other party, detail; cents) -> by
/// how much.
pub(super) type Changed = extern "C" fn(usize, i64, i64, u32, usize, usize) -> i64;

/// One change, as X4 tells it.
#[derive(Clone, Copy)]
pub(super) struct Change {
    /// The company, or the ship or station.
    pub(super) whose: usize,
    /// The account before, in cents.
    pub(super) before: i64,
    /// By how much it changes, in cents.
    pub(super) more: i64,
    /// X4's number for the kind of payment.
    pub(super) kind: u32,
    /// The other party, 0 for none.
    pub(super) other: usize,
    /// What it was for, 0 for nothing.
    pub(super) detail: usize,
}

/// The doors by number: a company's account.
const COMPANY: usize = 0;
/// The account a ship or station pays from.
const THING: usize = 1;
/// The doors, both or none.
static TAKEN: Doors<2> = Doors::untaken();

/// Where, and X4's first instructions there.
fn doors() -> [Door; 2] {
    let company = &[0x40, 0x56, 0x57, 0x48, 0x83, 0xec, 0x48]; // push rsi; push rdi; sub rsp, 0x48
    let thing = &[0x40, 0x53, 0x56, 0x41, 0x54]; // push rbx; push rsi; push r12
    [
        Door { at: 0x9d_c7a0, head: company, ours: Code::of::<Changed>(company_changed) },
        Door { at: 0x3f_8b30, head: thing, ours: Code::of::<Changed>(thing_changed) },
    ]
}

/// Frame thread: the doors ours (tried once a game).
pub(super) fn take() -> bool {
    TAKEN.take(&faction::proposed::function::SET_RELATION, doors)
}

/// The gate stops: X4's functions back.
pub(crate) fn restore() -> bool {
    TAKEN.give_back(doors)
}

/// The handle of the account of `company`; None when it has none.
pub(super) fn account_of(company: Address) -> Option<u64> {
    if company.is_null() {
        return None;
    }
    let data = company.offset(faction::proposed::DATA).read::<Address>().filter(|data| !data.is_null())?;
    data.offset(faction_data::proposed::ACCOUNT_HANDLE).read::<u64>().filter(|&handle| handle != 0)
}

/// The handle of the account the ship or station `thing` pays from when it is not its own.
pub(super) fn shared_account(thing: Address) -> Option<u64> {
    let own = thing.offset(container::OWNS_ACCOUNT).read::<u8>()?;
    thing.offset(container::ACCOUNT).read::<u64>().filter(|_| own == 0)
}

/// X4's own work behind door `which`.
fn x4(which: usize, change: &Change) -> i64 {
    let &Change { whose, before, more, kind, other, detail } = change;
    TAKEN.x4::<Changed>(which).map_or(more, |x4| x4(whose, before, more, kind, other, detail))
}

/// A company's account has changed, on any thread of the simulation.
extern "C" fn company_changed(
    whose: usize,
    before: i64,
    more: i64,
    kind: u32,
    other: usize,
    detail: usize,
) -> i64 {
    let change = Change { whose, before, more, kind, other, detail };
    players_property::account_changed(&change); // the book of what each PC says of the companies first
    company_books::account_changed(&change, || x4(COMPANY, &change))
}

/// The account a ship or station pays from has changed, on any thread of the simulation.
extern "C" fn thing_changed(
    whose: usize,
    before: i64,
    more: i64,
    kind: u32,
    other: usize,
    detail: usize,
) -> i64 {
    let change = Change { whose, before, more, kind, other, detail };
    players_property::thing_paid(&change);
    company_books::thing_paid(&change, || x4(THING, &change))
}

//! The end of every change of a company's account (0x9dc7a0): one door for all of ours who want to know, in a fixed order,
//! then X4's own work. Two doors at one place would shut each other out.
use x4::data::faction;
use x4::hook::Code;
use x4::patch::{Door, Doors};

use super::{company_books, players_property};

/// (company, its account before, by how much, kind of payment, the other party, detail; cents) -> by how much.
pub(super) type Changed = extern "C" fn(usize, i64, i64, u32, usize, usize) -> i64;

/// One change, as X4 tells it.
#[derive(Clone, Copy)]
pub(super) struct Change {
    /// The company.
    pub(super) company: usize,
    /// Its account before, in cents.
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

/// The door.
static DOOR: Doors<1> = Doors::untaken();

/// Where, and X4's first instructions there.
fn door() -> [Door; 1] {
    let head = &[0x40, 0x56, 0x57, 0x48, 0x83, 0xec, 0x48]; // push rsi; push rdi; sub rsp, 0x48
    [Door { at: 0x9d_c7a0, head, ours: Code::of::<Changed>(changed) }]
}

/// Frame thread: the door ours (tried once a game).
pub(super) fn take() -> bool {
    DOOR.take(&faction::proposed::function::SET_RELATION, door)
}

/// The gate stops: X4's function back.
pub(crate) fn restore() -> bool {
    DOOR.give_back(door)
}

/// A company's account has changed, on any thread of the simulation.
extern "C" fn changed(company: usize, before: i64, more: i64, kind: u32, other: usize, detail: usize) -> i64 {
    let change = Change { company, before, more, kind, other, detail };
    players_property::account_changed(&change); // the book of what each PC says of the companies first
    company_books::account_changed(&change, || {
        DOOR.x4::<Changed>(0).map_or(more, |x4| x4(company, before, more, kind, other, detail))
    })
}

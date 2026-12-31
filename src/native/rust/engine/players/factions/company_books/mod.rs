//! A company's own lines: with a company each, every player reads their own logbook, messages, notices and payments
//! (`payments/`).
//!
//! X4 has one logbook, one box of messages and one list of past notices for the whole game, and every PC of a session
//! holds all of it, as its scripts wrote it for one player or another. So player 2 read what player 1's company sold, and
//! player 1's letters.
//! - Every new line is marked with its company (`lines.rs`): the owner of the script's cue, else the player whose deed is
//!   worked on, else player 1 for what is about the player (`md_presentation::written_for`). News of the galaxy are marked
//!   as everybody's. The mark lies in a field of the line X4 saves and shows nowhere, so it goes through saves, resyncs and
//!   late joins. A line without one is player 1's company's: what X4 wrote before there was another one.
//! - X4's reads of a book for its pages (how many lines, these lines, how many unread) get one with this PC's company's lines
//!   only (`views.rs`, `doors.rs`). Clearing the logbook, or one line of it, hides it: the others' lines stay for them.
//!
//! Who is hostile to a company's ship, and to whom it is, stands in `hostility.rs`.
//!
//! In one shared company nothing is marked, nothing is filtered and no function of X4's is touched. Scripts that ask for a
//! line see the whole book, the same on every PC. Not covered: lines of a game saved before this (they count as player 1's
//! company's), and what a player clears comes back with a resync, as before.
//! History: docs/native/history/company_books.md
mod companies;
mod doors;
mod hostility;
mod lines;
mod payments;
mod views;

pub(super) use payments::{account_changed, thing_paid};

/// Once a step, behind it: the companies as they are now, and what is done for them.
pub(crate) fn step() {
    companies::refresh();
    doors::step();
    payments::step();
    hostility::step();
}

/// The gate stops: X4's functions back.
pub(crate) fn restore() -> bool {
    let books = doors::restore();
    let payments = payments::restore();
    hostility::restore() && payments && books
}

/// A new world.
pub(crate) fn forget() {
    companies::forget();
    doors::forget();
}

/// The status row's fields.
pub(crate) fn fields(row: &mut x4::Row<'_>) {
    doors::fields(row);
    payments::fields(row);
    hostility::fields(row);
}

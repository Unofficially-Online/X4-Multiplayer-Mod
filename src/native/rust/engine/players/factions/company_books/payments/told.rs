//! "Payment received" for players 2 to 8 too.
//!
//! X4 tells its scripts of a change of an account only when the company is its player faction of the moment, and its player
//! of the moment hears it. So player 2 read of what their own hands sold and never of what their ships and stations did,
//! and nobody read of it while a building of another company was worked on. Now the company says who hears it: the player
//! whose deed is worked on when it is theirs, else its first player who is there. It is X4's own event, queued as X4 queues
//! it, so X4's script says the words and plays the sound, on that player's PC alone, as it does for player 1.
//!
//! The same on every PC: the companies, the places and the deed worked on are the step's. Not covered: a company none of
//! whose players is there (nobody is told), and a second player of the same company (one is told, as in one shared company).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, image};

use crate::players::factions::account_door::Change;
use crate::players::factions::company_books::companies::{self, PLAYERS};
use crate::players::slots::pilot_death::{Event, c_api as slots};

/// X4's event for a change of the player's money: its virtual table.
const TABLE: u32 = 0x2ba_7ef8;
/// Its size. The account before and after are its first two words; X4 leaves the third at 0 for a company's own account.
const SIZE: u32 = 0x30;
/// In the table, the function that answers the event's number.
const NUMBER: usize = 8;
/// That function: mov eax, 0x105; ret.
const ANSWER: [u8; 6] = [0xb8, 0x05, 0x01, 0x00, 0x00, 0xc3];

/// Payments told here.
static TOLD: AtomicU64 = AtomicU64::new(0);

/// Who hears it of those of the company who are there: the one whose deed is worked on (`doer`, 0 for nobody's), else the
/// first.
fn hearer(is_there: impl Fn(u32) -> bool, doer: u32) -> Option<u32> {
    let first = || (1..=PLAYERS as u32).find(|&player| is_there(player));
    Some(doer).filter(|&player| is_there(player)).or_else(first)
}

/// Whether the table is that event's in the X4 that runs.
fn is_the_event() -> bool {
    let mut bytes = [0; ANSWER.len()];
    let function = image::address(TABLE).offset(NUMBER).read::<Address>().filter(|at| !at.is_null());
    function.is_some_and(|at| at.read_into(&mut bytes)) && bytes == ANSWER
}

/// The time now, when X4's event can be queued by us: its queue hands it to the scripts nobody owns only while our
/// deliveries are on.
fn ready() -> Option<f64> {
    let mut now = 0.0;
    let is_ready = slots::events_more() != 0 && slots::suit_time(&mut now) != 0 && is_the_event();
    is_ready.then_some(now)
}

/// X4's event for the change.
fn event(change: &Change) -> Event {
    let (before, after) = (change.before as u64, (change.before + change.more) as u64);
    Event { table: TABLE, size: SIZE, first: before, second: after }
}

/// Frame thread: the ship or station is told that the account it pays from has changed, as X4 tells it. False: not possible
/// here.
pub(super) fn tell_thing(thing: Address, change: &Change) -> bool {
    ready().map(|now| event(change).deferred(thing, now)).is_some()
}

/// Frame thread: the player of company `number` is told of the change. False: not possible here, so X4 is to do it its way.
pub(super) fn tell(number: u8, change: &Change) -> bool {
    let Some(now) = ready() else { return false };
    let is_there = |player| companies::of(player) == number && (player == 1 || slots::seated(player) != 0);
    let Some(player) = hearer(is_there, slots::scope_slot()) else { return true };
    let player = if player == 1 { slots::first_player() } else { slots::slot_player(player) };
    if !player.is_null() {
        event(change).deferred(player, now);
        TOLD.fetch_add(1, Relaxed);
    }
    true
}

/// The status row's field: payments told here.
pub(super) fn fields(row: &mut Row<'_>) {
    row.key("money_told").append_u64(TOLD.load(Relaxed));
}

#[cfg(test)]
mod tests {
    use super::hearer;

    /// Players 2 and 5 share a company, player 5 is away; player 3 has one of their own.
    #[test]
    fn a_payment_is_told_to_a_player_of_the_company_who_is_there() {
        let second = |player| player == 2;
        let shared = |player| player == 2 || player == 5;
        assert_eq!(hearer(second, 0), Some(2)); // a ship of theirs sold something: nobody's deed
        assert_eq!(hearer(second, 3), Some(2)); // player 3 bought at their station
        assert_eq!(hearer(shared, 5), Some(5)); // player 5's own deed
        assert_eq!(hearer(shared, 0), Some(2));
        assert_eq!(hearer(|_| false, 3), None); // nobody of it is there
    }
}

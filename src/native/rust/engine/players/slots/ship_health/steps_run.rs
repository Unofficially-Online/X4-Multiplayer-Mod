//! The game's side: once a step what this PC notes and tells, and the messages as they are applied, on every PC in the
//! same step.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};

use x4::float::to_u64_c;
use x4::{Cell, Row, perf_hooks};

use super::book::{Book, PLAYERS};
use super::{message, world};
use crate::perf::switches;
use crate::players::slots::ship_put;

/// Puts an event into this PC's input; false when it had no room.
type Push<'a> = &'a dyn Fn(&[u8]) -> bool;

/// The mode of `X4MP_SPLIT_ATTENTION` in which every PC works out its own player's surroundings only.
const SECTOR_LOADING: u32 = 2;
/// The switch: 0 off.
const SWITCH: &CStr = c"X4MP_SHIP_HEALTH";
/// `SETTING`: not read yet.
const UNREAD: u8 = 0;
/// `SETTING`: on.
const ON: u8 = 1;
/// `SETTING`: off.
const OFF: u8 = 2;

/// The switch as it was at the first step.
static SETTING: AtomicU8 = AtomicU8::new(UNREAD);
/// This PC's book (one).
static BOOK: Cell<[Book; 1]> = Cell::new([const { Book::new() }; 1]);
/// Messages sent; of the other players' ships those that were right, set right, not here; of those set right the ones
/// whose shields were wrong; and messages that came too late.
static COUNTS: Cell<[u64; 6]> = Cell::new([0; 6]);

/// The setting in the switch's value; on, unless it is 0.
fn parse(length: u32, first: u8) -> u8 {
    if (length, first) == (1, b'0') { OFF } else { ON }
}

/// Whether this is needed at all, and not switched off.
fn on() -> bool {
    if perf_hooks::satt_mode() != SECTOR_LOADING {
        return false;
    }
    let mut value = SETTING.load(Relaxed);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = parse(switches::setting(SWITCH, &mut text), text[0]);
        SETTING.store(value, Relaxed);
    }
    value == ON
}

/// The book.
fn with_book<R>(body: impl FnOnce(&mut Book) -> R) -> R {
    BOOK.with_mut(|book| body(&mut book[0]))
}

/// Once a step, before the step's world moves: player `me`'s PC, the players in the game (bit k - 1), the step. `push`
/// puts an event into this PC's input, None while it takes none.
pub(crate) fn step(me: u32, there: u8, now: u64, push: Option<Push<'_>>) {
    if !on() {
        return;
    }
    with_book(|book| book.begin(there));
    if there.count_ones() < 2 {
        return;
    }
    for player in (1..=PLAYERS as u32).filter(|player| there >> (player - 1) & 1 == 1) {
        let health = world::of_player(player);
        with_book(|book| book.note(player, now, health));
        let (Some(health), Some(push)) = (health.filter(|_| player == me), push) else { continue };
        if with_book(|book| book.is_due(now, &health)) && push(&message::write(&health, now as u32)) {
            with_book(|book| book.sent(now, health));
            COUNTS.bump_at(0);
        }
    }
}

/// Whether player `from` may send `data`.
pub(crate) fn is_valid(from: u32, data: &[u8]) -> bool {
    on() && (1..=PLAYERS as u32).contains(&from) && message::read(data).is_some()
}

/// Player `from`'s message at its step, on every PC; `me` is this PC's player. What it did in `row` (the UI replay
/// redraws no open menu for a text that begins with "known "). False when it cannot be one.
pub(crate) fn apply(me: u32, from: u32, data: &[u8], row: &mut Row<'_>) -> bool {
    let Some((told, step)) = message::read(data).filter(|_| is_valid(from, data)) else { return false };
    row.append_text("known Health(")
        .append_uint(step)
        .append_text(",")
        .append_hex_u64(told.ship)
        .append_text(")=");
    if me == from {
        row.append_text("told");
        return true;
    }
    if with_book(|book| book.is_late(u64::from(step))) || ship_put::is_before(from, u64::from(step)) {
        COUNTS.bump_at(5);
        row.append_text("late");
        return true;
    }
    let Some(now) = world::of_ship(told.ship) else {
        COUNTS.bump_at(3);
        row.append_text("gone");
        return true;
    };
    let new = with_book(|book| book.take(from, u64::from(step), &told, &now));
    if let Some(new) = new {
        world::set(&new);
        // hull and shields in whole points, here before and from now on
        row.append_text("set ")
            .append_u64(to_u64_c(now.hull))
            .append_text(">")
            .append_u64(to_u64_c(new.hull))
            .append_text(",")
            .append_u64(to_u64_c(now.shield))
            .append_text(">")
            .append_u64(to_u64_c(new.shield));
        if !new.has_shields_of(&now) {
            COUNTS.bump_at(4);
        }
    } else {
        row.append_text("right");
    }
    COUNTS.bump_at(1 + usize::from(new.is_some()));
    true
}

/// A new world: nothing is known, nothing is told.
pub(crate) fn forget() {
    with_book(Book::clear);
    COUNTS.fill(0);
}

/// The status row's fields: messages sent; other players' ships that were right, set right, not here; set right with
/// other shields; messages that came too late.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !on() {
        return;
    }
    row.key("ship_health").append_u64(COUNTS.at(0));
    for at in 1..6 {
        row.append_text("/").append_u64(COUNTS.at(at));
    }
}

#[cfg(test)]
mod tests {
    use super::{OFF, ON, parse};

    /// On unless it says 0.
    #[test]
    fn only_a_zero_is_off() {
        assert_eq!([parse(1, b'0'), parse(0, 0), parse(1, b'1'), parse(2, b'0')], [OFF, ON, ON, ON]);
    }
}

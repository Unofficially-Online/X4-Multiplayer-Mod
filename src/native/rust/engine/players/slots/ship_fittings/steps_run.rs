//! The game's side: what this PC notes and tells in a step, and the messages as they are applied, on every PC in the
//! same step.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};

use x4::{Cell, Row, perf_hooks};

use super::book::{self, Book, PLAYERS, SETS};
use super::fittings::Set;
use super::message::{self, Head, Making};
use super::world;
use crate::determinism::physics::hit_native::access_read;
use crate::perf::sector_owner::records;
use crate::perf::switches;
use crate::players::slots::own_ship;
use crate::players::slots::ship_lost::world as ships;

/// Puts an event into this PC's input; false when it had no room.
type Push<'a> = &'a dyn Fn(&[u8]) -> bool;

/// The mode of `X4MP_SPLIT_ATTENTION` in which every PC works out its own player's surroundings only.
const SECTOR_LOADING: u32 = 2;
/// The switch: 0 off.
const SWITCH: &CStr = c"X4MP_SHIP_FITTINGS";
/// `SETTING`: not read yet.
const UNREAD: u8 = 0;
/// `SETTING`: on.
const ON: u8 = 1;
/// `SETTING`: off.
const OFF: u8 = 2;
/// `SETTING`: off, for X4 is not the one we know.
const UNKNOWN: u8 = 3;
/// Steps in a row that are left to the hits, and to what this PC tells of its sectors, at most: a ship under constant fire has
/// to be told too.
const OTHERS_FIRST: u32 = 3;
/// The sets by their names in a row.
const NAMES: [&str; SETS] = ["parts", "crew", "stock"];

/// The switch as it was at the first step.
static SETTING: AtomicU8 = AtomicU8::new(UNREAD);
/// This PC's book (one).
static BOOK: Cell<[Book; 1]> = Cell::new([const { Book::new() }; 1]);
/// What a ship has as this PC sees it now: work space.
static SEEN: Cell<[Set; SETS]> = Cell::new([const { Set::new() }; SETS]);
/// What this PC is telling of its own player's ship,
static TOLD: Cell<[Set; SETS]> = Cell::new([const { Set::new() }; SETS]);
/// what each is about, and its next part; None: it has told it.
static GOING: Cell<[Option<(Head, usize)>; SETS]> = Cell::new([None; SETS]);
/// Steps in a row left to others so far.
static LEFT: Cell<u32> = Cell::new(0);
/// What the players' PCs are telling.
static MAKING: Cell<[Making; PLAYERS]> = Cell::new([const { Making::new() }; PLAYERS]);
/// The step in which this PC first saw a refit of each player's ship that is not done; 0: none is open.
static OPEN: Cell<[u64; PLAYERS]> = Cell::new([0; PLAYERS]);
/// See `Count`.
static COUNTS: Cell<[u64; Count::Late as usize + 1]> = Cell::new([0; Count::Late as usize + 1]);

/// What is counted, in the row's order.
#[derive(Clone, Copy)]
enum Count {
    /// Sets told.
    Told,
    /// Other players' sets that were right,
    Right,
    /// set right,
    Set,
    /// or of a ship that is not here.
    Gone,
    /// Sets that could not be read, or are not as told after they were set (must stay 0).
    Unfit,
    /// Refits that were taken off here because they are done on their player's PC.
    Ended,
    /// Other players' sets that came too late to say anything.
    Late,
}

/// One more, or `more` more.
fn count(what: Count, more: u64) {
    COUNTS.set_at(what as usize, COUNTS.at(what as usize) + more);
}

/// The setting in the switch's value; on, unless it is 0.
fn parse(length: u32, first: u8) -> u8 {
    if (length, first) == (1, b'0') { OFF } else { ON }
}

/// The step since which a refit is open: what was known (`since`, 0: none), and the `tasks` open in step `now`.
fn open_since(since: u64, tasks: u32, now: u64) -> u64 {
    match (tasks, since) {
        (0, _) => 0,
        (_, 0) => now,
        _ => since,
    }
}

/// Whether a refit that is open here `since` that step is done on its player's PC, which had none in step `told`.
/// Not one that was ordered after it.
fn is_done(since: u64, told: u32) -> bool {
    (1..=u64::from(told)).contains(&since)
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
        if value == ON && !world::is_known() {
            value = UNKNOWN;
        }
        SETTING.store(value, Relaxed);
    }
    value == ON
}

/// Looks at player `player`'s ship in step `now`: noted, and told when it is this PC's own player (`me`) and it
/// changed.
fn look(player: u32, me: u32, now: u64) {
    let ship = own_ship::of(player);
    SEEN.with_mut(|seen| {
        let read = ship.and_then(|ship| world::read(ship, seen));
        let at = player as usize - 1;
        OPEN.set_at(at, open_since(OPEN.at(at), read.map_or(0, |_| seen[world::PARTS].tasks()), now));
        for (which, set) in seen.iter().enumerate() {
            let key = read.filter(|(_, whole)| whole[which]).map(|(key, _)| key);
            count(Count::Unfit, u64::from(ship.is_some() && key.is_none()));
            let mark = key.map(|key| set.mark(key));
            let is_due = BOOK.with_mut(|book| {
                book[0].note(player, which, now, mark);
                mark.is_some_and(|mark| book[0].is_due(which, now, mark))
            });
            let is_mine = player == me && GOING.at(which).is_none();
            let Some(ship) = key.filter(|_| is_due && is_mine) else { continue };
            TOLD.with_mut(|told| told[which] = *set);
            GOING.set_at(which, Some((Head { which, step: now as u32, ship }, 0)));
            BOOK.with_mut(|book| book[0].sent(which, now, set.mark(ship)));
            count(Count::Told, 1);
        }
    });
}

/// The steps in a row left to others with this one, 0: it is not. Hits on this PC's ship that wait (`some_wait`) find little
/// or no room beside a part, and are lost after eight steps. So do the records of its sectors: a set of 45 parts, one in each
/// step, held up all a PC told of them, 191 records, for up to 73 steps (MEASURED, near21-stay), and a player who teleported
/// into one of them for as long. `left`: the steps before it.
fn left_to_others(some_wait: bool, left: u32) -> u32 {
    if some_wait && left < OTHERS_FIRST { left + 1 } else { 0 }
}

/// Hands on one more part of what this PC tells in step `now`: a set that has begun first.
fn tell(now: u64, push: Push<'_>) {
    let going = GOING.get();
    let begun = going.iter().position(|going| going.is_some_and(|(_, part)| part != 0));
    let Some(which) = begun.or_else(|| going.iter().position(Option::is_some)) else { return };
    let Some((head, part)) = going[which] else { return };
    let hits_wait = access_read::waiting() != 0;
    let is_left = |(which, going): (usize, &Option<(Head, usize)>)| {
        going.map(|(_, part)| TOLD.with_mut(|told| message::parts(&told[which])) - part)
    };
    let parts_left: usize = going.iter().enumerate().filter_map(is_left).sum();
    let since = going.iter().flatten().map(|(head, _)| head.step).min().unwrap_or(head.step);
    let can_wait = book::can_wait(now.saturating_sub(since.into()), parts_left);
    LEFT.set(left_to_others(hits_wait || can_wait && records::one_is_ready(), LEFT.get()));
    if LEFT.get() != 0 {
        if !hits_wait {
            records::count_left();
        }
        return;
    }
    let parts = TOLD.with_mut(|told| message::parts(&told[which]));
    if TOLD.with_mut(|told| message::write(&head, &told[which], part, push)) {
        GOING.set_at(which, Some((head, part + 1)).filter(|(_, next)| *next < parts));
    }
}

/// Once a step, before the step's world moves: player `me`'s PC, the players in the game (bit k - 1), the step. `push`
/// puts an event into this PC's input, None while it takes none.
pub(crate) fn step(me: u32, there: u8, now: u64, push: Option<Push<'_>>) {
    if !on() {
        return;
    }
    own_ship::step(there);
    BOOK.with_mut(|book| book[0].begin(there));
    if there.count_ones() < 2 {
        return;
    }
    for player in (1..=PLAYERS as u32).filter(|player| there >> (player - 1) & 1 == 1) {
        if Book::is_look(player, now) {
            look(player, me, now);
        }
    }
    if let Some(push) = push {
        tell(now, push);
    }
}

/// Whether player `from` may send `data`.
pub(crate) fn is_valid(from: u32, data: &[u8]) -> bool {
    on() && (1..=PLAYERS as u32).contains(&from) && message::is_whole(data)
}

/// Player `from`'s message at its step, on every PC; `me` is this PC's player. What it did in `row` ("known " first:
/// no menu is drawn anew for it). False when it cannot be one.
pub(crate) fn apply(me: u32, from: u32, data: &[u8], row: &mut Row<'_>) -> bool {
    if !is_valid(from, data) {
        return false;
    }
    MAKING.with_mut(|making| {
        let making = &mut making[from as usize - 1];
        let Ok(head) = making.take(data) else { return false };
        let Some(head) = head else {
            row.append_text("known Fittings=part");
            return true;
        };
        row.append_text("known Fittings(")
            .append_uint(head.step)
            .append_text(",")
            .append_hex_u64(head.ship)
            .append_text(",")
            .append_text(NAMES[head.which])
            .append_text(")=")
            .append_text(if me == from { "told" } else { set(from, &head, &making.set) });
        true
    })
}

/// Player `from`'s ship had `told` in the step `head` says: it has that here from now on, unless it was right. A refit
/// that is still open here is over with it.
fn set(from: u32, head: &Head, told: &Set) -> &'static str {
    if BOOK.with_mut(|book| book[0].is_late(u64::from(head.step))) {
        count(Count::Late, 1);
        return "late";
    }
    let Some(ship) = ships::ship(head.ship) else {
        count(Count::Gone, 1);
        return "gone";
    };
    let mark = told.mark(head.ship);
    if !BOOK.with_mut(|book| book[0].take(from, head.which, u64::from(head.step), mark)) {
        count(Count::Right, 1);
        return "right";
    }
    if head.which == world::PARTS && told.tasks() == 0 && is_done(OPEN.at(from as usize - 1), head.step) {
        count(Count::Ended, u64::from(world::end_tasks(ship)));
    }
    let is_whole = |seen: &mut [Set]| world::read(ship, seen).is_some_and(|(_, whole)| whole[head.which]);
    SEEN.with_mut(|seen| {
        if !is_whole(seen) {
            count(Count::Unfit, 1);
            return "unfit";
        }
        if seen[head.which].is_same(told) {
            count(Count::Right, 1);
            return "right";
        }
        world::set(ship, head.which, &seen[head.which], told);
        count(Count::Set, 1);
        if is_whole(seen) && seen[head.which].is_same(told) {
            return "set";
        }
        // this PC's copy has less room, or X4 does not know something here
        count(Count::Unfit, 1);
        "set_in_part"
    })
}

/// A new world: nothing is known, nothing is told.
pub(crate) fn forget() {
    own_ship::forget();
    BOOK.fill(Book::new());
    GOING.fill(None);
    LEFT.set(0);
    OPEN.fill(0);
    MAKING.with_mut(|making| making.iter_mut().for_each(Making::forget));
    COUNTS.fill(0);
}

/// The status row's field: `ship_fittings` sets told; other players' that were right, set right, not here; unfit;
/// refits taken off here; too late. `not_known` when this module wants to work and must not.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !on() {
        if perf_hooks::satt_mode() == SECTOR_LOADING && SETTING.load(Relaxed) == UNKNOWN {
            row.text("ship_fittings", "not_known");
        }
        return;
    }
    row.key("ship_fittings").append_u64(COUNTS.at(0));
    for at in 1..=Count::Late as usize {
        row.append_text("/").append_u64(COUNTS.at(at));
    }
}

#[cfg(test)]
mod tests {
    use super::{OFF, ON, is_done, left_to_others, open_since, parse};

    /// On unless it says 0.
    #[test]
    fn only_a_zero_is_off() {
        assert_eq!([parse(1, b'0'), parse(0, 0), parse(1, b'1'), parse(2, b'0')], [OFF, ON, ON, ON]);
    }

    /// While others wait all the time every fourth step has a part; while nobody does every one.
    #[test]
    fn others_go_first() {
        let mut left = 0;
        let mut step = |some_wait| {
            left = left_to_others(some_wait, left);
            left == 0
        };
        assert_eq!([true; 5].map(&mut step), [false, false, false, true, false]);
        assert_eq!([false, false, true, false, true].map(&mut step), [true, true, false, true, false]);
    }

    /// A refit ends with a message from the step it was first seen in, or a later one; not with one from before it.
    #[test]
    fn a_refit_ends_when_it_is_done() {
        let since = open_since(0, 1, 320);
        assert_eq!((since, open_since(since, 2, 352), open_since(since, 0, 384)), (320, 320, 0));
        assert!(is_done(since, 320) && is_done(since, 352) && !is_done(since, 288) && !is_done(0, 352));
    }
}

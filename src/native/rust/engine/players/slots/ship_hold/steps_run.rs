//! The game's side: once a step what this PC notes and tells, and the messages as they are applied, on every PC in the
//! same step.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};

use x4::{Address, Cell, Component, Row, perf_hooks};

use super::book::{Book, Hold, PLAYERS};
use super::deals::{Deal, Deals, ORDERS, Order, Settle};
use super::message::{self, Parts};
use super::world;
use crate::perf::{sector_owner, switches};
use crate::players::slots::ship_lost::world as ships;
use crate::players::slots::{own_ship, ship_put};

/// Puts an event into this PC's input; false when it had no room.
type Push<'a> = &'a dyn Fn(&[u8]) -> bool;

/// The mode of `X4MP_SPLIT_ATTENTION` in which every PC works out its own player's surroundings only.
const SECTOR_LOADING: u32 = 2;
/// The switch: 0 off.
const SWITCH: &CStr = c"X4MP_SHIP_HOLD";
/// `SETTING`: not read yet.
const UNREAD: u8 = 0;
/// `SETTING`: on.
const ON: u8 = 1;
/// `SETTING`: off, or X4 is not the one we know.
const OFF: u8 = 2;
/// Trades of this PC's own ship that are over and not told yet, at most.
const WAITING: usize = 16;

/// The switch as it was at the first step.
static SETTING: AtomicU8 = AtomicU8::new(UNREAD);
/// This PC's book (one).
static BOOK: Cell<[Book; 1]> = Cell::new([const { Book::new() }; 1]);
/// The trades (one).
static DEALS: Cell<[Deals; 1]> = Cell::new([const { Deals::new() }; 1]);
/// Holds of which not every part has come (one).
static PARTS: Cell<[Parts; 1]> = Cell::new([const { Parts::new() }; 1]);
/// See `WAITING`; the first `None` ends them.
static OVER: Cell<[Option<Deal>; WAITING]> = Cell::new([None; WAITING]);
/// See `Count`.
static COUNTS: Cell<[u64; Count::Owned as usize + 1]> = Cell::new([0; Count::Owned as usize + 1]);

/// What is counted, in the row's order.
#[derive(Clone, Copy)]
enum Count {
    /// Holds told.
    Told,
    /// Other players' holds that were right,
    Right,
    /// set right,
    Set,
    /// or of a ship that is not here.
    Gone,
    /// Holds with more wares than there is room for, and wares that found no room in a hold (must stay 0).
    Lost,
    /// Other players' holds that came too late to say anything.
    Late,
    /// Trades told.
    Deals,
    /// Other players' trades that were done here too, or over without wares,
    Same,
    /// that this PC's copy is about to do,
    Runs,
    /// whose order was taken out here,
    Dropped,
    /// and whose wares were moved here.
    Moved,
    /// Trades nobody was told of, and trades with somebody who is not here (must stay 0).
    Unfit,
    /// Trades in a place one PC works out, whose own record does them on every PC (perf/sector_owner/trade).
    Owned,
}

/// One more, or `more` more.
fn count(what: Count, more: u64) {
    COUNTS.set_at(what as usize, COUNTS.at(what as usize) + more);
}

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
        if !world::is_known() {
            value = OFF;
        }
        SETTING.store(value, Relaxed);
    }
    value == ON
}

/// The orders about trades of `ship`, whose key is `key`, handed to `work`.
fn with_orders<R>(ship: Component, key: u64, work: impl FnOnce(&[Order]) -> R) -> R {
    let mut orders = [Order::default(); ORDERS];
    let count = world::orders_of(ship, key, &mut orders);
    work(&orders[..count])
}

/// Follows the trades of player `player`'s ship, which has `hold` in step `now`: what is over is this PC's to tell when
/// the player is its own (`me`), else it is remembered.
fn follow(player: u32, me: u32, now: u64, ship: Component, hold: &Hold) {
    let mut over = [None; ORDERS];
    let mut ended = 0;
    with_orders(ship, hold.ship, |orders| {
        DEALS.with_mut(|deals| {
            deals[0].look(player, hold, orders, |deal| {
                over[ended] = Some(deal);
                ended += 1;
            });
        });
    });
    for deal in over.into_iter().flatten() {
        if player != me {
            DEALS.with_mut(|deals| deals[0].did(player, now, deal));
        } else if let Some(at) = (0..WAITING).find(|&at| OVER.at(at).is_none()) {
            OVER.set_at(at, Some(deal));
        } else {
            count(Count::Unfit, 1);
        }
    }
}

/// Tells the trades that are over, in their order, as far as the input takes them.
fn tell_deals(push: Push<'_>) {
    let waiting = OVER.get();
    let told = waiting.iter().flatten().take_while(|deal| push(&message::write_deal(deal))).count();
    if told != 0 {
        count(Count::Deals, told as u64);
        for at in 0..WAITING {
            OVER.set_at(at, waiting.get(at + told).copied().flatten());
        }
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
        let ship = own_ship::of(player);
        let hold = ship.and_then(world::hold_of);
        BOOK.with_mut(|book| book[0].note(player, now, hold.as_ref()));
        let Some((ship, hold)) = ship.zip(hold) else {
            count(Count::Lost, u64::from(ship.is_some()));
            continue;
        };
        follow(player, me, now, ship, &hold);
        let Some(push) = push.filter(|_| player == me) else { continue };
        // the trades first: with their orders gone here, what the hold gets is not taken for a trade of this PC's own
        tell_deals(push);
        if BOOK.with_mut(|book| book[0].is_due(now, &hold)) && message::write(&hold, now as u32, push) {
            BOOK.with_mut(|book| book[0].sent(now, &hold));
            count(Count::Told, 1);
        }
    }
}

/// Whether player `from` may send `data`.
pub(crate) fn is_valid(from: u32, data: &[u8]) -> bool {
    on() && (1..=PLAYERS as u32).contains(&from) && message::is_whole(data)
}

/// Player `from`'s message at its step, on every PC; `me` is this PC's player, `now` the step. What it did in `row` (the UI
/// replay redraws no open menu for a text that begins with "known "). False when it cannot be one.
pub(crate) fn apply(me: u32, from: u32, data: &[u8], now: u64, row: &mut Row<'_>) -> bool {
    if !is_valid(from, data) {
        return false;
    }
    if let Some(deal) = message::read_deal(data) {
        row.append_text("known Trade(")
            .append_hex_u64(deal.ship)
            .append_text(",")
            .append_hex_u64(deal.other)
            .append_text(",")
            .append_uint(deal.amount)
            .append_text(")=")
            .append_text(if me == from { "told" } else { settle(from, now, &deal) });
        return true;
    }
    let Ok(hold) = PARTS.with_mut(|parts| parts[0].take(from, data)) else { return false };
    let Some((told, step)) = hold else {
        row.append_text("known Hold=part");
        return true;
    };
    row.append_text("known Hold(")
        .append_uint(step)
        .append_text(",")
        .append_hex_u64(told.ship)
        .append_text(",")
        .append_uint(told.wares().len() as u32)
        .append_text(")=")
        .append_text(if me == from { "told" } else { set(from, step, &told) });
    true
}

/// Player `from`'s ship had `told` in step `step`: it has that here from now on, unless it was right.
fn set(from: u32, step: u32, told: &Hold) -> &'static str {
    let is_late = BOOK.with_mut(|book| book[0].is_late(u64::from(step)));
    if is_late || ship_put::is_before(from, u64::from(step)) {
        count(Count::Late, 1);
        return "late";
    }
    let ship = ships::ship(told.ship);
    let Some((ship, own)) = ship.and_then(|ship| Some((ship, world::hold_of(ship)?))) else {
        count(Count::Gone, 1);
        return "gone";
    };
    let wrong = BOOK.with_mut(|book| book[0].take(from, u64::from(step), told));
    if !wrong || own == *told {
        count(Count::Right, 1);
        return "right";
    }
    count(Count::Lost, world::set(ship, &own, told));
    count(Count::Set, 1);
    "set"
}

/// Player `from`'s ship did `deal`, or gave it up.
fn settle(from: u32, now: u64, deal: &Deal) -> &'static str {
    let Some(ship) = ships::ship(deal.ship) else {
        count(Count::Unfit, 1);
        return "gone";
    };
    if sector_owner::has_owner(Address::of(ship)) {
        count(Count::Owned, 1);
        return "by its owner";
    }
    // what this PC's copy did since the last step first
    if let Some(hold) =
        world::hold_of(ship).filter(|_| own_ship::whose(ship.runtime_id().unwrap_or(0)) == from)
    {
        follow(from, 0, now, ship, &hold);
    }
    let what = with_orders(ship, deal.ship, |orders| {
        DEALS.with_mut(|deals| deals[0].settle(from, now, deal, orders))
    });
    if let Settle::Drop(number) = what {
        world::drop_order(ship, number);
        count(Count::Dropped, 1);
    }
    match what {
        Settle::Right => {
            count(Count::Same, 1);
            "right"
        }
        Settle::Runs => {
            count(Count::Runs, 1);
            "runs"
        }
        Settle::Drop(_) | Settle::Move if deal.amount == 0 => "dropped",
        Settle::Drop(_) | Settle::Move => {
            let left = world::move_wares(deal);
            count(if left.is_some() { Count::Moved } else { Count::Unfit }, 1);
            match left {
                Some(0) => "moved",
                // this PC's station had less of it, or less room: far from its player it lives its own life here
                Some(_) => "moved_in_part",
                None => "nobody",
            }
        }
    }
}

/// A new world: nothing is known, nothing is told.
pub(crate) fn forget() {
    own_ship::forget();
    BOOK.fill(Book::new());
    DEALS.fill(Deals::new());
    PARTS.fill(Parts::new());
    OVER.fill(None);
    COUNTS.fill(0);
}

/// The status row's fields: `ship_hold` holds told; other players' that were right, set right, not here; without room;
/// too late.
/// `ship_deals` trades told; other players' that were done here too, under way here, taken out here, moved here; unfit;
/// done by the record of their place's owner.
pub(crate) fn fields(row: &mut Row<'_>) {
    if !on() {
        return;
    }
    for (name, first, last) in [
        ("ship_hold", Count::Told as usize, Count::Late as usize),
        ("ship_deals", Count::Deals as usize, Count::Owned as usize),
    ] {
        row.key(name).append_u64(COUNTS.at(first));
        for at in first + 1..=last {
            row.append_text("/").append_u64(COUNTS.at(at));
        }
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

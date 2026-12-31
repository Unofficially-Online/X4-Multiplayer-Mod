//! The places in the game: once a step what this PC notes and tells, and the messages as they are applied, on every
//! PC in the same step.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};

use x4::math::sqrtf;
use x4::{Cell, Row, perf_hooks};

use super::book::{Book, PLAYERS, Taken};
use super::drift::Seen;
use super::message::Told;
use super::place::{Landing, Place, Three, dot};
use super::world::Done;
use super::{message, road, world};
use crate::perf::{sector_owner, switches};
use crate::players::slots::ship_put;

/// Puts an event into this PC's input; false when it had no room.
type Push<'a> = &'a dyn Fn(&[u8]) -> bool;

/// The mode of `X4MP_SPLIT_ATTENTION` in which every PC works out its own player's surroundings only.
const SECTOR_LOADING: u32 = 2;
/// The switch.
const SWITCH: &CStr = c"X4MP_PILOT_PLACES";
/// The switch of the docks: 1 on.
const DOCKS_SWITCH: &CStr = c"X4MP_PILOT_DOCKS";
/// Not read yet.
const UNREAD: u32 = u32::MAX;
/// Told and compared: nothing is written.
const COMPARE: u32 = 1;
/// The other players' ships are set right, and who is near whom comes from the told places.
const ON: u32 = 2;
/// The same, and where a copy flies another plan than its pilot's PC every PC plans that way anew in one step.
const ONE_PLAN: u32 = 3;

/// What an unset switch is.
const DEFAULT: u32 = COMPARE;

/// The switch as it was at the first step.
static SETTING: AtomicU32 = AtomicU32::new(UNREAD);
/// The switch of the docks as it was then, 0 or 1.
static DOCKS: AtomicU32 = AtomicU32::new(UNREAD);
/// X4's functions are the ones we know: 0 not asked, 1 yes, 2 no.
static KNOWN: AtomicU32 = AtomicU32::new(0);
/// The game time of the last step, and the seconds from the one before.
static CLOCK: Cell<(f64, f32)> = Cell::new((0.0, 0.0));
/// No step is longer, SETA's six times as long ones too.
const LONGEST_STEP: f64 = 0.5;
/// This PC's book (one).
static BOOK: Cell<[Book; 1]> = Cell::new([const { Book::new() }; 1]);

/// What happened to the messages.
#[derive(Clone, Copy)]
struct Counts {
    /// Messages of this PC, and those that found no room.
    sent: [u64; 2],
    /// Messages applied.
    applied: u64,
    /// Copies that were right; copies a message said nothing about, for want of this PC's own place of that step.
    right: [u64; 2],
    /// Copies set in their sector, set into another sector, left in a dock, not there, refused.
    set: [u64; 5],
    /// Sets a step later: the ship flew on from the new place; X4 had kept the old one.
    stood: [u64; 2],
    /// Centimetres: the farthest a ship was from where it should be, a step after a set that stood.
    off: u32,
    /// Sets of each player's ship since a message found it right: few when a set lasts.
    again: [u32; PLAYERS],
    /// The most there ever were.
    most: u32,
    /// Metres: the longest way a copy was set in its sector.
    longest: u32,
    /// Messages about a ship that is gone here while its pilot flies on.
    gone: u64,
    /// Chat lines asked for: a ship that was elsewhere for twenty seconds.
    lines: u64,
    /// Copies that flew the same way ahead or behind; fresh plans this PC told; messages after which this PC planned a
    /// way anew with all the others, and those that found no planned way here.
    plans: [u64; 4],
    /// Copies put into the dock their pilot's ship lies in, and those X4 did not put in when asked.
    docks: [u64; 2],
    /// Copies left to the record that takes a ship from one sector to the next (perf/sector_owner).
    borders: u64,
    /// Messages of before the ship was put anew on every PC (`ship_put`).
    old: u64,
}

impl Counts {
    /// Nothing happened yet.
    const NONE: Self = Self {
        sent: [0; 2],
        applied: 0,
        right: [0; 2],
        set: [0; 5],
        stood: [0; 2],
        off: 0,
        again: [0; PLAYERS],
        most: 0,
        longest: 0,
        gone: 0,
        lines: 0,
        plans: [0; 4],
        docks: [0; 2],
        borders: 0,
        old: 0,
    };
}

/// The counts of this session.
static COUNTS: Cell<[Counts; 1]> = Cell::new([Counts::NONE; 1]);

/// The setting in the first letter of the switch's value; what is no setting is off.
fn parse(length: u32, first: u8) -> u32 {
    match (length, first) {
        (0, _) => DEFAULT,
        (1, b'1') => COMPARE,
        (1, b'2') => ON,
        (1, b'3') => ONE_PLAN,
        _ => 0,
    }
}

/// `X4MP_PILOT_PLACES` with dynamic sector loading on, else 0.
fn mode() -> u32 {
    if perf_hooks::satt_mode() != SECTOR_LOADING {
        return 0;
    }
    let mut value = SETTING.load(Relaxed);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = parse(switches::setting(SWITCH, &mut text), text[0]);
        SETTING.store(value, Relaxed);
    }
    value
}

/// Whether a copy is put into the dock its pilot's ship lies in.
fn docks() -> bool {
    let mut value = DOCKS.load(Relaxed);
    if value == UNREAD {
        let mut text = [0u8; 4];
        value = u32::from(switches::setting(DOCKS_SWITCH, &mut text) == 1 && text[0] == b'1');
        DOCKS.store(value, Relaxed);
    }
    value == 1 && mode() >= ON && can_set()
}

/// Whether X4's functions that move a ship are the ones we know. Every PC tells and listens either way.
fn can_set() -> bool {
    if KNOWN.load(Relaxed) == 0 {
        KNOWN.store(if world::is_known() { 1 } else { 2 }, Relaxed);
    }
    KNOWN.load(Relaxed) == 1
}

/// The book.
fn with_book<R>(body: impl FnOnce(&mut Book) -> R) -> R {
    BOOK.with_mut(|book| body(&mut book[0]))
}

/// One more of something.
fn count(body: impl FnOnce(&mut Counts)) {
    COUNTS.with_mut(|counts| body(&mut counts[0]));
}

/// Once a step, before the step's world moves: player `me`'s PC, the players in the game (bit k - 1), the step. `push`
/// puts an event into this PC's input, None while it takes none.
pub(crate) fn step(me: u32, there: u8, now: u64, push: Option<Push<'_>>) {
    if mode() == 0 {
        return;
    }
    with_book(|book| book.begin(there));
    if there.count_ones() < 2 {
        return;
    }
    let time = world::now();
    let since = time - CLOCK.get().0;
    CLOCK.set((time, if since > 0.0 { since.min(LONGEST_STEP) as f32 } else { 0.0 }));
    for player in (1..=PLAYERS as u32).filter(|player| there >> (player - 1) & 1 == 1) {
        let place = world::place_of(player);
        if let Some(became) = with_book(|book| book.note(player, now, place)) {
            landed(became);
        }
        if let (Some(place), Some(push)) = (place.filter(|_| player == me), push) {
            tell(now, place, push);
        }
    }
}

/// What became of a ship that was set, a step later.
fn landed(became: Landing) {
    count(|counts| {
        counts.stood[usize::from(!became.stood)] += 1;
        if became.stood {
            counts.off = counts.off.max(x4::float::to_u32_c(f64::from(became.off) * 100.0));
        }
    });
}

/// Tells where this PC's player is, when it has to, with what this PC asks of the others and is asked for.
fn tell(now: u64, place: Place, push: Push<'_>) {
    let one = mode() == ONE_PLAN;
    let planned = place.planned && place.flown && place.free;
    let anew = one && with_book(|book| book.anew.is_due(now, planned));
    if !anew && !with_book(|book| book.is_due(now, &place)) {
        return;
    }
    let wanted = if one { with_book(|book| book.anew.wanted()) } else { 0 };
    let sent = push(&message::write(&Told { place, step: now as u32, anew, wanted }));
    if sent {
        with_book(|book| {
            book.sent(now, place);
            book.anew.sent(now, anew);
        });
    }
    count(|counts| {
        counts.sent[usize::from(!sent)] += 1;
        counts.plans[1] += u64::from(sent && anew);
    });
}

/// Whether player `from` may send `data`.
pub(crate) fn is_valid(from: u32, data: &[u8]) -> bool {
    mode() != 0 && (1..=PLAYERS as u32).contains(&from) && message::read(data).is_some()
}

/// Player `from`'s message at its step, on every PC; `me` is this PC's player. What it did in `row` (the UI replay
/// redraws no open menu for a text that begins with "known "). A row that ends with " apart" is this PC's one chat
/// line about that ship (native_gate_ui_replay_core.lua). False when it cannot be one.
pub(crate) fn apply(me: u32, from: u32, data: &[u8], row: &mut Row<'_>) -> bool {
    let Some(message) = message::read(data).filter(|_| is_valid(from, data)) else { return false };
    let Told { place: told, step, .. } = message;
    let anew = message.anew && mode() == ONE_PLAN;
    row.append_text("known Place(")
        .append_uint(step)
        .append_text(",")
        .append_hex_u64(told.sector)
        .append_text(")=");
    count(|counts| counts.applied += 1);
    if me != from && message.asks_for(me) {
        with_book(|book| book.anew.ask(u64::from(step)));
    }
    if ship_put::is_before(from, u64::from(step)) {
        count(|counts| counts.old += 1);
        row.append_text("put since");
        return true;
    }
    let now = if me == from { None } else { world::place_of_key(from, told.ship) };
    let planned = now.is_some_and(|now| now.planned);
    let docked = now.and_then(|now| dock(from, u64::from(step), &told, &now));
    let at = (u64::from(step), CLOCK.get().1);
    let taken = with_book(|book| book.take((me, from), at, (told, anew), now.as_ref()));
    if anew {
        with_book(|book| book.anew.answered(from));
    } else if planned && matches!(taken, Taken::Set(_) | Taken::Ahead) {
        with_book(|book| book.wants_anew(me, from, &told));
    }
    // A copy that is set gets its fresh plan with that; the pilot's own ship, and a copy that is right, stay there.
    let is_planned = anew.then(|| match taken {
        Taken::Set(_) => planned,
        _ => can_set() && world::plan_from_here(from, told.ship),
    });
    let seen = match taken {
        _ if docked == Some(true) => {
            row.append_text("put in dock");
            Some(Seen::Right)
        }
        Taken::Nothing if me == from || !told.flown => {
            row.append_text("told");
            Some(Seen::Nothing)
        }
        Taken::Nothing if !world::is_here(told.ship) => {
            count(|counts| counts.gone += 1);
            row.append_text("gone");
            Some(Seen::Away)
        }
        Taken::Nothing => {
            count(|counts| counts.right[1] += 1);
            row.append_text("unknown");
            None
        }
        Taken::Right | Taken::Ahead => {
            count(|counts| {
                counts.right[0] += 1;
                counts.plans[0] += u64::from(taken == Taken::Ahead);
                counts.again[from as usize - 1] = 0;
            });
            row.append_text("right");
            Some(Seen::Right)
        }
        // Every PC takes it over that border in one step, or has done so since the message was told.
        Taken::Set(new) if now.is_some_and(|now| sector_owner::is_told_border(now.sector, new.sector)) => {
            count(|counts| counts.borders += 1);
            row.append_text("at a border");
            Some(Seen::Nothing)
        }
        Taken::Set(new) => {
            let metres = now.filter(|now| now.sector == new.sector).map(|now| way(now.at, new.at));
            Some(set(from, &new, now, metres, row))
        }
    };
    if docked == Some(false) {
        row.append_text(" no dock");
    }
    if let Some(here) = is_planned {
        count(|counts| counts.plans[if here { 2 } else { 3 }] += 1);
        row.append_text(if here { " anew" } else { " no plan" });
    }
    if seen.is_some_and(|seen| with_book(|book| book.drift.see(from, u64::from(step), seen))) {
        count(|counts| counts.lines += 1);
        row.append_text(" apart");
    }
    true
}

/// The ship of player `from` was told to be at `told` in step `step` and is at `now` here: put into the dock its pilot's
/// ship lies in when it is free here. Whether X4 did it; None: nothing to do.
fn dock(from: u32, step: u64, told: &Place, now: &Place) -> Option<bool> {
    let bay = with_book(|book| book.berth.wants(from, step, told, now)).filter(|_| docks())?;
    let done = world::dock(from, told.ship, bay);
    with_book(|book| {
        book.berth.asked(from, step, done);
        if done {
            book.was_put(from);
        }
    });
    count(|counts| counts.docks[usize::from(!done)] += 1);
    Some(done)
}

/// Metres between two places in one sector.
fn way(from: Three, to: Three) -> u32 {
    let way = core::array::from_fn(|i| to[i] - from[i]);
    x4::float::to_u32_c(f64::from(sqrtf(dot(way, way))))
}

/// Sets this PC's copy of player `player`'s ship, which is at `now`, `metres` away, None: in another sector. Where it
/// is then.
fn set(player: u32, new: &Place, now: Option<Place>, metres: Option<u32>, row: &mut Row<'_>) -> Seen {
    let wrong = metres.map_or(Seen::Away, Seen::Off);
    let metres = metres.unwrap_or(0);
    if mode() < ON || !can_set() {
        row.append_text("wrong ").append_uint(metres);
        return wrong;
    }
    let done = world::set(player, new, CLOCK.get().1);
    if let (Done::Moved | Done::Crossed, Some(now)) = (done, now) {
        with_book(|book| book.was_set(player, *new, now));
    }
    count(|counts| {
        counts.set[done as usize] += 1;
        let again = &mut counts.again[player as usize - 1];
        *again += 1;
        counts.most = counts.most.max(*again);
        if done == Done::Moved {
            counts.longest = counts.longest.max(metres);
        }
    });
    let (text, seen) = match done {
        Done::Moved => ("moved ", Seen::Right),
        Done::Crossed => ("crossed ", Seen::Right),
        Done::Docked => ("docked ", wrong),
        Done::Lost => ("lost ", Seen::Away),
        Done::Refused => ("refused ", wrong),
    };
    row.append_text(text).append_uint(metres);
    seen
}

/// The sector of player `player`, by its key, and the place in it, as that player's PC told it last: the same on
/// every PC in the same step. None before the first message, and when the players' places are not told: ask X4 then.
pub(crate) fn told(player: u32) -> Option<(u64, Three)> {
    if mode() < ON {
        return None;
    }
    with_book(|book| book.told(player).map(|place| (place.sector, place.at)))
}

/// Every PC, in the step the ship of player `player` was put anew from a piece (`carry`): where it was before says nothing
/// any more. Where this PC had it at the head of that step, None: nobody noted it.
pub(super) fn was_put(player: u32) -> Option<Place> {
    with_book(|book| {
        let was = book.newest_of(player);
        book.was_put(player);
        was
    })
}

/// A new world: nothing is told, nothing was anywhere.
pub(crate) fn forget() {
    with_book(Book::clear);
    COUNTS.fill(Counts::NONE);
    road::forget();
}

/// The status row's fields. `places`: the switch, X4's functions are known (1); messages sent, refused for want of
/// room, applied; copies right, unknown; set, set into another sector, in a dock, not there (must stay 0); the
/// longest way in metres; messages about a ship that is gone here (must stay 0). `places_landed`: sets that stood, a
/// step later, the farthest any was from where it should be, in centimetres, and the most sets of one ship in a row
/// with no message between that found it right (a few when a set lasts). `places_lost`: sets X4 did not keep,
/// and refused ones (both must stay 0). `places_told`: each player's sector as told. `places_apart`: chat lines asked
/// for, then each player whose ship is not where they are, with the metres, or "away" for another sector or no ship.
/// `places_plans`: copies left alone though they were ahead or behind on the same way; fresh plans for all this PC
/// told; those it planned with all the others, and those that found no planned way here. `places_docks`: the switch;
/// copies put into the dock their pilot's ship lies in; times X4 did not take one. `places_borders`: copies in another
/// sector left to the record that takes them there, by the owners' rule `near`. `places_old`: messages of before the ship
/// was put anew on every PC (`ship_put`).
pub(crate) fn fields(row: &mut Row<'_>) {
    if mode() == 0 {
        return;
    }
    let mut now = Counts::NONE;
    count(|counts| now = *counts);
    row.key("places").append_uint(mode()).append_text("/").append_uint(KNOWN.load(Relaxed));
    let [sent, refused] = now.sent;
    let [right, unknown] = now.right;
    let [moved, crossed, docked, lost, refused_sets] = now.set;
    let longest = u64::from(now.longest);
    let shown = [sent, refused, now.applied, right, unknown, moved, crossed, docked, lost, longest, now.gone];
    for count in shown {
        row.append_text("/").append_u64(count);
    }
    row.key("places_landed").append_u64(now.stood[0]).append_text("/").append_uint(now.off);
    row.append_text("/").append_uint(now.most);
    row.key("places_lost").append_u64(now.stood[1]).append_text("/").append_u64(refused_sets);
    row.key("places_told");
    for player in 1..=PLAYERS as u32 {
        if let Some(sector) = with_book(|book| book.told(player).map(|place| place.sector)) {
            row.append_uint(player).append_text(":").append_hex_u64(sector).append_text(",");
        }
    }
    let [ahead, told, planned, none] = now.plans;
    row.key("places_plans").append_u64(ahead);
    for count in [told, planned, none] {
        row.append_text("/").append_u64(count);
    }
    row.key("places_docks").append_uint(u32::from(docks()));
    for count in now.docks {
        row.append_text("/").append_u64(count);
    }
    if now.borders != 0 {
        row.key("places_borders").append_u64(now.borders);
    }
    if now.old != 0 {
        row.key("places_old").append_u64(now.old);
    }
    row.key("places_apart").append_u64(now.lines);
    with_book(|book| {
        for (player, metres) in book.drift.wrong() {
            row.append_text("/").append_uint(player).append_text(":");
            match metres {
                Some(metres) => row.append_uint(metres),
                None => row.append_text("away"),
            };
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is the default; anything but 1, 2 and 3 is off.
    #[test]
    fn the_switch_has_three_settings() {
        assert_eq!([parse(0, 0), parse(1, b'0'), parse(1, b'1'), parse(1, b'2')], [DEFAULT, 0, COMPARE, ON]);
        assert_eq!([parse(1, b'3'), parse(1, b'4'), parse(2, b'2')], [ONE_PLAN, 0, 0]);
    }

    /// The way in whole metres.
    #[test]
    fn a_way_has_whole_metres() {
        assert_eq!(way([1.0, 2.0, 3.0], [4.5, 6.0, 3.0]), 5);
    }
}

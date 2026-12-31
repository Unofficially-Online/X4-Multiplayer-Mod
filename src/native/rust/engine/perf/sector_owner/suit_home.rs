//! A PLAYER'S SUIT COMES HOME on every PC in one step. A player out in a suit asks for a dock, flies there, and X4 lets them in
//! as soon as the suit has arrived: each Move of the player looks at its tie to the dock, its place, its turn and its speed
//! (READING, 0x7ced40, 0x7d1c70). Each PC looked at its own suit, and in an owned sector that one is exactly there on its
//! owner's PC alone. So there alone the player came aboard. The empty suit's end was told to the others, and to them a player
//! whose suit ends is dead. MEASURED (b1-0557b-suit, kit 0557b): player 2 was aboard in 2,045 on PC 2 and never on PC 1, died
//! there in 2,059 and had a new ship in 2,359; the PCs parted in 2,045. The dock key beside a ship's door asks the same way.
//!
//! So the suit's owner tells it (`records::SUIT_HOME`): who, out of which suit, and into which ship or room. X4 does not let
//! them in then, and in the record's step every PC does, the owner too, player 1 as every other (`suit_entry::comes`). A PC
//! whose suit has no tie to that ship calls the same function of X4's with the ship that was told. What comes behind it was
//! alike already: X4's half second of fading, the seat or the floor aboard, and the empty suit's end by its owner's record.
//! WHAT IT COSTS: in an owned sector a player comes aboard as many steps later as a record takes. `sown_sy_longest` has the most.
//! A SUIT THAT IS SHOT ON ITS WAY IN: its end is a record of the same owner, so every PC does both in the same order, and
//! X4's half second runs in the game's time. Whoever's suit ends before that is over is dead, on every PC; behind it an empty
//! suit ends, and the player is aboard (READING).
//!
//! In `PERF_FRESH`: `sown_sy_done`, `_void`, `_longest` and `_sum`, made of each of them: the same on every PC, and `_done`
//! above 0 says that this stands. Each PC's own: `sown_sy_told`; `_waited`, how often X4 would have let somebody in on a PC
//! that is not the suit's owner; `_by_us`, those for whom this PC's suit had no tie. Goals 0: `sown_sy_apart`, it was done on
//! one PC and not on another (then the game is out of step); `_nameless`, the ship has no name for all, and the player waits;
//! `_alone`, the suit has none; `_unsent`, no room for the record, and X4 asks again.
//! Not covered: the airlock of a station (READING, 0x773340: a room lets in whoever floats in it).
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate};

use super::events::count;
use super::lacks::STEP;
use super::records::{self, Numbers};
use super::wishes::Asks;
use super::{Decides, built, decides, leave, local};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};
use crate::players::slots::pilot_death::suit_entry;

/// So many steps behind its record the same way home is not told again: X4 looks on until the player is aboard, and its half
/// second of fading lies in them.
const RESTS: u64 = 120;
/// Beside the slot in a record's first number: through a door, into the room that is told.
const BY_DOOR: u64 = 0x100;

/// The ways home that were told.
static ASKS: Asks = Asks::new();
/// Each player's last one: the suit's key, and the step of the record.
static LAST: [Cell<(u64, u64)>; PLAYERS_MAX] = [const { Cell::new((0, 0)) }; PLAYERS_MAX];
/// One number of all that were done,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and the most steps from an owner's look to the record's step.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// Another PC's suit had arrived here.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// X4 let somebody in on this PC alone.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// The suit had no tie to the ship here.
static BY_US: AtomicU64 = AtomicU64::new(0);

/// See `leave::lost`.
pub(super) fn lost() -> u64 {
    ASKS.apart.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    ASKS.forget();
    LAST.iter().for_each(|own| own.set((0, 0)));
    [&SUM, &LONGEST].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The first number of a record: the player in `slot` comes, `by_door` or where the suit is docked.
pub(super) const fn says(slot: u32, by_door: bool) -> u64 {
    slot as u64 | if by_door { BY_DOOR } else { 0 }
}

/// The way back; None: there is no such slot.
pub(super) fn read_of(who: u64) -> Option<(u32, bool)> {
    let slot = (who & !BY_DOOR) as usize;
    (1..=PLAYERS_MAX).contains(&slot).then_some((slot as u32, who & BY_DOOR != 0))
}

/// In step `tick` the way home out of `suit` was done not long ago: `last`.
pub(super) const fn rests(last: (u64, u64), suit: u64, tick: u64) -> bool {
    last.0 == suit && tick < last.1 + RESTS
}

/// The key of the live `object` by which every PC has it.
fn key_of(object: Address) -> Option<u64> {
    leave::key_by_all(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// X4 is about to let the player in `slot` out of `suit` into a ship: into `room`, or, null, where the suit is docked, which is
/// `ship`. True: it does so now. False: every PC does it in the step of the record this one tells, or waits for.
pub(crate) fn is_now(slot: u32, suit: Address, room: Address, ship: impl Fn() -> Option<Address>) -> bool {
    if !super::requested() || suit.is_null() {
        return true;
    }
    match decides(local::sector_key(suit.value())) {
        Decides::Everyone => return true,
        Decides::Elsewhere => {
            count(&WAITED);
            return false;
        }
        Decides::Here => {}
    }
    let last = LAST.get(slot.wrapping_sub(1) as usize).map(Cell::get);
    let Some((last, suit)) = last.zip(key_of(suit)) else {
        count(&ALONE);
        return true;
    };
    if rests(last, suit, gate::tick()) {
        return false;
    }
    let told = |own: Address| leave::key_told(own.offset(component::RUNTIME_ID.offset).load_plain::<u64>());
    // A room X4 made on this PC alone has no name for all: then the ship says it.
    let room = Some(room).filter(|room| !room.is_null()).and_then(told);
    let to = room.or_else(|| ship().and_then(told));
    ASKS.ask(records::SUIT_HOME, to.map(|to| [says(slot, room.is_some()), suit, to, 0]));
    false
}

/// Every PC, in the record's step: that player is let in.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    ASKS.go(slot, kind, numbers, |numbers| {
        let &[who, suit, to, ..] = numbers;
        let is_in = comes(who, suit, to);
        SUM.store(built::more(SUM.load(Relaxed), suit, to, who << 1 | u64::from(is_in)), Relaxed);
        LONGEST.fetch_max(gate::tick().saturating_sub(numbers[STEP]), Relaxed);
        is_in
    });
}

/// See `go`. False: the player is not in that suit any more, or there is no such ship.
fn comes(who: u64, suit: u64, to: u64) -> bool {
    let Some((slot, by_door)) = read_of(who) else { return false };
    let own = view_points::player_ship(slot).map(Address::of).filter(|&own| key_of(own) == Some(suit));
    let Some((own, to)) = own.zip(leave::here(to)) else { return false };
    let Some(has_tie) = suit_entry::comes(slot, own, to, by_door) else { return false };
    BY_US.fetch_add((!has_tie).into(), Relaxed);
    LAST[slot as usize - 1].set((suit, gate::tick()));
    true
}

/// The part of the `PERF_FRESH` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_sy_done", &ASKS.done),
        ("sown_sy_void", &ASKS.void),
        ("sown_sy_longest", &LONGEST),
        ("sown_sy_told", &ASKS.told),
        ("sown_sy_waited", &WAITED),
        ("sown_sy_by_us", &BY_US),
        ("sown_sy_alone", &ALONE),
        ("sown_sy_nameless", &ASKS.strangers),
        ("sown_sy_unsent", &ASKS.unsent),
        ("sown_sy_apart", &ASKS.apart),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_sy_sum", SUM.load(Relaxed));
}

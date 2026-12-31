//! A SHIP ON ITS PLAYER'S AUTOPILOT COMES OUT OF A GATE WHERE X4 PUTS IT, and on every PC alike.
//! MEASURED (gate24-ef, 0524, two PCs). By hand player 2 came out of a gate at its exit, bit for bit the same on both, in 5,022.
//! In 6,665 their autopilot flew, and the ship came out some 28 km beside the gate, turned as before it, at the numbers it had had
//! in the sector it left; and those were some 17 m apart, for each PC had flown its own copy there. In 8,693 the autopilot was on
//! on their own PC alone, which had switched it on in a sector of its own: there the ship was beside the gate again, and on the
//! other PC at the exit.
//! WHY (READING). X4 has two ways to give a ship of a player its place (0xd8a310) and its speed (0xd8a5d0): by hand into the
//! controller, on autopilot as an order to its pathing. Which one it asks its own words, and those are player 1's wherever we
//! are not in another player's scope. X4's delivery of a crossing runs outside: with player 1 at the stick the pathing of
//! player 2's ship heard neither where the gate had put it nor where it flies now, and flew it on from the old numbers. The
//! other way round, with player 1 on autopilot, a ship that player 2 flies by hand is told to the pathing alone.
//! THE CURE has two halves.
//! - `leads`: the piece of a ship says whether its player has the autopilot on (`level`), and every PC takes that over before
//!   the state goes in. What the autopilot does begins with `computers`, before the next scripts, as before.
//!   A PRESS WINS. A piece is written some steps before it is done, and in those steps the player may switch the autopilot on or
//!   off. Every PC does the press in the same step, so what X4 made of it is newer than the word in the piece, and that stands
//!   (`pressed`). Without this a player who switched it on beside a hand-over had it off again, and nobody told them (READING).
//! - `comes`: right behind X4's delivery, before the pathing's orders are carried out (`carried`), the place and the speed
//!   that X4 gave the ship are set once more in the scope of its player (`pilot_places`). The controller has both, whichever way
//!   X4 took: a gate has turned the speed when it asked. Player 1's ship needs none of it: X4's words are theirs.
//! The same on every PC: `sown_gu_out`, ships on autopilot that crossed so, and `sown_gu_sum`, a number of where they came out
//! and how they fly. Each PC's own: `sown_gu_hand`, ships flown by hand whose place was set once more; `sown_gu_own`, ships on
//! autopilot that went from one sector to another of the same owner; `sown_gu_led`, ships whose autopilot was on or off here
//! otherwise than where the piece was written. `sown_gu_failed`: the player could not be asked, or X4 did not move the ship; to be 0.
//! `sown_gu_press`, the same on every PC: pieces whose word was older than a press that said otherwise.
//! NOT COVERED: X4's own delivery outside a shared sector takes the same way, so it ought to have the same fault (READING, not
//! measured). Only what this module delivers is set once more. A travel drive that begins or ends in those few steps: it is as
//! the piece says, on every PC.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;
use super::{computers, level};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::players::slots::pilot_places::carry::{self, Again};

/// The random word's domain of `SUM`, "X4LGATEA".
const DOMAIN: u64 = 0x5834_4c47_4154_4541;

/// See above: `sown_gu_out`,
static OUT: AtomicU64 = AtomicU64::new(0);
/// `sown_gu_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_gu_hand`,
static HAND: AtomicU64 = AtomicU64::new(0);
/// `sown_gu_own`,
static OWN: AtomicU64 = AtomicU64::new(0);
/// `sown_gu_led`,
static LED: AtomicU64 = AtomicU64::new(0);
/// `sown_gu_press`
static NEWER: AtomicU64 = AtomicU64::new(0);
/// and `sown_gu_failed`.
static FAILED: AtomicU64 = AtomicU64::new(0);

/// A press of a player: its step, and whether the autopilot was on behind it.
pub(super) type Press = (u64, bool);
/// The last press of each player, by the slots from 1; the same on every PC.
static PRESSED: [Cell<Option<Press>>; PLAYERS_MAX] = [const { Cell::new(None) }; PLAYERS_MAX];

/// Another session begins.
pub(super) fn forget() {
    PRESSED.iter().for_each(|own| own.set(None));
    [&OUT, &SUM, &HAND, &OWN, &LED, &NEWER, &FAILED].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The last press of the player in `slot`, for whoever keeps the one before (`computers`).
pub(super) fn last_press(slot: u32) -> Option<Press> {
    press_of(slot).and_then(Cell::get)
}

/// See `last_press`.
fn press_of(slot: u32) -> Option<&'static Cell<Option<Press>>> {
    (slot as usize).checked_sub(1).and_then(|at| PRESSED.get(at))
}

/// Every PC in the same step, in the scope of the player in `slot`: X4 has done the start or the stop of the autopilot that they
/// asked for with a key or a click.
pub(crate) fn pressed(slot: u32) {
    if let Some(own) = press_of(slot) {
        own.set(Some((gate::tick(), computers::is_on_autopilot())));
    }
}

/// Whether the autopilot is on, by the last press `last` and by `is_on`, the word of a piece written in step `written`; and
/// whether the press says otherwise. A press in that very step counts: its answer is what every PC has.
pub(super) fn newest(last: Option<Press>, is_on: bool, written: u64) -> (bool, bool) {
    last.filter(|&(tick, _)| tick >= written).map_or((is_on, false), |(_, now)| (now, now != is_on))
}

/// Every PC, before the state of the ship that player `player` flies goes in: its autopilot is on or not, as where that was written
/// in step `written`, or as the player has had it since.
pub(super) fn leads(player: u32, is_on: bool, written: u64) {
    let (is_on, is_newer) = newest(press_of(player).and_then(Cell::get), is_on, written);
    NEWER.fetch_add(is_newer.into(), Relaxed);
    match computers::takes_over(player, is_on) {
        Some(was_other) => LED.fetch_add(was_other.into(), Relaxed),
        None => FAILED.fetch_add(1, Relaxed),
    };
}

/// What `ship` lies in, for `comes`.
pub(super) fn space_of(ship: Address) -> Address {
    ship.offset(component::PARENT.offset).load_plain::<Address>()
}

/// Right behind X4's delivery of a crossing of `ship`, which lay in `from`: when one of the players 2 to 8 flies it, it is for
/// their controller where X4 put it. `by_all`: every PC does this in the same step with the same ship.
pub(super) fn comes(ship: Address, from: Address, by_all: bool) {
    let player = level::pilot_of(ship);
    if player < 2 || level::hands_of(ship).is_none() {
        return;
    }
    if space_of(ship) == from {
        return count(&FAILED);
    }
    match carry::comes_out(player, ship) {
        None => count(&FAILED),
        Some((Again::Nothing, _)) => {}
        Some((Again::Place, _)) => count(&HAND),
        Some((Again::Flight, _)) if !by_all => count(&OWN),
        Some((Again::Flight, flies)) => {
            count(&OUT);
            SUM.store(sum_of(SUM.load(Relaxed), gate::tick(), player, &flies), Relaxed);
        }
    }
}

/// The number `before`, and the ship that player `player` flies as `flies` says in step `tick`.
pub(super) fn sum_of(before: u64, tick: u64, player: u32, flies: &[[f32; 4]; 6]) -> u64 {
    let three = |row: &[f32; 4]| row.map(f32::to_bits);
    flies.iter().fold(lockstep::seed(before ^ DOMAIN, tick, player.into(), 0, 0, 0), |all, row| {
        let [x, y, z, _] = three(row);
        lockstep::mix(lockstep::mix(all ^ (u64::from(x) | u64::from(y) << 32)) ^ u64::from(z))
    })
}

/// What C asks behind a press (presentation/ui/replay/ui_replay/apply.h).
mod to_c {
    x4::c_api_function! { [] x4sown autopilot_pressed(slot: u32) = super::pressed(slot) }
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gu_out", OUT.load(Relaxed));
    row.hex_u64("sown_gu_sum", SUM.load(Relaxed));
    row.u64("sown_gu_hand", HAND.load(Relaxed));
    row.u64("sown_gu_own", OWN.load(Relaxed));
    row.u64("sown_gu_led", LED.load(Relaxed));
    row.u64("sown_gu_press", NEWER.load(Relaxed));
    row.u64("sown_gu_failed", FAILED.load(Relaxed));
}

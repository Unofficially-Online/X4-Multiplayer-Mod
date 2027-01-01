//! EACH PLAYER'S TRAVEL AS THIS PC HAS IT, for the log. Nothing is done about it.
//! MEASURED (row 519, `menu_word`): some 450 steps behind the end of player 2's travel the server still took their ship for one that
//! travels, in a sector of another PC's, and that player's own PC did not. Both had counted the same start and the same end, and
//! no row of the log said when the drive of the copy went on again, or that it never went off.
//! So after each step every PC looks at each player's ship: whether its player is in the travel mode (1), whether an engine of it
//! travels (2), and whether a travel waits for its charge (4).
//!
//! In `PERF_NEXT`. `sown_dy_last`: the last times that changed here, `step:player:what`, each PC's own, and so is `sown_dy_turns`,
//! how often it did. In a sector with an owner the copies may hear of it some steps later; what never comes is a leftover.
//! `sown_dy_sum` is made of it in every step for the players whose sector nobody owns: the same on every PC, or a sector opened
//! with a drive that one PC alone has on.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{player, travel_drive};
use x4::{Address, Cell, Row, lockstep};

use super::attention::runtime_of;
use super::events::count;
use super::lasts::Lasts;
use super::{Decides, books, decides, scans, thrust};
use crate::determinism::attention::view_points::{self, PLAYERS_MAX};

/// The engines of a ship are looked up again behind so many steps, each player's in another one.
const AGAIN: u64 = 128;
/// X4's mode of a player who travels, and its event that a travel begins.
const TRAVEL_MODE: i32 = 1;
const TRAVELS: i32 = 0x1fa;
/// Of `SUM`.
const DRIVES: u64 = 0x4452_4956_4553_5f31;

/// A ship of a player's.
#[derive(Clone, Copy)]
struct Of {
    /// Its runtime ID; 0: none.
    ship: u64,
    /// Those of its engines, 0 behind the last.
    engines: [u64; thrust::ENGINES],
    /// What it did in the last step.
    did: u64,
}

impl Of {
    /// None.
    const NONE: Self = Self { ship: 0, engines: [0; thrust::ENGINES], did: 0 };
}

/// Each player's.
static OF: [Cell<Of>; PLAYERS_MAX] = [const { Cell::new(Of::NONE) }; PLAYERS_MAX];
/// See the head.
static TURNS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static LAST: Lasts<3, 10> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    OF.iter().for_each(|own| own.set(Of::NONE));
    [&TURNS, &SUM].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// What a ship does whose player is in the travel `mode`, of which an engine `travels`, and for which a `charge` waits.
pub(super) fn says(mode: bool, travels: bool, charge: bool) -> u64 {
    u64::from(mode) | u64::from(travels) << 1 | u64::from(charge) << 2
}

/// The ship of the player in `slot` after the step `tick`, and what it does; None: there is none.
fn looks(slot: u32, tick: u64) -> Option<Of> {
    let ship = view_points::player_ship(slot).map(Address::of)?;
    let was = OF[slot as usize - 1].get();
    let runtime = runtime_of(ship);
    let is_known = was.ship == runtime && !(tick + u64::from(slot)).is_multiple_of(AGAIN);
    let engines = if is_known { was.engines } else { thrust::engines_of(ship) };
    let person = scans::player_in(slot);
    let mode = !person.is_null() && person.offset(player::ACTIVITY).load_plain::<i32>() == TRAVEL_MODE;
    let on = |own: Address| own.offset(travel_drive::proposed::STATE).load_plain::<u8>() != 0;
    let did = says(mode, thrust::live(engines).any(on), books::due(ship, TRAVELS).is_some());
    Some(Of { ship: runtime, engines, did })
}

/// Every PC after the step `tick`.
pub(super) fn go(tick: u64) {
    let mut room = [(0, 0); PLAYERS_MAX];
    let places = view_points::player_sectors(&mut room);
    for (own, slot) in OF.iter().zip(1u32..) {
        let (was, now) = (own.get(), looks(slot, tick).unwrap_or(Of::NONE));
        own.set(now);
        if now.did != was.did {
            count(&TURNS);
            LAST.add([tick, slot.into(), now.did]);
        }
        let sector = places.iter().find(|&&(who, _)| who == slot).map(|&(_, sector)| sector);
        if sector.is_some_and(|sector| decides(sector) == Decides::Everyone) {
            SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DRIVES, tick, slot.into(), now.did, 0, 0), Relaxed);
        }
    }
}

/// The part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_dy_turns", TURNS.load(Relaxed)).hex_u64("sown_dy_sum", SUM.load(Relaxed));
    LAST.field(row, "sown_dy_last");
}

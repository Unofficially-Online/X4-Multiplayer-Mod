//! HOW HARD A SHIP IS TO HIT (row 485 of sharing).
//! X4 keeps a number in every ship, and what a gun aims at is as far beside the ship as that number says. It goes up while guns
//! have the player's ship in their line, and by the key for flares, up to 7 or 8. It runs down with the time, but only when a gun
//! asks for it (READING: 0x7e6a50, 0x71bac0, 0x7d62c0, 0x7d5fc0; `perf/fight_guns/evasion`).
//! In a sector with an owner the guns ask at the owner alone, and the key is done on every PC. So a player who threw flares there
//! and comes to another one is as hard to hit as the first gun finds it: long run down on the owner's PC, and as if the key was
//! pressed just now on the others, for 12 to 14 s. All guns that aim at the ship then aim elsewhere on each PC. READING; no game
//! has shown it yet. That a number that is otherwise parts a fight is MEASURED for the late join (join_world.md, 24 Dec: 41 guns).
//!
//! THE CURE IS OFF IN EVERY RELEASE: it takes up to 14 s of protection by flares from a player at a border. What is to take its place:
//! the number told with the ship, the same protection on every PC. `X4MP_SECTOR_HOW_HARD=1`, the same on every PC, is for test games
//! (`sown_hh_on`); all is counted without it, too. WITH IT:
//! IT BEGINS ANEW ON EVERY PC in the same step, for all ships of a sector that opens and for one that crosses or is moved into a
//! sector everybody works out: it is that of a new ship, run down until now, and whoever had a player's ship in the line counts
//! anew (that list is the player's). No PC has to tell anything, and from there on all guns ask on every PC. What it costs: who
//! threw flares or was shot at in the seconds before is as easy to hit as without. Not in a resync: there all PCs load one world.
//! `sown_hh_anew`: ships it began anew for: the same on every PC, unless one lacks a ship. Each PC's own: `sown_hh_back`: of them,
//! those that had another number here, `sown_hh_theirs`: of these, the ones with a player in them: above 0 on a PC says that this
//! was needed, `sown_hh_lists`: shooters forgotten.
//! X4 lifts the number under fire for its own player's ship only, player 1's in a step; for the others `fight_guns::noticed` does.
//! Not covered: a late join leaves out a ship that threw flares before any gun aimed at it.
//!
//! WHAT IS HERE SEES IT, TOO: every `LOOK_EVERY` steps each PC takes the numbers of the ships the players are in, where the ship is in
//! a sector everybody works out. `sown_hh_looks`: how many it took, `sown_hh_lifted`: of them, those that were harder to hit than
//! a new ship, `sown_hh_sum`: all of them, with whose they are and since when: all three the same on every PC, or two guns aim
//! elsewhere there. `sown_hh_last`: `step:key:number` of the last lifted ones. In the rows of a test (`sums`) `hard` is the same
//! for all ships of a sector.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::thread_state;
use x4::{Address, Cell, Row, gate, lockstep, net, registry, tls};

use super::events::count;
use super::lasts::Lasts;
use super::{Decides, decides, equal, leave, local, pilot, scans};
use crate::determinism::attention::view_points::PLAYERS_MAX;
use crate::session::join::join_world::views_weapons::{EVADE_AT, EVADE_VALUE, NOTICED_UNTIL, each_noticed};

/// `1`: it begins anew. Else what each PC has stays.
const SWITCH: &CStr = c"X4MP_SECTOR_HOW_HARD";

/// Every so many steps.
const LOOK_EVERY: u64 = 64;
/// What a new ship has.
pub(super) const NEW: f32 = 1.0;
/// A shooter in a player's list counts again from this game time on: at once.
const PAST: f64 = -1.0;
/// What the number is made of, "X4LHARD ".
const DOMAIN: u64 = 0x5834_4c48_4152_4420;

/// See the head.
static LOOKS: AtomicU64 = AtomicU64::new(0);
static LIFTED: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static LAST: Lasts<3, 6> = Lasts::new();
static ANEW: AtomicU64 = AtomicU64::new(0);
static BACK: AtomicU64 = AtomicU64::new(0);
static THEIRS: AtomicU64 = AtomicU64::new(0);
static LISTS: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(false);

/// Another session begins.
pub(super) fn forget() {
    let all = [&LOOKS, &LIFTED, &SUM, &ANEW, &BACK, &THEIRS, &LISTS];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) == Some(b"1"), Relaxed);
}

/// Every PC in the same step: the sector with these `objects` (their runtime IDs) opens.
pub(super) fn opens(objects: &[Cell<u64>]) {
    let live = objects.iter().filter_map(|own| registry::find(own.get())).map(Address::of);
    anew(live.filter(|&own| pilot::is_ship(own)));
}

/// Every PC in the same step: these live `ships` came into a sector everybody works out, or all PCs fly by now.
pub(super) fn anew(ships: impl Iterator<Item = Address>) {
    let Some(now) = tls::block_load(thread_state::GAME_TIME) else { return };
    let theirs: [_; PLAYERS_MAX] = core::array::from_fn(|place| equal::with_player(place as u32 + 1));
    for ship in ships {
        let players = || (1..).zip(&theirs).filter(|&(_, own)| *own == Some(ship)).map(|(slot, _)| slot);
        count(&ANEW);
        if of(ship).0 != NEW {
            count(&BACK);
            THEIRS.fetch_add(players().next().is_some().into(), Relaxed);
        }
        if IS_ON.load(Relaxed) {
            begins(ship, now);
            players().map(scans::player_in).for_each(forgets);
        }
    }
}

/// The ship at `ship` is as hard to hit as a new one, and that ran down at `now` last.
pub(super) fn begins(ship: Address, now: f64) {
    ship.offset(EVADE_VALUE).store_plain::<f32>(NEW);
    ship.offset(EVADE_AT).store_plain::<f64>(now);
}

/// Whoever had the ship of the player at `player` in the line counts anew.
fn forgets(player: Address) {
    each_noticed(player, |shooter| {
        count(&LISTS);
        shooter.offset(NOTICED_UNTIL).store_plain::<f64>(PAST);
        true
    });
}

/// Every PC, in each step: see the head.
pub(super) fn look() {
    if !gate::tick().is_multiple_of(LOOK_EVERY) {
        return;
    }
    for ship in equal::with_players() {
        if decides(local::sector_key(ship.value())) != Decides::Everyone {
            continue;
        }
        let key = leave::key_by_all(super::attention::runtime_of(ship)).unwrap_or(0);
        let (number, since) = of(ship);
        count(&LOOKS);
        SUM.fetch_add(sum_of(key, number, since), Relaxed);
        if number > NEW {
            count(&LIFTED);
            LAST.add([gate::tick(), key, number.to_bits().into()]);
        }
    }
}

/// How hard the ship at `ship` is to hit, and the game time that ran down at last; -1: no gun ever asked.
pub(super) fn of(ship: Address) -> (f32, f64) {
    (ship.offset(EVADE_VALUE).load_plain(), ship.offset(EVADE_AT).load_plain())
}

/// The part of one ship in the sum, the same in whatever order they come.
pub(super) fn sum_of(key: u64, number: f32, since: f64) -> u64 {
    lockstep::mix(lockstep::mix(DOMAIN ^ key ^ u64::from(number.to_bits())) ^ since.to_bits())
}

/// The part of the `PERF_NEXT` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_hh_looks", LOOKS.load(Relaxed)).u64("sown_hh_lifted", LIFTED.load(Relaxed));
    row.hex_u64("sown_hh_sum", SUM.load(Relaxed));
    LAST.field(row, "sown_hh_last");
    row.u64("sown_hh_on", IS_ON.load(Relaxed).into());
    row.u64("sown_hh_anew", ANEW.load(Relaxed)).u64("sown_hh_back", BACK.load(Relaxed));
    row.u64("sown_hh_theirs", THEIRS.load(Relaxed)).u64("sown_hh_lists", LISTS.load(Relaxed));
}

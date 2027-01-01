//! WHAT A FIGHT LEAVES AT THINGS, WHEN THEIR SECTOR OPENS. X4 keeps at everything that can be destroyed who attacked it last,
//! with what and when, and at a ship a list of what keeps it from travelling and when it looks at that list again. Both come
//! of hits. While a sector with a player in it is handed over (`flies`) those are not the same on every PC: its owner's fight
//! goes on through the last turns, and until the looks have found all ships equal they shoot otherwise. The looks do not see
//! it: neither is in the number of a ship, and of a station they ask only whether it is there.
//! MEASURED, in the rows of a test about its sectors (`sums`), 203 sharing games: behind an opening the last attacks were
//! otherwise in 26 and the lists in 28, mostly to the end of the game; in gate23b-bf from 1,942 to 24,651. None of them is
//! proven to have parted by it.
//! READING, what it can do. A hit is told to the scripts only where the last one was somebody else's, with something else or a
//! second ago (0x51fd80), so one PC alone would hear of it. An attack out of sight counts a target otherwise that was hit a
//! moment ago (0x4f43d0). A ship may travel again at the first look after its halt is over, up to 5 s sooner on one PC. And
//! the faction logic asks 30 to 90 minutes later when a thing was attacked last.
//! SO EVERY PC SETS BOTH in the step such a sector opens, to what all of them know, and nobody has to tell anything. A ship or
//! a station was attacked last when that was told last (`struck`), everything else never: no script of X4's asks a module. The
//! time is a second ago at the latest, so that the next hit is told on every PC, whoever's it is. Where the time is another
//! one here nobody is named for it any longer, for that was the attack the others may not have had. Nothing keeps a ship from
//! travelling any more: such a halt is some seconds long, and a hand-over that flies takes ten or more. X4 looks at the list
//! the next time it is asked.
//! A launch out of a dock is over then too (`launch_over`).
//! THE SHIP A PLAYER IS IN KEEPS ITS HALT, for that player sees it. So what keeps it is in its number in the looks
//! (`with_halts`): where that is otherwise their own PC tells the ship with the round (`again`), and the halt comes with it.
//! When a thing was attacked on purpose stays each PC's own: a player's bars alone go by that.
//! What it costs: whoever was hit within the hand-over has no attacker on X4's map until the next hit.
//! Not in a resync: there all PCs load one PC's world.
//!
//! `sown_ff_opens`: sectors so opened, `sown_ff_told`: their ships and stations that were ever attacked, `sown_ff_sum`: which,
//! and when: the same on every PC, and `_opens` above 0 says that this stands. `sown_ff_times`: things whose last attack was
//! another one here, `sown_ff_halts`: ships something kept from travelling here, `sown_ff_none`: ships without such a list,
//! `sown_ff_us`: the longest time one sector took: each PC's own. In the rows of a test `hits` and `halts` are the same behind
//! an opening, or this does not do it; `foes`, who it was, need not be.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, destructible, thread_state};
use x4::{Address, Cell, Row, lockstep, os, registry, tls};

use super::attention::runtime_of;
use super::events::count;
use super::pieces::us_since;
use super::{equal, launch_over, leave, pilot, struck};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// X4 tells of another hit of the same attacker so many seconds after the last one.
pub(super) const TELLS_AGAIN: f64 = 1.0;
/// The place of the engines among a ship's parts (session/own_snap/sums.h, OWN_SNAP_PART_RAMPS).
const RAMPS: u32 = 22;
/// What the number is made of, "X4LFOUGH".
const DOMAIN: u64 = 0x5834_4c46_4f55_4748;

/// What C does for this (session/own_snap/halts_of.h).
#[derive(Clone, Copy)]
#[repr(C)]
struct Doors {
    /// X4 looks anew at what keeps the ship from travelling, and unless that `stays` (1) nothing does any longer. 2: something
    /// did, 1: nothing did, 0: X4 has no such list for it.
    opens: extern "C" fn(Address, i32) -> i32,
    /// A number for what keeps the ship from travelling after this time; 0: nothing does.
    number: extern "C" fn(Address, f64) -> u64,
    /// When that began which keeps the ship from travelling longest; `struck::NEVER`: nothing does.
    began: extern "C" fn(Address) -> f64,
    /// A test's: something keeps the ship from travelling from this time on, for so many seconds.
    keeps: extern "C" fn(Address, f64, f64),
}

/// See `Doors`.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// See the head.
static OPENS: AtomicU64 = AtomicU64::new(0);
static TOLD: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static TIMES: AtomicU64 = AtomicU64::new(0);
static HALTS: AtomicU64 = AtomicU64::new(0);
static NONE: AtomicU64 = AtomicU64::new(0);
static MAX_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&OPENS, &TOLD, &SUM, &TIMES, &HALTS, &NONE, &MAX_US];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the same step: the sector `sector` with these `objects` (their runtime IDs) opens.
pub(super) fn opens(sector: u64, objects: &[Cell<u64>]) {
    let Some(now) = tls::block_load(thread_state::GAME_TIME) else { return };
    let from = os::performance_counter();
    count(&OPENS);
    let mut theirs = [Address::NULL; PLAYERS_MAX];
    theirs.iter_mut().zip(equal::with_players()).for_each(|(to, own)| *to = own);
    for own in objects.iter().filter_map(|own| registry::find(own.get())) {
        if own.is_class(class_id::proposed::DESTRUCTIBLE as i32) == Some(true) {
            attacked(Address::of(own), sector, now);
        }
        let ship = Address::of(own);
        if pilot::is_ship(ship) {
            let stays = theirs.contains(&ship);
            if !stays {
                launch_over::opens(ship);
            }
            match DOORS.get().map_or(0, |doors| (doors.opens)(ship, stays.into())) {
                0 => count(&NONE),
                1 => (),
                _ => count(&HALTS),
            }
        }
    }
    MAX_US.fetch_max(us_since(from), Relaxed);
}

/// When that began which keeps `ship` from travelling longest here; `struck::NEVER`: nothing does.
pub(super) fn halt_began(ship: Address) -> f64 {
    DOORS.get().map_or(struck::NEVER, |doors| (doors.began)(ship))
}

/// The sector of `ship` opens: X4 looks anew at what keeps it from travelling, and unless that `stays` nothing does any longer.
pub(super) fn halt_opens(ship: Address, stays: bool) {
    DOORS.get().map_or(0, |doors| (doors.opens)(ship, stays.into()));
}

/// A test's (`hit_here`): something keeps `ship` from travelling since `began`, for `length` seconds.
pub(super) fn halt_keeps(ship: Address, began: f64, length: f64) {
    if let Some(doors) = DOORS.get() {
        (doors.keeps)(ship, began, length);
    }
}

/// See `opens`: when the thing at `own` was attacked last, and by whom.
fn attacked(own: Address, sector: u64, now: f64) {
    let time = time_of(struck::for_all(own, sector), now);
    if time > struck::NEVER {
        count(&TOLD);
        SUM.fetch_add(sum_of(leave::key_by_all(runtime_of(own)).unwrap_or(0), time), Relaxed);
    }
    // The last attack, and the last one from a ship. Behind them is the last one on purpose.
    let times = own.offset(destructible::ATTACK_TIMES);
    let [last, _] = times.load_plain::<[f64; 2]>();
    if last != time {
        count(&TIMES);
        // The attacker, and the ship it came from.
        own.offset(destructible::ATTACKER).store_plain::<[u64; 2]>([0; 2]);
        own.offset(destructible::ATTACK_METHOD).store_plain::<u32>(0);
    }
    times.store_plain::<[f64; 2]>([time; 2]);
}

/// Every PC in the same step: a look has made the number `sum` of the ships with these runtime IDs, and two bits of each of their
/// `parts`. The same with what keeps those a player is in from travelling.
pub(super) fn with_halts(runtimes: &[Cell<u64>], sum: u32, parts: u64) -> (u32, u64) {
    let mut ships = [0; PLAYERS_MAX];
    ships.iter_mut().zip(equal::with_players()).for_each(|(to, own)| *to = runtime_of(own));
    let now = tls::block_load(thread_state::GAME_TIME).unwrap_or(0.0);
    let theirs = with_one_aboard(runtimes, &ships).filter_map(registry::find).map(Address::of);
    let numbers = theirs.map(|own| DOORS.get().map_or(0, |doors| (doors.number)(own, now)));
    numbers.fold((sum, parts), with_halt)
}

/// Those of `runtimes` that are one of `ships`, each once: two players may be in one ship, and that is then twice in `ships`.
pub(super) fn with_one_aboard(runtimes: &[Cell<u64>], ships: &[u64]) -> impl Iterator<Item = u64> {
    runtimes.iter().map(Cell::get).filter(|own| ships.contains(own))
}

/// See `with_halts`: one of them has the halt `own`, 0 for none. A number that could not be made stays 0, and none becomes that.
pub(super) fn with_halt((sum, parts): (u32, u64), own: u64) -> (u32, u64) {
    if own == 0 || sum == 0 {
        return (sum, parts);
    }
    let own = lockstep::mix(own);
    ((sum ^ own as u32).max(1), parts ^ (own & 3) << (2 * RAMPS))
}

/// The time every PC has for the last attack from now on, that everybody was `told` of.
pub(super) fn time_of(told: f64, now: f64) -> f64 {
    told.min(now - TELLS_AGAIN).max(struck::NEVER)
}

/// The part of one thing in the number, the same in whatever order they come.
pub(super) fn sum_of(key: u64, time: f64) -> u64 {
    lockstep::mix(lockstep::mix(DOMAIN ^ key) ^ time.to_bits())
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ff_opens", OPENS.load(Relaxed)).u64("sown_ff_told", TOLD.load(Relaxed));
    row.hex64("sown_ff_sum", SUM.load(Relaxed)).u64("sown_ff_times", TIMES.load(Relaxed));
    row.u64("sown_ff_halts", HALTS.load(Relaxed)).u64("sown_ff_none", NONE.load(Relaxed));
    row.u64("sown_ff_us", MAX_US.load(Relaxed));
}

/// What C calls (session/own_snap/sums.h).
mod to_c {
    x4::c_api_function! { [] x4sown fought_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}

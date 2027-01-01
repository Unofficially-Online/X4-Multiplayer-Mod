//! HOW FAST A SHIP CAN BE THAT NOBODY FLIES: one without engines, a docked one (row 551, NOT SHOWN YET).
//! X4 writes into a ship how fast it can be as it works its flight out (ship +0x3ac to +0x3b8, 0x6dc610), and asks for it much later:
//! at a target that can move, which is one whose top speed there is not 0, a gun looks further than it reaches, and its ray goes as
//! much further than the point it aims at; at one that can not, no further than that point (READING, 0x816d20, 0x34fce0). In a sector
//! with an owner each PC works that out for itself and at other times, and `kept` puts it right at the opening for the ships that fly.
//! MEASURED (yardbox-0595w16-off, both logs): a destroyer whose engines had been taken off was not among the 232 ships `kept` put right
//! as its sector opened in 4,770. From 7,552 on guns with every word of their log alike looked at it some steps earlier on PC 1, or there
//! alone; where both looked, the ray met it on PC 1 and nothing on PC 2; and in 7,967 one shot on PC 1 alone, and the game parted. That
//! this number was unlike is a GUESS: no log of that game has it. `aim step=` has it now.
//!
//! So in the step a sector is everybody's every PC works it out anew for each ship there that has no way of its own, without boost and
//! travel, out of the engines that work, as X4 does (`top_speeds`). A ship without engines can not move then, on every PC.
//! In `PERF_NEXT`: `sown_hz_ships`, such ships, and `sown_hz_sum`, what they keep from then on, by their keys: the same on every PC; and
//! `sown_hz_else`, those that had kept another number here, and `sown_hz_last`, the key of the last one that could move here and can not,
//! or the other way round: each PC's own, and above 0 on one PC they say that this was needed. `X4MP_STILL_SPEED=0`, the same on every PC,
//! for the red game: each keeps its own, and `sown_hz_sum` is made of that.
//! WHAT IS OTHERWISE THAN IN X4: a docked ship keeps there how fast it could be as it last flew, with its boost if it had one on.
//! NOT COVERED: a ship that crosses in another one's dock, and what one PC's own displays make X4 write there behind the opening.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::engine_parameters;
use x4::{Address, Row, image, lockstep, registry};

use super::{built, craft, kept, leave, pilot, top_speeds, turns, wings};

/// The switch.
const SWITCH: &CStr = c"X4MP_STILL_SPEED";
/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// See the head.
static SHIPS: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static ELSE: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&SHIPS, &SUM, &ELSE, &LAST].into_iter().for_each(|own| own.store(0, Relaxed));
    IS_OFF.store(turns::number(SWITCH) == Some(0), Relaxed);
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_hz_ships", SHIPS.load(Relaxed)).hex64("sown_hz_sum", SUM.load(Relaxed));
    row.u64("sown_hz_else", ELSE.load(Relaxed)).hex_u64("sown_hz_last", LAST.load(Relaxed));
}

/// One of these is 0 and the other is not, as numbers of 32 bits: by one of them the ship can move.
pub(super) fn is_apart(one: u32, other: u32) -> bool {
    let moves = |bits: u32| f32::from_bits(bits).abs() >= 0.0001;
    moves(one) != moves(other)
}

/// Sector `key` is everybody's from this step on: every PC, behind `kept::opens` and as that while the hull its owner told of the
/// engines still counts.
pub(super) fn opens(key: u64) {
    if !image::mapped(engine_parameters::proposed::function::PREPARE.rva) {
        return;
    }
    wings::each_thing_in(key, |runtime| {
        let Some(ship) = registry::find(runtime).map(Address::of).filter(|&own| pilot::is_ship(own)) else {
            return;
        };
        // `kept` has those that fly, and one PC alone has the ships of the traffic that end now.
        let is_flown = wings::agent_of(runtime).is_some_and(|agent| kept::steered_by(agent).is_some());
        if !is_flown && !craft::ends_here(ship) {
            one(ship, leave::key_told(runtime).unwrap_or(0));
        }
    });
}

/// See `opens`: the live `ship` with this `key`, 0: it has none.
fn one(ship: Address, key: u64) {
    let had = top_speeds::kept_by(ship);
    let now = top_speeds::usual_of(ship);
    if had != now {
        ELSE.fetch_add(1, Relaxed);
        if is_apart(had[0], now[0]) {
            LAST.store(key, Relaxed);
        }
    }
    let is_off = IS_OFF.load(Relaxed);
    if !is_off {
        top_speeds::keeps(ship, now);
    }
    if key != 0 {
        SHIPS.fetch_add(1, Relaxed);
        let [top, plain, gain, plain_gain] = if is_off { had } else { now }.map(u64::from);
        let speeds = built::more(key, top, plain, 0);
        SUM.fetch_add(lockstep::mix(built::more(speeds, gain, plain_gain, 0)), Relaxed);
    }
}

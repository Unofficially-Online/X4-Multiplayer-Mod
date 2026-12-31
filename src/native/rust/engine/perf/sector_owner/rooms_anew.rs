//! A ROOM A PLAYER HAS LEFT KEEPS THE LEVEL IT HAD WITH THEM IN IT, AND NOT ON EVERY PC. X4 has 11 for the room a player is in, 10 for
//! the one beside it, and for any other room what its ship or station has. It works a room's level out anew when that of the ship or
//! station changes, and as its own camera goes out of the room (READING, 0x76e520, 0x3d5880, 0x3ba8b0). The camera is one PC's, so
//! that word is kept out of the game on all of them (`view_points`, the triggers): a player who gets into the suit leaves a bridge
//! with 11 behind, as long as the ship's own level stays. Where every PC works that ship out it is so on every PC. In a sector with
//! an owner it is so on the owner's alone: on the others the ship is far, comes near later, and the bridge has the ship's 9.
//! MEASURED (suit64-first, kit 0564, both logs): player 1 went out of his battleship in 1,183 and stayed out. Its sector opened in
//! 5,288. The eight people on the bridge 92dc9 had 11 on PC 1 and 9 on PC 2 in all of 313 rows from 5,289 to the end, the two in
//! other rooms 9 on both. In 5,289 scripts heard of their level 22 times on PC 1 and 37 on PC 2, and in 6,361, as one of the eight
//! walked out of the bridge, a script heard of that on PC 1 alone. The game kept step to its end.
//!
//! So behind X4's look at a sector that opens (`just_open`), and at a ship that crosses into everybody's sector (`crossed`), every PC
//! has X4 work out the rooms of what somebody is near to as well, from the outside in, and sets those that have another level. Who is
//! in a room gets the room's with it. Nobody hears X4's own events of that: what scripts knew and what is so now is told behind it,
//! by every PC alike.
//!
//! In `PERF_FRESH`. The same on every PC: `sown_rx_with`, rooms with somebody in or beside them behind such a look, and `_sum`, made
//! of them. Each PC's own: `sown_rx_asked`, rooms X4 was asked about; `_set`, those that had another level here: above 0 this was
//! needed and stands; `_last`, the last of these; `_us`, the longest look at one ship or station. Must be none: `_full`.
//! Not covered: a landing pad. It is a room for X4, but one that gets its bodies anew with a new level, and with them a shared
//! number, on one PC alone if only one had another level. It is asked about and never set. `sown_rx_pads`, pads that have another level
//! than X4 works out, is each PC's own: 0 says that the case did not come.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, os, registry};

use super::attention::{self, Kind, NEARBY, here, kind_of, runtime_of};
use super::events::count;
use super::pieces::us_since;
use super::{Decides, crossed, decides, leave, local, travel};
use crate::determinism::attention::view_points;

/// Rooms of one ship or station at most,
const ROOMS: usize = 1 << 10;
/// and how deep it is looked through.
const DEEP: u32 = 6;

/// The rooms of the one that is looked at.
static MET: [Cell<u64>; ROOMS] = [const { Cell::new(0) }; ROOMS];
/// See the head: asked about,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// set,
static SET: AtomicU64 = AtomicU64::new(0);
/// the last of these,
static LAST: AtomicU64 = AtomicU64::new(0);
/// with somebody,
static WITH: AtomicU64 = AtomicU64::new(0);
/// one number of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// the pads,
static PADS: AtomicU64 = AtomicU64::new(0);
/// those there was no place for,
static FULL: AtomicU64 = AtomicU64::new(0);
/// and the time.
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

/// What becomes of a room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fate {
    /// It has the level X4 works out.
    Stays,
    /// It gets that level.
    IsSet,
    /// It keeps the one it has: a pad.
    IsCounted,
}

/// See `Fate`: a room or a pad (`is_pad`) has the level `before`, and X4 works out `now`.
pub(super) const fn fate(is_pad: bool, before: i32, now: i32) -> Fate {
    match (before == now, is_pad) {
        (true, _) => Fate::Stays,
        (false, true) => Fate::IsCounted,
        (false, false) => Fate::IsSet,
    }
}

/// Somebody is in a room with this `level`, or beside it.
pub(super) const fn has_somebody(level: i32) -> bool {
    level > NEARBY
}

/// Another session begins.
pub(super) fn forget() {
    for own in [&ASKED, &SET, &LAST, &WITH, &SUM, &PADS, &FULL, &LONGEST_US] {
        own.store(0, Relaxed);
    }
}

/// Every PC in the same step, behind X4's look at the thing `runtime`, and ahead of what scripts are told of it: is it a ship or a
/// station in everybody's sector with somebody near, X4 works out the levels of its rooms.
pub(super) fn go(runtime: u64) {
    let Some(whole) = registry::find(runtime).map(Address::of) else { return };
    let is_one = here(whole) >= NEARBY && kind_of(whole) == Kind::Outer && !attention::is_space(whole);
    if !is_one || decides(local::sector_key(whole.value())) != Decides::Everyone {
        return;
    }
    let from = os::performance_counter();
    // First the list: a room that comes nearer may get more in it.
    let mut many = 0;
    attention::rooms_of(whole, DEEP, false, &mut |room, _| match MET.get(many) {
        Some(place) => {
            place.set(runtime_of(room));
            many += 1;
        }
        None => count(&FULL),
    });
    travel::between_steps(|| MET[..many].iter().for_each(|room| one(room.get())));
    LONGEST_US.fetch_max(us_since(from), Relaxed);
}

/// See `go`: the room `runtime`.
fn one(runtime: u64) {
    let Some(room) = registry::find(runtime) else { return };
    let own = Address::of(room);
    // Of what hangs in no world X4 would take the level away.
    if !attention::is_in_world(own) {
        return;
    }
    count(&ASKED);
    match fate(attention::is_pad(own), here(own), view_points::level_worked_out(room)) {
        Fate::Stays => {}
        Fate::IsCounted => return count(&PADS),
        Fate::IsSet => {
            view_points::level_recompute(room);
            count(&SET);
            LAST.store(leave::key_of(runtime).unwrap_or(0), Relaxed);
        }
    }
    let level = here(own);
    if let Some(key) = leave::key_of(runtime).filter(|_| has_somebody(level)) {
        count(&WITH);
        SUM.fetch_add(crossed::mark(gate::tick(), key, level, level), Relaxed);
    }
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_rx_with", WITH.load(Relaxed));
    row.hex_u64("sown_rx_sum", SUM.load(Relaxed));
    row.u64("sown_rx_asked", ASKED.load(Relaxed));
    row.u64("sown_rx_set", SET.load(Relaxed));
    row.hex_u64("sown_rx_last", LAST.load(Relaxed));
    row.u64("sown_rx_pads", PADS.load(Relaxed));
    row.u64("sown_rx_full", FULL.load(Relaxed));
    row.u64("sown_rx_us", LONGEST_US.load(Relaxed));
}

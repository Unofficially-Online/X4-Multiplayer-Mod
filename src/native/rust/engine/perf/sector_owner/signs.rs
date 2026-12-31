//! The signs and the mist X4 puts at a station somebody comes near to. By the rule `near` each PC has those its own player
//! came near to, with numbers of its own list and no portable ID (`runtime_ids::routes_resolve::is_for_looks`). But both stand in a save
//! (MEASURED by v3-register: 2 to 4 signs and 2 to 15 such regions in four start saves), so every PC that loads it has those of
//! whoever was near when it was written, with numbers of the list all PCs share. The first PC whose player leaves would take
//! them away alone, and the numbers that are free again there would go to the next thing X4 makes: another one than elsewhere
//! (READING).
//! So before a PC looks with its own player's eyes alone, every PC takes these things away at every station, with X4's own
//! functions and in one order, and makes them anew where somebody is near: from its own list then. Until that step all PCs
//! count all players' views, so near is the same on all of them. Who joins late has to do it when it looks for the first time;
//! the others have none of the shared list any longer.
//! BEHIND A JOIN EVERY PC DOES IT AGAIN, in that same step (`again`), as at the session's start. A sign is a part of its
//! station: where one comes or goes X4 asks for the station's octree again, and every PC looks at the station's parts then
//! (determinism/navigation/nav_octree/shapes.h). While only the PC that had joined made them anew, it alone found other parts and
//! gave the station a new number, and from then on every octree showed at other steps on each PC. MEASURED (help-late-0517 and
//! line-late-0516, both PCs' logs): 8 stations made anew on player 2's PC alone, 8 asks there and none on player 1's, `renewed=2`
//! and 0. The small traffic of player 2's zone began in 8,696 on one PC and in 8,712 on the other, and with it a police ship:
//! apart in 8,697; in the other game in 8,604 and in 8,616: apart in 8,605. In the five worlds of these late joins that began on
//! all PCs at once the asks came on all alike.
//! A station that changes its owner gets new signs where somebody is near: X4's makers are known by their place, not by who
//! calls them. X4's random word is as before afterwards (`travel::between_steps`).
//! There a host's sign has a number of the joiner's own load list, for a saved one of no shared list is refused (`join_ids`).
//! Not known: whether a super highway's stream can stand in a save (none in 16 start saves, but nobody flew one there).
//! `sown_si_all` and `sown_si_anew`, stations looked at and those with somebody near, the last time, are the same on every PC of
//! a start, and again once the sectors have owners behind a join; the first above 0 says that this stands. By the rule `far` both
//! are 0. Each PC's own: `sown_si_times` (`PERF_HANDS`), how often it did this, one more behind each join, and `sown_si_us`, how
//! long the last time took.
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component};
use x4::{Address, Cell, Component, Row, os, registry};

use super::events::count;
use super::pieces::us_since;
use super::wanted::x4s;

/// X4's functions here take the station; those that make signs also whether to do so where there are some.
type StationFn = extern "C" fn(Address, u8);
/// X4 takes the signs of a station away (9.00),
const TAKE_SIGNS: u32 = 0x7f_a4a0;
/// and its mist.
const TAKE_MIST: u32 = 0x7f_a880;
/// X4 makes the signs,
const MAKE_SIGNS: u32 = 0x7f_9bc0;
/// and the mist.
const MAKE_MIST: u32 = 0x7f_a5c0;
/// X4's question whether something is near enough at a level: the thing, the level, whether to go by the picture.
type IsNearFn = extern "C" fn(Address, i32, u8) -> u8;
/// See `IsNearFn`.
const IS_NEAR: u32 = 0x3e_6a10;
/// Stations at most.
const STATIONS: usize = 1 << 13;

/// The runtime IDs of the stations, while they are gone through.
static FOUND: [Cell<u64>; STATIONS] = [const { Cell::new(0) }; STATIONS];
/// It is done in this session, and since somebody joined.
static IS_DONE: AtomicBool = AtomicBool::new(false);
/// So often this PC did it.
static TIMES: AtomicU64 = AtomicU64::new(0);
/// Stations there were the last time,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and those that got their things anew.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// Stations there was no room for: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Microseconds all of it took.
static US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    IS_DONE.store(false, Relaxed);
    TIMES.store(0, Relaxed);
    ALL.store(0, Relaxed);
    ANEW.store(0, Relaxed);
    US.store(0, Relaxed);
}

/// Every PC in the same step, in which the sectors may have owners again behind a join: at the next look all do it.
pub(super) fn again() {
    IS_DONE.store(false, Relaxed);
}

/// Before this PC counts its own player's view alone, by the rule `near`: see above.
pub(super) fn renew() {
    if IS_DONE.load(Relaxed) || !super::is_near() {
        return;
    }
    let Some(map) = registry::map() else { return };
    IS_DONE.store(true, Relaxed);
    count(&TIMES);
    ANEW.store(0, Relaxed);
    let begun = os::performance_counter();
    let mut many = 0;
    registry::each_live(map, |object: Component| {
        if object.is_class(class_id::proposed::STATION as i32) != Some(true) {
            return;
        }
        match FOUND.get(many) {
            Some(to) => {
                to.set(object.runtime_id().unwrap_or(0));
                many += 1;
            }
            None => count(&FULL),
        }
    });
    ALL.store(many as u64, Relaxed);
    for own in &FOUND[..many] {
        let Some(station) = registry::find(own.get()).map(Address::of) else { continue };
        x4s::<StationFn>(TAKE_SIGNS)(station, 0);
        x4s::<StationFn>(TAKE_MIST)(station, 0);
        let level = station.offset(component::ATTENTION.offset).load_plain::<i32>();
        if x4s::<IsNearFn>(IS_NEAR)(station, level, 0) != 0 {
            count(&ANEW);
            x4s::<StationFn>(MAKE_SIGNS)(station, 1);
            x4s::<StationFn>(MAKE_MIST)(station, 0);
        }
    }
    US.store(us_since(begun), Relaxed);
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in
        [("sown_si_all", &ALL), ("sown_si_anew", &ANEW), ("sown_si_full", &FULL), ("sown_si_us", &US)]
    {
        row.u64(name, value.load(Relaxed));
    }
}

/// The part of the `PERF_HANDS` row, for the one above is full.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_si_times", TIMES.load(Relaxed));
}

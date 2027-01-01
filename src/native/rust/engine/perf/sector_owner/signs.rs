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
//! A STATION THAT IS STILL BEING BUILT has both, too, and X4 says of it that it is no station until it stands. So its things
//! stayed with the numbers all PCs share, until the PC whose player was far away took them away alone. MEASURED (row 579:
//! rslong-0595w14-1, rslong-0595w17-1 and -2, each by the one thing its census was unlike in, 1,800 steps behind a resync): the
//! mist of such a station near player 1, in the second 1e4d0d8. Its save had 1,137 stations that stand, as many as were looked
//! at, and 51 that did not. The mist does nothing in the game (READING: its region has no field at all). A sign does, see above;
//! no game has been seen to part by one of these.
//! So every PC takes the things of these away as well, and makes them anew where somebody is near. They are found as what hangs in
//! the zones, and not by the registry's slots: one that says no more than that it is taken may be a connection's. Of a wreck they
//! are taken away, and it gets none.
//! WHICH QUESTION IS ASKED decides it. X4 has two (READING): slot 573 says yes only while the object's own state is 0, slot 572
//! by what it was made as (0x7eb2c0, 0x7eb290). The first form of this asked slot 573. MEASURED (rslong-0595w19-1, both logs and
//! its save): it went through the zones, 83 ms in place of 41, counted 0 of the 50 stations being built and the 23 wrecks that hang
//! in them, and the game parted by the same mist as before. So what hangs in the zones is counted now, and of these what X4 made
//! as stations.
//! `sown_si_all` and `sown_si_anew`, stations looked at and those with somebody near, the last time, are the same on every PC of
//! a start, and again once the sectors have owners behind a join; the first above 0 says that this stands. By the rule `far` both
//! are 0. So are, in `PERF_NEXT`, `sown_si_sites`, stations being built, and `sown_si_wrecks`: above 0 the first says that they are
//! looked at, too. Should they be 0: `sown_si_hang`, all that hangs in the zones, and `sown_si_made`, those of them made as
//! stations, whatever their state, say where they went.
//! `X4MP_SITE_SIGNS=0`, the host's, leaves both as they are, for the red game.
//! Each PC's own: `sown_si_times` (`PERF_HANDS`), how often it did this, one more behind each join, and `sown_si_us`, how long the
//! last time took.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::call::{IsClassByte, vtable_entry};
use x4::data::component::slot::IS_REAL_CLASS;
use x4::data::{class_id, component, zone};
use x4::{Address, Cell, Component, Row, os, registry};

use super::events::count;
use super::pieces::us_since;
use super::wanted::x4s;
use super::{built, turns};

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
/// The switch: those being built and the wrecks, too.
const SWITCH: &CStr = c"X4MP_SITE_SIGNS";
/// `component::CREATION_MODE` of a wreck,
const WRECK: u32 = 1;
/// and of what is being built.
const IN_WORK: u32 = 2;
/// How X4's registry is asked for what it gives to nobody who wants something that lives.
const ANY: u32 = 0;

/// The runtime IDs of the stations, while they are gone through.
static FOUND: [Cell<u64>; STATIONS] = [const { Cell::new(0) }; STATIONS];
/// It is done in this session, and since somebody joined.
static IS_DONE: AtomicBool = AtomicBool::new(false);
/// So often this PC did it.
static TIMES: AtomicU64 = AtomicU64::new(0);
/// Stations there were the last time,
static ALL: AtomicU64 = AtomicU64::new(0);
/// those being built,
static SITES: AtomicU64 = AtomicU64::new(0);
/// wrecks,
static WRECKS: AtomicU64 = AtomicU64::new(0);
/// all that hangs in the zones,
static HANG: AtomicU64 = AtomicU64::new(0);
/// what of that was made as a station,
static MADE: AtomicU64 = AtomicU64::new(0);
/// and those that got their things anew.
static ANEW: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// Stations there was no room for: must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Microseconds all of it took.
static US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    IS_DONE.store(false, Relaxed);
    IS_OFF.store(turns::number(SWITCH) == Some(0), Relaxed);
    [&SITES, &WRECKS, &HANG, &MADE].into_iter().for_each(|own| own.store(0, Relaxed));
    TIMES.store(0, Relaxed);
    ALL.store(0, Relaxed);
    ANEW.store(0, Relaxed);
    US.store(0, Relaxed);
}

/// Every PC in the same step, in which the sectors may have owners again behind a join: at the next look all do it.
pub(super) fn again() {
    IS_DONE.store(false, Relaxed);
}

/// What is done with the things of a station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Does {
    /// Nothing.
    Leaves,
    /// They are taken away.
    Takes,
    /// They are taken away, and made anew where somebody is near.
    Renews,
}

/// See `Does`: of a station that stands (`lives`), or of one that hangs in a zone and has X4's `mode`.
pub(super) const fn does(lives: bool, mode: u32) -> Does {
    match (lives, mode) {
        (true, _) | (false, IN_WORK) => Does::Renews,
        (false, WRECK) => Does::Takes,
        _ => Does::Leaves,
    }
}

/// `own` is a station that stands: X4 says no of one that is being built, and of a wreck.
pub(super) fn is_station(own: Component) -> bool {
    own.is_class(class_id::proposed::STATION as i32) == Some(true)
}

/// X4 made `own` as a station, whatever its state is.
pub(super) fn was_made_as_one(own: Component) -> bool {
    let made = vtable_entry::<IsClassByte>(own, IS_REAL_CLASS);
    made.is_some_and(|made| made(own.ptr().cast(), class_id::proposed::STATION as i32) != 0)
}

/// The stations among `all`, what hangs in a zone, that do not stand: their runtime IDs.
fn hidden_in(all: impl Iterator<Item = Address>) -> impl Iterator<Item = u64> {
    let all = all.inspect(|_| count(&HANG)).filter_map(Address::component);
    let made = all.filter(|&own| was_made_as_one(own)).inspect(|_| count(&MADE));
    made.filter(|&own| !is_station(own)).filter_map(Component::runtime_id)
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
    let notes = |many: &mut usize, runtime: u64| match FOUND.get(*many) {
        Some(to) => {
            to.set(runtime);
            *many += 1;
        }
        None => count(&FULL),
    };
    registry::each_live(map, |object: Component| {
        if is_station(object) {
            notes(&mut many, object.runtime_id().unwrap_or(0));
        }
    });
    ALL.store(many as u64, Relaxed);
    let lives = many;
    [&SITES, &WRECKS, &HANG, &MADE].into_iter().for_each(|own| own.store(0, Relaxed));
    if !IS_OFF.load(Relaxed) {
        registry::each_live(map, |object: Component| {
            if object.is_class(zone::CLASS_ZONE as i32) == Some(true) {
                hidden_in(built::children(Address::of(object))).for_each(|own| notes(&mut many, own));
            }
        });
    }
    for (nth, own) in FOUND[..many].iter().map(Cell::get).enumerate() {
        let found = if nth < lives { registry::find(own) } else { registry::find_in(map, own, ANY) };
        let is_over = |own: &Address| nth >= lives && registry::is_dead(*own);
        let Some(station) = found.map(Address::of).filter(|own| !is_over(own)) else { continue };
        let mode = station.offset(component::CREATION_MODE).load_plain::<u32>();
        let what = does(nth < lives, mode);
        if what == Does::Leaves {
            continue;
        }
        if nth >= lives {
            count(if mode == WRECK { &WRECKS } else { &SITES });
        }
        x4s::<StationFn>(TAKE_SIGNS)(station, 0);
        x4s::<StationFn>(TAKE_MIST)(station, 0);
        if what == Does::Takes {
            continue;
        }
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

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_si_sites", SITES.load(Relaxed)).u64("sown_si_wrecks", WRECKS.load(Relaxed));
    row.u64("sown_si_hang", HANG.load(Relaxed)).u64("sown_si_made", MADE.load(Relaxed));
}

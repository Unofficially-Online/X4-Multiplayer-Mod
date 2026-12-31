//! The last net under a sector that goes back to all: a thing that one PC alone has ends.
//! When a sector is handed over every PC looks whether it is equal (`equal`). A ship that is otherwise is put, and the sector's
//! whole turn takes away what its owner has no more. Nothing makes what one PC lacks: a laser tower has a cockpit, an engine
//! and a gun, each with a name of its own. (MEASURED, slc-supply3: a tower laid out alike on both PCs in step 1,293 was gone
//! on one when its sector had its first turn at 1,806, and from then on.) Such a sector opened out of step.
//! So what is alone in one look, and again in the next one behind a whole turn of its sector, ends by its owner's record: every
//! PC that has it takes it away in the same step, and the look after that finds the same everywhere.
//! ONLY what a ship lays out or lets fall: a laser tower, a mine, a satellite, a probe, a beacon, a crate. NEVER what belongs to
//! a player, whoever it is, nor what a player is in. Whoever has the thing decides that, for a PC that lacks it can not know what
//! it is. All else stays as it was: the sector opens out of step, and says so.
//! THIS IS NO CURE. Something is taken from the world that nobody ordered, so `sown_lone_ended` above 0 is a fault of ours, and
//! its cause has to be found. So it is off but with `X4MP_SECTOR_LONE=1`, the host's: test games set it, and no release has it
//! by being forgotten.
//! Not covered: a mission that waits for the thing hears of its end on no PC that lacks it.
//!
//! A ZONE X4 made for ships that one PC alone has ends in the same way, always, switch or not: nobody ordered it, and X4
//! makes another one when a ship needs one. A sector's turns are to say which zones are gone (`zones`). MEASURED in
//! hl07-loop: three looks at a sector found two zones of the save on the other PC alone, the whole turn between them named
//! neither, and the sector opened out of step. Some 500 steps later a ship flew into one of them there, while its owner's PC
//! made a new zone for it: one number more of those all PCs count together, and from that step on they were apart.
//! So one its owner lacks ends behind the look that found it, and one he has alone behind the look after the whole turn that
//! was to have it made. It ends on every PC that has it, in the same step, when it is empty there; if not, once more behind
//! the next look. This is a net, too: `sown_lone_zones` counts the records, the same on every PC, and above 0 a turn has left
//! a zone out, which is a fault of ours.
//! Not covered: a zone that is not empty behind both. The sector opens out of step then, as before, and says so.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::c::Opaque;
use x4::data::{
    collectable_ammo, collectable_blueprints, collectable_data, collectable_shield_restore,
    collectable_wares, component, mine, nav_beacon, resource_probe, satellite, ship, ship_macro_data, zone,
};
use x4::{Address, Cell, Row, guard, image, net};

use super::ahead::now;
use super::events::count;
use super::records::{self, Numbers};
use super::{jumps, leave, local, pilot, zones};
use crate::players::factions::faction_present;

/// The switch.
const SWITCH: &CStr = c"X4MP_SECTOR_LONE";
/// What the record of a death has in the place of 'it is a ship' when it is about such a thing.
pub(super) const ALONE: u64 = 3;
/// The same for a zone, and
pub(super) const ZONE_ALONE: u64 = 4;
/// where the key of its sector is in that record.
const SECTOR: usize = 6;
/// Things that are remembered from one look to the next: one look names many (`singled`).
const ROOM: usize = 256;
/// Why X4 ends what has been there long enough.
const TIME_UP: u32 = 0xe;

/// U::Component's own end of an object: the object, why, who did it, when.
type KillFn = extern "C" fn(Address, u32, Address, f64);
/// What X4 knows of a macro's ships.
type DataFn = extern "C" fn(Address) -> Address;

/// What a ship lays out or lets fall and is no ship: where X4 has the functions of its type, and what the log calls it.
const SORTS: [(u32, &str); 9] = [
    (mine::global::VTABLE.rva, "mine"),
    (satellite::global::VTABLE.rva, "satellite"),
    (resource_probe::global::VTABLE.rva, "probe"),
    (nav_beacon::global::VTABLE.rva, "beacon"),
    (collectable_wares::global::VTABLE.rva, "crate"),
    (collectable_ammo::global::VTABLE.rva, "crate"),
    (collectable_data::global::VTABLE.rva, "crate"),
    (collectable_blueprints::global::VTABLE.rva, "crate"),
    (collectable_shield_restore::global::VTABLE.rva, "crate"),
];

/// A thing the owner saw alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    /// Its key,
    pub(super) key: u64,
    /// the step its sector was handed over in,
    pub(super) since: u64,
    /// the look that found it first, from 1 on,
    pub(super) first: u32,
    /// the one behind which its end was told last; 0: none.
    pub(super) told: u32,
    /// and how often it was.
    pub(super) tries: u32,
}

/// What comes next for a thing that is alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// One turn more: it may only have been late.
    Turn,
    /// It ends, and one turn more.
    End,
    /// It was to end and is there still: nothing helps.
    Nothing,
}

/// See `Next`: the look `look` found it alone, and before that it was `seen` in this hand-over. Each PC that has another list
/// than the owner says so for itself, so one look may find it more than once.
pub(super) fn next(seen: Option<Seen>, look: u32) -> Next {
    match seen {
        None => Next::Turn,
        Some(own) if own.first == look || own.told == look => Next::Turn,
        Some(own) if own.told == 0 => Next::End,
        Some(_) => Next::Nothing,
    }
}

/// What comes next for a zone that is alone, as `next`. The owner has it in his list of this look (`is_his`), or he lacks it.
/// Its end is told twice at most: in the first step something may still have been in it.
pub(super) fn next_of_zone(seen: Option<Seen>, look: u32, is_his: bool) -> Next {
    match seen {
        None if is_his => Next::Turn,
        None => Next::End,
        Some(own) if own.told == look || own.told == 0 && own.first == look => Next::Turn,
        Some(own) if own.told == 0 || own.tries == 1 => Next::End,
        Some(_) => Next::Nothing,
    }
}

/// See `SWITCH`: the owner has such things end. A record that says so is done in any case.
static IS_ON: AtomicBool = AtomicBool::new(false);
/// The owner's: what it saw alone, and where the next one goes.
static SEEN: [Cell<Option<Seen>>; ROOM] = [const { Cell::new(None) }; ROOM];
/// See `SEEN`.
static SEEN_NEXT: AtomicUsize = AtomicUsize::new(0);
/// Ends of zones that were told: the same on every PC. MUST STAY 0.
static ZONES: AtomicU64 = AtomicU64::new(0);
/// Those of them this PC had, which ended here,
static ZONES_HERE: AtomicU64 = AtomicU64::new(0);
/// and those that something was in: each PC's own.
static ZONES_LEFT: AtomicU64 = AtomicU64::new(0);
/// The last one, the same on every PC.
static LAST_ZONE: AtomicU64 = AtomicU64::new(0);
/// Ends that were told: the same on every PC. MUST STAY 0.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// Those of them this PC had, which ended here,
static HERE: AtomicU64 = AtomicU64::new(0);
/// and those it had that stayed, for they are a player's or something else.
static STAYED: AtomicU64 = AtomicU64::new(0);
/// The last one that was told, the same on every PC,
static LAST: AtomicU64 = AtomicU64::new(0);
/// and what it is, from 1 on in `SORTS`, or `TOWER`; 0: not here.
static LAST_SORT: AtomicUsize = AtomicUsize::new(0);
/// See `LAST_SORT`: a laser tower.
const TOWER: usize = SORTS.len() + 1;

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0u8; 4];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) == Some(b"1"), Relaxed);
    SEEN.iter().for_each(|own| own.set(None));
    let zones = [&ZONES, &ZONES_HERE, &ZONES_LEFT, &LAST_ZONE];
    [&ENDED, &HERE, &STAYED, &LAST].into_iter().chain(zones).for_each(|own| own.store(0, Relaxed));
    LAST_SORT.store(0, Relaxed);
}

/// Which of `SORTS` the live `object` is, from 1 on, or `TOWER`; 0: something else.
fn sort_of(object: Address) -> usize {
    let vtable = object.read::<Address>();
    let is_one = |&(rva, _): &(u32, &str)| vtable == Some(image::address(rva));
    if let Some(at) = SORTS.iter().position(is_one) {
        return at + 1;
    }
    if !pilot::is_ship(object) {
        return 0;
    }
    let own = object.offset(component::MACRO).load_plain::<Address>();
    if own.is_null() {
        return 0;
    }
    let data = ship::proposed::function::MACRO_DATA.as_c_fn::<DataFn>()(own);
    let kind = data.offset(ship_macro_data::proposed::KIND).load_plain::<u32>();
    if kind == ship_macro_data::proposed::KIND_DEPLOYABLE { TOWER } else { 0 }
}

/// A ship laid the live `object` out or let it fall.
pub(super) fn is_laid(object: Address) -> bool {
    sort_of(object) != 0
}

/// The live `object` is a crate X4 lets ships pick up, of any kind.
pub(super) fn is_crate(object: Address) -> bool {
    SORTS.get(sort_of(object).wrapping_sub(1)).is_some_and(|own| own.1 == "crate")
}

/// The live `object` is a laser tower.
pub(super) fn is_tower(object: Address) -> bool {
    sort_of(object) == TOWER
}

/// The live `object` may end so: a ship laid it out or let it fall, and it belongs to no player.
fn may_end(object: Address) -> bool {
    sort_of(object) != 0 && !faction_present::is_a_players(Opaque::of_value(object.value()))
}

/// The owner, in the step it compares: one PC alone has the thing with the key `key`, whichever it is, in the look `look` at a
/// sector that was handed over in step `since`. True: the sector has one whole turn more and then another look, also when it had
/// one before. The caller sees to it: without a turn between two looks the second one says nothing.
pub(super) fn takes(key: u64, since: u64, look: u32) -> bool {
    if !IS_ON.load(Relaxed) || leave::here(key).is_some_and(|own| !may_end(own)) {
        return false;
    }
    goes_on(key, since, look, |seen| next(seen, look), [key, 0, TIME_UP.into(), 0, ALONE, 0, 0, 0])
}

/// The same for the zone with the key `key` in `sector`, which the owner has too, or not (`is_his`).
pub(super) fn takes_zone(key: u64, sector: u64, since: u64, look: u32, is_his: bool) -> bool {
    let mut numbers: Numbers = [key, 0, TIME_UP.into(), 0, ZONE_ALONE, 0, 0, 0];
    numbers[SECTOR] = sector;
    goes_on(key, since, look, |seen| next_of_zone(seen, look, is_his), numbers)
}

/// The thing `key` is alone in the look `look` at a sector that was handed over in step `since`: what comes `next`, and it is
/// remembered. Its end is told with these `numbers`. False: nothing helps any longer, or there was no room for the record.
fn goes_on(key: u64, since: u64, look: u32, next: impl Fn(Option<Seen>) -> Next, numbers: Numbers) -> bool {
    let is_it = |own: &Seen| own.key == key && own.since == since;
    let place = SEEN.iter().find(|own| own.get().as_ref().is_some_and(is_it));
    let seen = place.and_then(Cell::get);
    let what = next(seen);
    if what == Next::Nothing || what == Next::End && !records::tell(records::DEATH, &numbers) {
        return false;
    }
    let before = seen.unwrap_or(Seen { key, since, first: look, told: 0, tries: 0 });
    let now = if what == Next::End { Seen { told: look, tries: before.tries + 1, ..before } } else { before };
    place.unwrap_or_else(|| &SEEN[SEEN_NEXT.fetch_add(1, Relaxed) % ROOM]).set(Some(now));
    true
}

/// Every PC in the record's step: the thing with the key `key` ends where it is. X4 hears of it in the next step, when its sector
/// still has its owner: what comes of it has numbers of this PC's own.
pub(super) fn ends(key: u64) {
    count(&ENDED);
    LAST.store(key, Relaxed);
    let own = leave::here(key);
    LAST_SORT.store(own.map_or(0, sort_of), Relaxed);
    let (Some(own), Some(now)) = (own, now()) else { return };
    if !may_end(own) || jumps::aboard(own) != 0 {
        return count(&STAYED);
    }
    takes_away(own, now);
    count(&HERE);
}

/// Every PC in the record's step: the zone with the key `key` ends, if it is in that sector here and nothing is in it.
pub(super) fn zone_ends(key: u64, numbers: &Numbers) {
    count(&ZONES);
    LAST_ZONE.store(key, Relaxed);
    // On the PC that lacks it X4 may still have it for a while, in no sector any longer.
    let is_there = |own: &Address| {
        own.component().and_then(|own| own.is_class(zone::CLASS_ZONE as i32)) == Some(true)
            && own.offset(zone::proposed::IS_TEMPORARY).load_plain::<u8>() != 0
            && local::sector_key(own.value()) == numbers[SECTOR]
    };
    if let Some(own) = leave::here(key).filter(is_there) {
        count(if zones::end_alone(own) { &ZONES_HERE } else { &ZONES_LEFT });
    }
}

/// The live `own`, which some PCs lack, ends here at the time `now`, and nobody is told.
pub(super) fn takes_away(own: Address, now: f64) {
    let as_is = leave::is_as_is();
    leave::as_is(true);
    let kill = component::function::KILL.as_c_fn::<KillFn>();
    guard::finally(|| local::by_some(|| kill(own, TIME_UP, Address::NULL, now)), || leave::as_is(as_is));
}

/// The part of the `PERF_NEWER` row, which has more room.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_lone_zones", ZONES.load(Relaxed));
    row.u64("sown_lone_zones_here", ZONES_HERE.load(Relaxed));
    row.u64("sown_lone_zones_left", ZONES_LEFT.load(Relaxed));
    row.hex_u64("sown_lone_zone", LAST_ZONE.load(Relaxed));
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_lone_on", IS_ON.load(Relaxed).into());
    row.u64("sown_lone_ended", ENDED.load(Relaxed));
    row.u64("sown_lone_here", HERE.load(Relaxed));
    row.u64("sown_lone_stayed", STAYED.load(Relaxed));
    row.hex_u64("sown_lone_last", LAST.load(Relaxed));
    let what = match LAST_SORT.load(Relaxed) {
        0 => "-",
        TOWER => "lasertower",
        own => SORTS.get(own - 1).map_or("-", |own| own.1),
    };
    row.text("sown_lone_what", what);
}

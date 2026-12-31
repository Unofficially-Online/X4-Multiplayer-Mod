//! Where X4's job engine puts a new ship in a sector with an owner. The engine runs on every PC and has dice of its own,
//! but it looks at the world, too: a wingman comes out where its leader is, in the zone the leader is in, no ship where
//! another one is in the way, and a trader in a free dock of a station. In an owned sector that is the owner's world
//! alone. So the new ship was at another place on each PC, and its scripts began there; where one PC found a dock and the
//! next one none, the dice of the job were turned further there, and all its later ships were others; and a zone X4 had
//! made for the leader could be gone on one PC when the ship was due: then that PC made none (READING; MEASURED in
//! m67q-guest: the sum of the ships made in owned sectors, `sown_tv_made_sum`, parted between the steps 1,940 and 2,000).
//! Now X4 gets there what every PC has alike:
//! - the leader is where it was told last (`told`);
//! - its zone is the one of the map next to that place. X4 notes such a zone with every ship of a job when it first asks for
//!   it, the one the ship is in at that moment, and goes by the note from then on. So a note of a zone X4 made for ships
//!   there counts for none, and what the script of an owned sector asks, which one PC runs, notes nothing;
//! - in the way is only what stands still (`safe`), and no station has a free dock: the ship comes out in space.
//!
//! And before all that: for a leader who flies on a highway X4 makes no wingman, and turns no dice (READING, 0xf03e40; no game
//! has shown it). It asks the zone he hangs on, and he comes to the highway and leaves it at another step on each PC. There it
//! is the zone he was told to hang on; one of whom nothing is told is on none.
//!
//! THE SECTOR A SHIP COUNTS FOR is noted in the same way, the first time somebody asks for it (READING, 0x7db790): X4, when it
//! counts the ships of a job, and every script that says `.jobmainsector`, as those of miners, scouts and escorts do. In an
//! owned sector one PC alone runs these. So the ship had the sector of that moment there, and on the others the one it was in
//! when somebody asked whom all PCs run. MEASURED, near07-long, step 17,496: a faction's story asked how many ships of a job
//! one sector still takes, and heard 14 on PC 1 and none on PC 2; so on PC 1 alone it had another ship count for that sector.
//! That such a note was behind it is INFERENCE. Now what one PC asks alone gets its answer, and nothing is noted. The note
//! comes when X4 counts next, on every PC in the same step. `sown_jp_main` (so many) and `sown_jp_main_sum` (made of them)
//! are the same on every PC; `sown_jp_main_alone`, each PC's own, asks that noted nothing, `_last` the ship of the last.
//! Whether all PCs have the same notes says `all_jobs` (`sown_aj_mains`).
//!
//! X4 keeps things in R13 while it asks for a ship's zone (0x7db890). Until 28 Dec 2026 our way back into that function began in
//! the middle of its third instruction, and R13 was lost. X4 that counts a job's ships by zone, sector and cluster (0xf002f0)
//! then found none, and ordered as many again as the job may have in all (MEASURED in near21-save and plain20-load: 16 fighters
//! in 16 zones that take one each, and at the job's turn 15 more in the same zones; in games without owners none). `sown_jp_due`,
//! the same on every PC, says how many ships the jobs ordered at their turns.
//!
//! A sector without an owner is the same on every PC, and nothing changes there.
//! `X4MP_SECTOR_NO_NOTES=1`, a test, the same on every PC: no note of a zone counts in an owned sector. X4 asks for one
//! there seldom: in 12,440 steps of a busy game neither `sown_jp_noted` nor `sown_jp_asked` moved. With it both do.
//! Not covered: a script of all PCs that has a ship made in a dock of an owned sector; and a job whose ships begin in a
//! dock gets none there (`sown_jp_full`): X4 tries again later, on every PC alike.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, zone};
use x4::{Address, Cell, Row, gate, image, lockstep, net, registry};

use super::commands::{Runs, runs};
use super::events::count;
use super::job_notes::{self, NotesFn};
use super::reached::{Place, reached};
use super::share::TransformFn;
use super::trade::sites::{self, Site};
use super::{Decides, all_jobs, decides, hangs, leave, local, moves, safe, share, told};

/// The zone X4 has noted with a ship for its job, or notes now, or the sector: the ship, where that goes. That place.
pub(super) type ZoneFn = extern "C" fn(Address, Address) -> Address;
/// X4 puts a new ship on the list of those that are due: the engine, the job, its leader, its group, the zone, its home,
/// three marks.
pub(super) type DueFn = extern "C" fn(Address, Address, Address, u64, Address, Address, u8, u8, u8);
/// X4 looks for a dock for a new ship: the job's dice, the ship, the zone, whether it has to come out now, dock or none, the
/// station; null: any in the zone. Not 0: it is out.
pub(super) type DocksFn = extern "C" fn(Address, Address, Address, u8, Address) -> u8;
/// Which dock of a station is free for a ship: the station, where the dock goes, the ship, eleven more. That place.
pub(super) type DockFn = extern "C" fn(
    Address,
    Address,
    Address,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> Address;

/// X4 looks whether a job is to have another ship: the job, the ships it may take, the leader (null: none), the job of his,
/// something, two marks.
pub(super) type TryFn = extern "C" fn(Address, Address, Address, Address, usize, u8, u8);
/// Whether an object is of a class: the object, the class. Not 0: it is.
pub(super) type KindFn = extern "C" fn(Address, u32) -> u8;

/// See `KindFn`: where it stands in the table of an object's kind.
pub(super) const KIND: usize = 0x11e8;
/// Objects between a ship and its zone, at most.
const LINKS: usize = 32;
/// What the calls we stand in are for (9.00): see `DueFn`,
pub(super) const DUE: u32 = 0xf0_bdb0;
/// `DocksFn`
pub(super) const DOCKS: u32 = 0xf0_d240;
/// `DockFn`,
pub(super) const DOCK: u32 = 0x41_40a0;
/// and the place of the leader in the zone.
pub(super) const PLACE: u32 = component::function::TRANSFORM_RELATIVE_TO.rva;

/// X4's notes of a ship for its job: its sector,
const SECTOR: usize = 0x10;
/// its zone,
const ZONE: usize = 0x18;
/// and its leader, by whose notes X4 goes then. All three are runtime IDs, 0: none.
const LEADER: usize = 0x20;

/// The switch of a test, see above: only 1 is on.
const NO_NOTES: &CStr = c"X4MP_SECTOR_NO_NOTES";
/// It is on.
static IS_NO_NOTE: AtomicBool = AtomicBool::new(false);
/// The random word's domain of `SUM`, "X4LPLACE".
const DOMAIN: u64 = 0x5834_4c50_4c41_4345;

/// Zones of the map noted with ships in owned sectors: the same on every PC, as all others here.
static NOTED: AtomicU64 = AtomicU64::new(0);
/// New ships whose leader has no notes, and which got a zone of the map.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// New ships that jobs ordered without a leader: the same on every PC.
static ORDERED: AtomicU64 = AtomicU64::new(0);
/// New ships that came to where their leader was told to be,
static LED: AtomicU64 = AtomicU64::new(0);
/// and those that would have looked for a dock.
static DOCKLESS: AtomicU64 = AtomicU64::new(0);
/// Stations that were asked for a dock and gave none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// Zones a script of one PC asked for, so that nothing was noted.
static ALONE: AtomicU64 = AtomicU64::new(0);
/// Neither a place nor a zone of the map: X4 does what it always did, and the PCs may part.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Made of every zone noted or got, with its ship and the step.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Sectors noted with ships when all PCs asked,
static MAINS: AtomicU64 = AtomicU64::new(0);
/// and one number made of them.
static MAINS_SUM: AtomicU64 = AtomicU64::new(0);
/// Asks of one PC for the sector of a ship without one: nothing was noted.
static MAINS_ALONE: AtomicU64 = AtomicU64::new(0);
/// The key of the last such ship.
static MAINS_LAST: AtomicU64 = AtomicU64::new(0);
/// The leader for whose job X4 looks now; null: none.
static LEADER_NOW: Cell<Address> = Cell::new(Address::NULL);
/// Leaders in owned sectors X4 asked about,
static WAYS: AtomicU64 = AtomicU64::new(0);
/// made of all of them with the answer: both the same on every PC.
static WAYS_SUM: AtomicU64 = AtomicU64::new(0);
/// Answers that are not what X4 would have got here.
static WAYS_ELSE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let counters =
        [&ORDERED, &SUM, &WAYS, &WAYS_SUM, &WAYS_ELSE, &MAINS, &MAINS_SUM, &MAINS_ALONE, &MAINS_LAST];
    counters.into_iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 2];
    let length = net::environment_variable(NO_NOTES, &mut text) as usize;
    IS_NO_NOTE.store(text.get(..length) == Some(b"1"), Relaxed);
}

/// The sector the live object `object` is in, by its key, when that has an owner.
fn owned(object: Address) -> Option<u64> {
    let is_simulation = !object.is_null() && safe::is_ours();
    is_simulation
        .then(|| local::sector_key(object.value()))
        .filter(|&sector| decides(sector) != Decides::Everyone)
}

/// The runtime ID of `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// X4's notes of `ship` for its job; None: it has no job.
fn notes_of(ship: Address) -> Option<Address> {
    let notes = image::address(job_notes::NOTES).as_c_fn::<NotesFn>().expect("sector_owner: a ship's notes");
    Some(notes(ship)).filter(|notes| !notes.is_null())
}

/// The live object noted at `at` of `notes`.
fn noted(notes: Address, at: usize) -> Option<Address> {
    registry::find(notes.offset(at).load_plain::<u64>()).map(Address::of)
}

/// The zone noted in `notes`, when every PC has it: X4 made none of those of the map, and the others are alike only in a
/// sector without an owner.
fn noted_zone(notes: Address) -> Option<Address> {
    let is_made = |own: Address| own.offset(zone::proposed::IS_TEMPORARY).load_plain::<u8>() != 0;
    let counts = |own: Address| !is_made(own) && !IS_NO_NOTE.load(Relaxed) || owned(own).is_none();
    noted(notes, ZONE).filter(|&own| counts(own))
}

/// The zone of the map next to where `ship` is for every PC, in its sector `sector`, and that sector.
fn zone_for(ship: Address, sector: u64) -> Option<[Address; 2]> {
    let found = leave::here(sector).and_then(|space| {
        let place = told::for_every_pc(|| share::place_in(ship, space))?;
        Some([moves::of_the_map(space, place)?, space])
    });
    NONE.fetch_add(u64::from(found.is_none()), Relaxed);
    found
}

/// Every PC notes `zone` for `ship`, or gets it for a ship that is due: one more in `counter`.
fn sum(ship: Address, zone: Address, counter: &AtomicU64) {
    count(counter);
    let keys = [ship, zone].map(|own| leave::key_of(runtime_of(own)).unwrap_or(0));
    SUM.fetch_add(lockstep::seed(DOMAIN, gate::tick(), keys[0], keys[1], 0, 0), Relaxed);
}

/// X4 is about to note the zone a ship is in: its notes name neither a zone nor a leader (`names_one`), and the sector they
/// name (`main`) is none, or the one it is in (`own`).
pub(super) fn takes_its_own(names_one: bool, main: Option<u64>, own: u64) -> bool {
    !names_one && main.is_none_or(|main| main == own)
}

/// X4 asks for the zone of `ship`, and notes one when there is none.
pub(super) extern "C" fn on_zone(ship: Address, to: Address) -> Address {
    let ask = || sites::original::<ZoneFn>(Site::JobZone)(ship, to);
    let Some(notes) = safe::is_ours().then(|| notes_of(ship)).flatten() else {
        return ask();
    };
    if noted_zone(notes).is_some() {
        return ask();
    }
    let is_alone = runs() != Runs::Everyone;
    let places = [ZONE, SECTOR].map(|at| notes.offset(at));
    let before = places.map(|at| at.load_plain::<u64>());
    places[0].store_plain::<u64>(0);
    let sector = owned(ship).filter(|&sector| {
        let main = noted(notes, SECTOR).map(runtime_of);
        takes_its_own(noted(notes, LEADER).is_some(), main, leave::runtime_of(sector))
    });
    if let Some(own) = sector.and_then(|sector| zone_for(ship, sector)) {
        for (at, own) in places.into_iter().zip(own) {
            at.store_plain::<u64>(runtime_of(own));
        }
        if !is_alone {
            sum(ship, own[0], &NOTED);
        }
    }
    let answer = ask();
    if is_alone {
        count(&ALONE);
        for (at, before) in places.into_iter().zip(before) {
            at.store_plain::<u64>(before);
        }
    }
    answer
}

/// X4 or a script asks for the sector `ship` counts for, and X4 notes the one it is in when there is none. With that it forgets
/// a noted zone that lies elsewhere.
pub(super) extern "C" fn on_sector(ship: Address, to: Address) -> Address {
    let ask = || sites::original::<ZoneFn>(Site::JobSector)(ship, to);
    let notes = safe::is_ours().then(|| notes_of(ship)).flatten();
    if notes.is_some() {
        reached(Place::Job);
    }
    let Some(notes) = notes.filter(|&notes| noted(notes, SECTOR).is_none()) else {
        return ask();
    };
    let places = [SECTOR, ZONE].map(|at| notes.offset(at));
    let before = places.map(|at| at.load_plain::<u64>());
    let answer = ask();
    let key = leave::key_by_all(runtime_of(ship)).unwrap_or(0);
    if runs() != Runs::Everyone {
        count(&MAINS_ALONE);
        MAINS_LAST.store(key, Relaxed);
        for (at, before) in places.into_iter().zip(before) {
            at.store_plain::<u64>(before);
        }
    } else if let Some(sector) = noted(notes, SECTOR) {
        count(&MAINS);
        let sector = leave::key_by_all(runtime_of(sector)).unwrap_or(0);
        MAINS_SUM.fetch_add(lockstep::seed(DOMAIN, gate::tick(), key, sector, 1, 0), Relaxed);
    }
    answer
}

/// The key of the ship with the runtime ID `runtime`, and that of the sector it counts for, 0: none is noted. None: there is no
/// such ship, or it has no job.
pub(super) fn sector_noted(runtime: u64) -> Option<[u64; 2]> {
    let notes = registry::find(runtime).and_then(|ship| notes_of(Address::of(ship)))?;
    let sector = noted(notes, SECTOR).map_or(0, runtime_of);
    Some([runtime, sector].map(|own| leave::key_by_all(own).unwrap_or(0)))
}

/// A new ship of `job` is due in `zone`. For a leader without notes that is the zone the leader is in.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn on_due(
    engine: Address,
    job: Address,
    leader: Address,
    group: u64,
    zone: Address,
    home: Address,
    a: u8,
    b: u8,
    c: u8,
) {
    ORDERED.fetch_add(u64::from(leader.is_null()), Relaxed);
    let has_note = || notes_of(leader).and_then(noted_zone).is_some();
    let sector = owned(leader).filter(|_| !has_note());
    let own = sector.and_then(|sector| zone_for(leader, sector)).map(|[own, _]| own);
    if let Some(own) = own {
        sum(leader, own, &ASKED);
    }
    let zone = own.unwrap_or(zone);
    let due = image::address(DUE).as_c_fn::<DueFn>().expect("sector_owner: a ship that is due");
    due(engine, job, leader, group, zone, home, a, b, c);
}

/// X4 looks whether `job` is to have another ship, for `leader`. It asks for the jobs of the wingmen of each ship it finds, so
/// one look is within another.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn on_try(
    job: Address,
    ships: Address,
    leader: Address,
    of: Address,
    a: usize,
    b: u8,
    c: u8,
) {
    let before = LEADER_NOW.get();
    LEADER_NOW.set(leader);
    sites::original::<TryFn>(Site::JobTry)(job, ships, leader, of, a, b, c);
    LEADER_NOW.set(before);
}

/// The first thing on the way up from `own`, itself too, that `is_zone`.
pub(super) fn zone_over<T: Copy>(
    own: Option<T>,
    up: impl Fn(T) -> Option<T>,
    is_zone: impl Fn(T) -> bool,
) -> Option<T> {
    core::iter::successors(own, |&own| up(own)).take(LINKS).find(|&own| is_zone(own))
}

/// Is `zone`, which the leader hangs on here, of the class `class`, a highway?
pub(super) extern "C" fn on_way(zone: Address, class: u32) -> u8 {
    let is = |own: Address, class: u32| {
        let table = own.load_plain::<Address>();
        let ask = table.offset(KIND).load_plain::<Address>().as_c_fn::<KindFn>();
        ask.expect("sector_owner: a function of the object's kind")(own, class)
    };
    let here = is(zone, class);
    let leader = LEADER_NOW.get();
    let Some(sector) = owned(leader) else {
        return here;
    };
    let some = |own: Address| Some(own).filter(|own| !own.is_null());
    let told = |own| told::hung_on(own, sector).unwrap_or(Address::NULL);
    let up = hangs::climb(leader, true, told, hangs::ship_over);
    let own = zone_over(some(up), |own| some(hangs::parent_of(own)), |own| is(own, zone::CLASS_ZONE) != 0);
    let there = own.map_or(0, |own| is(own, class));
    count(&WAYS);
    WAYS_ELSE.fetch_add(u64::from((there != 0) != (here != 0)), Relaxed);
    let key = leave::key_by_all(runtime_of(leader)).unwrap_or(0);
    let sum = lockstep::seed(DOMAIN, gate::tick(), key, u64::from(there != 0), 0, 0);
    WAYS_SUM.fetch_add(sum, Relaxed);
    there
}

/// A new ship comes to where `leader` is.
pub(super) extern "C" fn on_leader(leader: Address, to: *mut f32, time: f64, zone: Address, whole: u8) {
    let place =
        || component::function::TRANSFORM_RELATIVE_TO.as_c_fn::<TransformFn>()(leader, to, time, zone, whole);
    if owned(leader).is_none() {
        return place();
    }
    count(&LED);
    told::for_every_pc(place);
}

/// What X4 is asked when a new ship looks for a dock in an owned sector: whether it has to come out now. None: nothing, for it
/// can come to its leader, who is at a station.
pub(super) fn without_dock(is_at_leaders: bool) -> Option<u8> {
    if is_at_leaders { None } else { Some(1) }
}

/// A new ship looks for a dock in `zone`.
pub(super) extern "C" fn on_docks(
    dice: Address,
    ship: Address,
    zone: Address,
    now: u8,
    station: Address,
) -> u8 {
    let mut now = Some(now);
    if owned(zone).is_some() {
        count(&DOCKLESS);
        now = without_dock(!station.is_null());
    }
    let look = image::address(DOCKS).as_c_fn::<DocksFn>().expect("sector_owner: a new ship's dock");
    now.map_or(0, |now| look(dice, ship, zone, now, station))
}

/// It asks `station` for one.
#[allow(clippy::too_many_arguments)]
pub(super) extern "C" fn on_dock(
    station: Address,
    to: Address,
    ship: Address,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
    k: usize,
) -> Address {
    if owned(station).is_some() {
        count(&FULL);
        to.store_plain::<Address>(Address::NULL);
        return to;
    }
    let ask = image::address(DOCK).as_c_fn::<DockFn>().expect("sector_owner: a station's free dock");
    ask(station, to, ship, a, b, c, d, e, f, g, h, i, j, k)
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_jp_noted", NOTED.load(Relaxed));
    row.u64("sown_jp_asked", ASKED.load(Relaxed));
    row.u64("sown_jp_led", LED.load(Relaxed));
    row.u64("sown_jp_dockless", DOCKLESS.load(Relaxed));
    row.u64("sown_jp_full", FULL.load(Relaxed));
    row.u64("sown_jp_alone", ALONE.load(Relaxed));
    row.u64("sown_jp_none", NONE.load(Relaxed));
    row.hex_u64("sown_jp_sum", SUM.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_jp_due", ORDERED.load(Relaxed));
}

/// The highways, for the `PERF_UNLIKE` row. The first two are the same on every PC.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_jp_ways", WAYS.load(Relaxed));
    row.hex_u64("sown_jp_ways_sum", WAYS_SUM.load(Relaxed));
    row.u64("sown_jp_ways_else", WAYS_ELSE.load(Relaxed));
    row.u64("sown_jp_main", MAINS.load(Relaxed));
    row.hex_u64("sown_jp_main_sum", MAINS_SUM.load(Relaxed));
    row.u64("sown_jp_main_alone", MAINS_ALONE.load(Relaxed));
    row.hex64("sown_jp_main_last", MAINS_LAST.load(Relaxed));
    all_jobs::newer_fields(row);
}

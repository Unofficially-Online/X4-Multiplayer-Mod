//! What a ship's radar knows of a sector one PC worked out for all. X4 looks around for a ship every 0.5 to 1.5 s and keeps
//! whom it saw. One who comes or goes since the last look is an event for its pilot: a patrol then chooses whom to attack.
//! Every PC's radar looks into every sector, but in an owned one the ships are at their right places on the owner's PC
//! only, so elsewhere a ship knew others. No turn tells that. After a hand-over the owner's ship had seen a contact long
//! ago that was new to it on the other PCs, or the other way round: one pilot heard of it on one PC alone and drew the
//! first number the other did not. MEASURED in both meetings of 0469: the same ship, 31 and 40 steps after the hand-over.
//! So in the step a sector is handed over, and when a ship crosses its border, the radars begin anew on every PC: they know
//! nobody, and look around for the first time half a second later. X4 tells each pilot of that look, as of a new ship's.
//! Those of a sector that is handed over know whom the owner's knew when he told its people (`knew`): in a battle X4 told
//! 700 pilots of 400,000 contacts anew otherwise, in one step.
//! A nebula weakens a radar by where the ship is, and that is worked out every few seconds: it begins anew as well.
//! What the autopilots keep of what is around their ships goes in the same step (`anew`).
//! And nobody hears of a look from before. X4 tells it in the step after the look, to the pilot who has just begun anew, and
//! each PC's radar of such a ship looked at a time of its own. MEASURED in less14-green-0507: the fighter 53b2a crossed at
//! 4,149, and its attack script heard `event_gravidar_has_scanned` at 4,150 on PC 1 alone: one run more of its scripts from
//! there on. Such a script chooses its target by that event, and may turn to boarding pods near.
//! WHERE SUCH A LOOK WAITS. X4's thread for the radars keeps the events of what it has seen in a list of its own, and only the next
//! frame brings them to the ships (READING, 0x10acd70, 0x10b12c0). What waited at the ship was forgotten here from the beginning,
//! and there was never one: 4,861 radars began anew in near24-save and `sown_ra_unheard` is 0 on both PCs (MEASURED). In
//! that game and in gate23-bf eight attack scripts heard one look more on one PC, one step behind their crossing. So it is taken
//! out of that list, too (`untold`). `sown_ra_unheard` is above 0 with that; `sown_ra_busy`, times the thread was at work and the
//! list stayed as it was, must be 0.
//! AND A LOOK THAT NEVER WAS IS OF A TIME OF ITS OWN (`never`). X4 makes the list of what a ship gives way to anew out of its
//! radar's contacts, and only if the radar's last look is of another time than the list (READING, 0xeaf660). It gives a new
//! autopilot a list without anything in it, of the time -1 (READING, 0xec40c0), and -1 was what a radar that begins anew had
//! here. So an autopilot the owner had long flown with gave way to all the radar was told of (`knew`), in the first step of the
//! opened sector; one that was new on another PC gave way to nothing until the first look, half a second later. MEASURED
//! in walk50f-meet, its second world: c039b opened in 1,117, c2e74 saw ten things on PC 1 and none on PC 2 in 1,121 and set off in
//! another direction on each, as the only one of 76 ships near. Its game was red there, and three lists were made on PC 1 alone.
//! `sown_ra_never` counts such lists, of ships whose radars were told of something: each PC's own, and where it is above 0 on
//! one PC alone, the two would have parted before.
//! Not covered: what a script has read from a radar before is in its notes, which are told with the pilots.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::std::proposed::function::FREE;
use x4::data::{
    active_gravidar_unit as active, gravidar, gravidar_has_scanned_event, gravidar_unit, sector,
    std_list_node,
};
use x4::sync::X4Lock;
use x4::{Address, Cell, Row, gate, image, lockstep, os, registry};

use super::ahead::now;
use super::events::count;
use super::travel::MET;
use super::{craft, hushed, knew, leave, pieces, published, wings};
use crate::session::join::join_world::avoidance_refresh;

/// X4's lookup: all radars, the object's runtime ID; NULL: it has none. The radars' own copies (gravidar_shadow) have
/// looked at its code before they changed its entry, and no session starts without them.
type FindFn = extern "C" fn(Address, u64) -> Address;
/// An event's destructor, slot 0; 1: with its memory.
type DestroyFn = extern "C" fn(Address, u32) -> Address;
/// X4 gives the memory of anything back.
type FreeFn = extern "C" fn(Address);

/// Its entry (9.00) with the SHA-256 of its first 16 bytes.
pub(super) const CALLED: [(u32, &CStr); 1] =
    [(FREE.rva, c"536a553359834d1855190f21b6c2180ba29a3709e95303a8471bbee4f9ef2d67")];

/// X4's number of the event that tells a radar's ship or station of a look: somebody came or went, or ten seconds are over.
const LOOKED: i32 = 0xd8;
/// In an entry of the list of what X4's thread for the radars has to say (0x998430): what it is,
pub(super) const KIND: usize = 0x10;
/// whose event it is, by runtime ID,
pub(super) const WHOSE: usize = 0x18;
/// and the event.
pub(super) const EVENT: usize = 0x20;
/// The entry raises an event.
pub(super) const RAISES: u32 = 3;
/// In the place of a time: never yet. X4's own word for it, which a new autopilot's list has, too.
const NEVER: f64 = -1.0;
/// A radar looks around for the first time after so many seconds: by then every PC's thread for it sees where the ships are.
const FIRST: f64 = 0.5;
/// How strong a radar is without a nebula.
const WHOLE: f32 = 1.0;

/// Radars that began anew,
static ANEW: AtomicU64 = AtomicU64::new(0);
/// and one number made of them all, in no order: both the same on every PC, or an object has none here.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Contacts they knew before: others on each PC, which is why they begin anew.
static KNEW: AtomicU64 = AtomicU64::new(0);
/// Ships whose objects could not be read when they crossed. More than 0: their radars know what they knew.
static UNREAD: AtomicU64 = AtomicU64::new(0);
/// Looks from before that nobody heard of: each PC's own number.
static UNHEARD: AtomicU64 = AtomicU64::new(0);
/// Times X4's thread was at work, so that its list could not be looked through. Must be 0.
static BUSY: AtomicU64 = AtomicU64::new(0);

/// Lists of what a ship gives way to that were of X4's `NEVER` when their radars began anew and were told whom they know.
static WERE_NEVER: AtomicU64 = AtomicU64::new(0);

/// The time of the last look of a radar that begins anew in step `tick` and has not looked since. No list is of it before: not a
/// new autopilot's, nor one that was made since the radar began anew in another step.
pub(super) const fn never(tick: u64) -> f64 {
    2.0 * NEVER - tick as f64
}

/// Another session begins.
pub(super) fn forget() {
    [&ANEW, &SUM, &KNEW, &UNREAD, &UNHEARD, &BUSY, &WERE_NEVER]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// The list of runtime IDs at `list` is empty from now on, with its memory. How many it had.
fn empty(list: Address) -> u64 {
    let [from, to] = list.load_plain::<[usize; 2]>();
    list.store_plain::<[usize; 2]>([from; 2]);
    (to.wrapping_sub(from) / size_of::<u64>()) as u64
}

/// The radar `unit` that looks around by itself knows nobody from step `tick` on and does so for the first time at `first`. How
/// many it knew.
pub(super) fn begins(unit: Address, tick: u64, first: f64) -> u64 {
    // Whom it sees and who came with its last look; then the same for things that are no ships, if it looks for them.
    let lists = [active::CONTACTS, active::ADDED_CONTACTS].map(|at| unit.offset(at));
    let more = [active::SECOND_CONTACTS, active::ADDED_SECONDARY_CONTACTS]
        .map(|at| unit.offset(at).read::<Address>());
    more.into_iter().flatten().filter(|list| !list.is_null()).for_each(|list| {
        empty(list);
    });
    unit.offset(active::LAST_SCAN_TIME).store_plain::<[f64; 3]>([never(tick), first, NEVER]);
    let [sees, _] = lists.map(empty);
    sees
}

/// `unit` looks around by itself.
fn looks(unit: Address) -> bool {
    unit.read::<Address>() == Some(image::address(active::global::VTABLE.rva))
}

/// Whom the radar `unit` sees, by runtime ID.
pub(super) fn sees(unit: Address, found: impl FnMut(u64)) {
    each_in(unit.offset(active::CONTACTS), found);
}

/// Each runtime ID in the list at `list`.
fn each_in(list: Address, found: impl FnMut(u64)) {
    let [from, to] = list.load_plain::<[usize; 2]>();
    let all = (from..to).step_by(size_of::<u64>());
    all.map(|at| Address::new(at).load_plain::<u64>()).for_each(found);
}

/// Between two steps, when no radar looks: each who looks around among `objects`, with each it sees, both by runtime ID.
pub(super) fn each_sight(objects: &[u64], mut found: impl FnMut(u64, u64)) {
    let all = image::load_global(&gravidar::global::INSTANCE);
    if all.is_null() {
        return;
    }
    let find = gravidar::function::FIND_UNIT.as_c_fn::<FindFn>();
    for &runtime in objects {
        let unit = find(all, runtime);
        if !unit.is_null() && looks(unit) {
            X4Lock::at(unit.offset(gravidar_unit::LOCK)).plain(|| sees(unit, |other| found(runtime, other)));
        }
    }
}

/// In a step, when radars may look: whom the one of the object `runtime` sees, by runtime ID.
pub(super) fn sees_now(runtime: u64, mut found: impl FnMut(u64)) {
    let all = image::load_global(&gravidar::global::INSTANCE);
    if all.is_null() {
        return;
    }
    let place = (runtime & 0xff) as usize * gravidar::proposed::BUCKET_LOCK_STRIDE as usize;
    X4Lock::at(all.offset(gravidar::BUCKET_LOCKS + place))
        .plain(|| each_sight(&[runtime], |_, other| found(other)));
}

/// What X4's thread for the radars has seen and not told yet: nobody ever hears of the looks of `objects`. How many.
fn untold(all: Address, objects: &[Cell<u64>]) -> u64 {
    let look = image::address(gravidar_has_scanned_event::global::VTABLE.rva);
    let is_one = |whose: u64, event: Address| {
        event.read::<Address>() == Some(look) && objects.iter().any(|own| own.get() == whose)
    };
    // Under the same lock and on the same condition a join reads that list (session/join/join_world/radar_units.h).
    let gone = X4Lock::at(all.offset(gravidar::READY_LOCK)).plain(|| {
        let is_idle = all.offset(gravidar::IDLE).read::<u8>() == Some(1);
        is_idle.then(|| take_out(all.offset(gravidar::COMMAND_LIST), is_one, frees))
    });
    gone.unwrap_or_else(|| {
        count(&BUSY);
        0
    })
}

/// An entry that is in no list any longer goes with its event, as X4 does it with one nobody is there for (0x99abe0).
fn frees(entry: Address, event: Address) {
    let destroy = event.read::<Address>().and_then(|table| table.read::<Address>());
    if let Some(destroy) = destroy.and_then(Address::as_c_fn::<DestroyFn>) {
        destroy(event, 1);
    }
    FREE.as_c_fn::<FreeFn>()(entry);
}

/// Every entry of X4's `list` that raises an event `is_one` says yes to (whose it is, the event) leaves it, and `frees` gets it with
/// that event. How many.
pub(super) fn take_out(
    list: Address,
    is_one: impl Fn(u64, Address) -> bool,
    mut frees: impl FnMut(Address, Address),
) -> u64 {
    let end = list.load_plain::<Address>();
    if end.is_null() {
        return 0;
    }
    let size = list.offset(size_of::<usize>());
    let (mut entry, mut gone) = (end.load_plain::<Address>(), 0);
    for _ in 0..size.load_plain::<u64>() {
        if entry == end {
            break;
        }
        let next = entry.load_plain::<Address>();
        let event = entry.offset(EVENT).load_plain::<Address>();
        let raises = entry.offset(KIND).load_plain::<u32>() == RAISES && !event.is_null();
        if raises && is_one(entry.offset(WHOSE).load_plain::<u64>(), event) {
            let before = entry.offset(std_list_node::PREV).load_plain::<Address>();
            before.store_plain::<Address>(next);
            next.offset(std_list_node::PREV).store_plain::<Address>(before);
            frees(entry, event);
            gone += 1;
        }
        entry = next;
    }
    size.store_plain::<u64>(size.load_plain::<u64>() - gone);
    gone
}

/// Whom the radar of the object `runtime` saw with its last look and not with the one before, by runtime ID. False: it has not
/// looked since it began anew; None: the object has none that looks.
pub(super) fn news(runtime: u64, found: impl FnMut(u64)) -> Option<bool> {
    let all = Some(image::load_global(&gravidar::global::INSTANCE)).filter(|all| !all.is_null())?;
    let unit = gravidar::function::FIND_UNIT.as_c_fn::<FindFn>()(all, runtime);
    if unit.is_null() || !looks(unit) {
        return None;
    }
    Some(X4Lock::at(unit.offset(gravidar_unit::LOCK)).plain(|| came(unit, found)))
}

/// `work` gets X4's list of whom the radar of the object `runtime` saw with its last look and not with the one before, one of `all`.
/// None: the object has none that looks.
pub(super) fn with_news<R>(all: Address, runtime: u64, work: impl FnOnce(Address) -> R) -> Option<R> {
    let unit = gravidar::function::FIND_UNIT.as_c_fn::<FindFn>()(all, runtime);
    if unit.is_null() || !looks(unit) {
        return None;
    }
    Some(X4Lock::at(unit.offset(gravidar_unit::LOCK)).plain(|| work(unit.offset(active::ADDED_CONTACTS))))
}

/// See `news`: of the radar `unit`.
pub(super) fn came(unit: Address, found: impl FnMut(u64)) -> bool {
    let has_looked = unit.offset(active::LAST_SCAN_TIME).load_plain::<f64>() > NEVER;
    if has_looked {
        each_in(unit.offset(active::ADDED_CONTACTS), found);
    }
    has_looked
}

/// The radars of `objects` begin anew, and what their autopilots keep. In a sector that is handed over, the one at `place` in
/// the plan, they know whom the owner's knew.
fn anew(objects: &[Cell<u64>], place: Option<usize>) {
    super::anew::of(objects);
    let all = image::load_global(&gravidar::global::INSTANCE);
    let Some(now) = now().filter(|_| !all.is_null()) else { return };
    let find = gravidar::function::FIND_UNIT.as_c_fn::<FindFn>();
    UNHEARD.fetch_add(untold(all, objects), Relaxed);
    for runtime in objects.iter().map(Cell::get) {
        let unit = find(all, runtime);
        if unit.is_null() {
            continue;
        }
        let looks = looks(unit);
        let known = place.filter(|_| looks).and_then(|place| knew::of(place, runtime));
        if known.is_some()
            && wings::agent_of(runtime).and_then(avoidance_refresh::looked_of) == Some(NEVER.to_bits())
        {
            count(&WERE_NEVER);
        }
        X4Lock::at(unit.offset(gravidar_unit::LOCK)).plain(|| {
            unit.offset(gravidar_unit::RADAR_FACTOR).store_plain::<f32>(WHOLE);
            if looks {
                KNEW.fetch_add(begins(unit, gate::tick(), now + FIRST), Relaxed);
                if let Some(known) = known {
                    knew::put(unit.offset(active::CONTACTS), known);
                }
            }
        });
        if let Some(own) = registry::find(runtime).map(Address::of).filter(|_| looks) {
            UNHEARD.fetch_add(hushed::all_of(own, &[LOOKED]), Relaxed);
        }
        // What only this PC has is in no number that all of them have, and a ship of the traffic ends in this step.
        let is_all = || registry::find(runtime).map(Address::of).is_some_and(|own| !craft::ends_here(own));
        if let Some(key) = leave::key_of(runtime).filter(|_| looks && is_all()) {
            count(&ANEW);
            SUM.fetch_add(lockstep::mix(key), Relaxed);
        }
    }
}

/// Every PC, in the step the sector `here`, at `place` in the plan, with the `objects` is nobody's again.
pub(super) fn handed(place: usize, here: Address, objects: &[Cell<u64>]) {
    if here.offset(sector::HAS_GRAVIDAR_FIELD).read::<u8>().is_some_and(|has| has != 0) {
        here.offset(sector::RADAR_FACTOR_DUE).store_plain::<f64>(0.0); // as after a load: with its next move
    }
    let from = os::performance_counter();
    knew::renew(place);
    anew(objects, Some(place));
    knew::took(from);
}

/// Every PC, in the step `ship` crosses the border of a sector with an owner: its radar, and those of all in its docks.
pub(super) fn crosses(ship: Address) {
    match pieces::under(ship, &MET) {
        Some(count) => {
            anew(&MET[..count], None);
            published::crosses(ship, &MET[..count]);
        }
        None => count(&UNREAD),
    }
}

/// The part of the `PERF_MORE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ra_anew", ANEW.load(Relaxed));
    row.hex_u64("sown_ra_sum", SUM.load(Relaxed));
    row.u64("sown_ra_knew", KNEW.load(Relaxed));
    row.u64("sown_ra_unread", UNREAD.load(Relaxed));
}

/// The part of the `PERF_NEWER` row.
pub(super) fn newer_fields(row: &mut Row<'_>) {
    row.u64("sown_ra_unheard", UNHEARD.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_ra_busy", BUSY.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_ra_never", WERE_NEVER.load(Relaxed));
}

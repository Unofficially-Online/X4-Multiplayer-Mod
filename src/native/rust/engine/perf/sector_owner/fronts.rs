//! WHAT STEERS A SHIP IS IN FRONT WHEN ITS STATE GOES IN. In a highway's scene X4 has a controller of that scene before the one
//! that steers a ship. One that stayed on one PC, with the ship out of the scene, shuts the ship off there: nothing its owner
//! tells of its way and flight is taken in. The work is done in session/own_snap/fronts_of.h, which has the measurements;
//! here is how often it was needed, and what was in front where that did not help.
//! All are each PC's own numbers. `sown_hf_off`: such controllers that went; above 0 says that this was needed.
//! `sown_hf_off_last`: the step, the ship, how many, and 1 when it crossed or was told by itself. `sown_hf_not`: X4 was asked for
//! what steers a ship and what is in front does not steer all the same. THE GOAL IS 0. `sown_hf_not_last`: the step, the ship,
//! X4's class of what is in front and of what that holds, and why (`OWN_SNAP_FRONT_UNMADE` and the one behind it).
//! `sown_hf_ended`: the same of a ship that has ended here. NO FAULT: its owner told the way while it lived, and its end was there
//! before the turn (READING, `leave`). MEASURED in first92-0592: a2f4d in 818, a wreck that slows down, on PC 2; as many deaths on both.
//!
//! ONE THAT EVERY PC HAS IN FRONT (row 614). It shuts the ship off at its owner, too: what is read there is the controller in
//! front, which steers nothing, and the records look behind it only where the ship hangs in a scene (scene_of.h). So the owner
//! tells no way, no flight and no speed of that ship, in no turn and at no crossing, nobody takes the controller off, and no
//! look compares it: the sector opens as equal, with a way of its own on the owner's PC. MEASURED (a round that parted at 7,511):
//! one small ship of 674 had it in front on all three PCs that were read, and both controllers in the save the round was loaded
//! from, where it lay in a zone; one PC had worked its sector out from 664 to 6,451, and there alone it was on another way in
//! 7,414. That it was this is INFERENCE. NOT KNOWN is how it came to have it. X4 takes one off as a ship leaves a scene, one
//! alone (READING, 0x5f04a0): a ship that is loaded with one and is given another keeps the first.
//! So every PC takes them off in the same step, by the same function: of each ship of a sector that gets an owner (`taken`), of
//! a ship that crosses (`enters`), and of each ship of a sector that opens or is handed over (`opens`). Of a ship in a scene the
//! first one stays, for it is that scene's, and of a player's ship all stay.
//! AND OF EVERY SHIP IN THE WORLD IN THE PLAN'S FIRST STEP (`begins`), for such a one goes through every save and load: MEASURED, the
//! world of that round had one ship more with it half an hour later. So the next save has none. A PC that joins later does not do
//! it by itself: what a ship of everybody's has in front is the same on all PCs, and stays so until all take it off.
//! In `PERF_NOW`: `sown_hf_free`, controllers that went at any of these but an opening, and `sown_hf_free_sum`, one number of
//! whose and when: the same on every PC, or one PC alone had one. `sown_hf_free_last`: the step, the ship, how many, and 0 when
//! its sector got an owner, 1 when it crossed, 3 when the plan began. `sown_hf_late`: those at an opening, each PC's own. THE
//! GOAL IS 0: one of them came while the sector had an owner, and what its ship did was told to nobody since. `sown_hf_unread`
//! must be 0, or `begins` did not see all ships. `X4MP_FREE_FRONTS=0`, the same on every PC, for the red game: they stay, and the
//! numbers say how many would have gone.
//!
//! WHERE SUCH A SHIP IS. The step check asks the controller in front, which says nothing of a place: a ship in the tunnel of a
//! highway somebody flies through is in its sum by its zone alone (diagnostics/motion_digest.h). What the one behind says is in
//! `sown_hf_seen_sum`, of all such ships the check has read (`sown_hf_seen`): both the same on every PC, or such a ship is at
//! another place on one of them, long before the check can say so. Nothing stops by it. `sown_hf_bare`: those of them that hung
//! in no tunnel. MUST STAY AS IT IS from the plan's first step on.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::{component, highway_scene, highway_ship_controller, navigation_agent, positional};
use x4::facts::Global;
use x4::{Address, Cell, Row, gate, image, lockstep, registry};

use super::lasts::Lasts;
use super::{leave, pilot, turns, wings};
use crate::perf::pipe_path;
use crate::perf::v3_register::wake;

/// What C gives (session/own_snap/fronts_of.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// Those before what steers the ship at this address that belong to no scene it hangs in go; how many did.
    go: extern "C" fn(usize) -> u32,
}

/// See `Doors`; None: none goes.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// Off: they stay.
const SWITCH: &CStr = c"X4MP_FREE_FRONTS";
/// See `SWITCH`.
static STAY: AtomicBool = AtomicBool::new(false);
/// Those that went of ships of a sector that got an owner, or of ships that crossed: the same on every PC;
static FREE: AtomicU64 = AtomicU64::new(0);
/// and whose, and when.
static FREE_SUM: AtomicU64 = AtomicU64::new(0);
/// The last of them.
static LAST_FREE: Lasts<4, 3> = Lasts::new();
/// Those that went at an opening, on this PC.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Walks over the world's ships that did not come to an end.
static UNREAD: AtomicU64 = AtomicU64::new(0);

/// Ships with one in front that the step check has read,
static SEEN: AtomicU64 = AtomicU64::new(0);
/// what the one behind said of them,
static SEEN_SUM: AtomicU64 = AtomicU64::new(0);
/// and those of them that hung in no scene.
static BARE: AtomicU64 = AtomicU64::new(0);

/// When one goes that every PC has.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum When {
    /// Its sector gets an owner.
    Taken = 0,
    /// Its ship crosses.
    Crosses = 1,
    /// Its sector opens, or is handed over.
    Opens = 2,
    /// The plan begins.
    Begins = 3,
}

/// Controllers of a scene that went from before what steers a ship.
static OFF: AtomicU64 = AtomicU64::new(0);
/// The last ships that had one.
static LAST_OFF: Lasts<4, 3> = Lasts::new();
/// Ships that nothing in front steers, behind X4's call for it.
static NOT: AtomicU64 = AtomicU64::new(0);
/// Of those that have ended here, as many.
static ENDED: AtomicU64 = AtomicU64::new(0);
/// `OWN_SNAP_FRONT_ENDED`.
const HAS_ENDED: u32 = 2;
/// The last of those that live.
static LAST_NOT: Lasts<5, 3> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    OFF.store(0, Relaxed);
    NOT.store(0, Relaxed);
    ENDED.store(0, Relaxed);
    LAST_OFF.clear();
    LAST_NOT.clear();
    [&FREE, &FREE_SUM, &LATE, &UNREAD, &SEEN, &SEEN_SUM, &BARE]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    LAST_FREE.clear();
    STAY.store(turns::number(SWITCH) == Some(0), Relaxed);
}

/// After `step`, on every PC from the plan's first step on. A PC that joins has its own first step behind that one.
pub(super) fn begins(step: u64) {
    let manager = wings::manager();
    if step != super::from() || manager.is_null() {
        return;
    }
    let is_whole = wake::each_agent(manager, |agent| {
        if agent.is_null() {
            return;
        }
        let ship = agent.offset(navigation_agent::COMPONENT).load_plain::<Address>();
        if !ship.is_null() && pilot::is_ship(ship) {
            goes(ship, When::Begins);
        }
    });
    UNREAD.fetch_add((!is_whole).into(), Relaxed);
}

/// Every PC in the same step: the sector `key` gets an owner.
pub(super) fn taken(key: u64) {
    each_of(key, When::Taken);
}

/// Every PC in the same step: the ship at `ship` crosses a border.
pub(super) fn enters(ship: Address) {
    goes(ship, When::Crosses);
}

/// Every PC in the same step: the sector `key` is everybody's again, or has another owner.
pub(super) fn opens(key: u64) {
    each_of(key, When::Opens);
}

/// Of each ship in the sector `key`.
fn each_of(key: u64, when: When) {
    wings::each_thing_in(key, |runtime| {
        let own = registry::find(runtime).map(Address::of);
        own.into_iter().filter(|&own| pilot::is_ship(own)).for_each(|own| goes(own, when));
    });
}

/// The live thing at `own` is of the class with the virtual table `table`.
fn is(own: Address, table: &Global) -> bool {
    !own.is_null() && own.load_plain::<Address>() == image::address(table.rva)
}

/// Of the live ship at `ship`.
fn goes(ship: Address, when: When) {
    let front = ship.offset(positional::MOVEMENT_CONTROLLER).load_plain::<Address>();
    if !is(front, &highway_ship_controller::global::VTABLE_2C3F090) {
        return;
    }
    let gone = if STAY.load(Relaxed) {
        let hangs = ship.offset(component::PARENT.offset).load_plain::<Address>();
        u32::from(!is(hangs, &highway_scene::global::VTABLE))
    } else {
        pipe_path::before_lock(); // a pass at work reads what steers a ship
        DOORS.get().map_or(0, |doors| (doors.go)(ship.value()))
    };
    let runtime = ship.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
    freed(gate::tick(), leave::key_told(runtime).unwrap_or(0), gone, when);
}

/// In `step`: `gone` controllers of a scene went from before what steers the ship `key`.
pub(super) fn freed(step: u64, key: u64, gone: u32, when: When) {
    if gone == 0 {
        return;
    }
    if when == When::Opens {
        LATE.fetch_add(gone.into(), Relaxed);
        return;
    }
    FREE.fetch_add(gone.into(), Relaxed);
    FREE_SUM.fetch_add(lockstep::mix(lockstep::mix(key ^ step << 32) ^ u64::from(gone)), Relaxed);
    LAST_FREE.add([step, key, gone.into(), when as u64]);
}

/// In `step`: `gone` controllers went from before what steers the ship `key`, which `crosses`, or is told with its sector.
pub(super) fn off(step: u64, key: u64, gone: u32, crosses: bool) {
    OFF.fetch_add(gone.into(), Relaxed);
    LAST_OFF.add([step, key, gone.into(), crosses.into()]);
}

/// In `step`: the ship `key` has `front` before anything that steers, which holds `behind`, and `why`.
pub(super) fn is_not(step: u64, key: u64, [front, behind, why]: [u32; 3]) {
    if why & HAS_ENDED != 0 {
        ENDED.fetch_add(1, Relaxed);
        return;
    }
    NOT.fetch_add(1, Relaxed);
    LAST_NOT.add([step, key, front.into(), behind.into(), why.into()]);
}

/// On any of the step check's threads: it has read a ship with such a controller in front, of which the one behind says `hash`.
fn seen(hash: u64, is_bare: bool) {
    SEEN.fetch_add(1, Relaxed);
    SEEN_SUM.fetch_add(lockstep::mix(hash), Relaxed);
    BARE.fetch_add(is_bare.into(), Relaxed);
}

/// The counters and the last ship of the first two kinds, for a test.
#[cfg(test)]
pub(super) fn all() -> ([u64; 3], Option<[u64; 4]>, Option<[u64; 5]>) {
    ([&OFF, &NOT, &ENDED].map(|own| own.load(Relaxed)), LAST_OFF.all().last(), LAST_NOT.all().last())
}

/// What went while every PC had it, one number of these, the last one, and what went late, for a test.
#[cfg(test)]
pub(super) fn all_free() -> ([u64; 3], Option<[u64; 4]>) {
    ([&FREE, &FREE_SUM, &LATE].map(|own| own.load(Relaxed)), LAST_FREE.all().last())
}

/// The part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_hf_off", OFF.load(Relaxed));
    LAST_OFF.field(row, "sown_hf_off_last");
    row.u64("sown_hf_not", NOT.load(Relaxed));
    LAST_NOT.field(row, "sown_hf_not_last");
    row.u64("sown_hf_ended", ENDED.load(Relaxed));
    row.u64("sown_hf_free", FREE.load(Relaxed));
    row.hex_u64("sown_hf_free_sum", FREE_SUM.load(Relaxed));
    LAST_FREE.field(row, "sown_hf_free_last");
    row.u64("sown_hf_late", LATE.load(Relaxed));
    row.u64("sown_hf_unread", UNREAD.load(Relaxed));
    row.u64("sown_hf_seen", SEEN.load(Relaxed));
    row.hex_u64("sown_hf_seen_sum", SEEN_SUM.load(Relaxed));
    row.u64("sown_hf_bare", BARE.load(Relaxed));
}

/// For one ship whose state is taken in.
mod to_c {
    use super::gate;

    x4::c_api_function! {
        [] x4sown fronts_off(key: u64, gone: u32, crosses: i32) = {
            super::off(gate::tick(), key, gone, crosses != 0);
        }
    }
    x4::c_api_function! {
        [] x4sown fronts_not(key: u64, front: u32, behind: u32, why: u32) = {
            super::is_not(gate::tick(), key, [front, behind, why]);
        }
    }
    x4::c_api_function! { [] x4sown front_seen(hash: u64, is_bare: i32) = super::seen(hash, is_bare != 0) }
    x4::c_api_function! { [] x4sown fronts_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
}

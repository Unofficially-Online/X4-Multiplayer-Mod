//! A SHIP THAT IS TOLD TO DIE IN A MOMENT DIES WHERE ITS OWNER HAS IT, on every PC (row 625).
//!
//! X4 ends the drones of a ship that is gone one after another, each some part of a second later. Their owner tells each of these
//! deaths with its time, and every PC asks X4 for it (`leave`). A death of now says what the victim hangs on, and each PC puts it
//! there first; one for later said nothing of that. A drone that has just been launched hangs in its mother's bay on the others
//! until the sector's next turn, and X4 puts a dead ship that hangs in a bay into the store, and there it ends for good (READING,
//! 0x418a60): no wreck of it stays, where its owner has one.
//! MEASURED (r60on-server4-0595w28-1, three places, logs and saves of 4,757): a frigate launched two fighting drones in 3,747 and
//! died; both drones died in 3,896. One of them is a wreck at the same spot on all three PCs. The other is one on the PC of the
//! sector's owner alone, and was gone for good on both others by 3,901; the sector had had no turn since 3,745. Ten thousand steps later
//! it was still so. That it hung in the bay there is INFERENCE. Such a wreck is not taken away when its sector opens (`lone`).
//!
//! So the owner tells the place with such a death as well, and every PC puts the ship there in the same step: in the record's, when
//! the death is due by the next one, and else one or two before it, and again in each step until its time is over. Only for what dies within `SOON` seconds: for how long a
//! wreck lies, and whatever else X4 waits with, the sector's turns say where it is.
//! In `PERF_SINCE`: `sown_lz_told`, each PC's own; `sown_lz_due`, ships whose time came, and `sown_lz_sum`, made of whose and where:
//! the same on every PC; `sown_lz_moved`, those that hung in something else on this PC: above 0 this was needed; and
//! `sown_lz_full`, those there was no room for, must be 0. `X4MP_LATER_PLACE=0`, the same on every PC, for the red game: they stay
//! where each PC has them, and are counted all the same.
//! Not covered: a ship its owner lets out of its bay between the record and its death.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, lockstep};

use super::events::count;
use super::{Decides, ahead, decides, drops, leave, local, pilot, turns};
use crate::core::gate::c_api::gate_step_dt_c;

/// Off: no place counts.
const SWITCH: &CStr = c"X4MP_LATER_PLACE";
/// See `SWITCH`.
static IS_OFF: AtomicBool = AtomicBool::new(false);
/// A death within so many seconds says the place.
const SOON: f64 = 10.0;
/// Ships that wait for their time at once: more than a carrier's drones.
const WAITING: usize = 256;
/// `component::CREATION_MODE` of a wreck.
const WRECK: u32 = 1;

/// A ship's key, its place's, when it dies, and whether it has been put there; a key of 0: none.
type Waits = (u64, u64, f64, bool);
/// None.
const FREE: Waits = (0, 0, 0.0, false);

/// Those whose time is to come.
static ALL: [Cell<Waits>; WAITING] = [const { Cell::new(FREE) }; WAITING];
/// Places this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Ships whose time came,
static DUE: AtomicU64 = AtomicU64::new(0);
/// and whose, and where.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those of them that hung in something else here.
static MOVED: AtomicU64 = AtomicU64::new(0);
/// Those there was no room for.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    ALL.iter().for_each(|own| own.set(FREE));
    [&TOLD, &DUE, &SUM, &MOVED, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
    IS_OFF.store(turns::number(SWITCH) == Some(0), Relaxed);
}

/// A death at `when` says the place at `now`.
pub(super) fn is_soon(when: f64, now: f64) -> bool {
    when - now <= SOON
}

/// It happens by the next step, which is `step` seconds long: this is the last one before it. One step to spare, for the next one may
/// be longer.
pub(super) fn is_due(when: f64, now: f64, step: f64) -> bool {
    when <= now + 2.0 * step
}

/// What is at `own` has died and lies there.
fn is_wreck(own: Address) -> bool {
    own.offset(component::CREATION_MODE).load_plain::<u32>() == WRECK
}

/// The owner tells that the live `victim` dies at `when`: what it hangs on, 0: nothing is said of that.
pub(super) fn word(victim: Address, when: f64) -> u64 {
    if is_wreck(victim) || !pilot::is_ship(victim) || !ahead::now().is_some_and(|now| is_soon(when, now)) {
        return 0;
    }
    let place = drops::told_place(victim, true);
    TOLD.fetch_add((place != 0).into(), Relaxed);
    place
}

/// Every PC in the record's step: the ship `key` dies at `when`, in the zone or dock `place`, 0: nobody said where.
pub(super) fn told(key: u64, place: u64, when: f64) {
    if place == 0 {
        return;
    }
    let of = |key: u64| ALL.iter().find(move |own| own.get().0 == key);
    let Some(own) = of(key).or_else(|| of(0)) else {
        return count(&FULL);
    };
    own.set((key, place, when, false));
    if let Some(now) = ahead::now() {
        one(own, now, gate_step_dt_c());
    }
}

/// Every PC after every step: a turn of this step may have laid one back.
pub(super) fn step() {
    if ALL.iter().all(|own| own.get().0 == 0) {
        return;
    }
    let Some(now) = ahead::now() else { return };
    for own in ALL.iter().filter(|own| own.get().0 != 0) {
        let (_, _, when, is_put) = own.get();
        if is_put && is_over(when, now) {
            own.set(FREE);
        } else {
            one(own, now, gate_step_dt_c());
        }
    }
}

/// X4 has ended it by now: its time came in the step that is done.
pub(super) fn is_over(when: f64, now: f64) -> bool {
    when <= now
}

/// The ship of `own` goes to its place when its time is near, and counts once.
fn one(own: &Cell<Waits>, now: f64, step: f64) {
    let (key, place, when, is_put) = own.get();
    if is_due(when, now, step) {
        dies_at(key, place, is_put);
        own.set((key, place, when, true));
    }
}

/// The ship `key` is about to die, and its owner had it in `place`. `is_put`: it was put there in an earlier step.
fn dies_at(key: u64, place: u64, is_put: bool) {
    if !is_put {
        count(&DUE);
        SUM.fetch_add(lockstep::mix(key ^ lockstep::mix(place)), Relaxed);
    }
    let Some(ship) = leave::here(key) else { return };
    // Everybody's has one place by now, and one that somebody shot down meanwhile was put where it died.
    if decides(local::sector_key(ship.value())) == Decides::Everyone || is_wreck(ship) {
        return;
    }
    MOVED.fetch_add((!is_put && drops::place_of(ship) != place).into(), Relaxed);
    if !IS_OFF.load(Relaxed) {
        drops::into_place(key, place);
        // Neither X4 nor a turn that was told before takes it elsewhere until it has died, as one that dies now.
        leave::note_killed(key, place, gate::tick(), false);
    }
}

/// The part of the `PERF_SINCE` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_lz_told", TOLD.load(Relaxed));
    row.u64("sown_lz_due", DUE.load(Relaxed));
    row.hex_u64("sown_lz_sum", SUM.load(Relaxed));
    row.u64("sown_lz_moved", MOVED.load(Relaxed));
    row.u64("sown_lz_full", FULL.load(Relaxed));
}

//! A SHIP ALL PCS HAVE MADE IN AN OWNED SECTOR IS EVERYBODY'S SOON, NOT FROM THE SECTOR'S NEXT TURN ON (row 137, the second step).
//! What is made in a sector with an owner has a number of the PC's own list on every PC, so no PC sees whether the others have
//! one like it. Until the sector's next turn, 1,500 to 1,900 steps in the middle, the ship had no name for a record, and where it
//! asked for a border it was held (`over_border`). MEASURED (loop3-0557b-asks): seven small civil ships were made in 4,314 on all
//! three PCs. A ship out of a yard waits in the same way (READING, share-audit).
//! So its owner tells the key of a ship X4 has just made, in the step it is made: `told::made` notes it (`made`), and the work
//! behind the step tells it (`tell_noted`). Not at once: a step begins on X4's main thread, where no record can be kept, and one
//! that is told there puts the game out of step. MEASURED (near61-first, 0561): the first ship this ever told did that, in 1,880.
//! "Made here" is not "made everywhere": loop3-0557b-asks has ships in that list that one PC alone made. So in the record's step a
//! PC that has none like it says so, with the same record, marked (`lacks`), and the ship is a stranger again on every PC. That word
//! needs its own time, and a ship that went over a border by its name before it came would be lost on the PC without it. So the
//! others are taken to have the ship only `SETTLES` steps behind its record (`has_told`).
//! The small traffic's ships (`craft`) are not told, nor are drones, which have a record of their own (`launched`, `sends` there), nor is a ship for
//! a highway's tunnel that X4 has ended again by then (`tunnel_ends`).
//! `sown_ns_told`: ships this PC told. THE SAME ON EVERY PC: `sown_ns_done` and `sown_ns_sum`, records done, and a number made of
//! which ships and in which steps; and `sown_ns_lacked`, goal 0, ships some PC did not have, of which `sown_ns_lacked_last` names the
//! last ones: `step:ship:slot of the PC without it`. Until 0562 the sum was made on a PC that had the ship alone, so it was unlike as
//! soon as one lacked any: MEASURED (loop3-0562-newborn), 201 records and 378 such words alike on three PCs, and three sums.
//! EACH PC'S OWN: `sown_ns_there`, the records whose ship was there. `sown_ns_late`, goal 0: a word that came when the ship was
//! already taken for everybody's, so it may have gone over a border before. `sown_ns_over`: ships that had ended here before their
//! record came, `sown_ns_no_room`: ships not told because others had to be told first; for these the turn says it, as before.
//! Not covered: a "no" that takes longer than `SETTLES` (`sown_ns_late`).
use core::sync::atomic::Ordering::{AcqRel, Relaxed};
use core::sync::atomic::{AtomicU64, AtomicUsize};

use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::events::count;
use super::lasts::Lasts;
use super::records::{self, Numbers};
use super::{Decides, craft, decides, lacks, launched, leave, local, pilot, tunnel_ends, turns};
use crate::determinism::attention::view_points;

/// Steps behind its record from which on a ship is taken for everybody's: longer than a record was under way so far, 115 at most
/// (MEASURED, PLAN-030's list of what comes later).
const SETTLES: u64 = 120;
/// Ships told that no turn may have told yet.
const KNOWN: usize = 512;
/// Ships X4 makes in one step that can be noted.
const NOTES: usize = 128;
/// Records that must have room left for others.
const SPARE: usize = 256;
/// The random word's domain, "X4LNEWSH".
const DOMAIN: u64 = 0x5834_4c4e_4557_5348;

/// Runtime IDs of ships; 0: a free place. The step's beginning writes them on X4's main thread, `tell_noted` takes them on the
/// MoveWorker.
pub(super) struct Notes([AtomicU64; NOTES]);

impl Notes {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { AtomicU64::new(0) }; NOTES])
    }

    /// `runtime` waits to be taken. False: there is no place for it.
    pub(super) fn add(&self, runtime: u64) -> bool {
        self.0.iter().any(|own| own.compare_exchange(0, runtime, AcqRel, Relaxed).is_ok())
    }

    /// All that wait, each once. One that is added meanwhile comes now or the next time.
    pub(super) fn take(&self) -> impl Iterator<Item = u64> + '_ {
        let waits = |own: &&AtomicU64| own.load(Relaxed) != 0;
        self.0.iter().filter(waits).map(|own| own.swap(0, AcqRel)).filter(|&runtime| runtime != 0)
    }
}

/// The last ships told: the key and its record's step. (0, 0): none.
static HAVE: [Cell<(u64, u64)>; KNOWN] = [const { Cell::new((0, 0)) }; KNOWN];
/// How many there were.
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// The ships just made that nobody has looked at yet.
static NOTED: Notes = Notes::new();

/// Ships this PC told,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and those there was no room for.
static NO_ROOM: AtomicU64 = AtomicU64::new(0);
/// Records done,
static DONE: AtomicU64 = AtomicU64::new(0);
/// a number made of them,
static SUM: AtomicU64 = AtomicU64::new(0);
/// and those whose ship was there.
static THERE: AtomicU64 = AtomicU64::new(0);
/// Ships some PC did not have.
static LACKED: AtomicU64 = AtomicU64::new(0);
/// Ships some PC did not have, which were taken for everybody's by then.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Ships of this PC that had ended before their record came.
static OVER: AtomicU64 = AtomicU64::new(0);
/// The last that some PC did not have: the step, the ship, that PC's slot.
static LAST: Lasts<3, 4> = Lasts::new();

/// Another session begins.
pub(super) fn forget() {
    HAVE.iter().for_each(|own| own.set((0, 0)));
    COUNT.store(0, Relaxed);
    NOTED.0.iter().for_each(|own| own.store(0, Relaxed));
    let all = [&TOLD, &NO_ROOM, &DONE, &THERE, &SUM, &LACKED, &LATE, &OVER];
    all.into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// X4 has just made or finished the ship with the runtime ID `runtime` in a sector this PC decides. It is only noted, for this runs
/// at the step's beginning, on X4's main thread.
pub(super) fn made(runtime: u64) {
    if !NOTED.add(runtime) {
        count(&NO_ROOM);
    }
}

/// After a step, before a sector can have its last turn: this PC tells the ships just made in sectors that are its own.
pub(super) fn tell_noted() {
    NOTED.take().for_each(tell);
}

/// The ship with the runtime ID `runtime` was just made. The owner of the sector it is in now tells it, when it is there still
/// and has a number of this PC's own.
fn tell(runtime: u64) {
    if tunnel_ends::has_gone(runtime) {
        return; // X4 has ended it in this step, and nobody else has it
    }
    let Some(ship) = registry::find(runtime).map(Address::of).filter(|&own| pilot::is_ship(own)) else {
        return;
    };
    let sector = local::sector_key(ship.value());
    if decides(sector) != Decides::Here || !leave::only_here(runtime) || craft::ends_here(ship) {
        return;
    }
    if launched::sends(ship) {
        return; // its record makes it on every PC
    }
    // One whose end is told already is nobody's: its record would only find it gone.
    let is_over =
        |key: u64| told_in(key).is_some() || turns::others_have(sector, key) || leave::is_dying(key);
    let Some(key) = leave::key_by_all(runtime).filter(|&key| !is_over(key)) else {
        return;
    };
    let is_told =
        records::free() > SPARE && records::tell(records::NEW_SHIP, &[key, 0, 0, 0, 0, 0, 0, gate::tick()]);
    if is_told {
        tunnel_ends::told(runtime);
    }
    count(if is_told { &TOLD } else { &NO_ROOM });
}

/// Every PC: do the record of a ship that slot `slot` told, or the word of one that has none like it.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let key = numbers[0];
    if lacks::is_lacking(numbers) {
        count(&LACKED);
        LATE.fetch_add(has_told(key).into(), Relaxed);
        LAST.add([gate::tick(), key, slot.into()]);
        HAVE.iter().filter(|own| own.get().0 == key).for_each(|own| own.set((0, 0)));
        tunnel_ends::lacked(leave::runtime_of(key));
        return;
    }
    count(&DONE);
    SUM.store(with(SUM.load(Relaxed), gate::tick(), key), Relaxed);
    if leave::here(key).is_none() {
        if slot == view_points::local_slot_now() {
            count(&OVER); // its end is told already, or will be
        } else {
            lacks::tell(kind, (slot, numbers), false);
        }
        return;
    }
    count(&THERE);
    if told_in(key).is_none() {
        HAVE[COUNT.fetch_add(1, Relaxed) % KNOWN].set((key, gate::tick()));
    }
}

/// The number `sum` with one record more, done in step `tick`, of the ship with the key `key`, be that here or not.
pub(super) const fn with(sum: u64, tick: u64, key: u64) -> u64 {
    lockstep::seed(sum ^ DOMAIN, tick, key, 0, 0, 0)
}

/// The step of the record that told the ship with the key `key`; None: none did.
fn told_in(key: u64) -> Option<u64> {
    HAVE.iter().map(Cell::get).find(|own| own.0 == key && key != 0).map(|own| own.1)
}

/// Every PC has the ship with the key `key`: a record has told it, and nobody said no in time.
pub(super) fn has_told(key: u64) -> bool {
    told_in(key).is_some_and(|told| is_settled(told, gate::tick()))
}

/// In step `now` nobody says no any more to a ship told in step `told`.
pub(super) const fn is_settled(told: u64, now: u64) -> bool {
    now >= told + SETTLES
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_ns_told", &TOLD),
        ("sown_ns_done", &DONE),
        ("sown_ns_there", &THERE),
        ("sown_ns_lacked", &LACKED),
        ("sown_ns_late", &LATE),
        ("sown_ns_over", &OVER),
        ("sown_ns_no_room", &NO_ROOM),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_ns_sum", SUM.load(Relaxed));
    LAST.field(row, "sown_ns_lacked_last");
}

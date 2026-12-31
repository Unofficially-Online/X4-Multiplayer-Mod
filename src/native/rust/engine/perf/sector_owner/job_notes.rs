//! What a ship of a job carries for X4's job engine: the sector it counts for, and until when it lives. The engine works
//! on every PC and asks it of every ship: how many of a job are at work in a sector, so whether it makes another one, and
//! which it takes away. The ship's own scripts change both (a scout looks for a new sector to watch, a wing without its
//! leader has two hours left), in an owned sector on the owner's PC alone. From then on the engine made other ships there
//! than elsewhere.
//! So X4 does neither there, and the owner tells it (`records`): the ship, the sector's key or the time. In the step of
//! the record every PC does it, the owner's too. A ship only this PC has, X4 notes at once.
//! What the job engine does with its finished ships is not told here.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, gate, image, lockstep};

use super::commands::{Runs, tells};
use super::events::count;
use super::lacks::{self, CHANGES, Did};
use super::leave;
use super::records::{self, Numbers};

/// X4 notes until when a ship lives: the ship, the game time. Before 0: it goes at once.
pub(super) type LifeFn = extern "C" fn(Address, f64);
/// X4's notes of a ship for its job; none: it has no job.
pub(super) type NotesFn = extern "C" fn(Address) -> Address;
/// X4 notes the sector in them: the notes, the sector.
pub(super) type SectorFn = extern "C" fn(Address, Address);
/// See `LifeFn`. X4's scripts call each of the three at one place, where `trade::sites` stands.
pub(super) const LIFE: u32 = 0x7d_bd80;
/// See `NotesFn`.
pub(super) const NOTES: u32 = 0x7d_b4a0;
/// See `SectorFn`.
pub(super) const SECTOR: u32 = 0xf0_b140;

/// Records that stay free for the ships and the sectors themselves.
const SPARE: usize = 256;
/// The random word's domain of `SUM`, "X4LNOTES".
const DOMAIN: u64 = 0x5834_4c4e_4f54_4553;

/// What a record notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Note {
    /// The sector with this key, or none (0).
    Sector(u64),
    /// Until when it lives, the bits of the game time.
    Life(u64),
}

impl Note {
    /// The record that the ship `ship` has this note, told in step `tick`.
    pub(super) fn numbers(self, ship: u64, tick: u64) -> Numbers {
        let (what, value) = match self {
            Self::Sector(key) => (0, key),
            Self::Life(time) => (1, time),
        };
        [ship, what, value, 0, 0, 0, 0, tick]
    }

    /// The note in such a record.
    pub(super) fn of(numbers: &Numbers) -> Self {
        match *numbers {
            [_, 0, key, ..] => Self::Sector(key),
            [_, _, time, ..] => Self::Life(time),
        }
    }
}

/// The ship whose notes X4's action has just asked for, and what it got: the next call names only the notes.
static ASKED: Cell<(Address, Address)> = Cell::new((Address::NULL, Address::NULL));
/// What this PC has done.
static DID: Did<CHANGES> = Did::new();

/// Notes this PC told.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Left to the owner of the sector.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// Of a ship only this PC has: noted here at once.
static STRANGERS: AtomicU64 = AtomicU64::new(0);
/// No room among the records: no PC notes it.
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// Records done, the same on every PC.
static DONE: AtomicU64 = AtomicU64::new(0);
/// Records whose ship was gone.
static GONE: AtomicU64 = AtomicU64::new(0);
/// Another PC could not do what this one did. More than 0: the PCs are apart.
static MISSING: AtomicU64 = AtomicU64::new(0);
/// Made of every record done: the same number on every PC.
static SUM: AtomicU64 = AtomicU64::new(0);

/// Changes this PC or another one could not do.
pub(super) fn lost() -> u64 {
    MISSING.load(Relaxed)
}

/// Another session begins.
pub(super) fn forget() {
    MISSING.store(0, Relaxed);
    ASKED.set((Address::NULL, Address::NULL));
    DID.clear();
    SUM.store(0, Relaxed);
}

/// The key of the object at `object`.
fn key_of(object: Address) -> Option<u64> {
    leave::key_of(object.offset(component::RUNTIME_ID.offset).load_plain::<u64>())
}

/// A script of a ship notes something about `ship`; true: X4 does nothing now.
fn is_held(ship: Address, note: impl FnOnce() -> Option<Note>) -> bool {
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if !is_work || ship.is_null() || leave::is_everybodys() {
        return false;
    }
    match tells() {
        Runs::Everyone => return false,
        Runs::Elsewhere => count(&LEFT),
        Runs::Here => {
            let Some(key) = key_of(ship) else {
                count(&STRANGERS);
                return false;
            };
            let told = note().filter(|_| records::free() > SPARE);
            let told = told.map(|note| note.numbers(key, gate::tick()));
            let is_told = told.is_some_and(|numbers| records::tell(records::NOTE, &numbers));
            count(if is_told { &TOLD } else { &UNSENT });
        }
    }
    true
}

/// A script's action says until when `ship` lives.
pub(super) extern "C" fn on_life(ship: Address, time: f64) {
    if !is_held(ship, || Some(Note::Life(time.to_bits()))) {
        x4s::<LifeFn>(LIFE)(ship, time);
    }
}

/// A script's action asks for the notes of `ship`, to put a sector in.
pub(super) extern "C" fn on_notes(ship: Address) -> Address {
    let notes = x4s::<NotesFn>(NOTES)(ship);
    ASKED.set((ship, notes));
    notes
}

/// It puts `sector` in `notes`.
pub(super) extern "C" fn on_sector(notes: Address, sector: Address) {
    let (ship, own) = ASKED.get();
    ASKED.set((Address::NULL, Address::NULL));
    let ship = if own == notes { ship } else { Address::NULL };
    let note = || {
        let key = if sector.is_null() { Some(0) } else { key_of(sector) };
        key.map(Note::Sector)
    };
    if !is_held(ship, note) {
        x4s::<SectorFn>(SECTOR)(notes, sector);
    }
}

/// X4's own function at `rva`.
fn x4s<F: x4::facts::CFn>(rva: u32) -> F {
    image::address(rva).as_c_fn::<F>().expect("sector_owner: X4's notes of a ship")
}

/// Every PC: do the record.
pub(super) fn go(slot: u32, kind: u8, numbers: &Numbers) {
    let Some(ship) = lacks::object(&DID, (slot, kind, numbers), [&GONE, &MISSING]) else {
        return;
    };
    count(&DONE);
    let [key, what, value, ..] = *numbers;
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, gate::tick(), key, what, value, 0), Relaxed);
    match Note::of(numbers) {
        Note::Life(time) => x4s::<LifeFn>(LIFE)(ship, f64::from_bits(time)),
        Note::Sector(key) => {
            let notes = x4s::<NotesFn>(NOTES)(ship);
            if !notes.is_null() {
                x4s::<SectorFn>(SECTOR)(notes, leave::here(key).unwrap_or(Address::NULL));
            }
        }
    }
}

/// The part of the `PERF_REST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, value) in [
        ("sown_no_told", &TOLD),
        ("sown_no_left", &LEFT),
        ("sown_no_strangers", &STRANGERS),
        ("sown_no_unsent", &UNSENT),
        ("sown_no_done", &DONE),
        ("sown_no_gone", &GONE),
        ("sown_no_missing", &MISSING),
    ] {
        row.u64(name, value.load(Relaxed));
    }
    row.hex_u64("sown_no_sum", SUM.load(Relaxed));
}

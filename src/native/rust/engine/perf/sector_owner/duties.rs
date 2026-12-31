//! What the pilot of a ship in an owned sector is about: a script asks for somebody's `.command`, to attack, to patrol, to
//! follow. The pilot's own script says so, and in an owned sector that runs on the owner's PC alone. An escort elsewhere
//! asks whether the ship it guards attacks something and joins in, or does not: on the other PCs the answer was that of
//! the step the sector got its owner in (MEASURED, m69q-host-b, steps 1,229, 1,433 and 1,586: the pilot of one corvette was
//! about something else on each PC when an escort's script asked).
//!
//! So the command is told with how the ship flies (`told::Flight`): it is known when the sector gets its owner, comes along
//! with a ship that enters the sector, and is in the owner's records from then on. A script from outside gets that one, on
//! the owner's PC too. Of a ship nothing was told of its pilot is about nothing, for everybody. X4 answers in one place
//! for all of a script's questions, and that call leads here.
//!
//! `sown_cd_sum` is made of every answer to a script all PCs run: equal on all PCs, or this does not do what it says.
//! `sown_cd_otherwise` counts the answers that were not what the pilot is about here; it need not be equal.
//! Not covered: whom or what a command is about (`.command.param`), which one mission asks for a message on the screen;
//! and somebody who is not the pilot.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::component;
use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, image};

use super::events::count;
use super::hangs::ship_over;
use super::{Decides, decides, leave, local, moves, pilot, told};

/// X4's function that says what a person is about, 0: nothing.
type CommandFn = extern "C" fn(usize) -> u32;
/// It.
const COMMAND: Function = Function::new(0x55_8400, 0, c"", c"entity.command");
/// Its call for a script's `.command.value`.
static CALL: facts::Site = facts::Site::new(0xcf_b7b1, &[], None, COMMAND.rva, SiteKind::Call, 0);

/// Answers to scripts all PCs run,
static ALL: AtomicU64 = AtomicU64::new(0);
/// and one number made of them in order.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those about a pilot nothing was told of.
static UNTOLD: AtomicU64 = AtomicU64::new(0);
/// Answers that were not what the pilot is about here.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);

/// What the pilot of `ship` is about on this PC; 0: nothing, or it has none.
pub(super) fn here(ship: Address) -> u32 {
    let pilot = pilot::of(ship).filter(|own| !own.is_null());
    pilot.map_or(0, |own| COMMAND.as_c_fn::<CommandFn>()(own.value()))
}

/// What the person at `person` is about for a script from outside; None: as it is here.
fn as_told(person: Address) -> Option<u32> {
    let sector = local::sector_key(person.value());
    if decides(sector) == Decides::Everyone {
        return None;
    }
    let ship = ship_over(person).filter(|&ship| pilot::of(ship) == Some(person))?;
    told::duty(ship, sector)
}

/// A script asks what the person at `person` is about.
extern "C" fn command(person: usize) -> u32 {
    let here = COMMAND.as_c_fn::<CommandFn>()(person);
    if person == 0 || !told::is_outside() {
        return here;
    }
    let own = Address::new(person);
    let answer = as_told(own).unwrap_or(here);
    OTHERWISE.fetch_add(u64::from(answer != here), Relaxed);
    if told::is_common() {
        let key = leave::key_of(own.offset(component::RUNTIME_ID.offset).load_plain::<u64>()).unwrap_or(0);
        SUM.store(more(SUM.load(Relaxed), key, answer), Relaxed);
        count(&ALL);
    }
    answer
}

/// `sum` with one answer more: `key` is about `answer`.
pub(super) fn more(sum: u64, key: u64, answer: u32) -> u64 {
    moves::more(moves::more(sum, key), answer.into())
}

/// Nothing was told of a ship whose pilot a script asks about.
pub(super) fn untold() {
    count(&UNTOLD);
}

/// The place of `CALL`,
static SITE: [Site; 1] = [const { Site::new() }; 1];
/// and the way from there to `command`.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// The place is ours.
const OURS: u32 = 1;
/// It could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// The place is ours.
fn install() -> bool {
    if !image::mapped(COMMAND.rva) {
        return false;
    }
    SITE[0].aim_call(&CALL, c"sector_owner_duties", None);
    let code = Code::of(command as CommandFn);
    let way = || Stub::near(&CALL, code, |code: Code| SITE[0].reaches(code));
    let Some(stub) = STUB.get().or_else(way) else {
        return false;
    };
    STUB.set(Some(stub));
    SITE[0].aim_call(&CALL, c"sector_owner_duties", Some(stub.code()));
    Set::all_or_none(&SITE).install()
}

/// At the start of a step, on the frame thread: the place is ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(&SITE).restore()
}

/// Scripts see what pilots are about on this PC, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&ALL, &SUM, &UNTOLD].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of `PERF_MORE`.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_cd_state", STATE.load(Relaxed));
    row.u64("sown_cd_all", ALL.load(Relaxed));
    row.hex_u64("sown_cd_sum", SUM.load(Relaxed));
    row.u64("sown_cd_untold", UNTOLD.load(Relaxed));
    row.u64("sown_cd_otherwise", OTHERWISE.load(Relaxed));
}

//! WHAT THE STEP CHECK READS OF EACH SHIP OF A SECTOR THAT HAS OPENED, for the log of a test. Nothing is done about it.
//! Before a sector opens every PC compares its ships by the parts the log's rows about a sector have (`equal`). The step check
//! reads other words, those of what moves a ship, and sees a far sector in one step of 64. So a kind of ship whose words nobody
//! tells was found some thirty to sixty steps behind the opening, by its key alone and with nothing of the steps between.
//! MEASURED: try50f-mods at 5,393 and s1-0550h-19-mods at 5,329, a ship in tow both times (row 98; that one was the check's own).
//! With loading on and the players apart it reads nothing of what moves at all (native_gate_probe.lua, `motion_part`).
//! So behind the opening the check's reading of every ship there, near or far, is made on every PC in the same step
//! (session/own_snap/opened_of.h), `AFTER` steps behind it: in the first step that all PCs work the sector
//! out in, and twice more, for what is otherwise in a word nobody reads shows a little later in one that is read. The step's hash
//! has none of it. `EACH` sectors have a look in one step, in their order: behind a save all open at one time, and some wait.
//! A sector with an owner again has no look more. Ships in docks are not read, as in a far sector.
//! In the log of a test a look has the line `O` and the key of the sector: the steps since the opening, how many ships, and one
//! number of all. Before it stands a line `O` with the key of each zone or highway in it, and there each ship's key and the last
//! 16 bits of the check's number for it. The first ship that is otherwise on two PCs names the kind; what the check reads of it
//! is in x4/diagnostics/motion_controller.h.
//! A look is made only on a PC whose log is full (X4LS_LOG_ROWS): it takes 0.3 ms, and MEASURED (around53-far, 3,200) one took 3.6.
//! `sown_oq_looks`, `sown_oq_ships`, `sown_oq_marks` (ships whose controller the check does not read, or not in that step) and
//! `sown_oq_sum`, made of all of it, are the same on every PC with a full log. `sown_oq_unread` must be 0, and `sown_oq_full`,
//! openings for which there was no room. `sown_oq_us`, the longest look, is each PC's own.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Cell, Row, lockstep, os};

use super::events::count;
use super::pieces::us_since;
use super::plan::NAMED_MAX;
use super::{Decides, asks, decides, leave, people_list, warmth};
use crate::perf::pipe_path;

/// The steps from the opening to each look.
pub(super) const AFTER: [u64; 3] = [1, 8, 32];
/// Sectors that have a look in one step.
const EACH: u32 = 2;
/// The letter of the lines.
const LETTER: u8 = b'O';
/// What C says of a ship: its controller's words could not be read,
const UNREAD: u32 = 8;
/// the check does not read such a one, or not in this step.
const UNKNOWN: u32 = 16;

/// A sector that opened: its key, the step it did so in, and the looks it had. A key of 0: none.
type Opened = (u64, u64, usize);

/// Those that have a look to come, in the order they opened,
static OPEN: [Cell<Opened>; NAMED_MAX] = [const { Cell::new((0, 0, 0)) }; NAMED_MAX];
/// and how many.
static USED: AtomicUsize = AtomicUsize::new(0);
/// The look under way: its ships and one number of them.
static NOW: Cell<(u64, u64)> = Cell::new((0, 0));

/// What C gives (session/own_snap/opened_of.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// Reads the ships of the sector at this address, each with a call of `ship`; 0: the check cannot read here.
    read: extern "C" fn(usize) -> i32,
}

/// See `Doors`; None: there is no look.
static DOORS: Cell<Option<Doors>> = Cell::new(None);

/// Looks, the same on every PC, as these are:
static LOOKS: AtomicU64 = AtomicU64::new(0);
/// ships in them,
static SHIPS: AtomicU64 = AtomicU64::new(0);
/// those the check has nothing of but a mark,
static MARKS: AtomicU64 = AtomicU64::new(0);
/// and one number of what it has of all.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Ships and sectors that could not be read, must be none,
static UNREAD_ONES: AtomicU64 = AtomicU64::new(0);
/// and openings there was no room for, must be none.
static FULL: AtomicU64 = AtomicU64::new(0);
/// The longest look of this PC, in microseconds.
static LONGEST_US: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    USED.store(0, Relaxed);
    NOW.set((0, 0));
    for number in [&LOOKS, &SHIPS, &MARKS, &SUM, &UNREAD_ONES, &FULL, &LONGEST_US] {
        number.store(0, Relaxed);
    }
}

/// The part of the `PERF_NEWEST` row. The first four are the same on every PC.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_oq_looks", LOOKS.load(Relaxed));
    row.u64("sown_oq_ships", SHIPS.load(Relaxed));
    row.u64("sown_oq_marks", MARKS.load(Relaxed));
    row.hex_u64("sown_oq_sum", SUM.load(Relaxed));
    row.u64("sown_oq_unread", UNREAD_ONES.load(Relaxed));
    row.u64("sown_oq_full", FULL.load(Relaxed));
    row.u64("sown_oq_us", LONGEST_US.load(Relaxed));
}

/// The list as it is used now.
fn list() -> &'static [Cell<Opened>] {
    &OPEN[..USED.load(Relaxed).min(OPEN.len())]
}

/// Every PC in the same step `tick`: the sector `sector` is nobody's again.
pub(super) fn opens(sector: u64, tick: u64) {
    let used = drops(list(), |own| own.0 == sector);
    match OPEN.get(used) {
        Some(place) => {
            place.set((sector, tick, 0));
            USED.store(used + 1, Relaxed);
        }
        None => {
            USED.store(used, Relaxed);
            count(&FULL);
        }
    }
}

/// Those `goes` names go out of `list`, the others keep their order; how many stay.
pub(super) fn drops(list: &[Cell<Opened>], goes: impl Fn(Opened) -> bool) -> usize {
    let mut left = 0;
    for own in list.iter().map(Cell::get).filter(|&own| !goes(own)) {
        list[left].set(own);
        left += 1;
    }
    left
}

/// The first of `list` with a look that is due behind step `tick`: its key and the steps since it opened. The look counts as had,
/// and with it all that were due since.
pub(super) fn due(list: &[Cell<Opened>], tick: u64) -> Option<(u64, u64)> {
    let since = |own: Opened| tick.saturating_sub(own.1);
    let is_due = |own: Opened| AFTER.get(own.2).is_some_and(|&after| since(own) >= after);
    let place = list.iter().find(|own| is_due(own.get()))?;
    let own = place.get();
    let had = AFTER.iter().filter(|&&after| since(own) >= after).count();
    place.set((own.0, own.1, had));
    Some((own.0, since(own)))
}

/// Every PC with a full log, behind step `tick`: the looks that are due.
pub(super) fn go(tick: u64) {
    if !people_list::is_full_log() {
        USED.store(0, Relaxed);
        return;
    }
    let Some(doors) = DOORS.get().filter(|_| USED.load(Relaxed) != 0) else { return };
    USED.store(drops(list(), |own| decides(own.0) != Decides::Everyone), Relaxed);
    for _ in 0..EACH {
        let Some((sector, since)) = due(list(), tick) else { break };
        let Some(at) = leave::here(sector) else { continue };
        pipe_path::before_lock(); // a pass at work writes what is read here
        let from = os::performance_counter();
        NOW.set((0, 0));
        let is_read = (doors.read)(at.value()) != 0;
        let (ships, sum) = NOW.get();
        warmth::look(at, sector, since);
        count(&LOOKS);
        SHIPS.fetch_add(ships, Relaxed);
        SUM.fetch_add(lockstep::mix(sum ^ lockstep::mix(sector ^ since)), Relaxed);
        UNREAD_ONES.fetch_add((!is_read).into(), Relaxed);
        if asks::wanted() {
            asks::of_ship(LETTER, sector, since as u32, ships, sum);
        }
        LONGEST_US.fetch_max(us_since(from), Relaxed);
    }
    USED.store(drops(list(), |own| own.2 >= AFTER.len()), Relaxed);
}

/// The ship with the key `key` is in `space`, a zone or a highway of the sector that is read now; the check has the number `hash`
/// for it, and says `flags`. One without a key has a number of this PC's own and is not here.
fn ship(space: u64, key: u64, hash: u64, flags: u32) {
    if key == 0 {
        return;
    }
    let (ships, sum) = NOW.get();
    NOW.set((ships + 1, sum.wrapping_add(one(space, key, hash))));
    MARKS.fetch_add((flags & UNKNOWN != 0).into(), Relaxed);
    UNREAD_ONES.fetch_add((flags & UNREAD != 0).into(), Relaxed);
    if asks::wanted() {
        asks::of_things(LETTER, space, |tells| tells(key, hash));
    }
}

/// One number of a ship: where it is, which it is, and what the check has of it. The order of the ships does not matter.
pub(super) fn one(space: u64, key: u64, hash: u64) -> u64 {
    lockstep::mix(hash ^ lockstep::mix(key ^ lockstep::mix(space)))
}

/// What C calls (session/own_snap/opened_of.h).
mod to_c {
    x4::c_api_function! { [] x4sown opened_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
    x4::c_api_function! { [] x4sown opened_ship(space: u64, key: u64, hash: u64, flags: u32) =
    super::ship(space, key, hash, flags) }
}

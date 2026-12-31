//! The ships of an owned sector on cores (X4MP_SECTOR_HELPERS: 0 off, 1 the same batch on the frame thread alone, 2 with X4's
//! job threads, 3 as 2 and its far stations are listed, too, where X4MP_FIGHT_MOVE_STATIONS lists the common ones). One PC alone moves them, in the middle of the galaxy's walk (`sector_owner::local::owned_move`), so they
//! cannot wait for the common batch behind it: nothing would say any more whose work they are, and what they take there comes
//! from what all PCs share. So the sector's Move has a small batch of its own at its end: its own list, its own random words
//! (never the common walk's number, which all PCs count alike), and all that is put off runs before the Move is over.
//!
//! WHOSE WORK: the sharing asks the gate for the frame thread first, in some ninety places, and a no there makes an owned ship
//! everybody's. So while such a batch is open a helper that is asked from the sharing's own files takes its ship's turn (every
//! ship before it has finished) and hears yes. A ship that has its turn keeps it to its end, so what the sharing writes is
//! written by one thread at a time, in the order of the walk, as without helpers. All other hooks decide as in the common
//! batch. What a place costs stands in `sown_oh_at`: file, line, how often it was asked and how often a ship waited there.
//!
//! ONE EXCEPTION, X4's lock of a list of numbers (`under_lock`): who asks inside it cannot wait, an earlier ship may need the
//! lock to finish. It hears yes at once, and the lock orders what it writes. So two ships that take a number in one batch
//! may get each other's: numbers of this PC's own, which no other PC sees. `sown_oh_locked` counts them.
//!
//! No other PC computes this sector in this step, so the number of helpers may differ between PCs. It may not change what
//! this PC gets either: while `sown_oh_locked` is 0, 1 and 2 are the same world.
use core::panic::Location;
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};

use x4::{Cell, Row, gate, guard};

use super::batch::{self, Turn};
use super::stations;
use crate::perf::switches;

/// The switch.
const KEY: &core::ffi::CStr = c"X4MP_SECTOR_HELPERS";
/// The switch not read yet.
const UNREAD: u32 = u32::MAX;
/// Ships for each helper: a helper that is called for less comes too late.
const SHARE: u32 = 4;
/// The files whose question takes the ship's turn.
const SHARING: &str = "sector_owner";

/// 0 off, 1 alone, 2 with helpers, 3 stations, too.
static MODE: AtomicU32 = AtomicU32::new(UNREAD);
/// The sector whose ships are listed or moved now; 0: none.
static SECTOR: AtomicU64 = AtomicU64::new(0);
/// Its Move runs and lists them.
static LISTING: AtomicBool = AtomicBool::new(false);
/// The last such Move: its step, its sector, and how many of that sector's came before it in the step.
static LAST: Cell<(u64, u64, u64)> = Cell::new((0, 0, 0));

/// Sectors whose ships were shared between threads (or could have been, with 1).
static BATCHES: AtomicU64 = AtomicU64::new(0);
/// Sectors with too few ships for a helper.
static FEW: AtomicU64 = AtomicU64::new(0);
/// Batches with fewer than 8, 16, 32 and 64 ships, and the larger ones.
static SIZES: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// Questions of the sharing that could not wait for their ship's turn: asked inside the event lock (must stay 0).
static OUTSIDE: AtomicU64 = AtomicU64::new(0);

/// Questions inside X4's lock of a list of numbers from a ship that did not have its turn.
static LOCKED: AtomicU64 = AtomicU64::new(0);

/// Questions without a place: a question handed over as a value says a file of the compiler's library, and nobody knows any
/// more whether the sharing asks (must stay 0).
static NOWHERE: AtomicU64 = AtomicU64::new(0);
/// Moves of sectors whose steps other PCs fly, too: without a batch.
static ALONE: AtomicU64 = AtomicU64::new(0);

/// One place of the sharing that asked.
struct Place {
    /// The address of its `Location`; 0: free.
    at: AtomicUsize,
    /// Its line.
    line: AtomicU32,
    /// Its file.
    file: Cell<&'static str>,
    /// How often.
    asked: AtomicU64,
    /// How often its ship waited.
    waited: AtomicU64,
}

/// Places kept; the rest is one number.
const PLACES: usize = 64;
/// See `Place`. A place is taken by a ship that has its turn, so by one thread at a time.
static ASKED: [Place; PLACES] = [const {
    Place {
        at: AtomicUsize::new(0),
        line: AtomicU32::new(0),
        file: Cell::new(""),
        asked: AtomicU64::new(0),
        waited: AtomicU64::new(0),
    }
}; PLACES];
/// Questions of places that found no room.
static MORE: AtomicU64 = AtomicU64::new(0);
/// Places written out.
const TOLD: usize = 10;

/// The files that asked lately: address of the name, and in the lowest bit whether it is the sharing's.
static FILES: [AtomicUsize; 64] = [const { AtomicUsize::new(0) }; 64];

/// The switch, from the environment on first use.
pub(super) fn mode() -> u32 {
    let now = MODE.load(Relaxed);
    if now != UNREAD {
        return now;
    }
    let mut text = [0u8; 4];
    let n = switches::setting(KEY, &mut text) as usize;
    let mode = super::digit(text.get(..n).unwrap_or(&[]), b'0', b'3', 0);
    MODE.store(mode, Relaxed);
    mode
}

/// The switch is on (its fields are written).
pub(crate) fn requested() -> bool {
    mode() != 0
}

/// The sector whose ships are listed or moved now; 0: those all PCs share.
#[inline]
pub(crate) fn sector() -> u64 {
    SECTOR.load(Relaxed)
}

/// The Move of an owned sector runs and lists its ships.
#[inline]
pub(super) fn is_listing() -> bool {
    LISTING.load(Relaxed)
}

/// The place of a sector's Move among those of its step, for its random words: never 0, the common walk's.
pub(super) fn turn() -> u64 {
    LAST.get().2 + 1
}

/// An owned sector's stations are listed with its ships.
pub(super) fn stations() -> bool {
    mode() == 3
}

/// The helpers for `count` ships.
pub(super) fn helpers(count: u32, most: u32) -> u32 {
    if mode() < 2 || super::goes_without() { 0 } else { (count / SHARE).min(most) }
}

/// `run` is the Move of the sector `key` that this PC moves alone, inside the galaxy's walk: its ships are listed and moved
/// behind it, then its guns and its bullets, and all of it is over when this returns.
pub(crate) fn sector_move(key: u64, run: impl FnOnce()) {
    if mode() == 0 || key == 0 || sector() != 0 || !batch::walks() {
        return run();
    }
    let tick = gate::tick();
    let (step, last, before) = LAST.get();
    LAST.set((tick, key, if (step, last) == (tick, key) { before + 1 } else { 0 }));
    SECTOR.store(key, Relaxed);
    guard::finally(
        || {
            batch::own_open();
            LISTING.store(true, Relaxed);
            guard::finally(run, || LISTING.store(false, Relaxed));
            let count = batch::own_count();
            if count < SHARE {
                FEW.fetch_add(1, Relaxed);
            } else {
                BATCHES.fetch_add(1, Relaxed);
                SIZES[(count.ilog2() as usize).saturating_sub(2).min(SIZES.len() - 1)].fetch_add(1, Relaxed);
            }
            batch::own_run(count >= SHARE);
        },
        || SECTOR.store(0, Relaxed),
    );
}

/// `run`, the Move of an owned sector that is to have no batch.
pub(crate) fn left_alone(run: impl FnOnce()) {
    ALONE.fetch_add(1, Relaxed);
    run();
}

/// `body`, the open batch of an owned sector: until its end the gate asks `answers` for a thread that is not the frame thread.
pub(super) fn asked_for(body: impl FnOnce()) {
    if sector() == 0 {
        return body();
    }
    gate::set_stand_in(Some(answers));
    guard::finally(body, || gate::set_stand_in(None));
}

/// `ask`, a question of the sharing inside X4's lock of a list of numbers: a ship does not wait for its turn there.
pub(crate) fn under_lock<R>(ask: impl FnOnce() -> R) -> R {
    if sector() == 0 { ask() } else { batch::under_lock(ask) }
}

/// Whether the thread that asks from `at` for the frame thread is to hear yes: it has an owned ship and the sharing asks.
fn answers(at: &'static Location<'static>) -> bool {
    if !is_of_sharing(at.file()) {
        return false;
    }
    match batch::take_turn() {
        Turn::NoShip => return false,
        Turn::Had => note(at, false),
        Turn::Waited => note(at, true),
        Turn::Locked => {
            LOCKED.fetch_add(1, Relaxed);
        }
        Turn::Never => {
            OUTSIDE.fetch_add(1, Relaxed);
        }
    }
    true
}

/// Whether `file` is one of the sharing's. Asked many times a ship: the answer is kept by where the name lies.
fn is_of_sharing(file: &'static str) -> bool {
    let name = file.as_ptr() as usize;
    let known = &FILES[(name >> 3) % FILES.len()];
    let word = known.load(Relaxed);
    if word >> 1 == name {
        return word & 1 != 0;
    }
    let is = file.contains(SHARING);
    if is_nowhere(file) {
        NOWHERE.fetch_add(1, Relaxed);
    }
    known.store(name << 1 | usize::from(is), Relaxed);
    is
}

/// See `NOWHERE`.
fn is_nowhere(file: &str) -> bool {
    file.contains("library") && file.ends_with("function.rs")
}

/// A ship that has its turn was asked from `at`; `waited`: it had to wait for it there.
fn note(at: &'static Location<'static>, waited: bool) {
    let key = core::ptr::from_ref(at) as usize;
    for place in &ASKED {
        let there = place.at.load(Acquire);
        if there == 0 {
            place.line.store(at.line(), Relaxed);
            place.file.set(at.file());
            place.at.store(key, Release);
        } else if there != key {
            continue;
        }
        place.asked.fetch_add(1, Relaxed);
        place.waited.fetch_add(waited.into(), Relaxed);
        return;
    }
    MORE.fetch_add(1, Relaxed);
}

/// The last part of a path, without `.rs`.
fn name_of(file: &str) -> &str {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    name.strip_suffix(".rs").unwrap_or(name)
}

/// Fields sown_oh_*: this PC's own numbers.
pub(crate) fn fields(row: &mut Row<'_>) {
    row.uint("sown_oh_mode", mode());
    row.u64("sown_oh_batches", BATCHES.load(Relaxed));
    row.u64("sown_oh_few", FEW.load(Relaxed));
    row.key("sown_oh_sizes");
    for (i, size) in SIZES.iter().enumerate() {
        row.append_text(if i == 0 { "" } else { ":" }).append_u64(size.load(Relaxed));
    }
    row.u64("sown_oh_asked", OUTSIDE.load(Relaxed));
    row.u64("sown_oh_locked", LOCKED.load(Relaxed));
    row.u64("sown_oh_no_place", NOWHERE.load(Relaxed));
    row.u64("sown_oh_alone", ALONE.load(Relaxed));
    batch::own_fields(row);
    if stations::requested() {
        stations::own_fields(row);
    }
    row.u64("sown_oh_more", MORE.load(Relaxed));
    row.key("sown_oh_at");
    let mut told = [usize::MAX; TOLD];
    for n in 0..TOLD {
        let next = (0..PLACES)
            .filter(|i| !told.contains(i) && ASKED[*i].at.load(Acquire) != 0)
            .max_by_key(|&i| (ASKED[i].waited.load(Relaxed), ASKED[i].asked.load(Relaxed)));
        let Some(i) = next else { break };
        told[n] = i;
        let place = &ASKED[i];
        row.append_text(if n == 0 { "" } else { "," }).append_text(name_of(place.file.get()));
        row.append_text(":").append_uint(place.line.load(Relaxed));
        row.append_text(":").append_u64(place.asked.load(Relaxed));
        row.append_text(":").append_u64(place.waited.load(Relaxed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sharing's files are known by their folder, and an answer kept for one name is not another's.
    #[test]
    fn only_the_sharing_takes_the_turn() {
        for _ in 0..2 {
            assert!(is_of_sharing("engine/perf/sector_owner/local.rs"));
            assert!(is_of_sharing("engine\\perf\\sector_owner\\trade\\mod.rs"));
            assert!(!is_of_sharing("engine/determinism/navigation/nav.rs"));
        }
        assert_eq!((name_of("a/b/local.rs"), name_of("a\\b\\mod.rs"), name_of("x")), ("local", "mod", "x"));
    }

    /// A question handed over as a value has lost its place, one inside a closure has it.
    #[test]
    fn a_question_as_a_value_has_no_place() {
        #[track_caller]
        fn place() -> &'static str {
            Location::caller().file()
        }
        fn ask(place: impl FnOnce() -> &'static str) -> &'static str {
            place()
        }
        let inside = ask(|| place().trim_end());
        assert_eq!([is_nowhere(ask(place)), is_nowhere(inside)], [true, false]);
        assert!(inside.ends_with("owned.rs"));
    }

    /// A thread without a ship hears no, whoever asks.
    #[test]
    fn a_thread_without_a_ship_is_not_it() {
        assert!(!answers(Location::caller()));
    }

    /// Off, or outside the galaxy's walk, the Move is X4's.
    #[test]
    fn outside_the_walk_it_only_runs() {
        let mut runs = 0;
        sector_move(7, || runs += 1);
        assert_eq!((runs, sector(), is_listing()), (1, 0, false));
    }
}

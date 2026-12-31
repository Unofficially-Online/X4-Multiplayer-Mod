//! A BOARDING THAT STARTS WHILE ITS SECTOR IS BEING OPENED BEGINS BEHIND THAT. X4's script of a boarding runs on every PC and
//! counts seconds: it sends the ships to let their pods go, and as soon as all marines have left and no pod has said that it is on
//! its way, it takes the pods for landed. While a sector is handed over no script of its ships runs, a new pod's neither.
//! MEASURED (board50-ways, 0550f): the boarding began in step 1,873, twelve pods were made in 1,892 and 1,893, alike on both PCs,
//! and none had said a word when the script went on in 1,913; it found no marine at the hull and ended the boarding in 1,954. The
//! pods hung there to the end of the game with the marines in them. The same in board50-eyes and board53-ways. Without owners
//! (board50-alone, the same ships) all twelve were on the hull 20 s later. Nothing parts by it, so no comparison of two PCs shows
//! it.
//!
//! A boarding does not open its sector before the pods have landed any more (`boarded`), and until then the owner's ships do all
//! that is needed. But when a player flies in just then, or a save or somebody who joins needs all sectors, X4's word that the
//! boarding has started is laid aside on every PC and goes to the same scripts in the step from which the sector is everybody's:
//! whoever boards waits for the rest of a hand-over that is under way in any case. A boarding that is over by then, or whose
//! target is gone, has no start any more. All others start at once, as X4 has it, whoever the owner is.
//! The ships' orders to board are made anew in that step, and what one is given names the boarding by its number: `orders`.
//! `sown_bw_aside`: scripts whose word was laid aside, above 0 says that this acts; `_told`, `_over`, `_most` (the most steps one
//! waited) and `_sum`: all the same on every PC. `_full`: there was no room, the script heard it at once: 0. `_orders`: orders with
//! a boarding this PC wrote down, each PC's own.
//! Not covered: X4 looks at `boarded::MOST` boardings at a time here; one more begins at once. A save of the autosave round
//! (`saves`) written while one waits has the boarding, but not that it has started: loaded, it stands until the player ends it.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::script_event_handler;
use x4::{Address, Cell, Row, gate, lockstep};

use super::events::{self, count};
use super::{Decides, boarded, decides, orders, travel};

/// X4's number of `event_boarding_operation_started`; the boarding is its second value.
const STARTED: u32 = 0x562;
/// See `STARTED`.
const BOARDING: usize = 1;
/// Scripts that wait, at most: X4's script of a boarding asks for this event once, a mod's may do so, too.
const SCRIPTS: usize = 2 * boarded::MOST;
/// Words of one event, at most.
const WORDS: usize = 64;

/// The word one script is to hear.
struct Word {
    /// The number of the boarding; 0: this place is free.
    boarding: Cell<u64>,
    /// The step it came in.
    since: Cell<u64>,
    /// How many of `own` it takes.
    words: Cell<usize>,
    /// The event as `events` writes one down.
    own: [Cell<u32>; WORDS],
}

/// All of them. The same on every PC.
static ASIDE: [Word; SCRIPTS] = [const {
    Word {
        boarding: Cell::new(0),
        since: Cell::new(0),
        words: Cell::new(0),
        own: [const { Cell::new(0) }; WORDS],
    }
}; SCRIPTS];

/// See the head.
static LAID: AtomicU64 = AtomicU64::new(0);
/// See the head.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// See the head.
static OVER: AtomicU64 = AtomicU64::new(0);
/// See the head.
static MOST: AtomicU64 = AtomicU64::new(0);
/// See the head.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See the head.
static FULL: AtomicU64 = AtomicU64::new(0);

/// How it stands with a boarding that has started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    /// It is over, or its target is gone.
    Over,
    /// The sector its target is in is being opened.
    Waits,
    /// It goes on now.
    Now,
}

/// See `Start`: `place` as `boarded::place` has it; `is_opened`, whether that sector, which has an owner, is wanted by all.
pub(super) fn start(
    place: Option<u64>,
    decides: impl FnOnce(u64) -> Decides,
    is_opened: impl FnOnce(u64) -> bool,
) -> Start {
    match place {
        None => Start::Over,
        Some(key) if key != 0 && decides(key) != Decides::Everyone && is_opened(key) => Start::Waits,
        Some(_) => Start::Now,
    }
}

/// Another session begins.
pub(super) fn forget() {
    ASIDE.iter().for_each(|own| own.boarding.set(0));
    [&LAID, &TOLD, &OVER, &MOST, &SUM, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// X4 is about to tell the mission script `script` that a boarding has started. True: it hears that later.
pub(super) fn lays_aside(script: Address) -> bool {
    if script.offset(script_event_handler::EVENT_ID).read::<u32>() != Some(STARTED) {
        return false;
    }
    let boarding = events::boarding_in(script, BOARDING).filter(|&own| boarded::is_looked_at(own));
    let Some(boarding) = boarding else { return false };
    if start(boarded::place(boarding), decides, travel::is_opened) != Start::Waits {
        return false;
    }
    let free = ASIDE.iter().find(|own| own.boarding.get() == 0);
    let Some((own, words)) = free.and_then(|own| Some((own, events::written(&own.own, script)?))) else {
        count(&FULL);
        return false;
    };
    own.words.set(words);
    own.since.set(gate::tick());
    own.boarding.set(boarding);
    count(&LAID);
    true
}

/// Every PC after each step, behind the hand-overs: whose sector is everybody's, or is not opened after all, starts.
pub(super) fn go() {
    for own in ASIDE.iter().filter(|own| own.boarding.get() != 0) {
        match start(boarded::place(own.boarding.get()), decides, travel::is_opened) {
            Start::Waits => {}
            Start::Over => {
                own.boarding.set(0);
                count(&OVER);
            }
            Start::Now => tell(own),
        }
    }
}

/// `own` goes to its script.
fn tell(own: &Word) {
    let waited = gate::tick().saturating_sub(own.since.get());
    MOST.fetch_max(waited, Relaxed);
    let boarding = own.boarding.get();
    own.boarding.set(0);
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), boarding, waited, 0, 0), Relaxed);
    count(&TOLD);
    let mut bytes = [0; WORDS * size_of::<u32>()];
    let words = own.own.get(1..own.words.get()).unwrap_or_default();
    for (to, word) in bytes.chunks_exact_mut(size_of::<u32>()).zip(words) {
        to.copy_from_slice(&word.get().to_le_bytes());
    }
    travel::between_steps(|| events::tell_event(&bytes[..size_of_val(words)]));
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn young_fields(row: &mut Row<'_>) {
    row.u64("sown_bw_aside", LAID.load(Relaxed));
    row.u64("sown_bw_told", TOLD.load(Relaxed));
    row.u64("sown_bw_over", OVER.load(Relaxed));
    row.u64("sown_bw_most", MOST.load(Relaxed));
    row.hex_u64("sown_bw_sum", SUM.load(Relaxed));
    row.u64("sown_bw_full", FULL.load(Relaxed));
    row.u64("sown_bw_orders", orders::boardings());
}

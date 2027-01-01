//! WHO WAITS FOR A SECTOR WAITS FOR NO SAVE, AND THE REST OF THE GALAXY DOES NOT WAIT FOR THEM (row 624).
//! MEASURED (r60on-dayCr-0595w28-1, both logs): bdb48, PC 1's, was handed over in 16,216 and stood shut until 22,176, and from 17,409 to
//! 22,043 no sector had a turn but one on its way home. Four things waited for each other:
//! - bdb48 could not open, for a ship in it wanted to leave (`travel::may_open`): player 1's own, sent to 98fcb in 17,340;
//! - that one could not go before 98fcb, PC 2's, was handed over (`borders`);
//! - PC 2 held that back (`saves::holds`, `sown_sa_held` up by one in each of 4,671 steps): an autosave was due since 16,010, and it had
//!   said its last word for it, by which it ends nobody's scripts any more until the save is made;
//! - the save waited until everybody had begun, and 606 people of bdb48 had not.
//! It went on when the save's own patience was over, after 6,000 steps: it was made with these 606 without a script, and bdb48 opened
//! loud on a look 3,700 steps old, in the step the game parted.
//!
//! So a PC that would hold back a sector somebody waits for says so, by a record: in its step every PC takes back what was said for the
//! save so far (`saves::takes_back`), and all say it anew. The PC whose sector is waited for does not say its last word before that one is
//! everybody's (`travel::awaits_own`). The arrival goes one record's way later than without a save, the save comes behind it and is whole.
//! Not where it can be made in that very step: then it is made at once, and the hand-over goes behind it, as before; while it is held
//! all the same that PC says it again every `ASKS_AGAIN` steps. A resync's save knows no such words (`travel::is_closed`).
//! AND OTHER TURNS REST FOR `RESTS` STEPS IN A ROW AT MOST. While a player waits for a sector its owner begins nothing else (`awaited`).
//! The player stands for 127 to 242 steps then, and the owner works for that sector for longer, until it is everybody's: MEASURED by
//! share-audit (six whole hours on x4-pool26, `sown_aw_steps`), 280 to 651 steps in every plan A, 591 to 951 in one of plan C. What takes
//! longer than `RESTS` does not wait for the line alone, and the others go on beside it (`travel::others_rest`). The sector that is
//! waited for stays quick all the time (`travel::is_quick_now`): its share of each step and the size of its records are as before.
//! In the game above two PCs rested for 4,700 steps, and a sector that PC 1 had just got was not read.
//! NOT COVERED: words taken back while the save is being made, when one more person has just come into a sector.
//!
//! In `PERF_NEXT`. The same on every PC: `sown_wf_back`, how often words were taken back, above 0 the first half stands; `sown_wf_none`,
//! goal below 650: the most steps in a row in which no turn of any sector was done, while some had owners. Each PC's own: `sown_wf_rests`,
//! the most steps in a row other turns rested for one that is waited for; `sown_wf_on`, steps in which they went on all the same: above
//! 0 the second half stands. `X4MP_WAITS_FIRST=0`, the same on every PC: all as before, for the red twin of a test; `sown_sa_held`
//! says there how long one was held back.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, net};

use super::events::count;
use super::turns::steps_in_a_row;

/// See the head of this file.
const SWITCH: &CStr = c"X4MP_WAITS_FIRST";
/// So many steps in a row others rest for a sector that is waited for.
pub(super) const RESTS: u64 = 600;
/// So many steps lie between two records that say the same: longer than one was under way so far, 115 at most.
const ASKS_AGAIN: u64 = 120;

/// It is not `0`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// The step this PC said last that it holds back a sector somebody waits for, 0: never.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// The first and the last of the steps in a row in which this PC had a sector somebody waits for.
static RUN: Cell<[u64; 2]> = Cell::new([0; 2]);
/// The step of the last turn that was done, or the last one in which no sector had an owner; 0: none yet.
static LAST_TURN: AtomicU64 = AtomicU64::new(0);

/// See `sown_wf_back`,
static BACK: AtomicU64 = AtomicU64::new(0);
/// `sown_wf_none`,
static NONE: AtomicU64 = AtomicU64::new(0);
/// `sown_wf_rests`
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// and `sown_wf_on`.
static ON: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let mut text = [0; 4];
    let length = net::environment_variable(SWITCH, &mut text);
    IS_ON.store(!(length == 1 && text[0] == b'0'), Relaxed);
    RUN.set([0; 2]);
    [&ASKED, &LAST_TURN, &BACK, &NONE, &LONGEST, &ON].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_wf_back", BACK.load(Relaxed)).u64("sown_wf_none", NONE.load(Relaxed));
    row.u64("sown_wf_rests", LONGEST.load(Relaxed)).u64("sown_wf_on", ON.load(Relaxed));
}

/// This stands.
pub(super) fn is_on() -> bool {
    IS_ON.load(Relaxed)
}

/// This PC holds a sector somebody waits for back in step `tick`: `say` tells it, unless it was told some steps ago.
pub(super) fn holds_one(tick: u64, say: impl FnOnce() -> bool) {
    if is_on() && is_due(ASKED.load(Relaxed), tick) && say() {
        ASKED.store(tick, Relaxed);
    }
}

/// It is time to say it in step `tick`, when it was said in step `asked` last, 0: never.
pub(super) const fn is_due(asked: u64, tick: u64) -> bool {
    asked == 0 || tick >= asked + ASKS_AGAIN
}

/// Every PC in the same step: words for the save are taken back.
pub(super) fn are_back() {
    count(&BACK);
}

/// This PC after step `tick`: one of its sectors `is_awaited`. Whether all others rest for it.
pub(super) fn rest(tick: u64, is_awaited: bool) -> bool {
    if !is_awaited {
        return false;
    }
    let run = steps_in_a_row(RUN.get(), tick);
    RUN.set(run);
    let rests = may_rest(run) || !is_on();
    if rests {
        LONGEST.fetch_max(run[1] - run[0] + 1, Relaxed);
    } else {
        count(&ON);
    }
    rests
}

/// Others rest still, when one is waited for in all steps of `run`, its first and its last.
pub(super) const fn may_rest(run: [u64; 2]) -> bool {
    run[1] - run[0] < RESTS
}

/// Every PC after step `tick`: some sector `has_owner`, and a turn was done in it or not (`is_done`).
pub(super) fn turns_go(tick: u64, has_owner: bool, is_done: bool) {
    if is_done || !has_owner || LAST_TURN.load(Relaxed) == 0 {
        LAST_TURN.store(tick, Relaxed);
    }
    NONE.fetch_max(tick.saturating_sub(LAST_TURN.load(Relaxed)), Relaxed);
}

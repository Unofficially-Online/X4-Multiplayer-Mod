//! A ROCK THAT GOES BACK BETWEEN THE ANSWER AND ITS RECORD (row 622).
//! A look finds a rock of a field on a PC that does not own the sector, and its owner asks for it by its name. That PC tells it, and every
//! PC that lacks it makes it in the record's step (`region_things`). Some steps lie between the two, and X4 may put the rock back into
//! its field in them, where nobody there holds it or sees it any more. The PC that told it made none: it had had it. So the rock had
//! changed sides and stood on the owner's PC alone.
//! MEASURED (row 622, r60on-dayCr-0595w27-1, both logs, read by a second reader): X4 made ffffff81ff8a718c on PC 1 alone in 7,417, in bdb48,
//! player 2's. The look in the row of 7,460 found it, PC 1 answered, and in the row of 7,520 PC 2 had made it and PC 1 had put its own
//! back. Six looks found it at its owner then, and nobody told it: he may tell once more what was told before, but he had asked for
//! this one a short while ago, and one note stood for both (READING). Only his last word brought it (`last_word`), in the row of 8,240,
//! and the look behind that was the last round there is: what drifts was otherwise still, and the sector opened as unlike.
//!
//! SO WHO ANSWERS MAKES IT, TOO, when it has the rock no more in the record's step. All have it then, and all hold it for the same time
//! (`salvage::keeps`). Not what broke meanwhile, for that no PC makes (`broken_since`), nor what goes by no place. AND THAT HE ASKED FOR A ROCK
//! IS NO REASON ANY MORE NOT TO TELL IT: each has a note of its own (`region_things::is_first`), and each goes once in so many steps.
//! In `PERF_NEXT`, each PC's own: `sown_ak_anew`, rocks this PC made that it had told as an answer, and `sown_ak_last`, the last one, above 0
//! THE CASE CAME AND THIS STANDS; `sown_ak_again`, rocks their owner told once more though he had asked for them: this stands, too.
//! `X4MP_ANSWERED_ROCKS=0`, the same on every PC, for the red game: both as before. `X4MP_TEST_ANSWERS_GO=n`, tests only: n rocks this PC
//! tells as an answer go back into their field in that step. `sown_ak_test` counts them.
//! NOT COVERED: a rock its owner told and that goes back before the record: he watches those, and says that they are gone.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::events::count;
use super::turns;

/// The switch.
const SWITCH: &CStr = c"X4MP_ANSWERED_ROCKS";
/// The test's.
const TEST: &CStr = c"X4MP_TEST_ANSWERS_GO";
/// In the note that a thing was told once more, beside its key: no key has the upper half of its first digit so (`telling`).
const TOLD: u64 = 1 << 62;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `TEST`.
static TO_GO: AtomicU64 = AtomicU64::new(0);
/// See the head.
static ANEW: AtomicU64 = AtomicU64::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static AGAIN: AtomicU64 = AtomicU64::new(0);
static WENT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    [&ANEW, &LAST, &AGAIN, &WENT].into_iter().for_each(|own| own.store(0, Relaxed));
    IS_ON.store(turns::number(SWITCH) != Some(0), Relaxed);
    TO_GO.store(turns::number(TEST).unwrap_or(0), Relaxed);
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ak_anew", ANEW.load(Relaxed)).hex_u64("sown_ak_last", LAST.load(Relaxed));
    row.u64("sown_ak_again", AGAIN.load(Relaxed)).u64("sown_ak_test", WENT.load(Relaxed));
}

/// A PC makes what a record told and it lacks. Whoever told it (`is_own`) had it, but for an answer (`is_theirs`: it lies where another
/// PC works things out) about what goes by its place (`is_rocks`): that one may have gone back.
pub(super) const fn makes(is_own: bool, is_theirs: bool, is_rocks: bool) -> bool {
    !is_own || is_theirs && is_rocks
}

/// See `makes`, as the switch has it.
pub(super) fn is_to_make(is_own: bool, is_theirs: bool, is_rocks: bool) -> bool {
    makes(is_own, is_theirs && IS_ON.load(Relaxed), is_rocks)
}

/// This PC made the rock with the key `key`, which it had told itself.
pub(super) fn made(key: u64) {
    count(&ANEW);
    LAST.store(key, Relaxed);
}

/// What the note says that the thing with the key `key` was told once more by: not its key, which says that it was asked for.
pub(super) const fn telling(key: u64) -> u64 {
    key ^ TOLD
}

/// See `telling`, as the switch has it.
pub(super) fn note_of(key: u64) -> u64 {
    if IS_ON.load(Relaxed) { telling(key) } else { key }
}

/// The owner told a thing once more. `was_asked`: he had asked for it a short while ago.
pub(super) fn told_again(was_asked: bool) {
    AGAIN.fetch_add(was_asked.into(), Relaxed);
}

/// This PC has told a rock as an answer: a test has X4 put it back now (`goes`), which says whether it did.
pub(super) fn by_test(goes: impl FnOnce() -> bool) {
    if TO_GO.load(Relaxed) != 0 && goes() {
        TO_GO.fetch_sub(1, Relaxed);
        count(&WENT);
    }
}

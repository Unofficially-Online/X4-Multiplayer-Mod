//! Nobody owns a sector any longer and a save is due: is all that was told before done? A record is done some steps after it
//! was told, and how many nobody knows: 5 on a line that is free, 100 were MEASURED at a resync's end (s71-busy). 60 steps
//! were waited for: 9 seconds of that resync, and too few for the longest record.
//! So each PC says it. What a PC tells is done in the order it told it, on every PC alike. When its word is done all it told
//! before is. What was done meanwhile may have made another PC tell something; so all say it `ROUNDS` times, each time when
//! the last time is done for everybody.
//!
//! A PC that joins hears none of the words said before the save it loads, so all begin anew then (`joiners`); it says its
//! own once it plays, for nothing it tells before that arrives.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::joiners;
use super::records::{self, Numbers};
use crate::determinism::attention::view_points::{PLAYERS_MAX, local_slot_now};

/// So often each PC says it.
const ROUNDS: u64 = 2;

/// Who has said it how often.
pub(super) struct Words {
    /// They are about this step, since which no sector has an owner; 0: some have.
    since: AtomicU64,
    /// This PC has told so many,
    told: AtomicU64,
    /// and so many of each slot's are done: the same on every PC.
    done: [AtomicU64; PLAYERS_MAX],
}

impl Words {
    /// None.
    pub(super) const fn new() -> Self {
        Self {
            since: AtomicU64::new(0),
            told: AtomicU64::new(0),
            done: [const { AtomicU64::new(0) }; PLAYERS_MAX],
        }
    }

    /// From now on they are about `since`.
    pub(super) fn are_about(&self, since: u64) {
        if self.since.swap(since, Relaxed) != since {
            self.told.store(0, Relaxed);
            self.done.iter().for_each(|done| done.store(0, Relaxed));
        }
    }

    /// The step they are about.
    pub(super) fn about(&self) -> u64 {
        self.since.load(Relaxed)
    }

    /// They are about `since`, and about something.
    pub(super) fn is_about(&self, since: u64) -> bool {
        since != 0 && self.about() == since
    }

    /// The word of `slot` about `since` is done.
    pub(super) fn hear(&self, slot: u32, since: u64) {
        let done = (slot as usize).checked_sub(1).and_then(|at| self.done.get(at));
        if let Some(done) = done.filter(|_| since != 0 && self.since.load(Relaxed) == since) {
            done.fetch_add(1, Relaxed);
        }
    }

    /// So often everybody `there` (bit slot - 1) has said it.
    pub(super) fn rounds(&self, there: u32) -> u64 {
        let plays = self.done.iter().enumerate().filter(|&(at, _)| there >> at & 1 == 1);
        plays.map(|(_, done)| done.load(Relaxed)).min().unwrap_or(0)
    }

    /// This PC's next one is due: `tell` it about the step.
    pub(super) fn say(&self, there: u32, tell: impl FnOnce(u64) -> bool) {
        let (since, told) = (self.since.load(Relaxed), self.told.load(Relaxed));
        // (More may be done than were told: one said before all began anew.)
        if since != 0 && told < ROUNDS && told <= self.rounds(there) && tell(since) {
            self.told.store(told + 1, Relaxed);
        }
    }

    /// This PC has told its last one.
    pub(super) fn has_told_all(&self) -> bool {
        self.told.load(Relaxed) >= ROUNDS
    }

    /// All that was told before the step is done, and what that made anybody tell.
    pub(super) fn are_said(&self, there: u32) -> bool {
        self.since.load(Relaxed) != 0 && self.rounds(there) >= ROUNDS
    }
}

/// This session's.
static WORDS: Words = Words::new();
/// Steps from the last hand-over to the last word, the last time.
static TOOK: AtomicU64 = AtomicU64::new(0);
/// Times a save was made though somebody had not said it, for the time was up: 0 is right, the same on every PC;
static UNSAID: AtomicU64 = AtomicU64::new(0);
/// and what the last one was about, as `Words::since`.
static UNSAID_ABOUT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    WORDS.are_about(0);
    TOOK.store(0, Relaxed);
    UNSAID_ABOUT.store(0, Relaxed);
}

/// Every PC that plays, in the same step: whoever joins loads what is here now, and has heard no word.
pub(super) fn anew() {
    WORDS.are_about(0);
}

/// Every PC after step `tick`: no sector has an owner since `since` (0: some have), and somebody plays in the slots `there`.
pub(super) fn go(tick: u64, since: u64, there: u32) {
    let was_said = are_said(there);
    WORDS.are_about(since);
    if !was_said && are_said(there) {
        TOOK.store(tick - since, Relaxed);
    }
    if there.checked_shr(local_slot_now().wrapping_sub(1)).is_some_and(|own| own & 1 == 1) {
        let words = |since| [since, 0, 0, 0, 0, 0, 0, 0];
        WORDS.say(there, |since| records::free() > 0 && records::tell(records::SETTLED, &words(since)));
    }
}

/// A PC's word (`records::Door::go`), or one about a join.
pub(super) fn hears(slot: u32, _kind: u8, numbers: &Numbers) {
    match numbers[1] {
        0 => WORDS.hear(slot, numbers[0]),
        _ => joiners::hears(slot, numbers),
    }
}

/// Everybody `there` has said it.
pub(super) fn are_said(there: u32) -> bool {
    WORDS.are_said(there)
}

/// The save about `since` goes on without a word that is missing. It is asked for more than once, and counted once.
pub(super) fn goes_unsaid(since: u64) {
    if UNSAID_ABOUT.swap(since, Relaxed) != since {
        UNSAID.fetch_add(1, Relaxed);
    }
}

/// The part of the row of places: see `UNSAID`.
pub(super) fn more_fields(row: &mut Row<'_>) {
    row.u64("sown_tr_unsaid", UNSAID.load(Relaxed));
}

/// The part of the status row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tr_settled", TOOK.load(Relaxed));
}

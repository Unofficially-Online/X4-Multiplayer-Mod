//! HOW OFTEN A SECTOR GOES TO AND FRO: it gets an owner, and soon behind that it is everybody's again.
//! Who circles in front of a gate is about to go through it again and again (`reach`): what lies behind it, one cluster further than
//! another player, is opened each time, and gets its owner again `travel::STAYS` steps after the last look that saw them come. The
//! people of the sector have no orders while all look whether it is equal, so one who circles could keep them standing.
//! The owner wants that looked at (27 Dec); no game had shown it yet.
//! SO A SECTOR THAT WAS SOON EVERYBODY'S AGAIN STAYS SO FOR LONGER (`stays`): twice as long as before each time, eight times at
//! most. Who comes back once a minute costs three hand-overs then, not one a minute; who comes once costs what it always did. It is
//! forgotten when the sector was its owner's for longer, and when somebody joins.
//! - `sown_tf_begun`: hand-overs this PC began. All PCs' together less `sown_tr_handed` are given up, or under way still.
//! - `sown_tf_again`: sectors that were everybody's again within `SOON` steps after they had got their owner, `_most` how often the
//!   one with the most, and `_soonest` the fewest steps between the two: the same on every PC. Goal: no more than a few a game.
//! - `sown_tf_longer`: sectors that got an owner after such a longer stay had run out, and `_longest` the longest, in steps from the
//!   last player near: the same on every PC. Not those that only one player had been near, who gets them at once.
//! - `sown_tf_held`: for how many steps the people of the sectors this PC handed over had no orders, all added up, from the step in
//!   which the last of them were told to the opening, and `_held_longest` the longest. They begin some at a time behind that.
//!
//! A resync hands all over at once, and is not counted.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::Row;

use super::events::count;
use super::plan::NAMED_MAX;
use super::travel::STAYS;

/// So many steps, three minutes, after it got its owner a sector is everybody's again soon.
const SOON: u64 = 3600;
/// So often its stay is doubled, at most: six minutes, longer than any way round a gate.
const LOOPS_MOST: u64 = 3;

/// The step in which the sector at this place in the plan got its owner last; 0: it has not since the session's begin or a join.
static GIVEN_AT: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// How often it was everybody's again soon.
static TIMES: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// The same since it was its owner's for longer than that.
static LOOPS: [AtomicU64; NAMED_MAX] = [const { AtomicU64::new(0) }; NAMED_MAX];
/// See above.
static BEGUN: AtomicU64 = AtomicU64::new(0);
static AGAIN: AtomicU64 = AtomicU64::new(0);
static MOST: AtomicU64 = AtomicU64::new(0);
static SOONEST: AtomicU64 = AtomicU64::new(u64::MAX);
static LONGER: AtomicU64 = AtomicU64::new(0);
static LONGEST: AtomicU64 = AtomicU64::new(0);
static HELD: AtomicU64 = AtomicU64::new(0);
static HELD_LONGEST: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    look_anew();
    [&BEGUN, &AGAIN, &MOST, &LONGER, &LONGEST, &HELD, &HELD_LONGEST]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
    SOONEST.store(u64::MAX, Relaxed);
}

/// See `travel::look_anew`: who joined has not seen what was before.
pub(super) fn look_anew() {
    GIVEN_AT.iter().chain(&TIMES).chain(&LOOPS).for_each(|own| own.store(0, Relaxed));
}

/// This PC begins to hand a sector over.
pub(super) fn begins() {
    count(&BEGUN);
}

/// Every PC in step `tick`: the sector at `place`, which nobody was near `since`, gets an owner.
pub(super) fn given(place: usize, since: u64, tick: u64) {
    let waited = if since == 0 { 0 } else { tick.saturating_sub(since) };
    if was_longer(waited, stays(place)) {
        count(&LONGER);
        LONGEST.fetch_max(waited, Relaxed);
    }
    GIVEN_AT[place].store(tick, Relaxed);
}

/// Every PC in step `tick`: the sector at `place` is everybody's.
pub(super) fn opens(place: usize, tick: u64) {
    let since = GIVEN_AT[place].swap(0, Relaxed);
    let Some(steps) = steps_to(since, tick) else {
        if since != 0 {
            LOOPS[place].store(0, Relaxed);
        }
        return;
    };
    count(&AGAIN);
    count(&LOOPS[place]);
    MOST.fetch_max(TIMES[place].fetch_add(1, Relaxed) + 1, Relaxed);
    SOONEST.fetch_min(steps, Relaxed);
}

/// So many steps the sector at `place` stays nobody's after the last player near it, where two were: the same on every PC.
pub(super) fn stays(place: usize) -> u64 {
    longer(LOOPS[place].load(Relaxed))
}

/// The same for a sector that was everybody's again soon `loops` times on end.
pub(super) fn longer(loops: u64) -> u64 {
    STAYS << loops.min(LOOPS_MOST)
}

/// A sector that `waited` so many steps for its owner did so because it `stays` for longer than others.
pub(super) const fn was_longer(waited: u64, stays: u64) -> bool {
    stays > STAYS && waited >= stays
}

/// The owner in step `tick`: a sector of this PC is everybody's, whose last people were told in step `told` (0: it had none).
pub(super) fn held(told: u64, tick: u64) {
    if told != 0 {
        let steps = tick.saturating_sub(told);
        HELD.fetch_add(steps, Relaxed);
        HELD_LONGEST.fetch_max(steps, Relaxed);
    }
}

/// How many steps lie between the step `given` (0: none) and `now`. None: more than `SOON`.
pub(super) fn steps_to(given: u64, now: u64) -> Option<u64> {
    now.checked_sub(given).filter(|&steps| given != 0 && steps <= SOON)
}

/// The part of the `PERF_LATEST` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_tf_begun", BEGUN.load(Relaxed));
    row.u64("sown_tf_again", AGAIN.load(Relaxed));
    row.u64("sown_tf_most", MOST.load(Relaxed));
    row.u64("sown_tf_soonest", Some(SOONEST.load(Relaxed)).filter(|&least| least != u64::MAX).unwrap_or(0));
    row.u64("sown_tf_longer", LONGER.load(Relaxed));
    row.u64("sown_tf_longest", LONGEST.load(Relaxed));
    row.u64("sown_tf_held", HELD.load(Relaxed));
    row.u64("sown_tf_held_longest", HELD_LONGEST.load(Relaxed));
}

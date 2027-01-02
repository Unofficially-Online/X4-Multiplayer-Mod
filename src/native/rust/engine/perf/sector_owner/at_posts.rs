//! WHOEVER HOLDS A POST AND HAS NO SCRIPT LIES IDLE FOR GOOD. X4 starts the script of a manager, a defence officer, an engineer or a
//! ship trader once, when they get the post, and nobody in a loaded game: a save says who has one. A save made while sectors were
//! handed over lacks those whose people waited to begin again (`last_save`). MEASURED (the public server's world, 37 saves): up to
//! 1 January 2027, 10:09 PM, none of 1,545 build storages had a manager without a script; behind three Resyncs whose sectors were not
//! through in time (WARN SECTOR_SAVES not_whole) 393, 925 and 1,025 had, and so had two thirds of all station managers, defence
//! officers and engineers. They stayed without in every game that went on from there: no trade by these stations, and a player's
//! confirmed plans waited for ever, for the storage's manager carries them out.
//! And sharing carried it on (READING): an owner told such a person as one who does nothing, so nobody began at the hand-over or
//! the crossing, and a copy whose person did work lost the script for a save. Both PCs were alike in it, so no look saw it.
//!
//! Now X4's own rule says who needs which script: by what has the post, and by the post (`pilot::due`).
//! - `told`: the owner tells that script where somebody has none. So a hand-over, a crossing and the word before a save begin them.
//! - `came`: so does a sector that opens, or whose owner has left, with those nobody has told.
//! - THE REPAIR (`step`): in the first steps in which sectors may have owners, before the first one gets one, every PC looks
//!   through the whole world, some sectors a step, and whoever has no script begins with all others who wait (`travel`): the same
//!   people in the same steps on every PC. No sector gets an owner while somebody in it waits. Behind a join all look once more.
//!   It goes through the world twice: first for the pilots, but for a ship a player flies and the smallest ones, which others send
//!   out. When these have begun, for all other posts: a crew begins only where its pilot has a script. X4 starts no pilot who
//!   has nothing to do, so some are found at every load.
//! A save that could not wait any longer for its sectors (an autosave after 6,000 steps; MEASURED, r60on-dayCr-0595w28-1: 131 people of
//! two sectors without a script in both PCs' saves) is made all the same: whoever loads it has them begin.
//! In `PERF_NOW`, the same on every PC: `sown_idle_pilots`, pilots without a script the repair found, `sown_idle_found`, others, `_sum`, made
//! of who these are, `_at`, the step it was through, `_left`, others X4 has none for, or whose ship's pilot has none. Each PC's own:
//! `sown_idle_told` and `sown_idle_came`, how often the other two began somebody; above 0 behind a repair somebody has lost a script
//! in this very round, and that is a fault of its own.
//! `X4MP_POSTS_BEGIN=0`, the host's: as before, for the red game. `X4MP_TEST_IDLE=1`, a test's, the same on every PC: every other person
//! at a post, no pilot, loses the script right before the repair looks.
//! Not covered: a game whose sectors are not shared; X4's trade computer, whose script we do not begin anywhere.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::{Address, Row, lockstep, net};

use super::PLAN;
use super::events::count;
use super::pilot::{self, Work, Works};
use super::travel;

/// See the head.
const SWITCH: &CStr = c"X4MP_POSTS_BEGIN";
/// See the head.
const TEST: &CStr = c"X4MP_TEST_IDLE";
/// Objects of the plan looked at in one step, at most, but one sector at least.
const OBJECTS_EACH: u64 = 16_384;

/// Whom the repair looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whom {
    /// The pilots of ships,
    Pilots,
    /// or everybody else at a post.
    Others,
}

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `TEST`.
static IS_TEST: AtomicBool = AtomicBool::new(false);
/// The place in the plan the repair looks at next, the second time with as many more. The same on every PC, as all behind it but for
/// the last two.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// The repair looks, or those it found have yet to begin. The same on every PC, also on one that joined since the start: the counts
/// below are not.
static MENDS: AtomicBool = AtomicBool::new(false);
/// Pilots without a script,
static PILOTS: AtomicU64 = AtomicU64::new(0);
/// others,
static FOUND: AtomicU64 = AtomicU64::new(0);
/// one number made of all,
static SUM: AtomicU64 = AtomicU64::new(0);
/// the step the repair was through,
static AT: AtomicU64 = AtomicU64::new(0);
/// and people without a script X4 has none for.
static LEFT: AtomicU64 = AtomicU64::new(0);
/// How often an owner told a script in place of none,
static TOLD: AtomicU64 = AtomicU64::new(0);
/// and how often somebody began whom nobody had told.
static CAME: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    again();
    [&PILOTS, &FOUND, &SUM, &AT, &LEFT, &TOLD, &CAME].into_iter().for_each(|own| own.store(0, Relaxed));
    let set = |switch: &CStr, to: &[u8]| {
        let mut text = [0u8; 2];
        let length = net::environment_variable(switch, &mut text) as usize;
        text.get(..length) == Some(to)
    };
    IS_ON.store(!set(SWITCH, b"0"), Relaxed);
    IS_TEST.store(set(TEST, b"1"), Relaxed);
}

/// Every PC in the same step: the repair looks once more.
pub(super) fn again() {
    NEXT.store(0, Relaxed);
    MENDS.store(false, Relaxed);
}

/// What `person` at a post of `object` is to do: what they do, and X4's own script where they have none.
fn due(object: Address, person: Address, works: &Works, counts: &AtomicU64) -> Work {
    let work = works.of(person);
    if work != Work::None || !IS_ON.load(Relaxed) {
        return work;
    }
    pilot::due(object, person, works).map_or(work, |script| {
        count(counts);
        Work::Script(script)
    })
}

/// The owner: what it tells of `person` at a post of `object`, no pilot. See the head.
pub(super) fn told(object: Address, person: Address, works: &Works) -> Work {
    due(object, person, works, &TOLD)
}

/// Every PC: what `person` is to begin whom no record has named, as the sector opens. See the head.
pub(super) fn came(object: Address, person: Address, works: &Works) -> Work {
    due(object, person, works, &CAME)
}

/// Every PC after every step in which sectors may have owners, before one gets some. True: the repair is through.
pub(super) fn step(tick: u64) -> bool {
    let (next, all) = (NEXT.load(Relaxed), PLAN.count());
    if next >= 2 * all || !IS_ON.load(Relaxed) && !IS_TEST.load(Relaxed) {
        MENDS.fetch_and(travel::somebody_waits(), Relaxed);
        return true;
    }
    MENDS.store(true, Relaxed);
    if next == all && travel::somebody_waits() {
        return false; // the pilots begin first
    }
    let whom = if next < all { Whom::Pilots } else { Whom::Others };
    let from = next % all;
    let to = until(from, all, |place| PLAN.objects(place));
    travel::begins_idle(from..to, whom, IS_TEST.load(Relaxed), IS_ON.load(Relaxed));
    NEXT.store(next - from + to, Relaxed);
    let is_through = next - from + to == 2 * all;
    if is_through {
        AT.store(tick, Relaxed);
    }
    is_through
}

/// See `MENDS`.
pub(super) fn mends() -> bool {
    MENDS.load(Relaxed)
}

/// The place behind the last one to look at in this step, of `all`, when `from` is the next one.
pub(super) fn until(from: usize, all: usize, objects: impl Fn(usize) -> u64) -> usize {
    let mut sum = 0;
    let fits = |&place: &usize| {
        sum += objects(place);
        place == from || sum <= OBJECTS_EACH
    };
    from + (from..all).take_while(fits).count()
}

/// The repair found a pilot without a script.
pub(super) fn found_pilot() {
    count(&PILOTS);
}

/// The repair found somebody else at the post `post` of the object `key` without one, and they `begin`, or X4 has none for them.
pub(super) fn found(key: u64, post: u32, begins: bool) {
    if !begins {
        return count(&LEFT);
    }
    count(&FOUND);
    SUM.fetch_add(lockstep::mix(key ^ u64::from(post) << 48), Relaxed);
}

/// A test takes the script of somebody at the post `post` of the object `key`.
pub(super) const fn is_tests(key: u64, post: u32) -> bool {
    lockstep::mix(key ^ (post as u64) << 48) & 1 == 1
}

/// The part of the `PERF_NOW` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_idle_pilots", PILOTS.load(Relaxed));
    row.u64("sown_idle_found", FOUND.load(Relaxed)).hex_u64("sown_idle_sum", SUM.load(Relaxed));
    row.u64("sown_idle_at", AT.load(Relaxed));
    row.u64("sown_idle_left", LEFT.load(Relaxed)).u64("sown_idle_told", TOLD.load(Relaxed));
    row.u64("sown_idle_came", CAME.load(Relaxed));
}

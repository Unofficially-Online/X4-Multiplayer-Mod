//! NO SECTOR OPENS AS UNLIKE ON AN OLD LOOK (row 623).
//! A sector that is handed over opens when a look finds it the same on every PC, or when its rounds or the owner's patience are over
//! (`equal`), and it waits for more than that: for a ship that wants to leave it, for a player's landing (`travel::may_open`). When all
//! marks are the same an old look opens nothing (`equal::is_aged`). One that was otherwise did, however long that had taken.
//! MEASURED (row 623, r60on-dayCr-0595w28-1, both logs): bdb48 was handed over in 16,216, as player 2 came. In the looks of 16,820 to
//! 17,360 the fighting drone 8021593cbe322974 was otherwise, and player 2 had left by 18,080. The last look was of 18,440. Player 2 came
//! back by 22,100, and in 22,176 the sector opened as unlike without another look, 3,700 steps behind the last one. In that step the
//! same drone stood 12 mm aside, and the game parted. Why it stood shut for so long is another row (624).
//!
//! SO ALL LOOK ONCE MORE. When the owner is about to open a sector as unlike, and may, and his last look is more than `OLD` steps old, every
//! PC begins with its looks anew in the step of one record, which is that of a look: round 1, with the guns of the stations and what is
//! hurt, his patience and his last words with it. What the sector had of whole turns stays as it was: it gets none more for that, and
//! a round puts what any round puts. ONCE in a stand, and with an end of its own: `MOST` steps behind that, and `EACH_WORD` more for each
//! last word, the rounds are over whatever they have put, and the sector opens as before, as unlike when it is, which `sown_eq_loud`
//! counts. At 30 steps a second that is 40 seconds, 53 with both words.
//! WHO WAITS FOR THAT: nobody is kept out. A player comes in with the step behind the hand-over, or at once into a sector that flies
//! (`flies`), and flies there all the time, as in the first rounds. What waits for the opening is what waited before: the people
//! there begin nothing new. A resync goes past all this (`travel::hurries`).
//! In `PERF_NEXT`: `sown_fz_begun`, sectors whose looks began anew, and `sown_fz_sum`, which and when: the same on every PC, and above 0
//! THE CASE CAME AND THIS STANDS; `sown_fz_longest`, the most steps from there to the opening, the same on every PC. The owner's own:
//! `sown_fz_age`, the oldest look one of his sectors was to be opened by as unlike; `sown_fz_old`, those that opened as unlike by an old
//! look all the same, goal 0; and `sown_fz_alike`, those he opened himself as alike by an old one: nothing is done about these yet.
//! `X4MP_FRESH_LOOKS=0`, the host's: they open as before, for the red game. `X4MP_TEST_OLD_LOOK=n`, tests only: the first sector of each
//! owner that flies and is otherwise in a look with a list rests n steps behind it, and then he is to open it.
//! `sown_fz_rested`: how many steps that were, the owner's own.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, lockstep};

use super::events::count;
use super::turns;

/// The switch.
const SWITCH: &CStr = c"X4MP_FRESH_LOOKS";
/// The test's.
const TEST: &CStr = c"X4MP_TEST_OLD_LOOK";
/// A look is old when its last reading is more steps ago. The lists of a look are there some ten steps behind that, and were 59 at most
/// (`equal`).
pub(super) const OLD: u64 = 200;
/// So many steps the looks have that began anew: as long as the patience with a sector that flies.
pub(super) const MOST: u64 = 1_200;
/// And so many more for each last word: a look comes behind it (`last_word`).
pub(super) const EACH_WORD: u64 = 200;
/// In the record of a look at all of a sector, in the place of its steps, which such a look has no use for: all begin anew.
pub(super) const ANEW: u32 = 1;
/// The domain of `SUM`, "X4LFRESH".
const DOMAIN: u64 = 0x5834_4c46_5245_5348;

/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// See `TEST`: so many steps, 0: none.
static RESTS: AtomicU64 = AtomicU64::new(0);
/// See the head.
static BEGUN: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static LONGEST: AtomicU64 = AtomicU64::new(0);
static AGE: AtomicU64 = AtomicU64::new(0);
static BY_OLD: AtomicU64 = AtomicU64::new(0);
static ALIKE: AtomicU64 = AtomicU64::new(0);
static RESTED: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let own = [&BEGUN, &SUM, &LONGEST, &AGE, &BY_OLD, &ALIKE, &RESTED];
    own.into_iter().for_each(|own| own.store(0, Relaxed));
    IS_ON.store(turns::number(SWITCH) != Some(0), Relaxed);
    RESTS.store(turns::number(TEST).unwrap_or(0), Relaxed);
}

/// Its part of the `PERF_NEXT` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_fz_begun", BEGUN.load(Relaxed)).hex64("sown_fz_sum", SUM.load(Relaxed));
    row.u64("sown_fz_longest", LONGEST.load(Relaxed)).u64("sown_fz_age", AGE.load(Relaxed));
    row.u64("sown_fz_old", BY_OLD.load(Relaxed)).u64("sown_fz_alike", ALIKE.load(Relaxed));
    row.u64("sown_fz_rested", RESTED.load(Relaxed));
}

/// The looks begin anew behind one that is so many steps old (`age`), in a sector whose looks began anew in the step `anew`; 0: they did
/// not yet.
pub(super) const fn begins(age: u64, anew: u64) -> bool {
    age > OLD && anew == 0
}

/// The owner is about to open a sector as unlike: see `begins`.
pub(super) fn is_due(age: u64, anew: u64) -> bool {
    AGE.fetch_max(age, Relaxed);
    IS_ON.load(Relaxed) && begins(age, anew)
}

/// The looks that began anew in the step `anew` are over at `tick`, behind so many last `words`. Not where none did.
pub(super) const fn are_over(tick: u64, anew: u64, words: u32) -> bool {
    anew != 0 && tick.saturating_sub(anew) > MOST + EACH_WORD * words as u64
}

/// Every PC in the same step `tick`: the looks at the sector `key` begin anew.
pub(super) fn begun(key: u64, tick: u64) {
    RESTS.store(0, Relaxed);
    count(&BEGUN);
    SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, tick, key, 0, 0, 0), Relaxed);
}

/// The owner opens a sector by a look of that `age`.
pub(super) fn opens(is_equal: bool, age: u64) {
    if age > OLD {
        RESTS.store(0, Relaxed);
        count(if is_equal { &ALIKE } else { &BY_OLD });
    }
}

/// Every PC in the same step `tick`: a sector opens whose looks began anew in the step `anew`; 0: they did not.
pub(super) fn opened(tick: u64, anew: u64) {
    if anew != 0 {
        LONGEST.fetch_max(tick.saturating_sub(anew), Relaxed);
    }
}

/// What a test has the owner do with a sector that is otherwise in a look of that `age`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Test {
    /// Nothing.
    GoesOn,
    /// It rests.
    Rests,
    /// It is to open now.
    Opens,
}

/// See `Test`: the test wants it to rest `steps`, 0: it is no test.
pub(super) const fn rests(steps: u64, age: u64) -> Test {
    match steps {
        0 => Test::GoesOn,
        _ if age < steps => Test::Rests,
        _ => Test::Opens,
    }
}

/// The owner, behind a look with a list that found a sector otherwise: see `Test`. Only the first one of his in a session rests.
pub(super) fn by_test(age: u64) -> Test {
    let own = rests(RESTS.load(Relaxed), age);
    if own != Test::GoesOn {
        RESTED.fetch_max(age, Relaxed);
    }
    own
}

//! WHAT A SHIP GIVES WAY TO, THING BY THING, for the log of a test (check=true). Nothing is done about it.
//! MEASURED (kit 0521: near21-stay 1,173, test-meets-0521 1,269 and 1,417) why: a ship was put alike and flew alike for eleven to
//! twenty-nine steps, then in one step what is around it was otherwise, and it flew otherwise in that very step, each time it was
//! put. A look compares ships, and of all else only that it is there; `steered` says that the lists differ, but not in what.
//! X4 makes such a list anew when the ship's radar has looked, and carries it along in the steps between. So every PC keeps each
//! list as it is behind the step it was made in, of the first `FOLLOWED` near ships, and the last `LISTS` of them. `steered` has 64
//! ships, those with the lowest keys: MEASURED (r49c, 0550), 200 were near, and the one that flew otherwise was not among the 64.
//! They go into the log with that step's other lines, each in up to three: `` ` `` and the step, a number, the ship's key, then its words.
//! `ABOUT`: how many things there are, one number of them all, one of the pushes away from what its probe hit, one of the thing
//! that was hit last (all as in `anew::sees`), then whom the ship steers for and what that one belongs to.
//! `ABOUT` + 1 and + 2: the `THINGS` nearest, the nearest first, each in a word (`word`): who, how far, where and how it moves.
//! So a thing that is there on one PC alone has no word on the other, and one that stands or moves otherwise has another word.
//! `sown_gw_kept` counts the lists, `sown_gw_told` those in the log: the same on every PC while the radars look in the same steps.
use core::array;
use core::ops::Range;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{navigation_agent, steering_flight_control_model as steering};
use x4::math::sqrt;
use x4::{Address, Cell, Row, image, lockstep, registry};

use super::asks::{self, NAMED};
use super::onward::Pilot;
use super::steered::{LETTER, said};
use super::{anew, leave};
use crate::determinism::creation::world_created::reads_guard;
use crate::session::join::join_world::avoidance_refresh::{self, CONTACT};

/// The lists that are kept.
const LISTS: usize = 8192;
/// The near ships whose lists are kept. MEASURED (shipped67-watch): 607 were near in a battle, there was room for 256, and the one that
/// flew otherwise was among the others.
pub(super) const FOLLOWED: usize = 1024;
/// Lists of one step that go into the log at most: behind an opening every ship gets a new one in the same step, and the log's
/// lines are everybody's.
const EACH: usize = 400;
/// Things of a list that have a word.
pub(super) const THINGS: usize = 2 * NAMED;
/// The number of a list's first line; `steered`'s own have the numbers up to 8.
const ABOUT: u32 = 100;
/// Bits of a word: who it is,
const WHO: u64 = (1 << 24) - 1;
/// how far away it is, in tenths of a metre, all beyond 104 km the same,
const FAR: u64 = (1 << 20) - 1;
/// some of the number of where it is and how it lies, and some of the number of how it moves and how large it is.
const SOME: u64 = (1 << 9) - 1;
/// The others may not have it: its key is from this PC's own list.
pub(super) const OWN_LIST: u64 = 1 << 62;
/// It has no key, and `WHO` is a number of its kind.
pub(super) const NO_KEY: u64 = 1 << 63;
/// Where a thing's place and axes are in X4's entry,
const PLACE: Range<usize> = 0x10..0x50;
/// and its speed, how it turns and its radius.
const MOTION: Range<usize> = 0x50..0x74;

/// A list that is kept.
#[derive(Clone, Copy)]
struct List {
    /// The step.
    tick: u64,
    /// The ship's key.
    key: u64,
    /// The first line,
    about: [u64; 6],
    /// and the others; 0 behind the last thing.
    things: [u64; THINGS],
}

impl List {
    /// None.
    const NONE: Self = Self { tick: 0, key: 0, about: [0; 6], things: [0; THINGS] };

    /// It goes into the log.
    fn tell(&self) {
        let mut words = [0; NAMED];
        words[..self.about.len()].copy_from_slice(&self.about);
        asks::of_words(LETTER, self.tick, ABOUT, self.key, words, self.about.len());
        for (number, own) in (ABOUT + 1..).zip(self.things.chunks_exact(NAMED)) {
            let named = own.iter().take_while(|&&word| word != 0).count();
            if named != 0 {
                asks::of_words(LETTER, self.tick, number, self.key, array::from_fn(|at| own[at]), named);
            }
        }
    }
}

/// The last lists, in a circle.
static KEPT: [Cell<List>; LISTS] = [const { Cell::new(List::NONE) }; LISTS];
/// How many there were,
static WRITTEN: AtomicUsize = AtomicUsize::new(0);
/// and the first of a step that has not been asked for.
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// The keys of the ships, in their order, 0 behind the last,
static WHOSE: [AtomicU64; FOLLOWED] = [const { AtomicU64::new(0) }; FOLLOWED];
/// and the bits of the time each one's radar had looked when its last list was made.
static LOOKED: [AtomicU64; FOLLOWED] = [const { AtomicU64::new(u64::MAX) }; FOLLOWED];
/// Lists in the log.
static TOLD: AtomicU64 = AtomicU64::new(0);
/// Lists that were to go there and had no room.
static CUT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    KEPT.iter().for_each(|own| own.set(List::NONE));
    WRITTEN.store(0, Relaxed);
    NEXT.store(0, Relaxed);
    TOLD.store(0, Relaxed);
    CUT.store(0, Relaxed);
    follows(&[0; FOLLOWED]);
}

/// See above.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_gw_kept", WRITTEN.load(Relaxed) as u64);
    row.u64("sown_gw_told", TOLD.load(Relaxed)).u64("sown_gw_cut", CUT.load(Relaxed));
}

/// These are the ships from now on, in the order of their keys. One that was there before goes on, a new one has its list kept.
pub(super) fn follows(keys: &[u64; FOLLOWED]) {
    let before = WHOSE.each_ref().map(|own| own.load(Relaxed));
    if before == *keys {
        return;
    }
    let looked = carried(&before, &LOOKED.each_ref().map(|own| own.load(Relaxed)), keys);
    for at in 0..FOLLOWED {
        WHOSE[at].store(keys[at], Relaxed);
        LOOKED[at].store(looked[at], Relaxed);
    }
}

/// What the ships `keys` have of what those `before` had: `looked`, each its own; one that was not there has `u64::MAX`.
pub(super) fn carried<const N: usize>(before: &[u64; N], looked: &[u64; N], keys: &[u64; N]) -> [u64; N] {
    keys.map(|key| before.iter().position(|&own| own == key && key != 0).map_or(u64::MAX, |at| looked[at]))
}

/// Behind step `tick`: the new lists of all the ships are kept.
pub(super) fn go(tick: u64) {
    let keys = WHOSE.iter().map(|own| own.load(Relaxed)).take_while(|&key| key != 0);
    for (at, key) in keys.enumerate() {
        if let Some(pilot) = leave::here(key).and_then(Pilot::of) {
            keeps(tick, at, key, pilot.agent);
        }
    }
}

/// Behind step `tick`: the ship with this `key`, number `at`, with the autopilot `agent`. Its list is kept when it is a new one.
fn keeps(tick: u64, at: usize, key: u64, agent: Address) {
    let Some(looked) = avoidance_refresh::looked_of(agent) else { return };
    if LOOKED[at].swap(looked, Relaxed) == looked {
        return;
    }
    let mut things = [0; THINGS];
    avoidance_refresh::each_contact(agent, |runtime, entry| nearer(&mut things, word(who(runtime), entry)));
    let ([count, ways, pushes, hit], [aim, of]) = (anew::sees(agent), aims(agent));
    let written = WRITTEN.fetch_add(1, Relaxed);
    KEPT[written % LISTS].set(List { tick, key, about: [count, ways, pushes, hit, aim, of], things });
}

/// The lists of step `step` go into the log. The steps are asked for in their order.
pub(super) fn tell(step: u64) {
    let written = WRITTEN.load(Relaxed);
    let mut next = NEXT.load(Relaxed).max(written.saturating_sub(LISTS));
    let mut many = 0;
    while next < written {
        let own = KEPT[next % LISTS].get();
        if own.tick > step {
            break;
        }
        if own.tick == step && many < EACH {
            own.tell();
            many += 1;
            TOLD.fetch_add(1, Relaxed);
        } else if own.tick == step {
            CUT.fetch_add(1, Relaxed);
        }
        next += 1;
    }
    NEXT.store(next, Relaxed);
}

/// Whom the ship with the autopilot `agent` steers for, and what that one belongs to, by key, a drone made in an owned sector, too.
fn aims(agent: Address) -> [u64; 2] {
    let model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<Address>();
    if model.is_null() || model.load_plain::<Address>() != image::address(steering::global::VTABLE.rva) {
        return [0; 2];
    }
    [steering::TARGET_ID, steering::TARGET_ANCESTOR_ID]
        .map(|at| said(model.offset(at).load_plain::<u64>(), leave::key_by_all))
}

/// Who the object `runtime` is, for `word`.
fn who(runtime: u64) -> u64 {
    if let Some(key) = leave::key_of(runtime) {
        return key & WHO;
    }
    if let Some(key) = leave::key_by_all(runtime) {
        return key & WHO | OWN_LIST;
    }
    let mut kind = 0;
    if let Some(object) = registry::find(runtime).map(Address::of) {
        reads_guard::macro_of(object, &mut [0; _], &mut kind);
    }
    kind & WHO | NO_KEY
}

/// One thing, `who`, in a word: above that 20 bits of how far away it is, nine of a number of where it is, and nine of a number of
/// how it moves, both to the last bit and as the ship sees it. `entry`: X4's bytes of it.
pub(super) fn word(who: u64, entry: &[u8; CONTACT]) -> u64 {
    let number =
        |at: usize| f64::from(f32::from_le_bytes(array::from_fn(|n| entry[PLACE.start + 4 * at + n])));
    let [x, y, z] = [0, 1, 2].map(number);
    let far = (10.0 * sqrt(x * x + y * y + z * z)) as u64;
    let [place, motion] = [PLACE, MOTION].map(|part| fold(&entry[part]) & SOME);
    who | far.min(FAR) << 24 | place << 44 | motion << 53
}

/// One number of X4's numbers in `bytes`. The sign of a zero does not count.
fn fold(bytes: &[u8]) -> u64 {
    bytes.chunks_exact(4).fold(1, |sum, own| {
        let own = u32::from_le_bytes(array::from_fn(|n| own[n]));
        lockstep::mix(sum ^ u64::from(if own == 1 << 31 { 0 } else { own }))
    })
}

/// `word` goes to its place among `things`, the nearest first, 0 behind the last. The farthest falls out when all are taken.
pub(super) fn nearer(things: &mut [u64; THINGS], word: u64) {
    let far = |own: u64| (own >> 24 & FAR, own);
    let at = things.partition_point(|&own| own != 0 && far(own) < far(word));
    if at < THINGS {
        things[at..].rotate_right(1);
        things[at] = word;
    }
}

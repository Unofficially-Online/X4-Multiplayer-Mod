//! HOW NEAR A PLAYER WAS TO A THING THAT LEAVES THE WORLD, for the scripts that hear of it. X4 takes the thing from what it was
//! in, gives it the level `unknown` then and says so, with the level before (0x3d8240). By then the thing lies in no sector, so
//! nobody holds the event back (`events::nearness`): every PC's scripts hear it by themselves, each with the level its own PC
//! had. MEASURED (test-goon-0507, 24 minutes): 46 of 256 such events had another level before on the two PCs, 5, 6 or 8 where the
//! player was and 2 on the other. Nothing came of it in that game. But the script that sends people away goes by that level, and
//! so does the one that offers missions (READING): each could go on on one PC alone.
//!
//! So the level is looked up while the thing still hangs where it was: the one its owner told everybody (`attention`). The
//! scripts of every PC get that one, on the owner's PC too. What is in the thing goes with it, and X4 says it of each of them:
//! they have what was told of them there, else what the thing itself had. In a sector that is everybody's X4's own stays.
//! Nobody waits for anything: it is the same event in the same step.
//!
//! `sown_ln_heard` counts what scripts heard so, `sown_ln_sum` is made of it: the same on every PC, the first above 0 says that
//! this stands. `sown_ln_otherwise`: this PC had another level, and its scripts had gone by that. `sown_ln_seen`: so often a
//! thing went from what it was in, and its level was looked up; each PC's own, for the time it takes.
//! Not covered: a thing X4 has never looked at on one of the PCs raises no event there.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::{component, script_event_handler, value};
use x4::{Address, Cell, Row, gate, lockstep, registry};

use super::attention::{self, Kind, chain, kind_of, level_of, runtime_of};
use super::events::{self, FIRST, count};
use super::values::VALUE;
use super::{Decides, decides, leave, local};
use crate::perf::parent_door;

/// X4's event of a thing that a player is nearer to now, or farther from: the thing, the level now, the level before.
const NEARER: u32 = 0x4ed;
/// X4's type of a level in a script's value. The number has four bytes, and what stood behind them stays there (0xcb2220).
pub(super) const LEVEL: u32 = 0x1f;
/// X4's level of a thing that is not in the world.
const UNKNOWN: u32 = 1;
/// Things that left last. X4 says it of each before the next one leaves, but for those one brings along.
const THINGS: usize = 1 << 7;

/// A thing that left: its runtime ID, the sector, how near somebody was for everybody, the step.
type Left = (u64, u64, i32, u64);

/// The last things that left, in a ring.
pub(super) struct Lefts<const N: usize> {
    /// They,
    all: [Cell<Left>; N],
    /// and how many there were.
    count: AtomicUsize,
}

impl<const N: usize> Lefts<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Cell::new((0, 0, 0, 0)) }; N], count: AtomicUsize::new(0) }
    }

    /// `own` leaves.
    pub(super) fn add(&self, own: Left) {
        self.all[self.count.fetch_add(1, Relaxed) % N].set(own);
    }

    /// The thing `runtime` left in the step `tick`: the last time it did.
    pub(super) fn of(&self, runtime: u64, tick: u64) -> Option<Left> {
        let count = self.count.load(Relaxed);
        let last = (0..count.min(N)).map(|back| self.all[(count - 1 - back) % N].get());
        last.take_while(|own| own.3 == tick).find(|own| own.0 == runtime && runtime != 0)
    }

    /// Nothing has left.
    fn clear(&self) {
        self.count.store(0, Relaxed);
    }
}

/// This session's.
static LEFT: Lefts<THINGS> = Lefts::new();

/// Things that went from what they were in, in a sector with an owner: each PC's own number.
static SEEN: AtomicU64 = AtomicU64::new(0);
/// Events scripts heard with the level that was told: the same on every PC,
static HEARD: AtomicU64 = AtomicU64::new(0);
/// and one number made of them.
static SUM: AtomicU64 = AtomicU64::new(0);
/// Those before which this PC had another level.
static OTHERWISE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LEFT.clear();
    [&SEEN, &HEARD, &SUM, &OTHERWISE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Between two steps: X4 tells us before a thing is taken from what it is in.
pub(crate) fn step_begin() {
    if super::requested() {
        parent_door::ensure();
    }
}

/// X4 does not tell us on this PC, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && parent_door::refused()
}

/// X4 is about to take the thing at `object` from what it is in, and hangs it on something else or on nothing.
pub(crate) fn moves(object: usize) {
    if object == 0 || !attention::is_on() || !gate::on_frame_thread() {
        return;
    }
    let own = Address::new(object);
    if own.offset(component::PARENT.offset).load_plain::<usize>() == 0 {
        return;
    }
    let sector = local::sector_key(object);
    if decides(sector) != Decides::Everyone {
        count(&SEEN);
        LEFT.add((runtime_of(own), sector, attention::told_of(own, sector), gate::tick()));
    }
}

/// How near somebody was, for everybody, to a thing that left with one it was in: `chain` is the thing and all it is in, from
/// the inside out, by their runtime IDs and how X4 comes to their level; `told`: what was told of one in that sector.
/// None: none of them has left.
pub(super) fn before<const N: usize, C: Iterator<Item = (u64, Kind)>>(
    lefts: &Lefts<N>,
    tick: u64,
    chain: impl Fn() -> C,
    told: impl Fn(u64, u64) -> Option<i32>,
) -> Option<i32> {
    let (_, sector, ..) = chain().find_map(|(runtime, _)| lefts.of(runtime, tick))?;
    let known = |runtime| lefts.of(runtime, tick).map(|own| own.2).or_else(|| told(runtime, sector));
    Some(level_of(chain().map(|(runtime, kind)| (known(runtime), kind))).0)
}

/// The level before in the event in `script`, when it says that a thing has left the world. X4 gives no level where it had
/// none yet: 0.
pub(super) fn level_in(script: Address) -> Option<u32> {
    let keyword = script.offset(script_event_handler::EVENT_ID).load_plain::<u32>();
    let held = |n: usize| {
        let its = script.offset(FIRST + n * VALUE);
        let is_level = its.load_plain::<u32>() == LEVEL;
        is_level.then(|| its.offset(value::SCRIPT_VALUE_PAYLOAD).load_plain::<u32>())
    };
    (keyword == NEARER && held(1) == Some(UNKNOWN)).then(|| held(2).unwrap_or(0))
}

/// The script `script` hears that the level before was `level`.
pub(super) fn put(script: Address, level: i32) {
    let its = script.offset(FIRST + 2 * VALUE);
    its.store_plain::<u32>(LEVEL);
    its.offset(value::SCRIPT_VALUE_PAYLOAD).store_plain::<i32>(level);
}

/// Every PC's scripts are about to hear the event in `script` by themselves: does it say that a thing has left a sector with an
/// owner, the level before is the one all know.
pub(super) fn settle(script: Address) {
    if !attention::is_on() {
        return;
    }
    let Some(here) = level_in(script) else { return };
    let Some(runtime) = events::thing(script) else { return };
    // Is the thing gone from X4's list already, it is known by its number alone.
    let own = registry::find(runtime).map_or(Address::NULL, Address::of);
    let level = if own.is_null() {
        LEFT.of(runtime, gate::tick()).map(|own| own.2)
    } else {
        let all = || chain(own).map(|at| (runtime_of(at), kind_of(at)));
        before(&LEFT, gate::tick(), all, attention::of)
    };
    let Some(level) = level else { return };
    count(&HEARD);
    let key = leave::key_by_all(runtime).unwrap_or(0);
    SUM.store(lockstep::seed(SUM.load(Relaxed), gate::tick(), key, level as u64, 0, 0), Relaxed);
    if here != level as u32 {
        count(&OTHERWISE);
        put(script, level);
    }
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_ln_heard", HEARD.load(Relaxed));
    row.hex_u64("sown_ln_sum", SUM.load(Relaxed));
    row.u64("sown_ln_otherwise", OTHERWISE.load(Relaxed));
    row.u64("sown_ln_seen", SEEN.load(Relaxed));
}

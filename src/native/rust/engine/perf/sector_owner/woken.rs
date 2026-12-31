//! WHOSE SCRIPTS EVERY PC RAN IN A STEP, ship by ship, for the log of a test (check=true). Nothing of X4's is changed by it.
//! The sums of `wrote` say in which step a script wrote something else on one PC, and which script, but not whose: of the
//! causes a game's logs list, most of those rows name no thing. MEASURED (hl21-loop, kit 0521, step 8,314): a pirate's order
//! began in step 8,273 on both PCs and went on behind its wait of one to three seconds in 8,314 on one PC and in 8,316 on
//! the other. That it was one ship took an evening of the rows of three kinds, and whether its dice, its clock or its waking
//! were unlike no row tells.
//! So a row `SECTOR_OWNER_RAN` has each ship or station outside the owned sectors whose scripts ran in the step:
//! ` of=key:times:keys:words:wrote,..` in hex, the last three the low bits of sums. `times`: how often X4 went into one of its
//! scripts. `keys`: with what dice, one number of the step, the script, where it went on, what it heard, and how often it had
//! done so in this step. `words`: how the dice stood when it came out, so how often they were thrown. `wrote`: the values it
//! wrote. Two PCs have the same rows. Where `keys` is alike and `words` is not a script threw its dice once more; where both
//! are and the ship goes on in another step, the clock its wait counts by is another.
//! The places the ships stand in are not the same on two PCs: a reader goes by the key.
//! `sown_wk_ships`, this PC's own, counts the ships of all rows, `_more` the entries there was no place for.
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::{Cell, Row, gate, lockstep};

use super::{Decides, asks, decides, local, told, wrote};
use crate::determinism::scripts::md::script_rng;

/// Ships of a step, at most.
const SHIPS: usize = 256;
/// Ships in one row, at most: that many have room in it with the longest keys.
const IN_A_ROW: usize = 64;
/// Scripts open one in the other, at most.
const DEPTH: usize = 16;

/// What one ship's scripts did in a step.
struct Ship {
    /// Its key. 0: this place is free.
    key: AtomicU64,
    /// How often X4 went into one of them,
    times: AtomicU32,
    /// and the sums of what that began with,
    keys: AtomicU32,
    /// of how the dice stood when it came out,
    words: AtomicU32,
    /// and of what was written.
    wrote: AtomicU32,
}

impl Ship {
    /// A free place.
    const fn none() -> Self {
        Self {
            key: AtomicU64::new(0),
            times: AtomicU32::new(0),
            keys: AtomicU32::new(0),
            words: AtomicU32::new(0),
            wrote: AtomicU32::new(0),
        }
    }
}

/// One number of a ship's.
#[derive(Clone, Copy)]
pub(super) enum Of {
    /// A script of its begins, with these dice.
    Begins(u64),
    /// It ends, and the dice stand so.
    Ends(u64),
    /// It writes that.
    Writes(u64),
}

/// The ships of a step.
pub(super) struct Ships<const N: usize> {
    /// Each in the place its key gives it, or in the next free one behind that.
    all: [Ship; N],
    /// What there was no place for.
    more: AtomicU32,
}

impl<const N: usize> Ships<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self { all: [const { Ship::none() }; N], more: AtomicU32::new(0) }
    }

    /// The ship with this key did `what`.
    pub(super) fn add(&self, key: u64, what: Of) {
        let first = lockstep::mix(key) as usize % N;
        let (behind, before) = (&self.all[first..], &self.all[..first]);
        let is_its = |own: &&Ship| matches!(own.key.load(Relaxed), 0) || own.key.load(Relaxed) == key;
        let Some(own) = behind.iter().chain(before).find(is_its).filter(|_| key != 0) else {
            self.more.fetch_add(1, Relaxed);
            return;
        };
        own.key.store(key, Relaxed);
        let (sum, what) = match what {
            Of::Begins(what) => {
                own.times.fetch_add(1, Relaxed);
                (&own.keys, what)
            }
            Of::Ends(what) => (&own.words, what),
            Of::Writes(what) => (&own.wrote, what),
        };
        sum.fetch_add(lockstep::mix(what) as u32, Relaxed);
    }

    /// What there was no place for since this was asked last.
    pub(super) fn left(&self) -> u32 {
        self.more.swap(0, Relaxed)
    }

    /// The ships in the places from `first` on, `count` of them, go into `row`, and the places are free again; how many.
    pub(super) fn take(&self, row: &mut Row<'_>, first: usize, count: usize) -> u64 {
        let mut ships = 0;
        row.key("of");
        for own in self.all.iter().skip(first).take(count) {
            let key = own.key.swap(0, Relaxed);
            let sums =
                [&own.times, &own.keys, &own.words, &own.wrote].map(|own| own.swap(0, Relaxed) & 0xffff);
            if key != 0 {
                ships += 1;
                row.append_hex_u64(key);
                sums.into_iter().for_each(|own| _ = row.append_text(":").append_hex(own));
                row.append_text(",");
            }
        }
        ships
    }
}

/// The ships of the step.
static NOW: Ships<SHIPS> = Ships::new();
/// The step they are of.
static STEP: AtomicU64 = AtomicU64::new(0);
/// The scripts X4 is in: each its scope and the ship's key, the outermost first. A scope of 0: none, and none behind it.
static OPEN: [Cell<(usize, u64)>; DEPTH] = [const { Cell::new((0, 0)) }; DEPTH];
/// Ships of all rows,
static SEEN: AtomicU64 = AtomicU64::new(0);
/// and entries without a place.
static MORE: AtomicU64 = AtomicU64::new(0);

/// How many scripts are open.
fn depth() -> usize {
    OPEN.iter().position(|own| own.get().0 == 0).unwrap_or(DEPTH)
}

/// On the frame thread: X4 begins the script `context` (0: a mission's) in the scope `scope`, not within another one.
pub(super) fn script_begins(scope: usize, context: usize) {
    if asks::wanted() {
        OPEN[0].set((0, 0));
        script_nests(scope, context);
    }
}

/// The same within another one. Behind `told`, which finds out whether every PC runs it.
pub(super) fn script_nests(scope: usize, context: usize) {
    let is_everybodys = || decides(local::context_sector(context)) == Decides::Everyone;
    if !asks::wanted() || context == 0 || !told::is_common() || !is_everybodys() {
        return;
    }
    let (Some([ship, dice]), Some(own)) = (script_rng::scope_dice(scope), OPEN.get(depth())) else {
        return;
    };
    own.set((scope, ship));
    if let Some(next) = OPEN.get(depth()) {
        next.set((0, 0));
    }
    NOW.add(ship, Of::Begins(dice));
    STEP.store(gate::tick(), Relaxed);
}

/// On the frame thread: the scope `scope` ends, and the dice stand at `word`.
pub(super) fn script_ends(scope: usize, word: u64) {
    if let Some(own) = OPEN.iter().take(depth()).find(|own| own.get().0 == scope) {
        NOW.add(own.get().1, Of::Ends(word));
        own.set((0, 0));
    }
}

/// The script X4 is in writes `what`, one number of the value and its name.
pub(super) fn wrote(what: u64) {
    if let Some(own) = depth().checked_sub(1).and_then(|last| OPEN.get(last)) {
        NOW.add(own.get().1, Of::Writes(what));
    }
}

/// Another session begins.
pub(super) fn forget() {
    let mut nowhere = [0u8; 64];
    NOW.take(&mut Row::begin(&mut nowhere), 0, SHIPS);
    NOW.left();
    OPEN[0].set((0, 0));
    [&STEP, &SEEN, &MORE].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The next step is about to begin: the rows of the one before go into the log.
pub(super) fn show() {
    let step = STEP.load(Relaxed);
    MORE.fetch_add(NOW.left().into(), Relaxed);
    for first in (0..SHIPS).step_by(IN_A_ROW) {
        wrote::write(|row| {
            row.append_text("SECTOR_OWNER_RAN ").u64("tick", step);
            let ships = NOW.take(row, first, IN_A_ROW);
            SEEN.fetch_add(ships, Relaxed);
            ships != 0
        });
    }
}

/// See above.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wk_ships", SEEN.load(Relaxed)).u64("sown_wk_more", MORE.load(Relaxed));
}

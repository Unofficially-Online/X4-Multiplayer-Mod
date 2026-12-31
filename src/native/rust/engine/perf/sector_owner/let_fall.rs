//! WHAT A MISSION'S SCRIPT LETS FALL OUT OF A SHIP IS NAMED BY THAT SHIP: the crates of X4's `spawn_drop`.
//! Every PC runs the script and lays the same crates in the same step, wherever it has the ship. In a sector with an owner they
//! have numbers of each PC's own (`fallen`), and what has such a number gets its name from the zone it lies in, not from its sector
//! (`local::named_by`). Between two turns the ship is in another zone at its owner than elsewhere, and then the same crate had two
//! names. MEASURED (crates2-0592, both logs, row 314): in 3,704 a script of the test laid five crates at a ship that was in the zone
//! 800dd877c060c68e at its owner and in 8008c3a7429c8af8 on the other PC. Ten names for five crates: each PC missed the other's
//! five, nothing told of them was taken in, and every look behind the opening in 4,100 found those ten on one PC alone, until the
//! sector opened with them in 4,880; in 5,293 two ships of that sector flew otherwise. crates2-0586, which lacks the cures of row
//! 314, had it once as well, in 4,082. In 116 games with owners 159,607 other crates have one name on both PCs, those of ships
//! that were shot among them, and none has two.
//! So such a crate is named by the ship, whose name is the same everywhere, as the pods are that leave one (`bailed`). Its number
//! stays the PC's own, and the next turn lays it where the owner has it: a thing known here by its name that hangs in another zone
//! is moved by it (READING, own_snap.h).
//! A sector nobody owns goes as before, and so does what a mission lets fall out of a rock: its pieces are named by its place.
//!
//! In `PERF_NOW`. THE SAME ON EVERY PC: `sown_mc_named`, crates named so, and `sown_mc_sum`, made of the steps and the ships.
//! `sown_mc_zones`, EACH PC'S OWN: made of the zones these ships were in. Unlike with `_sum` alike says that the case came and that
//! this stands. Goal 0: `sown_mc_nameless`, ships without a name, and `sown_mc_full`, things of one step there was no room for.
//! Not covered: what a script says of what goes out of a hold or a pocket. X4 has other functions for that, which take numbers all
//! PCs share, so the sector names it.
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Row, gate, guard, lockstep};

use super::events::count;
use super::{hangs, leave};
use crate::determinism::creation::runtime_ids::routes_resolve::is_own;
use crate::determinism::creation::world_created::is_by_place;
use crate::determinism::scripts::md::script_rng::{self, Running};

/// What X4 lets something fall for when a script says so (`fallen`).
const SAID: u32 = 5;
/// Numbers taken in one step for what falls so, at most: a crate takes one to three.
pub(super) const ROOM: usize = 512;
/// The random word's domain, "X4LETFAL".
const DOMAIN: u64 = 0x5834_4c45_5446_414c;

/// What fell in one step: the runtime ID of each thing, and the key of the ship it fell out of.
pub(super) struct Fell {
    /// The first `all`.
    things: [AtomicU64; ROOM],
    /// See `things`.
    ships: [AtomicU64; ROOM],
    /// How many there are.
    all: AtomicUsize,
    /// In which step.
    step: AtomicU64,
}

impl Fell {
    /// Nothing yet.
    pub(super) const fn new() -> Self {
        Self {
            things: [const { AtomicU64::new(0) }; ROOM],
            ships: [const { AtomicU64::new(0) }; ROOM],
            all: AtomicUsize::new(0),
            step: AtomicU64::new(0),
        }
    }

    /// Something falls in the step `tick`: what fell in an earlier one has its name.
    pub(super) fn begins(&self, tick: u64) {
        if self.step.swap(tick, Relaxed) != tick {
            self.all.store(0, Relaxed);
        }
    }

    /// The thing with the runtime ID `thing` fell out of the ship with the key `ship`. False: there is no room.
    pub(super) fn add(&self, thing: u64, ship: u64) -> bool {
        let at = self.all.load(Relaxed);
        if at >= ROOM {
            return false;
        }
        self.things[at].store(thing, Relaxed);
        self.ships[at].store(ship, Relaxed);
        self.all.store(at + 1, Relaxed);
        true
    }

    /// The step and the key of the ship that the thing with the runtime ID `thing` fell out of.
    pub(super) fn ship_of(&self, thing: u64) -> Option<(u64, u64)> {
        let all = self.all.load(Relaxed).min(ROOM);
        let at = self.things[..all].iter().position(|own| own.load(Relaxed) == thing)?;
        Some((self.step.load(Relaxed), self.ships[at].load(Relaxed)))
    }
}

/// See `Fell`. Written and read on the frame thread.
static FELL: Fell = Fell::new();
/// The key of the ship out of which a mission's script lets something fall now; 0: none.
static OF: AtomicU64 = AtomicU64::new(0);

/// See `sown_mc_named`,
static NAMED: AtomicU64 = AtomicU64::new(0);
/// `sown_mc_sum`,
static SUM: AtomicU64 = AtomicU64::new(0);
/// `sown_mc_zones`,
static ZONES: AtomicU64 = AtomicU64::new(0);
/// `sown_mc_nameless`
static NAMELESS: AtomicU64 = AtomicU64::new(0);
/// and `sown_mc_full`.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Whether what falls for `why`, while `runs` runs, is every PC's: a mission's script says so.
pub(super) const fn is_every_pcs(why: u32, runs: Option<&Running>) -> bool {
    why == SAID && matches!(runs, Some(Running::Mission(_)))
}

/// The `key` of a thing names what falls out of it. Not that of a rock (`is_by_place`), nor none.
pub(super) fn names(key: Option<u64>) -> Option<u64> {
    key.filter(|&key| key != 0 && !is_by_place(key))
}

/// X4 lets something fall out of the live `victim`, which is in a sector with an owner, for `why`: `run` does it, with numbers of
/// this PC's own.
pub(super) fn out_of(victim: Address, why: u32, run: impl FnOnce()) {
    if !is_every_pcs(why, script_rng::running().as_ref()) {
        return run();
    }
    let key = leave::key_by_all(hangs::runtime_of(victim));
    let Some(ship) = names(key) else {
        NAMELESS.fetch_add(key.is_none().into(), Relaxed);
        return run();
    };
    let tick = gate::tick();
    let zone = victim.offset(component::PARENT.offset).load_plain::<Address>();
    let zone = if zone.is_null() { 0 } else { leave::key_by_all(hangs::runtime_of(zone)).unwrap_or(0) };
    ZONES.fetch_add(lockstep::seed(DOMAIN, tick, zone, 0, 0, 0), Relaxed);
    FELL.begins(tick);
    let before = OF.swap(ship, Relaxed);
    guard::finally(run, || OF.store(before, Relaxed));
}

/// X4 has just given something the runtime ID `runtime`.
pub(crate) fn made(runtime: u64) {
    let ship = OF.load(Relaxed);
    if ship != 0 && gate::on_frame_thread() && is_own(runtime) && !FELL.add(runtime, ship) {
        count(&FULL);
    }
}

/// The key of the ship that names what X4 made in this step at `object` with the runtime ID `runtime`, in the place of the zone it
/// lies in. None: it fell out of none, or it hangs on something that did.
pub(crate) fn named_by(object: usize, runtime: u64) -> Option<u64> {
    let (tick, ship) = FELL.ship_of(runtime)?;
    if !super::local::is_loose(object) {
        return None;
    }
    count(&NAMED);
    SUM.fetch_add(lockstep::seed(DOMAIN, tick, ship, 0, 0, 0), Relaxed);
    Some(ship)
}

/// Another session begins.
pub(super) fn forget() {
    FELL.all.store(0, Relaxed);
    [&OF, &NAMED, &SUM, &ZONES, &NAMELESS, &FULL].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn now_fields(row: &mut Row<'_>) {
    row.u64("sown_mc_named", NAMED.load(Relaxed)).hex_u64("sown_mc_sum", SUM.load(Relaxed));
    row.hex_u64("sown_mc_zones", ZONES.load(Relaxed));
    row.u64("sown_mc_nameless", NAMELESS.load(Relaxed)).u64("sown_mc_full", FULL.load(Relaxed));
}

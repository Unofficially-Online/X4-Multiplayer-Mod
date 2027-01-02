//! THE FLOOR PLANS OF A SHIP THAT CAME OUT OF A SECTOR WITH AN OWNER STAY EACH PC'S OWN. X4 has the plan its people walk by
//! made when somebody comes near a ship, once. In a sector with an owner his PC alone asks for it (`plans`,
//! determinism/navigation/nav_mesh/owned.h). When the ship crosses into a sector that is everybody's its plan was taken for one
//! that every PC has asked for, and only that PC made it. MEASURED (mods53-tow, kit 0553f): 95664 crossed in 764, player 2's PC
//! had asked for its plan a moment before, set it aside (aside=0:1:0) and took it in 764, built it by 781, and the steps' check
//! was apart from 782 on: 3 plans there and 2 on the other. The other way round it is the same: what the old owner has had for
//! long, another PC may ask for behind the border.
//! An opening has every PC tell its plans first. A crossing is one step, and has no time for that.
//!
//! So every PC notes in the step of the crossing the ship and those in it that have a pilot, and from then on their plans are each
//! PC's own, wherever they fly: made when nothing of everybody's waits, let out when they are built, and not in the check. When a
//! sector they are in opens the PCs have told each other their plans, and they are as all others again; so are all when somebody
//! joins. That people can walk there the scripts hear on every PC in one step or not at all (`rooms_ready`).
//!
//! `sown_xp_noted`: ships so noted, `sown_xp_sum`: which, `sown_xp_ends`: those of them whose sector opened, and `sown_xp_lost`, notes there was no room for any longer (goal 0): the same on every PC; `_noted` above
//! 0 says that this stands. Each PC's own: `sown_xp_plans`, ships so noted that had a plan under way here: unlike on two PCs is
//! the fault itself.
//! Not covered: a ship without a pilot that lay in one of them and flies off later.
use core::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};

use x4::data::component;
use x4::{Address, Cell, Row, lockstep, registry};

use super::attention;
use super::events::count;

/// Ships that are noted at one time. MEASURED: 3,655 crossings in a game of 14,000 steps, most of them of ships that crossed again.
pub(super) const ROOM: usize = 2048;
/// In what it sums up, "X4LPLANS".
const DOMAIN: u64 = 0x5834_4c50_4c41_4e53;

/// Those that are noted: their runtime IDs, 0: none. They are asked for on X4's threads, too.
pub(super) struct Notes {
    ships: [AtomicU64; ROOM],
    /// A plan of that one was under way here.
    asked: [AtomicBool; ROOM],
    /// So many were noted since the start: the next one takes the place of the oldest.
    used: AtomicUsize,
}

static NOTES: Notes = Notes::new();
static NOTED: AtomicU64 = AtomicU64::new(0);
static SUM: AtomicU64 = AtomicU64::new(0);
static ENDS: AtomicU64 = AtomicU64::new(0);
static LOST: AtomicU64 = AtomicU64::new(0);
static PLANS: AtomicU64 = AtomicU64::new(0);

impl Notes {
    /// None is noted.
    pub(super) const fn new() -> Self {
        Self {
            ships: [const { AtomicU64::new(0) }; ROOM],
            asked: [const { AtomicBool::new(false) }; ROOM],
            used: AtomicUsize::new(0),
        }
    }

    /// Where `ship` is noted.
    fn place(&self, ship: u64) -> Option<usize> {
        let used = self.used.load(Relaxed).min(ROOM);
        self.ships[..used].iter().position(|own| ship != 0 && own.load(Relaxed) == ship)
    }

    /// `ship` is noted. None: it was already. Some(true): another one is not any longer.
    pub(super) fn note(&self, ship: u64) -> Option<bool> {
        if ship == 0 || self.place(ship).is_some() {
            return None;
        }
        let at = self.used.load(Relaxed) % ROOM;
        self.asked[at].store(false, Relaxed);
        let before = self.ships[at].swap(ship, Relaxed);
        self.used.fetch_add(1, Relaxed);
        Some(before != 0)
    }

    /// `ship` is noted no longer. False: it was not.
    pub(super) fn ends(&self, ship: u64) -> bool {
        self.place(ship).is_some_and(|at| self.ships[at].swap(0, Relaxed) != 0)
    }

    /// One of the `ships` is noted. Some(true): and a plan of it is asked after for the first time.
    pub(super) fn find(&self, ships: impl Iterator<Item = u64>) -> Option<bool> {
        if self.used.load(Relaxed) == 0 {
            return None;
        }
        let at = ships.filter_map(|own| self.place(own)).next()?;
        Some(!self.asked[at].swap(true, Relaxed))
    }

    /// None is.
    pub(super) fn clear(&self) {
        let used = self.used.swap(0, Relaxed).min(ROOM);
        self.ships[..used].iter().for_each(|own| own.store(0, Relaxed));
    }
}

/// Another session begins.
pub(super) fn forget() {
    NOTES.clear();
    [&NOTED, &SUM, &ENDS, &LOST, &PLANS].into_iter().for_each(|own| own.store(0, Relaxed));
}

/// Every PC in the step of the crossing: these live `ships` came out of a sector with an owner into one of everybody's. `key_of`
/// says the name all have for one.
pub(super) fn crossed(ships: impl Iterator<Item = Address>, key_of: impl Fn(u64) -> Option<u64>) {
    for ship in ships.map(attention::runtime_of) {
        if let Some(is_lost) = NOTES.note(ship) {
            count(&NOTED);
            SUM.fetch_add(lockstep::mix(DOMAIN ^ key_of(ship).unwrap_or(0)), Relaxed);
            LOST.fetch_add(is_lost.into(), Relaxed);
        }
    }
}

/// Every PC in the same step: the sector with these `objects` (their runtime IDs) opens, and all know its plans.
pub(super) fn opens(objects: &[Cell<u64>]) {
    let ended = objects.iter().filter(|own| NOTES.ends(own.get())).count();
    ENDS.fetch_add(ended as u64, Relaxed);
}

/// Every PC after a step: somebody `joins`.
pub(super) fn step(joins: bool) {
    if joins {
        NOTES.clear();
    }
}

/// The plans of the ship `ship` are each PC's own. The same on every PC.
pub(super) fn is_noted(ship: u64) -> bool {
    NOTES.place(ship).is_some()
}

/// The live `object` is one whose plan is this PC's own, or lies in one.
fn is_apart(object: usize) -> bool {
    let own = attention::chain(Address::new(object)).map(attention::runtime_of);
    let found = NOTES.find(own);
    if found == Some(true) {
        count(&PLANS);
    }
    found.is_some()
}

/// The thing at `object` has ended, or hangs in nothing any more: nobody will walk in it.
pub(super) fn is_over(object: Address) -> bool {
    registry::is_dead(object) || object.offset(component::PARENT.offset).load_plain::<Address>().is_null()
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_xp_noted", NOTED.load(Relaxed)).hex64("sown_xp_sum", SUM.load(Relaxed));
    row.u64("sown_xp_ends", ENDS.load(Relaxed)).u64("sown_xp_lost", LOST.load(Relaxed));
    row.u64("sown_xp_plans", PLANS.load(Relaxed));
}

/// What C calls (determinism/navigation/nav_mesh/owned.h).
mod to_c {
    x4::c_api_function! { [] x4sown plan_apart(object: usize) -> i32 = i32::from(super::is_apart(object)) }
    x4::c_api_function! { [] x4sown plan_ended(object: usize) -> i32 =
    i32::from(super::is_over(x4::Address::new(object))) }
}

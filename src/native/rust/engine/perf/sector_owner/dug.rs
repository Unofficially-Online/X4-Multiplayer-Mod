//! The ore a miner has dug and nobody else knows of yet. The ship's script takes it out of a field on the PC that works its
//! sector out, and X4 puts it into the hold in the same moment, for the script reads it there. All others get it by a record
//! (`trade::FIELD`, beside a player `trade::STOWED`), some steps later. In between a mission every PC runs, that looks for a
//! ship with ore in its hold, found the miner on the one PC and on no other. MEASURED (test-goon-0503, step 16,722): X4's
//! scan mission took this miner as its aim on player 2's PC and none on player 1's, and from then on each PC offered another
//! mission.
//!
//! So the owner keeps what it dug until the record comes back to it (`digs`, `comes`), and for a script from outside it is not
//! in the hold yet: neither for a search by what a hold has (`on_wares`, `on_amounts`), nor for a question after a ware
//! (`answer`). The ship's own script sees all it has.
//!
//! `sown_dg_dug` is this PC's own. `sown_dg_hidden`: so often a script from outside would have seen such ore here alone;
//! above 0 this was needed and stands. `sown_dg_waits`: what has not come back yet; `sown_dg_lost`: never came,
//! `sown_dg_full`: no room; both must be 0.
//! Not covered: what a script asks of a hold as a whole (its list, how much is in it).
//!
//! Between the writing of a ship that leaves and the step in which it is put, its owner's copy may get more. What was written
//! is set on the owner, too, so that ore goes out of the hold again (`taken_back`), and its record then puts it in there as it
//! does on all others: `sown_dg_again`, this PC's own.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate};

use super::events::count;
use super::reached::{Place, reached};
use super::trade::{deal, holds};
use super::wanted::x4s;
use super::{gives, picked, told};

/// X4 lists the wares in the holds of a ship or a station: whose, the list, and what it hands on.
pub(super) type ListFn = extern "C" fn(Address, Address, usize);
/// Where that stands (9.00): the wares alone,
pub(super) const WARES: u32 = 0x3f_a400;
/// and with how much there is of each.
pub(super) const AMOUNTS: u32 = 0x3f_a290;

/// In X4's list: how much room it has, and behind that how many there are. With `INLINE` (wares) or `INLINE_AMOUNTS` they
/// stand in the list itself, else it begins with where.
const ROOM: usize = 0x20;
/// See `ROOM`.
const INLINE: usize = 4;
/// See `ROOM`.
const INLINE_AMOUNTS: usize = 2;
/// The bits of a ware that hide how much there is.
const HIDES: u32 = 0x7fff_ffff;

/// In the step of a load: X4 has it no longer in the hold, see `taken_back`.
const BACK: u64 = 1 << 63;
/// Loads that wait at most.
const MOST: usize = 256;
/// A record comes back within some steps; after so many it never does.
const PATIENCE: u64 = 1_200;

/// What was dug: the ship's key, the ware's key, how much, the step. No ship: a free place.
pub(super) type Load = (u64, u64, u32, u64);

/// Loads nobody else knows of.
pub(super) struct Loads<const N: usize>([Cell<Load>; N]);

impl<const N: usize> Loads<N> {
    /// None.
    pub(super) const fn new() -> Self {
        Self([const { Cell::new((0, 0, 0, 0)) }; N])
    }

    /// `load` was dug. False: there is no room.
    pub(super) fn add(&self, load: Load) -> bool {
        let free = self.0.iter().find(|own| own.get().0 == 0);
        free.inspect(|own| own.set(load)).is_some()
    }

    /// The first such load came back: whether it was taken out of the hold in between (`taken_back`). None: there is none.
    pub(super) fn take(&self, ship: u64, ware: u64, much: u32) -> Option<bool> {
        let is = |own: Load| (own.0, own.1, own.2) == (ship, ware, much);
        let all = self.0.iter().filter(|own| is(own.get()));
        let first = all.min_by_key(|own| own.get().3 & !BACK)?;
        let (.., tick) = first.get();
        first.set((0, 0, 0, 0));
        Some(tick & BACK != 0)
    }

    /// The hold of the ship `ship` was set to what it had of the ware `ware` before these loads.
    pub(super) fn taken_back(&self, ship: u64, ware: u64) {
        for own in self.0.iter().filter(|own| ship != 0 && (own.get().0, own.get().1) == (ship, ware)) {
            let (.., much, tick) = own.get();
            own.set((ship, ware, much, tick | BACK));
        }
    }

    /// How much of the ware `ware` the ship `ship` has that nobody else knows of.
    pub(super) fn of(&self, ship: u64, ware: u64) -> u32 {
        let is = |own: &Load| ship != 0 && (own.0, own.1) == (ship, ware) && own.3 & BACK == 0;
        let all = self.0.iter().map(Cell::get).filter(is);
        all.fold(0, |sum, own| sum.saturating_add(own.2))
    }

    /// The ship `ship` has some.
    pub(super) fn has(&self, ship: u64) -> bool {
        ship != 0 && self.0.iter().any(|own| own.get().0 == ship && own.get().3 & BACK == 0)
    }

    /// How many there are.
    pub(super) fn many(&self) -> u64 {
        self.0.iter().filter(|own| own.get().0 != 0).count() as u64
    }

    /// Those dug before the step `since` go. How many.
    pub(super) fn forget_before(&self, since: u64) -> u64 {
        let old = self.0.iter().filter(|own| own.get().0 != 0 && own.get().3 & !BACK < since);
        old.map(|own| own.set((0, 0, 0, 0))).count() as u64
    }
}

/// See `Loads`.
static LOADS: Loads<MOST> = Loads::new();
/// How many: a look at a hold costs nothing while there are none.
static WAIT: AtomicU64 = AtomicU64::new(0);
/// Loads dug here.
static DUG: AtomicU64 = AtomicU64::new(0);
/// A script from outside would have seen one of them.
static HIDDEN: AtomicU64 = AtomicU64::new(0);
/// Those that were taken back and put in again.
static AGAIN: AtomicU64 = AtomicU64::new(0);
/// Those that never came back,
static LOST: AtomicU64 = AtomicU64::new(0);
/// and those without a place.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    LOADS.forget_before(u64::MAX);
    WAIT.store(0, Relaxed);
}

/// The owner: the ship `ship` gets `much` of the ware `ware` out of a field, and the record of it is on its way.
pub(super) fn digs(ship: u64, ware: u64, much: u32) {
    let tick = gate::tick();
    LOST.fetch_add(LOADS.forget_before(tick.saturating_sub(PATIENCE)), Relaxed);
    count(if LOADS.add((ship, ware, much, tick)) { &DUG } else { &FULL });
    WAIT.store(LOADS.many(), Relaxed);
}

/// The record of such a load is done, on every PC in this step, also when the ship is gone. True: the owner has it no longer
/// in the hold and puts it in as all others do.
pub(super) fn comes(ship: u64, ware: u64, much: u32) -> bool {
    let is_back = LOADS.take(ship, ware, much) == Some(true);
    WAIT.store(LOADS.many(), Relaxed);
    AGAIN.fetch_add(is_back.into(), Relaxed);
    is_back
}

/// The owner's copy of the ship `ship` has as much of the ware `ware` again as when it was written, before what waits here.
pub(super) fn taken_back(ship: u64, ware: u64) {
    LOADS.taken_back(ship, ware);
}

/// A script from outside runs, and the ship or station at `own` has something in its holds nobody else knows of: its key.
fn hides(own: Address) -> Option<u64> {
    if WAIT.load(Relaxed) == 0 || own.is_null() || !told::is_outside() {
        return None;
    }
    let ship = gives::key_at(own).filter(|&ship| LOADS.has(ship));
    if ship.is_some() {
        reached(Place::Ore);
    }
    ship
}

/// Where the entries of X4's list at `list` stand, and how many there are.
fn entries(list: Address, inline: usize) -> (Address, usize) {
    let [room, many] = list.offset(ROOM).load_plain::<[usize; 2]>();
    (if room == inline { list } else { list.load_plain::<Address>() }, many)
}

/// Only the wares `stays` says yes to stay in X4's list at `list`, in their order. How many went.
pub(super) fn keep_wares(list: Address, stays: impl Fn(Address) -> bool) -> usize {
    let (first, many) = entries(list, INLINE);
    let mut left = 0;
    for i in 0..many {
        let ware = first.offset(i * size_of::<Address>()).load_plain::<Address>();
        if stays(ware) {
            first.offset(left * size_of::<Address>()).store_plain(ware);
            left += 1;
        }
    }
    list.offset(ROOM + size_of::<usize>()).store_plain(left);
    many - left
}

/// Of each ware in X4's list at `list` there is only as much as `is` says of what there is. How many have less now.
pub(super) fn set_amounts(list: Address, mut is: impl FnMut(Address, u32) -> u32) -> usize {
    let (first, many) = entries(list, INLINE_AMOUNTS);
    let mut less = 0;
    for i in 0..many {
        // X4 keeps each with its own place in it: the ware's is mixed into the first word, half of that into the second.
        let at = first.offset(i * size_of::<[u64; 2]>());
        let [ware, much] = at.load_plain::<[u64; 2]>();
        let hides = ware as u32 & HIDES;
        let there = much as u32 ^ hides;
        let own = is(Address::new((ware ^ at.value() as u64) as usize), there);
        if own != there {
            at.store_plain::<[u64; 2]>([ware, much & !u64::from(u32::MAX) | u64::from(own ^ hides)]);
            less += 1;
        }
    }
    less
}

/// A search asks whether the hold of `whose` has any of some wares: X4 lists what is in it.
pub(super) extern "C" fn on_wares(whose: Address, list: Address, more: usize) {
    x4s::<ListFn>(WARES)(whose, list, more);
    let Some(ship) = hides(whose) else { return };
    let gone = keep_wares(list, |ware| {
        let Some(key) = deal::ware_key(ware) else { return true };
        let dug = LOADS.of(ship, key);
        let mut there = 0u32;
        let is_whole = dug != 0
            && holds::wares_in(whose, |own, much| {
                there = there.saturating_add(if own == key { much } else { 0 });
                Some(())
            })
            .is_some();
        !is_whole || there > dug
    });
    HIDDEN.fetch_add(u64::from(gone != 0), Relaxed);
}

/// A search asks how much of some wares the hold of `whose` has.
pub(super) extern "C" fn on_amounts(whose: Address, list: Address, more: usize) {
    x4s::<ListFn>(AMOUNTS)(whose, list, more);
    let Some(ship) = hides(whose) else { return };
    let less = set_amounts(list, |ware, much| {
        much.saturating_sub(deal::ware_key(ware).map_or(0, |key| LOADS.of(ship, key)))
    });
    HIDDEN.fetch_add(u64::from(less != 0), Relaxed);
}

/// A script from outside asks for the holds of the thing at `object`, and further along `way` for how much there is of a ware
/// or how much more goes in. X4's value it gets for that; None: X4's own answer is right.
pub(super) fn answer(object: usize, way: Address) -> Option<[u64; 2]> {
    let whose = Address::new(object);
    let ship = hides(whose)?;
    let asked = picked::asked(way)?;
    let dug = LOADS.of(ship, asked.key);
    if dug == 0 {
        return None;
    }
    let [kind, held] = picked::x4s(whose, asked.ware, asked.property)?;
    let own =
        if asked.which == 0 { (held as u32).saturating_sub(dug) } else { (held as u32).saturating_add(dug) };
    asked.is_answered(way);
    count(&HIDDEN);
    Some([kind, own.into()])
}

/// The part of the `PERF_UNLIKE` row: each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    for (name, own) in [
        ("sown_dg_dug", &DUG),
        ("sown_dg_hidden", &HIDDEN),
        ("sown_dg_again", &AGAIN),
        ("sown_dg_waits", &WAIT),
        ("sown_dg_lost", &LOST),
        ("sown_dg_full", &FULL),
    ] {
        row.u64(name, own.load(Relaxed));
    }
}

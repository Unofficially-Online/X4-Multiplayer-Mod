//! THE CELLS OF ROCK FIELDS ARE EMPTIED AND FILLED ANEW, on every PC in the same step, when a sector opens and when another
//! player's view begins or ceases to count.
//! X4 keeps a field's rocks as records in cells around whoever looks on, and makes a rock of one that somebody comes near to.
//! What X4 puts into a cell does not hang on the cell alone (READING, 0xee7290 and 0xeea8a0). One chain of random numbers goes
//! through all fields filled in one call: three rows of small rocks (from 25 m, from 10 m, below) lie in cells of one size, and
//! X4 begins with them at 12, 6 and 4 km. Who flies there slowly has each row begin its own chain; who comes by a jump has the
//! later rows go on where the first one ended. And nothing is put where a ship, a station or another rock is at that moment
//! (0x48fe70, all things of the sector).
//! While a sector has an owner each PC fills its cells at another moment, for its own player and, as soon as the other one
//! counts, for that one, from ships it has only heard of. Nothing evened that out behind the opening: the PCs had other small
//! rocks in their cells for good, and each made its own when somebody came near.
//! MEASURED (row 194, row182-0565-pieces, kit 0565, both logs): in the field 7c579 of the sector 7b354, open since 3,622,
//! player 2's PC alone made twelve small rocks from 3,681 to 5,264 and player 1's one, in 3,727. The one of 3,824 took a number
//! all PCs share, and the game parted in 3,825. The big rocks were alike. Player 1 had shot a rock to its end there in 2,161;
//! player 2's PC had it still in its cell and made it in 2,978. r184-crew-0565 parted in 9,118 by a rock on one PC alone, too,
//! in a sector open since 8,704.
//!
//! WHAT IS DONE. X4 does the same when it loads a save: the cells are empty then, and the rocks near the player stand in the
//! save. So its next pass fills the cells and leaves out what would lie near (the byte `FIRST_PASS`). Here every PC empties the
//! cells of the cluster, by X4's own function, before the first pass that comes `WAITS` steps behind the opening of a sector
//! there or later (our join begins one in every fourth step), when all have the same ships and rocks in it. X4 fills them in
//! that pass, for the same views in the same order, near none of them. The rocks that stand stay: a hand-over makes them alike
//! (`region_things`). Until that pass X4 makes no rock there of what the old cells say (`waits`).
//!
//! WHEN THE VIEWS CHANGE all cells are filled anew, of every cluster. X4's own store of cells serves the first view that counts
//! on a PC, and the next ones serve the others, so a new view moves the later ones up on some PCs and on others not
//! (`split_attention`): those filled the cells of the moved views anew, also in sectors that are nobody's, and with small rocks
//! near them a second time.
//!
//! WHO HAS JUST COME into a cluster has not all rocks yet: X4 makes them in some ten steps (MEASURED, the same game: 106 in
//! 2,978, then 12, 10, 6, 5, 5, 4, 4, 2, 1). So for a view less than `SETTLED` steps in its cluster nothing is left out. Where a
//! PC sees a view for the first time in its session it has not just come: whoever joins a game has the rocks near all views
//! from the save, and the others know these views for longer. Nor is anything left out for a view that begins to count, but on
//! its own PC: the others have none of the rocks near it, and make them as before (`has_rocks`).
//!
//! THE CELLS LIE IN ONE ORDER THEN (row 537). A store has as many cells as its window around the view holds, side by side, and X4
//! goes over them as they lie. When the view flies on, a cell that is left behind on one side gets a place on the other, mirrored
//! (READING, 0xeea8a0): so which cell lies where says by what way the view came, and an emptied store keeps that. A view has had
//! X4's own store since the session's begin on its player's PC and a further one on the others, for as long as it counts there.
//! X4 makes a zone for a cell as it comes to it, and the zone takes its number from the list all PCs share in that moment; its
//! name comes at the end of the step and goes by its place (determinism/navigation/tempzone_order). So the same zones had
//! each other's numbers. MEASURED, both times in the 60 steps in which most such zones were made (`sown_zn_shared_sum` unlike by one
//! constant number from then on, as many things): pzs-fight-0595vpz, 27 zones in step 5,670, five steps behind an opening, in
//! step to its end; and a round of three players on the kit 02993a, 36 zones at 42,381 to 42,440, parted in 42,938. That the
//! order of the cells is why is INFERENCE, out of the reading: no log had the numbers.
//! So whatever store begins empty, be it emptied here, out of use until now or new, has its cells laid by X4 itself at the head of
//! its next pass, in X4's one order around where the view is, as a new one has (READING, 0xeea550: it does so while the byte
//! `GRID_LAID` is 0). Nothing is lost by that, for they hold nothing. An order of our own would be another one than that of a
//! store a PC makes new for a player who comes later (share-audit). `X4MP_CELLS_LAID=0`: they stay as they lie, for the red
//! twin of a test; the same on every PC. In `PERF_NEXT`, each PC's own: `sown_cz_laid`, how often a store was given to X4 to lay
//! so: above 0 where this stands.
//!
//! In `PERF_FRESH`. The same on every PC: `sown_cz_opened`, openings the cells were filled anew for, and `sown_cz_views`,
//! changes of the views, both above 0 where this stands; `sown_cz_many` and `sown_cz_sum`, how many records the cells of all
//! sectors that are nobody's had behind those passes, and one number made of where they lie: UNLIKE says that the cells are not
//! the same. Only the cells of the views that count on every PC are in them, and not those of one that begins to in that pass: near
//! it the PCs differ, as said above. (Until kit 0567 only X4's own store was counted. It serves another view on each PC, so the
//! numbers were unlike wherever that view alone was in the sector, whatever the cells were: MEASURED in four games.)
//! Nor are those of a sector that has opened and waits for its own pass (`is_filled`): the pass for the one before it counted them as
//! their owner and the others had left them. MEASURED (rope-0570-26walk): 4fa79 opened in 6,802 and 18653 in 6,804, the two passes
//! behind them found nine records more on one PC, and the sum stayed unlike to the end, though all later passes, to 9,000, counted as
//! many on both. That the nine were 18653's old ones, counted by the first pass, is INFERENCE.
//! `sown_cz_aside`, the same on every PC: passes that left such a sector out.
//! Each PC's own: `sown_cz_stores`, stores emptied; `sown_cz_held`, how often X4 wanted a rock before that pass;
//! `sown_cz_near`, views near which nothing was put; `sown_cz_us`, the longest such pass. MUST STAY 0: `sown_cz_full`, openings
//! there was no room to note.
//!
//! Not covered: near one view lie cells X4 fills for the one before it, too, and there it leaves out only what is near that one.
//! A rock mined near the other can come back so. And a view that begins to count within `SETTLED` steps behind its coming into a
//! cluster has none of the rocks that were not made by then.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{class_id, component, region_store};
use x4::{Address, Cell, Row, gate, lockstep, net, os, registry};

use super::events::count;
use super::pieces::us_since;
use super::{Decides, decides, leave, local, near, reach, share, spun};
use crate::determinism::attention::region_camera::{
    STANDINS, all_records, ancestor, entries, holder, holds, level_of, levels, view_point,
};
use crate::determinism::attention::view_points::{PLAYERS_MAX, local_slot_now, slot_index_find};

/// So many steps behind an opening the cells are filled anew. X4 asks what is in a sector as it stood at the end of a step
/// (0x48fe70 reads what was published), and a sector may open behind that: in the next step but one all PCs have the same.
const WAITS: u64 = 2;
/// A pass comes within so many steps from then on.
const COMES: u64 = 4;
/// So many steps behind its coming into a cluster a view has all its rocks.
const SETTLED: u64 = 40;
/// Openings that wait at most.
const ROOM: usize = 16;
/// No pass yet.
const UNKNOWN: u64 = u64::MAX;
/// Where in a record's words the place ends,
const PLACE: usize = 3;
/// and where the axes begin.
const AXES: usize = 4;
/// The sum's domain, "X4LCELLS".
const DOMAIN: u64 = 0x5834_4c43_454c_4c53;

/// A sector that opened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Opened {
    /// Its key; 0: a free place.
    pub(super) sector: u64,
    /// The runtime ID of its cluster.
    pub(super) cluster: u64,
    /// The step from which on the cells can be filled anew.
    pub(super) from: u64,
}

impl Opened {
    /// None.
    const NONE: Self = Self { sector: 0, cluster: 0, from: 0 };

    /// It is to be done in step `tick`.
    fn is_due(self, tick: u64) -> bool {
        self.sector != 0 && self.from <= tick
    }
}

/// Where a view is: the runtime ID of the cluster, 0: not looked at yet; and the step it came there in, 0: long ago, or nobody
/// knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Lives {
    pub(super) cluster: u64,
    pub(super) since: u64,
}

impl Lives {
    /// The same view in step `tick`, when it is in `cluster`. `is_new`: it counts on every PC from now on, and not all of them
    /// know how long it is there. Nor do they when this is the first look at it: one of them may have joined just now.
    pub(super) fn now(self, cluster: u64, is_new: bool, tick: u64) -> Self {
        let since = match (is_new || self.cluster == 0, self.cluster == cluster) {
            (true, _) => 0,
            (false, true) => self.since,
            (false, false) => tick,
        };
        Self { cluster, since }
    }

    /// In step `tick` the rocks near it stand on this PC. `is_new`: see `now`; `is_own`: it is the view of this PC's player.
    pub(super) fn has_rocks(self, is_new: bool, is_own: bool, tick: u64) -> bool {
        (is_own || !is_new) && (self.since == 0 || tick >= self.since + SETTLED)
    }
}

/// Sectors that opened. The frame thread notes them, and X4's region thread takes them out, while that one waits.
static OPENED: [Cell<Opened>; ROOM] = [const { Cell::new(Opened::NONE) }; ROOM];
/// By a player's slot - 1.
static LIVES: [Cell<Lives>; PLAYERS_MAX] = [const { Cell::new(Lives { cluster: 0, since: 0 }) }; PLAYERS_MAX];
/// The views that counted on every PC at the last pass, bit slot - 1.
static VIEWS: AtomicU64 = AtomicU64::new(UNKNOWN);
/// The stores X4 fills in this pass as behind a load: bit by their place.
static NEAR_NONE: AtomicU32 = AtomicU32::new(0);
/// The stores of this pass, by their place, as X4 is given them: the further ones are the C half's own while that one is in use.
static STORES_NOW: [Cell<Address>; STANDINS] = [const { Cell::new(Address::NULL) }; STANDINS];
/// Those of them whose cells are to be the same on every PC: bit by their place.
static ALIKE: AtomicU32 = AtomicU32::new(0);
/// When the passes of this step began, in counts of the PC's clock, if cells are filled anew in them. 0: they are not.
static SINCE: AtomicU64 = AtomicU64::new(0);
/// The cells were filled anew: they are counted behind the step.
static COUNTS: AtomicBool = AtomicBool::new(false);

/// See the module's head.
const SWITCH: &CStr = c"X4MP_CELLS_LAID";
/// It is not `0`.
static LAYS: AtomicBool = AtomicBool::new(true);
/// The stores that are not in use before the passes of this step, or hold nothing: bit by their place.
static IDLE: AtomicU32 = AtomicU32::new(0);
/// See `sown_cz_laid`.
static LAID: AtomicU64 = AtomicU64::new(0);

/// See the module's head for all of these.
static FOR_SECTORS: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static FOR_VIEWS: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static MANY: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static SUM: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static ASIDE: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static STORES: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static HELD: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static LEFT_OUT: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static LONGEST: AtomicU64 = AtomicU64::new(0);
/// See `FOR_SECTORS`.
static FULL: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    OPENED.iter().for_each(|own| own.set(Opened::NONE));
    LIVES.iter().for_each(|own| own.set(Lives::default()));
    VIEWS.store(UNKNOWN, Relaxed);
    NEAR_NONE.store(0, Relaxed);
    ALIKE.store(0, Relaxed);
    IDLE.store(0, Relaxed);
    LAID.store(0, Relaxed);
    let mut text = [0_u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    LAYS.store(text.get(..length) != Some(b"0"), Relaxed);
    STORES_NOW.iter().for_each(|own| own.set(Address::NULL));
    COUNTS.store(false, Relaxed);
    [&SINCE, &FOR_SECTORS, &FOR_VIEWS, &MANY, &SUM, &ASIDE, &STORES, &HELD, &LEFT_OUT, &LONGEST, &FULL]
        .into_iter()
        .for_each(|own| own.store(0, Relaxed));
}

/// Every PC, in the step the sector with the key `sector` opens.
pub(super) fn opens(sector: u64) {
    let Some(own) = registry::find(leave::runtime_of(sector)).map(Address::of) else { return };
    let cluster = reach::cluster_of(own);
    if !cluster.is_null() {
        notes(Opened { sector, cluster: runtime_of(cluster), from: gate::tick() + WAITS });
    }
}

/// `opened` waits from now on.
pub(super) fn notes(opened: Opened) {
    let of = |sector: u64| OPENED.iter().find(|own| own.get().sector == sector);
    match of(opened.sector).or_else(|| of(0)) {
        Some(own) => own.set(opened),
        None => count(&FULL),
    }
}

/// The runtime ID of the live `object`.
fn runtime_of(object: Address) -> u64 {
    object.offset(component::RUNTIME_ID.offset).load_plain::<u64>()
}

/// X4 is to make no rock in step `tick` in the sector whose key `sector` says: its cells are not the same on every PC yet. Not
/// longer than `COMES` says, for there may be no pass over them.
pub(super) fn is_early(sector: impl FnOnce() -> u64, tick: u64) -> bool {
    let mut waiting =
        OPENED.iter().map(Cell::get).filter(|own| own.sector != 0 && tick <= own.from + COMES).peekable();
    waiting.peek().is_some() && {
        let sector = sector();
        waiting.any(|own| own.sector == sector)
    }
}

/// The same now, for a rock that is to lie in `zone`. It is counted.
pub(super) fn waits(zone: Address) -> bool {
    let waits = is_early(|| local::sector_key(zone.value()), gate::tick());
    if waits {
        count(&HELD);
    }
    waits
}

/// The cells of the open `sector` were filled anew since it opened: no pass of its own is still to come.
pub(super) fn is_filled(sector: u64) -> bool {
    OPENED.iter().all(|own| own.get().sector != sector)
}

/// The views `now` count on every PC, and `before` did at the last pass: those that are new, bit slot - 1. None: the same as
/// before, or it was the first pass.
pub(super) fn change(before: u64, now: u32) -> Option<u32> {
    let before = u32::try_from(before).ok()?;
    (before != now).then_some(now & !before)
}

/// The cells for the view of the player in `slot` are the same on every PC behind this pass: it counts on all of them, as `now` says,
/// and did before; `new`: see `change`.
pub(super) fn is_everyones(slot: u32, now: u32, new: Option<u32>) -> bool {
    (now & !new.unwrap_or(0)) >> (slot - 1) & 1 == 1
}

/// The view of the player in `slot`, if it counts on this PC: its place in the list, and the runtime ID of the cluster it is in.
fn view(slot: u32) -> Option<(usize, u64)> {
    let at = slot_index_find(slot).filter(|&at| at < STANDINS)?;
    let point = Some(view_point(at as u32)).filter(|own| !own.is_null())?;
    let cluster = ancestor(point, class_id::proposed::CLUSTER);
    (!cluster.is_null()).then(|| (at, runtime_of(cluster)))
}

/// Before X4's passes over the cells in a step, on its region thread, while the frame thread waits: the stores that hold what
/// is to be filled anew go to `empties`. `stores`: X4's own and those of the further views in use, null for the others.
pub(crate) fn before(stores: impl Iterator<Item = Address>, empties: impl Fn(Address)) {
    NEAR_NONE.store(0, Relaxed);
    ALIKE.store(0, Relaxed);
    IDLE.store(0, Relaxed);
    STORES_NOW.iter().for_each(|own| own.set(Address::NULL));
    if !super::requested() {
        return;
    }
    let (from, tick, own_slot) = (os::performance_counter(), gate::tick(), local_slot_now());
    let now = near::taken();
    let new = change(VIEWS.swap(now.into(), Relaxed), now);
    let is_due =
        |cluster: u64| OPENED.iter().any(|own| own.get().is_due(tick) && own.get().cluster == cluster);
    let is_anew = |cluster: u64| new.is_some() || is_due(cluster);
    let (mut near_none, mut alike) = (0, 0);
    for (slot, own) in (1..).zip(&LIVES) {
        let Some((at, cluster)) = view(slot) else { continue };
        let is_new = new.is_some_and(|new| new >> (slot - 1) & 1 == 1);
        let lives = own.get().now(cluster, is_new, tick);
        own.set(lives);
        alike |= u32::from(is_everyones(slot, now, new)) << at;
        near_none |= u32::from(is_anew(cluster) && lives.has_rocks(is_new, slot == own_slot, tick)) << at;
    }
    NEAR_NONE.store(near_none, Relaxed);
    ALIKE.store(alike, Relaxed);
    LEFT_OUT.fetch_add(near_none.count_ones().into(), Relaxed);
    let mut idle = 0;
    for (at, store) in stores.enumerate() {
        let cluster = if store.is_null() { 0 } else { holder(store) };
        if cluster == 0 {
            idle |= 1_u32.checked_shl(at as u32).unwrap_or(0);
        } else if is_anew(cluster) {
            empties(store);
            lays(store);
            count(&STORES);
        }
    }
    IDLE.store(idle, Relaxed);
    let mut is_done = new.is_some();
    FOR_VIEWS.fetch_add(is_done.into(), Relaxed);
    for own in OPENED.iter().filter(|own| own.get().is_due(tick)) {
        own.set(Opened::NONE);
        count(&FOR_SECTORS);
        is_done = true;
    }
    if is_done {
        SINCE.store(from.cast_unsigned(), Relaxed);
    }
}

/// X4 lays the cells of the `store`, which holds nothing, in its one order before it goes over them (see the module's head).
pub(super) fn lays(store: Address) {
    if LAYS.load(Relaxed) {
        store.offset(region_store::proposed::GRID_LAID).store_plain::<u8>(0);
        count(&LAID);
    }
}

/// The live `rock` of `field` lies in a cell that is there, with content, in a store that keeps the `cluster`: the record of how it
/// lies can go back into it. Where nobody looks on there is none, and X4 makes the cell anew out of its own number. Asked outside
/// the passes: a store is in use from one pass to the next, so these are the ones C goes by for the record (rc_fs_return).
pub(super) fn has_cell(field: Address, rock: Address, cluster: Address) -> bool {
    let (id, level) = (runtime_of(cluster), level_of(field));
    let Some(place) = share::place_in(rock, cluster).filter(|_| id != 0 && level > 0) else {
        return false;
    };
    let mut stores = STORES_NOW.iter().map(Cell::get).filter(|own| !own.is_null());
    stores.any(|own| holder(own) == id && holds(own, level, place))
}

/// X4 is about to go over the cells of `store`, for the view at the place `at` in this PC's list.
pub(crate) fn begins(at: usize, store: Address) {
    if let Some(own) = STORES_NOW.get(at) {
        own.set(store);
    }
    if IDLE.load(Relaxed).checked_shr(at as u32).unwrap_or(0) & 1 == 1 && !store.is_null() {
        lays(store);
    }
    if NEAR_NONE.load(Relaxed) >> at & 1 == 1 && !store.is_null() {
        store.offset(region_store::proposed::FIRST_PASS).store_plain::<u8>(1);
    }
}

/// X4 is through with all cells in this step.
pub(crate) fn behind() {
    let from = SINCE.swap(0, Relaxed);
    if from != 0 {
        LONGEST.fetch_max(us_since(from.cast_signed()), Relaxed);
        COUNTS.store(true, Relaxed);
    }
}

/// Behind a step, on the frame thread: when the cells were filled anew in it, what those of the sectors that are nobody's have
/// now.
pub(super) fn go() {
    if !COUNTS.swap(false, Relaxed) {
        return;
    }
    let is_nobodys = |zone: Address| match local::sector_key(zone.value()) {
        0 => false,
        sector => decides(sector) == Decides::Everyone && is_filled(sector),
    };
    ASIDE.fetch_add(OPENED.iter().any(|own| own.get().sector != 0).into(), Relaxed);
    let (mut many, mut sum) = (0, 0_u64);
    let alike = ALIKE.load(Relaxed);
    let stores =
        STORES_NOW.iter().enumerate().filter(|&(at, _)| alike >> at & 1 == 1).map(|(_, own)| own.get());
    for store in stores.filter(|own| !own.is_null()) {
        for cell in levels(store).flat_map(entries) {
            all_records(cell, is_nobodys, |known| {
                many += 1;
                sum = sum.wrapping_add(word_of(&spun::words(known)));
            });
        }
    }
    MANY.fetch_add(many, Relaxed);
    // A pass that found no record says nothing: while a player is dead their PC has no view that counts and goes over the cells
    // later, for the view and the opening in one (MEASURED, home448-0595w16: the sum unlike from there on, the records alike).
    if many != 0 {
        SUM.store(lockstep::seed(SUM.load(Relaxed) ^ DOMAIN, sum, many, 0, 0, 0), Relaxed);
    }
}

/// One number for what a record says: where the rock lies, and how it lies and moves.
pub(super) fn word_of(words: &[u32]) -> u64 {
    let all = words[..PLACE].iter().chain(&words[AXES..]);
    all.fold(DOMAIN, |sum, &own| lockstep::mix(sum ^ u64::from(own)))
}

/// The part of the `PERF_FRESH` row.
pub(super) fn fresh_fields(row: &mut Row<'_>) {
    row.u64("sown_cz_opened", FOR_SECTORS.load(Relaxed));
    row.u64("sown_cz_views", FOR_VIEWS.load(Relaxed));
    row.u64("sown_cz_many", MANY.load(Relaxed));
    row.hex64("sown_cz_sum", SUM.load(Relaxed));
    row.u64("sown_cz_stores", STORES.load(Relaxed));
    row.u64("sown_cz_held", HELD.load(Relaxed));
    row.u64("sown_cz_near", LEFT_OUT.load(Relaxed));
    row.u64("sown_cz_us", LONGEST.load(Relaxed));
    row.u64("sown_cz_full", FULL.load(Relaxed));
    row.u64("sown_cz_aside", ASIDE.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_cz_laid", LAID.load(Relaxed));
}

/// What C asks (determinism/attention/region_camera).
mod to_c {
    use x4::Address;

    x4::c_api_function! { [] x4sown cells_before(stores: Address, many: u32, empties: extern "C" fn(Address)) = {
        let of = |at: usize| stores.offset(at * size_of::<usize>()).load_plain::<Address>();
        super::before((0..many as usize).map(of), |store| empties(store));
    } }

    x4::c_api_function! { [] x4sown cells_begin(at: u32, store: Address) = super::begins(at as usize, store) }

    x4::c_api_function! { [] x4sown cells_behind() = super::behind() }
}

//! The plans people walk by in an interior (determinism/navigation/nav_mesh) of a sector that stands between its hand-over and
//! its opening (`equal`). X4 has one made where somebody is near. In a sector with an owner each PC makes its own and takes it
//! when it is built (nav_mesh/owned.h says why): the owner's for his player, and the others' from the step on in which that player's
//! view counts on theirs, as the sector is about to be nobody's (`near`). From its opening on all of them take a plan in the same
//! step. One that is under way then would come to this PC alone, in a step of its own, and the people would walk by it here
//! first. So a PC says that it has the same as the others when it has these plans, too, for at most `PATIENCE` steps.
//! One X4 asks for behind that word was still taken by each PC when it had built it, and the opening could fall between two of them.
//! So in all that time every PC takes a plan of such a sector in the same step (`is_shared`; nav_mesh/owned.h).
//!
//! WHERE THE PLANS UNDER WAY ARE THE SAME EVERYWHERE NOBODY WAITS FOR THEM. X4 makes one plan at a time, and each keeps its thread
//! for ten steps and more, until all PCs take it. MEASURED (near17-shots-b): a player came into a battle, 64 ships near them wanted
//! a plan, and 43 of those were still to come when both PCs had waited `PATIENCE` steps and the sector opened all the same. All 34
//! plans from the hand-over on were taken and let out in the same step on both PCs, the ones behind the opening, too: the 139 steps
//! had been for nothing. So each PC tells with its mark one number of the plans under way (`lane`), as they were in the step a look
//! was done in, which is one for all: what waits in which order, and which one is in hand since when. Where that is the same
//! everywhere the next ones come in the same steps, whether the sector is open or not, and it opens.
//! WHERE THEY ARE NOT, as when its owner's player had been there before, only what not all have is made before the opening.
//! Until kit 0522 a PC said so when it had none at all any more, and told with its mark a bit for each, one of 64. MEASURED
//! (kit 0521, near21-fly-shot): with 76 plans on one PC and 88 on the other nearly every bit was set, one plan went out of its
//! turn, the sector stood for 265 steps, 178 of them for its plans alone (kit 0520: 423), and opened with 40 and more still to
//! come, which came in other steps on each PC. So in the step all know that their plans are not the same each PC tells its
//! whole row (`begins`), and none of these plans goes on. When all rows have come each PC knows which of its own some other one
//! lacks or has otherwise: those hurry, and are let out as they are built. It says so when it has none of those left, and the
//! last word opens the sector. What all have is everybody's from then on: the same plans in the same sets, begun in one step
//! (nav_mesh/in_turn.h).
//! `sown_fp_rows` (rows all have told) and `sown_fp_common` (plans in all of them) are the same on every PC; the first above 0
//! says that this stands. `sown_fp_odd` is each PC's own: plans it made before the opening, as another PC did not have them so.
//! `sown_fp_unsent` (steps a row could not go) and `sown_fp_stale` (rows of a step nobody asks for any more) should stay 0.
//! Not covered: X4 asks again for a plan that hurries on one PC and was made on the other already.
//! That holds on every way to an opening, also where the marks were others and a closer look found nothing: what was told of the
//! plans in a look at all stands through a closer one, and who had not told it yet does so there.
//! `sown_fp_alike` (openings with plans under way that were the same), `sown_fp_unlike` (looks where they were not) and
//! `sown_fp_blind` (openings before that was known: only one by force) are the same on every PC; the first above 0 says that this
//! stands. `sown_fp_waits` is each PC's own: steps it waited because they were not.
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::{Address, Cell, Row, gate, registry};

use super::records::{self, Numbers};
use super::values::Reader;
use super::{PLAN, equal, local, pieces};
use crate::determinism::attention::view_points::PLAYERS_MAX;

/// Steps a PC waits for its plans in one look at a sector, at most: some ten seconds. MEASURED in 21 games: a plan takes 0.1 to
/// 0.5 seconds, the longest took 3.1, and up to 22 waited at one time (in one battle 124).
const PATIENCE: u64 = 200;
/// Plans of a row, at most: as many as C sets aside (`NMESH_IDS` in owned.h, the two go together). A plan there is no room for is
/// told to nobody, and `is_any_left` would not see it: its sector could open before it is made. MEASURED: 345 at one time.
pub(super) const ROOM: usize = 1024;
/// What a PC tells of its plans when none is under way (`lane`),
pub(super) const NOTHING: u64 = 1;
/// and before it has looked.
pub(super) const UNSEEN: u64 = 0;
/// What an EQUAL record with a PC's row has as MORE (`equal`).
const IS_ROW: u64 = 2;

/// C's part (determinism/navigation/nav_mesh/owned.h).
#[repr(C)]
#[derive(Clone, Copy)]
struct Doors {
    /// One number of the plans under way that every PC asks for, in the order X4 takes them, and of the one in hand; `NOTHING`:
    /// none.
    lane: extern "C" fn() -> u64,
    /// This PC's row of the sectors that are handed over: the runtime IDs of the interiors, and a number for each of what it is on
    /// every PC and how it waits, 0: nobody can say. At most so many; how many they are. The one in hand is not among them: it
    /// hurries.
    row: extern "C" fn(*mut u64, *mut u64, u32) -> u32,
    /// These, so many, hurry from now on.
    hurry: extern "C" fn(*const u64, u32),
    /// The interiors whose plans hurry and are not out yet, at most so many; how many they are.
    hurried: extern "C" fn(*mut u64, u32) -> u32,
    /// The interiors whose plans are not out yet, whoever asked for them, one perhaps more than once: at most so many; how many.
    waiting: extern "C" fn(*mut u64, u32) -> u32,
}

/// The numbers of a row, 0 behind its last one.
type Marks = [u64; ROOM];

/// The rows all PCs tell of one step.
#[derive(Clone, Copy)]
struct Rows {
    /// That step, the same on every PC; 0: nobody had to tell one yet.
    since: u64,
    /// The sector whose look asked for them.
    key: u64,
    /// The slots whose row has come, a bit for each.
    came: u32,
    /// This PC's is on its way,
    is_out: bool,
    /// and all have come: what hurries is known.
    is_over: bool,
}

impl Rows {
    /// Nobody has told any.
    const NONE: Self = Self { since: 0, key: 0, came: 0, is_out: false, is_over: false };
}

/// See `Doors`; None: X4 makes its plans as it does alone.
static DOORS: Cell<Option<Doors>> = Cell::new(None);
/// The rows of the last step they were asked for in,
static ROWS: Cell<Rows> = Cell::new(Rows::NONE);
/// this PC's own: the interiors and their numbers,
static OWN: Cell<[Marks; 2]> = Cell::new([[0; ROOM]; 2]);
/// and what each slot has told.
static TOLD: [Cell<Marks>; PLAYERS_MAX] = [const { Cell::new([0; ROOM]) }; PLAYERS_MAX];

/// Steps in which a sector waited for this PC's plans: each PC's own number.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Looks this PC ended with a plan under way. Must stay 0.
static LATE: AtomicU64 = AtomicU64::new(0);
/// Sectors that opened with plans under way, the same on every PC,
static ALIKE: AtomicU64 = AtomicU64::new(0);
/// looks in which some PC had others,
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// and sectors that opened before all had told that theirs are the same: all three are the same on every PC.
static BLIND: AtomicU64 = AtomicU64::new(0);
/// Steps all rows of which have come,
static COMPLETE: AtomicU64 = AtomicU64::new(0);
/// and the plans that were in every one: both are the same on every PC.
static COMMON: AtomicU64 = AtomicU64::new(0);
/// This PC's own: plans it had, and somebody not, or otherwise,
static ODD: AtomicU64 = AtomicU64::new(0);
/// steps its row did not go in, for want of room,
static UNSENT: AtomicU64 = AtomicU64::new(0);
/// and rows of a step that is over.
static STALE: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let counters = [&WAITED, &LATE, &ALIKE, &UNLIKE, &BLIND, &COMPLETE, &COMMON, &ODD, &UNSENT, &STALE];
    counters.iter().for_each(|own| own.store(0, Relaxed));
    ROWS.set(Rows::NONE);
}

/// What this PC tells of its plans, as they are after this step.
pub(super) fn lane() -> u64 {
    DOORS.get().map_or(NOTHING, |doors| (doors.lane)().max(NOTHING))
}

/// All who are `there`, a bit for each slot, have told the same of their plans, or not the same. None: somebody has told nothing.
pub(super) fn are_alike(lanes: &[u64; PLAYERS_MAX], there: u32) -> Option<bool> {
    let first = of_those(lanes, there).next();
    let is_told = of_those(lanes, there).all(|own| own != 0);
    is_told.then(|| of_those(lanes, there).all(|own| Some(own) == first))
}

/// What the slots have told that are `there`.
fn of_those(told: &[u64; PLAYERS_MAX], there: u32) -> impl Iterator<Item = u64> + '_ {
    told.iter().enumerate().filter(move |&(at, _)| there >> at & 1 == 1).map(|(_, own)| *own)
}

/// Every PC in the same step: all have told of their plans in a look at the sector `key`, and those are not the same everywhere.
/// This PC's row is what it is now; `go` tells it.
pub(super) fn begins(key: u64) {
    UNLIKE.fetch_add(1, Relaxed);
    let mut own = [[0; ROOM]; 2];
    if let Some(doors) = DOORS.get() {
        let [ids, marks] = &mut own;
        (doors.row)(ids.as_mut_ptr(), marks.as_mut_ptr(), ROOM as u32);
    }
    OWN.set(own);
    TOLD.iter().for_each(|row| row.set([0; ROOM]));
    ROWS.set(Rows { since: gate::tick().max(1), key, ..Rows::NONE });
}

/// Every PC after step `tick`: this PC's row goes out, and when those of all who are `there` have come it knows what hurries.
pub(super) fn go(tick: u64, there: u32) {
    let mut rows = ROWS.get();
    if rows.since == 0 || rows.is_over {
        return;
    }
    if !rows.is_out {
        let about = [rows.key, IS_ROW, rows.since];
        let [ids, marks] = OWN.get();
        let row = || marks[..ids.iter().take_while(|&&id| id != 0).count()].iter().copied();
        let told =
            pieces::post_with(records::EQUAL, tick, about, equal::tell_beside, |room| write(room, row()));
        rows.is_out = told.is_some();
        UNSENT.fetch_add((!rows.is_out).into(), Relaxed);
    }
    if rows.came & there == there {
        rows.is_over = true;
        COMPLETE.fetch_add(1, Relaxed);
        sort(there);
    }
    ROWS.set(rows);
}

/// What not every one of those `there` has so hurries.
fn sort(there: u32) {
    let [ids, marks] = OWN.get();
    let told = core::array::from_fn(|at| TOLD[at].get());
    let mut odd = [0; ROOM];
    let mut count = 0;
    for (&id, &mark) in ids.iter().zip(&marks).take_while(|&(&id, _)| id != 0) {
        if is_common(mark, &told, there) {
            COMMON.fetch_add(1, Relaxed);
        } else {
            odd[count] = id;
            count += 1;
        }
    }
    ODD.fetch_add(count as u64, Relaxed);
    if let Some(doors) = DOORS.get() {
        (doors.hurry)(odd.as_ptr(), count as u32);
    }
}

/// The plan with the number `mark` is in the rows of all who are `there`.
pub(super) fn is_common(mark: u64, told: &[Marks; PLAYERS_MAX], there: u32) -> bool {
    let mut rows = told.iter().enumerate().filter(|&(at, _)| there >> at & 1 == 1);
    mark != 0 && rows.all(|(_, row)| row.contains(&mark))
}

/// An EQUAL record with these numbers names a row.
pub(super) const fn is_row(numbers: &Numbers) -> bool {
    numbers[pieces::MORE] == IS_ROW
}

/// Every PC: `slot` told its row.
pub(super) fn record(slot: u32, numbers: &Numbers) {
    let mut rows = ROWS.get();
    let told = TOLD.get((slot as usize).wrapping_sub(1)).filter(|_| numbers[pieces::PART] == rows.since);
    let Some((place, row)) = told.zip(pieces::fetch(slot, numbers).and_then(read)) else {
        STALE.fetch_add(1, Relaxed);
        return;
    };
    place.set(row);
    rows.came |= 1 << (slot - 1);
    ROWS.set(rows);
}

/// How many there are, and each of the `row`: the bytes, None: there is no room.
pub(super) fn write(room: &mut [u8], row: impl Iterator<Item = u64> + Clone) -> Option<usize> {
    let mut used = 0;
    for own in core::iter::once(row.clone().count() as u64).chain(row) {
        room.get_mut(used..used + size_of::<u64>())?.copy_from_slice(&own.to_le_bytes());
        used += size_of::<u64>();
    }
    Some(used)
}

/// What `write` wrote.
pub(super) fn read(bytes: &[u8]) -> Option<Marks> {
    let mut from = Reader(bytes);
    let count = from.long()?;
    let mut row = [0; ROOM];
    for own in row.iter_mut().take(usize::try_from(count).ok()?) {
        *own = from.long()?;
    }
    Some(row)
}

/// X4 has yet to make a plan here of an interior whose runtime ID `is_one` says yes to, or has it in hand.
pub(super) fn is_any_left(is_one: impl Fn(u64) -> bool) -> bool {
    let Some(doors) = DOORS.get() else { return false };
    let mut all = [0; 2 * ROOM];
    let count = (doors.waiting)(all.as_mut_ptr(), all.len() as u32) as usize;
    all.into_iter().take(count).any(is_one)
}

/// The object with this runtime ID lies in the sector `key`.
fn is_in(key: u64, runtime: u64) -> bool {
    registry::find(runtime).is_some_and(|own| local::sector_key(Address::of(own).value()) == key)
}

/// Every PC in the same step: a sector opens of whose plans all who are `there` have told `lanes`.
pub(super) fn opens(lanes: &[u64; PLAYERS_MAX], there: u32) {
    match are_alike(lanes, there) {
        Some(true) => ALIKE.fetch_add(of_those(lanes, there).any(|own| own > NOTHING).into(), Relaxed),
        _ => BLIND.fetch_add(1, Relaxed),
    };
}

/// So many `steps` after a look at the sector `key` began: this PC has made what not all have of its plans, or it has waited long
/// enough.
pub(super) fn are_there(key: u64, steps: u64) -> bool {
    let Some(doors) = DOORS.get() else { return true };
    let mut all = [0; ROOM];
    let count = (doors.hurried)(all.as_mut_ptr(), ROOM as u32) as usize;
    if ROWS.get().is_over && !all.iter().take(count).any(|&runtime| is_in(key, runtime)) {
        return true;
    }
    let is_late = steps > PATIENCE;
    (if is_late { &LATE } else { &WAITED }).fetch_add(1, Relaxed);
    is_late
}

/// The object at `object` lies in a sector that was handed over and is not open yet. The same on every PC.
fn is_shared(object: usize) -> bool {
    PLAN.place_of(local::sector_key(object)).is_some_and(equal::is_standing)
}

/// Some sector has an owner in the step running now. The same on every PC.
fn has_owner() -> bool {
    (0..PLAN.count()).any(|at| PLAN.named(at).is_some_and(|(_, slot)| slot != 0))
}

/// The part of the `PERF_UNLIKE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_fp_waits", WAITED.load(Relaxed));
    row.u64("sown_fp_late", LATE.load(Relaxed));
}

/// The part of the `PERF_LATEST` row.
pub(super) fn latest_fields(row: &mut Row<'_>) {
    row.u64("sown_fp_rows", COMPLETE.load(Relaxed)).u64("sown_fp_common", COMMON.load(Relaxed));
    row.u64("sown_fp_odd", ODD.load(Relaxed)).u64("sown_fp_unsent", UNSENT.load(Relaxed));
    row.u64("sown_fp_stale", STALE.load(Relaxed));
}

/// The part of the `PERF_HANDS` row: the same on every PC.
pub(super) fn lane_fields(row: &mut Row<'_>) {
    row.u64("sown_fp_alike", ALIKE.load(Relaxed));
    row.u64("sown_fp_unlike", UNLIKE.load(Relaxed)).u64("sown_fp_blind", BLIND.load(Relaxed));
}

/// What C calls (determinism/navigation/nav_mesh/owned.h), when X4's thread for the plans is taken.
mod to_c {
    x4::c_api_function! { [] x4sown plans_by(doors: *const super::Doors) =
    super::DOORS.set(x4::c::slice(doors, 1).first().copied()) }
    x4::c_api_function! {
        [] x4sown object_shared(object: usize) -> i32 = i32::from(super::is_shared(object))
    }
    x4::c_api_function! { [] x4sown has_owner() -> i32 = i32::from(super::has_owner()) }
    x4::c_api_function! { [] x4sown plan_sector(object: usize) -> u64 = super::local::any_sector_key(object) }
    x4::c_api_function! { [] x4sown plans_rest() -> i32 = i32::from(super::equal::plans_rest()) }
}

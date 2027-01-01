//! A SECTOR THAT STANDS STILL FOR ITS TURN IS READ WHILE THE FRAME WAITS FOR THE RELAY'S WORD. Behind a step's report the frame
//! thread has nothing to do until the word for the next step is here, or that step is due. MEASURED (cost53s-fly-b, 0553s, busy
//! save, two PCs): 2.1 and 4.8 ms a step in the mean, half of these waits longer than 1.3 and 2.1. And reading such a sector is
//! the dearest thing an owner does in its steps (`every_step::READS`, 0557: 0.52 to 0.65 ms a step). So a sector that is
//! chosen and listed in a step is left (`takes`), and what waits for its ships is carried out (`turns::Doors::leave`); then the
//! frame thread itself reads it, a portion at a time, wherever it would sleep (`read`). What the wait had no room for the next
//! step reads, as before. All else of a turn stays where it was: which sector, its list, what is told of it and when.
//! TWO PCS CAN NOT GET ANOTHER RESULT BY IT: how fast an owner reads only says in which step its record comes, and that is one
//! for all (`turns`). What it must not do is read another world than the end of that step's turns had. READING: until the
//! next step no script, no record and no crossing runs; X4's two passes over traffic and regions are waited for before the
//! report goes, and where one runs all the same nothing is read; the passes made ahead of their step are off in every game
//! with owners (`switches`); menus and pictures are made by the thread that reads, so never beside it.
//! What nobody can promise by reading is what X4's other threads do. So there is a proof (2): the objects are looked at where they
//! were read before, at the end of the turns, and read again in the wait, and the two are compared: `sown_iw_unlike` has to be 0.
//! That costs more than it saves, so only the games that prove it name it; 1 reads in the wait alone.
//! NOT for a sector that is handed over, whose ships may fly while it is read, and not while a save, somebody who joins or a
//! resync is near (`QUIET`).
//! `X4MP_SECTOR_WAIT`: 0 as before (unset, until these games had no difference), 1, 2. Each PC may have its own. By turns in one
//! game: `X4MP_AB_OF=sector_wait` (`perf::ab`); a sector that was left in an on half is still read in the waits behind it.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Row, gate, os};

use super::pieces::us_since;
use super::turns::{self, Doors};
use super::{carried, hold, saves, travel};
use crate::determinism::flight::spline_phase::beside;
use crate::perf::ab::{self, Change};
use crate::presentation::render::render_frames;

/// See the head.
const SWITCH: &CStr = c"X4MP_SECTOR_WAIT";
/// Its values: all is read in the steps,
const OFF: u64 = 0;
/// or in the wait what is looked at before, too.
const TWICE: u64 = 2;
/// Objects read at once, a quarter of what a step reads at once. Nobody knows when the word for the next step comes: a portion
/// begins whatever is left of that wait, and when the word comes meanwhile the step begins later by the rest of it.
const PORTION: u32 = 64;
/// So many objects are looked at before, at most: the others are left to the next step.
const LOOKED: u32 = 1_024;
/// So many steps nothing is read in the wait behind one in which a save, somebody who joins or a resync was near.
pub(super) const QUIET: u64 = 8;
/// So many sectors are read in their steps when a wait had no room for the one that was left: that one stood a step longer.
const AGAIN: u64 = 16;
/// What a portion takes before one was read, in microseconds.
const FIRST_US: u64 = 200;

/// See `SWITCH`.
static MODE: AtomicU64 = AtomicU64::new(OFF);
/// The step behind which may be read now; 0: none.
static OPEN: AtomicU64 = AtomicU64::new(0);
/// A sector was left in this step that would have been read in it.
static IS_LEFT: AtomicBool = AtomicBool::new(false);
/// Objects looked at before that are not read yet.
static KEPT: AtomicU64 = AtomicU64::new(0);
/// Portions read in this wait.
static NOW: AtomicU64 = AtomicU64::new(0);
/// The microseconds of the portion behind which the frame did not sleep any more.
static LAST_US: AtomicU64 = AtomicU64::new(0);
/// What a portion took of late.
static EACH_US: AtomicU64 = AtomicU64::new(FIRST_US);
/// Sectors that are read in their steps before one is left again.
static SPARED: AtomicU64 = AtomicU64::new(0);
/// The last step in which a save, somebody who joins or a resync was near; 0: none was.
static LOUD: AtomicU64 = AtomicU64::new(0);

/// Sectors that were left,
static LEFT: AtomicU64 = AtomicU64::new(0);
/// and those of them the wait had no room for.
static NONE: AtomicU64 = AtomicU64::new(0);
/// Portions read in waits,
static PORTIONS: AtomicU64 = AtomicU64::new(0);
/// and their microseconds.
static US: AtomicU64 = AtomicU64::new(0);
/// Waits that were over when their last portion was,
static LATE: AtomicU64 = AtomicU64::new(0);
/// and the microseconds of these portions: by so much the next steps began later at most.
static LATE_US: AtomicU64 = AtomicU64::new(0);
/// Waits in which nothing was read, for X4's thread still worked out ships' routes (`X4MP_ROUTES_BESIDE`): none are expected, it
/// is home before X4's job engine, and both waits lie behind that.
static ROUTES: AtomicU64 = AtomicU64::new(0);
/// Orders carried out in waits: their ships were given them behind the turns. Goal 0.
static ORDERS: AtomicU64 = AtomicU64::new(0);
/// Objects compared,
static COMPARED: AtomicU64 = AtomicU64::new(0);
/// those that were otherwise in the wait than at the end of the turns, goal 0,
static UNLIKE: AtomicU64 = AtomicU64::new(0);
/// and the first of them: its key, and what of it, four bits for each section of a turn.
static FIRST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

/// Another session begins.
pub(super) fn forget() {
    MODE.store(turns::number(SWITCH).filter(|&mode| mode <= TWICE).unwrap_or(OFF), Relaxed);
    IS_LEFT.store(false, Relaxed);
    EACH_US.store(FIRST_US, Relaxed);
    let all = [
        &OPEN, &KEPT, &NOW, &LAST_US, &SPARED, &LOUD, &LEFT, &NONE, &PORTIONS, &US, &LATE, &LATE_US, &ROUTES,
    ];
    all.into_iter().chain([&ORDERS, &COMPARED, &UNLIKE]).chain(&FIRST).for_each(|own| own.store(0, Relaxed));
}

/// Behind step `tick`, with `loud` the last step in which a save, somebody who joins or a resync was near: none is.
pub(super) const fn is_quiet(tick: u64, loud: u64) -> bool {
    loud == 0 || tick > loud + QUIET
}

/// A portion that takes `each` microseconds fits into the `room` there is, with a quarter to spare.
pub(super) const fn fits(room: u64, each: u64) -> bool {
    room / 5 >= each / 4
}

/// What a portion takes of late: `each` until now, and this one took `us`.
pub(super) const fn of_late(each: u64, us: u64) -> u64 {
    (3 * each + us) / 4
}

/// See `is_quiet`. Every step asks.
fn is_quiet_now(tick: u64) -> bool {
    let is_near = saves::is_on() || hold::is_near() || travel::all_leave() || travel::hurries();
    if is_near || travel::others_rest() {
        LOUD.store(tick, Relaxed);
    }
    is_quiet(tick, LOUD.load(Relaxed))
}

/// The turns of a step begin: what was read since the last ones is compared with what was looked at then.
pub(super) fn closes(doors: &Doors) {
    if MODE.load(Relaxed) != TWICE || KEPT.swap(0, Relaxed) == 0 {
        return;
    }
    let mut told = [0; 3];
    let unlike = (doors.same)(told.as_mut_ptr());
    let [compared, key, sections] = told;
    COMPARED.fetch_add(compared, Relaxed);
    if let Ok(more @ 1..) = u64::try_from(unlike)
        && UNLIKE.fetch_add(more, Relaxed) == 0
    {
        FIRST[0].store(key, Relaxed);
        FIRST[1].store(sections, Relaxed);
    }
}

/// Behind step `tick`: a sector that stands still was chosen and listed just now. It is left for the wait.
pub(super) fn takes(tick: u64) -> bool {
    if MODE.load(Relaxed) == OFF || !ab::on(Change::SectorWait) || !is_quiet_now(tick) {
        return false;
    }
    let spared = SPARED.load(Relaxed);
    SPARED.store(spared.saturating_sub(1), Relaxed);
    if spared == 0 {
        LEFT.fetch_add(1, Relaxed);
        IS_LEFT.store(true, Relaxed);
    }
    spared == 0
}

/// The turns of step `tick` are over. `is_read`: the sector that is read stands still, and some of it is left.
pub(super) fn opens(doors: &Doors, tick: u64, is_read: bool) {
    let mode = MODE.load(Relaxed);
    if mode == OFF || !is_quiet_now(tick) || !is_read {
        return;
    }
    let kept = (doors.leave)(tick, if mode == TWICE { LOOKED } else { 0 });
    if let Ok(kept) = u64::try_from(kept) {
        // One more, so that `closes` knows it when all of them were read.
        KEPT.store(if mode == TWICE { kept + 1 } else { 0 }, Relaxed);
        OPEN.store(tick, Relaxed);
    }
}

/// The frame thread would sleep now for `room` microseconds, `u64::MAX`: nobody knows how long. True: it read a portion instead,
/// and looks again whether it still has to wait.
pub(crate) fn read(room: u64) -> bool {
    let tick = OPEN.load(Relaxed);
    let is_twice = MODE.load(Relaxed) == TWICE;
    let looked = if is_twice { KEPT.load(Relaxed).saturating_sub(1) } else { PORTION.into() };
    let may = tick != 0 && looked != 0 && fits(room, EACH_US.load(Relaxed)) && gate::on_frame_thread();
    if may && beside::is_out() {
        ROUTES.fetch_add(1, Relaxed);
        return false;
    }
    if !may || render_frames::passes_run() {
        LAST_US.store(0, Relaxed);
        return false;
    }
    let from = os::performance_counter();
    let orders = carried::before_reading();
    let most = PORTION.min(u32::try_from(looked).unwrap_or(PORTION));
    let goes_on = turns::read_left(tick, most);
    ORDERS.fetch_add(carried::before_reading() - orders, Relaxed);
    if is_twice {
        KEPT.fetch_sub(most.into(), Relaxed);
    }
    if !goes_on {
        OPEN.store(0, Relaxed);
    }
    let us = us_since(from);
    EACH_US.store(of_late(EACH_US.load(Relaxed), us), Relaxed);
    LAST_US.store(us, Relaxed);
    US.fetch_add(us, Relaxed);
    PORTIONS.fetch_add(1, Relaxed);
    NOW.fetch_add(1, Relaxed);
    true
}

/// The next step begins: the wait is over.
pub(crate) fn step_begin() {
    OPEN.store(0, Relaxed);
    let portions = NOW.swap(0, Relaxed);
    if IS_LEFT.swap(false, Relaxed) && portions == 0 {
        NONE.fetch_add(1, Relaxed);
        SPARED.store(AGAIN, Relaxed);
    }
    let late = LAST_US.swap(0, Relaxed);
    LATE.fetch_add((late != 0).into(), Relaxed);
    LATE_US.fetch_add(late, Relaxed);
}

/// The session stops: no wait reads any more.
pub(super) fn ends() {
    OPEN.store(0, Relaxed);
}

/// The part of the `PERF_YOUNG` row, each PC's own.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_iw", MODE.load(Relaxed));
    row.u64("sown_iw_left", LEFT.load(Relaxed)).u64("sown_iw_none", NONE.load(Relaxed));
    row.u64("sown_iw_portions", PORTIONS.load(Relaxed)).u64("sown_iw_us", US.load(Relaxed));
    row.u64("sown_iw_late", LATE.load(Relaxed)).u64("sown_iw_late_us", LATE_US.load(Relaxed));
    row.u64("sown_iw_orders", ORDERS.load(Relaxed)).u64("sown_iw_routes", ROUTES.load(Relaxed));
    row.u64("sown_iw_twice", COMPARED.load(Relaxed)).u64("sown_iw_unlike", UNLIKE.load(Relaxed));
    row.hex_u64("sown_iw_first", FIRST[0].load(Relaxed));
    row.hex_u64("sown_iw_parts", FIRST[1].load(Relaxed));
}

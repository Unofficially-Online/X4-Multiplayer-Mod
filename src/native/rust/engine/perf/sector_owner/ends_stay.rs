//! WHAT A RECORD ENDS IS NOT PICKED UP ALIVE. A record has X4 end somebody in the same step on every PC (`leave::die`): X4 posts the
//! end, and it comes with the next step. In between the scripts of the owner's ships go on, on the owner's PC alone. When one of
//! them takes just that thing in, or on its rope, X4 calls the end off that it waits with (READING, 0x7d32a0 and 0x7e0d80). In
//! X4 alone that is right: whoever has the thing by then decides about it. Here the others have ended it, and nobody takes
//! that back: the thing lived on at its owner, was found by radars there, and what they saw was told of somebody the others had
//! no longer.
//! MEASURED (b1-0568rp-trade, kit 0568rp, both PCs): a piece of ore made on both in 2,508 is told dead in 3,425; it goes on player 1's
//! PC and lives on player 2's, its owner's (`sown_ud_lives_now` 0|1). Between 3,380 and 3,440 a mining ship of that PC picks up one
//! thing (`sown_dd`, 0x7f9: 29 to 30), and none again before 4,460. In 4,394 a radar there finds the piece, from 4,400 on
//! `sown_kn_sum` is unlike, and in 4,438 it ends there, too. INFERENCE: that the thing picked up is that piece.
//!
//! So these two calls of X4 lead here: an end that a record told for now stays, and comes with the next step as on every PC. All
//! else is called off as ever: an end told for later, or that of a wreck. The ship has the thing until then, and its script
//! hears of the end as of any.
//!
//! In `PERF_SINCE`, each PC's own: `sown_uo_state`: 1 ours, 2 refused; `sown_uo_asked`: how often X4 was to call an end off here;
//! `sown_uo_stays`: those that stay for a record, above 0 THIS CURE HAS DONE SOMETHING; `sown_uo_none`: those a record told and X4
//! waits with none of, where there was nothing to keep; `sown_uo_last`: the last of both, the step and the key. `sown_ud_lives_now` is 0 then (`undone`).
//! NOT COVERED: a script that makes a thing stay for good in that very step (0x6d1a70), for no owner's script read so far does.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::facts::{self, Function, SiteKind};
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, gate, image};

use super::events::count;
use super::lasts::Lasts;
use super::{ahead, books, leave, undone};

/// X4 no longer waits with the events of the kind `kind` of `thing` that come at `since` or later; -1: with none of them.
type CallOffFn = extern "C" fn(thing: Address, kind: i32, since: f64);
/// It.
const CALL_OFF: Function = Function::new(0x99_a870, 0, c"", c"event_source.cancel_pending_events_99a870");

/// Its calls for the end of what a ship takes in, and of what goes on a rope.
static CALLS: [facts::Site; 2] = [
    facts::Site::new(0x7d_36ed, &[], None, CALL_OFF.rva, SiteKind::Call, 0),
    facts::Site::new(0x7e_10ef, &[], None, CALL_OFF.rva, SiteKind::Call, 0),
];

/// How often X4 was to call an end off here,
static ASKED: AtomicU64 = AtomicU64::new(0);
/// how many of those stay,
static STAYS: AtomicU64 = AtomicU64::new(0);
/// how many a record told that X4 waits with none of,
static NONE: AtomicU64 = AtomicU64::new(0);
/// and the last of both.
static LAST: Lasts<2, 4> = Lasts::new();

/// An end stays: a record told it for now (`is_told`), and what X4 waits with (`due`; None: it is only just posted) comes by the
/// game time `now`. A wreck that was made since has an end of its own, some time from now.
pub(super) fn stays(is_told: bool, due: Option<f64>, now: f64) -> bool {
    is_told && due.is_none_or(|due| due <= now)
}

/// In the place of X4's two calls.
extern "C" fn calls_off(thing: Address, kind: i32, since: f64) {
    let is_work = super::requested() && gate::on_frame_thread() && gate::boot_phase() == 3;
    if is_work && kind == leave::ENDS && !thing.is_null() {
        count(&ASKED);
        if let Some(key) = undone::told_now(thing)
            && let Some(now) = ahead::now()
            && let due = books::due(thing, kind)
            && stays(true, due, now)
        {
            count(if due.is_some() { &STAYS } else { &NONE });
            LAST.add([gate::tick(), key]);
            return;
        }
    }
    CALL_OFF.as_c_fn::<CallOffFn>()(thing, kind, since);
}

/// The owner of the calls.
const NAME: &CStr = c"sector_owner_ends_stay";
/// X4's two calls, both ours or none,
static SITES: [Site; 2] = [const { Site::new() }; 2];
/// and the way to `calls_off`, kept for good.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Not tried yet.
const X4S: u32 = 0;
/// Both calls are ours.
const OURS: u32 = 1;
/// One could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// Both calls are ours, or none.
fn install() -> bool {
    if !image::mapped(CALL_OFF.rva) {
        return false;
    }
    let aim = |to: Option<Code>| {
        SITES.iter().zip(&CALLS).for_each(|(site, call)| site.aim_call(call, NAME, to));
    };
    aim(None);
    let reaches = |code: Code| SITES.iter().all(|site| site.reaches(code));
    let Some(stub) = STUB.get().or_else(|| Stub::near(&CALLS[0], Code::of(calls_off as CallOffFn), reaches))
    else {
        return false;
    };
    STUB.set(Some(stub));
    aim(Some(stub.code()));
    Set::all_or_none(&SITES).install()
}

/// At the start of a step, on the frame thread: the calls are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop.
pub(crate) fn restore() -> bool {
    STATE.swap(X4S, Relaxed) != OURS || Set::all_or_none(&SITES).restore()
}

/// What a record ends lives on at its owner when a ship takes it in, though the sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// Another session begins.
pub(super) fn forget() {
    [&ASKED, &STAYS, &NONE].into_iter().for_each(|own| own.store(0, Relaxed));
    LAST.clear();
}

/// The part of the `PERF_SINCE` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_uo_state", STATE.load(Relaxed)).u64("sown_uo_asked", ASKED.load(Relaxed));
    row.u64("sown_uo_stays", STAYS.load(Relaxed)).u64("sown_uo_none", NONE.load(Relaxed));
    LAST.field(row, "sown_uo_last");
}

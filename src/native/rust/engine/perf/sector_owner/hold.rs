//! The scripts of a sector another PC decides for do not run here. Before X4's script pass each step: a wake of theirs
//! that is due moves some seconds on, and one that an event asked for is taken back by X4's own ClearWake.
//! The other scripts keep their order: X4 skips an empty place of its wake list.
//! On the owner a due wake moves a second on while its sector stands still (`turns`); one an event asked for runs.
use core::ffi::CStr;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use x4::data::{ai_director, ai_script_context};
use x4::{Address, Cell, Row, gate, image, require};

use super::{Decides, computers, decides, every_step, rounds, saves, throttles, turns};
use crate::perf::oos_stride::dispatch::{self, Wake, WakeTree};

/// X4's `AIScriptContext::ClearWake(context)`.
type ClearWakeFn = extern "C" fn(usize);

/// The director's tree of timed wakes.
const TIMED_WAKES: usize = 0x1c0;
/// The director's two lists of asked wakes, each a vector of script contexts.
const ASKED_WAKES: [usize; 2] = [0x200, 0x218];
/// The throttles' place in `every_step::HOLDS`,
const THROTTLES: usize = 3;
/// and that of the asked wakes.
const ASKED: usize = 1;
/// More entries than a list of X4's ever had: a list this long is not one.
const ASKED_MAX: usize = 1 << 17;
/// How far a due wake moves on here when another PC runs its script, in whole seconds of game time, 1 to 60 (unset:
/// `FAR_S`). No world depends on it, so the PCs need not agree: a held script runs on no wake, when its sector gets
/// another owner or none it begins anew (`travel`), and a save has only short ones: those of more than `FAR_S` come back for
/// it (`bring_back`). Each move takes X4's tree of wakes apart and puts it together again: MEASURED with a second, 212 of them
/// in a step of the busy save, 0.4 ms; with 8 seconds 28 of them, 0.15 to 0.17 ms (cost53s-fly-b, 0553s).
const SWITCH: &CStr = c"X4MP_SECTOR_HOLD_S";
/// See `SWITCH`.
const FAR_S: u64 = 8;
/// See `SWITCH`.
static AWAY_S: AtomicU64 = AtomicU64::new(FAR_S);
/// How far one moves on while its own PC's sector stands still, and each while a save is due.
const SHORT_S: f64 = 1.0;
/// The last bits of a wake put off here by `AWAY_S`; they are under a hundredth of a second in a game of a month. So a save
/// knows it from one X4 gave a script that is to sleep for long. One of 16 million of X4's own has these bits as well: so it is
/// asked whose script it is, too.
const OURS: u64 = 0x0058_344c;
/// Those bits.
const MARK: u64 = 0x00ff_ffff;
/// So many of them come back in one step while a save's round goes on (`bring_back`): some 6 microseconds each.
const BACK_EACH: u64 = 128;
/// Until this step a save is made that may have had no round (`save_is_near`),
static NEAR_TILL: AtomicU64 = AtomicU64::new(0);
/// so many steps from when it is said, 25 before the save.
const NEAR_STEPS: u64 = 100;
/// Steps from one look for somebody who sleeps on here to the next (`look_who_sleeps`).
const LOOK_EVERY: u64 = 256;
/// How far they have come back for the save that is due.
static BACK: Cell<Back> = Cell::new(Back::NoSave);

/// See `BACK`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    /// No save is due.
    NoSave,
    /// Some may still be far off.
    UnderWay,
    /// None is.
    All,
}

/// Due wakes moved on.
static MOVED_ON: AtomicU64 = AtomicU64::new(0);
/// Asked wakes taken back.
static TAKEN_BACK: AtomicU64 = AtomicU64::new(0);
/// Wakes put off that came back for a save.
static BROUGHT_BACK: AtomicU64 = AtomicU64::new(0);
/// Times a save was no longer due before all had come back.
static LEFT_BEHIND: AtomicU64 = AtomicU64::new(0);
/// Wakes put off for long whose script runs here now, at each look.
static SLEPT: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    AWAY_S.store(away_s(turns::number(SWITCH)), Relaxed);
    NEAR_TILL.store(0, Relaxed);
}

/// Behind step `tick` this PC prepares a save, whether it waits for the sectors or not: that of those whose host left does not
/// (native_gate_probe.lua). With the next step no wake is put off for long any more, and all that are come back at once.
fn save_is_near(tick: u64) {
    NEAR_TILL.store(tick + NEAR_STEPS, Relaxed);
}

/// See `save_is_near`.
pub(super) fn is_near() -> bool {
    gate::tick() < NEAR_TILL.load(Relaxed)
}

/// The seconds for `asked`, what `SWITCH` says.
pub(super) fn away_s(asked: Option<u64>) -> u64 {
    asked.unwrap_or(FAR_S).clamp(1, 60)
}

/// X4's two functions that take a wake back and ask for one (`rounds`) are those we know.
pub(crate) fn prepared() -> bool {
    require::pin_ok(&ai_script_context::function::CLEAR_WAKE)
        && require::pin_ok(&ai_director::function::REQUEST_WAKE)
}

/// Before X4's script pass, on the frame thread.
pub(crate) fn before_scripts() {
    if !gate::active() || gate::boot_phase() != 3 || !gate::on_frame_thread() {
        return;
    }
    let director = image::load_global(&ai_director::global::INSTANCE);
    if director.is_null() {
        return;
    }
    rounds::before_scripts(director);
    let mut calls = every_step::HOLDS.begin();
    computers::before_scripts();
    calls.go_to(THROTTLES);
    throttles::step();
    calls.go_to(ASKED);
    let pass = dispatch::sector_pass();
    let sector = |context: usize| {
        let entity = Address::new(context).offset(ai_script_context::ENTITY).read::<usize>();
        entity.filter(|&entity| entity != 0).map(|entity| dispatch::entity_sector_key(pass, entity))
    };
    // Everybody in a sector that is handed over starts anew, so nobody there begins anything before.
    let elsewhere = |context: usize| {
        sector(context).is_some_and(|key| match decides(key) {
            Decides::Everyone => false,
            Decides::Here => turns::is_closed(key),
            Decides::Elsewhere => true,
        })
    };
    // A save has these wakes in it, and whoever goes on from it waits for them.
    let away = if saves::is_on() || is_near() { SHORT_S } else { AWAY_S.load(Relaxed) as f64 };
    let waits = |context: usize, now: f64| {
        sector(context).and_then(|key| match decides(key) {
            Decides::Everyone => None,
            Decides::Here => turns::is_still(key).then_some(Wake::At(now + SHORT_S)),
            Decides::Elsewhere => Some(Wake::At(ours(now + away))),
        })
    };
    let clear = ai_script_context::function::CLEAR_WAKE.as_c_fn::<ClearWakeFn>();
    for list in ASKED_WAKES {
        TAKEN_BACK.fetch_add(take_back(asked(director.offset(list)), elsewhere, clear), Relaxed);
    }
    calls.next();
    if let Some(tree) = WakeTree::at(director.offset(TIMED_WAKES)) {
        let is_due = |wake: f64, now: f64| wake <= now;
        let moved = tree.renew(|context, wake, now| match is_due(wake, now) {
            true => waits(context, now).unwrap_or(Wake::Stays),
            false => Wake::Ends,
        });
        MOVED_ON.fetch_add(moved, Relaxed);
        let is_held = |context: usize| sector(context).is_some_and(|key| decides(key) == Decides::Elsewhere);
        bring_back(&tree, is_held);
        look_who_sleeps(&tree, is_held);
    }
    calls.next();
}

/// `wake`, which this PC gives a script that does not run here.
pub(super) const fn ours(wake: f64) -> f64 {
    f64::from_bits(wake.to_bits() & !MARK | OURS)
}

/// The wake at `wake` is ours, and more than `FAR_S` away.
fn is_far(wake: f64, now: f64) -> bool {
    wake.to_bits() & MARK == OURS && wake > now + FAR_S as f64
}

/// While a save is due: does the wake at `wake` come back? One that `is_far`. `left`: how many still
/// may in this step. `is_held`: its script does not run here; one that does keeps its wake, whatever its last bits are, or it
/// would run at another time than on the other PCs.
pub(super) fn comes_back(left: &mut u64, wake: f64, now: f64, is_held: impl FnOnce() -> bool) -> Wake {
    if !is_far(wake, now) || !is_held() {
        return Wake::Stays;
    }
    if *left == 0 {
        return Wake::Ends;
    }
    *left -= 1;
    Wake::At(ours(now + SHORT_S))
}

/// A save is due: the wakes this PC put off for long come back, or a station's crew would sleep for up to a minute more with
/// whoever goes on from it. Not all in one step, but for one that may have had no round. `is_held`: the script of this context
/// runs on another PC.
fn bring_back(tree: &WakeTree, is_held: impl Fn(usize) -> bool) {
    if !(saves::is_on() || is_near()) || AWAY_S.load(Relaxed) <= FAR_S {
        LEFT_BEHIND.fetch_add((BACK.get() == Back::UnderWay).into(), Relaxed);
        return BACK.set(Back::NoSave);
    }
    if BACK.get() == Back::All {
        return;
    }
    let mut left = if is_near() { u64::MAX } else { BACK_EACH };
    let back = tree.renew(|context, wake, now| comes_back(&mut left, wake, now, || is_held(context)));
    BROUGHT_BACK.fetch_add(back, Relaxed);
    BACK.set(if left == 0 { Back::UnderWay } else { Back::All });
}

/// Whose sector gets another owner or none begins anew, so a script that runs here has no wake that was put off for long. One X4
/// did not start by itself, or of somebody at no post, would sleep on here and run on the other PCs (share-sweep, READING: none
/// is known).
fn look_who_sleeps(tree: &WakeTree, is_held: impl Fn(usize) -> bool) {
    if AWAY_S.load(Relaxed) <= FAR_S || !gate::tick().is_multiple_of(LOOK_EVERY) {
        return;
    }
    _ = tree.renew(|context, wake, now| {
        SLEPT.fetch_add((is_far(wake, now) && !is_held(context)).into(), Relaxed);
        Wake::Stays
    });
}

/// How many places the vector from `begin` to `end` has; 0 for one that is no list of X4's.
pub(super) fn places([begin, end]: [usize; 2]) -> usize {
    let places = end.wrapping_sub(begin) / size_of::<usize>();
    if begin == 0 || end < begin || places > ASKED_MAX { 0 } else { places }
}

/// The contexts in the vector at `list`, each read when it is asked for (0: an empty place).
fn asked(list: Address) -> impl Iterator<Item = usize> {
    let bounds = list.read::<[usize; 2]>().unwrap_or_default();
    (0..places(bounds)).filter_map(move |i| Address::new(bounds[0] + i * size_of::<usize>()).read::<usize>())
}

/// Take back the asked wakes of the held ones of `contexts`; how many.
pub(super) fn take_back(
    contexts: impl Iterator<Item = usize>,
    held: impl Fn(usize) -> bool,
    clear: ClearWakeFn,
) -> u64 {
    let mut taken = 0;
    for context in contexts {
        if context != 0 && held(context) {
            clear(context);
            taken += 1;
        }
    }
    taken
}

/// The hold's part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_wk_moved", MOVED_ON.load(Relaxed));
    row.u64("sown_wk_taken", TAKEN_BACK.load(Relaxed));
}

/// The hold's part of the PERF_NEWEST row: `sown_wk_back`, wakes that came back for a save. Goal 0: `sown_wk_left`, saves no
/// longer due before all had, and `sown_wk_slept`, wakes put off for long whose script runs here.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    row.u64("sown_wk_back", BROUGHT_BACK.load(Relaxed));
    row.u64("sown_wk_left", LEFT_BEHIND.load(Relaxed));
    row.u64("sown_wk_slept", SLEPT.load(Relaxed));
}

/// The hold's part of the PERF_UNLIKE row.
pub(super) fn unlike_fields(row: &mut Row<'_>) {
    row.u64("sown_wk_s", AWAY_S.load(Relaxed));
}

/// For session/own_snap/own_snap.h.
mod to_c {
    x4::c_api_function! { [] x4sown save_is_near(tick: u64) = super::save_is_near(tick) }
}

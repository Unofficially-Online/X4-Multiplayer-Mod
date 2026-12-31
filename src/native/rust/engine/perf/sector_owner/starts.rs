//! A pilot who is interrupted answers with another script: a ship that is told to halt starts the one that decides what it
//! does. X4 only notes that while the pilot's script runs, and starts the other one between two scripts. No script runs
//! then, so nothing said whose work it is, and the new script of a ship in an owned sector took its number from the list
//! all PCs share, on the owner's PC alone. The call that starts it says for whom; while it runs it is that sector's work.
//! X4 does the first lines of the new script inside that call, before it counts as a script that runs. Where the start comes
//! in the middle of a script every PC runs, those lines passed for that script's: what they asked was answered and counted as
//! everybody's, on one PC alone. MEASURED (kit 0514): the first two values of `orders.base` were written once more on one PC in
//! near14-meet (step 1,872), docks14-pilot1 (2,109) and near14-shot (1,644), and those of `build.buildstorage` in near14-meet
//! (3,625), with all shared numbers alike. Now they see and count as the script's later ones do (`sown_st_inside`).
//! A sector that is handed over comes to full detail while its people begin their scripts anew. X4 runs a script that was
//! woken and sees that its level of detail has changed: it asks which action the script waits in, and reads the answer
//! without looking whether there is one. A script that has not run yet waits in none, and X4 ended (MEASURED once, at a
//! hand-over 1,000 steps after a meeting). Such a script gets an action with nothing to do when it is left, which X4
//! knows: it goes on at the beginning of what it does at its new level.
//! That answer stays in X4 when the session ends, until the start menu puts X4's code back as a whole (gate.unhook,
//! session/image_restore.h): X4 runs its scripts on until it has left the world, and every sector's level is X4's own
//! again from one step to the next. MEASURED: X4 ended there in the first step behind a session's end, on its way into
//! a Resync, so that player's X4 had to start again.
//! A PILOT WHO IS BACK AT HIS POST begins with his ship's first order, unless he has a script already. A mission's script says so
//! (`initialise_control_entity`, when he has walked to his seat in a ship a yard has just built), on every PC in the same step.
//! In an owned sector whether he has one is each PC's own: a round before a save begins the pilots of the copies anew (`saves`),
//! also one who has not sat down yet. Then X4 started a script on the owner's PC alone, and that took two of the numbers all
//! PCs share. MEASURED (0552h): s2-0552h-28-starts parted by it at 3,837, s2-0552h-20-starts at 9,650, both in the 60 steps
//! in which a round before a save was hurried, with 2,676 and 3,105 pilots begun anew on that PC (in the first the ship was a
//! miner in its yard's bay); that this pilot was one of them is INFERENCE. So whoever is said to be at a post in an owned sector
//! begins like any other script X4 starts there: with this PC's own numbers, and nothing of it is the mission script's.
//! `sown_st_seated` counts them, the same on every PC; `sown_st_had_one`, each PC's own, those X4 started nothing for: above 0
//! it says that the cure had work.
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::ai_director::proposed::function::{BLOCKING_ACTION, LAUNCH_TASK};
use x4::data::ai_director::proposed::site::{LEVEL_BLOCKING_CALL, PUSH_LAUNCH_CALL};
use x4::data::initialise_control_entity_action::proposed::function::AT_POST;
use x4::data::initialise_control_entity_action::proposed::site::AT_POST_CALL;
use x4::facts;
use x4::hook::Code;
use x4::patch::{Set, Site, Stub};
use x4::{Address, Cell, Row, guard, image};

use super::events::count;
use super::{bound_for, local, rests, told};
use crate::diagnostics::crash_note::note_aside;

/// X4's `AIDirector::LaunchTask(director, name, object, call stack, parameters, more of them)`: the call stack of the new
/// script, 0 for none.
type LaunchFn = extern "C" fn(usize, usize, usize, usize, usize, usize) -> usize;
/// X4's question which action a script waits in: the entry of its call stack; the action, 0 for none.
type BlockingFn = extern "C" fn(usize) -> usize;
/// X4 starts the first script of the person at a post: the ship or station, the person; low byte 0: it started nothing.
type AtPostFn = extern "C" fn(usize, usize) -> usize;

/// X4 starts a script for a ship or a station of an owned sector, and no script of it runs.
static NOW: AtomicBool = AtomicBool::new(false);
/// Such scripts.
static STARTED: AtomicU64 = AtomicU64::new(0);
/// Scripts of owned sectors another script of theirs started: known as their work without this.
static CALLED: AtomicU64 = AtomicU64::new(0);
/// Those of both kinds X4 started in the middle of a script other PCs run too.
static INSIDE: AtomicU64 = AtomicU64::new(0);
/// Scripts whose level changed before they ran.
static NOT_RUN: AtomicU64 = AtomicU64::new(0);
/// Those of them behind a session's end.
static BEHIND: AtomicU64 = AtomicU64::new(0);
/// People a mission's script said to be at their post in an owned sector: the same on every PC.
static SEATED: AtomicU64 = AtomicU64::new(0);
/// Those of them X4 started nothing for, as a pilot had a script already. Each PC's own.
static HAD_ONE: AtomicU64 = AtomicU64::new(0);
/// An action X4 reads nothing in but what is to be done when it is left: nothing.
static NO_ACTION: [u64; 32] = [0; 32];

/// See `NOW`.
pub(super) fn now() -> bool {
    NOW.load(Relaxed)
}

/// X4 puts a script onto the call stack of the ship or station `object`.
extern "C" fn launch(
    director: usize,
    name: usize,
    object: usize,
    stack: usize,
    parameters: usize,
    more: usize,
) -> usize {
    let start = || {
        let made = LAUNCH_TASK.as_c_fn::<LaunchFn>()(director, name, object, stack, parameters, more);
        if made != 0 {
            let [name, stack, made] = [name, stack, made].map(Address::new);
            rests::begins(name, stack, made);
            bound_for::begins(name, stack, made);
        }
        made
    };
    match local::whose_start(object) {
        None => start(),
        Some(true) => {
            count(&CALLED);
            told::no_part_of_it(&INSIDE, start)
        }
        Some(false) => {
            count(&STARTED);
            NOW.store(true, Relaxed);
            guard::finally(|| told::no_part_of_it(&INSIDE, start), || NOW.store(false, Relaxed))
        }
    }
}

/// A mission's script says that `person` is at their post in the ship or station `object`.
extern "C" fn at_post(object: usize, person: usize) -> usize {
    seat(local::whose_start(object), || AT_POST.as_c_fn::<AtPostFn>()(object, person))
}

/// X4 starts the first script of somebody at a post, or finds that they have one, by `begin`. `whose` is `local::whose_start` of
/// the ship: in an owned sector whatever comes of it is this PC's own.
pub(super) fn seat(whose: Option<bool>, begin: impl FnOnce() -> usize) -> usize {
    if whose.is_none() {
        return begin();
    }
    count(&SEATED);
    let was = NOW.swap(true, Relaxed);
    let begun = guard::finally(
        || local::luck_kept(|| told::no_part_of_it(&INSIDE, begin)),
        || NOW.store(was, Relaxed),
    );
    if begun as u8 == 0 {
        count(&HAD_ONE);
    }
    begun
}

/// See `SEATED` and `HAD_ONE`.
pub(super) fn seated() -> [u64; 2] {
    [&SEATED, &HAD_ONE].map(|own| own.load(Relaxed))
}

/// X4 is about to leave the action the script of the call stack entry `frame` waits in, for its level has changed.
extern "C" fn blocking(frame: usize) -> usize {
    match BLOCKING_ACTION.as_c_fn::<BlockingFn>()(frame) {
        0 => {
            count(&NOT_RUN);
            if STATE.load(Relaxed) != OURS {
                behind_the_end();
            }
            NO_ACTION.as_ptr() as usize
        }
        action => action,
    }
}

/// The session is over, no row of a step tells it any more: the first one gets a line in the note file.
fn behind_the_end() {
    if BEHIND.fetch_add(1, Relaxed) == 0 {
        note_aside::write(b"[X4LAN] NATIVE_GATE SCRIPT_NOT_RUN what=behind_the_end\r\n");
    }
}

/// The calls in X4's `AIDirector::PushScriptOntoStack`, in its action for somebody at a post and in `AIDirector::Move`.
static SITES: [Site; 3] = [const { Site::new() }; 3];
/// Their facts.
static FACTS: [&facts::Site; 3] = [&PUSH_LAUNCH_CALL, &AT_POST_CALL, &LEVEL_BLOCKING_CALL];
/// They call these, which lead to `launch`, `at_post` and `blocking`.
static STUBS: [Cell<Option<Stub<4096>>>; 3] = [const { Cell::new(None) }; 3];
/// So many of them, from the first, are X4's again when the session ends.
const SESSION: usize = 2;
/// Not tried yet, or the session is over.
const X4S: u32 = 0;
/// The calls are ours.
const OURS: u32 = 1;
/// They could not be taken.
const REFUSED: u32 = 2;
/// X4S, OURS or REFUSED.
static STATE: AtomicU32 = AtomicU32::new(X4S);

/// The calls are ours, or none. What each of them called is looked at with it. The one an earlier session of this copy
/// left is given back first, whether the start menu has put X4's code back since or not.
fn install() -> bool {
    if !Set::all_or_none(&SITES).restore() {
        return false;
    }
    if ![&LAUNCH_TASK, &AT_POST, &BLOCKING_ACTION].into_iter().all(|own| image::mapped(own.rva)) {
        return false;
    }
    let hooks =
        [Code::of(launch as LaunchFn), Code::of(at_post as AtPostFn), Code::of(blocking as BlockingFn)];
    let aimed = SITES.iter().zip(FACTS).zip(&STUBS).zip(hooks).all(|(((site, fact), kept), hook)| {
        let aim = |code| site.aim_call(fact, c"sector_owner_starts", code);
        aim(None);
        let near = || Stub::near(fact, hook, |code| site.reaches(code));
        let Some(stub) = kept.get().or_else(near) else {
            return false;
        };
        kept.set(Some(stub));
        aim(Some(stub.code()));
        true
    });
    aimed && Set::all_or_none(&SITES).install()
}

/// At the start of a step, on the frame thread: the calls are ours when some sector has an owner.
pub(crate) fn step_begin() {
    if super::requested() && STATE.load(Relaxed) == X4S {
        STATE.store(if install() { OURS } else { REFUSED }, Relaxed);
    }
}

/// X4's bytes back, at the gate's stop; `blocking` stays.
pub(crate) fn restore() -> bool {
    STATE.store(X4S, Relaxed);
    Set::all_or_none(&SITES[..SESSION]).restore()
}

/// The image test (`test_shared_image.h`, a private copy of X4's image): all calls are ours in a session, `blocking`
/// alone behind its end, all again in the next one. 0 when all holds, else the number of the first thing that did not.
/// Everything is as before the call afterwards.
pub(super) fn image_test() -> u32 {
    let ours = || SITES.each_ref().map(Site::owned);
    let is_out = || ours() == [false; 3];
    let begins = || install() && ours() == [true; 3];
    let ends = || restore() && ours() == [false, false, true];
    let gives_all_back = || Set::all_or_none(&SITES).restore() && is_out();
    let steps: [&dyn Fn() -> bool; 6] = [&is_out, &begins, &ends, &begins, &ends, &gives_all_back];
    let failed = steps.iter().position(|holds| !holds());
    if failed.is_some() {
        gives_all_back();
    }
    failed.map_or(0, |step| step as u32 + 1)
}

/// The calls are X4's on this PC, though a sector has an owner.
pub(crate) fn refused() -> bool {
    super::requested() && STATE.load(Relaxed) == REFUSED
}

/// The part of the BACKGROUND row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.uint("sown_st_state", STATE.load(Relaxed));
    row.u64("sown_st_started", STARTED.load(Relaxed));
    row.u64("sown_st_called", CALLED.load(Relaxed));
    row.u64("sown_st_not_run", NOT_RUN.load(Relaxed));
}

/// The part of the `PERF_HANDS` row.
pub(super) fn hands_fields(row: &mut Row<'_>) {
    row.u64("sown_st_inside", INSIDE.load(Relaxed));
}

/// The part of the `PERF_YOUNG` row.
pub(super) fn newest_fields(row: &mut Row<'_>) {
    let [seated, had_one] = seated();
    row.u64("sown_st_seated", seated);
    row.u64("sown_st_had_one", had_one);
}

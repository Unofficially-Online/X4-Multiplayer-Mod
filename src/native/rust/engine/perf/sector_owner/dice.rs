//! What a script draws behind one of its actions hangs on what it had drawn before that action alone, however often X4 threw
//! dice in it. Every run of a script has a random word of its own, the same on every PC (`script_rng`), and within a run it
//! goes on from action to action. In a game whose sectors have owners X4 may do more within the same action on one PC: a ship
//! made in an owner's sector is worked out there and nowhere else. If that takes from the script's word, whatever the script
//! draws next comes out otherwise there. MEASURED, test-scenes-0506b, from step 1,183 on: a mission's loop makes several ships
//! a run in a sector of player 1; the first of each run is the same on both PCs, every one behind it has another pilot, other
//! engines, guns and shields on each. Which of X4's functions takes the dice is not known, and need not be: the word is laid
//! anew behind every action, on every PC, also where nobody drew.
//! It cures nothing within an action: what X4 draws there behind such a throw is still each PC's own.
//! `sown_dc`: how often the word was laid, `sown_dc_drew`: how often X4 had drawn in the action. Both are each PC's own, for
//! an owner's scripts run on one. `sown_dc_all` and `sown_dc_sum`: how often it had in a script every PC runs, and what it
//! had drawn there, added up. Where these two differ between the PCs, the cure was needed.
//! But for X4's script of a course on a player's map, which runs on that player's PC alone (`clicks::is_a_course`). MEASURED
//! (course2-0552f, both logs to 4,220, in step): it draws once a course, and from player 2's first one on, in 941, both numbers
//! were unlike and said nothing any more. What it draws goes to `sown_dc_courses`, on every PC, a number of its own.
//! A ship's steering model takes two throws from the step's word when it is made, for angles that are then set to 0 on every
//! PC (`flight_wander_start`). In an owner's sector that PC alone makes it, and whatever draws from the word behind it in the
//! step comes out otherwise there. MEASURED in eight games: the word of step 1,280 is two throws apart in the five where PC 1
//! alone made one model since step 1,220, six apart where it made many, and alike in the two where it made none. So the two
//! throws are put back. `sown_dc_models`: how often, each PC's own.
//! AND WHAT THE SHIP STEERS BY, its behaviour, takes throws when it is made, once with the model and again whenever the ship does
//! something else (X4's one factory of them, determinism/random/load_steer.h). Which side a fighter breaks to hangs on them, so
//! they are not for nothing. MEASURED (docks406-0582, both logs, the word of every step): in one step of 8,400, 4,982, PC 1 threw
//! once and PC 2 not at all, and in that step PC 1 alone made one model more; walk303-0570 has two throws in 5,365 and no model. That
//! it was the behaviour is INFERENCE. So each is made with a word of its own, of the step, the ship and the kind, the same on every
//! PC, and the step's word is what it was before. `sown_dc_steers`: how often one threw; `sown_dc_steers_lone`: that for a ship in a
//! sector with an owner while every PC did what X4 did, so that nothing else would have put the word back. Each PC's own.
//! `X4MP_SECTOR_STEERS=0` leaves X4 the step's word and counts all the same.
//!
//! WHOSE SCRIPT RAN, for the log of a split. X4's scripts that drew stand in a list of the last ones, which every PC writes down when
//! a game splits (x4lan-script-ring.txt). Since the word is laid anew no steps lead from its first value to its last, so none
//! counted as drawn, and the list ended with the step in which sectors got owners. MEASURED why that is missed (row 547,
//! vm2-day0595w4-1, both PCs' lists): the pilot of a laser tower in everybody's sector began his work anew 2.7 seconds early on one PC
//! alone, and the newest row of a script was 18,000 steps old. So scripts that every PC runs are kept there again: each run in
//! which X4 drew, and each of their handlers that ran, also without a draw, for it may break off what the pilot is at. The word
//! `detail` says where in the script it was. The scripts of an owner's sector are left out: they run on one PC.
//! In `PERF_NEXT`, the same on every PC as far as `sown_dc_all` is: `sown_dc_rows`, rows kept so, above 0 this stands, and
//! `sown_dc_rows_sum`, made of whose each was, in which step, and where in the script. Those of somebody without a name are not in them.
//! It changes nothing in the game.
use core::ffi::CStr;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use x4::{Address, Row, gate, lockstep, net, tls};

use super::commands::{self, Runs};
use super::events::count;
use super::{local, looks};
use crate::determinism::creation::world_identity;
use crate::determinism::scripts::md::script_rng::{self, Running};

/// What makes the word behind an action another one than X4's next: the letters X4LBEHND.
const DOMAIN: u64 = 0x5834_4c42_4548_4e44;
/// The same for the word a behaviour is made with: the letters X4LSTEPS.
const STEERS_DOMAIN: u64 = 0x5834_4c53_5445_5053;
/// "0": a behaviour takes its throws from the step's word, as X4 has it.
const SWITCH: &CStr = c"X4MP_SECTOR_STEERS";

/// How often the word was laid,
static LAID: AtomicU64 = AtomicU64::new(0);
/// X4 had drawn in the action,
static DREW: AtomicU64 = AtomicU64::new(0);
/// and that in a script every PC runs;
static ALL: AtomicU64 = AtomicU64::new(0);
/// the words of these, added up.
static SUM: AtomicU64 = AtomicU64::new(0);
/// It had in the script of a course on a player's map.
static COURSES: AtomicU64 = AtomicU64::new(0);
/// The throws of a steering model were put back.
static MODELS: AtomicU64 = AtomicU64::new(0);
/// A behaviour threw while it was made,
static STEERS: AtomicU64 = AtomicU64::new(0);
/// and that of a ship in a sector with an owner, while every PC did what X4 did.
static STEERS_LONE: AtomicU64 = AtomicU64::new(0);
/// See `SWITCH`.
static IS_ON: AtomicBool = AtomicBool::new(true);
/// So many scopes of scripts within one another are known by their depth; deeper ones leave no row.
const DEEP: usize = 64;
/// By the depth of a scope that runs: one more than `ALL` was when it began, 0: not every PC runs its script.
static BEGAN: [AtomicU64; DEEP] = [const { AtomicU64::new(0) }; DEEP];
/// Rows kept of scripts every PC runs,
static ROWS: AtomicU64 = AtomicU64::new(0);
/// and a number made of them, in no order.
static ROWS_SUM: AtomicU64 = AtomicU64::new(0);

/// Another session begins.
pub(super) fn forget() {
    let all = [&LAID, &DREW, &ALL, &SUM, &COURSES, &MODELS, &STEERS, &STEERS_LONE, &ROWS, &ROWS_SUM];
    all.iter().for_each(|own| own.store(0, Relaxed));
    let mut text = [0u8; 2];
    let length = net::environment_variable(SWITCH, &mut text) as usize;
    IS_ON.store(text.get(..length) != Some(b"0"), Relaxed);
}

/// The word is laid anew behind each action in the step running now: the same on every PC.
pub(crate) fn are_laid() -> bool {
    super::may_decide() && gate::on_frame_thread()
}

/// `run` is one action of a script. When X4 throws an exception in it, the end of the script's run puts the word back.
pub(crate) fn one_action(run: impl FnOnce()) {
    let word = if are_laid() { tls::random_word_address() } else { Address::NULL };
    if word.is_null() {
        return run();
    }
    let [before, after] = lay(word, run);
    count(&LAID);
    if before != after {
        count(&DREW);
        if commands::runs() == Runs::Everyone && is_in_a_course() {
            count(&COURSES);
        } else if commands::runs() == Runs::Everyone {
            count(&ALL);
            SUM.fetch_add(lockstep::mix(before.rotate_left(32) ^ after), Relaxed);
        }
    }
}

/// The scope of a script begins, the one in `depth` others: see `drawn_in`.
pub(crate) fn scope_begins(depth: u32) {
    if let Some(own) = BEGAN.get(depth as usize) {
        let is_all = are_laid() && commands::runs() == Runs::Everyone;
        own.store(if is_all { ALL.load(Relaxed).wrapping_add(1) } else { 0 }, Relaxed);
    }
}

/// In how many actions X4 has drawn since the scope in `depth` others began, None: not every PC runs its script.
pub(crate) fn drawn_in(depth: u32) -> Option<u32> {
    let began = BEGAN.get(depth as usize)?.load(Relaxed).checked_sub(1)?;
    u32::try_from(ALL.load(Relaxed).saturating_sub(began)).ok()
}

/// The list for a split has a row of `owner`'s script, which ran at `detail` in it.
pub(crate) fn note_row(owner: u64, detail: u64) {
    if owner == script_rng::UNMAPPED_OWNER {
        return; // somebody without a name on every PC: one PC alone can have them (MEASURED, tugs564-0595w14, 2,227 on)
    }
    count(&ROWS);
    ROWS_SUM.fetch_add(lockstep::mix(lockstep::mix(owner ^ gate::tick().rotate_left(40)) ^ detail), Relaxed);
}

/// The script that runs now is X4's of a course on a player's map.
pub(super) fn is_in_a_course() -> bool {
    let Some(Running::Mission(script)) = script_rng::running() else {
        return false;
    };
    looks::is_of_a_course(Address::new(script))
}

/// X4 is about to make a steering model, on this thread: the word `model_made` puts back; 0: none.
pub(crate) fn model_begins() -> u64 {
    if are_laid() { tls::random_word().unwrap_or(0) } else { 0 }
}

/// The model is made, and `model_begins` had said `before`: what X4 threw for it was for nothing.
pub(crate) fn model_made(before: u64) {
    if before != 0 && put_back(tls::random_word_address(), before) {
        count(&MODELS);
    }
}

/// X4 is about to make a behaviour of the kind `kind`, on this thread, for the ship with the ID `runtime`: the word `steer_made`
/// puts back; 0: none.
pub(crate) fn steer_begins(runtime: u64, kind: u32) -> u64 {
    let word = if are_laid() { tls::random_word_address() } else { Address::NULL };
    if word.is_null() {
        return 0;
    }
    let before = word.load_plain::<u64>();
    if before != 0 && IS_ON.load(Relaxed) {
        word.store_plain::<u64>(word_of_steer(gate::tick(), world_identity::portable_key(runtime), kind));
    }
    before
}

/// The behaviour is made, for the ship at `ship`; it began with the word `with`, and `steer_begins` had said `before`.
pub(crate) fn steer_made(before: u64, with: u64, ship: usize) {
    let word = tls::random_word_address();
    if before == 0 || word.is_null() {
        return;
    }
    if word.load_plain::<u64>() != with {
        count(&STEERS);
        if commands::runs() == Runs::Everyone && local::owned(ship) {
            count(&STEERS_LONE);
        }
    }
    if IS_ON.load(Relaxed) {
        word.store_plain::<u64>(before);
    }
}

/// The word a behaviour of the kind `kind` is made with in step `tick`, for the ship with the portable key `key`; 0: it has none.
pub(super) fn word_of_steer(tick: u64, key: u64, kind: u32) -> u64 {
    lockstep::seed(STEERS_DOMAIN, tick, key, kind.into(), 0, 0)
}

/// The word at `word` is `before` again; whether it had become another.
pub(super) fn put_back(word: Address, before: u64) -> bool {
    let drew = word.load_plain::<u64>() != before;
    word.store_plain::<u64>(before);
    drew
}

/// What C calls (determinism/flight/flight.h, flight_make; x4/loading/steer_factory.h, lstr_behind_load).
mod to_c {
    x4::c_api_function! { [] x4sown model_begins() -> u64 = super::model_begins() }
    x4::c_api_function! { [] x4sown model_made(before: u64) = super::model_made(before) }
    x4::c_api_function! { [] x4sown steer_begins(runtime: u64, kind: u32) -> u64 = super::steer_begins(runtime, kind) }
    x4::c_api_function! {
        [] x4sown steer_made(before: u64, with: u64, ship: usize) = super::steer_made(before, with, ship)
    }
}

/// `run`, and behind it the word at `word` as `behind` says: what it was before and what `run` had made of it.
pub(super) fn lay(word: Address, run: impl FnOnce()) -> [u64; 2] {
    let before = word.load_plain::<u64>();
    run();
    let after = word.load_plain::<u64>();
    word.store_plain::<u64>(behind(before));
    [before, after]
}

/// The word behind an action that had `before` in front of it.
pub(super) fn behind(before: u64) -> u64 {
    lockstep::mix(before ^ DOMAIN)
}

/// The part of the `PERF_NEWER` row.
pub(super) fn fields(row: &mut Row<'_>) {
    row.u64("sown_dc", LAID.load(Relaxed));
    row.u64("sown_dc_drew", DREW.load(Relaxed));
    row.u64("sown_dc_all", ALL.load(Relaxed));
    row.hex_u64("sown_dc_sum", SUM.load(Relaxed));
    row.u64("sown_dc_courses", COURSES.load(Relaxed));
    row.u64("sown_dc_models", MODELS.load(Relaxed));
}

/// The part of the `PERF_NEXT` row.
pub(super) fn next_fields(row: &mut Row<'_>) {
    row.u64("sown_dc_rows", ROWS.load(Relaxed)).hex_u64("sown_dc_rows_sum", ROWS_SUM.load(Relaxed));
}

/// The part of the `PERF_NOW` row.
pub(super) fn since_fields(row: &mut Row<'_>) {
    row.u64("sown_dc_steers", STEERS.load(Relaxed));
    row.u64("sown_dc_steers_lone", STEERS_LONE.load(Relaxed));
}

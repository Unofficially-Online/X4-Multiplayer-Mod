//! The pathing pass beside the ship movement (X4MP_PIPE_PATH): the frame thread no longer waits for the pass at its
//! release, but at one fixed place, the pinned call right before X4 swaps the pathing banks. Ported from own path 4
//! of 18 Dec (perf-land-10, setting 1); core/gate stays C and calls the handful of functions below.
//!   0 (unset)  off: path_release as it was.
//!   1          verify: the pass's commands and event posts are kept and applied in the fixed order, but the pass is
//!              joined where it always was. The same simulation as 0.
//!   2          on: kept, and joined at the swap. The commands reach X4's queue one flush later, so EVERY client of
//!              a session needs the same value.
//!   3          on, and the pass stands still while X4's events run (stand.rs): beside Move only.
//! 2 and 3 are refused by name ("scopes") until they have a cure: Move opens the players' scopes in every step, and what
//! a scope swaps (inputs, flight words, the universe's player) the pass reads where it stands. A game of one may get
//! a second player at any time, so no game is an exception. Beside the scripts `writers::before_scope` waits instead.
//! In a step of 2: the release; the pass's batch layout awaited; the stamps' list and the plain stamps; the radar
//! pass joined; X4's refresh for the rest (path_stamp/publication); Move. At the swap: the pass's token (a late pass
//! is waited for), the kept posts (path_parallel/posts_keep), the kept commands (late_commands), then the gate's work
//! after a join, all under the clock of the release. What is applied, and when, depends on no clock.
//! Move waits for a running pass in three more places: before an object with a parent gets another one, and before a
//! ship is set to a pose or a velocity from outside its flight (writers.rs). The orders that the frame thread gives to
//! ships meanwhile are kept too, and stand behind the pass's own in X4's list (orders_keep.rs).
//! Mode 4 is not a value of the switch: X4MP_V3_SCRIPTS (perf/v3_scripts) uses all of this with X4's AI scripts beside the
//! pass instead of Move; the join comes right behind them, still in path_release. The two switches exclude each other.
//! Mode 5 neither: X4MP_PATH_EARLY (early.rs) uses it for the next step's pass, beside this step's menus and picture.
//! X4MP_AB=n X4MP_AB_OF=pipe_path (perf/ab, not staggered) turns 2 into 1 for whole halves of the game, at the same
//! steps on every client: 2 and 1 are not the same simulation, so no client may change alone.
//! X4MP_TEST_JOIN_JITTER=1 (jitter.rs): that client's pass is late by up to 2 ms twice a pass: the late helper's test.
//! X4MP_LAYOUT_AGAIN=0, X4MP_TEST_LAYOUT_RACE=1..9 (path_stamp/publication): tests of the wait for the layout.
//! BACKGROUND and PATH_PARALLEL rows: pipe= the mode; pipe_steps joined at the swap; pipe_beside, of those, with
//! the pass still at work when Move began (the proof that it ran beside it) and pipe_beside_ns that overlap;
//! pipe_waited joins that found it unfinished; pipe_late_ns the time in those joins; pipe_apply_ns the posts, the
//! commands and the work after them; pipe_release steps joined at the release.
use core::sync::atomic::Ordering::{AcqRel, Acquire, Release};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use x4::data::{pathing_manager, thread_state};
use x4::thread::Handle;
use x4::{Address, Cell, Row, gate, image, os, tls};

use super::ab::{self, Change};
use super::{switches, v3_scripts};
use crate::determinism::navigation::path_parallel::{
    c_api, late_commands, leavers_alone, posts_keep, writes_probe,
};
use crate::determinism::navigation::path_stamp::publication::{self, Layout};
use crate::determinism::navigation::path_transforms;

pub(crate) mod drawn;
pub(crate) mod early;
pub(crate) mod early_player;
pub(crate) mod inputs_probe;
pub(crate) mod jitter;
pub(crate) mod look_rays;
mod orders_keep;
pub(crate) mod place_writes;
mod radar_beside;
pub(crate) mod reads_probe;
pub(crate) mod stand;
mod state_writes;
mod update_asks;
pub(crate) mod update_marks;
mod weapon_writes;
pub(crate) mod writers;

pub(crate) use early::parse as one_or_two;
pub(crate) use writers::{before_lock, before_player_write, before_scope};

/// Off.
const OFF: u32 = 0;
/// Kept, joined at the release.
#[cfg(test)]
const VERIFY: u32 = 1;
/// Kept, joined at the swap.
const ON: u32 = 2;
/// The same, the pass standing still during X4's events.
const STAND: u32 = 3;
/// Kept, joined at the release behind the AI scripts (X4MP_V3_SCRIPTS).
const SCRIPTS: u32 = 4;
/// Kept, the next step's pass beside this step's menus and picture (X4MP_PATH_EARLY, `early`).
const EARLY: u32 = 5;
/// The gate's stop for a refused walk (path_determinism's).
const STOP_WALK: u32 = 79;
/// The gate's stop for a refused hand-over (path_parallel's).
const STOP_KEPT: u32 = 242;

/// This session's mode (the arm; OFF after a refusal or the stop).
static MODE: AtomicU32 = AtomicU32::new(OFF);
/// Why the arm refused ("" otherwise).
static REFUSED: Cell<&'static str> = Cell::new("");
/// The released pass's commands and posts are kept (from the release to its join).
static KEEP: AtomicBool = AtomicBool::new(false);
/// This step's pass is joined at the swap (frame thread).
static SWAP: AtomicBool = AtomicBool::new(false);
/// A join is due. Its one claimant reads PENDING; written after it.
static DUE: AtomicBool = AtomicBool::new(false);
/// The join that is due.
static PENDING: Cell<Option<Pending>> = Cell::new(None);
/// When Move began, ns (frame thread).
static GO_NS: AtomicU64 = AtomicU64::new(0);
/// When the pass ended, ns (its own thread; 0 from the release on).
static END_NS: AtomicU64 = AtomicU64::new(0);

/// Steps joined at the swap.
static STEPS: AtomicU64 = AtomicU64::new(0);
/// Of those, with the pass still at work when Move began.
static BESIDE: AtomicU64 = AtomicU64::new(0);
/// The pass's work beside Move, ns.
static BESIDE_NS: AtomicU64 = AtomicU64::new(0);
/// Joins that found the pass unfinished.
static WAITED: AtomicU64 = AtomicU64::new(0);
/// Time in the joins at the swap, ns.
static LATE_NS: AtomicU64 = AtomicU64::new(0);
/// Time for the kept posts, the kept commands and the work after the join, ns.
static APPLY_NS: AtomicU64 = AtomicU64::new(0);
/// Steps joined at the release (verify, and passes that laid out nothing).
static PLAIN: AtomicU64 = AtomicU64::new(0);
/// Joins made by a stop.
static STOPS: AtomicU64 = AtomicU64::new(0);

/// The thread's two time words at the release. The work after a join runs under them, also at the swap, where Move
/// has moved the thread's clock on. Only these two words are carried, never a thread block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ReleaseClock {
    /// The game time's bits.
    now: u64,
    /// The previous game time's bits.
    previous: u64,
}

impl ReleaseClock {
    /// The clock in `block`.
    fn read(block: Address) -> Self {
        Self {
            now: block.offset(thread_state::GAME_TIME).load_plain(),
            previous: block.offset(thread_state::PREVIOUS_TIME).load_plain(),
        }
    }

    /// The clock into `block`.
    fn write(self, block: Address) {
        block.offset(thread_state::GAME_TIME).store_plain(self.now);
        block.offset(thread_state::PREVIOUS_TIME).store_plain(self.previous);
    }

    /// `work` under this clock; the block's own is back on every exit.
    fn with_block<R: Default>(self, block: Address, work: impl FnOnce() -> R) -> R {
        let saved = Self::read(block);
        x4::guard::finally(
            || {
                self.write(block);
                work()
            },
            || saved.write(block),
        )
    }
}

/// A join that is due at the swap.
#[derive(Clone, Copy)]
struct Pending {
    /// X4's pathing manager.
    manager: Address,
    /// The step that released the pass.
    tick: u64,
    /// The release's clock.
    clock: ReleaseClock,
}

/// The switch: '0'..='3'; anything else is refused.
fn parse(length: u32, first: u8) -> Option<u32> {
    match (length, first) {
        (0, _) => Some(OFF),
        (1, b'0'..=b'3') => Some(u32::from(first - b'0')),
        _ => None,
    }
}

/// The mode of both switches together: the pass beside Move, or beside the scripts; else why neither.
fn asked(own: Option<u32>, scripts: Option<bool>) -> Result<u32, &'static str> {
    match (own, scripts) {
        (Some(ON | STAND), Some(false)) => Err("scopes"),
        (Some(mode), Some(false)) => Ok(mode),
        (Some(OFF), Some(true)) => Ok(SCRIPTS),
        (Some(_), Some(true)) => Err("v3_scripts"),
        (_, None) => Err("v3_value"),
        (None, _) => Err("value"),
    }
}

/// X4MP_PATH_EARLY with the two others: it takes the machinery only while they are off.
fn with_early(other: Result<u32, &'static str>, early: Option<u32>) -> Result<u32, &'static str> {
    match (other, early) {
        (_, None) => Err("early_value"),
        (other, Some(OFF)) => other,
        (Ok(OFF), Some(_)) => Ok(EARLY),
        (Ok(_), Some(_)) => Err("early_other"),
        (Err(why), Some(_)) => Err(why),
    }
}

/// `name` is set to 1.
fn one(name: &core::ffi::CStr) -> bool {
    let mut value = [0; 4];
    switches::setting(name, &mut value) == 1 && value[0] == b'1'
}

/// `name` is set to 0.
fn zero(name: &core::ffi::CStr) -> bool {
    let mut value = [0; 4];
    switches::setting(name, &mut value) == 1 && value[0] == b'0'
}

/// `name` as one digit 1 to 9; 0 for anything else.
fn hundreds(name: &core::ffi::CStr) -> u32 {
    let mut value = [0; 4];
    let length = switches::setting(name, &mut value);
    if length == 1 && value[0].is_ascii_digit() { u32::from(value[0] - b'0') } else { 0 }
}

/// At path_parallel's install (nothing admitted yet), after the background stage's arm: `boundary` says whether the
/// swap call is ours. A refusal leaves the switch off and is named in the row.
pub(crate) fn arm(boundary: bool) {
    for counter in [&STEPS, &BESIDE, &BESIDE_NS, &WAITED, &LATE_NS, &APPLY_NS, &PLAIN, &STOPS] {
        counter.store(0, Relaxed);
    }
    update_marks::arm();
    publication::reset(!zero(c"X4MP_LAYOUT_AGAIN"), hundreds(c"X4MP_TEST_LAYOUT_RACE"));
    writes_probe::arm();
    let mut value = [0; 4];
    let length = switches::setting(c"X4MP_PIPE_PATH", &mut value);
    let early = early::asked();
    let asked = with_early(asked(parse(length, value[0]), v3_scripts::asked()), early);
    early::reset();
    let refused = match asked {
        Err(why) => why,
        Ok(OFF) => "",
        Ok(_) if DUE.load(Acquire) => "due",
        Ok(ON..=SCRIPTS) if !boundary => "boundary",
        Ok(_) if !publication::check() || !clock_check() => "check",
        Ok(_) if !late_commands::arm(true) => "commands",
        Ok(_) if !posts_keep::arm() => "posts",
        Ok(ON..) if !orders_keep::arm() => "orders",
        Ok(mode @ ON..) if !writers::arm(mode >= STAND, mode == STAND) => "writers",
        Ok(EARLY) if !early::arm(early.unwrap_or(OFF)) => "entries",
        Ok(mode) => v3_scripts::arm_radar(mode == SCRIPTS),
    };
    let mode = if refused.is_empty() { asked.unwrap_or(OFF) } else { OFF };
    v3_scripts::arm(mode == SCRIPTS);
    if mode == OFF {
        late_commands::restore();
    }
    REFUSED.set(refused);
    jitter::arm(mode != OFF);
    reads_probe::arm(mode >= ON, v3_scripts::compares());
    stand::reset();
    inputs_probe::arm(mode != OFF);
    KEEP.store(false, Release);
    MODE.store(mode, Release);
}

/// The radar's copies are installed (gravidar_shadow, armed after the path): X4MP_V4_RADAR begins now, or is refused.
pub(crate) fn radar_copies() {
    let refused = v3_scripts::radar_copies();
    if !refused.is_empty() {
        REFUSED.set(refused);
    }
}

/// The commands and posts of the released pass are kept (any thread of the pass).
pub(crate) fn keeping() -> bool {
    KEEP.load(Acquire)
}

/// A join is due at the swap (the window from the release to it).
pub(crate) fn due() -> bool {
    DUE.load(Acquire)
}

/// The scripts run and the pass they were released with is still to be joined.
fn beside_scripts() -> bool {
    MODE.load(Acquire) == SCRIPTS && due()
}

/// The released pass has ended.
fn over() -> bool {
    END_NS.load(Acquire) != 0
}

/// Move's writers and the taking of orders are ours or X4's (the tick check).
pub(crate) fn owned() -> bool {
    writers::owned() && orders_keep::owned() && v3_scripts::owned() && early::owned()
}

/// The layout is announced only when the pass can no longer fall back to X4's inline one: with the switch on the
/// step goes on at that signal (path_parallel/pass_drive).
pub(crate) fn late_layout() -> bool {
    KEEP.load(Acquire)
}

/// X4's Move of the ships runs beside this step's pass. Not so when only the scripts do (X4MP_V3_SCRIPTS), or the
/// menus (X4MP_PATH_EARLY): what they change and the pass reads waits for it, and their orders are kept to the join.
pub(crate) fn move_beside() -> bool {
    late_layout() && MODE.load(Acquire) < SCRIPTS
}

/// path_release, right before the release of an admitted step's pass.
pub(crate) fn before_release() {
    let mode = MODE.load(Acquire);
    if mode == OFF || (mode == EARLY && !early::out()) {
        return;
    }
    if mode == SCRIPTS && v3_scripts::no_place() {
        REFUSED.set("boot_hold"); // the next check stops the session: X4's place would be another simulation
    }
    if mode == SCRIPTS && gate::active() && v3_scripts::radar_missing() {
        REFUSED.set("v4_shadow"); // the same: every other client has the scripts beside its radar
    }
    if mode == SCRIPTS && !v3_scripts::step_begin() {
        SWAP.store(false, Relaxed); // the scripts stay in X4's place: the release as without us
        return;
    }
    // The scripts' place follows their own switch alone: a comparison of this station never moves them.
    let swap = mode == SCRIPTS || (mode >= ON && mode != EARLY && ab::on(Change::PipePath));
    SWAP.store(swap, Relaxed);
    END_NS.store(0, Relaxed);
    reads_probe::before_release();
    if swap && mode == STAND && gate::active() {
        stand::ask();
    }
    leavers_alone::step_begins();
    KEEP.store(true, Release);
    if mode == EARLY {
        early_begins();
    }
}

/// path_release, the pass released: true when it is joined at the swap; the join is due from now on.
pub(crate) fn begin(manager: Address) -> bool {
    let block = tls::x4_block();
    let on = MODE.load(Acquire) >= ON && SWAP.load(Relaxed) && gate::active();
    if !on || block.is_null() || DUE.load(Acquire) {
        stand::go();
        leavers_alone::go(); // nothing of this step runs beside the pass
        return false;
    }
    PENDING.set(Some(Pending { manager, tick: gate::tick(), clock: ReleaseClock::read(block) }));
    DUE.store(true, Release);
    true
}

/// An early pass is about to be released (`early`): its join is due from here on, for the writers' waits and a stop.
fn early_begins() {
    let manager = image::load_global(&pathing_manager::global::INSTANCE);
    let clock = ReleaseClock::read(tls::x4_block());
    early::before_release();
    PENDING.set(Some(Pending { manager, tick: gate::tick(), clock }));
    GO_NS.store(os::now_ns(), Relaxed);
    DUE.store(true, Release);
}

/// The early pass's join is this caller's to make.
fn early_claimed() -> bool {
    let mine = DUE.swap(false, AcqRel);
    if mine {
        PENDING.set(None);
    }
    mine
}

/// path_release after `begin`: the stamps' list and the plain ones once the pass has laid out its batches.
/// 1 made; 2 the pass was already over (its token given back, nothing due any more, the ordinary work after a join
/// follows); 0 refused (the gate stopped).
pub(crate) fn plain(manager: Address, done: Option<Handle>, ms: u32) -> i32 {
    let layout = publication::plain(manager, done, ms);
    if layout != Layout::Ready {
        stand::go();
        leavers_alone::go();
    }
    match layout {
        Layout::Ready => 1,
        Layout::Over => {
            DUE.store(false, Release);
            PENDING.set(None);
            // The token taken by that wait goes through the ordinary join's put-back.
            if c_api::pipe_token(manager) != 0 && settle(true) { 2 } else { 0 }
        }
        Layout::Failed => {
            c_api::gate_finish(STOP_WALK);
            0
        }
    }
}

/// path_release between `plain` (1) and the radar's join: true when the radar is joined behind the scripts (X4MP_V4_RADAR).
pub(crate) fn radar_late() -> bool {
    if MODE.load(Acquire) != SCRIPTS {
        return false;
    }
    if leavers_alone::found() {
        v3_scripts::keep_back();
    }
    v3_scripts::radar_late()
}

/// path_release after the radar's join: X4's refresh for the rest; Move begins next, or the scripts run here and the
/// pass is joined behind them. 0: the gate stopped; 1: the join is due at the swap; 2: the pass is joined.
pub(crate) fn rest(manager: Address) -> i32 {
    let scripts = MODE.load(Acquire) == SCRIPTS;
    if leavers_alone::found() {
        if scripts {
            v3_scripts::keep_back(); // (a radar without copies did not ask above)
            leavers_alone::kept_back();
        }
        leavers_alone::go();
    }
    if !publication::rest(manager) {
        c_api::gate_finish(STOP_WALK); // its first act is `stop`, the radar's join included
        return 0;
    }
    if scripts && v3_scripts::after_the_pass() {
        writers::wait_for_pass();
    }
    GO_NS.store(os::now_ns(), Relaxed);
    if !scripts {
        return 1;
    }
    leavers_alone::scripts(true);
    v3_scripts::run();
    leavers_alone::scripts(false);
    finish();
    2
}

/// The pass ended (its own thread, before its token).
pub(crate) fn pass_done() {
    if KEEP.load(Acquire) {
        if MODE.load(Acquire) == SCRIPTS {
            v3_scripts::words::pass_over();
        }
        END_NS.store(os::now_ns(), Release);
        writes_probe::pass_done();
    }
}

/// The kept posts and the frame thread's kept orders, then the kept commands, into X4's queues (the pass's token taken and
/// given back). `over`: the pass ended before the step went on. False: refused, the gate stopped.
fn settle(over: bool) -> bool {
    writes_probe::at_join(!over);
    inputs_probe::at_join();
    posts_keep::joined();
    orders_keep::publish();
    KEEP.store(false, Release);
    if let Some(reason) = late_commands::joined(over) {
        c_api::gate_finish(reason);
        return false;
    }
    if over {
        PLAIN.fetch_add(1, Relaxed);
    }
    true
}

/// path_release's ordinary join, the token given back (off: nothing).
pub(crate) fn joined() {
    if KEEP.load(Acquire) {
        settle(true);
    }
}

/// The time the pass spent beside Move, and whether the join found it unfinished: from Move's begin, the pass's end
/// (0: not ended) and the join's begin.
fn beside(go: u64, end: u64, join: u64) -> (u64, bool) {
    let waited = end == 0 || end > join;
    let last = if waited { join } else { end };
    (last.saturating_sub(go), waited)
}

/// The pinned call before X4's swap (frame thread): the join that is due, and what waited for it.
pub(crate) fn finish() {
    if early::out() || !DUE.load(Acquire) || !gate::on_frame_thread() || !DUE.swap(false, AcqRel) {
        return;
    }
    super::step_breakdown::end_move();
    stand::go_early(); // no Move in this step
    let Some(job) = PENDING.get() else {
        c_api::gate_finish(STOP_KEPT);
        return;
    };
    PENDING.set(None);
    let start = os::now_ns();
    let (ns, waited) = beside(GO_NS.load(Relaxed), END_NS.load(Acquire), start);
    let block = tls::x4_block();
    if block.is_null() || job.tick != gate::tick() {
        c_api::gate_finish(STOP_KEPT);
        return;
    }
    let mut token = start;
    job.clock.with_block(block, || {
        if c_api::pipe_join(job.manager, 0) != 0 {
            token = os::now_ns();
            reads_probe::at_join(path_transforms::read_again);
            if settle(false) && gate::active() {
                c_api::pipe_post(job.manager);
            }
        }
    });
    let end = os::now_ns();
    STEPS.fetch_add(1, Relaxed);
    BESIDE.fetch_add(u64::from(ns != 0), Relaxed);
    BESIDE_NS.fetch_add(ns, Relaxed);
    WAITED.fetch_add(u64::from(waited), Relaxed);
    LATE_NS.fetch_add(token.saturating_sub(start), Relaxed);
    APPLY_NS.fetch_add(end.saturating_sub(token), Relaxed);
    if MODE.load(Relaxed) != SCRIPTS {
        // in path_release the gate's own clock has it
        super::step_breakdown::record_phase_us(
            super::step_breakdown::Phase::Path,
            end.saturating_sub(start) / 1000,
        );
        super::step_parts::moved(); // the collisions begin behind this wait
    }
}

/// The gate stops (its finish, first of all): a join still due is made, so that nothing the pass kept is lost and no
/// pass runs under the restore.
pub(crate) fn stop() {
    stand::go();
    leavers_alone::go();
    v3_scripts::radar::stop();
    if MODE.load(Acquire) == OFF || !DUE.swap(false, AcqRel) {
        early::stopped();
        return;
    }
    let Some(job) = PENDING.get() else { return };
    PENDING.set(None);
    STOPS.fetch_add(1, Relaxed);
    if c_api::pipe_join(job.manager, 1) != 0 {
        posts_keep::joined();
        orders_keep::publish();
        let _ = late_commands::joined(false);
    }
    KEEP.store(false, Release);
    early::stopped();
}

/// The switch asks for the station and arming refused it.
pub(crate) fn refused() -> bool {
    !REFUSED.get().is_empty()
}

/// path_parallel's restore: off, the post helper's jump X4's again. False: it is still ours.
pub(crate) fn restore() -> bool {
    stop();
    update_marks::restore();
    MODE.store(OFF, Release);
    KEEP.store(false, Release);
    jitter::arm(false);
    let back = early::restore();
    let back = writers::restore() && back;
    let back = orders_keep::restore() && back;
    let back = v3_scripts::restore() && back;
    let back = posts_keep::restore() && back;
    late_commands::restore();
    back
}

/// The proof and the times, for the BACKGROUND row too (nothing while the switch is unset).
pub(crate) fn fields(row: &mut Row<'_>) {
    let refused = REFUSED.get();
    let mode = MODE.load(Acquire);
    if mode == OFF && refused.is_empty() && STEPS.load(Relaxed) == 0 && PLAIN.load(Relaxed) == 0 {
        return;
    }
    row.uint("pipe", mode);
    if !refused.is_empty() {
        row.text("pipe_refused", refused);
    }
    for (key, value) in [
        ("pipe_steps", &STEPS),
        ("pipe_release", &PLAIN),
        ("pipe_beside", &BESIDE),
        ("pipe_beside_ns", &BESIDE_NS),
        ("pipe_waited", &WAITED),
        ("pipe_late_ns", &LATE_NS),
        ("pipe_apply_ns", &APPLY_NS),
        ("pipe_stops", &STOPS),
    ] {
        row.u64(key, value.load(Relaxed));
    }
    early::fields(row);
    v3_scripts::fields(row);
}

/// The PATH_PARALLEL row's part: the same, then every part's own counters.
pub(crate) fn status(row: &mut Row<'_>) {
    fields(row);
    update_marks::status(row);
    if MODE.load(Acquire) == OFF {
        return;
    }
    publication::status(row);
    late_commands::status(row);
    posts_keep::status(row);
    jitter::status(row);
    writers::status(row);
    orders_keep::status(row);
    if MODE.load(Acquire) == STAND {
        stand::status(row);
    }
    reads_probe::status(row);
    writes_probe::status(row);
}

/// The clock scope on private memory: the work sees the release's clock, the swap's is back after it.
fn clock_check() -> bool {
    let mut storage = [0u64; 1 + thread_state::PREVIOUS_TIME / size_of::<u64>()];
    let block = Address::new(storage.as_mut_ptr() as usize);
    let release = ReleaseClock { now: 2.0f64.to_bits(), previous: 1.0f64.to_bits() };
    let swap = ReleaseClock { now: 3.0f64.to_bits(), previous: 2.0f64.to_bits() };
    swap.write(block);
    let seen = release.with_block(block, || {
        let seen = ReleaseClock::read(block) == release;
        ReleaseClock { now: 0, previous: 0 }.write(block);
        seen
    });
    seen && ReleaseClock::read(block) == swap
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is off; one digit up to 3; anything else is refused.
    #[test]
    fn the_switch_takes_one_digit() {
        assert_eq!((parse(0, 0), parse(1, b'0')), (Some(OFF), Some(OFF)));
        assert_eq!((parse(1, b'1'), parse(1, b'2')), (Some(VERIFY), Some(ON)));
        assert_eq!((parse(1, b'3'), parse(1, b'4')), (Some(STAND), None));
        assert_eq!((parse(1, b'x'), parse(2, b'1')), (None, None));
    }

    /// The scripts take the machinery only while the pass's own switch is off.
    #[test]
    fn the_two_switches_exclude_each_other() {
        assert_eq!((asked(Some(VERIFY), Some(false)), asked(Some(OFF), Some(false))), (Ok(VERIFY), Ok(OFF)));
        assert_eq!(asked(Some(OFF), Some(true)), Ok(SCRIPTS));
        assert_eq!(asked(Some(VERIFY), Some(true)), Err("v3_scripts"));
        assert_eq!((asked(None, Some(false)), asked(Some(OFF), None)), (Err("value"), Err("v3_value")));
    }

    /// Beside Move the players' scopes swap words under the pass: both ways of it are refused.
    #[test]
    fn the_pass_beside_move_is_refused() {
        assert_eq!(
            (asked(Some(ON), Some(false)), asked(Some(STAND), Some(false))),
            (Err("scopes"), Err("scopes"))
        );
        assert_eq!(asked(Some(ON), Some(true)), Err("v3_scripts"));
    }

    /// The early pass takes the machinery only while both others are off, and keeps their refusals.
    #[test]
    fn the_early_pass_excludes_the_others() {
        assert_eq!((with_early(Ok(OFF), Some(2)), with_early(Ok(OFF), Some(OFF))), (Ok(EARLY), Ok(OFF)));
        assert_eq!(
            (with_early(Ok(VERIFY), Some(OFF)), with_early(Ok(SCRIPTS), Some(1))),
            (Ok(VERIFY), Err("early_other"))
        );
        assert_eq!(
            (with_early(Err("scopes"), Some(1)), with_early(Ok(OFF), None)),
            (Err("scopes"), Err("early_value"))
        );
    }

    /// The overlap ends with the pass or, for a late pass, with the join; a pass over before Move has none.
    #[test]
    fn the_overlap_is_the_passs_time_beside_move() {
        assert_eq!(beside(100, 150, 400), (50, false));
        assert_eq!(beside(100, 90, 400), (0, false));
        assert_eq!(beside(100, 450, 400), (300, true));
        assert_eq!(beside(100, 0, 400), (300, true));
    }
}

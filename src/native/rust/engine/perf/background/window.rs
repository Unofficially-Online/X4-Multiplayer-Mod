//! The presentation window (X4MP_PICTURE_WINDOW=1..=6, default off; acts with X4MP_PICTURE_RING=1 and extra
//! frames on, where the path wait is no window). It opens at the bank swap at slot 3's end:
//! UniverseFrameUpdate's call of the view cache's publish (the same call site in 9.00 and the hotfix build:
//! one segment of the build map). Our hook runs X4's publish first, then launches the stage's picture job on
//! the pool; the MoveWorker goes on with slots 4..9 while the helper draws from the bank just published. THE
//! FENCE: the step frame's slot 10 joins the job (early::consume) and is the only place that keeps its
//! receipt: a receipt is keyed to its window's frame, not to the tick. Every other point that needs the pool
//! or the bank closes the window first and drops the receipt: the next publish (before X4's swap), the
//! stage's next release, its restore. The picture tripwire proves the fence. X4MP_PICTURE_WINDOW_HOLD=<1..50>
//! (test only, hostile): the job holds the helper that many ms after its picture, so it spans slots 4..9 and
//! every fence must wait for it. X4MP_PICTURE_WINDOW=2: AFTER THE UI MOVE: when the previous step frame ran X4's
//! UI move (own_predict_hud's display scope, which fences the window), this step's window opens at the UI
//! move's exit instead of the publish, so the job runs beside the rest of the step frame up to slot 10 rather
//! than being joined at once by the UI move's fence. X4MP_PICTURE_WINDOW=3: NO FENCE AT THE UI MOVE: the window
//! opens at the publish (as mode 1) and the display scopes get ONE OWNER at a time (SCOPE): the job takes it
//! before its scopes (on the helper it waits while the UI move's HUD scope holds it); the UI move takes it
//! without waiting, or, while the job holds it, runs X4's UI move without its HUD scope (the published bank
//! then shows the job's displayed poses, the picture being drawn). The fence stays at slot 10 and the next
//! publish only. X4MP_PICTURE_WINDOW=4: mode 3 with two fixes: (1) slot 10's entry joins the job BEFORE
//! render_display's ring takes the step's sample, and (2) PlayerController::GetTransform is guarded while the
//! job is in flight (via perf/pose_guard). X4MP_PICTURE_WINDOW=5: mode 4 opened at the UI move's exit (mode 2's
//! point) so own_predict's slot-6 step record never runs while the job's display scopes hold the published bank.
//! X4MP_PICTURE_WINDOW=6 (Unified Presentation Split, Milestone M1): pairs with X4MP_PICTURE_RING=1,
//! X4MP_PICTURE_WITH_FRAMES=1, X4MP_UI_THREAD=5|6, and X4MP_OWN_UI=2. When UI Move is offloaded to the UI helper
//! (`ui_thread::active()`), MoveWorker does not run UI Move synchronously at slot 6 and opens the window right at
//! slot 3's bank swap; the UI helper and the picture pool helper sequence their display-scope/bank-read access
//! through SCOPE (`UI_HELPER` vs `JOB`) off MoveWorker so own_predict's slot-6 record never collides with
//! GameRender's display scopes and MoveWorker stalls on neither. When X4MP_UI_THREAD is inactive or falls back to
//! serial for a step, mode 6 falls back safely to mode 5 sequencing. Also bridges bank-publish and present epochs
//! into `perf/pres_context::handoff()` when X4MP_PRES_CONTEXT != 0.
use core::sync::atomic::{
    AtomicBool, AtomicU32, AtomicU64, Ordering::Acquire, Ordering::Relaxed, Ordering::Release,
};

use x4::data::{component_view_cache, universe};
use x4::facts::{Site as Fact, SiteKind};
use x4::hook::Code;
use x4::patch::{Site, Stub};
use x4::{Cell, Row, call, gate, guard, os, thread};

use super::{PENDING, parked_picture, picture, sound_entry, switches};
use crate::perf::pipe_hud;
use crate::presentation::render::render_display;
use crate::presentation::ui::replay::ui_replay::ui_thread;
use x4::perf_hooks;

/// UniverseFrameUpdate -> the view cache's publish (the MoveWorker's bank swap), after the cache build and
/// refill.
static PUBLISH_CALL: Fact = Fact::new(
    universe::proposed::FRAME_UPDATE_PUBLISH_CALL,
    &[],
    Some(&universe::proposed::function::FRAME_UPDATE),
    component_view_cache::proposed::function::PUBLISH.rva,
    SiteKind::Call,
    0,
);

/// X4's publish as our hook forwards it: the four argument registers through, the result back.
type Publish = extern "C" fn(usize, usize, usize, usize) -> usize;

/// The stage's arm installs this site; its restore puts it back.
static SITE: Site = Site::new();
/// The jump to the hook, within rel32 reach of the site; kept across sessions.
static STUB: Cell<Option<Stub<4096>>> = Cell::new(None);
/// Unread until the first use.
const UNREAD: u32 = u32::MAX;
/// X4MP_PICTURE_WINDOW, read once.
static ON: AtomicU32 = AtomicU32::new(UNREAD);
/// X4MP_PICTURE_WINDOW_HOLD in ms, read once.
static HOLD_MS: AtomicU32 = AtomicU32::new(UNREAD);
/// The last tick whose step frame ran X4's UI move (frame thread).
static UI_TICK: AtomicU64 = AtomicU64::new(0);
/// The tick whose window waits for the UI move's exit (modes 2, 5, and mode 6 fallback; 0: none).
static DEFER_TICK: AtomicU64 = AtomicU64::new(0);
/// The UI move's entry time in a step frame.
static UI_AT: AtomicU64 = AtomicU64::new(0);
/// A job is in flight (frame thread only writes it).
static OPEN: AtomicBool = AtomicBool::new(false);
/// The open job's launch tick.
static OPEN_TICK: AtomicU64 = AtomicU64::new(0);
/// The open job's launch time.
static OPEN_AT: AtomicU64 = AtomicU64::new(0);

/// Windows opened (jobs launched).
static OPENED: AtomicU64 = AtomicU64::new(0);
/// Closed by the step frame's slot 10 (receipt kept).
static AT_SLOT10: AtomicU64 = AtomicU64::new(0);
/// Closed by the step frame's UI move, before its display scope (receipt kept for slot 10).
static AT_UI: AtomicU64 = AtomicU64::new(0);
/// Modes 4..=6: windows joined at slot 10's entry before the display sample.
static AT_SAMPLE: AtomicU64 = AtomicU64::new(0);
/// In-between (render-only) frames render_display drew while the stage was on.
static MID: AtomicU64 = AtomicU64::new(0);
/// Closed elsewhere (receipt dropped): the next publish, the next release, the restore.
static DROPPED: AtomicU64 = AtomicU64::new(0);
/// Of those: a slot 10 outside a step frame found the window open (the step's own slot 10 never ran).
static NOT_STEP: AtomicU64 = AtomicU64::new(0);
/// Time slot 10 waited for the helper, ns (the window's cost on the step thread).
static FENCE_NS: AtomicU64 = AtomicU64::new(0);
/// Publishes with the site installed but no window (switch conditions, no call, a generation in flight).
static SHUT: AtomicU64 = AtomicU64::new(0);
/// Bitmask of reasons `open()` returned shut (0 when never shut; emitted only when `SHUT > 0`).
static SHUT_MASK: AtomicU64 = AtomicU64::new(0);
/// `open()` shut reason bit: a window is already open.
const SHUT_OPEN: u64 = 1 << 0;
/// `open()` shut reason bit: background stage is inactive.
const SHUT_INACTIVE: u64 = 1 << 1;
/// `open()` shut reason bit: background stage is unhealthy.
const SHUT_UNHEALTHY: u64 = 1 << 2;
/// `open()` shut reason bit: caller is not on MoveWorker.
const SHUT_NOT_MOVE: u64 = 1 << 3;
/// `open()` shut reason bit: this step's UI move waits for the MoveWorker's own walk of the player's camera, or runs
/// with the presentation scope (`pipe_hud::holds_picture`).
const SHUT_HUD: u64 = 1 << 15;
/// `open()` shut reason bit: not a step frame (extra or midstep frame open).
const SHUT_NOT_STEP: u64 = 1 << 4;
/// `open()` shut reason bit: a background batch (`PENDING`) is still in flight.
const SHUT_PENDING: u64 = 1 << 5;
/// `open()` shut reason bit: `picture::wait::window_input_checked` returned `Err`.
const SHUT_INPUT: u64 = 1 << 6;
/// Launches or joins the pool refused (the stage stops).
static FAULTS: AtomicU64 = AtomicU64::new(0);
/// Arms whose install was refused (the stage goes on without the window).
static REFUSED: AtomicU64 = AtomicU64::new(0);
/// Modes 2/5/6-fallback: windows opened at the UI move's exit.
static LATE: AtomicU64 = AtomicU64::new(0);
/// The step frames' UI moves, wall ns (how much of the frame the UI move takes).
static UI_NS: AtomicU64 = AtomicU64::new(0);
/// Modes 3..=6: display scopes' owner (FREE, JOB, UI on frame thread, UI_HELPER on UI helper).
static SCOPE: AtomicU32 = AtomicU32::new(FREE);
/// SCOPE: nobody holds the display scopes.
const FREE: u32 = 0;
/// SCOPE: the window's job on the pool helper holds them.
const JOB: u32 = 1;
/// SCOPE: the frame-thread UI move's HUD scope holds them.
const UI: u32 = 2;
/// SCOPE: Mode 6 UI helper holds the published bank / HUD slot-6 record window.
const UI_HELPER: u32 = 3;
/// Longest wait on either helper for the other helper's scope before continuing.
const SCOPE_WAIT_MAX_NS: u64 = 50_000_000;
/// Modes 3..=6: UI moves without their frame-thread HUD scope (the job held SCOPE or UI was offloaded).
static UI_SKIP: AtomicU64 = AtomicU64::new(0);
/// Modes 3..=6: the picture job's waits for the UI/HUD scope, ns (pool helper time, not step time).
static SCOPE_WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Modes 3..=6: picture jobs that gave up waiting and drew without the display scopes.
static SCOPE_LATE: AtomicU64 = AtomicU64::new(0);
/// Mode 6: UI helper runs sequenced cleanly against GameRender through SCOPE.
static UNIFIED_SEQ: AtomicU64 = AtomicU64::new(0);
/// Mode 6: UI helper wait time for GameRender's display scopes to close, ns (UI helper time, not step time).
static UI_HELPER_WAIT_NS: AtomicU64 = AtomicU64::new(0);
/// Mode 6: UI helper waits that timed out before taking SCOPE.
static UI_HELPER_LATE: AtomicU64 = AtomicU64::new(0);
/// Last picture pool helper thread ID pinned to the presentation CCD/P-core lane (0 = none).
static PRES_PINNED_TID: AtomicU32 = AtomicU32::new(0);

/// Why a render-only frame's own draw did not happen (render_display) or a slot ship was not presented in
/// slot 10's present (own_predict): the counters' order in REFUSED_BY and REFUSAL_ROWS.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Refusal {
    /// render_display, render-only frame: its display window was not open (no sample, not armed / active /
    /// running, or nested).
    MidNotReady = 0,
    /// render_display, render-only frame: nothing to move (no moving items, no camera offset, no override).
    MidNothing = 1,
    /// render_display, render-only frame: the draw wrote nothing (no item swapped, the camera's delta the
    /// identity: no displaced parent in its chain).
    MidUnchanged = 2,
    /// own_predict, slot 10's present: no view in the latest bank, or the ship under another parent.
    OwnView = 3,
    /// own_predict, slot 10's present: the block's pose is neither the step's recorded one nor the last.
    OwnPose = 4,
    /// own_predict, slot 10's present: the block copy or the pointer swap failed.
    OwnSwap = 5,
}

/// The number of refusal reasons.
const REFUSALS: usize = 6;
/// The refusals by reason (Refusal's order), counted once the window is requested (every phase).
static REFUSED_BY: [AtomicU64; REFUSALS] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
/// The row keys of REFUSED_BY, in Refusal's order.
const REFUSAL_ROWS: [&str; REFUSALS] =
    ["win_mid_ready", "win_mid_none", "win_mid_same", "win_own_view", "win_own_pose", "win_own_swap"];

/// The row bytes the refusal counters need left (theirs ~130, the picture's fields after them ~400 in p4a).
const REFUSAL_ROOM: usize = 560;

/// The largest mode X4MP_PICTURE_WINDOW takes.
const MODE_MAX: u8 = 6;

/// Unset defaults to mode 5 on experimental (`0` disables); `'1'..='6'` selects that mode; else off.
fn switch_value(length: u32, first: u8) -> u32 {
    if length == 0 {
        return 5;
    }
    if length == 1 && (b'1'..=b'0' + MODE_MAX).contains(&first) { u32::from(first - b'0') } else { 0 }
}

/// The window is on (any mode 1..=6).
fn switch_on(length: u32, first: u8) -> bool {
    switch_value(length, first) != 0
}

/// The hold in ms: 1..=50, else 0.
fn hold_value(length: u32, text: &[u8; 4]) -> u32 {
    let mut value = 0u32;
    for &c in text.iter().take(length.min(3) as usize) {
        if !c.is_ascii_digit() {
            return 0;
        }
        value = value * 10 + u32::from(c - b'0');
    }
    if length == 0 || length > 2 || value > 50 { 0 } else { value }
}

/// The switch, from the environment on first use.
pub(crate) fn requested() -> bool {
    let value = ON.load(Relaxed);
    if value != UNREAD {
        return value != 0;
    }
    let mut text = [0; 4];
    let value = switch_value(switches::setting(c"X4MP_PICTURE_WINDOW", &mut text), text[0]);
    ON.store(value, Relaxed);
    value != 0
}

/// Current mode (0..=6) once requested.
fn mode_now() -> u32 {
    if requested() { ON.load(Relaxed) } else { 0 }
}

/// The modes that always open at the UI move's exit.
fn mode_after_ui(mode: u32) -> bool {
    matches!(mode, 2 | 5)
}

/// Modes 3..=6: one owner of the display scopes, no fence at the UI move on the frame thread.
fn shared() -> bool {
    mode_shared(mode_now())
}

/// The modes with one owner of the display scopes.
fn mode_shared(mode: u32) -> bool {
    matches!(mode, 3..=6)
}

/// The modes with the join before the sample and the pose ask under the pose guard.
fn mode_guarded(mode: u32) -> bool {
    matches!(mode, 4..=6)
}

/// Mode 6: unified presentation split coordinating ui_thread helper and GameRender pool helper.
fn mode_unified(mode: u32) -> bool {
    mode == 6
}

/// Mode 6 is active.
pub(crate) fn unified() -> bool {
    mode_unified(mode_now())
}

/// Decide at slot 3's bank swap whether to defer window opening until ui_exit.
/// Mode 6 opens immediately at slot 3 when UI Move is offloaded to ui_thread, else falls back to mode 5.
fn should_defer_open(mode: u32, tick: u64, last_ui_tick: u64, ui_offloaded: bool) -> bool {
    if tick <= 1 || last_ui_tick + 1 < tick {
        return false;
    }
    mode_after_ui(mode) || (mode_unified(mode) && !ui_offloaded)
}

/// One refusal of `why` (render_display's render-only draw, own_predict's slot present); only once requested.
pub(crate) fn refused(why: Refusal) {
    if requested() {
        REFUSED_BY[why as usize].fetch_add(1, Relaxed);
    }
}

/// Modes 4..=6: the job is joined before the step's display sample, and the pose ask takes the pose guard.
pub(crate) fn pose_guard() -> bool {
    mode_guarded(mode_now())
}

/// The owner's state machine: `who` takes a free scope (the only transition out of FREE).
fn scope_take(scope: &AtomicU32, who: u32) -> bool {
    scope.compare_exchange(FREE, who, Acquire, Relaxed).is_ok()
}

/// `who` gives back the scope it holds (never another's).
fn scope_give(scope: &AtomicU32, who: u32) -> bool {
    scope.compare_exchange(who, FREE, Release, Relaxed).is_ok()
}

/// Spin-yield on a helper thread up to `SCOPE_WAIT_MAX_NS` until `who` acquires `SCOPE`.
fn scope_take_wait(who: u32, wait_ns: &AtomicU64, late: &AtomicU64) -> bool {
    if scope_take(&SCOPE, who) {
        return true;
    }
    let start = os::now_ns();
    let mut spins = 0u32;
    loop {
        if scope_take(&SCOPE, who) {
            wait_ns.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
            return true;
        }
        if os::now_ns().saturating_sub(start) > SCOPE_WAIT_MAX_NS {
            wait_ns.fetch_add(os::now_ns().saturating_sub(start), Relaxed);
            late.fetch_add(1, Relaxed);
            return false;
        }
        spins = spins.wrapping_add(1);
        if spins & 63 == 0 {
            thread::switch_to_thread();
        } else {
            core::hint::spin_loop();
        }
    }
}

/// Modes 3..=6, the job (pool helper) before its display scopes: waits while UI/HUD holds SCOPE.
/// None: not shared (scopes as before); Some(true): job holds SCOPE; Some(false): timed out.
pub(crate) fn job_scope_take() -> Option<bool> {
    if !shared() || ui_thread::on_move_thread() || ui_thread::on_helper() {
        return None;
    }
    Some(scope_take_wait(JOB, &SCOPE_WAIT_NS, &SCOPE_LATE))
}

/// Modes 3..=6, the job after its display scopes' leave.
pub(crate) fn job_scope_give() {
    scope_give(&SCOPE, JOB);
}

/// Mode 6, called on the UI helper thread before running move_body (which includes own_predict's slot-6 record):
/// waits off MoveWorker until any in-flight GameRender display scopes finish, then holds SCOPE (`UI_HELPER`).
pub(crate) fn ui_helper_scope_take() -> bool {
    if !unified() || !ui_thread::on_helper() {
        return false;
    }
    let ok = scope_take_wait(UI_HELPER, &UI_HELPER_WAIT_NS, &UI_HELPER_LATE);
    if ok {
        UNIFIED_SEQ.fetch_add(1, Relaxed);
    }
    ok
}

/// Mode 6, called on the UI helper thread after move_body completes: releases `UI_HELPER` ownership of SCOPE.
pub(crate) fn ui_helper_scope_give() {
    scope_give(&SCOPE, UI_HELPER);
}

/// Mode 6, called on the frame thread when ui_thread falls back to a serial UI Move on MoveWorker:
/// closes any open window first (keeping the receipt for slot 10) so serial own_predict never collides.
pub(crate) fn before_serial_ui() {
    if unified() && ui_thread::on_move_thread() {
        close(true, &AT_UI);
    }
}

/// Modes 3..=6, own_predict_hud's scope enter (frame thread): true = may open; false = job holds SCOPE or
/// mode 6 has offloaded UI Move to the UI helper (no redundant frame-thread HUD scope around the async launch).
pub(crate) fn ui_scope_take() -> bool {
    if !shared() || !ui_thread::on_move_thread() {
        return true;
    }
    if unified() && ui_thread::active_for_step() {
        UI_SKIP.fetch_add(1, Relaxed);
        return false;
    }
    if scope_take(&SCOPE, UI) {
        return true;
    }
    UI_SKIP.fetch_add(1, Relaxed);
    false
}

/// Modes 3..=6, the HUD scope's leave (frame thread): gives SCOPE back when the frame-thread HUD holds it.
pub(crate) fn ui_scope_give() {
    if shared() {
        scope_give(&SCOPE, UI);
    }
}

/// The hostile hold, from the environment on first use.
fn hold_ms() -> u32 {
    let value = HOLD_MS.load(Relaxed);
    if value != UNREAD {
        return value;
    }
    let mut text = [0; 4];
    let ms = hold_value(switches::setting(c"X4MP_PICTURE_WINDOW_HOLD", &mut text), &text);
    HOLD_MS.store(ms, Relaxed);
    ms
}

/// The job on the pool helper: ensures presentation-lane pin once, runs picture with pres_context telemetry, then hold.
fn job(first: usize, end: usize) {
    if first == 0 {
        let tid = os::thread_id();
        if tid != super::pool::pres_pinned_tid() && PRES_PINNED_TID.load(Relaxed) != tid {
            let _ = perf_hooks::pin_pres_thread();
            PRES_PINNED_TID.store(tid, Relaxed);
        }
    }
    let lease =
        if first == 0 && perf_hooks::pres_mode_raw() != 0 { perf_hooks::pres_begin_present() } else { None };
    guard::finally(
        || {
            picture::wait::window_run(first, end);
            let ms = hold_ms();
            if ms != 0 && first == 0 {
                let until = os::now_ns() + u64::from(ms) * 1_000_000;
                while os::now_ns() < until {
                    core::hint::spin_loop();
                }
            }
        },
        || {
            if let Some(lease) = lease {
                perf_hooks::pres_end_present(lease);
            }
        },
    );
}

/// Bridge slot 3's newly published bank epoch into `perf_engine::pres_context::handoff()` when telemetry is enabled.
fn bridge_publish(tick: u64) {
    if perf_hooks::pres_mode_raw() == 0 || tick == 0 {
        return;
    }
    if let Some(bank) = crate::presentation::render::render_ahead::picture_read::published_for(true) {
        let _ = perf_hooks::pres_publish_now(bank, tick);
    }
}

/// X4's call of the publish lands here (frame thread, slot 3's end): close any window still open (the fence
/// before X4's swap), drain any stale UI helper job in mode 6, run X4's publish, then open this step's window.
extern "C" fn publish_hook(a: usize, b: usize, c: usize, d: usize) -> usize {
    close(false, &AT_SLOT10);
    if unified() {
        ui_thread::drain_if_pending();
    }
    let publish: Publish = call::function(&component_view_cache::proposed::function::PUBLISH);
    let result = publish(a, b, c, d);
    let tick = gate::tick();
    bridge_publish(tick);
    if should_defer_open(mode_now(), tick, UI_TICK.load(Relaxed), ui_thread::active_for_step()) {
        DEFER_TICK.store(tick, Relaxed);
    } else {
        open();
    }
    result
}

/// Compute the precondition shut reason bitmask for `open()` (`0` means all preconditions pass).
const fn open_precondition_mask(
    already_open: bool,
    bg_active: bool,
    bg_healthy: bool,
    on_move: bool,
    is_step_frame: bool,
    bg_pending: bool,
) -> u64 {
    let mut mask = 0u64;
    if already_open {
        mask |= SHUT_OPEN;
    }
    if !bg_active {
        mask |= SHUT_INACTIVE;
    }
    if !bg_healthy {
        mask |= SHUT_UNHEALTHY;
    }
    if !on_move {
        mask |= SHUT_NOT_MOVE;
    }
    if !is_step_frame {
        mask |= SHUT_NOT_STEP;
    }
    if bg_pending {
        mask |= SHUT_PENDING;
    }
    mask
}

/// Launch the step's job when every condition holds; otherwise the step keeps slot 10's own picture.
fn open() {
    let pre = open_precondition_mask(
        OPEN.load(Relaxed),
        super::active(),
        super::healthy(),
        ui_thread::on_move_thread(),
        render_display::step_frame(),
        PENDING.get().is_some(),
    );
    if pre != 0 {
        SHUT_MASK.fetch_or(pre, Relaxed);
        SHUT.fetch_add(1, Relaxed);
        return;
    }
    if !crate::perf::helpers::allow_queue() || pipe_hud::holds_picture() {
        SHUT_MASK.fetch_or(SHUT_HUD, Relaxed);
        SHUT.fetch_add(1, Relaxed);
        return;
    }
    if let Err(reason) = picture::wait::window_input_checked() {
        SHUT_MASK.fetch_or(SHUT_INPUT | reason, Relaxed);
        SHUT.fetch_add(1, Relaxed);
        return;
    }
    if !parked_picture::window_submit(job) {
        FAULTS.fetch_add(1, Relaxed);
        picture::wait::window_output(false, None, 0);
        super::fail();
        return;
    }
    OPEN_TICK.store(gate::tick(), Relaxed);
    OPEN_AT.store(os::now_ns(), Relaxed);
    OPEN.store(true, Relaxed);
    OPENED.fetch_add(1, Relaxed);
}

/// Join the open job (frame thread). `keep`: the step frame's fence (slot 10 or the UI move before it): the
/// receipt waits for this frame's slot 10; `at` counts that fence.
fn close(keep: bool, at: &AtomicU64) {
    if !OPEN.load(Relaxed) || !ui_thread::on_move_thread() {
        return;
    }
    OPEN.store(false, Relaxed);
    let tick = OPEN_TICK.load(Relaxed);
    let waited = os::now_ns();
    let cost = parked_picture::window_join(tick, job);
    let now = os::now_ns();
    // The receipt is the window's own step frame's: a slot 10 of an extra or midstep frame (the step's own slot
    // 10 never ran) drops it, so no later frame of the same tick takes that picture.
    let step = render_display::step_frame();
    if keep && !step {
        NOT_STEP.fetch_add(1, Relaxed);
    }
    let keep = keep && step && tick == gate::tick();
    if keep {
        pipe_hud::choice::window_joined(waited.saturating_sub(OPEN_AT.load(Relaxed)));
        FENCE_NS.fetch_add(now.saturating_sub(waited), Relaxed);
        at.fetch_add(1, Relaxed);
    } else {
        DROPPED.fetch_add(1, Relaxed);
    }
    if !picture::wait::window_output(keep, cost, now.saturating_sub(OPEN_AT.load(Relaxed))) {
        FAULTS.fetch_add(1, Relaxed);
        super::fail();
    }
}

/// Slot 10's entry, before any display module's sample or enter (the receipt is taken later in the slot by
/// early::consume): the window's fence.
pub(crate) fn slot10() {
    DEFER_TICK.store(0, Relaxed); // a window still waiting for the UI move never opens after slot 10
    close(true, &AT_SLOT10);
}

/// Modes 4..=6, slot 10's entry BEFORE the ring's display sample: join the job, so the sample reads the bank put
/// back; the receipt still waits for this frame's slot 10 (whose slot10() then finds the window closed).
pub(crate) fn before_sample() {
    if pose_guard() {
        DEFER_TICK.store(0, Relaxed);
        close(true, &AT_SAMPLE);
    }
}

/// VBI slot 9, before X4's sound update: join any open window (keeping its receipt for slot 10). Clients 2 and up
/// (`pres_sound_move`): `pres_enter`/`pres_leave` never mutate `VIEW_CACHE`/`pilot_eye` under the helper. Client 1's
/// update runs beside the window (`perf::camera_guard`).
pub(crate) fn before_sound() {
    close(true, &AT_SAMPLE);
}

/// render_display drew its own in-between (render-only) frame: counted while the stage is on.
pub(crate) fn render_frame_drawn() {
    if requested() && super::active() {
        MID.fetch_add(1, Relaxed);
    }
}

/// X4's UI move (frame thread), before own_predict_hud's display scope: closes the window in modes 1..=2
/// and before Client 2's frame-thread `pres_enter()` (keeping its receipt for slot 10).
pub(crate) fn ui_entry() {
    crate::perf::v3_faction_picture::maps::ui_ran();
    if !shared() || crate::presentation::render::render_rng::early::presenting_other() {
        close(true, &AT_UI);
    }
    if requested() && ui_thread::on_move_thread() && render_display::step_frame() {
        UI_TICK.store(gate::tick(), Relaxed);
        UI_AT.store(os::now_ns(), Relaxed);
    }
}

/// X4's UI move's exit (frame thread, after own_predict_hud's scope closed): deferred modes open the window here.
pub(crate) fn ui_exit() {
    if !requested() || !ui_thread::on_move_thread() || !render_display::step_frame() {
        return;
    }
    let at = UI_AT.swap(0, Relaxed);
    if at != 0 {
        UI_NS.fetch_add(os::now_ns().saturating_sub(at), Relaxed);
    }
    let tick = gate::tick();
    if DEFER_TICK.load(Relaxed) == tick && tick != 0 {
        DEFER_TICK.store(0, Relaxed);
        open();
        if OPEN.load(Relaxed) {
            LATE.fetch_add(1, Relaxed);
        }
    }
}

/// The stage's next release, its restore: the window closes first, its receipt dropped.
pub(super) fn close_dropping() {
    DEFER_TICK.store(0, Relaxed);
    close(false, &AT_SLOT10);
}

/// At the stage's arm, after the boundary: false only when requested and refused (the stage still runs).
pub(super) fn install() -> bool {
    if !requested() || SITE.installed() {
        return true;
    }
    SITE.aim_call(&PUBLISH_CALL, c"picture_window", None);
    let hook = Code::of(publish_hook as Publish);
    let stub = STUB.get().or_else(|| Stub::near(&PUBLISH_CALL, hook, |code| SITE.reaches(code)));
    let Some(stub) = stub else {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    };
    STUB.set(Some(stub));
    SITE.aim_call(&PUBLISH_CALL, c"picture_window", Some(stub.code()));
    if !(SITE.reaches(stub.code()) && SITE.install()) {
        REFUSED.fetch_add(1, Relaxed);
        return false;
    }
    true
}

/// The publish call is ours now.
pub(crate) fn installed() -> bool {
    SITE.installed()
}

/// The installed site is still ours (true while not installed).
pub(super) fn owned() -> bool {
    !SITE.installed() || SITE.owned()
}

/// Never write over a foreign patch; the open job is joined first.
pub(super) fn restore() -> bool {
    PRES_PINNED_TID.store(0, Relaxed);
    close_dropping();
    let sound = sound_entry::restore();
    (!SITE.installed() || SITE.restore()) && sound
}

/// The window's row fields (only once requested).
pub(super) fn fields(row: &mut Row<'_>) {
    if !requested() {
        return;
    }
    row.u64("win_site", u64::from(installed()));
    row.u64("win_open", OPENED.load(Relaxed));
    row.u64("win_slot10", AT_SLOT10.load(Relaxed));
    row.u64("win_ui", AT_UI.load(Relaxed));
    row.u64("win_dropped", DROPPED.load(Relaxed));
    row.u64("win_not_step", NOT_STEP.load(Relaxed));
    row.u64("win_fence_ns", FENCE_NS.load(Relaxed));
    row.u64("win_sound_ns", sound_entry::update_ns());
    let shut = SHUT.load(Relaxed);
    row.u64("win_shut", shut);
    if shut != 0 {
        row.u64("win_shut_mask", SHUT_MASK.load(Relaxed));
    }
    row.u64("win_fault", FAULTS.load(Relaxed));
    row.u64("win_refused", REFUSED.load(Relaxed));
    row.u64("win_hold_ms", u64::from(hold_ms()));
    row.u64("win_mode", u64::from(ON.load(Relaxed)));
    row.u64("win_late", LATE.load(Relaxed));
    row.u64("win_ui_ns", UI_NS.load(Relaxed));
    if shared() {
        row.u64("win_ui_skip", UI_SKIP.load(Relaxed));
        row.u64("win_scope_wait_ns", SCOPE_WAIT_NS.load(Relaxed));
        row.u64("win_scope_late", SCOPE_LATE.load(Relaxed));
    }
    if unified() {
        row.u64("win_unified_seq", UNIFIED_SEQ.load(Relaxed));
        row.u64("win_ui_helper_wait_ns", UI_HELPER_WAIT_NS.load(Relaxed));
        row.u64("win_ui_helper_late", UI_HELPER_LATE.load(Relaxed));
    }
    row.u64("win_mid", MID.load(Relaxed));
    if pose_guard() {
        row.u64("win_sample_join", AT_SAMPLE.load(Relaxed));
    }
    // Only with room left for them and the fields after them (a cut row is lost whole).
    if row.has_room(REFUSAL_ROOM) {
        for (name, count) in REFUSAL_ROWS.into_iter().zip(&REFUSED_BY) {
            row.u64(name, count.load(Relaxed));
        }
    }
}

/// The switches' parsing and Mode 6 sequencing rules (picture::selftest's companion; no session touched).
pub(super) fn selftest() -> bool {
    let t = |s: &[u8]| {
        let mut text = [0u8; 4];
        text[..s.len()].copy_from_slice(s);
        hold_value(s.len() as u32, &text)
    };
    let scope = AtomicU32::new(FREE);
    let scope_ok = scope_take(&scope, UI_HELPER)
        && !scope_take(&scope, JOB)
        && !scope_give(&scope, JOB)
        && scope_give(&scope, UI_HELPER)
        && scope_take(&scope, JOB)
        && !scope_take(&scope, UI_HELPER)
        && scope_give(&scope, JOB);
    switch_on(1, b'1')
        && switch_value(1, b'2') == 2
        && switch_value(1, b'3') == 3
        && switch_value(1, b'4') == 4
        && switch_value(1, b'5') == 5
        && switch_value(1, b'6') == 6
        && switch_value(1, b'7') == 0
        && switch_value(0, 0) == 5
        && !switch_on(1, b'0')
        && !switch_on(2, b'1')
        && mode_shared(6)
        && mode_guarded(6)
        && mode_unified(6)
        && !mode_after_ui(6)
        && !should_defer_open(6, 10, 9, true)
        && should_defer_open(6, 10, 9, false)
        && should_defer_open(5, 10, 9, true)
        && scope_ok
        && t(b"") == 0
        && t(b"7") == 7
        && t(b"50") == 50
        && t(b"51") == 0
        && t(b"100") == 0
        && t(b"x") == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exactly '1' to '6' turns the window on; the hold takes 1..=50 ms digits only.
    #[test]
    fn switches_parse() {
        assert!(selftest());
    }

    /// Mode 4 is mode 3's one owner plus the guard; modes 0..3 have neither guard nor unified split.
    #[test]
    fn mode_four_shares_and_guards() {
        assert!(mode_shared(3) && mode_shared(4));
        assert!(!mode_shared(0) && !mode_shared(1) && !mode_shared(2));
        assert!(mode_guarded(4));
        assert!((0..4).all(|mode| !mode_guarded(mode)));
        assert_eq!(switch_value(1, b'4'), 4);
        assert!(!mode_after_ui(4));
    }

    /// Mode 5 is mode 4 (one owner, the guard) opened at the UI move's exit as mode 2 is.
    #[test]
    fn mode_five_is_four_after_the_ui_move() {
        assert!(mode_shared(5) && mode_guarded(5) && mode_after_ui(5));
        assert!(mode_after_ui(2) && !mode_shared(2) && !mode_guarded(2));
        assert!([0, 1, 3, 4, 6].into_iter().all(|mode| !mode_after_ui(mode)));
        assert_eq!(switch_value(1, b'5'), 5);
    }

    /// Mode 6 opens at slot 3 when UI Move is offloaded to ui_thread, and falls back to mode 5 deferral when not.
    #[test]
    fn mode_six_unified_presentation_split() {
        assert_eq!(switch_value(1, b'6'), 6);
        assert_eq!(switch_value(1, b'7'), 0);
        assert!(mode_shared(6) && mode_guarded(6) && mode_unified(6));
        assert!(!mode_shared(7) && !mode_guarded(7) && !mode_unified(7));
        assert!((0..6).all(|mode| !mode_unified(mode)));
        assert!(!should_defer_open(6, 10, 9, true));
        assert!(should_defer_open(6, 10, 9, false));
        assert!(!should_defer_open(6, 10, 8, false));
        assert!(!should_defer_open(6, 1, 0, false));
        assert!(should_defer_open(5, 10, 9, true));
        assert!(should_defer_open(2, 10, 9, true));
        assert!(!should_defer_open(4, 10, 9, false));
    }

    /// One row key per refusal reason, in the enum's order.
    #[test]
    fn refusal_rows_follow_the_reasons() {
        let reasons = [
            Refusal::MidNotReady,
            Refusal::MidNothing,
            Refusal::MidUnchanged,
            Refusal::OwnView,
            Refusal::OwnPose,
            Refusal::OwnSwap,
        ];
        assert_eq!(reasons.len(), REFUSALS);
        for (i, why) in reasons.into_iter().enumerate() {
            assert_eq!(why as usize, i);
        }
        assert_eq!(REFUSAL_ROWS[Refusal::MidUnchanged as usize], "win_mid_same");
        assert_eq!(REFUSAL_ROWS[Refusal::OwnPose as usize], "win_own_pose");
    }

    /// SCOPE owner: one holder at a time across JOB, UI, and Mode 6's UI_HELPER; only the holder gives it back.
    #[test]
    fn scope_one_owner() {
        let scope = AtomicU32::new(FREE);
        assert!(scope_take(&scope, JOB));
        assert!(!scope_take(&scope, UI));
        assert!(!scope_take(&scope, UI_HELPER));
        assert!(!scope_give(&scope, UI));
        assert!(!scope_give(&scope, UI_HELPER));
        assert!(scope_give(&scope, JOB));
        assert!(scope_take(&scope, UI));
        assert!(!scope_take(&scope, JOB));
        assert!(!scope_take(&scope, UI_HELPER));
        assert!(scope_give(&scope, UI));
        assert!(scope_take(&scope, UI_HELPER));
        assert!(!scope_take(&scope, JOB));
        assert!(!scope_take(&scope, UI));
        assert!(!scope_give(&scope, JOB));
        assert!(scope_give(&scope, UI_HELPER));
        assert_eq!(scope.load(Relaxed), FREE);
    }

    /// Precondition shut-mask cleanly attributes every gate and stays 0 when all conditions hold.
    #[test]
    fn open_precondition_mask_attributes_every_gate() {
        assert_eq!(open_precondition_mask(false, true, true, true, true, false), 0);
        assert_eq!(open_precondition_mask(true, true, true, true, true, false), SHUT_OPEN);
        assert_eq!(open_precondition_mask(false, false, true, true, true, false), SHUT_INACTIVE);
        assert_eq!(open_precondition_mask(false, true, false, true, true, false), SHUT_UNHEALTHY);
        assert_eq!(open_precondition_mask(false, true, true, false, true, false), SHUT_NOT_MOVE);
        assert_eq!(open_precondition_mask(false, true, true, true, false, false), SHUT_NOT_STEP);
        assert_eq!(open_precondition_mask(false, true, true, true, true, true), SHUT_PENDING);
    }

    /// Both Slot 1 (mode 5 default and mode 6 with/without ui_thread) and Slots 2..N (PresContext + pose_guard)
    /// open at the right step boundary and never defer past a missing UI tick.
    #[test]
    fn slot1_and_client2_window_open_and_guard_rules() {
        let default_mode = switch_value(0, 0);
        assert_eq!(default_mode, 5);
        assert!(mode_shared(default_mode) && mode_guarded(default_mode) && mode_after_ui(default_mode));
        // Tick 2 (first live window tick, before any prior UI_TICK): opens at publish for both Slot 1 and Slot 2+.
        assert!(!should_defer_open(default_mode, 2, 0, false));
        // Steady state (tick >= 3 after UI ran on tick-1): defers to ui_exit (after pres_leave on Client 2+).
        assert!(should_defer_open(default_mode, 10, 9, false));
        assert!(should_defer_open(default_mode, 10, 9, true));
        // Mode 6 opens at slot 3 on Slot 1 when ui_thread offloads UI Move, and falls back to ui_exit on Client 2+.
        assert!(!should_defer_open(6, 10, 9, true));
        assert!(should_defer_open(6, 10, 9, false));
    }
}

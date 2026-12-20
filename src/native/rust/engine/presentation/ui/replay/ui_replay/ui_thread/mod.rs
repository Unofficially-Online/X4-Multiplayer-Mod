//! Separate UI helper thread (`X4MP_UI_THREAD=0|1..=6`, default `5`; `=0` disables): overlaps
//! `UIController::Move` (including HUD, Lua, Universe Map, and lockstep probe) with simulation slots 7..9.
//! Modes: 1 joins after slot 10, 2 before slot 10, 3 after slot 10 with cameras before the UI render lock.
//! Modes 4, 5, 6 are 1, 2, 3 with X4's event posts/deliveries (and `pose_guard`) serialized while the helper
//! runs (`events.rs`). Mode 5 is the cleanest default alongside `X4MP_PICTURE=4` and `X4MP_OWN_UI=2` (joins
//! cleanly before slot 10 without touching `VBI_TABLE::RENDER_BANKS`). Client 2+ stays serial because
//! `pilot_present::pres_ui_move_scoped` brackets slot 6 with in-place `pres_enter`/`pres_leave` + probe
//! `pilot_present_pause`/`resume` and 8 UI subsystems (`faction_present`, missions, research, settings,
//! inventory, foot, scan, `VPL_SIM`) not covered by `pres_hooks`'s slot-10 `cs1` census.
pub(crate) mod events;
mod timing;
mod worker;
mod x4_needs;

use core::sync::atomic::Ordering::{Acquire, Release};
use core::sync::atomic::{AtomicBool, AtomicU32};

use x4::{Address, Global, gate, guard, os};

use crate::core::gate::c_api::ui_thread;
use crate::perf::switches;
use crate::presentation::ui::ui_frames::c_api::extra_read;

use super::{c_api, calls_capture, passes_run};
pub(crate) use timing::{box_lua, fields};
use x4_needs::Picture;

/// A prepared OFF state measures a control. An unconfigured DLL takes the ordinary route.
static ENABLED: AtomicBool = AtomicBool::new(false);
/// Configured mode (0 off, 1..=6 active). Each dispatch latches one mode for both ends of that step.
static MODE: AtomicU32 = AtomicU32::new(0);
/// Actual MoveWorker ID while the gate's UI identity belongs to the Lua caller.
static OWNER: AtomicU32 = AtomicU32::new(0);
/// The preceding ordinary picture, observed only on the MoveWorker.
static LAST: Global<Option<Picture>> = Global::new(None);
/// Exactly one outstanding handoff. Only its issuing thread accesses the record.
static PENDING: Global<Option<Pending>> = Global::new(None);
/// A stop from within onUpdate cannot wait for the thread running that same callback.
static RETIRING: AtomicBool = AtomicBool::new(false);

/// Only the matching late job owns the mod's additional projection.
fn lent(job: Pending, tick: u64) -> bool {
    !job.early && job.tick == tick
}

/// Slot ten normally enters the mod's projection before the original render. In late modes
/// the same code runs once on the helper after X4's UI Move, under the borrowed UI identity.
pub(crate) fn project_boxes(run: impl FnOnce()) {
    if !enabled() {
        return run();
    }
    let owner = OWNER.load(Acquire);
    if owner != 0 && owner == os::thread_id() && PENDING.get().is_some_and(|job| lent(job, gate::tick())) {
        timing::covered();
    } else {
        timing::hud(owner != 0 && on_helper(), run);
    }
}

/// The inputs to the rendezvous, independent of any subsequent phase change.
#[derive(Clone, Copy)]
struct Pending {
    /// Handler expected at slot ten.
    object: usize,
    /// Same-step check.
    tick: u64,
    /// Earlier fence for isolating render races.
    early: bool,
    /// In camera-first mode, the UI handler expected at the later render handoff.
    delay_ui: Option<Address>,
    /// Beginning of the handoff.
    start: u64,
    /// Time at which the MoveWorker can go on.
    sent: u64,
}

/// Parse `X4MP_UI_THREAD`: unset defaults to `0` (opt-in; `'1'..='6'` selects explicitly; malformed values fail closed to `0`).
fn parse_mode(len: u32, first: u8) -> u32 {
    if len == 1 && (b'1'..=b'6').contains(&first) { u32::from(first - b'0') } else { 0 }
}

/// Read `X4MP_UI_THREAD` at ui_replay install; refuse if shadow handoff is configured.
pub(crate) fn install() {
    let mut setting = [0; 8];
    let size = switches::setting(c"X4MP_UI_THREAD", &mut setting);
    let mode = parse_mode(size, setting[0]);
    if mode == 0 {
        return;
    }
    if switches::setting(c"X4MP_UI_HANDOFF", &mut setting) == 6 && &setting[..6] == b"shadow" {
        return;
    }
    LAST.set(None);
    RETIRING.store(false, Release);
    ENABLED.store(true, Release);
    MODE.store(mode, Release);
}

/// The join point and camera order of a mode; 4, 5 and 6 add the event guard to 1, 2 and 3.
fn base(mode: u32) -> u32 {
    if mode >= 4 { mode - 3 } else { mode }
}

/// The current thread is the UI helper.
pub(crate) fn on_helper() -> bool {
    let helper = worker::id();
    helper != 0 && helper == os::thread_id()
}

/// Fast bypass for installations with no UI helper configured.
pub(crate) fn enabled() -> bool {
    ENABLED.load(Acquire)
}

/// True when the UI helper is enabled and configured to offload UI Move (modes 1..=6).
pub(crate) fn active() -> bool {
    enabled() && MODE.load(Acquire) != 0
}

/// True when the UI helper will offload UI Move on this step (client 1 only; client 2+ holds pilot_present).
pub(crate) fn active_for_step() -> bool {
    active() && !crate::presentation::render::render_rng::early::presenting_other()
}

/// Per-tick hook from ui_replay's pass (both C and Rust builds): arms own_ui and pins MoveWorker once.
pub(crate) fn pass(tick: u64) {
    if tick > 0 {
        crate::perf::own_ui::ensure_armed();
        crate::perf::background::pin_sim_once();
    }
}

/// Entry from C ui_replay's uirep_ui_move: delegates to Rust ui_move when X4MP_UI_THREAD is enabled.
pub(crate) fn c_move(object: Address) -> bool {
    if !enabled() {
        return false;
    }
    calls_capture::ui_move(object);
    true
}

/// Keep the exclusive simulation identity on the real MoveWorker even while `ui_thread` is lent to the helper.
pub(crate) fn on_move_thread() -> bool {
    match OWNER.load(Acquire) {
        0 => gate::on_frame_thread(),
        owner => owner == os::thread_id(),
    }
}

/// Shutdown outside the controller can release everything immediately. Otherwise defer to the join.
pub(crate) fn restore() {
    if enabled() {
        MODE.store(0, Release);
        RETIRING.store(true, Release);
        if OWNER.load(Acquire) == 0 && ENABLED.swap(false, Acquire) {
            worker::close();
            events::restore();
        }
    }
}

/// Only ordinary admitted steps may dispatch. Extra frames always stay serial.
fn ordinary() -> bool {
    gate::active() && gate::boot_phase() == 3 && !gate::loading() && gate::tick() != 0 && extra_read() == 0
}

/// Either transfer one obligation, including its depth cleanup, or leave it with the caller.
fn launch(object: Address, mode: u32, start: u64) -> Option<()> {
    // Client 2+ MUST stay serial on MoveWorker for slot 6 (`UIController::Move`):
    // 1. `pilot_present/entries.h::pres_ui_move_scoped` enters `pres_enter()` before calling us and
    //    immediately calls `pres_leave()` when we return, which would race the UI helper thread and
    //    cause `pres_hooks::view_scope::SavedView::enter` to fail closed (`present_open() != 0`).
    // 2. `native_gate_probe.lua` calls `gate.pilot_present_pause()` / `pilot_present_resume()` inside
    //    slot 6, which calls `pres_enter()`/`pres_leave()` on `ui_thread` (mutating canonical SIM bytes
    //    concurrently with MoveWorker slots 7..9 if lent to the UI helper).
    // 3. `pres_hooks` covers GameRender's slot-10 `cs1` census only — NOT `fpres_enter` (faction tree /
    //    `g_PlayerFaction`), `mpp_active_enter`, `rsch_view_enter`, `pres_settings_hook`,
    //    `pres_foot_inventory_at`, `pres_foot_enter`, `scl/scm_present_enter`, or 5/6 `VPL_SIM` globals.
    // 4. `ui_replay/calls_capture` `b'P'` checks `arg == p1_player()`, which would reject redirected `pk_ptr`.
    if crate::presentation::render::render_rng::early::presenting_other() {
        return None;
    }
    let guarded = mode >= 4;
    let mode = base(mode);
    let picture = LAST.get()?;
    let context = x4_needs::capture(object, picture)?;
    let helper = worker::start()?;
    let owner = os::thread_id();
    if helper == 0 || helper == owner || !c_api::fn_ui_move_known() {
        return None;
    }
    if guarded && !events::ready() {
        return None;
    }
    let tick = gate::tick();
    LAST.set(None);
    OWNER.store(owner, Release);
    // The probe's gate calls check this identity. Hold it stable until the helper has returned.
    ui_thread.set(helper);
    events::arm(guarded);
    crate::perf::own_ui::ensure_armed();
    crate::perf::own_ui::publish();
    if !worker::send(context, object, mode != 2) {
        events::arm(false);
        ui_thread.set(owner);
        OWNER.store(0, Release);
        return None;
    }
    let pending = Pending {
        object: picture.object,
        tick,
        early: mode == 2,
        delay_ui: (mode == 3).then_some(object),
        start,
        sent: os::now_ns(),
    };
    PENDING.set(Some(pending));
    Some(())
}

/// Called only for the outermost Move, after incrementing the UI depth.
pub(super) fn run(object: Address) {
    if !gate::on_frame_thread() || !ordinary() {
        crate::perf::background::window::before_serial_ui();
        calls_capture::move_body(object, true);
        return;
    }
    let mode = MODE.load(Acquire);
    let start = os::now_ns();
    if mode != 0 && launch(object, mode, start).is_some() {
        return;
    }
    crate::perf::background::window::before_serial_ui();
    timing::measure(false, || calls_capture::move_body(object, true));
    timing::serial(start, mode != 0);
}

/// Join exactly once and return UI ownership before any following admission.
fn finish(job: Pending, missed: bool) {
    let join = os::now_ns();
    let result = worker::wait();
    events::arm(false);
    PENDING.set(None);
    ui_thread.set(os::thread_id());
    OWNER.store(0, Release);
    if let Some(span) = result {
        timing::joined(span, job.start, job.sent, join, job.early, missed);
    } else {
        MODE.store(0, Release);
        passes_run::async_fail(x4::CText::of(c"ui_worker_exit"));
    }
    if RETIRING.load(Acquire) {
        restore();
    }
}

/// Reentry on the helper is part of the current Move. A second Move on its issuer must wait.
pub(super) fn before_move() {
    let owner = OWNER.load(Acquire);
    if owner != 0
        && owner == os::thread_id()
        && let Some(job) = PENDING.get()
    {
        finish(job, true);
    }
}

/// Drain any stale pending UI helper job on the MoveWorker before a bank swap (Mode 6 safety fence).
pub(crate) fn drain_if_pending() {
    if enabled() {
        before_move();
    }
}

/// Use the early fence on any unexpected render call from the issuer.
fn early_join(job: Pending, object: usize, tick: u64, ready: bool) -> (bool, bool) {
    let missed = !ready || object != job.object || tick != job.tick;
    (job.early || missed, missed)
}

/// Only the original presentation call may borrow the two banks. No synthetic frame uses them.
pub(crate) fn present(object: usize, render: impl FnOnce()) {
    let owner = OWNER.load(Acquire);
    if owner != 0
        && owner == os::thread_id()
        && let Some(job) = PENDING.get()
        && job.object == object
        && let Some(ui) = job.delay_ui
    {
        x4_needs::camera_first(ui, render);
    } else {
        render();
    }
}

/// All returns, including an exception inside picture preparation, release the outstanding job.
pub(crate) fn picture(object: usize, hook: Address, ready: bool, render: impl FnOnce()) {
    if !on_move_thread() {
        render();
        return;
    }
    let tick = gate::tick();
    if let Some(job) = PENDING.get() {
        let (early, missed) = early_join(job, object, tick, ready);
        if early {
            finish(job, missed);
            render();
        } else {
            guard::finally(render, || finish(job, false));
        }
    } else {
        render();
    }
    if ready && enabled() && ordinary() {
        LAST.set(Some(Picture { tick, object, hook }));
    }
}

/// The native batch exercises the production fence decision and clipped timing without a game.
pub(crate) fn selftest() -> bool {
    let job = Pending { object: 1, tick: 42, early: false, delay_ui: None, start: 0, sent: 0 };
    timing::selftest()
        && worker::selftest()
        && x4_needs::selftest()
        && parse_mode(0, 0) == 0
        && parse_mode(1, b'5') == 5
        && parse_mode(1, b'6') == 6
        && parse_mode(1, b'0') == 0
        && parse_mode(1, b'7') == 0
        && parse_mode(2, b'5') == 0
        && (base(1), base(2), base(3), base(4), base(5), base(6)) == (1, 2, 3, 1, 2, 3)
        && lent(job, 42)
        && !lent(job, 43)
        && !lent(Pending { early: true, ..job }, 42)
        && early_join(job, 1, 42, true) == (false, false)
        && early_join(Pending { early: true, ..job }, 1, 42, true) == (true, false)
        && early_join(job, 2, 42, true) == (true, true)
        && early_join(job, 1, 43, true) == (true, true)
        && early_join(job, 1, 42, false) == (true, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `X4MP_UI_THREAD` defaults to mode 0 (opt-in), enables cleanly on `'5'`/`'6'`, and passes its full native selftest.
    #[test]
    fn ui_thread_switch_and_selftest_pass() {
        assert_eq!(parse_mode(0, 0), 0);
        assert_eq!(parse_mode(1, b'0'), 0);
        assert_eq!(parse_mode(1, b'5'), 5);
        assert_eq!(parse_mode(1, b'6'), 6);
        assert_eq!(parse_mode(1, b'7'), 0);
        assert_eq!(parse_mode(2, b'5'), 0);
        assert!(selftest());
    }
}

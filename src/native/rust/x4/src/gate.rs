//! The gate's own state as modules read it: the tick, whether a session runs, the boot, the frame thread.
use crate::{bridge, os};

/// The gate's tick: the last admitted frame (C's `stats.issued`).
#[inline]
pub fn tick() -> u64 {
    bridge::tick()
}

/// A session runs (C's `stats.active != 0`).
#[inline]
pub fn active() -> bool {
    bridge::active() != 0
}

/// The boot mode (C's `boot_mode`; non-zero: loading a snapshot).
#[inline]
pub fn boot_mode() -> i32 {
    bridge::boot_mode()
}

/// The boot phase (C's `boot_phase`; 3 = the session's frames are admitted).
#[inline]
pub fn boot_phase() -> i32 {
    bridge::boot_phase()
}

/// A snapshot is loading and its frames are not admitted yet.
#[inline]
pub fn loading() -> bool {
    bridge::loading()
}

/// The caller's frame thread (C's `ui_thread`): the MoveWorker; on the HUD helper during its job, the helper itself, so
/// that both answer as the frame thread (core/gate/hud_thread.h).
#[inline]
pub fn frame_thread() -> u32 {
    let hud = bridge::hud_thread();
    if hud != 0 && hud == os::thread_id() { hud } else { move_thread() }
}

/// X4's MoveWorker, whoever asks (C's `ui_thread_move`).
#[inline]
pub fn move_thread() -> u32 {
    bridge::ui_thread()
}

/// The caller is the HUD helper inside a lent UI move (C's `hud_here()`).
#[inline]
pub fn on_hud_thread() -> bool {
    let hud = bridge::hud_thread();
    hud != 0 && hud == os::thread_id()
}

/// Lend X4's UI move to the thread `id`; 0 takes it back. Only the MoveWorker, while no job runs.
pub fn lend_ui(id: u32) {
    bridge::set_hud_thread(id);
}

/// The caller runs on the frame thread (C's `GetCurrentThreadId() == ui_thread`).
#[inline]
pub fn on_frame_thread() -> bool {
    os::thread_id() == frame_thread()
}

/// Nobody is the frame thread until `return_frame_thread`: the frame thread lends its name out while it works beside
/// helpers (perf::fight_move), so that every hook decides alike on all of them. The name, to be given back.
#[inline(never)]
pub fn lend_frame_thread() -> u32 {
    let id = bridge::ui_thread();
    bridge::set_ui_thread(0);
    id
}

/// C's struct where its hooks look for perf::fight_guns (core/gate/fight_guns.h).
pub fn fight_guns() -> crate::Address {
    crate::Address::new(bridge::fight_guns() as usize)
}

/// The name back.
#[inline(never)]
pub fn return_frame_thread(id: u32) {
    bridge::set_ui_thread(id);
}

/// C's `accept_ui()`: the caller is the frame thread, or (while a snapshot's first frames run) becomes it. The
/// common answer (already the frame thread) is read inline; every other case is C's own function.
#[inline(always)]
pub fn accept_frame_thread() -> bool {
    on_frame_thread() || bridge::accept_ui() != 0
}

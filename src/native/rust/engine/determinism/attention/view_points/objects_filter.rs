//! Evaluations kept out of the simulation: those a camera handler or a cutscene shot asks for
//! (native_gate_view_triggers), and those the frame thread asks for inside a client-local scope
//! (native_gate_view_ui). They run on one PC only, so 'block' answers them with the object's current level;
//! 'observe' only counts them.
use x4::c::c_int;
use x4::data::{attention, camera, component, game_render, ui_controller, universe_id};
use x4::{CText, Component};

use super::c_api;
use super::state::STATE;
use super::types::*;
use crate::presentation::ui::replay::ui_replay::ui_scope::{self, Fence};

/// scf_quick's answer: the flags show none of the scopes the stack walk looks for.
const FLAGS_SHOW_NONE: u32 = 1;
/// scf_quick's answer: the same, and the walk is made and compared with them.
const FLAGS_COMPARE: u32 = 2;

// ---- Triggers: camera and cutscene call sites ----

/// Each trigger site is a 5-byte call of SetAttention ending at its listed return address.
pub fn trigger_sites_verify() -> bool {
    attention::TRIGGER_RETURNS
        .iter()
        .all(|&site| x4::image::call_target_before(site) == Some(component::function::SET_ATTENTION.rva))
}

/// The index of the trigger's call site among the known ones.
pub fn trigger_find(trigger: u32) -> Option<usize> {
    attention::TRIGGER_RETURNS.iter().position(|&site| site == trigger)
}

/// The object's current level when a known trigger asked and 'block' keeps it out; None: evaluate.
pub fn trigger_filter(object: Option<Component>, trigger: Option<usize>) -> Option<c_int> {
    let index = trigger?;
    STATE.filter_counts.trigger_counts.bump_at(index);
    if STATE.trigger_mode.get() != FilterMode::BLOCK {
        return None;
    }
    // A simulation cutscene's camera shot: a viewer from the next latch on.
    c_api::cutscene_shot_note(attention::TRIGGER_RETURNS[index]);
    let Some(current) = object.and_then(Component::attention) else {
        STATE.counts.unreadable.bump();
        return None;
    };
    STATE.trigger_blocked.bump();
    Some(current)
}

/// gate.view_points_triggers(mode): before the first step, on the frame thread, after arming.
pub fn triggers_arm(mode: FilterMode) -> bool {
    // An identical re-arm (the UI reloads after the snapshot load) is accepted even after the first tick.
    if STATE.trigger_mode.get() != FilterMode::OFF {
        return STATE.trigger_mode.get() == mode;
    }
    if (mode != FilterMode::BLOCK && mode != FilterMode::OBSERVE)
        || !STATE.installed.is_set()
        || x4::gate::tick() != 0
        || !x4::gate::on_frame_thread()
    {
        return false;
    }
    if !trigger_sites_verify() {
        STATE.arming.stage.set(CText::of(c"trigger_sites"));
        return false;
    }
    STATE.filter_counts.trigger_counts.fill(0);
    STATE.trigger_blocked.set(0);
    STATE.trigger_mode.set(mode);
    true
}

// ---- UI: client-local scopes ----

/// The X4 return addresses of the evaluation's stack, innermost first (tests may supply them).
/// Stack window: same arithmetic as C.
pub fn ui_stack_read(frames: &mut [u32]) -> usize {
    if let Some(stack) = STATE.ui_stack_override.get() {
        return c_api::ui_stack_from_override(stack, frames);
    }
    let window = frames.len().min(UI_STACK_FRAMES);
    x4::stack::capture_rvas(1, &mut frames[..window])
}

/// The scope the stack shows; the camera scope is tested before the probe's-frame exemption.
pub fn ui_scope_find(frames: &[u32]) -> UiScope {
    if frames.iter().any(|&rva| camera::range::POST_EVENTS.holds(rva)) {
        return UiScope::CAMERA; // a camera event
    }
    if c_api::probe_frame() != 0 {
        return UiScope::NONE; // the probe's frame: canonical gate work
    }
    ui_scope::decide(
        Fence::View,
        || move_or_render(frames),
        |inside| {
            if inside {
                UiScope::SLOT6
            } else if frames.iter().any(|&rva| game_render::range::MOVE.holds(rva)) {
                UiScope::RENDER
            } else {
                UiScope::NONE
            }
        },
    )
}

/// The unmodified Move test and innermost UI / render ordering, used as the shadow reference.
fn move_or_render(frames: &[u32]) -> UiScope {
    if c_api::ui_move_depth() > 0 {
        return UiScope::SLOT6;
    }
    for &rva in frames {
        if ui_controller::range::MOVE.holds(rva) {
            return UiScope::SLOT6;
        }
        if game_render::range::MOVE.holds(rva) {
            return UiScope::RENDER;
        }
    }
    UiScope::NONE
}

/// Which client-local scope the calling thread is in (NONE: the simulation's own work).
/// Checks `render_rng::on_slot_thread()` BEFORE `on_frame_thread()` so VBI slot 10 (`GameRender::Move` /
/// `HoloMap::Prepare`) offloaded onto an `X4MP_PICTURE=4` background helper thread still reports
/// `UiScope::RENDER` to `map_specs`, `view_points::ui_filter`, `timed_sweep`, and `anim_listeners` without
/// leaking `UiScope::RENDER` onto concurrent `MoveWorker` / `PATH_PARALLEL` threads.
pub fn ui_scope_get() -> UiScope {
    if STATE.counts.refreshing.get() != 0 {
        return UiScope::NONE;
    }
    let on_frame = x4::gate::on_frame_thread();
    if on_frame && c_api::presentation_open() != 0 {
        return UiScope::PRESENT;
    }
    if crate::presentation::render::render_rng::on_slot_thread() {
        return UiScope::RENDER;
    }
    if !on_frame {
        return UiScope::NONE;
    }
    let view_thread = c_api::view_scope_thread();
    if view_thread != 0 && view_thread == x4::os::thread_id() {
        return UiScope::VIEW;
    }
    if c_api::dispatch_depth() > 0 {
        return UiScope::DISPATCH;
    }
    let quick = if STATE.ui_stack_override.get().is_some() { 0 } else { c_api::scope_flags_quick() };
    if quick == FLAGS_SHOW_NONE {
        return ui_scope_find(&[]); // a stack with none of the bodies: the flags' part alone
    }
    let mut frames = [0u32; UI_STACK_FRAMES];
    let found = ui_stack_read(&mut frames);
    let scope = ui_scope_find(&frames[..found]);
    if quick == FLAGS_COMPARE {
        c_api::scope_flags_compare(scope.value(), ui_scope_find(&[]).value());
    }
    if c_api::unwind_compare_on() != 0 && STATE.ui_stack_override.get().is_none() {
        // native_gate_unwind_compare: the same answer from Windows' own walk, which stops at stub pages.
        let mut old = [0u32; UI_STACK_FRAMES];
        let old_found = x4::stack::unwind_rvas(0, &mut old);
        let old_scope = ui_scope_find(&old[..old_found]);
        c_api::unwind_compare_note(
            c_int::from(found > old_found),
            old_scope.value(),
            scope.value(),
            x4::gate::tick(),
        );
    }
    scope
}

/// The object's current level when the frame thread is in a client-local scope and 'block' keeps it out (the
/// client's own objects excepted: the UI needs them evaluated as X4 does); None: evaluate.
pub fn ui_filter(object: Option<Component>) -> Option<c_int> {
    let scope = ui_scope_get();
    if scope == UiScope::NONE {
        return None;
    }
    STATE.filter_counts.ui_counts.bump_at(scope.value() as usize);
    if let Some(runtime) = object.and_then(Component::runtime_id)
        && c_api::local_runtime_slot(runtime as u32 & universe_id::INDEX_MASK) != 0
    {
        STATE.filter_counts.ui_local.bump();
        return None;
    }
    if STATE.ui_mode.get() != FilterMode::BLOCK {
        return None;
    }
    let Some(current) = object.and_then(Component::attention) else {
        STATE.counts.unreadable.bump();
        return None;
    };
    STATE.filter_counts.ui_blocked.bump();
    Some(current)
}

/// gate.view_points_ui(mode): before the first step, on the frame thread, after arming.
pub fn ui_arm(mode: FilterMode) -> bool {
    if STATE.ui_mode.get() != FilterMode::OFF {
        return STATE.ui_mode.get() == mode; // identical re-arm after a UI reload
    }
    if (mode != FilterMode::BLOCK && mode != FilterMode::OBSERVE)
        || !STATE.installed.is_set()
        || x4::gate::tick() != 0
        || !x4::gate::on_frame_thread()
    {
        return false;
    }
    if !ui_camera_verify() {
        STATE.arming.stage.set(CText::of(c"ui_camera"));
        return false;
    }
    STATE.filter_counts.ui_counts.fill(0);
    STATE.filter_counts.ui_blocked.set(0);
    STATE.filter_counts.ui_local.set(0);
    STATE.ui_mode.set(mode);
    true
}

/// The camera scope's range is X4's camera event function as studied (x4/camera.h checks its entry and end).
pub fn ui_camera_verify() -> bool {
    c_api::camera_post_events_found() != 0
}

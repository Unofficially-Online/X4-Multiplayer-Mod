//! One slot 10 call (pilot_present's pres_render_call, before X4's own): X4LAN_BOXES moves every box to this
//! frame's projection, X4's scene update runs once more so the positions reach the draw lists, and the biggest box
//! is measured against the step's placement and the drawn node.
use core::ffi::c_int;

use x4::c::Opaque;
use x4::guard::{self, Filter};
use x4::sync::X4Lock;
use x4::{Address, CText, gate};

use super::boxes_inject::fail;
use super::c_api::{self, walk};
use super::scene_find::{camera_blocks, node_xy, pins, scene_of};
use super::state::STATE;
use super::types::{GAP_BIG, MOVE_BIG, NO_REF, REGISTRY, RESULTS, STATE_HEAD};
use crate::perf::pipe_hud::cameras;
use crate::presentation::ui::replay::ui_replay::ui_thread;

/// Off for the session with `why`.
fn stop(why: &'static core::ffi::CStr) {
    STATE.off.set(true);
    STATE.why.set(CText::of(why));
}

/// X4's update of the target system's scene, timed; false when it faulted (C: hbox_commit).
fn commit(scene: Address) -> bool {
    let start = c_api::qpc();
    let faulted = guard::catch(Filter::AccessViolation, || c_api::scene_update(scene)).is_err();
    let us = c_api::qpc_us(c_api::qpc() - start);
    if faulted {
        return false;
    }
    STATE.commits.bump();
    STATE.commit_us_sum.set(STATE.commit_us_sum.get().wrapping_add(us));
    if us > STATE.commit_us_max.get() {
        STATE.commit_us_max.set(us);
    }
    true
}

/// The distance from (x, y) to a float point, in C's double arithmetic.
fn distance(x: f64, y: f64, to: [f32; 2]) -> f64 {
    let dx = x - f64::from(to[0]);
    let dy = y - f64::from(to[1]);
    x4::math::sqrt(dx * dx + dy * dy)
}

/// The biggest box (or the first icon) and its projection (x, y) in this frame: the step's placement and the drawn
/// node against it; `before` is the node's position before the update (C: hbox_measure).
fn measure(element: Address, x: f64, y: f64, before: Option<[f32; 2]>) {
    if element.is_null() || !x.is_finite() || !y.is_finite() {
        return;
    }
    if !c_api::frame_open() {
        STATE.step_valid.set(before.is_some());
        STATE.step_element.set(Opaque::of_value(element.value()));
        if let Some(before) = before {
            STATE.step_xy.set(before);
        }
    }
    if STATE.step_valid.is_set() && STATE.step_element.get().value() == element.value() {
        let gap = distance(x, y, STATE.step_xy.get());
        STATE.gap_n.bump();
        STATE.gap_sum.set(STATE.gap_sum.get() + gap);
        if gap > STATE.gap_max.get() {
            STATE.gap_max.set(gap);
        }
        if gap > GAP_BIG {
            STATE.gap_big.bump();
        }
    }
    if let Some(now) = node_xy(element) {
        let off = distance(x, y, now);
        STATE.drawn_n.bump();
        STATE.drawn_sum.set(STATE.drawn_sum.get() + off);
        if off > STATE.drawn_max.get() {
            STATE.drawn_max.set(off);
        }
    }
}

/// A positive finite count as C's `(uint64_t)value`.
fn count_of(value: f64) -> Option<u64> {
    (value.is_finite() && value > 0.0).then(|| x4::float::to_u64_c(value))
}

/// X4LAN_BOXES called in the kept state, its twelve results counted, X4's scene update after a move (C: hbox_call).
fn call(state: Opaque, scene: Address) {
    let top = c_api::lua_gettop(state);
    c_api::lua_rawgeti(state, REGISTRY, STATE.reference.get());
    let status = match guard::catch(Filter::AccessViolation, || {
        ui_thread::box_lua(|| c_api::lua_pcall(state, 0, RESULTS, 0))
    }) {
        Ok(status) => status,
        Err(_) => {
            let _ = guard::catch(Filter::AccessViolation, || c_api::lua_settop(state, top));
            stop(c"call_fault");
            return;
        }
    };
    if status != 0 {
        fail(c"call", state);
        c_api::lua_settop(state, top);
        return;
    }
    let number = |i: c_int| c_api::lua_tonumber(state, top + i);
    let (n, sum, max) = (number(1), number(2), number(3));
    let (jitter_n, jitter_sq, jitter_max) = (number(4), number(5), number(6));
    let (up, down, back) = (number(7), number(8), number(9));
    let element = c_api::lua_touserdata(state, top + 10);
    let (x, y) = (number(11), number(12));
    if let Some(up) = count_of(up) {
        STATE.links_up.set(STATE.links_up.get().wrapping_add(up));
    }
    if let Some(down) = count_of(down) {
        STATE.links_down.set(STATE.links_down.get().wrapping_add(down));
    }
    if let Some(back) = count_of(back) {
        STATE.links_back.set(STATE.links_back.get().wrapping_add(back));
    }
    c_api::lua_settop(state, top);
    STATE.calls.bump();
    let moved = count_of(n);
    if moved.is_some() {
        let before = node_xy(element);
        if !commit(scene) {
            stop(c"commit");
            return;
        }
        measure(element, x, y, before);
    }
    if let Some(moved) = moved {
        STATE.moved.set(STATE.moved.get().wrapping_add(moved));
    }
    if sum.is_finite() && sum > 0.0 {
        STATE.sum.set(STATE.sum.get() + sum);
    }
    if max.is_finite() {
        STATE.last_max.set(max);
        if max > STATE.max.get() {
            STATE.max.set(max);
        }
        if max > MOVE_BIG {
            STATE.moves_big.bump();
        }
    }
    if let Some(jitter_n) = count_of(jitter_n).filter(|_| jitter_sq.is_finite()) {
        STATE.jitter_n.set(STATE.jitter_n.get().wrapping_add(jitter_n));
        STATE.jitter_sq.set(STATE.jitter_sq.get() + jitter_sq);
        if jitter_max.is_finite() && jitter_max > STATE.jitter_max.get() {
            STATE.jitter_max.set(jitter_max);
        }
    }
}

/// Forgets the kept state whose memory is gone, and turns the module off.
fn gone() {
    STATE.gone.bump();
    STATE.lua.set(Opaque::NULL);
    STATE.reference.set(NO_REF);
    stop(c"gone");
}

/// The UI helper may already own this picture's projection. Check before touching the Lua state. A UI move kept for the
/// player's camera (`X4MP_PIPE_HUD=3`) places the boxes again: its station calls here after it.
pub fn frame() {
    if cameras::waits() {
        return;
    }
    ui_thread::project_boxes(project);
}

/// One call on the UI thread: every box to this frame's projection (C: hbox_frame).
fn project() {
    let state = STATE.lua.get();
    if !STATE.armed.is_set() || STATE.off.is_set() || STATE.reference.get() == NO_REF || state.is_null() {
        return;
    }
    STATE.frames.bump();
    if !gate::on_frame_thread() {
        STATE.thread.bump();
        return;
    }
    if c_api::ui_held() == 0 {
        // players/ui_reload_hold.h: no reload of the UI now.
        STATE.unheld.bump();
        return;
    }
    if c_api::issued_tick() > STATE.seen_tick.get().wrapping_add(1) {
        STATE.stale.bump();
        return;
    }
    let mut head = [0u8; STATE_HEAD];
    if !Address::new(state.value()).read_into(&mut head) {
        gone();
        return;
    }
    if !pins() {
        stop(c"pins");
        return;
    }
    let top = c_api::lua_gettop(state);
    c_api::lua_rawgeti(state, REGISTRY, walk::REGISTRY_PRESENTATION); // Anark's: the state's presentation
    let presentation = c_api::lua_touserdata(state, -1);
    c_api::lua_settop(state, top);
    let Some((scene, lock)) = scene_of(presentation) else {
        STATE.no_scene.bump();
        return;
    };
    camera_blocks();
    match lock {
        Some(lock) => X4Lock::at(lock).with(|| call(state, scene)),
        None => call(state, scene),
    }
}

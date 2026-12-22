//! UI frames: the map and the fullscreen menus move in every drawn frame, between the steps too.
//! In a render-only or midstep frame the map's own Move runs to the frame's display time and the UI's VBI slot runs
//! once more, with the thread's RNG word on the render stream (restored after).
//! Turn on: native_gate_ui_frames (on in every session; needs native_gate_render_fps); 'observe' measures.
//! Limits: clicks and keys still arrive at the next step; stop 244 on a nested pass.
//! History: docs/native/history/ui_frames.md
pub(crate) mod c_api;
mod cameras_find;
mod frame_apply;
mod frames_count;
mod lua_export;
mod maps_apply;
mod mode_set;
mod pins_verify;
mod state;
mod status_write;
mod time_compute;
mod types;
mod ui_apply;

/// True when `uif_fn.menu_shown` has been resolved from pinned X4 code and reports a fullscreen menu
/// (such as the Map) is currently open.
pub(crate) fn fullscreen_menu_open() -> bool {
    state::STATE.functions.get().menu_shown.is_some_and(|menu_shown| menu_shown() != 0)
}

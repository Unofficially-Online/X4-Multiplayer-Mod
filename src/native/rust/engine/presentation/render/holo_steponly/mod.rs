//! Holo maps on step frames only: X4 prepares every holo map's render queues (the HUD's minimap and radar, a menu's
//! map) in every frame it draws, ~1.2 ms a step on the simulation side with no map open. In a frame drawn between
//! two steps (a render-only frame or the midstep) the world has not moved, so the holo map's picture is the one the
//! step frame prepared: this module skips that preparation there, and X4 shows the target the step frame drew
//! (VideoBase::RenderTarget_Render renders a target only when it holds queues). Client-local timing only: no world
//! state is read or written differently; every PC may skip a different number of frames.
//! Turned on by its arm row (mode 1: holo maps whose camera has no map controller, i.e. not the map menu's;
//! mode 2: every holo map). A floor draws each holo map at least every FLOOR_MS (pause, stalls).
//! New Rust module (perf lane 3, perf-frame-2); no C twin.
mod c_api;
mod entry_swap;
mod frame_skip;
mod lua_export;
mod state;
mod status_write;
mod types;
mod x4_needs;

pub(crate) use entry_swap::armed;
pub(crate) use frame_skip::{draw_scene, forget_scene};

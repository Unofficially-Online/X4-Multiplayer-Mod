//! Render RNG: X4's render step runs on its own random word, so drawing takes no simulation numbers.
//! X4 draws about 150 thread-RNG steps per drawn frame, as a function of what the camera sees, on the word the
//! simulation uses right after. The module wraps the render step (VBI slot 10) and swaps in a private word; every
//! display-only module enters and leaves around X4's render here. Turn on: native_gate_render_rng_split = true (on
//! in every session); 'observe' counts without the swap. History: docs/native/history/render_rng.md
mod c_api;
pub(crate) mod early;
mod entry_install;
mod entry_verify;
mod lua_export;
mod picture_watch;
mod pins_verify;
mod renders_set;
mod session_arm;
mod state;
pub(crate) use c_api::picture_is_ours;
pub(crate) use picture_watch::{picture_watch, picture_watched};
pub(crate) use state::on_slot_thread;
pub(crate) use steps_count::distance;
mod status_write;
mod steps_count;
mod types;

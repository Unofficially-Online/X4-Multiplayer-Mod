//! Display clock: effects and glows animate in every drawn frame, not once a step.
//! In lockstep the game time moves once a step, so what X4 animates from it stood still in 40-50% of frames. For
//! one call of an audited draw (effects, glows) the drawing thread's game time is the frame's display time, then
//! back; the main thread's draw gets the same time and a matching render delta. Display only. Turn on:
//! native_gate_display_clock (on in every session). History: docs/native/history/display_clock.md
mod c_api;
mod calls_set;
mod draws_filter;
mod hooks_install;
mod lua_export;
mod mains_set;
mod state;
mod status_write;
mod times_compute;
mod types;

pub use times_compute::frame_time;

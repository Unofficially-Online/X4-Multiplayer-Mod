//! Pilot stock view: four simulation reads of the local camera's mode answer from the pilot's replayed view.
//! The camera decides FOV-scaled rotation, the engines' cockpit factor, the ship's own shape queries and manual
//! gun control. Each record carries its slot's view; every client answers these reads from it. Three sites start
//! with a five-byte jump to a trampoline on a page near the image; two calls are re-pointed. A trampoline calls its
//! stub with X4's register and stack state and jumps back to X4's own continuation. Turn on: with stock piloting
//! (native_gate_pilot_stock = true, default); a changed site stops the session. Limits: presentation readers
//! (cockpit effects, HUD, UI) keep the local camera. Kept C: the five sites' table and the whole state (the
//! neighbours and the tests read and write it by name). C twin: players/input/pilot_stock_view.h.
//! History: docs/native/history/pilot_stock_view.md

pub mod c_api;

mod sample_replay;
mod sites_install;
mod status_write;
mod trampoline_bytes;
mod types;
mod view_answer;

pub(crate) use sample_replay::soft_target;

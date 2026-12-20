//! Cutscene keep: faster save loads, client-local. X4's CutsceneManager destructor empties a static map of cutscene
//! video lengths, so every save load (the first of a process, a resync in place, a hot join) opens every video
//! again (~1.4 s of the load thread). One 8-byte compare-and-swap puts a jmp over the emptying; the lengths then
//! stay for the life of the process. Same videos, same lengths, so the same world: only the load's time changes.
//! Turn on: native_gate_cutscene_keep = true. Every RVA is checked via `x4::image::mapped` before any read or write.

pub mod c_api;
pub mod keep_install;
pub mod keep_restore;
pub mod pins_check;
pub mod state;
pub mod status_write;
pub mod types;
pub mod word_swap;

#[cfg(test)]
mod tests;

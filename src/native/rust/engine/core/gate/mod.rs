//! The gate: verifies X4, installs the frame call and its own sites, holds the frame for the lockstep step,
//! and answers the probe's Lua methods (src/native/engine/core/gate.c). Ported part by part (the card's
//! plan): the include skeleton, the method list and the state stay C (core/gate/state.h, one C variable
//! each); a part in Rust keeps its C under `#ifndef X4MP_RUST_GATE` in its file. In Rust now: the pins
//! (hash_ok, the kept passes), gate.sha256's digest, the verification of X4 and the gate's own sites (the
//! frame call's word, the fixed dt, the boot's phases, the UI thread's adoption; the pathing release's
//! 16-byte swap stays C), its small answers for other modules (part 4), the reads of X4 memory (part 5) and
//! the original-byte view (part 6), and the relay
//! link's end with the sites the gate owns (part 8: one ordered term table) and its small Lua methods (part
//! 9: check stride and turns, fast reads, stop, play mode, unowned, observer status, view slots) and
//! gate.actor (part 10: one sampled ship's row) and the start (part 11: the thunk page, start_gate, the
//! pathing pass's install, gate.start), the boot (part 12), gate.poll (part 13) and FrameTick once with
//! gate_step (part 14), the pathing pass's release with the step's pre-pass and post-join work (part 15),
//! the stop (part 16: finish), the frame hook (part 17: the checks as ordered tables, the boot, the completed
//! step, the report and its wait), Lua registration and process exit (part 19). The DLL entry points
//! and static callback addresses stay in C. See docs/NATIVE-RUST.md for the interface.
mod actors_sample;
mod answers_get;
mod boots_install;
pub mod c_api;
mod checks_split;
mod checks_tick;
mod closes_find;
mod counters_poll;
mod digest_compute;
mod frames_tick;
mod gates_start;
mod links_close;
mod luaopen;
mod memory_read;
mod methods_answer;
mod originals_restore;
mod paths_release;
mod pins_check;
mod pins_turn;
mod prefixes_verify;
mod rates_compute;
mod sections_read;
mod session_reuse;
mod sites_swap;
mod state;
mod steps_run;
mod stops_finish;
#[cfg(test)]
mod stops_finish_tests;
mod terms_check;
mod thunks_make;
mod types;
mod verify_check;
mod words_encode;

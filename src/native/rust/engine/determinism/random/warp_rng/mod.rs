//! Warp RNG: a warp's push-out direction draws from a word keyed by tick, the listener's portable key and its
//! ordinal, so a ship enters a taken place at the same spot on every client. WarpEvent's Dispatch slot runs
//! X4's dispatch on the keyed word ('split', the default) and puts the caller's back after, also when it
//! unwinds; 'observe' only counts and rows. The constructor's prologue jumps through thunk slot 2976 to our
//! entry, which notes each event's poster (and, for the step trace's ships, the gate poster's frame). On in
//! every session: native_gate_warp_rng. The Linux gate keeps the C module. C: determinism/random/warp_rng.h
//! and warp_rng/*.h; card: RESHAPE/inventory/port/cards/determinism-random-warp_rng.md.
mod arm_install;
pub mod c_api;
mod dispatch_run;
mod frame_note;
mod lua_export;
mod ordinal_count;
mod passage_note;
#[cfg(test)]
mod passage_note_tests;
mod poster_note;
mod rows_write;
mod state;
mod types;
mod watch_note;

pub(crate) use types::CTOR;

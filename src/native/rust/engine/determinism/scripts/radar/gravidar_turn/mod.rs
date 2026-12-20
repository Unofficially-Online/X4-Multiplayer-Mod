//! Gravidar turn (candidate, excluded): the radar scans a 20th or 40th of the sectors without a player a
//! pass instead of X4's tenth: the shift of X4's division in Gravidar::Run (one byte) is rewritten before
//! each pass; the round robin's cursor model follows. Turn on: native_gate_gravidar_turn = 20 | 40, every
//! client alike (excluded: with gravidar_scanned it split a battle); native_gate_gravidar_turn_test = N.
//! C: determinism/scripts/radar/gravidar_turn.h; card determinism-scripts-radar-gravidar_turn.md.
//! History: docs/native/history/gravidar_turn.md
mod c_api;
mod lua_export;
mod shift_set;
mod state;
mod types;

pub(crate) use shift_set::{active_divisor, step_for};
#[cfg(test)]
pub(crate) use shift_set::divisor_of;

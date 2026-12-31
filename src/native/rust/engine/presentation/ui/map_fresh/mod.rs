//! Map fresh: the sectors and highways every player's map shows are refreshed on every client at one tick.
//! map_specs refuses a map's own refreshes because the simulation reads them; each client sends the places its map
//! asked for, and every client runs X4's refresh for all players' places at the same tick.
//! Turn on: native_gate_map_fresh (on in every session; needs native_gate_map_specs and protocol 3 input).
//! Diagnostic: native_gate_map_fresh_rows = N (off; runs on every client alike).
//! History: docs/native/history/map_fresh.md
mod c_api;
mod gaps_count;
mod lua_export;
mod places_apply;
mod state;
mod status_write;
mod types;
mod wants_write;

pub(crate) use places_apply::{list_anew, publish, publish_below, write_anew};

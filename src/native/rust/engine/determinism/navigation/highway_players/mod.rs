//! Highway players: every player in a superhighway is that highway's player, as X4 makes its one player. Fifteen
//! of X4's "who is the player" calls (tube, scene, traffic, flight model) go to a rule: X4's player when that ship
//! is in the highway, else the first player 2..N ship it took. Stop reason 237 when a site changed under us.
//! Kept C: c_kept.h (the rules' table, trampolines on a near page, pins, install, uninstall, check, arming),
//! c_shared.h (why, page, patched bytes). A sixteenth call is in Rust alone: `tunnel_rider`.
//! History: docs/native/history/highway_players.md
pub mod c_api;
mod lua_export;
mod records_find;
mod records_set;
mod rules_resolve;
mod ships_read;
mod state;
mod status_write;
mod take_set;
pub(crate) mod tunnel_fills;
pub(crate) mod tunnel_rider;
mod types;

pub(crate) use ships_read::find_highway;
pub use state::STATE;

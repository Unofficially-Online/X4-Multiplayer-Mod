//! Highway players: every player in a superhighway is that highway's player, as X4 makes its one player. Fifteen
//! of X4's "who is the player" calls (tube, scene, traffic, flight model) go to a rule: X4's player when that ship
//! is in the highway, else the first player 2..N ship it took. Stop reason 237 when a site changed under us.
//! Kept C: c_kept.h (the rules' table, trampolines on a near page, pins, install, uninstall, check, arming),
//! c_shared.h (why, page, patched bytes). History: docs/native/history/highway_players.md
pub mod c_api;
mod lua_export;
mod records_find;
mod records_set;
mod rules_resolve;
mod ships_read;
mod state;
mod status_write;
mod take_set;
mod types;

pub use state::STATE;

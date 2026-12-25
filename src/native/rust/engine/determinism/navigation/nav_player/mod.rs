//! Player navigation upkeep: the player's own ship joins the nav cadence while the Agent flies it.
//! X4's player controller does its ship's upkeep by a direct call the nav wrapper never sees; the controller's slot
//! 33 entry points at a wrapper that, when X4's own test picks the Agent branch (autopilot or parked controls),
//! brackets the upkeep as nav does. The hook, its pins and the entry check stay C (c_kept.h, c_kept_pins.h).
//! On in every session: native_gate_nav_player; needs native_gate_nav_cadence. History: docs/native/history/nav_player.md
mod branch_resolve;
mod c_api;
mod entry_verify;
mod lua_export;
mod player_arm;
mod player_restore;
mod rows_write;
mod state;
mod status_write;
mod types;
mod upkeep_apply;

pub(crate) use branch_resolve::is_by_hand;
pub use state::STATE;
pub(crate) use upkeep_apply::last_upkeep;

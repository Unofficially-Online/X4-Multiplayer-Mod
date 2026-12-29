//! Pilot present: client k shows slot k's ship as "the player": camera, HUD, UI and sound, on its screen.
//! Around each presentation entry of X4, X4's player takes slot k's identity for one scope, and every byte is
//! back before simulation code runs. Written part by part: the parts not yet here stay C in both builds
//! (players/slots/pilot_present_kept.h, pilot_present_kept_lua.h), calling these fields by their C names.
//! Turn on: native_gate_pilot_present = true (session default); stop reasons 162, 221, 223.
//! History: docs/native/history/pilot_present.md
mod anchor_apply;
mod anchor_restore;
pub(crate) mod c_api;
mod fault_filter;
mod fault_restore;
pub(crate) mod orders_moved;
mod plan_find;
mod plan_restore;
mod plan_set;
mod rng_latch;
mod rng_restore;
mod state;
mod status_write;

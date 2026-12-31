//! Pilot travel: a player 2..N's travel drive tells its player as X4's own does, the same on every client. X4's
//! travel start, stop and disrupt calls run X4's routine inside slot k's scope when the ship is slot k's; the
//! routines' posts on the player are forwarded to slot k; under a menu slot k's ship cruises at its own throttle.
//! The site bytes, the trampolines, the page, the vtable swaps, arming, the check and the restore stay kept C.
//! Turn on: native_gate_pilot_travel = true (session default); stop reason 238.
//! History: docs/native/history/pilot_travel.md
mod c_api;
mod cruise_resolve;
mod lua_export;
mod post_apply;
mod rows_log;
mod rule_apply;
mod scope_apply;
mod slot_find;
mod state;
mod status_write;
mod types;

pub(crate) use post_apply::is_due;

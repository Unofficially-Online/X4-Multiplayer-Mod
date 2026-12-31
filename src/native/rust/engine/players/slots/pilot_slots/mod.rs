//! Pilot slots: players 2..N fly their ships through X4's own player code, the same on every client. X4 has
//! one player; each slot k gets its own player object P_k and PlayerController C_k, and X4's player control
//! path runs for it inside a slot scope. Turn on: native_gate_pilot_stock_slots = 'all' (session default;
//! needs native_gate_pilot_stock). Ported in parts: here the join ranges, the status row, the Lua methods,
//! the pins with X4's functions, the ship's pilot post inside a scope, P_k's construction and seat pointers,
//! the seated slots' updates where X4 runs its own player's, the upkeep of a hand-flown ship X4 does not move on
//! this PC (far_upkeep.rs), the HUD's flight control events, a slot's
//! controller's end at a docking, the scope's store, its failure names, its enter and leave, the seat, the
//! seats' end with the caller table, the checks, the pass, the replay and arming, X4's calls through C_k's
//! vtable copy with the authority test, the near page, the call sites and the take-1 seat pass; X4's
//! player controller's numbers, the slot's record, the whole state (about 20 modules, the naked thunks and
//! the tests read it by name) and the other parts stay C in both builds (pilot_slots/types.h, c_shared.h,
//! vtable_copy.h, the *_state.h parts). C twin:
//! players/slots/pilot_slots.h.
//! History: docs/native/history/pilot_slots.md

pub mod c_api;

mod cockpit_active;
mod construct;
mod controller_end;
mod far_upkeep;
mod hooks;
mod hud_events;
mod join_ranges;
mod lifecycle;
mod lua_export;
mod pilot_post;
mod scope;
mod scope_store;
mod seat;
mod seat_settle;
mod status_write;
mod types;
mod update;
mod wrapped_calls;
mod x4_needs;

pub(crate) use lifecycle::{at_controls, set_aside, slot_player};
pub(crate) use scope::{canonical_answers, enter as scope_enter, leave as scope_leave};
pub(crate) use scope_store::{Stored, Throttle, pilot_words, put_throttle, sim_regions, throttle_now};

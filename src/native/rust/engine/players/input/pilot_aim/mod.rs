//! Pilot aim: every player's guns aim where that player points, with X4's aim assist, alike on every client. A
//! leased gun's MindlessShootController never aims; its vtable entries (manual aim?, aim, target, turn target,
//! locked?) answer from the slot's recorded aim point by X4's own player rules (cone, lock, lead), and every aim
//! folds into the fire receipt. The aim dots and the lead marker show for this client's own guns.
//! Turn on: native_gate_pilot_aim, native_gate_pilot_aim_assist (defaults; need pilot_fire 'record').
//! History: docs/native/history/pilot_aim.md
mod aim_apply;
mod aim_read;
mod answers_resolve;
mod assist_resolve;
mod c_api;
mod cone_compute;
mod config_read;
mod dots_resolve;
mod entries_install;
mod lock_resolve;
mod lua_export;
mod receipt_encode;
mod record_read;
mod session_arm;
mod session_restore;
pub(crate) mod ship_place_resolve;
mod state;
mod status_write;
mod track_compute;
mod types;

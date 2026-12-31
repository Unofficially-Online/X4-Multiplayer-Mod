//! UI faction: a player's faction settings and rules from its own menus, replayed on every PC in step.
//! A claimed UI entry becomes a slot record, run at the same tick everywhere in the slot's faction scope, with rule
//! IDs mapped from tokens; also the faction view of client k's own menus.
//! Turn on: native_gate_ui_replay lists 'faction' (on by default; needs native_gate_ui_guard). Stop 164.
//! Limits: the Lua half (X4LAN_UI_FACTION in tools/dev/native_gate_ui_replay_core.lua) checks the subjects.
//! History: docs/native/history/ui_faction.md
mod c_api;
mod claims;
mod claims_encode;
mod entity_read;
mod faction_arm;
mod fleets_find;
mod lua_export;
mod parts_write;
mod passes_verify;
mod pins_verify;
mod reads_resolve;
mod receipt_write;
mod records_apply;
mod records_decode;
mod rules_count;
mod rules_find;
mod state;
mod status_write;
mod tokens_resolve;
mod types;
mod view_set;
mod x4_needs;

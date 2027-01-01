//! Mission owners: each player's missions, notices and active mission run as that player on every PC. A table of
//! claims (filled by replayed calls only) says which slot owns an MD cue; every MD frame of an owned cue enters that
//! slot's scope (X4's player = the slot's player, g_PlayerFaction its faction). Notices, place events and AI
//! frames of a player's own entities get an owner by rules of their own; each slot keeps its own active mission.
//! Hooks on X4's root-instance constructor and three MD scheduler calls make frames X4 runs outside the rule pass
//! through it. Turn on: native_gate_missions_per_player. History: docs/native/history/mission_owners.md
mod active_apply;
mod active_set;
mod actor_apply;
mod ai_frames_before;
mod ai_frames_resolve;
mod c_api;
mod caller_find;
mod calls_apply;
mod claims_set;
mod commands;
mod course_apply;
mod faction_apply;
mod frames_resolve;
mod hold_apply;
mod hooks_install;
mod hooks_restore;
mod leak_latch;
mod lua_export;
mod mod_events_resolve;
mod mod_held_resolve;
pub(crate) mod name;
mod notice_rows_write;
mod notices_resolve;
mod offers_set;
mod order_apply;
mod owners_arm;
mod owners_find;
mod pay_apply;
mod place_latch;
mod place_resolve;
mod roots_latch;
mod scripts_find;
mod shown_latch;
mod slot1_active_apply;
mod state;
mod status_write;
mod story_latch;
mod switch_apply;
mod switch_rows_write;
mod table_decode;
mod table_encode;
mod ties_apply;
mod trees_latch;
mod types;

pub(crate) use active_apply::{active_guidance_record, display_guidance_record, missions_look, shown_entry};
pub(crate) use caller_find::{Caller, caller_of_person, caller_of_script};
pub(crate) use calls_apply::{as_player, open_scope};
pub(crate) use frames_resolve::{acting_slot, show_slot};
pub(crate) use notices_resolve::{current_event_money, event_place};

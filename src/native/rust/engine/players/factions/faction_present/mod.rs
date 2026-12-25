//! Faction present: in factions mode a player's own faction is "the player faction" in its own menus and HUD.
//! Client k's presentation scope swaps the two factions' names and places in X4's faction tree (every byte back at
//! its exit); three X4 entries through pilot_slots' near page share knowledge, unlock own property's info and cast a
//! player faction's people; a player's own ships discover their spaces for its faction; company vision gives each
//! company its own radar sources, finds and live view. SIMULATION-AFFECTING parts:
//! the build scope (fpres_sim_enter), the discoveries (SetKnown) and the cast. History: docs/native/history/faction_present.md
pub(crate) use c_api::slot_faction;
pub(crate) use scope_apply::needs_scope;

mod answers_resolve;
mod c_api;
mod discover_apply;
mod entries_install;
mod lua_export;
mod presence_arm;
mod scope_apply;
mod state;
mod status_write;
mod tree_read;
mod tree_write;
mod types;
mod vision_apply;
mod vision_install;

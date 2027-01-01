//! Faction present: in factions mode a player's own faction is "the player faction" in its own menus and HUD.
//! Client k's presentation scope swaps the two factions' names and places in X4's faction tree (every byte back at
//! its exit); three X4 entries through pilot_slots' near page share knowledge, unlock own property's info and cast a
//! player faction's people; a player's own ships discover their spaces for its faction; company vision gives each
//! company its own radar sources, finds and live view. SIMULATION-AFFECTING parts:
//! the build scope (fpres_sim_enter), the discoveries (SetKnown) and the cast. History: docs/native/history/faction_present.md
pub(crate) use answers_resolve::is_a_players;
pub(crate) use c_api::{owner_of, slot_faction};
pub(crate) use scope_apply::{companies, needs_scope, sim_enter, sim_leave};
pub(crate) use types::COMPANIES;
pub(crate) use vision_apply::{look_anew, look_anew_at, out_of_sight};

use crate::determinism::navigation::nav_local_hold;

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
mod vision_even;
mod vision_install;

/// X4's player faction of this moment: player 1's, or the company whose view is open or whose building is worked on.
pub(crate) fn player_faction() -> x4::Address {
    let cell = c_api::cell();
    if cell.is_null() { cell } else { cell.load_plain::<x4::Address>() }
}

/// The company of player 1, X4's player faction outside of every view and scope.
pub(crate) fn first_company() -> x4::Address {
    x4::Address::new(answers_resolve::true_player().value())
}

/// This PC's player looks (menus, the map, the picture), and it is no step's work.
pub(crate) fn is_view_open() -> bool {
    state::STATE.view_slot.get() != 0 && !step_works()
}

/// The gate applies what a player did, on every PC in the same step.
pub(crate) fn is_applying() -> bool {
    c_api::replaying() != 0
}

/// What runs on the frame thread now is the same on every PC, though a page can be open: such an apply, or the gate's own
/// frame but for a menu's word that is handed on in it.
pub(crate) fn step_works() -> bool {
    is_applying() || c_api::probe_frame() != 0 && !nav_local_hold::dispatches()
}

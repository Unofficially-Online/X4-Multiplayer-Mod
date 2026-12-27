//! HUD weapons: every player's HUD weapon panel shows its active groups' weapons as selected, as X4 does. The
//! panel asks each weapon's shoot controller whether it is active; in a session the guns carry the gate's own
//! controller, so every weapon showed grey. The panel's eight calls of the two tests come here: a no becomes X4's
//! own active-group rule. The panel's question about the reload writes nothing into the gun. The page and the nine
//! sites stay C (c_kept_call.h, c_kept.h).
//! History: docs/native/history/hud_weapons.md.
mod answer_resolve;
mod c_api;
mod group_find;
mod hook_arm;
mod lua_export;
mod pins_verify;
mod ship_find;
mod sites_verify;
mod state;
mod status_write;
mod types;

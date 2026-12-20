//! UI trade (presentation/ui/menus/ui_trade.h): the trade menus' world changes become events of the player's
//! slot, run everywhere at one tick, each charging that player's own faction account. Seventeen FFI exports are
//! hooked at their entries (a trampoline and a wrapper jump per export on the UI replay's near page); a call of
//! this client's UI becomes an event, and at the apply X4's own function runs in the slot's faction scope
//! (g_PlayerFaction set to the owner of the slot's ship). The trade family of the UI replay.
mod account_write;
pub mod c_api;
mod calls_filter;
mod events_apply;
mod events_decode;
mod events_encode;
mod factions_read;
mod hooks_install;
mod hooks_restore;
mod hooks_verify;
mod lua_export;
mod pins_verify;
mod scope_write;
mod stage_set;
mod state;
mod status_write;
mod types;

pub(crate) use scope_write::safe_balance;

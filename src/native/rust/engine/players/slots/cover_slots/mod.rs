//! Cover slots: every player's cover (disguise) and ship stance, as X4 does it for its own player. The two keys
//! ride the stock record and run X4's two handler cases for the slot's player on every client at the same tick
//! (the notice only on that slot's own client); the docked menu's four readers answer for slot k on client k.
//! The pins, the page, the entry jumps, arming, the tick check and the restore stay a kept C part.
//! Turn on: native_gate_cover_slots = true (session default); stop reason 246 when an entry is lost.
//! History: docs/native/history/cover_slots.md
mod answers_resolve;
mod c_api;
mod cover_read;
mod keys_apply;
mod lua_export;
mod readers_resolve;
mod state;
mod status_write;
mod types;
mod walk_apply;

pub(crate) use readers_resolve::is_own_phase;

//! Scan long: the long-range scan works for every player, the same on every client. X4 charges it in player
//! 1's per-frame update from fire states a session never hands it; each slot's replay of the tick charges and
//! sends it from the recorded secondary trigger by X4's own rule, and each client's screen shows its own
//! player's charge at the drawn frame's time. What a scan finds is its player's (finds.rs). Turn on:
//! native_gate_scan_long (on in every session). Limits: a joiner starts a charging slot uncharged.
//! History: docs/native/history/scan_long.md.
mod c_api;
mod charge_compute;
mod charge_sound;
mod charges_apply;
pub(crate) mod finds;
mod lua_export;
mod mode_read;
mod module_arm;
mod pins_verify;
mod rings_count;
mod screens_restore;
mod screens_set;
mod state;
mod status_write;
mod types;

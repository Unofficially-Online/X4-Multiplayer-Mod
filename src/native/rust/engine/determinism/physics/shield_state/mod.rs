//! Shield state: a ship's stored shield as census text, read without X4's lazy recharge getter, which writes.
//! X4 rewrites a shield to full the first time anybody reads it after its recharge ends, so the census hashes
//! what a read at the capture time would leave (canonical: full = maximum, time 0); the actor reads call X4's
//! getter first at a shared boundary. On in every session: native_gate_world_hash_shields = 'canonical',
//! native_gate_shield_refresh = true. History: docs/native/history/shield_state.md
pub mod c_api;
mod full_compute;
mod lua_export;
mod pins_verify;
mod refresh_apply;
mod shield_read;
mod state;
mod text_write;

pub(crate) use shield_read::value_at;

//! Shape: a fixture body's shape refresh draws from a keyed word, and its first refresh is aligned. X4's
//! per-body shape update draws its next randomized deadline from the thread's random word; the entry jumps to
//! our hook (thunk slot 384), which runs X4's update on a seed of (tick, actor, record, call) and puts the
//! word back. A holder seen for the first time is made due now, so the first refresh is the same on every
//! client. On in every session: native_gate_shape_rng, native_gate_shape_initial_refresh. Limits: fixture
//! ships and the two docks of the docking fixture. Stop 46. History: docs/native/history/shape.md
mod alignment_ask;
mod c_api;
mod dock_bind;
mod entry_patch;
mod lifetimes_observe;
mod lua_export;
mod roles_resolve;
mod state;
mod types;
mod update_key;

pub(crate) use alignment_ask::{aligned, aligns, on_a_lift, table_is_new};
pub(crate) use update_key::keyed_objects;

//! Wait for pending physics bodies on the frame thread so both halves run in the same tick on every PC.
//! Other callers still try just once. The slots page tells the hook which call reached the pass.
//! Enabled by native_gate_zone_pending. See docs/native/history/zone_pending.md.
mod c_api;
mod event_guard;
mod lock_take;
mod lua_export;
mod sites_install;
mod sites_restore;
mod state;
mod status_write;
mod stub_write;
mod x4_needs;

pub(crate) use event_guard::flush_is_ours;
pub(crate) use lock_take::{lost, session_begins};

//! Join mass traffic and region passes at the frame boundary. A held pass gives its ready byte back
//! before the next join or on world teardown. See docs/native/history/mass_traffic.md.
mod c_api;
mod hooks_apply;
mod join_apply;
mod lua_export;
mod passes_hold;
mod passes_wait;
mod sites_install;
mod sites_patch;
mod stalls_sample;
mod status_write;
mod types;
mod x4_needs;

pub(crate) use join_apply::solo_async_active;

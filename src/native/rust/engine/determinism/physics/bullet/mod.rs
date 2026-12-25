//! Track bullets created during a registered fixture gun's Move and key their own Move calls.
//! Join holds, cadence sampling and render notes use the same wrapper. See docs/native/history/bullet.md.
pub(crate) mod c_api;
mod events_write;
mod identities_find;
mod lua_export;
mod move_apply;
mod types;
mod x4_needs;

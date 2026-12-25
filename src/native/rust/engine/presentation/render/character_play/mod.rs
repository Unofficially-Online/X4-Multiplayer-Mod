//! Key each character play by its caller and ordinal, synchronise missing assets and keep
//! presentation draws off the simulation word. The C unit still owns the shared counters and TLS.
mod activation_track;
mod assets_keep;
mod assets_load;
mod c_api;
mod draws_split;
mod hooks_arm;
mod idle_install;
mod instance_find;
mod lua_export;
mod play_execute;
mod plays_count;
mod state;
mod status_write;
mod types;
mod x4_needs;

/// X4's lookup of a body (slot 15 of the character manager) is ours: every question for one passes `cplay_lookup`.
pub(crate) fn lookup_ours() -> bool {
    hooks_arm::lookup_ours()
}

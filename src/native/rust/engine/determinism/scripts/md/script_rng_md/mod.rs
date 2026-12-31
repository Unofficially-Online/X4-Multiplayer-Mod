//! Script RNG MD checks: the three direct calls of X4's cue condition check (timed checks in MDScheduler_Update, a
//! cue entering its waiting state, a raised cue event's listeners) go through a thunk to our check, whose return
//! address names the call; the check runs X4's inside a script RNG cue scope of that source.
//! C: determinism/scripts/md/script_rng_md.h; card RESHAPE/inventory/port/cards/determinism-scripts-md-script_rng_md.md.
mod c_api;
mod checks_apply;
mod checks_arm;
mod lua_export;
mod pins_verify;
mod sites_count;
mod sites_find;
mod sites_install;
mod sites_restore;
mod sites_verify;
mod state;
mod status_write;
mod types;

pub(crate) use c_api::check;

/// The checks of the conditions pass through here.
pub(crate) fn armed() -> bool {
    state::STATE.armed.get() != 0
}

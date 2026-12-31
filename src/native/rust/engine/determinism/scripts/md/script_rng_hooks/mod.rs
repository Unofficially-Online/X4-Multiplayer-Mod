//! Script RNG hooks: where the script RNG's scopes open on the two X4 vtable entries swapped here (the MD cue and
//! the AI call stack's script event handlers), the join mute of one event keyword, and the script RNG's arming,
//! restore and status row.
//! C: determinism/scripts/md/script_rng_hooks.h; card RESHAPE/inventory/port/cards/determinism-scripts-md-script_rng_hooks.md.
mod c_api;
mod events_hook;
mod events_run;
mod hooks_arm;
mod hooks_restore;
mod mute_check;
mod pins_verify;
mod slots_swap;
mod state;
mod status_write;
mod types;

pub(crate) use events_hook::{hand_to_cue, hand_to_stack};

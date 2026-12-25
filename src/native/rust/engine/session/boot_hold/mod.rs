//! Boot hold: X4's first AI update after the load runs in the first gated step, not during the boot. That update
//! runs while X4's radar and pathing threads still work ungated, so its order differed per PC. The hold skips
//! that one call during the boot; the first gated step's update then runs everything it held.
//! Turn on: native_gate_boot_hold = true, on in every session.
//! The patch of X4's call: one compare-and-swap of the call's aligned word aims it at the gate's thunk slot.
//! History: docs/native/history/boot_hold.md
mod boot_admit;
mod c_api;
mod call_install;
mod call_restore;
mod hold_apply;
mod lua_export;
mod pins_verify;
mod state;
mod status_write;
mod types;
mod wakes_count;

pub(crate) use hold_apply::{installed, run_scripts};

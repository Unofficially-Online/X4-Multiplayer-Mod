//! The stop: the two vtable entries back. Open scopes still restore their own words; the ExecState_Run entry is
//! restored with the interrupt hooks (npc_exec_restore).
use super::c_api;
use super::slots_swap::slots_unswap;

/// Every cue hears a load again; once armed: the script RNG inactive, then both entries back; `restored` says
/// whether both came back (C's script_rng_restore).
pub fn restore() {
    c_api::load_heard();
    if c_api::script_rng_armed() == 0 {
        return;
    }
    c_api::script_rng_activate(0);
    c_api::set_script_rng_restored(i32::from(slots_unswap()));
}

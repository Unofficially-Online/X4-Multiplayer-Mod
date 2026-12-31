//! What the C unit sees of Script RNG MD checks while C code still reads it (tools/dev/rust_shell.py): the state
//! for the gate, the boot hold and the tests; the check X4 enters through thunk slot MD_TIMED_THUNK (its return
//! address names the call); arming, the tick check, restore, status. The patch's 16-byte blocks, their prepare and
//! their compare-and-swap stay C (c_kept_blocks.h, c_kept.h: `unsigned __int128`, which the interface does not pass).
use x4::Address;
use x4::c::{Opaque, Volatile, c_char, c_int, c_uint};
use x4::data::cue;

use super::checks_apply::check_apply;
use super::state::STATE;
use super::types::{EventFn, MASK_MD, SITES, SOURCE_RAISE, SOURCE_TIMED, SOURCE_WAIT, THUNK_SLOT};
use super::{
    checks_arm, lua_export, pins_verify, sites_count, sites_find, sites_restore, sites_verify, status_write,
};

/// C's MD_TIMED_SITES by its C name (an array length).
const MD_TIMED_SITES: usize = SITES;

/// The script RNG's scope around X4's handler (C's script_rng_event_run, script_rng_hooks.h) for `source`.
pub fn event_run(source: u32, original: EventFn, rng: Address, cue: Opaque) {
    event_run_c(source, Some(original), rng, cue);
}

/// Whether another module's rule keeps the raised event from this listener (C's md_timed_silent, c_kept_blocks.h).
pub fn silent(cue: Opaque) -> bool {
    silent_c(cue) != 0
}

/// Whether another module's rule put this due check back for the next step (C's md_timed_held, c_kept_blocks.h).
pub fn held(cue: Opaque) -> bool {
    held_c(cue) != 0
}

/// The kept C part's prepare of call `i`'s original and patched blocks (C's md_timed_prepare).
pub fn prepare(i: usize) -> bool {
    prepare_c(i as c_uint) != 0
}

/// Call `i`'s block from original to patched by the kept C part's 16-byte compare-and-swap.
pub fn swap_in(i: usize) -> bool {
    swap_in_c(i as c_uint) != 0
}

/// Call `i`'s block from patched back to original by the kept C part's 16-byte compare-and-swap.
pub fn swap_out(i: usize) -> bool {
    swap_out_c(i as c_uint) != 0
}

/// Whether call `i`'s 16-byte block equals the kept C part's patched block.
pub fn holds_patched(i: usize) -> bool {
    holds_patched_c(i as c_uint) != 0
}

/// C's stats.active.
pub fn stats_active() -> bool {
    stats_active_c() != 0
}

/// C's boot_mode (a boot run).
pub fn boot_mode() -> bool {
    boot_mode_c() != 0
}

/// C's boot_phase.
pub fn boot_phase() -> c_int {
    boot_phase_c()
}

/// C's stats.issued (steps issued so far).
pub fn stats_issued() -> u64 {
    stats_issued_c()
}

/// C's ui_thread (X4's UI thread id).
pub fn ui_thread() -> u32 {
    ui_thread_c()
}

/// C's script_rng_armed.
pub fn script_rng_armed() -> bool {
    script_rng_armed_c() != 0
}

/// C's script_rng_mask.
pub fn script_rng_mask() -> u32 {
    script_rng_mask_c()
}

/// Whether the gate's thunk page exists (C's `thunk != NULL`).
pub fn thunk_present() -> bool {
    thunk_present_c() != 0
}

/// Whether thunk slot MD_TIMED_THUNK is written (C's thunk_slot_ready).
pub fn thunk_slot_ready() -> bool {
    thunk_slot_ready_c() != 0
}

/// X4's call through thunk slot MD_TIMED_THUNK (C's script_rng_md_check): X4's check, the thread's RNG word.
fn check_enter(cue: Opaque, back: Address) {
    check_apply(back.value(), conditions(), interrupt_rng_c(), cue);
}

/// X4's check of a cue's conditions.
fn conditions() -> EventFn {
    cue::function::CHECK_CONDITIONS.entry().as_c_fn::<EventFn>().expect("cue condition check")
}

/// Check the conditions of the mission script `cue` now, as X4's scheduler does.
pub(crate) fn check(cue: Address) {
    event_run(super::types::SOURCE_TIMED, conditions(), interrupt_rng_c(), Opaque::of_value(cue.value()));
}

x4::c_api! {
    module "determinism/scripts/md/script_rng_md" prefix x4mdt;
    state {
        md_timed_armed: c_int = STATE.armed;
        md_timed_restored: c_int = STATE.restored;
        md_timed_installed: [c_int; MD_TIMED_SITES] = STATE.installed;
        md_timed_calls: [Volatile<i64>; MD_TIMED_SITES] = STATE.calls;
        md_timed_foreign: Volatile<i64> = STATE.foreign;
        md_timed_failures: Volatile<i64> = STATE.failures;
    }
    functions {
        fn md_timed_site_of(back: usize) -> c_uint = sites_find::site_find(back) as c_uint;
        fn md_timed_run(back: usize, original: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque) -> usize>, rng: *mut u64, cue: Opaque) =
            check_apply(back, original.expect("md_timed_run original"), Address::new(rng as usize), cue);
        #[return_address] fn script_rng_md_check(cue: Opaque, ret: Address) = check_enter(cue, ret);
        fn md_timed_pinned() -> c_int = c_int::from(pins_verify::pins_verify());
        fn md_timed_owned() -> c_int = c_int::from(sites_verify::sites_verify());
        fn md_timed_sites_installed() -> c_uint = sites_count::sites_count();
        fn md_timed_arm() -> c_int = c_int::from(checks_arm::arm());
        fn md_timed_restore() = sites_restore::restore();
        fn md_timed_status(out: *mut c_char, capacity: usize) -> c_int =
            x4::c::row(out, capacity, status_write::status_write);
    }
    lua {
        lua_md_timed_rng = lua_export::md_timed_rng;
        lua_md_timed_rng_status = lua_export::md_timed_rng_status;
    }
    imports {
        fn event_run_c(source: c_uint, original: Option<extern "C" fn(Opaque, Opaque, Opaque, Opaque) -> usize>, rng: Address, cue: Opaque) =
            "(void)script_rng_event_run(source, original, (uint64_t *)rng, cue, NULL, NULL, NULL)";
        fn silent_c(cue: Opaque) -> c_int = "md_timed_silent((const unsigned char *)cue)";
        fn held_c(cue: Opaque) -> c_int = "md_timed_held((const unsigned char *)cue)";
        fn prepare_c(i: c_uint) -> c_int = "md_timed_prepare(i)";
        fn swap_in_c(i: c_uint) -> c_int = "md_timed_swap(i, md_timed_original[i], md_timed_patched[i])";
        fn swap_out_c(i: c_uint) -> c_int = "md_timed_swap(i, md_timed_patched[i], md_timed_original[i])";
        fn holds_patched_c(i: c_uint) -> c_int = "!memcmp(X4P((md_timed_site[i] & ~15u)), &md_timed_patched[i], 16)";
        fn interrupt_rng_c() -> Address = "(unsigned char *)interrupt_rng()";
        fn stats_active_c() -> c_int = "stats.active";
        fn boot_mode_c() -> c_int = "boot_mode";
        fn boot_phase_c() -> c_int = "boot_phase";
        fn stats_issued_c() -> u64 = "stats.issued";
        fn ui_thread_c() -> u32 = "ui_thread";
        fn script_rng_armed_c() -> c_int = "script_rng_armed";
        fn script_rng_mask_c() -> c_uint = "script_rng_mask";
        fn thunk_present_c() -> c_int = "thunk != NULL";
        fn thunk_slot_ready_c() -> c_int = "thunk_slot_ready(MD_TIMED_THUNK)";
        fn accept_ui() -> c_int = "accept_ui()";
    }
    constants {
        MD_TIMED_SITES = SITES;
        MD_TIMED_THUNK = THUNK_SLOT;
        MD_TIMED_CHECK = cue::function::CHECK_CONDITIONS.rva;
        SR_TIMED = SOURCE_TIMED;
        SR_WAIT = SOURCE_WAIT;
        SR_RAISE = SOURCE_RAISE;
        SCRIPT_RNG_MD = MASK_MD;
    }
    c_includes {
        "determinism/scripts/md/script_rng_md/c_kept_blocks.h";
        "determinism/scripts/md/script_rng_md/c_kept.h";
    }
}

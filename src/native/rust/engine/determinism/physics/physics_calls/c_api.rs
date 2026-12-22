//! What the C unit sees of physics calls while C code still reads it (tools/dev/rust_shell.py): the state the kept C
//! switch writes (busy) and the rest of C's variables, the entry points (arming, the gate tick's check, the stop,
//! other modules' pin views, the row); and the kept C part (c_kept.h: the stubs, the page search, the frozen switch
//! of a site; c_kept_site.h: the check of a site and its import, the imports' addresses, the pages' fill)
//! with the sites and the pages (types.h, c_shared.h, c_shared_test.h: C's in both builds).
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::{Address, CText};

use super::state::STATE;
use super::types::SITE_BYTES;
use super::{lua_export, pin_view, session_arm, sites_check, status_write};

x4::c_api! {
    module "determinism/physics/physics_calls" prefix x4phyc;
    state {
        phyc_any: Volatile<c_long> = STATE.any;
        phyc_installed: c_int = STATE.installed;
        phyc_restored: c_int = STATE.restored;
        phyc_intact: c_int = STATE.intact;
        phyc_busy: c_uint = STATE.busy;
        phyc_failures: u64 = STATE.failures;
        phyc_stage: CText = STATE.stage;
    }
    functions {
        fn phyc_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(pin_view::overlaps(Address::new(source as usize), bytes));
        fn phyc_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            pin_view::unpatch_copy(Address::new(source as usize), Address::new(copy as usize), bytes);
        fn phyc_arm() -> c_int = flag(session_arm::arm());
        fn phyc_check() = sites_check::check();
        fn phyc_restore() = sites_check::restore();
        fn phyc_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_physics_calls = lua_export::physics_calls;
        lua_physics_calls_status = lua_export::physics_calls_status;
    }
    imports {
        fn stats_active() -> c_uint = "stats.active";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn site_rva_c(i: c_uint) -> c_uint = "phyc_sites[i].rva";
        fn want_c(i: c_uint) -> Address = "phyc_want(i)";
        fn site_ok_c(i: c_uint, want: Address) -> c_int = "phyc_site_ok(i, want)";
        fn page_write_c(set_event: Address) -> c_int = "phyc_page_write(set_event)";
        fn slot_point(i: c_uint) = "(void)(phyc_live->slot[i] = phyc_page + 0x40u * i)";
        fn slot_c(i: c_uint) -> Address = "(unsigned char *)&phyc_live->slot[i]";
        fn switch_c(i: c_uint, from: &[u8; 6], to: &[u8; 6]) -> c_int = "phyc_switch(i, *from, *to)";
        fn yields() -> u64 = "phyc_live ? (uint64_t)phyc_live->yields : 0ull";
        fn spared() -> u64 = "phyc_live ? (uint64_t)phyc_live->spared : 0ull";
        fn signalled() -> u64 = "phyc_live ? (uint64_t)phyc_live->signalled : 0ull";
    }
    c_includes {
        "determinism/physics/physics_calls/c_shared_test.h";
        "determinism/physics/physics_calls/c_kept.h";
        "determinism/physics/physics_calls/c_kept_site.h";
    }
}

/// X4's RVA of site `i` (C's phyc_sites[i].rva).
pub fn site_rva(i: usize) -> u32 {
    site_rva_c(i as c_uint)
}

/// The address call `i`'s import must hold (kept C phyc_want): the tests' stand-in, else Sleep or SetEvent.
pub fn want(i: usize) -> Address {
    want_c(i as c_uint)
}

/// The kept C site check (phyc_site_ok): X4's code in front of call `i`, the call itself, its import holding `want`.
pub fn site_ok(i: usize, want: Address) -> bool {
    site_ok_c(i as c_uint, want) != 0
}

/// The kept C page fill (phyc_page_write): our pages found (once), the counters zeroed, `set_event` for the signal
/// stub, the stubs written; false when no page or a refused protection change.
pub fn page_write(set_event: Address) -> bool {
    page_write_c(set_event) != 0
}

/// Call `i`'s slot on C's data page pointed at its stub (C's `phyc_live->slot[i] = phyc_page + 0x40u * i`); the
/// slot's address.
pub fn slot(i: usize) -> Address {
    slot_point(i as c_uint);
    slot_c(i as c_uint)
}

/// The kept C switch (phyc_switch): site `i` from `from` to `to` with every other thread frozen and none inside it.
pub fn switch(i: usize, from: &[u8; SITE_BYTES], to: &[u8; SITE_BYTES]) -> bool {
    switch_c(i as c_uint, from, to) != 0
}

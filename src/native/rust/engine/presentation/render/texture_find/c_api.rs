//! What the C unit sees of texture find while C code still reads it (tools/dev/rust_shell.py): the state the tests
//! and the kept C switch read and write, the entry points (arming, the gate tick's check, the stop, other modules'
//! pin views, the row); and the kept C part (c_kept.h: the pins, our page and stubs, the frozen switch of a site) with
//! the page's data (c_shared.h, C's in both builds).
use core::ffi::c_void;

use x4::c::*;
use crate::win_ffi::c_long;
use x4::data::texture_table;
use x4::{Address, CText};

use super::state::STATE;
use super::types::SITE_BYTES;
use super::{copies_filter, lua_export, session_arm, sites_check, status_write};

x4::c_api! {
    module "presentation/render/texture_find" prefix x4txf;
    state {
        txf_any: Volatile<c_long> = STATE.any;
        txf_installed: c_int = STATE.installed;
        txf_restored: c_int = STATE.restored;
        txf_intact: c_int = STATE.intact;
        txf_busy: c_uint = STATE.busy;
        txf_failures: u64 = STATE.failures;
        txf_stage: CText = STATE.stage;
    }
    functions {
        fn txf_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(copies_filter::overlaps(Address::new(source as usize), bytes));
        fn txf_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            copies_filter::unpatch_copy(Address::new(source as usize), Address::new(copy as usize), bytes);
        fn txf_arm() -> c_int = flag(session_arm::arm());
        fn txf_check() = sites_check::check();
        fn txf_restore() = sites_check::restore();
        fn txf_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, status_write::status);
    }
    lua {
        lua_texture_find = lua_export::texture_find;
        lua_texture_find_status = lua_export::texture_find_status;
    }
    imports {
        fn stats_active() -> c_uint = "stats.active";
        fn ui_thread() -> u32 = "ui_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn set_pin_failed_rva(rva: c_uint) = "(void)(pin_failed_rva = rva)";
        fn pins_ok_c() -> c_int = "txf_pins_ok()";
        fn page_write_c() -> c_int = "txf_page_write()";
        fn page() -> Address = "txf_page";
        fn head_c(i: c_uint, out: &mut [u8; 7]) = "(void)memcpy(*out, txf_sites[i].head, txf_sites[i].size)";
        fn switch_c(i: c_uint, from: &[u8; 7], to: &[u8; 7]) -> c_int = "txf_switch(i, *from, *to)";
        fn hits() -> u64 = "txf_live ? (uint64_t)txf_live->hits : 0ull";
        fn misses() -> u64 = "txf_live ? (uint64_t)txf_live->misses : 0ull";
    }
    constants {
        TXF_FN = texture_table::proposed::function::FIND_BY_NAME.rva;
        TXF_LOOK = texture_table::proposed::site::FIND_BY_NAME_LOOP_CODE.rva;
        TXF_HIT = texture_table::proposed::site::FIND_BY_NAME_HIT_CODE.rva;
        TXF_NOTE = texture_table::proposed::site::FIND_BY_NAME_FOUND_SITE.rva;
    }
    c_includes {
        "presentation/render/texture_find/c_kept.h";
    }
}

/// The kept C pin check (txf_pins_ok): X4's bytes and the search's layout as the module relies on them.
pub fn pins_ok() -> bool {
    pins_ok_c() != 0
}

/// The kept C page (txf_page_write): our page found (once), its data reset, the stubs written; false when none.
pub fn page_write() -> bool {
    page_write_c() != 0
}

/// X4's bytes of site `i` (C's txf_sites[i].head), the rest zero.
pub fn head(i: usize) -> [u8; SITE_BYTES] {
    let mut out = [0u8; SITE_BYTES];
    head_c(i as c_uint, &mut out);
    out
}

/// The kept C switch (txf_switch): site `i` from `from` to `to` with every other thread frozen and none inside it.
pub fn switch(i: usize, from: &[u8; SITE_BYTES], to: &[u8; SITE_BYTES]) -> bool {
    switch_c(i as c_uint, from, to) != 0
}

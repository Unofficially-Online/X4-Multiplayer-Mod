//! gravidar_overlap_arm('shadow'): before the first admitted frame, on the frame thread, with the Gravidar hooks
//! in: the table, the stub page and its unwind entry, then the three sites ours.
use x4::data::active_gravidar_unit;
use x4::{Ordering, OwnTable};

use super::c_api;
use super::sites_compute::{create_site, lookup, read_site};
use super::sites_verify::{Sites, pinned, sites_state, vtable_ok};
use super::sites_write::{page_find, page_write, patch, unwind_add};
use super::state::{STATE, stage_set};
use super::types::TRAMPOLINE;

/// Arm the shadow (C's gshadow_install): true when armed (or already).
pub fn install() -> bool {
    if STATE.installed.is_set() {
        return true;
    }
    if c_api::stats_active() == 0 || c_api::stats_issued() != 0 || x4::os::thread_id() != c_api::ui_thread() {
        stage_set(c"late_or_thread");
        return false;
    }
    if c_api::gravidar_unit_installed() == 0 {
        stage_set(c"needs_gravidar");
        return false;
    }
    if sites_state() != Sites::X4 {
        stage_set(c"site");
        return false;
    }
    if !pinned() || !vtable_ok() {
        stage_set(c"pins");
        return false;
    }
    if STATE.table.get().is_none() {
        STATE.table.set(OwnTable::allocate());
    }
    if STATE.page.get().is_none() {
        STATE.page.set(page_find());
    }
    let (Some(_), Some(page)) = (STATE.table.get(), STATE.page.get()) else {
        stage_set(c"memory");
        return false;
    };
    if !page_write(page) || !unwind_add(page) {
        stage_set(c"stub");
        return false;
    }
    let trampoline = c_api::lookup_at(page.address_at(TRAMPOLINE).expect("trampoline inside the page"));
    STATE.original.set(trampoline);
    STATE.entry_next.set(trampoline);
    STATE.active_vt.set(x4::image::address(active_gravidar_unit::global::VTABLE.rva));
    STATE.read_at.set(read_site());
    STATE.create_at.set(create_site());
    STATE.entry_at.set(lookup());
    // NULL: the Gravidar thread's own lookups count as foreign (gthread=0).
    if STATE.watch.gthread.get().is_null() {
        let slot = c_api::gravidar_thread_slot();
        STATE.watch.gthread.set(if slot.is_null() { c_api::gravidar_find_slot() } else { slot });
    }
    STATE.patched.swap(1, Ordering::SeqCst);
    if !patch(true) {
        STATE.patched.swap(0, Ordering::SeqCst);
        stage_set(c"cas");
        return false;
    }
    STATE.installed.set(true);
    STATE.restored.set(false);
    // In live production skip post-close COW marking and periodic 16k-bucket verify scans unless
    // X4MP_GRAVIDAR_SHADOW_VERIFY=1 is explicitly requested; synthetic tests that bypass install() keep verify_on=1.
    let mut env = [0u8; 2];
    let verify = i32::from(
        x4::net::environment_variable(c"X4MP_GRAVIDAR_SHADOW_VERIFY", &mut env) == 1 && env[0] == b'1',
    );
    STATE.verify_on.store(verify, Ordering::Relaxed);
    stage_set(c"armed");
    crate::perf::pipe_path::radar_copies();
    true
}

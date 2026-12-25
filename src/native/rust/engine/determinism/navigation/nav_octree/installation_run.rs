//! Arming on the UI thread, the periodic ownership check, and retryable restore.
use core::ffi::CStr;

use x4::c::flag;
use x4::{Address, os, patch};

use super::types::{AGREED, DEADLINE, DEFAULT_DELAY, MAX_DELAY, OBSERVE, OFF, Part, SCRATCH_PARTS};
use super::{builds_drain, c_api as c, counters_reset, requests_read, sites_update, stubs_write, x4_needs};
use crate::perf::octree_store;

/// Failures before installation publish the stage without incrementing the runtime failure counter.
type Check = Result<(), &'static CStr>;

/// Check the current boot and MoveWorker before attempting to touch a site.
fn ready(mode: i32) -> bool {
    c::active() != 0
        && c::boot_mode() != 0
        && c::boot_phase() == 0
        && c::issued() == 0
        && os::thread_id() == c::ui_thread()
        && (OBSERVE..=AGREED).contains(&mode)
}

/// Verify the sites, slot and pins selected by these options. Restore both prior settings on every path.
fn verify(mode: i32, delay: u32, snapshot: i32) -> Check {
    if mode == DEADLINE && !(1..=MAX_DELAY).contains(&delay) {
        return Err(c"delay");
    }
    if mode == AGREED && c::wire_version() != 3 {
        return Err(c"wire");
    }
    let prior = c::mode();
    let was_snapshot = c::snapshot();
    c::set_mode(mode);
    c::set_snapshot(snapshot);
    let result = if !sites_update::stock() {
        Err(c"site")
    } else if c::snapshot() != 0
        && x4_needs::collector_entry().load_plain::<Address>() != x4_needs::collector()
    {
        Err(c"slot1")
    } else if !sites_update::pins() {
        Err(c"pins")
    } else if mode >= DEADLINE && sites_update::view_ask_state() != 0 {
        Err(c"view_ask")
    } else {
        Ok(())
    };
    c::set_mode(prior);
    c::set_snapshot(was_snapshot);
    result
}

/// Keep allocations and events across retries. The snapshot event is attempted even if allocation failed.
fn prepare(snapshot: i32) -> Check {
    if snapshot != 0 {
        if c::scratch_parts().is_null() {
            let bytes = SCRATCH_PARTS * size_of::<Part>();
            c::set_scratch(os::alloc(bytes).unwrap_or_default());
        }
        if c::snapshot_event().is_none() {
            c::create_snapshot_event();
        }
        if c::scratch_parts().is_null() || c::snapshot_event().is_none() {
            return Err(c"snapshot_memory");
        }
    }
    if c::global_cache().and_then(requests_read::pending).is_none_or(|n| n < 0) {
        return Err(c"cache");
    }
    if !stubs_write::reserve() {
        return Err(c"memory");
    }
    if !stubs_write::write() {
        return Err(c"stubs");
    }
    if c::open_event().is_none() {
        c::create_open_event();
    }
    if c::open_event().is_none() {
        return Err(c"event");
    }
    if c::lock_ready() == 0 {
        c::initialize_lock();
        c::set_lock_ready(1);
    }
    Ok(())
}

/// Reset for this arm before any worker can enter the new hooks.
fn configure(mode: i32, delay: u32, snapshot: i32) {
    counters_reset::reset();
    c::set_mode(mode);
    c::set_delay(if mode == DEADLINE { delay } else { DEFAULT_DELAY });
    if let Some(event) = c::open_event() {
        event.set();
    }
    c::set_snapshot(snapshot);
    c::save_collector(x4_needs::collector());
    c::save_lookup(x4_needs::object_lookup());
    c::save_append(x4_needs::append());
}

/// Preserve unresolved bits if another writer has changed a site.
fn rollback(why: &'static CStr) -> Check {
    sites_update::unpatch();
    c::set_mode(OFF);
    c::set_snapshot(0);
    Err(why)
}

/// Put X4's collector back in its slot when ours is there.
fn restore_slot() {
    if c::swapped() != 0
        && patch::swap_entry(x4_needs::collector_entry(), c::slot_hook(), x4_needs::collector())
    {
        c::set_swapped(0);
    }
}

/// Swap the collection slot last, after every snapshot-producing request is intercepted. Deadline and agreed
/// modes then stop the display path from asking for a missing octree: only a simulation request may start one.
fn install(mode: i32, delay: u32, snapshot: i32) -> Check {
    verify(mode, delay, snapshot)?;
    prepare(snapshot)?;
    c::locked(|| configure(mode, delay, snapshot));
    if !sites_update::install() {
        return rollback(c"cas");
    }
    if snapshot != 0 {
        if !patch::swap_entry(x4_needs::collector_entry(), x4_needs::collector(), c::slot_hook()) {
            return rollback(c"slot1_swap");
        }
        c::set_swapped(1);
    }
    if mode >= DEADLINE {
        if !sites_update::view_ask_patch(true) {
            restore_slot();
            return rollback(c"view_ask_cas");
        }
        c::set_view_ask_done(1);
    }
    c::set_installed(1);
    Ok(())
}

/// Re-arming only compares the mode and normalized snapshot option, including in deadline mode.
pub fn arm(mode: i32, delay: u32, snapshot: i32) -> bool {
    let snapshot = flag(snapshot != 0);
    if c::installed() != 0 {
        return c::active() != 0 && c::mode() == mode && c::snapshot() == snapshot;
    }
    if !ready(mode) {
        return false;
    }
    let result = install(mode, delay, snapshot);
    c::stage_set(result.err().unwrap_or(c"armed"));
    result.is_ok()
}

/// Verify the collection slot first, then marked call sites and the entire stub page.
pub fn owned() -> bool {
    if c::installed() == 0 {
        return true;
    }
    if c::swapped() != 0 && x4_needs::collector_entry().load_plain::<Address>() != c::slot_hook() {
        return false;
    }
    if c::view_ask_done() != 0 && sites_update::view_ask_state() != 1 {
        return false;
    }
    sites_update::owned() && stubs_write::owned()
}

/// A failed tick check must release waiting builds before reporting the reason to the gate.
pub fn check() -> bool {
    if c::read_failures() != 0 {
        builds_drain::open();
        return false;
    }
    let why = if !owned() {
        c"site_changed"
    } else if !sites_update::pins() {
        c"block_changed"
    } else {
        return true;
    };
    builds_drain::open();
    c::fail(why);
    false
}

/// Keep the installed flag until both the collector and every marked call site are clear.
pub fn restore() {
    if c::installed() == 0 {
        return;
    }
    builds_drain::open();
    restore_slot();
    octree_store::end();
    if sites_update::unpatch() && c::swapped() == 0 {
        c::set_installed(0);
        c::set_restored(1);
    }
}

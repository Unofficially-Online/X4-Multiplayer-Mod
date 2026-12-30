//! Arming before the first admitted frame (U::Player's Move entry to our wrapper by compare-and-swap), the
//! check every gate tick, and the entry given back at the stop (C's pt_arm, pt_owned, pt_check, pt_restore).
use x4::c::c_int;
use x4::{Address, Ordering, image, os};

use super::c_api;
use super::state::{CALLS, STATE, stage};

/// The entry holds our wrapper, or the wrapper is not installed.
pub fn owned() -> bool {
    if !STATE.installed.is_set() {
        return true;
    }
    let entry = image::address(x4::data::player::proposed::site::VTABLE_MOVE_SLOT.rva);
    entry.load_plain::<usize>() == c_api::move_entry().value()
}

/// Every counter, the deadline bits and the object table back to zero for a new session.
fn counters_clear() {
    CALLS.store(0, Ordering::SeqCst);
    STATE.failures.store(0, Ordering::SeqCst);
    let counts = &STATE.counts;
    for counter in [
        &counts.admitted,
        &counts.rebased,
        &counts.first,
        &counts.fires,
        &counts.last_fire,
        &counts.unreadable,
        &counts.full,
    ] {
        counter.set(0);
    }
    let deadlines = &STATE.deadlines;
    for bits in [&deadlines.before, &deadlines.after, &deadlines.autopilot, &deadlines.next] {
        bits.set(0);
    }
    super::fleet_pass::clear();
    super::memory_pass::clear();
    STATE.objects.set([Address::NULL; super::types::OBJECTS]);
    STATE.object_count.set(0);
}

/// Before the first admitted frame on the UI thread: 1 armed; an identical rerun (a reload of the loading UI)
/// answers whether the session is active (C returns stats.active itself).
pub fn arm() -> c_int {
    if STATE.installed.is_set() {
        return c_api::stats_active();
    }
    if c_api::stats_active() == 0
        || (c_api::boot_mode() != 0 && c_api::boot_phase() != 0)
        || c_api::stats_issued() != 0
        || os::thread_id() != c_api::ui_thread()
    {
        return 0;
    }
    if c_api::pins() == 0 {
        stage(c"pins");
        return 0;
    }
    if c_api::entry_to_hook() == 0 {
        stage(c"entry");
        return 0;
    }
    counters_clear();
    STATE.installed.set(true);
    STATE.restored.set(false);
    stage(c"armed");
    1
}

/// Every gate tick on the main thread: false after a failure; the entry changed or a pinned block changed is
/// one more failure (the gate stops with STOP_REASON).
pub fn check() -> bool {
    if STATE.failures.load(Ordering::SeqCst) != 0 {
        return false;
    }
    let why = if !owned() {
        c"entry_changed"
    } else if c_api::pins() == 0 {
        c"block_changed"
    } else {
        return true;
    };
    stage(why);
    STATE.failures.fetch_add(1, Ordering::SeqCst);
    false
}

/// At the stop: the entry back to X4's Move by compare-and-swap; a foreign value stays (still installed).
pub fn restore() {
    if !STATE.installed.is_set() || c_api::entry_to_x4() == 0 {
        return;
    }
    STATE.installed.set(false);
    STATE.restored.set(true);
}

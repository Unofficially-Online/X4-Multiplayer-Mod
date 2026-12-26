//! Arming before the first admitted frame, on the MoveWorker (which runs the apply and the steps): the calls of
//! the mode checked and pinned, the stub page near the calls written, the counters zeroed, and each call's
//! displacement swapped to its stub, the removal last (C: sorder_call_used, sorder_alloc_near, sorder_write_stubs,
//! sorder_arm).
use x4::c::Opaque;
use x4::image::address;
use x4::{Address, CText, Ordering};

use super::c_api::{self, alloc_stub_page, stub_page, target_code};
use super::hook_restore::{swap_call, unpatch};
use super::site_verify::{call_state, pins_ok, rel_to, stub};
use super::state::STATE;
use super::types::{CALL_MESH_REQUEST, CALL_NOTIFY, CALL_PREPASS, CALL_SHAPE_REQUEST, CALLS};
use super::types::{OFF, PLACE, Removal, SCENES, STUB_SIZE, STUB_STRIDE, SYNC, WAIT};

/// Calls patched per mode: remove, add and notify always; the pre-pass from 'wait'; the two lookups in 'sync'
/// (C's sorder_call_used).
pub fn call_used(i: usize) -> bool {
    let mode = STATE.mode.get();
    i < 2
        || i == CALL_NOTIFY
        || (i == CALL_PREPASS && mode >= WAIT)
        || ((i == CALL_SHAPE_REQUEST || i == CALL_MESH_REQUEST) && mode == SYNC)
}

/// A page of `size` bytes every call reaches with a rel32 (C's sorder_alloc_near's acceptance).
pub fn page_fits(page: usize, size: usize) -> bool {
    (0..CALLS).all(|i| {
        let end = address(STATE.calls.at(i).rva).value() as isize + 5;
        let lo = (page as isize).wrapping_sub(end);
        let hi = (page.wrapping_add(size) as isize).wrapping_sub(end);
        lo >= i32::MIN as isize && hi <= i32::MAX as isize
    })
}

/// Each stub's `jmp [rip+0]` to its hook (C's sorder_write_stubs). Declared: the page's write session is the
/// core's (no flush when making it executable again fails, where C flushes and answers 0 all the same).
pub fn write_stubs() -> bool {
    let Some(page) = stub_page() else {
        return false;
    };
    page.write(|writer| (0..CALLS).all(|i| writer.jump((STUB_STRIDE * i) as u32, target_code(i))))
}

/// Refused at `why` with the mode back to off.
fn refuse(why: &'static core::ffi::CStr) -> bool {
    STATE.stage.set(CText::of(why));
    STATE.mode.set(OFF);
    false
}

/// Arm `mode` ('place', 'wait' or 'sync'); an armed module answers whether it is armed in that mode (C's
/// sorder_arm).
pub fn arm(mode: i32) -> bool {
    if STATE.installed.is_set() {
        return c_api::stats_active() != 0 && STATE.mode.get() == mode;
    }
    if c_api::stats_active() == 0
        || c_api::boot_mode() == 0
        || c_api::boot_phase() != 0
        || c_api::stats_issued() != 0
        || x4::os::thread_id() != c_api::ui_thread()
        || !(PLACE..=SYNC).contains(&mode)
    {
        return false;
    }
    STATE.mode.set(mode);
    if (0..CALLS).any(|i| call_used(i) && call_state(i) != 0) {
        return refuse(c"site");
    }
    if !pins_ok() {
        return refuse(c"pins");
    }
    if STATE.stubs.get().is_null() {
        STATE.stubs.set(alloc_stub_page(STUB_SIZE));
    }
    if STATE.stubs.get().is_null() {
        return refuse(c"memory");
    }
    if !write_stubs() {
        return refuse(c"stubs");
    }
    zero_counters();
    // the removal last: every other call passes through until a removal is recorded
    for i in (0..CALLS).rev() {
        if !call_used(i) {
            continue;
        }
        if !swap_call(i, rel_to(i, address(STATE.calls.at(i).target)), rel_to(i, stub(i))) {
            unpatch();
            STATE.stage.set(CText::of(c"cas"));
            return false;
        }
        STATE.done.set(STATE.done.get() | 1 << i);
    }
    STATE.installed.set(true);
    STATE.stage.set(CText::of(c"armed"));
    true
}

/// Every counter, the rows, the scenes, the pending removal and the file set back to zero, as at arming.
fn zero_counters() {
    STATE.rows.store(0, Ordering::SeqCst);
    STATE.failures.store(0, Ordering::SeqCst);
    let c = &STATE.counts;
    for counter in [&c.removals, &c.moves, &c.appends, &c.native, &c.frame_moves] {
        counter.set(0);
    }
    c.tick.set(u64::MAX);
    for counter in [&c.waits, &c.wait_passes, &c.wait_us, &c.wait_max_us, &c.last_pending] {
        counter.set(0);
    }
    for counter in [&c.given_up, &c.given_up_file, &c.late, &c.late_file, &c.behind_file] {
        counter.set(0);
    }
    for counter in [&c.requests, &c.cached_hits, &c.loads, &c.load_us, &c.load_max_us, &c.passed, &c.alt_keys]
    {
        counter.set(0);
    }
    c.mass_forced.set(0);
    c.direct.set(0);
    for counter in [&c.resident, &c.invalid, &c.unloaded, &c.boot_moves, &c.boot_forced, &c.boot_loads] {
        counter.set(0);
    }
    c.boot_native.set(0);
    let scenes = &STATE.scenes;
    scenes.seen.set([Opaque::NULL; SCENES]);
    scenes.count.set(0);
    scenes.syncs.set(0);
    scenes.sync_tick_set.set(false);
    STATE.current.set(Removal { compound: Address::NULL, index: 0, pending: 0 });
    STATE.restored.set(false);
    let files = &STATE.files;
    files.seen.fill(0);
    for counter in [&files.files, &files.first_loads, &files.repeat_loads, &files.held, &files.held_full] {
        counter.set(0);
    }
}

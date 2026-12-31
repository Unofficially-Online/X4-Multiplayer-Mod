//! Unit tests only (a dev-dependency of `engine`, never in the gate's library): one stand-in per C function the
//! core crate `x4` imports from the gate's C remainder, so `cargo test -p engine` links without the C unit. The list
//! is not kept by hand: build.rs reads every `unsafe extern "C"` block under x4/src and writes a stand-in for each
//! C-remainder name (`x4...` / `crypto_...`, minus labels the core defines in its own asm). A stand-in that is called
//! panics with its C name (the test binary then aborts: a test of pure logic never calls C); an argument-free C flag
//! (`fn x4c_row_widest() -> c_int`) answers 0, as a flag C never set.
//! The engine's own C imports (`c_api!` imports and `c_vars`) are stood in by the macro itself under `cfg(test)`.
//! mem_count's memory wrappers are the exception: on Windows they are Windows' own VirtualAlloc / VirtualFree (the
//! counting is C's), so a test can allocate a `RunTable`; malloc, realloc and free are the C runtime's (a `CBlock`),
//! and the guarded read is Windows' ReadProcessMemory: it fails where nothing is mapped, as C's does.
//! C's `__try` is the body, C's `__finally` the body, then the cleanup: a test raises no Windows exception.
#![no_std]

include!(concat!(env!("OUT_DIR"), "/stubs.rs"));

/// C's `__try { body } __finally { cleanup }` where nothing raises an exception.
mod finally {
    use core::ffi::{c_int, c_void};

    /// Stand-in for C's `x4c_try`: the body, which came to its end.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4c_try(
        _guard: *mut c_void,
        body: extern "C" fn(*mut c_void),
        context: *mut c_void,
    ) -> c_int {
        body(context);
        1
    }

    /// Stand-in for C's `x4c_try_finally`: the body, then the cleanup.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4c_try_finally(
        body: extern "C" fn(*mut c_void),
        cleanup: extern "C" fn(*mut c_void),
        context: *mut c_void,
    ) {
        body(context);
        cleanup(context);
    }

    /// Stand-in for C's `x4c_try_finally_flow`: the body, then the cleanup, told that nothing was unwound.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4c_try_finally_flow(
        body: extern "C" fn(*mut c_void),
        cleanup: extern "C" fn(*mut c_void, c_int),
        context: *mut c_void,
    ) {
        body(context);
        cleanup(context, 0);
    }
}

/// Safe no-op stand-ins for `gate`'s `x4perf_*` sibling bridge so `cargo test -p engine` links without `perf_engine`.
mod perf_hooks_stubs {
    use core::ffi::c_void;

    /// Stand-in for `x4perf_restore_all`: reports clean restore (`1`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_restore_all() -> u32 {
        1
    }

    /// Stand-in for `x4perf_write_rows`: no rows and none left out (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_write_rows(_row: *mut c_void) -> u32 {
        0
    }

    /// Stand-in for `x4perf_pres_mode_raw`: reports `X4MP_PRES_CONTEXT=0` (off).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_mode_raw() -> u32 {
        0
    }

    /// Stand-in for `x4perf_pres_begin_present`: reports no active lease (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_begin_present(_out: *mut c_void) -> u32 {
        0
    }

    /// Stand-in for `x4perf_pres_end_present`: no-op in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_end_present(_bank: u32, _tick: u64, _extra_frame: u32) {}

    /// Stand-in for `x4perf_pres_publish_now`: reports ready (`1`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_publish_now(_bank: u32, _tick: u64) -> u32 {
        1
    }

    /// Stand-in for `x4perf_pres_record_ui_frame`: no-op in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_record_ui_frame() {}

    /// Stand-in for `x4perf_affinity_init_from_host`: reports unassigned (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_init_from_host() -> u32 {
        0
    }

    /// Stand-in for `x4perf_affinity_pin_sim_thread`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_pin_sim_thread() -> u32 {
        0
    }

    /// Stand-in for `x4perf_affinity_pin_sim_worker_thread`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_pin_sim_worker_thread() -> u32 {
        0
    }

    /// Stand-in for `x4perf_affinity_pin_pres_thread`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_pin_pres_thread() -> u32 {
        0
    }

    /// Stand-in for `x4perf_affinity_pin_bg_thread`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_pin_bg_thread() -> u32 {
        0
    }

    /// Stand-in for `x4perf_affinity_sim_worker_core_count`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_sim_worker_core_count() -> u32 {
        0
    }

    /// Stand-in for `x4perf_owake_mode`: reports `X4MP_OWN_WAKEWHEEL=0` (off).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_owake_mode() -> u32 {
        0
    }

    /// Stand-in for `x4perf_owake_observe_live`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_owake_observe_live(_entity_key: u64, _wake_tick: u64, _kind: u32) -> u32 {
        0
    }

    /// Stand-in for `x4perf_m2_own_path_mode`: reports `X4MP_OWN_PATH=0` (off).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_own_path_mode() -> u32 {
        0
    }

    /// Stand-in for `x4perf_m2_own_path_begin`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_own_path_begin(_tick: u64, _dt_us: u32) -> u32 {
        0
    }

    /// Stand-in for `x4perf_m2_own_path_push_agent`: no-op in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_own_path_push_agent(_rid: u64, _sector_id: u32, _group_id: u32, _cheap: u32) {
    }

    /// Stand-in for `x4perf_m2_own_path_on_pass`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_own_path_on_pass(_tick: u64, _agent_count: u32, _pass_us: u64) -> u64 {
        0
    }

    /// Stand-in for `x4perf_m2_sim_store_mode`: reports `X4MP_SIM_STORE=0` (off).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_sim_store_mode() -> u32 {
        0
    }

    /// Stand-in for `x4perf_m2_sim_store_on_step`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_sim_store_on_step(_tick: u64, _dt_us: u32) -> u32 {
        0
    }

    /// Stand-in for `x4perf_m3_any_enabled`: reports all M3 switches off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m3_any_enabled() -> u32 {
        0
    }

    /// Stand-in for `x4perf_m3_on_step`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m3_on_step(_tick: u64, _dt_us: u32) -> u32 {
        0
    }

    /// Stand-in for `x4perf_m56_any_enabled`: reports all M5/M6 switches off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m56_any_enabled() -> u32 {
        0
    }

    /// Stand-in for `x4perf_m56_on_step`: reports off (`0`).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m56_on_step(_tick: u64, _dt_us: u32, _busy_us: u64) -> u32 {
        0
    }

    /// Stand-in for `x4perf_satt_mode`: reports `X4MP_SPLIT_ATTENTION=0` (off).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_mode() -> u32 {
        0
    }

    /// Stand-in for `x4perf_satt_update_player`: no-op in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_update_player(
        _slot: u32,
        _sector_id: u32,
        _x: f32,
        _y: f32,
        _z: f32,
        _tick: u64,
    ) {
    }

    /// Stand-in for `x4perf_satt_in_local_bubble`: reports same-bubble (`1`) in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_in_local_bubble(_local_slot: u32, _other_slot: u32) -> u32 {
        1
    }

    /// Stand-in for `x4perf_satt_is_split`: reports unsplit (`0`) in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_is_split() -> u32 {
        0
    }

    /// Stand-in for `x4perf_satt_merges_this_tick`: reports `0` in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_merges_this_tick() -> u32 {
        0
    }

    /// Stand-in for `x4perf_oos_stride_mode`: reports `X4MP_OOS_STRIDE=0` (off).
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_oos_stride_mode() -> u32 {
        0
    }

    /// Stand-in for `x4perf_oos_stagger_wake`: returns `orig_wake_s` unchanged in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_oos_stagger_wake(
        orig_wake_s: f64,
        _step_dt_s: f64,
        _sector_rid: u64,
        _entity_rid: u64,
        _attention: i32,
    ) -> f64 {
        orig_wake_s
    }

    /// Stand-in for `x4perf_oos_should_tick_sector`: reports due (`1`) in `engine` unit tests.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_oos_should_tick_sector(_tick: u64, _sector_rid: u64, _attention: i32) -> u32 {
        1
    }
}

/// The real memory calls behind the wrappers' stand-ins (Windows only).
#[cfg(windows)]
mod memory {
    use core::ffi::c_void;

    unsafe extern "system" {
        fn VirtualAlloc(address: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
        fn VirtualFree(address: *mut c_void, size: usize, kind: u32) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn ReadProcessMemory(
            process: *mut c_void,
            from: *const c_void,
            to: *mut c_void,
            size: usize,
            read: *mut usize,
        ) -> i32;
    }

    /// Stand-in for C's `x4c_read` (unit tests only): 1 when all bytes were there.
    ///
    /// # Safety
    /// `dest` is writable for `bytes` bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4c_read(source: *const c_void, dest: *mut c_void, bytes: usize) -> i32 {
        // SAFETY: Windows checks the source; dest is the caller's.
        unsafe { ReadProcessMemory(GetCurrentProcess(), source, dest, bytes, core::ptr::null_mut()) }
    }

    /// Stand-in for C's `x4c_virtual_alloc` (unit tests only): Windows' VirtualAlloc, uncounted.
    ///
    /// # Safety
    /// As Windows' VirtualAlloc.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4c_virtual_alloc(
        address: *mut c_void,
        size: usize,
        kind: u32,
        protect: u32,
    ) -> *mut c_void {
        // SAFETY: the caller's arguments go to Windows unchanged.
        unsafe { VirtualAlloc(address, size, kind, protect) }
    }

    /// Stand-in for C's `x4c_virtual_free` (unit tests only): Windows' VirtualFree, uncounted.
    ///
    /// # Safety
    /// As Windows' VirtualFree.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4c_virtual_free(address: *mut c_void, size: usize, kind: u32) -> i32 {
        // SAFETY: as x4c_virtual_alloc.
        unsafe { VirtualFree(address, size, kind) }
    }

    unsafe extern "C" {
        fn malloc(size: usize) -> *mut c_void;
        fn realloc(block: *mut c_void, size: usize) -> *mut c_void;
        fn free(block: *mut c_void);
    }

    /// Stand-in for C's `x4c_malloc` (unit tests only): malloc, uncounted.
    ///
    /// # Safety
    /// As malloc.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4c_malloc(size: usize) -> *mut c_void {
        // SAFETY: the caller's argument goes to the C runtime unchanged.
        unsafe { malloc(size) }
    }

    /// Stand-in for C's `x4c_realloc` (unit tests only): realloc, uncounted.
    ///
    /// # Safety
    /// As realloc.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4c_realloc(block: *mut c_void, size: usize) -> *mut c_void {
        // SAFETY: as x4c_malloc.
        unsafe { realloc(block, size) }
    }

    /// Stand-in for C's `x4c_free` (unit tests only): free, uncounted.
    ///
    /// # Safety
    /// As free.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4c_free(block: *mut c_void) {
        // SAFETY: as x4c_malloc.
        unsafe { free(block) }
    }
}

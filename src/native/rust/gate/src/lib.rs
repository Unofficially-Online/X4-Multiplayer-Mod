//! x4mp_gate.lib: the one static library build_native_gate.py links into x4lan_gate_64.dll (docs/NATIVE-RUST.md).
//! It holds the core and every Rust module; each module crate is named here so its exports are linked.
#![cfg_attr(not(test), no_std)]
#![deny(missing_docs)]

#[cfg(test)]
extern crate cstubs;
#[cfg(all(not(test), feature = "engine"))]
extern crate engine;
#[cfg(not(test))]
extern crate perf_engine;
extern crate x4;

pub mod steam_presence;

#[cfg(not(test))]
mod perf_bridges {
    use core::ffi::{c_char, c_int, c_void};
    use x4::perf_hooks::PresLease;

    /// Bridge `x4::perf_hooks::restore_all` to `perf_engine::restore_all`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_restore_all() -> u32 {
        u32::from(perf_engine::restore_all())
    }

    /// Bridge `x4::perf_hooks::write_rows` to `perf_engine::write_rows`.
    ///
    /// # Safety
    /// `row` must be null or point to a valid, exclusively borrowed `x4::Row` for this call.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4perf_write_rows(row: *mut c_void) -> u32 {
        if row.is_null() {
            0
        } else {
            // SAFETY: Caller (`x4::perf_hooks::write_rows`) passes an exclusively borrowed `x4::Row`.
            let row = unsafe { &mut *row.cast::<x4::Row<'_>>() };
            perf_engine::write_rows(row)
        }
    }

    /// Format all active `perf_engine` module telemetry rows into a C string buffer (`out[..capacity]`).
    ///
    /// # Safety
    /// `out` must be null or point to `capacity` writable bytes.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4perf_format_status(out: *mut c_char, capacity: usize) -> c_int {
        let mut row = x4::Row::begin_c(out, capacity);
        perf_engine::write_rows(&mut row);
        let len = row.finish();
        if len > c_int::MAX as usize { c_int::MAX } else { len as c_int }
    }

    /// Bridge `x4::perf_hooks::pres_mode_raw` to `perf_engine::pres_mode_raw`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_mode_raw() -> u32 {
        perf_engine::pres_mode_raw()
    }

    /// Bridge `x4::perf_hooks::pres_begin_present` to `perf_engine::pres_begin_present`.
    ///
    /// # Safety
    /// `out` must be null or point to valid writable storage for a `PresLease`.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4perf_pres_begin_present(out: *mut PresLease) -> u32 {
        if out.is_null() {
            return 0;
        }
        match perf_engine::pres_begin_present() {
            Some(lease) => {
                // SAFETY: Caller (`x4::perf_hooks::pres_begin_present`) passes a valid aligned `&mut PresLease`.
                unsafe { out.write(lease) };
                1
            }
            None => 0,
        }
    }

    /// Bridge `x4::perf_hooks::pres_end_present` to `perf_engine::pres_end_present`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_end_present(bank: u32, tick: u64, extra_frame: u32) {
        perf_engine::pres_end_present(PresLease { bank, extra_frame, tick });
    }

    /// Bridge `x4::perf_hooks::pres_publish_now` to `perf_engine::pres_publish_now`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_publish_now(bank: u32, tick: u64) -> u32 {
        u32::from(perf_engine::pres_publish_now(bank, tick))
    }

    /// Bridge `x4::perf_hooks::pres_record_ui_frame` to `perf_engine::pres_record_ui_frame`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pres_record_ui_frame() {
        perf_engine::pres_record_ui_frame();
    }

    /// Bridge `x4::perf_hooks::init_from_host` to `perf_engine::affinity_init_from_host`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_init_from_host() -> u32 {
        u32::from(perf_engine::affinity_init_from_host())
    }

    /// Bridge `x4::perf_hooks::pin_sim_thread` to `perf_engine::affinity_pin_sim_thread`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_pin_sim_thread() -> u32 {
        u32::from(perf_engine::affinity_pin_sim_thread())
    }

    /// Bridge `x4::perf_hooks::pin_sim_worker_thread` to `perf_engine::affinity_pin_sim_worker_thread`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_pin_sim_worker_thread() -> u32 {
        u32::from(perf_engine::affinity_pin_sim_worker_thread())
    }

    /// Bridge `x4::perf_hooks::pin_pres_thread` to `perf_engine::affinity_pin_pres_thread`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_pin_pres_thread() -> u32 {
        u32::from(perf_engine::affinity_pin_pres_thread())
    }

    /// Bridge `x4::perf_hooks::pin_bg_thread` to `perf_engine::affinity_pin_bg_thread`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_pin_bg_thread() -> u32 {
        u32::from(perf_engine::affinity_pin_bg_thread())
    }

    /// Bridge `x4::perf_hooks::sim_worker_core_count` to `perf_engine::affinity_sim_worker_core_count`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_affinity_sim_worker_core_count() -> u32 {
        perf_engine::affinity_sim_worker_core_count()
    }

    /// Bridge `x4::perf_hooks::owake_mode` to `perf_engine::owake_mode`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_owake_mode() -> u32 {
        perf_engine::owake_mode()
    }

    /// Bridge `x4::perf_hooks::owake_observe_live` to `perf_engine::owake_observe_live`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_owake_observe_live(entity_key: u64, wake_tick: u64, kind: u32) -> u32 {
        u32::from(perf_engine::owake_observe_live(entity_key, wake_tick, kind as u16))
    }

    /// Bridge `x4::perf_hooks::m2_own_path_mode` to `perf_engine::m2_own_path_mode`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_own_path_mode() -> u32 {
        perf_engine::m2_own_path_mode()
    }

    /// Bridge `x4::perf_hooks::m2_own_path_begin` to `perf_engine::m2_own_path_begin`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_own_path_begin(tick: u64, dt_us: u32) -> u32 {
        perf_engine::m2_own_path_begin(tick, dt_us)
    }

    /// Bridge `x4::perf_hooks::m2_own_path_push_agent` to `perf_engine::m2_own_path_push_agent`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_own_path_push_agent(rid: u64, sector_id: u32, group_id: u32, cheap: u32) {
        perf_engine::m2_own_path_push_agent(rid, sector_id, group_id, cheap);
    }

    /// Bridge `x4::perf_hooks::m2_own_path_on_pass` to `perf_engine::m2_own_path_on_pass`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_own_path_on_pass(tick: u64, agent_count: u32, pass_us: u64) -> u64 {
        perf_engine::m2_own_path_on_pass(tick, agent_count, pass_us)
    }

    /// Bridge `x4::perf_hooks::m2_sim_store_mode` to `perf_engine::m2_sim_store_mode`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_sim_store_mode() -> u32 {
        perf_engine::m2_sim_store_mode()
    }

    /// Bridge `x4::perf_hooks::m2_sim_store_on_step` to `perf_engine::m2_sim_store_on_step`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m2_sim_store_on_step(tick: u64, dt_us: u32) -> u32 {
        perf_engine::m2_sim_store_on_step(tick, dt_us)
    }

    /// Bridge `x4::perf_hooks::m3_any_enabled` to `perf_engine::m3_any_enabled`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m3_any_enabled() -> u32 {
        u32::from(perf_engine::m3_any_enabled())
    }

    /// Bridge `x4::perf_hooks::m3_on_step` to `perf_engine::m3_on_step`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m3_on_step(tick: u64, dt_us: u32) -> u32 {
        perf_engine::m3_on_step(tick, dt_us)
    }

    /// Bridge `x4::perf_hooks::m56_any_enabled` to `perf_engine::m56_any_enabled`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m56_any_enabled() -> u32 {
        u32::from(perf_engine::m56_any_enabled())
    }

    /// Bridge `x4::perf_hooks::m56_on_step` to `perf_engine::m56_on_step`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_m56_on_step(tick: u64, dt_us: u32, busy_us: u64) -> u32 {
        perf_engine::m56_on_step(tick, dt_us, busy_us)
    }

    /// Bridge `x4::perf_hooks::satt_mode` to `perf_engine::satt_mode`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_mode() -> u32 {
        perf_engine::satt_mode()
    }

    /// For the C tests: sector loading as a test needs it (0 off, 2 on), and what it was before.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_mode_test(mode: u32) -> u32 {
        let before = perf_engine::satt_mode();
        perf_engine::split_attention::set_mode(u8::try_from(mode).unwrap_or(0));
        before
    }

    /// Bridge `x4::perf_hooks::satt_update_player` to `perf_engine::satt_update_player`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_update_player(
        slot: u32,
        sector_id: u32,
        x: f32,
        y: f32,
        z: f32,
        tick: u64,
    ) {
        perf_engine::satt_update_player(slot, sector_id, x, y, z, tick);
    }

    /// Bridge `x4::perf_hooks::satt_in_local_bubble` to `perf_engine::satt_in_local_bubble`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_in_local_bubble(local_slot: u32, other_slot: u32) -> u32 {
        u32::from(perf_engine::satt_in_local_bubble(local_slot, other_slot))
    }

    /// Bridge `x4::perf_hooks::satt_is_split` to `perf_engine::satt_is_split`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_is_split() -> u32 {
        u32::from(perf_engine::satt_is_split())
    }

    /// Bridge `x4::perf_hooks::satt_merges_this_tick` to `perf_engine::satt_merges_this_tick`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_satt_merges_this_tick() -> u32 {
        perf_engine::satt_merges_this_tick()
    }

    /// Lua export `gate.split_attention_state()`: returns `(mode, is_split_flag, bubbles)`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4gate_lua_split_attention_state(state: *mut c_void) -> i32 {
        let mut lua = x4::lua::Lua::from_c(state);
        lua.push_number(f64::from(perf_engine::satt_mode()));
        lua.push_flag(perf_engine::satt_is_split());
        lua.push_number(f64::from(perf_engine::satt_bubbles()));
        3
    }

    /// Bridge `x4::perf_hooks::oos_stride_mode` to `perf_engine::oos_stride_mode`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_oos_stride_mode() -> u32 {
        perf_engine::oos_stride_mode()
    }

    /// Bridge `x4::perf_hooks::oos_stagger_wake` to `perf_engine::oos_stagger_wake`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_oos_stagger_wake(
        orig_wake_s: f64,
        step_dt_s: f64,
        sector_rid: u64,
        entity_rid: u64,
        attention: i32,
    ) -> f64 {
        perf_engine::oos_stagger_wake(orig_wake_s, step_dt_s, sector_rid, entity_rid, attention)
    }

    /// Bridge `x4::perf_hooks::oos_should_tick_sector` to `perf_engine::oos_should_tick_sector`.
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_oos_should_tick_sector(tick: u64, sector_rid: u64, attention: i32) -> u32 {
        u32::from(perf_engine::oos_should_tick_sector(tick, sector_rid, attention))
    }

    /// `camera_guard` in, its pins read and out again on the image test's copy of X4 (0: all held).
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_camera_guard_image_test() -> u32 {
        engine::perf::camera_guard::image_test()
    }

    /// `run(what)` with the MoveWorker's thread identity, which waits (session/join/move_worker.h).
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_as_move_worker(run: Option<extern "C" fn(*mut c_void)>, what: *mut c_void) {
        engine::perf::dead_listeners::as_move_worker(run, what);
    }

    /// The admission changed the attention of `object`: destroyed listeners left in its lists are counted.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_dead_listeners(object: *const c_void) {
        engine::perf::dead_listeners::look(x4::Address::new(object as usize));
    }

    /// An X4 that shuts down takes no more collision files (session/quit_shapes.h).
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_quit_shapes() {
        engine::session::quit_shapes::stand();
    }

    /// True when any prepared `camera_guard` entry jump overlaps `[source, source + bytes)`.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_camera_guard_overlaps(source: *const c_void, bytes: usize) -> c_int {
        c_int::from(engine::perf::camera_guard::overlaps(x4::Address::new(source as usize), bytes))
    }

    /// One of `pipe_events`' entry jumps stands inside `[source, source + bytes)`.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pipe_events_overlaps(source: *const c_void, bytes: usize) -> c_int {
        c_int::from(engine::perf::pipe_events::overlaps(x4::Address::new(source as usize), bytes))
    }

    /// Undo `pipe_events`' entry jumps inside `copy[..bytes]` read from `source`.
    ///
    /// # Safety
    /// `copy` must be null or point to `bytes` writable bytes.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4perf_pipe_events_unpatch_copy(
        source: *const c_void,
        copy: *mut u8,
        bytes: usize,
    ) {
        if copy.is_null() || bytes == 0 {
            return;
        }
        // SAFETY: Caller (`core/gate/view.h` `fp_patch_view`) passes a writable `bytes`-byte buffer.
        let slice = unsafe { core::slice::from_raw_parts_mut(copy, bytes) };
        engine::perf::pipe_events::unpatch_copy(x4::Address::new(source as usize), slice);
    }

    /// `pipe_events`' jumps in (`on`) or out again on the image test's copy of X4 (0: all held).
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pipe_events_image_test(on: c_int) -> u32 {
        engine::perf::pipe_events::image_test(on != 0)
    }

    /// One of `fight_move`'s entry jumps stands inside `[source, source + bytes)`.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_fight_move_overlaps(source: *const c_void, bytes: usize) -> c_int {
        c_int::from(engine::perf::fight_move::overlaps(x4::Address::new(source as usize), bytes))
    }

    /// Undo `fight_move`'s entry jumps inside `copy[..bytes]` read from `source`.
    ///
    /// # Safety
    /// `copy` must be null or point to `bytes` writable bytes.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4perf_fight_move_unpatch_copy(
        source: *const c_void,
        copy: *mut u8,
        bytes: usize,
    ) {
        if copy.is_null() || bytes == 0 {
            return;
        }
        // SAFETY: Caller (`core/gate/view.h` `fp_patch_view`) passes a writable `bytes`-byte buffer.
        let slice = unsafe { core::slice::from_raw_parts_mut(copy, bytes) };
        engine::perf::fight_move::unpatch_copy(x4::Address::new(source as usize), slice);
    }

    /// `fight_move`'s jumps in (`on`) or out again on the image test's copy of X4 (0: all held).
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_fight_move_image_test(on: c_int) -> u32 {
        engine::perf::fight_move::image_test(on != 0)
    }

    /// `pose_guard` in, X4's bytes read through it, a fault inside its lock, and out again on the image test's copy of
    /// X4 (0: all held).
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pose_guard_image_test() -> u32 {
        engine::perf::pose_guard::image_test()
    }

    /// A save's helpers want to begin (`on`; 1: `pose_guard`'s lock on the players' places is in), or have ended.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pose_guard_save_lanes(on: c_int) -> c_int {
        c_int::from(engine::perf::pose_guard::save_lanes(on != 0))
    }

    /// One of `pose_guard`'s entry jumps stands inside `[source, source + bytes)`.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_pose_guard_overlaps(source: *const c_void, bytes: usize) -> c_int {
        c_int::from(engine::perf::pose_guard::overlaps(x4::Address::new(source as usize), bytes))
    }

    /// Undo `pose_guard`'s entry jumps inside `copy[..bytes]` read from `source`.
    ///
    /// # Safety
    /// `copy` must be null or point to `bytes` writable bytes.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4perf_pose_guard_unpatch_copy(
        source: *const c_void,
        copy: *mut u8,
        bytes: usize,
    ) {
        if copy.is_null() || bytes == 0 {
            return;
        }
        // SAFETY: Caller (`core/gate/view.h` `fp_patch_view`) passes a writable `bytes`-byte buffer.
        let slice = unsafe { core::slice::from_raw_parts_mut(copy, bytes) };
        engine::perf::pose_guard::unpatch_copy(x4::Address::new(source as usize), slice);
    }

    /// The door of `company_accounts`' refund stands inside `[source, source + bytes)`.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub extern "C" fn x4perf_refund_overlaps(source: *const c_void, bytes: usize) -> c_int {
        c_int::from(engine::players::factions::company_accounts::overlaps(
            x4::Address::new(source as usize),
            bytes,
        ))
    }

    /// Undo the refund's door inside `copy[..bytes]` read from `source`.
    ///
    /// # Safety
    /// `copy` must be null or point to `bytes` writable bytes.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4perf_refund_unpatch_copy(source: *const c_void, copy: *mut u8, bytes: usize) {
        if copy.is_null() || bytes == 0 {
            return;
        }
        // SAFETY: Caller (`core/gate/view.h` `fp_patch_view`) passes a writable `bytes`-byte buffer.
        let slice = unsafe { core::slice::from_raw_parts_mut(copy, bytes) };
        engine::players::factions::company_accounts::unpatch_copy(x4::Address::new(source as usize), slice);
    }

    /// Undo any live `camera_guard` entry jump inside `copy[..bytes]` read from `source`.
    ///
    /// # Safety
    /// `copy` must be null or point to `bytes` writable bytes.
    #[cfg(feature = "engine")]
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn x4perf_camera_guard_unpatch_copy(
        source: *const c_void,
        copy: *mut u8,
        bytes: usize,
    ) {
        if copy.is_null() || bytes == 0 {
            return;
        }
        // SAFETY: Caller (`core/gate/view.h` `fp_patch_view`) passes a writable `bytes`-byte buffer.
        let slice = unsafe { core::slice::from_raw_parts_mut(copy, bytes) };
        engine::perf::camera_guard::unpatch_copy(x4::Address::new(source as usize), slice);
    }
}

/// A panic ends the process at once, as a failed C assert does: no unwinding into X4's frames. __fastfail
/// (int 0x29) with FAST_FAIL_FATAL_APP_EXIT on Windows; `ud2` trap on non-Windows targets.
#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    #[cfg(windows)]
    {
        const FAST_FAIL_FATAL_APP_EXIT: u32 = 7;
        // SAFETY: int 0x29 never returns.
        unsafe { core::arch::asm!("int 0x29", in("ecx") FAST_FAIL_FATAL_APP_EXIT, options(noreturn)) }
    }
    #[cfg(not(windows))]
    {
        // SAFETY: ud2 traps unconditionally and never returns.
        unsafe { core::arch::asm!("ud2", options(noreturn)) }
    }
}

/// Stub EH personality for `no_std` `panic = "abort"` on non-Windows targets where prebuilt `libcore` `.eh_frame`
/// metadata references `DW.ref.rust_eh_personality`; never invoked because unwinding is disabled.
#[cfg(all(not(windows), not(test)))]
#[unsafe(no_mangle)]
pub extern "C" fn rust_eh_personality() {}

/// LLVM's MSVC target references this marker whenever floating point is used; the MSVC CRT defines it, MinGW does not.
#[cfg(all(windows, not(test)))]
#[unsafe(no_mangle)]
#[used]
pub static _fltused: i32 = 0;

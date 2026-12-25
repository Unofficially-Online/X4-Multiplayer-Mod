//! What the C unit sees of join passes while C code still reads it (tools/dev/rust_shell.py), and what join passes
//! takes from its C neighbours: mass traffic's two passes, the pilot slots, the view points, the region camera, the
//! travel snapshot, the gate.
use x4::Address;
use x4::c::*;
use x4::data::{mass_traffic_update_task, region_manager};
use x4::state::CText;
use x4::thread::Handle;

use super::state::STATE;
use super::{admission_arm, kicks_apply, lua_export, passes_apply, status_write};

/// The admission's extra write (C's `void (*)(void)`).
pub type ExtraFn = extern "C" fn();

/// The traffic pass (mt_traffic) for the pass imports.
pub const PASS_TRAFFIC: i32 = 0;
/// The region pass (mt_region) for the pass imports.
pub const PASS_REGION: i32 = 1;
/// A joined pass (mass traffic's MT_SYNC).
pub const PASS_SYNC: i32 = 1;
/// Milliseconds the passes' waits allow (mass traffic's MT_TIMEOUT_MS).
pub const PASS_TIMEOUT_MS: u32 = 60_000;

/// SetEvent on an X4 pass thread's wake event (C's SetEvent(wake)).
pub fn set_wake(event: Address) {
    if let Some(handle) = Handle::from_raw(event.as_c().cast()) {
        handle.set();
    }
}

/// jpass_status for C: C's snprintf needs a buffer when the capacity is not 0.
fn status_c(out: *mut c_char, capacity: usize) -> c_int {
    assert!(!out.is_null() || capacity == 0, "jpass_status: out");
    let mut row = x4::Row::begin_c(out, capacity);
    status_write::write_status(&mut row)
}

x4::c_api! {
    module "session/join/join_passes" prefix x4jps;
    state {
        jpass_armed: c_int = STATE.armed;
        jpass_done: c_int = STATE.done;
        jpass_why: CText = STATE.why;
        jpass_wait_us: u64 = STATE.wait_us;
        jpass_kicks: u64 = STATE.kicks;
        jpass_steps: u64 = STATE.steps;
        jadmit_extra: Option<extern "C" fn()> = STATE.extra;
    }
    functions {
        fn jpass_kick_traffic() = kicks_apply::kick_traffic();
        fn jpass_kick_region() = kicks_apply::kick_region();
        fn jpass_admit(t: u64) -> c_int = flag(passes_apply::admit(t));
        fn jadmit_dispatch(t: u64) -> c_int = flag(passes_apply::dispatch(t));
        fn jpass_arm() -> c_int = flag(admission_arm::arm());
        fn jpass_status(out: *mut c_char, capacity: usize) -> c_int = status_c(out, capacity);
    }
    lua {
        lua_join_passes_admit = lua_export::join_passes_admit;
        lua_join_passes_status = lua_export::join_passes_status;
    }
    imports {
        fn issued_tick() -> u64 = "stats.issued";
        fn main_thread() -> u32 = "main_thread";
        fn accept_ui() -> c_int = "accept_ui()";
        fn set_admit_passes() = "(void)(join_admit_passes = jadmit_dispatch)";
        fn mass_traffic_active() -> i32 = "InterlockedCompareExchange(&mt_active, 0, 0)";
        fn pass_mode(region: i32) -> c_int = "(region ? &mt_region : &mt_traffic)->mode";
        fn pass_timeout_ms(region: i32) -> c_uint = "(region ? &mt_region : &mt_traffic)->timeout_ms";
        fn pass_task(region: i32) -> Address = "mt_task(region ? &mt_region : &mt_traffic)";
        fn pass_ready(region: i32, task: Address) -> c_int = "mt_ready(region ? &mt_region : &mt_traffic, task)";
        fn pass_rng_point(region: i32, tick: u64) -> c_int = "mt_rng_point(region ? &mt_region : &mt_traffic, tick)";
        fn pass_stride() -> c_uint = "mt_stride";
        fn worker_parked() -> c_int = "mt_worker_parked()";
        fn mass_traffic_join(tick: u64, timeout_ms: c_uint) -> c_int = "mt_join(tick, timeout_ms)";
        fn pilot_armed() -> c_int = "pilot_armed";
        fn pilot_slot_count() -> c_uint = "pilot_slot_count";
        fn own_controller() -> Address = "pilot_player_controller()";
        fn resolve_slot(i: c_uint, find: Address, map: Address, object: Address) =
            "(void)pilot_resolve(&pilot_slots[i], (pilot_find_fn)find, map, object)";
        fn view_installed() -> c_int = "view_installed";
        fn view_lock_ready() -> c_int = "view_lock_ready";
        fn view_lock() -> Address = "(unsigned char *)&view_lock";
        fn view_frame_latch(tick: u64, refresh: c_int) -> c_int = "view_frame_latch(tick, refresh)";
        fn region_camera_installed() -> c_int = "rc_installed";
        fn region_camera_frame_body(tick: u64, full: c_int) -> c_int = "rc_frame_body(tick, full)";
        fn region_camera_join_install(tick: u64) -> c_int = "rc_join_install(tick)";
        fn region_camera_armed_groups() -> c_uint = "rc_armed_groups";
        fn region_camera_installed_groups() -> c_uint = "rc_installed_groups";
        fn rc_pose_latch(worker: c_int, running: c_int) -> c_int = "rc_pose_latch(worker, running)";
        fn travel_snapshot_active() -> i32 = "InterlockedCompareExchange(&tsnap_active, 0, 0)";
        fn travel_read_installed() -> c_int = "tsnap_read_installed";
        fn travel_snapshot_take(manager: Address) -> c_int = "tsnap_take(manager)";
        fn travel_read_swap() -> c_int = "tsnap_swap8(TSNAP_READ_WORD, tsnap_read_original, tsnap_read_patched)";
        fn set_travel_joined() =
            "(void)(tsnap_read_installed = 1, tsnap_idle = 1, tsnap_released = 0, tsnap_stage = \"joined\")";
    }
    constants {
        MT_SYNC = PASS_SYNC;
        MT_TIMEOUT_MS = PASS_TIMEOUT_MS;
        MT_READY = mass_traffic_update_task::READY;
        MT_TASK_LOCK = mass_traffic_update_task::WAKE_LOCK;
        MT_REGION_READY = region_manager::READY;
        MT_REGION_LOCK = region_manager::LOCK_118;
    }
}

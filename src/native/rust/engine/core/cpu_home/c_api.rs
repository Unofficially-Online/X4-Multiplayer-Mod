//! What the C unit sees of CPU home while C code still reads it (tools/dev/rust_shell.py): the state the
//! tests read and write, the pure policy the tests call, arm / tick / restore / status, the Lua methods; the
//! CPU set calls with C's pointers, the heap block as bytes, and what the module asks of the gate.
use x4::Address;
use x4::c::{c_char, c_int, c_uint, flag, get, put, row, slice, slice_mut};
use crate::win_ffi::{c_long, c_ulong};
use x4::thread::Handle;
use x4::{CText, os};

use super::state::STATE;
use super::types::{
    CACHES, Cache, Core, HOLD_MS, InfoFn, MIN_CORES, OWN_MIN_CORES, PIDS, POLL_MS, PROCESSORS, SLOWER_LOOKS,
    SLOWER_PCT, SetFn,
};
use super::{arm_tick, lua_export, policy, processor_read, status_write};

/// A heap block of `length` bytes as a byte slice (os::heap_alloc's block, ours until heap_free).
pub fn heap_bytes(block: Address, length: usize) -> &'static mut [u8] {
    slice_mut(block.as_c(), length)
}

/// GetSystemCpuSetInformation of this process into `buffer`: true when Windows answered.
pub fn cpu_set_information(info: InfoFn, buffer: *mut u8, bytes: u32, length: &mut u32) -> bool {
    info(buffer, bytes, length, os::current_process(), 0) != 0
}

/// SetProcessDefaultCpuSets on this process: `ids`, or none (Windows' default: every processor).
pub fn set_cpu_sets(set: SetFn, ids: Option<&[u32]>) -> bool {
    let (at, n) = ids.map_or((core::ptr::null(), 0), |ids| (ids.as_ptr(), ids.len() as u32));
    set(os::current_process(), at, n) != 0
}

/// SetThreadSelectedCpuSets on `thread`: `ids`, or none.
pub fn set_thread_cpu_sets(set: SetFn, thread: Handle, ids: Option<&[u32]>) -> bool {
    let (at, n) = ids.map_or((core::ptr::null(), 0), |ids| (ids.as_ptr(), ids.len() as u32));
    set(thread, at, n) != 0
}

/// The caller is the UI thread and the gate accepts calls.
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// C's chome_pick for the tests (`next` written only with two caches or more).
fn pick_c(caches: *const Cache, n: c_uint, any: c_int, next: *mut u32) -> c_int {
    let (best, second) = policy::pick(slice(caches, n as usize), any != 0);
    if let Some(second) = second {
        put(next, second);
    }
    best
}

/// C's chome_owner for the tests.
fn owner_c(
    pids: *const c_long,
    busy: *const c_long,
    n: c_uint,
    owner: c_long,
    me: c_long,
    held: c_uint,
    looks: *mut c_uint,
) -> c_long {
    let mut count = get(looks);
    let next = policy::owner(slice(pids, n as usize), slice(busy, n as usize), owner, me, held, &mut count);
    put(looks, count);
    next
}

x4::c_api! {
    module "core/cpu_home" prefix x4chome;
    state {
        chome_all: u64 = STATE.all;
        chome_armed: c_int = STATE.armed;
        chome_role_now: c_int = STATE.role_now;
        chome_core_now: u64 = STATE.core_now;
        chome_base_now: u64 = STATE.base_now;
        chome_polled: u64 = STATE.polled;
        chome_stage: CText = STATE.stage;
    }
    functions {
        fn chome_pick(c: *const Cache, n: c_uint, any: c_int, next: *mut u32) -> c_int =
            pick_c(c, n, any, next);
        fn chome_role(n: c_uint, owner: c_long, me: c_long) -> c_int = policy::role(n, owner, me);
        fn chome_owner(pids: *const c_long, busy: *const c_long, n: c_uint, owner: c_long, me: c_long,
            held_ms: c_uint, looks: *mut c_uint) -> c_long =
            owner_c(pids, busy, n, owner, me, held_ms, looks);
        fn chome_core_pick(c: *const Core, n: c_uint, base: u64, place: c_uint) -> u64 =
            policy::core_pick(slice(c, n as usize), base, place);
        fn chome_ids(mask: u64, out: *mut c_ulong) -> c_ulong =
            processor_read::ids(mask, slice_mut(out, PROCESSORS));
        fn chome_tick() = arm_tick::tick();
        fn chome_arm(home: c_int, own: c_int) -> c_int = flag(arm_tick::arm(home, own));
        fn chome_restore() = arm_tick::restore();
        fn chome_status(out: *mut c_char, capacity: usize) -> c_int =
            row(out, capacity, status_write::status);
    }
    lua {
        lua_cpu_home = lua_export::cpu_home;
        lua_cpu_home_status = lua_export::cpu_home_status;
    }
    imports {
        fn accept_ui_c() -> c_int = "accept_ui()";
        fn issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn render_busy_mean_us() -> i64 = "InterlockedCompareExchange64(&rmid_busy_mean_us, 0, 0)";
    }
    constants {
        CHOME_CACHES = CACHES;
        CHOME_PIDS = PIDS;
        CHOME_MIN_CORES = MIN_CORES;
        CHOME_OWN_MIN_CORES = OWN_MIN_CORES;
        CHOME_POLL_MS = POLL_MS;
        CHOME_SLOWER_PCT = SLOWER_PCT;
        CHOME_SLOWER_LOOKS = SLOWER_LOOKS;
        CHOME_HOLD_MS = HOLD_MS;
    }
    layouts {
        type chome_cache = Cache { mask: mask, bytes: bytes };
        type chome_core = Core { mask: mask, speed: speed };
    }
}

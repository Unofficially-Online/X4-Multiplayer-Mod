//! What the C unit sees of worker layout while C code still reads it (tools/dev/rust_shell.py): the state
//! core/gate.c and the tests read and write (the tests also set X4's three batch functions), the functions they
//! call, the Jolt entry's answer, the Lua methods, and the C this module asks for (accept_ui).
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, row_length, slice_mut};
use crate::win_ffi::c_long;
use x4::data::job_thread_manager::global::INSTANCE as JOB_THREAD_MANAGER;
use x4::data::job_thread_manager::proposed::WORKERS;
use x4::data::path_batch::proposed::function::{CONSTRUCT_LIST, DESTROY_RANGE, VECTOR_RESERVE};
use x4::data::pathing_batch::proposed::MEMBER_COUNT;
use x4::data::pathing_manager::global::INSTANCE as PATHING_MANAGER;
use x4::data::pathing_manager::proposed::pin::CONSTRUCT_LAYOUT;
use x4::data::pathing_manager::{BATCHES, NEW_AGENTS};
use x4::data::x_job_system::proposed::global::MAX_CONCURRENCY_ENTRY;
use x4::data::x_job_system::proposed::pin::XJOB_SYSTEM_GET_MAX_CONCURRENCY;
use x4::hook::Code;
use x4::{Address, Ordering};

use super::batches_apply::apply;
use super::batches_verify::batch_empty;
use super::entry_restore::restore;
use super::layout_compute::compute_layout;
use super::lua_export;
use super::pins_verify::pins_ok;
use super::state::STATE;
use super::status_write::write_status;
use super::step_verify::check;
use super::types::{BATCH_BYTES, MAX, MIN, NEXT, STOP_REASON};
use super::workers_arm::arm;

/// Jolt's GetMaxConcurrency as X4 calls it through the entry (the job system).
pub type ConcurrencyFn = extern "C" fn(*const c_void) -> c_int;

/// The job thread manager's global, as the C macro WLAY_JTM names it.
const JTM_RVA: u32 = JOB_THREAD_MANAGER.rva;
/// The pathing manager's global, as path_determinism's PATH_DET_MANAGER names it.
const MANAGER_RVA: u32 = PATHING_MANAGER.rva;
/// The batch vector reserve's RVA (WLAY_RESERVE).
const RESERVE_RVA: u32 = VECTOR_RESERVE.rva;
/// The batch list constructor's RVA (WLAY_BATCH_CTOR).
const CTOR_RVA: u32 = CONSTRUCT_LIST.rva;
/// The batch range destroy's RVA (WLAY_DESTROY).
const DESTROY_RVA: u32 = DESTROY_RANGE.rva;
/// The constructor's layout block's RVA (WLAY_CTOR_BLOCK).
const CTOR_BLOCK_RVA: u32 = CONSTRUCT_LAYOUT.rva;
/// Jolt's concurrency entry's RVA (WLAY_JOLT_SLOT).
const JOLT_SLOT_RVA: u32 = MAX_CONCURRENCY_ENTRY.rva;
/// GetMaxConcurrency's RVA (WLAY_JOLT_FN).
const JOLT_FN_RVA: u32 = XJOB_SYSTEM_GET_MAX_CONCURRENCY.rva;

/// The gate accepts a Lua call on the UI thread now (gate.c's accept_ui).
pub fn accept_ui() -> bool {
    accept_ui_c() != 0
}

/// Our Jolt entry answer's address, as the entry holds it while armed.
pub fn jolt_code() -> Address {
    Code::of::<ConcurrencyFn>(c_functions::wlay_jolt_concurrency).address()
}

/// X4's reserve (or the test's) of `n` batches in the vector at `vector`.
pub fn reserve(vector: Address, n: u64) {
    STATE.reserve.get().expect("wlay_reserve")(vector.as_c().cast(), n);
}

/// X4's destroy (or the test's) of the batches in [first, last).
pub fn destroy(first: Address, last: Address) {
    STATE.destroy.get().expect("wlay_destroy")(first.as_c().cast(), last.as_c().cast());
}

/// X4's constructor (or the test's) of the agent list of the batch at `element` (the list at its count word).
pub fn construct_list(element: Address) {
    STATE.ctor.get().expect("wlay_ctor")(element.offset(MEMBER_COUNT).as_c().cast(), element.as_c().cast());
}

/// An address C passed (NULL as None).
fn at(pointer: *const u8) -> Option<Address> {
    Some(Address::new(pointer as usize)).filter(|a| !a.is_null())
}

x4::c_api! {
    module "determinism/threads/worker_layout" prefix x4wlay;
    state {
        wlay_reserve: Option<extern "C" fn(*mut c_void, u64)> = STATE.reserve;
        wlay_ctor: Option<extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void> = STATE.ctor;
        wlay_destroy: Option<extern "C" fn(*mut c_void, *mut c_void)> = STATE.destroy;
        wlay_workers: c_uint = STATE.workers;
        wlay_native_workers: c_uint = STATE.native_workers;
        wlay_layout: [c_uint; 2] = STATE.layout;
        wlay_native: [c_uint; 2] = STATE.native;
        wlay_next: [c_uint; 2] = STATE.next;
        wlay_pc: c_uint = STATE.pc;
        wlay_pc_layout: [c_uint; 2] = STATE.pc_layout;
        wlay_pending: Volatile<c_long> = STATE.pending;
        wlay_armed: c_int = STATE.armed;
        wlay_applied: c_int = STATE.applied;
        wlay_jolt: c_int = STATE.jolt;
        wlay_restored: c_int = STATE.restored;
        wlay_pass_at: u64 = STATE.pass_at_tick;
        wlay_pending_agents: u64 = STATE.pending_agents;
        wlay_jolt_value: Volatile<c_int> = STATE.jolt_value;
        wlay_stage: *const c_char = STATE.stage;
    }
    functions {
        fn wlay_split(w: c_uint, out: *mut c_uint) = slice_mut(out, 2).copy_from_slice(&compute_layout(w));
        #[hook] fn wlay_jolt_concurrency(this: *const c_void) -> c_int = {
            let _ = this;
            STATE.jolt_value.load(Ordering::SeqCst)
        };
        fn wlay_pins() -> c_int = flag(pins_ok());
        fn wlay_arm(w: c_uint, pc: c_uint) -> c_int = flag(arm(w, pc));
        fn wlay_batch_empty(batch: *mut u8) -> c_int = flag(at(batch).is_some_and(batch_empty));
        fn wlay_apply(manager: *mut u8) -> c_int = flag(apply(at(manager)));
        fn wlay_check() -> c_int = flag(check());
        fn wlay_restore() = restore();
        fn wlay_status(out: *mut c_char, capacity: usize) -> c_int = row_length(out, capacity, write_status);
    }
    lua {
        lua_worker_layout = lua_export::worker_layout;
        lua_worker_layout_status = lua_export::worker_layout_status;
    }
    imports {
        fn accept_ui_c() -> c_int = "accept_ui()";
    }
    constants {
        WLAY_STOP_REASON = STOP_REASON;
        WLAY_MIN = MIN;
        WLAY_MAX = MAX;
        WLAY_BATCH = BATCH_BYTES;
        WLAY_JTM = JTM_RVA;
        WLAY_JTM_WORKERS = WORKERS;
        WLAY_VECTORS = BATCHES;
        WLAY_NEXT = NEXT;
        WLAY_PENDING = NEW_AGENTS;
        WLAY_RESERVE = RESERVE_RVA;
        WLAY_BATCH_CTOR = CTOR_RVA;
        WLAY_DESTROY = DESTROY_RVA;
        WLAY_CTOR_BLOCK = CTOR_BLOCK_RVA;
        WLAY_JOLT_SLOT = JOLT_SLOT_RVA;
        WLAY_JOLT_FN = JOLT_FN_RVA;
        PATH_DET_MANAGER = MANAGER_RVA;
    }
}

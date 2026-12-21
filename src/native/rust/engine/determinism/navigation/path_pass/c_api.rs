//! What the C unit sees of path pass while C code still reads it (tools/dev/rust_shell.py): its state for the gate
//! and the tests, the pass X4 enters through the page's jump (under its C name), the per-agent steps path_parallel
//! calls, the call site's functions, the status and the Lua method; and the C it asks for: path_parallel's pass,
//! tables and timings (C-owned, path_parallel/state.h), the gate's frame state, the thread freezer.
use core::ffi::{c_char, c_int, c_uint, c_void};

use x4::c::{Volatile, flag, row, slice_mut};
use crate::win_ffi::c_long;
use x4::data::zone::global::{TEMP_PENDING_FLAG, TEMP_PENDING_ZONE};
use x4::data::{event_system, navigation_agent, pathing_manager, thread};
use x4::patch::CodePage;
use x4::thread::Handle;
use x4::{Address, CText};

use super::agent_sync::{agent, stage_enter, stage_leave};
use super::counts_write::{count_of, tail_range};
use super::events_splice::keyed;
use super::lock_take::upgrade;
use super::lua_export;
use super::pass_run::run;
use super::site_switch::{arm, overlaps, owned, page_near, pins, prepare, restore, unpatch_copy};
use super::state::STATE;
use super::status_write::write_status;
use super::types::{
    BATCHES, BATCHES_END, COUNT_AT, ENTRY, EVENTS, Event, Job, LIST_NODE_AGENT, LOCK_EVENT, List,
    MANAGER_LOCK, MAP, MAX_BATCHES, MODEL, NEW_AGENTS, OBJECT, PASS_TIME, PATH_FIRST, STRIDE, Task,
};

/// Base address of path_parallel's task table (C's `ppar_tasks`).
pub fn tasks_table() -> Address {
    tasks_base()
}

/// path_parallel's task `i` in its table (C's `&ppar_tasks[i]`).
pub fn task_at(i: u32) -> Address {
    tasks_base().offset(i as usize * size_of::<Task>())
}

/// path_parallel's batch `b` in its table (C's `&ppar_jobs[b]`).
pub fn job_at(b: u32) -> Address {
    jobs_base().offset(b as usize * size_of::<Job>())
}

/// path_parallel's tasks this pass (C's ppar_ntasks).
pub fn task_count() -> u32 {
    task_count_c()
}

/// path_parallel's batches this pass (C's ppar_pass_batches).
pub fn pass_batches() -> u32 {
    pass_batches_c()
}

/// path_parallel's batches this pass set (step 2's record).
pub fn set_pass_batches(n: u32) {
    set_pass_batches_c(n);
}

/// The pass being run is this module's: its manager (C's ppass_manager, path_parallel/state.h; null: not ours).
pub fn manager() -> Address {
    manager_c()
}

/// The manager of the pass being run set (null after it).
pub fn set_manager(manager: Address) {
    set_manager_c(manager);
}

/// A failure of path_parallel's pass at `stage` (C's ppar_fail).
pub fn fail(stage: &'static core::ffi::CStr) {
    fail_c(CText::of(stage));
}

/// The calling thread's X4 thread block (or a test's; null: none).
pub fn tls_here() -> Address {
    tls_here_c()
}

/// A test stands in for the thread blocks.
pub fn tls_overridden() -> bool {
    tls_overridden_c() != 0
}

/// The agent is in path_parallel's map this pass.
pub fn map_has(agent: Address) -> bool {
    map_has_c(agent) != 0
}

/// path_parallel is on for this step.
pub fn ppar_on() -> bool {
    ppar_on_c() != 0
}

/// path_parallel's tables are there (made at the first ask).
pub fn ppar_tables() -> bool {
    ppar_tables_c() != 0
}

/// path_parallel is installed.
pub fn ppar_installed() -> bool {
    ppar_installed_c() != 0
}

/// path_parallel's pass with this module's manager set; true: it ran (the write lock held).
pub fn ppar_pass(manager: Address) -> bool {
    ppar_pass_c(manager) != 0
}

/// The thread freezer (portable math's kept C): every other thread suspended and the page-protection lock held.
pub fn freeze() -> bool {
    freeze_c() != 0
}

/// The frozen threads resumed and the lock left.
pub fn thaw() {
    thaw_c();
}

/// The number of threads the freezer holds.
pub fn frozen_count() -> usize {
    frozen_count_c() as usize
}

/// Frozen thread `i`'s handle.
pub fn frozen_thread(i: usize) -> Option<Handle> {
    Handle::from_raw(frozen_thread_c(i as c_uint))
}

/// The patch view over a C copy: nothing touched unless the view covers it.
fn unpatch_copy_c(source: *const c_void, copy: *mut c_void, bytes: usize) {
    unpatch_copy(source as usize, bytes, || slice_mut(copy.cast::<u8>(), bytes));
}

/// The page near the call (C's ppass_page_near: `unsigned char *`, null when none).
fn page_near_c() -> *mut u8 {
    page_near().map_or(core::ptr::null_mut(), CodePage::as_c)
}

/// A stage's result as C's saved word: the thread's time into `saved` (C's ppass_stage_enter).
fn stage_enter_c(saved: *mut u64) -> c_int {
    flag(stage_enter(Address::new(saved as usize)))
}

x4::c_api! {
    module "determinism/navigation/path_pass" prefix x4ppass;
    state {
        ppass_mode: c_int = STATE.mode;
        ppass_installed: c_int = STATE.installed;
        ppass_restored: c_int = STATE.restored;
        ppass_from: u64 = STATE.from;
        ppass_page: Option<CodePage<4096>> = STATE.page;
        ppass_original: [u8; 5] = STATE.original;
        ppass_patched: [u8; 5] = STATE.patched;
        ppass_any: Volatile<c_long> = STATE.any;
        ppass_stage: CText = STATE.stage;
        ppass_wrong: Volatile<c_long> = STATE.wrong;
        ppass_time: f64 = STATE.time;
        ppass_own: u64 = STATE.counts.own;
        ppass_moved: u64 = STATE.counts.moved;
        ppass_sizes: u64 = STATE.counts.sizes;
        ppass_slot: u64 = STATE.counts.slot;
        ppass_walk: u64 = STATE.counts.walk;
        ppass_outside: u64 = STATE.counts.outside;
        ppass_events_sum: u64 = STATE.counts.events_sum;
        ppass_new: u64 = STATE.counts.new;
        ppass_sum_head_us: u64 = STATE.counts.sum_head_us;
        ppass_checks: u64 = STATE.counts.checks;
        ppass_check_set: u64 = STATE.counts.check_set;
        ppass_check_key: u64 = STATE.counts.check_key;
        ppass_check_tail: u64 = STATE.counts.check_tail;
        ppass_agent_override: Option<extern "C" fn(*mut c_void, *mut c_void)> = STATE.tests.agent;
        ppass_runpass_override: Option<extern "C" fn(*mut c_void)> = STATE.tests.run_pass;
        ppass_assign_override: Option<extern "C" fn(*mut c_void, *mut c_void)> = STATE.tests.assign;
        ppass_clear_override: Option<extern "C" fn(*mut c_void)> = STATE.tests.clear;
        ppass_bank_override: *mut u32 = STATE.tests.bank;
    }
    functions {
        #[hook] fn ppass_run(manager: *mut u8) = run(Address::new(manager as usize));
        fn ppass_agent(k: *mut Task) = agent(Address::new(k as usize));
        fn ppass_stage_enter(saved: *mut u64) -> c_int = stage_enter_c(saved);
        fn ppass_stage_leave(saved: u64) = stage_leave(saved);
        fn ppass_keyed(fault: c_int) -> c_int = flag(keyed(fault != 0));
        fn ppass_tail_range(lo: u32, hi: u32) -> c_int = flag(tail_range(lo, hi));
        fn ppass_upgrade(l: *mut u8) = upgrade(Address::new(l as usize));
        fn ppass_count_of(agent: *const u8) -> u64 = count_of(Address::new(agent as usize));
        fn ppass_pins() -> c_int = flag(pins());
        fn ppass_page_near() -> *mut u8 = page_near_c();
        fn ppass_prepare() -> c_int = flag(prepare());
        fn ppass_owned() -> c_int = flag(owned());
        fn ppass_restore() = restore();
        fn ppass_arm(mode: c_int) -> c_int = flag(arm(mode));
        fn ppass_overlaps(source: *const c_void, bytes: usize) -> c_int = flag(overlaps(source as usize, bytes));
        fn ppass_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy_c(source, copy, bytes);
        fn ppass_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, write_status);
    }
    lua {
        lua_path_pass_status = lua_export::path_pass_status;
    }
    imports {
        fn stats_active() -> c_int = "stats.active";
        fn stats_issued() -> u64 = "stats.issued";
        fn ui_thread() -> u32 = "ui_thread";
        fn boot_phase() -> c_int = "boot_phase";
        fn boot_mode() -> c_int = "boot_mode";
        fn accept_ui() -> c_int = "accept_ui()";
        fn run_entry() -> Address = "(unsigned char *)(void *)ppass_run";
        fn ppar_installed_c() -> c_int = "ppar_installed";
        fn ppar_on_c() -> c_int = "ppar_on()";
        fn ppar_tables_c() -> c_int = "ppar_tables()";
        fn ppar_pass_c(manager: Address) -> c_int = "ppar_pass(manager)";
        fn fail_c(stage: CText) = "ppar_fail(stage)";
        fn tls_here_c() -> Address = "ppar_tls_here()";
        fn tls_overridden_c() -> c_int = "(ppar_tls_override != NULL)";
        fn map_has_c(agent: Address) -> c_int = "({ uint32_t task; ppar_map_get(agent, &task); })";
        fn tasks_base() -> Address = "(unsigned char *)ppar_tasks";
        fn jobs_base() -> Address = "(unsigned char *)ppar_jobs";
        fn task_count_c() -> u32 = "ppar_ntasks";
        fn pass_batches_c() -> c_uint = "ppar_pass_batches";
        fn set_pass_batches_c(n: c_uint) -> c_uint = "(ppar_pass_batches = n)";
        fn last_walk_us() -> u64 = "ppar_last_walk_us";
        fn queue_dirty() -> c_long = "InterlockedExchange((volatile LONG *)X4P(PPAR_CMDQ_DIRTY), 1)";
        fn manager_c() -> Address = "ppass_manager";
        fn set_manager_c(manager: Address) -> Address = "(ppass_manager = manager)";
        fn tail_us() -> u64 = "ppass_tail_us";
        fn sum_tail_us() -> u64 = "ppass_sum_tail_us";
        fn freeze_c() -> c_int = "pmath_freeze()";
        fn thaw_c() -> c_int = "(pmath_thaw(), 0)";
        fn frozen_count_c() -> c_uint = "pmath_frozen_count";
        fn frozen_thread_c(i: c_uint) -> *mut c_void = "pmath_frozen[i]";
    }
    constants {
        PPASS_CALL = pathing_manager::site::RUN_CALL_RUN_PASS.rva;
        PPASS_RUNPASS = pathing_manager::function::RUN_PASS.rva;
        PPASS_SYNC_AGENT = navigation_agent::function::QUEUE_WAYPOINT_EVENTS.rva;
        PPASS_ASSIGN = pathing_manager::proposed::function::ASSIGN_AGENT_TO_BATCH.rva;
        PPASS_LIST_CLEAR = pathing_manager::function::CLEAR_LIST.rva;
        PPASS_TLS_INIT = thread::rva::STATE_INIT;
        PPASS_WRITE_BANK = pathing_manager::global::STATE_BUFFER_INDEX_WRITE.rva;
        PPASS_SLOT = TEMP_PENDING_FLAG.rva;
        PPASS_SLOT_ZONE = TEMP_PENDING_ZONE.rva;
        PPASS_M_LOCK = MANAGER_LOCK;
        PPASS_M_MAP = MAP;
        PPASS_M_NEW = NEW_AGENTS;
        PPASS_MODEL = MODEL;
        PPASS_STRIDE = STRIDE;
        PPASS_COUNT_AT = COUNT_AT;
        PPASS_ENTRY = ENTRY;
        PPASS_EVENTS = EVENTS;
        PPAR_MAX_BATCHES = MAX_BATCHES;
        PPAR_OBJECT = OBJECT;
        PPAR_M_TIME = PASS_TIME;
        PPAR_CMDQ = event_system::global::COMMAND_QUEUE.rva;
        PPAR_CMDQ_LOCK = event_system::global::COMMAND_QUEUE_LOCK.rva;
        X4_OFF_RW_LOCK_EVENT = LOCK_EVENT;
        X4_OFF_PATHING_LIST_NODE_AGENT = LIST_NODE_AGENT;
        X4_OFF_NAVIGATION_AGENT_PATH_FIRST = PATH_FIRST;
        X4_OFF_PATHING_MANAGER_BATCHES = BATCHES;
        X4_OFF_PATHING_MANAGER_BATCHES_END = BATCHES_END;
        X4_OFF_PATHING_MANAGER_PASS_TIME = PASS_TIME;
    }
    layouts {
        type ppar_list = List { head: head, size: size };
        type ppar_task = Task {
            agent: agent, node: node, list: list, next: next, batch: batch, cheap: cheap, mapped: mapped
        };
        type ppar_job = Job {
            batch: batch, start: start, cursor_after: cursor_after, members: members, hash: hash, chain: chain,
            first: first, count: count, unmapped_first: unmapped_first, ordinal: ordinal, third: third
        };
    }
}

/// The events table's record is C's 16 bytes.
const _: () = assert!(size_of::<Event>() == 16);

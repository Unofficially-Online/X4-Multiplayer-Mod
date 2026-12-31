//! What the C unit sees of path parallel while C code still reads it (tools/dev/rust_shell.py): its state for
//! the gate, path_pass, path_stamp and the tests; the tables, timing,
//! keyed turns, record, patch, checks, status rows, walk, groups and pass; the Lua methods; and the C it asks
//! for: the wait's and the helper's entries as C sees them, the modules it needs armed, path_lean's mode, path_stamp's and path_pass's arming, the
//! census record prefix.
use core::ffi::{c_char, c_int, c_uint, c_void};

use crate::win_ffi::{c_long, c_ulong};
use x4::c::{LargeInteger, Volatile, flag, row, slice_mut};
use x4::patch::OwnPage;
use x4::{Address, CText};

use super::batch_record::record;
use super::deal_write::deal_write;
use super::groups_run::{helper, token_take, work};
use super::keyed_turns::{alt_now, by_key, keyed_cheap, period, rank_order};
use super::keys_stage::{keys_work, tail_work};
use super::lists_walk::walk_lists;
use super::lua_export;
use super::map_find::{find, map_get};
use super::pass_drive::{pass, wait};
use super::site_patch::{check, overlaps, owned, page_near, pins, prepare, restore, swap8, unpatch_copy};
use super::state::STATE;
use super::status_write::{keyed_status, write_status};
use super::tables_make::{fail, on, tables, tls_here, us};
use super::types::{
    ALTS, Group, Job, KEY_CHUNK, KEYED_MAX, KIND1_KEPT, LOOK, List, MAP, MAX_BATCHES, MAX_HELPERS, MAX_TASKS,
    Node, ORDER_FORWARD, ORDER_REVERSE, ORDER_SIZE, PAGE_SIZE, PAYLOAD, PHASE_GROUPS, PHASE_KEYS, PHASE_TAIL,
    Rank, STOP_REASON, Slot, TOKENS, TRAVEL_DOMAIN, Task, Token, WAIT_IAT, WAIT_WORD,
};
use super::update_replay::{barrier, readers_enter, readers_leave, run_inline, splice_all, walk_check};
use super::walk_finish::{make_schedule, walk_finish};

/// C's qsort comparator of two ranks (C's ppar_rank_cmp).
fn rank_cmp_c(a: *const c_void, b: *const c_void) -> c_int {
    let x = Address::new(a as usize).load_plain::<Rank>();
    let y = Address::new(b as usize).load_plain::<Rank>();
    rank_order(&x, &y)
}

/// The keyed part into C's buffer; its length (C's size_t).
fn keyed_status_c(out: *mut c_char, capacity: usize) -> usize {
    keyed_status(slice_mut(out.cast::<u8>(), capacity)) as usize
}

/// The patch view over a C copy: nothing touched unless the view covers it.
fn unpatch_copy_c(source: *const c_void, copy: *mut c_void, bytes: usize) {
    unpatch_copy(source as usize, bytes, || slice_mut(copy.cast::<u8>(), bytes));
}

/// The agent's task into `*task` when the map holds it (C's ppar_map_get).
fn map_get_c(agent: *const u8, task: *mut u32) -> c_int {
    match map_get(agent as usize) {
        Some(found) => {
            Address::new(task as usize).store_plain::<u32>(found);
            1
        }
        None => 0,
    }
}

/// A page near the wait (C's ppar_page_near: `unsigned char *`, null when none).
fn page_near_c() -> *mut u8 {
    page_near().map_or(core::ptr::null_mut(), OwnPage::as_c)
}

x4::c_api! {
    module "determinism/navigation/path_parallel" prefix x4ppar;
    state {
        ppar_active: Volatile<c_long> = STATE.active;
        ppar_installed: c_int = STATE.installed;
        ppar_restored: c_int = STATE.restored;
        ppar_wait_installed: c_int = STATE.wait_installed;
        ppar_order: c_int = STATE.order;
        ppar_pass_open: c_int = STATE.pass_open;
        ppar_helpers: c_uint = STATE.helpers;
        ppar_count: c_uint = STATE.count;
        ppar_pass_batches: c_uint = STATE.pass_batches;
        ppar_page: Option<OwnPage<4096>> = STATE.page;
        ppar_wait_original: u64 = STATE.wait_original;
        ppar_wait_patched: u64 = STATE.wait_patched;
        ppar_keyed: c_uint = STATE.keyed;
        ppar_now: c_uint = STATE.now;
        ppar_alt: [c_uint; 4] = STATE.alt;
        ppar_alts: c_uint = STATE.alts;
        ppar_alt_every: c_uint = STATE.alt_every;
        ppar_deal_every: c_uint = STATE.deal_every;
        ppar_jobs: [Job; 64] = STATE.jobs;
        ppar_ntasks: u32 = STATE.ntasks;
        ppar_ngroups: u32 = STATE.ngroups;
        ppar_map_epoch: u32 = STATE.map_epoch;
        ppar_map_mask: u32 = STATE.map_mask;
        ppar_dt: f32 = STATE.dt;
        ppar_time: f64 = STATE.time;
        ppar_tasks: *mut Task = STATE.tables.tasks;
        ppar_task_heads: *mut Node = STATE.tables.task_heads;
        ppar_parent: *mut u32 = STATE.tables.parent;
        ppar_root_group: *mut u32 = STATE.tables.root_group;
        ppar_schedule: *mut u32 = STATE.tables.schedule;
        ppar_groups: *mut Group = STATE.tables.groups;
        ppar_map: *mut Slot = STATE.tables.map;
        ppar_ids: *mut u64 = STATE.tables.ids;
        ppar_leaders: *mut *mut u8 = STATE.tables.leaders;
        ppar_ranks: *mut Rank = STATE.tables.ranks;
        ppar_klass: *mut u32 = STATE.tables.klass;
        ppar_tokens: [Token; 9] = STATE.tokens;
        ppar_payload: [u8; 160] = STATE.payload;
        ppar_failures: Volatile<i64> = STATE.counters.failures;
        ppar_helper_starts: Volatile<i64> = STATE.counters.helper_starts;
        ppar_helper_late: Volatile<i64> = STATE.counters.helper_late;
        ppar_helper_groups: Volatile<i64> = STATE.counters.helper_groups;
        ppar_own_groups: Volatile<i64> = STATE.counters.own_groups;
        ppar_queue_refused: Volatile<i64> = STATE.counters.queue_refused;
        ppar_job_us_acc: Volatile<i64> = STATE.counters.job_us_acc;
        ppar_hints: Volatile<i64> = STATE.counters.hints;
        ppar_passes: u64 = STATE.timings.passes;
        ppar_batches: u64 = STATE.timings.batches;
        ppar_last_pass_us: u64 = STATE.timings.last_pass_us;
        ppar_last_job_us: u64 = STATE.timings.last_job_us;
        ppar_last_walk_us: u64 = STATE.timings.last_walk_us;
        ppar_last_splice_us: u64 = STATE.timings.last_splice_us;
        ppar_last_wait_us: u64 = STATE.timings.last_wait_us;
        ppar_sum_pass_us: u64 = STATE.timings.sum_pass_us;
        ppar_sum_job_us: u64 = STATE.timings.sum_job_us;
        ppar_sum_walk_us: u64 = STATE.timings.sum_walk_us;
        ppar_sum_splice_us: u64 = STATE.timings.sum_splice_us;
        ppar_sum_wait_us: u64 = STATE.timings.sum_wait_us;
        ppar_max_pass_us: u64 = STATE.timings.max_pass_us;
        ppar_last_lists_us: u64 = STATE.timings.last_lists_us;
        ppar_last_keys_us: u64 = STATE.timings.last_keys_us;
        ppar_last_groups_us: u64 = STATE.timings.last_groups_us;
        ppar_sum_lists_us: u64 = STATE.timings.sum_lists_us;
        ppar_sum_keys_us: u64 = STATE.timings.sum_keys_us;
        ppar_sum_groups_us: u64 = STATE.timings.sum_groups_us;
        ppar_last_hash: u64 = STATE.timings.last_hash;
        ppar_last_unmapped: u64 = STATE.timings.last_unmapped;
        ppar_last_members: u64 = STATE.timings.last_members;
        ppar_last_joined: u64 = STATE.timings.last_joined;
        ppar_last_tick: u64 = STATE.timings.last_tick;
        ppar_last_groups: u32 = STATE.timings.last_groups;
        ppar_last_largest: u32 = STATE.timings.last_largest;
        ppar_last_helpers: c_uint = STATE.timings.last_helpers;
        ppar_no_token: c_uint = STATE.timings.no_token;
        ppar_inline_passes: u64 = STATE.timings.inline_passes;
        ppar_alt_passes: [u64; 4] = STATE.timings.alt_passes;
        ppar_alt_us: [u64; 4] = STATE.timings.alt_us;
        ppar_alt_max: [u64; 4] = STATE.timings.alt_max;
        ppar_alt_full: [u64; 4] = STATE.timings.alt_full;
        ppar_turn_us: [u64; 16] = STATE.timings.turn_us;
        ppar_turn_full: [u32; 16] = STATE.timings.turn_full;
        ppar_last_full: u32 = STATE.timings.last_full;
        ppar_spliced: u32 = STATE.timings.spliced;
        ppar_stage: CText = STATE.stage;
        ppar_key_chunk: c_uint = STATE.key_chunk;
        ppar_agent_override: Option<extern "C" fn(*mut c_void, *mut c_void, f32, f64, u8)> =
            STATE.tests.agent;
        ppar_tls_override: Option<extern "C" fn() -> *mut u8> = STATE.tests.tls;
        ppar_queue_override:
            Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, c_uint, c_uint) -> c_int> =
            STATE.tests.queue;
        ppar_identity_override: Option<extern "C" fn(*const u8) -> u64> = STATE.tests.identity;
        ppar_update_override: Option<extern "C" fn(*mut c_void, *mut c_void, *mut c_void, u8)> =
            STATE.tests.update;
    }
    functions {
        fn ppar_on() -> c_int = flag(on());
        fn ppar_us(from: LargeInteger, to: LargeInteger) -> u64 = us(from.0, to.0);
        fn ppar_fail(stage: CText) = fail(stage);
        fn ppar_tls_here() -> *mut u8 = tls_here().as_c();
        fn ppar_tables() -> c_int = flag(tables());
        fn ppar_rank_cmp(a: *const c_void, b: *const c_void) -> c_int = rank_cmp_c(a, b);
        fn ppar_alt_now() -> c_uint = alt_now();
        fn ppar_period() -> c_uint = period();
        fn ppar_keyed_cheap(id: u64, flag: u8) -> u8 = keyed_cheap(id, flag);
        fn ppar_by_key(head: u32) -> u32 = by_key(head);
        fn ppar_deal_write() = deal_write();
        fn ppar_record(payload: *mut c_void) -> c_int = flag(record(Address::new(payload as usize)));
        fn ppar_page_near() -> *mut u8 = page_near_c();
        fn ppar_swap8(site: c_uint, expected: u64, value: u64) -> c_int = flag(swap8(site, expected, value));
        fn ppar_overlaps(source: *const c_void, bytes: usize) -> c_int =
            flag(overlaps(source as usize, bytes));
        fn ppar_unpatch_copy(source: *const c_void, copy: *mut c_void, bytes: usize) =
            unpatch_copy_c(source, copy, bytes);
        fn ppar_pins() -> c_int = flag(pins());
        fn ppar_owned() -> c_int = flag(owned());
        fn ppar_check() -> c_int = flag(check());
        fn ppar_restore() = restore();
        // The picture's two calls from modules still built from C (core/gate's path release, render_midstep's
        // present mark); the Rust gate and Rust render_midstep call the same functions themselves.
        fn ppar_picture_wait() = crate::perf::background::parked_picture::before_wait();
        fn ppar_picture_presented() = crate::perf::picture::presented();
        // X4MP_PIPE_PATH (perf/pipe_path): what core/gate's path_release and finish call.
        fn ppar_pipe_before() = crate::perf::pipe_path::before_release();
        fn ppar_pipe_begin(manager: *mut u8) -> c_int =
            flag(crate::perf::pipe_path::begin(Address::new(manager as usize)));
        fn ppar_pipe_plain(manager: *mut u8, done: *mut c_void, ms: c_ulong) -> c_int =
            crate::perf::pipe_path::plain(Address::new(manager as usize), x4::thread::Handle::from_raw(done), ms);
        fn ppar_pipe_rest(manager: *mut u8) -> c_int =
            crate::perf::pipe_path::rest(Address::new(manager as usize));
        fn ppar_pipe_joined() = crate::perf::pipe_path::joined();
        // X4MP_V4_RADAR (perf/v3_scripts/radar): whether the radar is joined behind the scripts; its join is made.
        fn ppar_pipe_radar() -> c_int = flag(crate::perf::pipe_path::radar_late());
        fn ppar_radar_joined() = crate::perf::v3_scripts::radar_joined();
        fn ppar_pipe_stop() = crate::perf::pipe_path::stop();
        // X4MP_PATH_EARLY (perf/pipe_path/early): this step's pass was made at the end of the last one.
        fn ppar_early_taken() -> c_int = flag(crate::perf::pipe_path::early::taken());
        // UI helper & own_ui bridge from C ui_replay (modules.txt builds ui_replay from C by default).
        fn ppar_ui_thread_install() = crate::presentation::ui::replay::ui_replay::ui_thread::install();
        fn ppar_ui_thread_restore() = crate::presentation::ui::replay::ui_replay::ui_thread::restore();
        fn ppar_ui_thread_pass(tick: u64) = crate::presentation::ui::replay::ui_replay::ui_thread::pass(tick);
        fn ppar_ui_thread_move(self_: *mut c_void) -> c_int =
            flag(crate::presentation::ui::replay::ui_replay::ui_thread::c_move(Address::new(self_ as usize)));
        fn ppar_prepare(page: *mut u8) -> c_int = flag(prepare(OwnPage::from_c(page)));
        fn ppar_keyed_status(out: *mut c_char, capacity: usize) -> usize = keyed_status_c(out, capacity);
        fn ppar_status(out: *mut c_char, capacity: usize) -> c_int = row(out, capacity, write_status);
        fn ppar_walk_lists() -> c_int = flag(walk_lists());
        fn ppar_keys_work(t: *mut Token) = keys_work(Address::new(t as usize));
        fn ppar_tail_work(t: *mut Token) = tail_work(Address::new(t as usize));
        fn ppar_walk_finish() -> c_int = flag(walk_finish());
        fn ppar_make_schedule(order: c_int) = make_schedule(order);
        fn ppar_find(i: u32) -> u32 = find(i);
        fn ppar_map_get(agent: *const u8, task: *mut u32) -> c_int = map_get_c(agent, task);
        fn ppar_work(t: *mut Token) -> c_uint = work(Address::new(t as usize));
        fn ppar_helper(arg: *mut c_void) = helper(Address::new(arg as usize));
        fn ppar_token_take() -> *mut Token = token_take().as_c().cast();
        fn ppar_splice_all() = splice_all();
        fn ppar_walk_check() -> c_int = flag(walk_check());
        fn ppar_readers_enter() = readers_enter();
        fn ppar_readers_leave() = readers_leave();
        fn ppar_barrier(manager: *mut u8, batches: c_uint) = barrier(Address::new(manager as usize), batches);
        fn ppar_run_inline(manager: *mut u8, n: c_uint) = run_inline(Address::new(manager as usize), n);
        fn ppar_pass(manager: *mut u8) -> c_int = flag(pass(Address::new(manager as usize)));
        fn ppar_wait(handle: *mut c_void, milliseconds: c_ulong) -> c_ulong = wait(handle, milliseconds);
    }
    lua {
        lua_path_parallel = lua_export::path_parallel;
        lua_path_keyed = lua_export::path_keyed;
        lua_path_parallel_status = lua_export::path_parallel_status;
    }
    imports {
        fn wait_entry() -> Address = "(unsigned char *)(void *)ppar_wait";
        fn ppass_owned() -> c_int = "ppass_owned()";
        fn gate_finish(reason: c_uint) = "finish(reason)";
        fn pipe_token(manager: Address) -> c_int = "path_pipe_token(manager)";
        fn pipe_join(manager: Address, stopping: c_int) -> c_int = "path_pipe_join(manager, stopping)";
        fn pipe_post(manager: Address) = "path_pipe_post(manager)";
        fn pipe_radar() = "path_pipe_radar()";
        fn radar_joins() -> c_int = "PATH_PIPE_RADAR";
        fn path_early_step() -> c_int = "path_early_step()";
        fn path_early_go(manager: Address) -> c_int = "path_early_go(manager)";
        fn path_early_radar() -> c_int = "path_early_radar()";
        fn path_early_end(manager: Address) -> c_int = "path_early_end(manager)";
        // perf/traffic_early (determinism/physics/mass_traffic/early.h).
        fn traffic_early_due() -> c_int = "mt_early_due()";
        fn traffic_early_go() -> c_int = "mt_early_go()";
        fn traffic_early_busy() -> c_int = "mt_early_busy()";
        fn traffic_early_wait() -> c_int = "mt_early_wait()";
        fn traffic_early_hold() = "mt_early_hold()";
        fn traffic_early_block() -> Address = "mt_early_block()";
        fn travel_installed() -> c_int = "travel_installed";
        fn tsnap_installed() -> c_int = "tsnap_installed";
        fn pbud_installed() -> c_int = "pbud_installed";
        fn agent_installed() -> c_int = "agent_installed";
        fn agent_seeded() -> c_int = "agent_seeded";
        fn accept_ui() -> c_int = "accept_ui()";
        fn dock_mode() -> c_int = "pdock_mode";
        fn dock_model(agent: Address) -> Address = "pdock_model(agent)";
        fn dock_active(model: Address) -> c_int = "pdock_model_behaviour(model) != NULL";
        fn dock_asked(agent: Address) -> c_int = "pdock_asked(agent)";
        fn dock_steer(i: u32, value: u8) = "(void)(pdock_steer[i] = value)";
        fn dock_set(i: u32, value: u8) = "(void)(pdock_flag[i] = value)";
        // It ran behind the group: the group's order check leaves it out in this pass.
        fn dock_last(i: u32) = "(void)(pdock_flag[i] |= pdock_flag[i] ? PDOCK_FLAG_LAST : 0)";
        fn dock_flag_base() -> Address = "(unsigned char *)pdock_flag";
        fn dock_steer_base() -> Address = "(unsigned char *)pdock_steer";
        fn dock_flag(i: u32) -> u8 = "pdock_flag[i]";
        fn dock_begin(i: u32) = "(void)(pdock_seq[i] = 0, pdock_asked_sum += pdock_flag[i] == PDOCK_FLAG_ASKED)";
        fn dock_counts(count: u32, risk: u32, merged: u32) =
            "(void)(pdock_last_pass_count = count, pdock_flagged += count, pdock_at_risk += risk, pdock_merged += merged, ++pdock_passes)";
        fn dock_enter(i: u32, agent: Address) = "pdock_enter(i, agent)";
        fn dock_leave(i: u32, agent: Address) = "pdock_leave(i, agent)";
        fn dock_thread(own: c_int) = "(void)(pdock_own_thread = own)";
        fn dock_after(t: u32) = "pdock_after_pass(t)";
        fn dock_status(out: *mut c_char, cap: usize) -> c_int = "pdock_status(out, cap)";
        fn lean_mode() -> c_int = "lean_mode";
        fn set_lean_mode(mode: c_int) -> c_int = "(lean_mode = mode)";
        fn lean_hint_bad() -> i64 = "lean_hint_bad";
        fn stamp_on() -> c_int = "PSTAMP_ON";
        fn stamp_check() -> c_int = "PSTAMP_CHECK";
        fn stamp_arm(mode: c_int) -> c_int = "pstamp_arm(mode)";
        fn pass_arm(mode: c_int) -> c_int = "ppass_arm(mode)";
        fn set_pass_from(from: u64) -> u64 = "(ppass_from = from)";
        fn record_prefix() -> Address = "(unsigned char *)world_record_prefix";
        fn record_prefix_length() -> c_uint = "world_record_prefix_length";
        fn pbud_n() -> c_uint = "pbud_n";
        fn actor_word(source: Address) -> u64 =
            "({ uint64_t v = 0; actor_all_read(source, &v, 8) ? v : 0; })";
        fn actor_all_on() -> c_int = "actor_all_on()";
        fn identity_prefetch(runtime: u64) = "world_identity_prefetch(runtime)";
        fn identity_key(runtime: u64, klass: *mut c_uint) -> u64 = "world_identity_key(runtime, klass)";
        fn pass_manager() -> Address = "ppass_manager";
        fn pass_agent(k: *mut Task) = "ppass_agent(k)";
        fn stage_enter(saved: *mut u64) -> c_int = "ppass_stage_enter(saved)";
        fn stage_leave(saved: u64) = "ppass_stage_leave(saved)";
        fn tail_range(lo: u32, hi: u32) -> c_int = "ppass_tail_range(lo, hi)";
        fn agent_update_entry() -> Address = "(unsigned char *)(void *)agent_update";
        fn hint_set(agent: Address, id: u64, klass: c_uint) =
            "(void)(actor_all_hint_agent = agent, actor_all_hint_id = id, actor_all_hint_klass = klass)";
        fn hint_clear() = "(void)(actor_all_hint_agent = NULL)";
        fn queue_dirty() -> c_long = "InterlockedExchange((volatile LONG *)X4P(PPAR_CMDQ_DIRTY), 1)";
        fn exchange_long(at: Address, value: c_long) -> c_long = "InterlockedExchange((volatile LONG *)at, value)";
        fn helper_entry() -> Address = "(unsigned char *)(void *)ppar_helper";
        fn queue_entry() -> Address = "(unsigned char *)X4P(TRAVEL_QUEUE)";
        fn job_thunk() -> Address = "(unsigned char *)X4P(TRAVEL_JOB_THUNK)";
        fn lists_event() -> Address = "(unsigned char *)ppar_lists_event";
        fn event_set(event: Address) = "(void)SetEvent((HANDLE)event)";
        fn pass_keyed(fault: c_int) -> c_int = "ppass_keyed(fault)";
        fn pass_upgrade(lock: Address) = "ppass_upgrade(lock)";
        fn tail_timing(us: u64) = "(void)(ppass_sum_tail_us += (ppass_tail_us = us))";
        fn travel_timing(first: u64, last: u64, job: u64) = "(void)(travel_tick = stats.issued, travel_first_qpc = first, travel_last_qpc = last, travel_last_us = job, travel_max_us = job > travel_max_us ? job : travel_max_us)";
        fn wait_object(handle: Address, milliseconds: c_ulong) -> c_ulong =
            "WaitForSingleObject((HANDLE)handle, milliseconds)";
    }
    constants {
        PPAR_WAIT_SITE = WAIT_WORD;
        PPAR_WAIT_WORD = WAIT_WORD;
        PPAR_WAIT_IAT = WAIT_IAT;
        PPAR_MAX_BATCHES = MAX_BATCHES;
        PPAR_MAX_TASKS = MAX_TASKS;
        PPAR_MAP = MAP;
        PPAR_MAX_HELPERS = MAX_HELPERS;
        PPAR_TOKENS = TOKENS;
        PPAR_PAYLOAD = PAYLOAD;
        PPAR_PAGE_SIZE = PAGE_SIZE;
        PPAR_STOP_REASON = STOP_REASON;
        PPAR_KEY_CHUNK = KEY_CHUNK;
        PPAR_KEYED_MAX = KEYED_MAX;
        PPAR_LOOK = LOOK;
        PPAR_KIND1_KEPT = KIND1_KEPT;
        TRAVEL_DOMAIN = TRAVEL_DOMAIN;
        PPAR_ALTS = ALTS;
        PPAR_ORDER_SIZE = ORDER_SIZE;
        PPAR_ORDER_FORWARD = ORDER_FORWARD;
        PPAR_ORDER_REVERSE = ORDER_REVERSE;
        PPAR_PHASE_KEYS = PHASE_KEYS;
        PPAR_PHASE_GROUPS = PHASE_GROUPS;
        PPAR_PHASE_TAIL = PHASE_TAIL;
    }
    layouts {
        type ppar_node = Node { next: next, prev: prev, value: value };
        type ppar_list = List { head: head, size: size };
        type ppar_job = Job {
            batch: batch, start: start, cursor_after: cursor_after, members: members, hash: hash,
            chain: chain, first: first, count: count, unmapped_first: unmapped_first, ordinal: ordinal,
            third: third
        };
        type ppar_task = Task {
            agent: agent, node: node, list: list, next: next, batch: batch, cheap: cheap, mapped: mapped
        };
        type ppar_group = Group { first: first, last: last, count: count, pad: pad };
        type ppar_slot = Slot { agent: agent, task: task, epoch: epoch };
        type ppar_token = Token {
            next: next, done: done, refs: refs, total: total, pass: pass, phase: phase, key_next: key_next,
            key_done: key_done, key_chunks: key_chunks, key_fault: key_fault, own: own, tail_next: tail_next,
            tail_done: tail_done, tail_chunks: tail_chunks
        };
        type ppar_rank = Rank { id: id, task: task };
    }
    c_includes {
        "determinism/navigation/path_parallel/c_kept_dock.h";
    }
}

/// The token is C's 64 bytes, its alignment C's.
const _: () = assert!(size_of::<Token>() == 64 && align_of::<Token>() == 64);

//! The pass, on the pathing thread in RunPass's barrier wait, the manager's lock left (C: ppar_wait,
//! ppar_run_pass, ppar_pass): the walk, the helpers queued before the key stage so they share it, the keys,
//! the groups once built (largest first), the joins, the walk checked again, the splices, the deal file, the
//! cursors and the barrier; path_pass's own pass instead hands the write lock back and runs the tail stage.
//! Then the timings, the keyed turns' and the travel module's join timing.
use crate::perf::pipe_path::early;
use crate::win_ffi::c_ulong;
use core::ffi::c_void;
use core::mem::offset_of;
use core::sync::atomic::fence;

use x4::data::{job_thread_manager, pathing_batch, pathing_manager};
use x4::float::to_u32_c;
use x4::{Address, CText, Ordering, image, os, perf_hooks};

use super::c_api;
use super::deal_write::deal_write;
use super::dock_group;
use super::groups_run::{read, token_at, token_take, work, work_leavers};
use super::keyed_turns::alt_now;
use super::keys_stage::{effective_key_chunk, keys_work, tail_work};
use super::lists_walk::{begin_parallel_walk, finish_parallel_walk, walk_lists, walk_lists_prepare_parallel};
use super::map_find::find;
use super::sleep;
use super::state::STATE;
use super::tables_make::{fail_at, id, job, tables, task, us};
use super::types::{Group, KEYED_MAX, PHASE_GROUPS, PHASE_KEYS, PHASE_TAIL, QueueFn, TOKENS, Token};
use super::update_replay::{
    barrier, begin_parallel_walk_check, counts_check, readers_enter, readers_leave, reset_spliced,
    run_inline, splice_all, walk_check,
};
use super::walk_finish::{
    begin_parallel_hashes, cancel_parallel_hashes, groups_to_run, make_schedule, tasks_same, walk_finish_with,
};
use crate::perf::{pipe_far, pipe_path, v3_register};

/// The manager's read/write lock RunPass holds (path_pass's PPASS_M_LOCK).
const MANAGER_LOCK: usize = 0x40;
/// Maximum live agents staged per pass into OwnPath Design A in verify mode (`=1`).
const M2_OWN_PATH_CAP: u32 = 2048;
/// Largest union-find group tagged with a shared OwnPath formation group ID.
const M2_GROUP_MAX: u32 = 32;
/// Default 60 Hz step duration in microseconds when `PASS_DT` is non-positive or non-finite.
const M2_DEFAULT_DT_US: u32 = 16_667;

/// Convert `PASS_DT` seconds to clamped positive microseconds via C-exact conversion.
fn dt_to_us(dt: f32) -> u32 {
    if !dt.is_finite() || dt <= 0.0 {
        return M2_DEFAULT_DT_US;
    }
    let scaled = f64::from(dt) * 1_000_000.0;
    if scaled >= 250_000.0 { 250_000 } else { to_u32_c(scaled).max(1) }
}

/// Stage live X4 pathing agents into OwnPath Design A in shadow-verify mode (`=1`); 0-cost no-op in `0`/`2`.
fn m2_stage_own_path(tick: u64, ntasks: u32, dt_us: u32) {
    let m = perf_hooks::m2_own_path_mode();
    if m != 1 {
        return;
    }
    if perf_hooks::m2_own_path_begin(tick, dt_us) == 0 {
        return;
    }
    let root_group = Address::new(STATE.tables.root_group.get() as usize);
    let groups = Address::new(STATE.tables.groups.get() as usize);
    let ngroups = STATE.ngroups.get();
    let cap = ntasks.min(M2_OWN_PATH_CAP);
    for i in 0..cap {
        let k = task(i);
        let key = id(i);
        let rid = if key != 0 { key } else { (k.agent as u64) | 1 };
        let sector_id = u32::from(k.batch).wrapping_add(1);
        let root = find(i);
        let g = root_group.offset(root as usize * size_of::<u32>()).load_plain::<u32>();
        let count = if g < ngroups {
            groups.offset(g as usize * size_of::<Group>()).load_plain::<Group>().count
        } else {
            0
        };
        let group_id = if (2..=M2_GROUP_MAX).contains(&count) { g.wrapping_add(1) } else { 0 };
        perf_hooks::m2_own_path_push_agent(rid, sector_id, group_id, u32::from(k.cheap));
    }
}

/// Notify M2 OwnPath and SimStore hooks at the deterministic pass boundary (single-branch no-ops when off).
fn m2_notify_pass(tick: u64, agent_count: u32, pass_us: u64, dt_us: u32) {
    if perf_hooks::m2_own_path_mode() != 0 {
        let _ = perf_hooks::m2_own_path_on_pass(tick, agent_count, pass_us);
    }
    if perf_hooks::m2_sim_store_mode() != 0 {
        let _ = perf_hooks::m2_sim_store_on_step(tick, dt_us);
    }
}

/// A token's field set by C's InterlockedExchange.
fn set(t: Address, field: usize, value: i32) {
    c_api::exchange_long(t.offset(field), value);
}

/// Spun until the token's `field` reaches `count` (the other workers finish their pieces).
fn wait_for(t: Address, field: usize, count: i32) {
    sleep::joined(|| read(t, field) >= count);
}

/// The token's stage published after every write before it (C's MemoryBarrier, then the interlocked store).
fn publish(t: Address, phase: i32) {
    fence(Ordering::SeqCst);
    set(t, offset_of!(Token, phase), phase);
    sleep::HELPERS.wake();
}

/// Up to `helpers` helper jobs queued on X4's JobThreadManager with token `t` (each holds a reference); the
/// jobs queued. A refused job ends the queueing (counted).
fn queue_helpers(t: Address, helpers: u32) -> u32 {
    if helpers == 0 {
        return 0;
    }
    let mut queued = 0;
    let payload = Address::new(STATE.payload.as_ptr() as usize);
    let helper_entry = c_api::helper_entry().value();
    let manager = image::load_value::<usize>(&job_thread_manager::global::INSTANCE) as *mut c_void;
    let thunk = c_api::job_thunk().as_c().cast::<c_void>();
    let queue = STATE.tests.queue.get().or_else(|| c_api::queue_entry().as_c_fn::<QueueFn>());
    let refs = t.offset(offset_of!(Token, refs));
    STATE.payload.fill(0);
    payload.store_plain::<usize>(t.value());
    payload.offset(8).store_plain::<usize>(helper_entry);
    for _ in 0..helpers {
        refs.increment_i32();
        let r = queue.map_or(-1, |queue| queue(manager, thunk, payload.as_c().cast(), 1, 0));
        if r < 0 {
            refs.decrement_i32();
            STATE.counters.queue_refused.fetch_add(1, Ordering::SeqCst);
            break;
        }
        queued += 1;
    }
    queued
}

/// path_stamp's event set when it is armed (the pass's batches are laid out).
fn lists_ready() {
    let event = c_api::lists_event();
    if !event.is_null() {
        c_api::event_set(event);
    }
}

/// The keyed turns' and the alternatives' timings of a pass that took `us`.
fn turn_timings(us: u64) {
    let t = &STATE.timings;
    let now = STATE.now.get();
    let a = alt_now() as usize;
    let turn = if now != 0 { (early::tick() % u64::from(now)) as usize } else { KEYED_MAX };
    t.alt_passes.bump_at(a);
    t.alt_us.set_at(a, t.alt_us.at(a).wrapping_add(us));
    t.alt_full.set_at(a, t.alt_full.at(a).wrapping_add(u64::from(t.last_full.get())));
    if us > t.alt_max.at(a) {
        t.alt_max.set_at(a, us);
    }
    if turn < KEYED_MAX {
        t.turn_us.set_at(turn, t.turn_us.at(turn).wrapping_add(us));
        t.turn_full.set_at(turn, t.last_full.get());
    }
}

/// The pass's timings from its clock readings: the walk (`t0`..`t1`), the groups (`t1`..`t3`, the wait from
/// `t2`), the splice (`t3`..`t4`), the jobs' own time; the sums and the largest.
fn pass_timings(t0: i64, t1: i64, t2: i64, t3: i64, t4: i64) {
    let t = &STATE.timings;
    t.last_walk_us.set(us(t0, t1));
    t.last_pass_us.set(us(t1, t3));
    t.last_wait_us.set(us(t2, t3));
    t.last_splice_us.set(us(t3, t4));
    t.last_job_us.set(STATE.counters.job_us_acc.load(Ordering::SeqCst) as u64);
    t.sum_walk_us.set(t.sum_walk_us.get().wrapping_add(t.last_walk_us.get()));
    t.sum_pass_us.set(t.sum_pass_us.get().wrapping_add(t.last_pass_us.get()));
    t.sum_wait_us.set(t.sum_wait_us.get().wrapping_add(t.last_wait_us.get()));
    t.sum_splice_us.set(t.sum_splice_us.get().wrapping_add(t.last_splice_us.get()));
    t.sum_job_us.set(t.sum_job_us.get().wrapping_add(t.last_job_us.get()));
    if t.last_pass_us.get() > t.max_pass_us.get() {
        t.max_pass_us.set(t.last_pass_us.get());
    }
    if STATE.alts.get() != 0 || STATE.now.get() != 0 {
        turn_timings(us(t0, t4));
    }
}

/// The pieces of a stage of `visits` (`keys_stage::claim`).
fn chunks_of(visits: u32, fast_mode: bool) -> i32 {
    let chunk = effective_key_chunk(STATE.key_chunk.get(), visits, fast_mode);
    (visits.wrapping_add(chunk).wrapping_sub(1) / chunk) as i32
}

/// path_pass's own pass after the splice: RunPass's write lock taken back for its last walk (left by
/// ppass_run), then the tail stage shared with the helpers; its time.
fn own_tail(t: Address, manager: Address) {
    let u0 = os::performance_counter();
    let visits = v3_register::carry::tail_opens(STATE.ntasks.get());
    let chunks = chunks_of(visits, perf_hooks::m2_own_path_mode() == 2);
    c_api::pass_upgrade(manager.offset(MANAGER_LOCK));
    set(t, offset_of!(Token, tail_chunks), chunks);
    publish(t, PHASE_TAIL);
    tail_work(t);
    wait_for(t, offset_of!(Token, tail_done), chunks);
    let u1 = os::performance_counter();
    c_api::tail_timing(us(u0, u1));
}

/// The batches as laid out and the word to the frame thread (X4MP_PIPE_FAR's passes).
fn layout_tell(ntasks: u32) {
    let laid = |b| {
        let j = STATE.jobs.at(b);
        pipe_far::lists::Laid { batch: j.batch, first: j.first, count: j.count, cursor_after: j.cursor_after }
    };
    pipe_far::lists::laid_out(ntasks, (0..STATE.pass_batches.get() as usize).map(laid));
    lists_ready();
}

/// X4MP_V3_REGISTER asked, the batches' heads laid out and before the walk (`known`: what it has of the last pass).
/// True: the lists are the last pass's and so is the task table; only the ships of its order are visited.
fn register_begin(known: Option<u8>, own_pass: bool, ntasks: u32) -> bool {
    let keys = STATE.timings.last_unmapped.get() == 0 && c_api::actor_all_on() != 0;
    let starts = (0..STATE.pass_batches.get() as usize).map(|b| {
        let j = STATE.jobs.at(b);
        pipe_far::lists::Start { batch: j.batch, node: j.start, first: j.first, count: j.count }
    });
    v3_register::begin(known, early::tick(), own_pass, keys, ntasks, starts)
}

/// The pass over the recorded batches. path_pass's own pass (its manager set): false when it did not run
/// (nothing updated, the write lock still held), else true with the write lock held again.
pub fn pass(manager: Address) -> bool {
    let n = STATE.pass_batches.get();
    let own_pass = !c_api::pass_manager().is_null();
    let known = v3_register::pass_opens();
    let mut quick = false;
    sleep::ready();
    pipe_path::jitter::path(false);
    let t0 = os::performance_counter();
    let dt = manager.offset(pathing_manager::PASS_DT).load_plain::<f32>();
    let dt_us = dt_to_us(dt);
    STATE.dt.set(dt);
    STATE.time.set(manager.offset(pathing_manager::PASS_TIME).load_plain::<f64>());
    if !tables() {
        if own_pass {
            return false;
        }
        run_inline(manager, n);
        m2_notify_pass(early::tick(), STATE.ntasks.get(), us(t0, os::performance_counter()), dt_us);
        return true;
    }
    let fast_mode = perf_hooks::m2_own_path_mode() == 2;
    let try_par_walk = fast_mode && n >= 2 && STATE.helpers.get() > 0;
    let mut par_walk_batches = 0usize;
    let walked_serial = if try_par_walk {
        let Some((ntasks_par, active_len)) = walk_lists_prepare_parallel() else {
            if own_pass {
                return false;
            }
            run_inline(manager, n);
            m2_notify_pass(early::tick(), STATE.ntasks.get(), us(t0, os::performance_counter()), dt_us);
            return true;
        };
        quick = STATE.now.get() != 0 && register_begin(known, own_pass, ntasks_par);
        if quick {
            true
        } else if STATE.now.get() != 0 && active_len >= 2 && ntasks_par >= 2 {
            par_walk_batches = active_len;
            false
        } else {
            if !walk_lists() {
                if own_pass {
                    return false;
                }
                run_inline(manager, n);
                m2_notify_pass(early::tick(), STATE.ntasks.get(), us(t0, os::performance_counter()), dt_us);
                return true;
            }
            true
        }
    } else {
        if !walk_lists() {
            if own_pass {
                return false;
            }
            run_inline(manager, n);
            m2_notify_pass(early::tick(), STATE.ntasks.get(), us(t0, os::performance_counter()), dt_us);
            return true;
        }
        true
    };
    // The helpers are queued before the key stage (or before parallel list walk), so they share it;
    // the groups follow once built. Plain stores are safe here because `t` is exclusively owned (`refs == 1`).
    let t = token_take();
    for field in [
        offset_of!(Token, next),
        offset_of!(Token, done),
        offset_of!(Token, total),
        offset_of!(Token, phase),
        offset_of!(Token, key_next),
        offset_of!(Token, key_done),
        offset_of!(Token, key_fault),
        offset_of!(Token, tail_next),
        offset_of!(Token, tail_done),
        offset_of!(Token, tail_chunks),
    ] {
        t.offset(field).store_plain::<i32>(0);
    }
    t.offset(offset_of!(Token, own)).store_plain::<i32>(i32::from(own_pass));
    let ntasks = STATE.ntasks.get();
    let visits = v3_register::visits(ntasks);
    let chunks = chunks_of(visits, fast_mode);
    t.offset(offset_of!(Token, key_chunks)).store_plain::<i32>(chunks);
    t.offset(offset_of!(Token, pass)).store_plain::<u64>(STATE.timings.passes.get().wrapping_add(1));
    STATE.counters.job_us_acc.swap(0, Ordering::SeqCst);
    dock_group::reset_pass_tracking();
    let starts = STATE.counters.helper_starts.load(Ordering::SeqCst);
    let want = visits.saturating_sub(1);
    let want_h = if t.value() == token_at(TOKENS).value() { 0 } else { STATE.helpers.get().min(want) };
    // Determinism: per-agent RNG, key-ordered groups, and canonical splice keep k = 0 and k = max equal.
    let helpers = crate::perf::helpers::borrow_helpers(want_h);
    let mut queued = 0u32;
    if !walked_serial {
        if helpers > 0 {
            begin_parallel_walk(t, par_walk_batches);
            queued = queue_helpers(t, helpers);
            if !finish_parallel_walk(t, t0) {
                publish(t, if own_pass { PHASE_TAIL } else { PHASE_GROUPS });
                t.offset(offset_of!(Token, refs)).decrement_i32();
                STATE.timings.last_helpers.set(queued);
                if own_pass {
                    return false;
                }
                run_inline(manager, n);
                m2_notify_pass(early::tick(), ntasks, us(t0, os::performance_counter()), dt_us);
                return true;
            }
        } else if !walk_lists() {
            t.offset(offset_of!(Token, refs)).decrement_i32();
            if own_pass {
                return false;
            }
            run_inline(manager, n);
            m2_notify_pass(early::tick(), ntasks, us(t0, os::performance_counter()), dt_us);
            return true;
        }
    }
    let k0 = os::performance_counter();
    pipe_far::pass_begin(STATE.now.get() != 0, own_pass || pipe_path::late_layout());
    crate::determinism::creation::world_created::read_guard(|| {
        publish(t, PHASE_KEYS);
        if walked_serial || helpers == 0 {
            queued = queue_helpers(t, helpers);
        }
        if !own_pass && !pipe_path::late_layout() {
            lists_ready();
        }
        keys_work(t);
        wait_for(t, offset_of!(Token, key_done), chunks);
    });
    let k1 = os::performance_counter();
    let timings = &STATE.timings;
    timings.last_keys_us.set(us(k0, k1));
    timings.sum_keys_us.set(timings.sum_keys_us.get().wrapping_add(timings.last_keys_us.get()));
    let fault = read(t, offset_of!(Token, key_fault)) != 0;
    if fast_mode && !fault && queued != 0 && !quick {
        // Overlap batch FNV-1a hashes on idle helpers concurrently with `ppass_keyed` and `walk_finish`.
        begin_parallel_hashes(t, n);
        sleep::HELPERS.wake();
    }
    // the groups are always built: the last is never an own pass's
    let keyed = (!own_pass || c_api::pass_keyed(i32::from(fault)) != 0) && !fault;
    // X4MP_PIPE_FAR: from here on nothing falls back to X4's pass, and the walk's end reads our own tables and each
    // batch's kind byte, which nobody writes: the frame thread has the layout before it
    let told = keyed && pipe_far::lists::linking();
    let same = keyed && tasks_same(ntasks);
    pipe_path::inputs_probe::keep();
    if told {
        layout_tell(ntasks);
    }
    if !keyed || !walk_finish_with(same) {
        cancel_parallel_hashes(t);
        // The helpers released with nothing to do, then the pass as the inline mode runs it.
        if fault {
            STATE.stage.set(CText::of(c"keys_fault"));
        }
        publish(t, if own_pass { PHASE_TAIL } else { PHASE_GROUPS });
        t.offset(offset_of!(Token, refs)).decrement_i32();
        timings.last_helpers.set(queued);
        if own_pass {
            return false;
        }
        run_inline(manager, n);
        m2_notify_pass(early::tick(), ntasks, us(t0, os::performance_counter()), dt_us);
        return true;
    }
    if !told && (own_pass || pipe_path::late_layout()) {
        lists_ready(); // no agent moves to another batch any more
    }
    let tick = early::tick();
    m2_stage_own_path(tick, ntasks, dt_us);
    make_schedule(STATE.order.get());
    let t1 = os::performance_counter();
    pipe_path::jitter::path(true);
    pipe_path::stand::here();
    readers_enter();
    crate::perf::battle_avoid::on_pass_begin(ntasks);
    reset_spliced();
    let ngroups = groups_to_run(STATE.order.get());
    set(t, offset_of!(Token, total), ngroups as i32);
    publish(t, PHASE_GROUPS);
    c_api::dock_thread(1);
    let own = work(t);
    c_api::dock_thread(0);
    STATE.counters.own_groups.fetch_add(i64::from(own), Ordering::SeqCst);
    let t2 = os::performance_counter();
    wait_for(t, offset_of!(Token, done), ngroups as i32);
    work_leavers();
    crate::perf::battle_avoid::on_pass_end();
    let t3 = os::performance_counter();
    timings.last_joined.set(STATE.counters.helper_starts.load(Ordering::SeqCst).wrapping_sub(starts) as u64);
    if fast_mode && own_pass && queued != 0 && !quick {
        // Overlap read-only `walk_check` across helpers waiting for `PHASE_TAIL` alongside `splice_all`.
        begin_parallel_walk_check(t, n);
        sleep::HELPERS.wake();
    }
    readers_leave();
    c_api::dock_after(STATE.ntasks.get());
    splice_all();
    if !(if quick { counts_check() } else { walk_check() }) {
        fail_at(c"batch_changed");
    }
    deal_write();
    for b in 0..n as usize {
        let j = job(b);
        if j.cursor_after != 0 {
            Address::new(j.batch).offset(pathing_batch::RESUME_NODE).store_plain::<usize>(j.cursor_after);
        }
    }
    if own_pass {
        own_tail(t, manager);
    } else {
        barrier(manager, n);
    }
    t.offset(offset_of!(Token, refs)).decrement_i32();
    let t4 = os::performance_counter();
    timings.last_helpers.set(queued);
    pass_timings(t0, t1, t2, t3, t4);
    timings.passes.bump();
    timings.batches.set(timings.batches.get().wrapping_add(u64::from(n)));
    timings.last_tick.set(tick);
    m2_notify_pass(tick, ntasks, timings.last_pass_us.get(), dt_us);
    if STATE.counters.failures.load(Ordering::SeqCst) == 0 {
        STATE.stage.set(CText::of(c"done"));
    }
    v3_register::pass_done((0..n as usize).map(|b| job(b).hash));
    pipe_path::pass_done();
    // The travel module's join timing (core/gate.c path_release): dispatch, the tasks' span, job time.
    c_api::travel_timing(t1 as u64, t4 as u64, timings.last_job_us.get());
    true
}

/// The recorded pass, on the pathing thread in RunPass's barrier wait (nothing when no batch was recorded).
fn run_pass() {
    let n = STATE.count.get();
    STATE.pass_open.set(false);
    STATE.count.set(0);
    STATE.pass_batches.set(n);
    if n == 0 {
        return;
    }
    pass(Address::new(image::load_value::<usize>(&pathing_manager::global::INSTANCE)));
}

/// RunPass's barrier wait (its call re-pointed here): the recorded pass first, then X4's wait.
pub fn wait(handle: *mut c_void, milliseconds: c_ulong) -> c_ulong {
    if STATE.pass_open.is_set() {
        run_pass();
    }
    c_api::wait_object(Address::new(handle as usize), milliseconds)
}

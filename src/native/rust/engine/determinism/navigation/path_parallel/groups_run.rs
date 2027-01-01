//! Step 4 of the pass, on any worker: the groups of the schedule claimed one at a time and run, each agent's
//! update in X4's JobThread context with its random word (C: ppar_run_group, ppar_work, ppar_helper,
//! ppar_token_take). A helper job does the key pieces it can, waits for the groups, runs groups, and on
//! path_pass's own pass waits for the tail stage and does tail pieces; it lets its token go last.
use core::ffi::c_void;
use core::mem::offset_of;
use core::sync::atomic::AtomicU32;

use x4::data::{navigation_agent, thread_state};
use x4::guard;
use x4::mem::prefetch;
use x4::thread::{switch_to_thread, yield_processor};
use x4::{Address, Ordering, gate, lockstep, os, perf_hooks};

use super::c_api;
use super::dock_group;
use super::fast_cheap::{
    ContextCache, FAST_CHEAP_GUARDS, FastCheapCtx, FastCheapOutcome, try_fast_cheap_linear,
};
use super::keyed_turns::by_key;
use super::keys_stage::{keys_work, tail_work};
use super::lists_walk::help_walk_lists;
use super::long_job::Watch;
use super::state::STATE;
use super::tables_make::{fail_at, tls_here, us};
use super::types::{
    AgentFn, Group, Job, List, MAX_BATCHES, PHASE_KEYS, PHASE_TAIL, TOKENS, TRAVEL_DOMAIN, Task, Token,
};
use super::update_replay::{help_walk_check, record_spliced};
use super::walk_finish::help_hashes;
use super::{leavers, leavers_alone, posts_keep, sleep, thrown, writes_probe};
use crate::determinism::navigation::path_transforms::places_kept;
use crate::perf::pipe_path::{early, update_marks};
use crate::perf::sector_owner::paused::{self, HELD};
use crate::perf::sector_owner::spent;
use crate::perf::{pipe_far, v3_register};

/// Maximum coalesced claim width for full-update singletons under `X4MP_OWN_PATH=2`.
const FULL_SINGLETON_MAX_CHUNK: i32 = 4;
/// Maximum coalesced claim width for cheap-update singletons under `X4MP_OWN_PATH=2`.
const CHEAP_SINGLETON_MAX_CHUNK: i32 = 32;
/// Number of upcoming groups ahead to prefetch while running a coalesced singleton chunk.
const PREFETCH_AHEAD: i32 = 2;

/// Current claiming granularity tier for guided work-aware chunking under `X4MP_OWN_PATH=2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChunkTier {
    /// Multi-agent formations (claim 1 group at a time for zero straggler imbalance).
    Multi,
    /// Full-update singletons (small guided chunks up to `FULL_SINGLETON_MAX_CHUNK`).
    FullSingleton,
    /// Cheap-update singletons (guided chunks up to `CHEAP_SINGLETON_MAX_CHUNK`, tapering to 1 at tail).
    CheapSingleton,
}

/// The four words of X4's thread block an update reads, as they were before the pass touched them.
pub struct ThreadContext {
    /// The synced game time.
    time: u64,
    /// The previous game time.
    previous: u64,
    /// The random word.
    rng: u64,
    /// The view selector.
    view: u32,
}

impl ThreadContext {
    /// The block's words now.
    pub fn save(tls: Address) -> Self {
        Self {
            time: tls.offset(thread_state::GAME_TIME).load_plain::<u64>(),
            previous: tls.offset(thread_state::PREVIOUS_TIME).load_plain::<u64>(),
            rng: tls.offset(thread_state::RNG_STATE).load_plain::<u64>(),
            view: tls.offset(thread_state::VIEW_SELECTOR).load_plain::<u32>(),
        }
    }

    /// The inline mode's JobThread context: no synced game time, the published view (an early pass: the latest).
    pub fn clear(tls: Address) {
        tls.offset(thread_state::GAME_TIME).store_plain::<u64>(0);
        tls.offset(thread_state::PREVIOUS_TIME).store_plain::<u64>(0);
        tls.offset(thread_state::VIEW_SELECTOR).store_plain::<u32>(early::view());
    }

    /// The block's words put back.
    pub fn restore(&self, tls: Address) {
        tls.offset(thread_state::GAME_TIME).store_plain::<u64>(self.time);
        tls.offset(thread_state::PREVIOUS_TIME).store_plain::<u64>(self.previous);
        tls.offset(thread_state::VIEW_SELECTOR).store_plain::<u32>(self.view);
        tls.offset(thread_state::RNG_STATE).store_plain::<u64>(self.rng);
    }
}

/// Pass-invariant pointers, flags, and precomputed per-batch RNG seeds hoisted once per worker `work()`.
struct WorkCtx {
    /// Calling thread's X4 TLS block.
    tls: Address,
    /// Resolved agent update function pointer.
    update: AgentFn,
    /// Pass delta time.
    dt: f32,
    /// Pass game time.
    time: f64,
    /// Active keyed-turn period (0: X4's cursor deal).
    now: u32,
    /// Hoisted `actor_all_on() != 0`.
    actor_all: bool,
    /// Hoisted `lean_mode() != 0`.
    lean: bool,
    /// Hoisted `dock_mode() != 0`.
    dock_on: bool,
    /// Hoisted `dock_on && dock_group::last_pass_had_flagged()` (avoids per-task `dock_flag` FFI when 0 flagged).
    dock_any: bool,
    /// Base of `ppar_tasks`.
    tasks: Address,
    /// Base of `ppar_ids`.
    ids: Address,
    /// Base of `ppar_klass`.
    klass: Address,
    /// Precomputed per-batch base RNG seeds for mapped tasks (`lockstep::seed` hoisted out of 9,919 loop).
    batch_seeds: [u64; MAX_BATCHES],
    /// Hoisted pass-level state for the `cheap == 1` linear-model Rust fast path.
    fast_cheap: FastCheapCtx,
    /// X4MP_PIPE_FAR=1: the updates it would leave out are compared.
    compare: bool,
    /// X4MP_V3_REGISTER's words of the formation places, by task (NULL: it is not in the pass).
    places: Address,
    /// X4MP_UNDOCK_LAST (`leavers::OFF` while the ships that waited are run).
    undock_last: u32,
}

/// Worker-local fast-path hit/fallback counts flushed once at the end of `work()`.
#[derive(Default)]
struct WorkerStats {
    /// Cheap linear-model updates completed by `try_fast_cheap_linear` (solo + formation).
    fast_hits: i64,
    /// Subset of `fast_hits` handled via verified `UpdateFormationState` for formation leaders/members.
    fast_form_hits: i64,
    /// Cheap updates that fell back to `(ctx.update)(...)`.
    fast_fallbacks: i64,
    /// Per-guard fallback reasons (`FB_*`) flushed once per worker.
    fast_fb: [i64; FAST_CHEAP_GUARDS],
}

impl WorkCtx {
    /// Capture all pass-invariant state once before claiming groups on this worker thread.
    fn capture(tls: Address, update: AgentFn) -> Self {
        let actor_all = c_api::actor_all_on() != 0;
        let mut batch_seeds = [0u64; MAX_BATCHES];
        if actor_all {
            let tick = early::tick();
            let batches = (STATE.pass_batches.get() as usize).min(MAX_BATCHES);
            for (b, slot) in batch_seeds.iter_mut().enumerate().take(batches) {
                let ordinal = STATE.jobs.at(b).ordinal;
                *slot = lockstep::seed(TRAVEL_DOMAIN, tick, u64::from(ordinal), 0, 0, 0);
            }
        }
        let tables = &STATE.tables;
        let dock_on = c_api::dock_mode() != 0;
        Self {
            tls,
            update,
            dt: STATE.dt.get(),
            time: STATE.time.get(),
            now: STATE.now.get(),
            actor_all,
            lean: c_api::lean_mode() != 0,
            dock_on,
            dock_any: dock_on && dock_group::last_pass_had_flagged(),
            tasks: Address::new(tables.tasks.get() as usize),
            ids: Address::new(tables.ids.get() as usize),
            klass: Address::new(tables.klass.get() as usize),
            batch_seeds,
            fast_cheap: FastCheapCtx::capture(),
            compare: pipe_far::pass_mode() == pipe_far::VERIFY,
            places: v3_register::places(),
            undock_last: leavers::mode(),
        }
    }

    /// Address of task `i` in `ppar_tasks`.
    #[inline]
    fn task_at(&self, i: u32) -> Address {
        self.tasks.offset(i as usize * size_of::<Task>())
    }

    /// The fast path updated task `i`, ship `agent` of a formation: counted, and its place known to the register.
    #[inline]
    fn formation_hit(&self, i: u32, agent: usize, stats: &mut WorkerStats) {
        stats.fast_hits += 1;
        stats.fast_form_hits += 1;
        let agent = Address::new(agent);
        v3_register::remember(self.places, i, agent, agent.offset(self.fast_cheap.write_fbank_off));
    }
}

/// Prefetch the hot cache lines of an upcoming `NavigationAgent` — 4 lines avoids L1d/L2 pollution across
/// 2-client concurrent passes. Cheap singletons prefetch `FORMATION_BANKS` (`+0xe10`) instead of `FORMATION`.
#[inline]
fn prefetch_agent(agent: usize, cheap_singleton: bool) {
    if agent == 0 {
        return;
    }
    let a = Address::new(agent);
    prefetch(a.offset(navigation_agent::PATH_FIRST));
    prefetch(a.offset(navigation_agent::STATE_BANKS));
    if cheap_singleton {
        prefetch(a.offset(navigation_agent::FORMATION_BANKS));
        prefetch(a.offset(navigation_agent::FLIGHT_MODEL));
    } else {
        prefetch(a.offset(navigation_agent::COMPONENT));
        prefetch(a.offset(navigation_agent::FORMATION));
    }
}

/// Token `i` (the last one, TOKENS, is the pathing thread's own).
pub fn token_at(i: usize) -> Address {
    Address::new(STATE.tokens.as_ptr() as usize).offset(i * size_of::<Token>())
}

/// An interlocked read of a token's field (C's InterlockedCompareExchange(x, 0, 0)).
pub fn read(t: Address, field: usize) -> i32 {
    t.offset(field).compare_exchange_i32(0, 0)
}

/// The chain word of batch `b` (C's `&ppar_jobs[b].chain`): only the group holding the batch's unkeyed agents
/// writes it.
#[inline]
fn chain_at(b: u16) -> Address {
    Address::new(STATE.jobs.as_ptr() as usize)
        .offset(usize::from(b) * size_of::<Job>() + offset_of!(Job, chain))
}

/// What a task says of a ship X4 updates cheaply.
const CHEAP: u8 = 1;

/// The agent update the groups call: a test's, the agent module's when it is installed, else X4's.
pub(super) fn agent_update() -> Option<AgentFn> {
    STATE.tests.agent.get().or_else(|| {
        if c_api::agent_installed() != 0 {
            c_api::agent_update_entry().as_c_fn::<AgentFn>()
        } else {
            Some(navigation_agent::function::UPDATE.as_c_fn::<AgentFn>())
        }
    })
}

/// Execute one task `i` through X4's `(ctx.update)(...)` using hoisted `ctx`; returns 1 if path_lean hint was issued.
#[inline]
fn run_one_task_slow(ctx: &WorkCtx, i: u32, k_addr: Address, agent: usize, cheap: u8) -> i64 {
    if cheap == HELD {
        paused::stays(Address::new(agent));
        return 0;
    }
    if ctx.undock_last != leavers::OFF && leavers::waits(ctx.undock_last, i, agent) {
        return 0; // `work_leavers` has it
    }
    let batch = k_addr.offset(offset_of!(Task, batch)).load_plain::<u16>();
    let mapped = k_addr.offset(offset_of!(Task, mapped)).load_plain::<u8>();
    // Keyed: the agent keys the word itself. Unkeyed: its batch's word, held by this group only.
    let carries = mapped == 0 || !ctx.actor_all;
    let word =
        if carries { chain_at(batch).load_plain::<u64>() } else { ctx.batch_seeds[usize::from(batch)] };
    ctx.tls.offset(thread_state::RNG_STATE).store_plain::<u64>(word);
    if cheap == 0 {
        let ids = ctx.ids.offset(i as usize * size_of::<u64>());
        let key = if mapped != 0 { ids.load_plain::<u64>() } else { 0 };
        update_marks::before(key, agent, ctx.time, ctx.dt, if carries { word } else { 0 });
    }
    let mut hinted = 0i64;
    if ctx.lean && mapped != 0 {
        let klass = ctx.klass.offset(i as usize * size_of::<u32>()).load_plain::<u32>();
        if klass != u32::MAX {
            let id = ctx.ids.offset(i as usize * size_of::<u64>()).load_plain::<u64>();
            c_api::hint_set(Address::new(agent), id, klass);
            hinted = 1;
        }
    }
    let list = k_addr.offset(offset_of!(Task, list));
    if ctx.dock_on {
        c_api::dock_enter(i, Address::new(agent));
    }
    let probed = writes_probe::before(agent);
    let place = thrown::before(agent, cheap);
    crate::perf::pipe_path::inputs_probe::before_update(i, agent);
    posts_keep::enter(i);
    (ctx.update)(agent as *mut c_void, list.as_c().cast(), ctx.dt, ctx.time, cheap);
    posts_keep::leave();
    let left = ctx.tls.offset(thread_state::RNG_STATE).load_plain::<u64>();
    update_marks::after(agent, if carries || left != word { left } else { 0 });
    writes_probe::after(agent, probed);
    thrown::after(agent, cheap, ctx.time, place.as_ref());
    if ctx.dock_on {
        c_api::dock_leave(i, Address::new(agent));
    }
    if hinted != 0 {
        c_api::hint_clear();
    }
    if list.offset(offset_of!(List, size)).load_plain::<u64>() != 0 {
        record_spliced(i);
    }
    if carries {
        chain_at(batch).store_plain::<u64>(ctx.tls.offset(thread_state::RNG_STATE).load_plain::<u64>());
    }
    hinted
}

/// Execute one task `i` using hoisted `ctx`; one that X4MP_PIPE_FAR would leave out is compared in its verify mode.
#[inline]
fn run_one_task(
    ctx: &WorkCtx,
    ctx_cache: &mut ContextCache,
    i: u32,
    k_addr: Address,
    agent: usize,
    stats: &mut WorkerStats,
) -> i64 {
    let cheap = k_addr.offset(offset_of!(Task, cheap)).load_plain::<u8>();
    // (one that waits for the groups' end has not been worked out here: nothing to compare)
    if ctx.compare && cheap != 0 && pipe_far::quiet::still(i) && !leavers::last(ctx.undock_last, agent) {
        let commands = k_addr.offset(offset_of!(Task, list) + offset_of!(List, size));
        return pipe_far::verify::run(agent, commands, || {
            run_one_task_now(ctx, ctx_cache, i, k_addr, agent, cheap, stats)
        });
    }
    run_one_task_now(ctx, ctx_cache, i, k_addr, agent, cheap, stats)
}

/// Execute one task `i` using hoisted `ctx` (fast-pathing `cheap == 1` linear-model ships when eligible).
#[inline]
fn run_one_task_now(
    ctx: &WorkCtx,
    ctx_cache: &mut ContextCache,
    i: u32,
    k_addr: Address,
    agent: usize,
    cheap: u8,
    stats: &mut WorkerStats,
) -> i64 {
    if cheap == CHEAP && ctx.fast_cheap.enabled {
        match try_fast_cheap_linear(
            &ctx.fast_cheap,
            ctx_cache,
            ctx.time,
            || ctx.dock_any && c_api::dock_flag(i) != 0,
            agent,
        ) {
            FastCheapOutcome::HitSolo => {
                stats.fast_hits += 1;
                return 0;
            }
            FastCheapOutcome::HitFormation => {
                ctx.formation_hit(i, agent, stats);
                return 0;
            }
            FastCheapOutcome::Fallback(guard) => {
                stats.fast_fallbacks += 1;
                stats.fast_fb[guard] += 1;
            }
        }
    }
    run_one_task_slow(ctx, i, k_addr, agent, cheap)
}

/// The same as `run_tasks`, counted by whose sector the group's first ship lies in when the step is (`spent`).
#[inline]
fn run_group(ctx: &WorkCtx, ctx_cache: &mut ContextCache, group: Group, stats: &mut WorkerStats) -> i64 {
    let since = spent::begins();
    let hinted = run_tasks(ctx, ctx_cache, group, stats);
    if since.is_some() {
        spent::flown(since, ctx.task_at(group.first).load_plain::<usize>(), group.count, group.pad);
    }
    hinted
}

/// The tasks of one group updated in turn (keyed: in key order) using hoisted `ctx`; returns hints issued.
#[inline]
fn run_tasks(ctx: &WorkCtx, ctx_cache: &mut ContextCache, group: Group, stats: &mut WorkerStats) -> i64 {
    if group.count <= 1 && !ctx.compare {
        let i = group.first;
        let k_addr = ctx.task_at(i);
        let agent = k_addr.load_plain::<usize>();
        let cheap = k_addr.offset(offset_of!(Task, cheap)).load_plain::<u8>();
        if cheap == CHEAP && ctx.fast_cheap.enabled {
            match try_fast_cheap_linear(
                &ctx.fast_cheap,
                ctx_cache,
                ctx.time,
                || ctx.dock_any && c_api::dock_flag(i) != 0,
                agent,
            ) {
                FastCheapOutcome::HitSolo => {
                    stats.fast_hits += 1;
                    return 0;
                }
                FastCheapOutcome::HitFormation => {
                    ctx.formation_hit(i, agent, stats);
                    return 0;
                }
                FastCheapOutcome::Fallback(guard) => {
                    stats.fast_fallbacks += 1;
                    stats.fast_fb[guard] += 1;
                }
            }
        }
        ThreadContext::clear(ctx.tls);
        return run_one_task_slow(ctx, i, k_addr, agent, cheap);
    }
    ThreadContext::clear(ctx.tls);
    let mut hinted = 0i64;
    let mut i = if ctx.now != 0 { by_key(group.first) } else { group.first };
    while i != u32::MAX {
        let k_addr = ctx.task_at(i);
        let agent = k_addr.load_plain::<usize>();
        let next = k_addr.offset(offset_of!(Task, next)).load_plain::<u32>();
        if next != u32::MAX {
            let next_task = ctx.task_at(next);
            prefetch(next_task);
            prefetch_agent(next_task.load_plain::<usize>(), false);
        }
        hinted += run_one_task(ctx, ctx_cache, i, k_addr, agent, stats);
        i = next;
    }
    hinted
}

/// Atomically add `delta` to an aligned `i32` counter via `compare_exchange_i32`; returns previous value.
#[inline]
fn add_i32(at: Address, delta: i32) -> i32 {
    if delta == 1 {
        return at.increment_i32() - 1;
    }
    let mut cur = at.compare_exchange_i32(0, 0);
    loop {
        let prev = at.compare_exchange_i32(cur, cur.wrapping_add(delta));
        if prev == cur {
            return cur;
        }
        cur = prev;
    }
}

/// Clamp a coalesced claim `[lo, lo + want)` against `total`, returning `(lo, hi)` when non-empty.
pub(super) fn clamp_chunk(lo: i32, want: i32, total: i32) -> Option<(i32, i32)> {
    if lo < 0 || lo >= total || want <= 0 {
        return None;
    }
    Some((lo, lo.saturating_add(want).min(total)))
}

/// Guided chunk width for `tier` given `remaining` unclaimed groups (tapers cleanly to 1 at the tail).
pub(super) fn next_chunk_size(tier: ChunkTier, remaining: i32) -> i32 {
    if remaining <= 1 {
        return 1;
    }
    match tier {
        ChunkTier::Multi => 1,
        ChunkTier::FullSingleton => (remaining / 8).clamp(1, FULL_SINGLETON_MAX_CHUNK),
        ChunkTier::CheapSingleton => (remaining / 16).clamp(1, CHEAP_SINGLETON_MAX_CHUNK),
    }
}

/// Advance claiming tier based on the group just executed (`Multi -> FullSingleton -> CheapSingleton`).
#[inline]
fn advance_tier(tier: ChunkTier, group: Group) -> ChunkTier {
    if group.count > 1 {
        tier
    } else if group.pad == 0 {
        ChunkTier::CheapSingleton
    } else if tier == ChunkTier::Multi {
        ChunkTier::FullSingleton
    } else {
        tier
    }
}

/// Groups of `t`'s pass taken until none is left; the groups this thread ran.
pub fn work(t: Address) -> u32 {
    let tls = tls_here();
    if tls.is_null() {
        fail_at(c"tls");
        return 0;
    }
    let Some(update) = agent_update() else {
        return 0;
    };
    let q0 = os::performance_counter();
    let schedule = Address::new(STATE.tables.schedule.get() as usize);
    let groups = Address::new(STATE.tables.groups.get() as usize);
    let next_at = t.offset(offset_of!(Token, next));
    let done_at = t.offset(offset_of!(Token, done));
    let total = read(t, offset_of!(Token, total));
    let coalesce = perf_hooks::m2_own_path_mode() == 2;
    let ctx = WorkCtx::capture(tls, update);
    let saved = ThreadContext::save(tls);
    let (ran, hinted, stats, watch) = guard::finally(
        || {
            places_kept::begin();
            let mut watch = Watch::begin(q0);
            let mut local_ran = 0u32;
            let mut local_hinted = 0i64;
            let mut local_stats = WorkerStats::default();
            let mut ctx_cache = ContextCache::new();
            if coalesce {
                let mut tier = ChunkTier::Multi;
                let mut chunk = 1i32;
                loop {
                    let lo = add_i32(next_at, chunk);
                    let Some((start, end)) = clamp_chunk(lo, chunk, total) else {
                        break;
                    };
                    for idx in start..end {
                        let ahead = idx + PREFETCH_AHEAD;
                        if ahead < end {
                            let ag = schedule.offset(ahead as usize * size_of::<u32>()).load_plain::<u32>();
                            let ahead_group =
                                groups.offset(ag as usize * size_of::<Group>()).load_plain::<Group>();
                            let cheap_singleton = ahead_group.count <= 1 && ahead_group.pad == 0;
                            prefetch_agent(
                                ctx.task_at(ahead_group.first).load_plain::<usize>(),
                                cheap_singleton,
                            );
                        }
                        let g = schedule.offset(idx as usize * size_of::<u32>()).load_plain::<u32>();
                        let group = groups.offset(g as usize * size_of::<Group>()).load_plain::<Group>();
                        tier = advance_tier(tier, group);
                        local_hinted += run_group(&ctx, &mut ctx_cache, group, &mut local_stats);
                        watch.ran(group);
                    }
                    local_ran += (end - start) as u32;
                    chunk = next_chunk_size(tier, total - end);
                }
                if local_ran != 0 {
                    // Single deferred `done` flush per worker removes ~5,000 shared cache-line bounces.
                    let _ = add_i32(done_at, local_ran as i32);
                }
            } else {
                loop {
                    let i = next_at.increment_i32() - 1;
                    if i >= total {
                        break;
                    }
                    let g = schedule.offset(i as usize * size_of::<u32>()).load_plain::<u32>();
                    let group = groups.offset(g as usize * size_of::<Group>()).load_plain::<Group>();
                    local_hinted += run_group(&ctx, &mut ctx_cache, group, &mut local_stats);
                    watch.ran(group);
                    local_ran += 1;
                    done_at.increment_i32();
                }
            }
            (local_ran, local_hinted, local_stats, Some(watch))
        },
        || {
            places_kept::end();
            if ctx.lean {
                c_api::hint_clear();
            }
            posts_keep::leave();
            saved.restore(tls);
        },
    );
    count_hints(hinted);
    if stats.fast_hits != 0 {
        STATE.counters.fast_cheap_hits.fetch_add(stats.fast_hits, Ordering::Relaxed);
    }
    if stats.fast_form_hits != 0 {
        STATE.counters.fast_cheap_form_hits.fetch_add(stats.fast_form_hits, Ordering::Relaxed);
    }
    if stats.fast_fallbacks != 0 {
        STATE.counters.fast_cheap_fallbacks.fetch_add(stats.fast_fallbacks, Ordering::Relaxed);
        for (idx, &count) in stats.fast_fb.iter().enumerate() {
            if count != 0 {
                STATE.counters.fast_cheap_fb[idx].fetch_add(count, Ordering::Relaxed);
            }
        }
    }
    let q1 = os::performance_counter();
    if ran != 0 {
        STATE.counters.job_us_acc.fetch_add(us(q0, q1) as i64, Ordering::SeqCst);
        // none only before the groups ran
        if let Some(watch) = watch {
            watch.end(q1);
        }
    }
    ran
}

/// path_lean's hints of one thread.
fn count_hints(hinted: i64) {
    if hinted != 0 {
        STATE.counters.hints.fetch_add(hinted, Ordering::SeqCst);
    }
}

/// X4MP_UNDOCK_LAST: the ships that waited, on the pathing thread, after every group of the pass is done.
pub fn work_leavers() {
    leavers::settle(|tasks| {
        let q0 = os::performance_counter();
        let tls = tls_here();
        let Some(update) = agent_update().filter(|_| !tls.is_null()) else {
            fail_at(c"undock_last");
            return 0;
        };
        let mut ctx = WorkCtx::capture(tls, update);
        ctx.undock_last = leavers::OFF;
        let saved = ThreadContext::save(tls);
        let agents = tasks.iter().map(|&i| Address::new(ctx.task_at(i).load_plain::<usize>()));
        let torn = leavers_alone::torn::before(agents);
        let hinted = guard::finally(
            || {
                let mut hinted = 0;
                for &i in tasks {
                    let k_addr = ctx.task_at(i);
                    let agent = k_addr.load_plain::<usize>();
                    let cheap = k_addr.offset(offset_of!(Task, cheap)).load_plain::<u8>();
                    ThreadContext::clear(tls);
                    hinted += run_one_task_slow(&ctx, i, k_addr, agent, cheap);
                    if ctx.dock_on {
                        c_api::dock_last(i);
                    }
                }
                hinted
            },
            || {
                if ctx.lean {
                    c_api::hint_clear();
                }
                posts_keep::leave();
                saved.restore(tls);
            },
        );
        count_hints(hinted);
        if let Some(torn) = torn {
            torn.hold();
        }
        us(q0, os::performance_counter())
    });
}

/// Maximum distinct `JobThread` IDs tracked for one-shot simulation-worker P-core affinity pinning.
const PINNED_HELPER_SLOTS: usize = 32;
/// Lock-free table of `JobThread` OS thread IDs already pinned via `perf_hooks::pin_sim_worker_thread()`.
static PINNED_HELPER_TIDS: [AtomicU32; PINNED_HELPER_SLOTS] =
    [const { AtomicU32::new(0) }; PINNED_HELPER_SLOTS];

/// Pin the calling `PATH_PARALLEL` helper `JobThread` once to `SIM_MASK` (P-cores on hybrid Intel CPUs,
/// same CCD on multi-CCD AMD, sparing `MoveWorker`'s primary core and Presentation core).
#[inline]
fn pin_helper_once() {
    let tid = os::thread_id();
    if tid == 0 {
        return;
    }
    for slot in &PINNED_HELPER_TIDS {
        let cur = slot.load(Ordering::Acquire);
        if cur == tid {
            return;
        }
        if cur == 0 {
            if slot.compare_exchange(0, tid, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                let _ = perf_hooks::pin_sim_worker_thread();
                return;
            }
            if slot.load(Ordering::Acquire) == tid {
                return;
            }
        }
    }
}

/// A helper job (X4's thunk calls it with its token on a JobThread).
pub fn helper(t: Address) {
    pin_helper_once();
    STATE.counters.helper_starts.fetch_add(1, Ordering::SeqCst);
    let phase = || read(t, offset_of!(Token, phase));
    let wait = |over: &dyn Fn() -> bool, help: fn(Address) -> bool| {
        sleep::until(&sleep::HELPERS, over, || {
            let helped = help(t);
            if helped {
                sleep::PATHING.wake();
            }
            helped
        });
    };
    wait(&|| phase() != 0, help_walk_lists);
    if phase() == PHASE_KEYS {
        keys_work(t);
        sleep::PATHING.wake();
    }
    wait(&|| phase() != PHASE_KEYS, help_hashes);
    let ran = work(t);
    sleep::PATHING.wake();
    if read(t, offset_of!(Token, own)) != 0 {
        wait(&|| phase() == PHASE_TAIL, help_walk_check);
        tail_work(t);
        sleep::PATHING.wake();
    }
    if ran != 0 {
        STATE.counters.helper_groups.fetch_add(i64::from(ran), Ordering::SeqCst);
    } else {
        STATE.counters.helper_late.fetch_add(1, Ordering::SeqCst);
    }
    t.offset(offset_of!(Token, refs)).decrement_i32();
}

/// A free token taken (its refs 0 -> 1); when every one is held, the pathing thread's own (counted).
pub fn token_take() -> Address {
    for i in 0..TOKENS {
        let t = token_at(i);
        if t.offset(offset_of!(Token, refs)).compare_exchange_i32(0, 1) == 0 {
            return t;
        }
    }
    STATE.timings.no_token.bump();
    let own = token_at(TOKENS);
    own.offset(offset_of!(Token, refs)).store_plain::<i32>(1);
    own
}

#[cfg(test)]
mod tests {
    use super::{
        CHEAP_SINGLETON_MAX_CHUNK, ChunkTier, FULL_SINGLETON_MAX_CHUNK, clamp_chunk, next_chunk_size,
    };

    /// Coalesced chunk claiming partitions all indices cleanly without overlap or overshoot.
    #[test]
    fn clamp_chunk_covers_range_exactly() {
        assert_eq!(clamp_chunk(0, 1, 35), Some((0, 1)));
        assert_eq!(clamp_chunk(1, 16, 35), Some((1, 17)));
        assert_eq!(clamp_chunk(17, 16, 35), Some((17, 33)));
        assert_eq!(clamp_chunk(33, 16, 35), Some((33, 35)));
        assert_eq!(clamp_chunk(35, 16, 35), None);
        assert_eq!(clamp_chunk(-1, 16, 35), None);
    }

    /// Guided chunking scales up for cheap singletons and tapers smoothly to 1 at the pass tail.
    #[test]
    fn next_chunk_size_scales_and_tapers() {
        assert_eq!(next_chunk_size(ChunkTier::Multi, 4000), 1);
        assert_eq!(next_chunk_size(ChunkTier::FullSingleton, 1000), FULL_SINGLETON_MAX_CHUNK);
        assert_eq!(next_chunk_size(ChunkTier::FullSingleton, 12), 1);
        assert_eq!(next_chunk_size(ChunkTier::CheapSingleton, 3000), CHEAP_SINGLETON_MAX_CHUNK);
        assert_eq!(next_chunk_size(ChunkTier::CheapSingleton, 64), 4);
        assert_eq!(next_chunk_size(ChunkTier::CheapSingleton, 15), 1);
        assert_eq!(next_chunk_size(ChunkTier::CheapSingleton, 0), 1);
    }
}

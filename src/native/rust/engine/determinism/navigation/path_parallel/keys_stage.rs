//! Step 2 of the walk, the key stage, on any thread of the pass (each task's own fields only): every task's
//! portable key, path_lean's class, its formation leader and its empty command list, through a pipeline of
//! prefetches LOOK tasks apart (the agent's lines, then its object's runtime ID and formation vector, then
//! the leader and the identity cache entry); and path_pass's tail stage, claimed the same way (C:
//! ppar_keys_range, ppar_keys_work, ppar_tail_work).
use core::mem::offset_of;

use x4::data::{formation, linear_flight_control_model, navigation_agent};
use x4::guard::{self, Filter};
use x4::mem::prefetch;
use x4::{Address, image, perf_hooks};

use super::super::path_pass;
use super::c_api;
use super::state::STATE;
use super::tables_make::fail_at;
use super::types::{IdentityFn, KEY_CHUNK, LOOK, List, MAX_BATCHES, Node, Task, Token};
use super::{leavers, leavers_alone};
use crate::perf::pipe_far::lists::{Kept, Linker, Ship};
use crate::perf::pipe_far::quiet::Asker;
use crate::perf::pipe_far::timer::Timer;
use crate::perf::v3_register::{
    self,
    asks::Keeper,
    carry::{self, Carrier, Wrong},
};

/// The pipeline's ring of per-task values (four stages of LOOK tasks).
const RING: usize = 4 * LOOK as usize;
/// The runtime ID in an object.
const OBJECT_ID: usize = 8;
/// Agent timestamp offset read by `QUEUE_WAYPOINT_EVENTS` (`+0x4b8`).
const AGENT_SYNC_TIME_4B8: usize = 0x4b8;
/// Balanced key/tail stage chunk width under `X4MP_OWN_PATH=2` (proven optimal vs 128/512 on live soak3).
const FAST_KEY_CHUNK: u32 = 256;
/// Minimum task count before switching from `KEY_CHUNK` to `FAST_KEY_CHUNK` under `X4MP_OWN_PATH=2`.
const FAST_KEY_CHUNK_MIN_TASKS: u32 = 1024;

/// The tasks whose rows are carried over in one go, before the visits of the others.
const CARRY_BLOCK: u32 = 256;

/// Effective chunk width for key and tail stages (`FAST_KEY_CHUNK` in active OwnPath mode on large passes).
pub fn effective_key_chunk(configured: u32, ntasks: u32, fast_mode: bool) -> u32 {
    if fast_mode && configured == KEY_CHUNK && ntasks >= FAST_KEY_CHUNK_MIN_TASKS {
        FAST_KEY_CHUNK
    } else {
        configured
    }
}

/// The values one task carries through the pipeline.
struct Ring {
    /// Its number (the visit's own, but in a quick pass of X4MP_V3_REGISTER).
    task: [u32; RING],
    /// Its agent address (cached from `stage_lines` to avoid 3x reloads from 400 KiB `ppar_tasks`).
    agent: [usize; RING],
    /// Its object (0: none).
    object: [usize; RING],
    /// Its formation (0: none).
    formation: [usize; RING],
    /// Its flight model (0: none or not queried).
    model: [usize; RING],
    /// Its runtime ID (0: none).
    runtime: [u64; RING],
    /// Its formation's members' vector start (0: no members).
    begin: [usize; RING],
}

/// Chunk-invariant pointers and flags hoisted once per `keys_range` call.
struct KeyCtx {
    /// Base of `ppar_tasks`.
    tasks: Address,
    /// Base of `ppar_ids`.
    ids: Address,
    /// Base of `ppar_klass`.
    klass: Address,
    /// Base of `ppar_leaders`.
    leaders: Address,
    /// Base of `ppar_task_heads`.
    heads: Address,
    /// Optional test identity override.
    identity: Option<IdentityFn>,
    /// Hoisted `pdock_mode`.
    dock_mode: i32,
    /// Direct pointer to `pdock_flag` (`NULL` when unavailable).
    dock_flag_base: Address,
    /// Direct pointer to `pdock_steer` (`NULL` when unavailable).
    dock_steer_base: Address,
    /// Whether `path_pass` owns this pass.
    own_pass: bool,
    /// True in `X4MP_OWN_PATH=2` live passes (outer `guard::catch` already guards plain loads).
    fast_reads: bool,
    /// Address of `U::Path::LinearFlightControlModel` vtable when `fast_reads` is active (0: unchecked).
    linear_vtable: usize,
    /// Direct Rust `path_pass` sync context when `own_pass` and Rust `path_pass` share this pass.
    sync_fast: Option<path_pass::agent_sync::SyncFast>,
    /// X4MP_UNDOCK_LAST, for the ships that leave a dock (`leavers_alone`).
    undock_last: u32,
    /// Hoisted `Job.third` flag per batch (`0..pass_batches`) to avoid per-task C FFI lookups.
    batch_third: [u8; MAX_BATCHES],
}

impl KeyCtx {
    /// Snapshot chunk-invariant state once before entering the 4-stage pipeline loop.
    fn capture() -> Self {
        let tables = &STATE.tables;
        let identity = STATE.tests.identity.get();
        let fast_reads = perf_hooks::m2_own_path_mode() == 2 && identity.is_none();
        let pass_mgr = c_api::pass_manager();
        let own_pass = !pass_mgr.is_null();
        let linear_vtable = if fast_reads
            && !image::base().is_null()
            && image::mapped(linear_flight_control_model::global::VTABLE.rva)
        {
            image::address(linear_flight_control_model::global::VTABLE.rva).value()
        } else {
            0
        };
        let sync_fast = if own_pass && fast_reads && path_pass::c_api::manager() == pass_mgr {
            Some(path_pass::agent_sync::SyncFast::capture())
        } else {
            None
        };
        let mut batch_third = [0u8; MAX_BATCHES];
        if sync_fast.is_some() {
            let n = (STATE.pass_batches.get() as usize).min(MAX_BATCHES);
            for (b, slot) in batch_third.iter_mut().enumerate().take(n) {
                *slot = STATE.jobs.at(b).third;
            }
        }
        let dock_mode = c_api::dock_mode();
        let (dock_flag_base, dock_steer_base) = if fast_reads {
            (c_api::dock_flag_base(), c_api::dock_steer_base())
        } else {
            (Address::NULL, Address::NULL)
        };
        Self {
            tasks: Address::new(tables.tasks.get() as usize),
            ids: Address::new(tables.ids.get() as usize),
            klass: Address::new(tables.klass.get() as usize),
            leaders: Address::new(tables.leaders.get() as usize),
            heads: Address::new(tables.task_heads.get() as usize),
            identity,
            dock_mode,
            dock_flag_base,
            dock_steer_base,
            own_pass,
            fast_reads,
            linear_vtable,
            sync_fast,
            undock_last: leavers::mode(),
            batch_third,
        }
    }

    /// Address of task `i` in `ppar_tasks`.
    #[inline]
    fn task_at(&self, i: u32) -> Address {
        self.tasks.offset(i as usize * size_of::<Task>())
    }
}

/// Stage 1 of visit `s`, task `i`: its agent cached in `ring` and its object, formation, and sync lines prefetched.
#[inline]
fn stage_lines(ctx: &KeyCtx, ring: &mut Ring, s: u32, i: u32) {
    let r = (s as usize) & (RING - 1);
    ring.task[r] = i;
    let raw_agent = ctx.task_at(i).load_plain::<usize>();
    ring.agent[r] = raw_agent;
    let agent = Address::new(raw_agent);
    prefetch(agent.offset(navigation_agent::COMPONENT));
    prefetch(agent.offset(navigation_agent::FORMATION));
    if ctx.undock_last == leavers::ALONE {
        prefetch(agent.offset(leavers::AGENT_LIES_IN));
    }
    if let Some(ref sf) = ctx.sync_fast
        && sf.inline_sync
    {
        prefetch(agent.offset(sf.write_eta_off));
        prefetch(agent.offset(AGENT_SYNC_TIME_4B8));
        prefetch(agent.offset(sf.read_time_off));
    }
}

/// Stage 2 of visit `s`: its object, flight model prefetch, and formation; their lines asked for.
#[inline]
fn stage_object(ctx: &KeyCtx, ring: &mut Ring, s: u32) {
    let r = (s as usize) & (RING - 1);
    let agent = Address::new(ring.agent[r]);
    let formation = agent.offset(navigation_agent::FORMATION).load_plain::<usize>();
    let object = if ctx.fast_reads {
        agent.offset(navigation_agent::COMPONENT).load_plain::<usize>()
    } else {
        c_api::actor_word(agent.offset(navigation_agent::COMPONENT)) as usize
    };
    ring.object[r] = object;
    ring.formation[r] = formation;
    if object != 0 {
        prefetch(Address::new(object).offset(OBJECT_ID));
    }
    if formation != 0 {
        prefetch(Address::new(formation).offset(formation::MEMBERS));
    }
    let mut model = 0usize;
    if ctx.dock_mode != 0 || ctx.own_pass {
        model = agent.offset(navigation_agent::FLIGHT_MODEL).load_plain::<usize>();
        if model != 0 {
            prefetch(Address::new(model));
        }
    }
    ring.model[r] = model;
}

/// Stage 3 of visit `s`: its runtime ID (its identity entry asked for) and its formation's members' vector.
#[inline]
fn stage_runtime(
    ctx: &KeyCtx,
    ring: &mut Ring,
    key_reader: Option<&crate::determinism::creation::world_identity::PassKeyReader>,
    s: u32,
) {
    let r = (s as usize) & (RING - 1);
    let object = ring.object[r];
    let runtime = if object == 0 {
        0
    } else if ctx.fast_reads {
        Address::new(object).offset(OBJECT_ID).load_plain::<u64>()
    } else {
        c_api::actor_word(Address::new(object).offset(OBJECT_ID))
    };
    ring.runtime[r] = runtime;
    if runtime != 0 && ctx.identity.is_none() {
        if let Some(reader) = key_reader {
            reader.prefetch(runtime);
        } else {
            c_api::identity_prefetch(runtime);
        }
    }
    let mut begin = 0;
    if ring.formation[r] != 0 {
        let members = Address::new(ring.formation[r]).offset(formation::MEMBERS);
        let b0 = members.load_plain::<usize>();
        let b1 = members.offset(8).load_plain::<usize>();
        if b0 != 0 && b1 > b0 {
            begin = b0;
            prefetch(Address::new(b0));
        }
    }
    ring.begin[r] = begin;
}

/// Task `i`'s command list (its row at `k`) is empty.
#[inline]
fn no_commands(ctx: &KeyCtx, k: Address, i: u32) {
    let head = ctx.heads.offset(i as usize * size_of::<Node>());
    head.offset(offset_of!(Node, next)).store_plain::<usize>(head.value());
    head.offset(offset_of!(Node, prev)).store_plain::<usize>(head.value());
    let list = k.offset(offset_of!(Task, list));
    list.offset(offset_of!(List, head)).store_plain::<usize>(head.value());
    list.offset(offset_of!(List, size)).store_plain::<u64>(0);
}

/// Stage 4 of visit `s`: its key, class, leader and empty command list; path_pass's sync of the agent when the
/// pass is that module's.
#[inline]
fn stage_key(
    ctx: &KeyCtx,
    ring: &Ring,
    key_reader: Option<&mut crate::determinism::creation::world_identity::PassKeyReader>,
    s: u32,
) {
    let r = (s as usize) & (RING - 1);
    let i = ring.task[r];
    let k = ctx.task_at(i);
    let agent = ring.agent[r];
    let mut klass = 0u32;
    let id = match ctx.identity {
        Some(identity) => identity(agent as *const u8),
        None if ring.runtime[r] != 0 => {
            if let Some(reader) = key_reader {
                let (key, cls) = reader.key_unlocked(ring.runtime[r]);
                klass = cls;
                key
            } else {
                c_api::identity_key(ring.runtime[r], &raw mut klass)
            }
        }
        None => 0,
    };
    k.offset(offset_of!(Task, mapped)).store_plain::<u8>(u8::from(id != 0));
    ctx.ids.offset(i as usize * size_of::<u64>()).store_plain::<u64>(id);
    ctx.klass.offset(i as usize * size_of::<u32>()).store_plain::<u32>(if ctx.identity.is_some() {
        u32::MAX
    } else {
        klass
    });
    let leader = if ring.begin[r] != 0 { Address::new(ring.begin[r]).load_plain::<usize>() } else { 0 };
    ctx.leaders.offset(i as usize * size_of::<usize>()).store_plain::<usize>(leader);
    no_commands(ctx, k, i);
    leavers_alone::look(ctx.undock_last, Address::new(agent));
    let known_linear = ctx.linear_vtable != 0
        && ring.model[r] != 0
        && Address::new(ring.model[r]).load_plain::<usize>() == ctx.linear_vtable;
    super::dock_group::key_with_mode_direct(
        i,
        Address::new(agent),
        ctx.dock_mode,
        known_linear,
        ctx.dock_flag_base,
        ctx.dock_steer_base,
    );
    if ctx.own_pass {
        if let Some(ref sf) = ctx.sync_fast {
            let batch = usize::from(k.offset(offset_of!(Task, batch)).load_plain::<u16>());
            let third = if batch < MAX_BATCHES { ctx.batch_third[batch] } else { 0 };
            path_pass::agent_sync::agent_fast(i, k, Address::new(agent), third, known_linear, sf);
        } else {
            c_api::pass_agent(k.as_c().cast());
        }
    }
}

/// One thread's questions about the far ships, made at its first chunk.
pub(super) struct Asks {
    /// X4MP_PIPE_FAR's (None: off).
    far: Option<Asker>,
    /// X4MP_V3_REGISTER's (None: off).
    keep: Option<Keeper>,
    /// X4MP_V3_CARRY's: the last pass's rows go over (None: not in this pass).
    carry: Option<Carrier>,
}

impl Asks {
    /// For a thread's chunks: the batches whose ships X4 may update cheaply are the far ones.
    fn capture() -> Self {
        let batches = (STATE.pass_batches.get() as usize).min(MAX_BATCHES);
        let far = || {
            (0..batches).map(|b| {
                let batch = STATE.jobs.at(b).batch;
                batch != 0 && Address::new(batch).load_plain::<u8>() != 0
            })
        };
        let time = STATE.time.get();
        Self {
            far: Asker::capture(time, far()),
            keep: Keeper::capture(time, far()),
            carry: Carrier::capture(far()),
        }
    }
}

/// Task `i` is about to dock (after its key).
#[inline]
fn docks(ctx: &KeyCtx, i: u32) -> bool {
    ctx.dock_mode != 0
        && (if ctx.dock_flag_base.is_null() {
            c_api::dock_flag(i)
        } else {
            ctx.dock_flag_base.offset(i as usize).load_plain::<u8>()
        }) != 0
}

/// Task `i`'s batch.
#[inline]
fn batch_of(ctx: &KeyCtx, i: u32) -> u16 {
    ctx.task_at(i).offset(offset_of!(Task, batch)).load_plain::<u16>()
}

/// Visit `s` asked whether its cheap update would change anything, after its sync and its dock flag.
#[inline]
fn far_ask(ctx: &KeyCtx, ring: &Ring, far: &mut Asker, s: u32) {
    let r = (s as usize) & (RING - 1);
    let i = ring.task[r];
    far.ask(i, batch_of(ctx, i), ring.agent[r], docks(ctx, i));
}

/// Visit `s` after its key, sync and stamp (`plain`: only stored): awake or asleep.
#[inline]
fn keep_ask(ctx: &KeyCtx, ring: &Ring, keep: &mut Keeper, s: u32, plain: bool) {
    let r = (s as usize) & (RING - 1);
    let i = ring.task[r];
    keep.ask(i, batch_of(ctx, i), ring.agent[r], docks(ctx, i), plain);
}

/// Visit `s`'s links and stamp, after its key and its sync; true: its controller's refresh only stored its stamp.
#[inline]
fn far_link(ctx: &KeyCtx, ring: &Ring, links: &mut Linker, s: u32) -> bool {
    let r = (s as usize) & (RING - 1);
    let i = ring.task[r];
    let task = ctx.task_at(i);
    links.link(&Ship {
        i,
        batch: task.offset(offset_of!(Task, batch)).load_plain::<u16>(),
        node: task.offset(offset_of!(Task, node)).load_plain::<usize>(),
        agent: ring.agent[r],
        object: ring.object[r],
        key: ctx.ids.offset(i as usize * size_of::<u64>()).load_plain::<u64>(),
        klass: ctx.klass.offset(i as usize * size_of::<u32>()).load_plain::<u32>(),
    })
}

/// Task `i`'s row from what the last pass knew (X4MP_V3_CARRY): what `stage_key` and `far_link` write for a ship that
/// sleeps on, without a look at it.
#[inline]
fn row_goes_over(ctx: &KeyCtx, links: &mut Linker, i: u32, kept: &Kept) {
    let k = ctx.task_at(i);
    k.offset(offset_of!(Task, mapped)).store_plain::<u8>(1);
    ctx.ids.offset(i as usize * size_of::<u64>()).store_plain::<u64>(kept.key);
    ctx.klass.offset(i as usize * size_of::<u32>()).store_plain::<u32>(kept.klass);
    ctx.leaders.offset(i as usize * size_of::<usize>()).store_plain::<usize>(0);
    no_commands(ctx, k, i);
    // it is not about to dock, and nobody asks whether it steers
    super::dock_group::key_with_mode_direct(
        i,
        Address::NULL,
        0,
        true,
        ctx.dock_flag_base,
        ctx.dock_steer_base,
    );
    links.carries(i, kept);
}

/// Tasks `lo..hi` whose ships sleep on get their rows; the others into `visits`, how many.
fn carry_range(
    ctx: &KeyCtx,
    carry: &mut Carrier,
    links: &mut Linker,
    lo: u32,
    hi: u32,
    visits: &mut [u32; CARRY_BLOCK as usize],
) -> u32 {
    let mut n = 0;
    for i in lo..hi {
        if i + LOOK < hi {
            carry.lines(ctx.task_at(i + LOOK).load_plain::<usize>());
        }
        let task = ctx.task_at(i).load_plain::<Task>();
        if let Some(kept) = carry.known(i, &task, links) {
            row_goes_over(ctx, links, i, &kept);
            carry.sleeps_on(i);
        } else {
            visits[n as usize] = i;
            n += 1;
        }
    }
    carry.visited(n);
    n
}

/// Tasks `lo..hi`, all visited: what `carry_range` would have written, against what the visits did.
fn carry_compare(ctx: &KeyCtx, carry: &mut Carrier, links: &Linker, lo: u32, hi: u32) {
    for i in lo..hi {
        let task = ctx.task_at(i).load_plain::<Task>();
        let Some(kept) = carry.known(i, &task, links) else { continue };
        let key = ctx.ids.offset(i as usize * size_of::<u64>()).load_plain::<u64>();
        let klass = ctx.klass.offset(i as usize * size_of::<u32>()).load_plain::<u32>();
        let leader = ctx.leaders.offset(i as usize * size_of::<usize>()).load_plain::<usize>();
        carry.compare(
            i,
            [
                (Wrong::Key, (key, klass) == (kept.key, kept.klass) && task.mapped == 1),
                (Wrong::Leader, leader == 0),
                (Wrong::Dock, !docks(ctx, i)),
                (Wrong::Links, links.agrees(i, &kept)),
                (Wrong::Events, task.list.size == 0),
            ],
        );
    }
}

/// Keys of visits `lo..hi` (any thread of the pass); false: a fault (C's `__try`). `asks`: the thread's questions,
/// made at its first chunk.
pub(super) fn keys_range(lo: u32, hi: u32, asks: &mut Option<Asks>) -> bool {
    guard::catch(Filter::Any, || {
        let ctx = KeyCtx::capture();
        let asks = asks.get_or_insert_with(Asks::capture);
        let batches = (STATE.pass_batches.get() as usize).min(MAX_BATCHES);
        let mut links = Linker::capture((0..batches).map(|b| STATE.jobs.at(b).first));
        let mut carry = asks.carry.take();
        if let (Some(carry), Some(links)) = (&mut carry, &mut links)
            && !carry.compares()
        {
            let mut list = [0u32; CARRY_BLOCK as usize];
            let mut from = lo;
            while from < hi {
                let to = hi.min(from + CARRY_BLOCK);
                let n = carry_range(&ctx, carry, links, from, to, &mut list);
                let order = Address::new(list.as_ptr() as usize);
                visit_range(&ctx, asks, Some(&mut *links), Some(order), 0, n);
                from = to;
            }
        } else {
            visit_range(&ctx, asks, links.as_mut(), v3_register::order(), lo, hi);
        }
        if let (Some(carry), Some(links)) = (&mut carry, &links)
            && carry.compares()
        {
            carry_compare(&ctx, carry, links, lo, hi);
        }
        if let Some(carry) = &mut carry {
            carry.done();
        }
        asks.carry = carry;
        if let Some(links) = &links {
            links.done();
        }
    })
    .is_ok()
}

/// Visits `lo..hi` of `order` (`v3_register::task_of`) through the pipeline.
fn visit_range(
    ctx: &KeyCtx,
    asks: &mut Asks,
    mut links: Option<&mut Linker>,
    order: Option<Address>,
    lo: u32,
    hi: u32,
) {
    if lo >= hi {
        return;
    }
    let mut key_reader =
        ctx.fast_reads.then(crate::determinism::creation::world_identity::PassKeyReader::capture);
    let Asks { far, keep, .. } = asks;
    let mut timer = Timer::begin(lo, far.is_some());
    let mut ring = Ring {
        task: [0; RING],
        agent: [0; RING],
        object: [0; RING],
        formation: [0; RING],
        model: [0; RING],
        runtime: [0; RING],
        begin: [0; RING],
    };
    for s in lo..hi + 3 * LOOK {
        if s < hi {
            stage_lines(ctx, &mut ring, s, v3_register::task_of(order, s));
            let agent = Address::new(ring.agent[(s as usize) & (RING - 1)]);
            if let Some(far) = far.as_ref() {
                far.lines(agent);
            }
            if let Some(keep) = keep.as_ref() {
                keep.lines(agent);
            }
        }
        if s >= lo + LOOK && s - LOOK < hi {
            stage_object(ctx, &mut ring, s - LOOK);
            if let Some(links) = &links {
                links.lines(ring.object[((s - LOOK) as usize) & (RING - 1)]);
            }
        }
        if s >= lo + 2 * LOOK && s - 2 * LOOK < hi {
            stage_runtime(ctx, &mut ring, key_reader.as_ref(), s - 2 * LOOK);
            if let Some(far) = far.as_ref() {
                let r = ((s - 2 * LOOK) as usize) & (RING - 1);
                far.second_lines(Address::new(ring.agent[r]), ring.formation[r]);
            }
            if let Some(links) = &links {
                let r = ((s - 2 * LOOK) as usize) & (RING - 1);
                links.second_lines(ring.agent[r], ring.object[r]);
            }
        }
        if s >= lo + 3 * LOOK {
            timer.lap(0);
            stage_key(ctx, &ring, key_reader.as_mut(), s - 3 * LOOK);
            timer.lap(1);
            if let Some(far) = far.as_mut() {
                far_ask(ctx, &ring, far, s - 3 * LOOK);
            }
            timer.lap(2);
            let plain = match links.as_deref_mut() {
                Some(links) => far_link(ctx, &ring, links, s - 3 * LOOK),
                None => false,
            };
            if let Some(keep) = keep.as_mut() {
                keep_ask(ctx, &ring, keep, s - 3 * LOOK, plain);
            }
            timer.lap(3);
        }
    }
    timer.done(hi - lo);
}

/// A field of token `t` (C's `&t->field`).
fn field(t: Address, offset: usize) -> Address {
    t.offset(offset)
}

/// An interlocked read of a token's field (C's InterlockedCompareExchange(x, 0, 0)).
fn read(at: Address) -> i32 {
    at.compare_exchange_i32(0, 0)
}

/// The next piece of a stage of `visits` claimed (C's InterlockedIncrement(next) - 1), or None when every piece is taken.
fn claim(t: Address, next: usize, chunks: usize, visits: impl Fn() -> u32) -> Option<(u32, u32)> {
    let c = field(t, next).increment_i32() - 1;
    if c >= read(field(t, chunks)) {
        return None;
    }
    let n = visits();
    let chunk = effective_key_chunk(STATE.key_chunk.get(), n, perf_hooks::m2_own_path_mode() == 2);
    let lo = (c as u32).wrapping_mul(chunk);
    Some((lo, if lo + chunk < n { lo + chunk } else { n }))
}

/// Pieces of the key stage of `t`'s pass claimed until none is left (the pathing thread, every helper in
/// time).
pub fn keys_work(t: Address) {
    let mut saved = 0u64;
    let own = read(field(t, offset_of!(Token, own))) != 0;
    if own && c_api::stage_enter(&raw mut saved) == 0 {
        return; // no TLS block: the other threads take the pieces
    }
    let mut asks = None;
    let visits = || v3_register::visits(STATE.ntasks.get());
    while let Some((lo, hi)) = claim(t, offset_of!(Token, key_next), offset_of!(Token, key_chunks), visits) {
        if !keys_range(lo, hi, &mut asks) {
            // C's InterlockedExchange(&t->key_fault, 1): only ever set to 1 during the stage
            field(t, offset_of!(Token, key_fault)).compare_exchange_i32(0, 1);
        }
        field(t, offset_of!(Token, key_done)).increment_i32();
    }
    if let Some(Asks { far, keep, .. }) = &asks {
        if let Some(far) = far {
            far.done();
        }
        if let Some(keep) = keep {
            keep.done();
        }
    }
    if own {
        c_api::stage_leave(saved);
    }
}

/// path_pass's last stage: every agent's count once every update is over, claimed like the key stage.
pub fn tail_work(t: Address) {
    let visits = carry::tail_visits;
    while let Some((lo, hi)) = claim(t, offset_of!(Token, tail_next), offset_of!(Token, tail_chunks), visits)
    {
        if c_api::tail_range(lo, hi) == 0 {
            fail_at(c"pass_tail");
        }
        field(t, offset_of!(Token, tail_done)).increment_i32();
    }
}

#[cfg(test)]
mod tests {
    use super::{FAST_KEY_CHUNK, KEY_CHUNK, effective_key_chunk};

    /// Balanced chunking applies only in active OwnPath mode on large passes with the default chunk size.
    #[test]
    fn effective_key_chunk_preserves_overrides_and_small_passes() {
        assert_eq!(effective_key_chunk(KEY_CHUNK, 9919, true), FAST_KEY_CHUNK);
        assert_eq!(effective_key_chunk(KEY_CHUNK, 9919, false), KEY_CHUNK);
        assert_eq!(effective_key_chunk(KEY_CHUNK, 512, true), KEY_CHUNK);
        assert_eq!(effective_key_chunk(3, 9919, true), 3);
    }
}

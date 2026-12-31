//! Step 3 of the walk, on the pathing thread once every key piece is done (C: ppar_walk_finish,
//! ppar_make_schedule): the map in task order (an agent in two batches keeps its first task; the walk check
//! refuses such a pass), the unkeyed agents of each batch joined, the batches' order hashes, every formation
//! member with its leader when the leader is in the pass, the keyed turns' cheap flags, the groups; then the
//! schedule.
use core::mem::offset_of;

use x4::c::{slice, slice_mut};
use x4::mem::prefetch;
use x4::{Address, Cell, Ordering, os, perf_hooks};

use super::c_api;
use super::keyed_turns::keyed_cheap_fast;
use super::map_find::{map_get, map_get_at, map_put_at, slot_at, slot_of_masked, union_at};
use super::sleep;
use super::state::STATE;
use super::tables_make::{TOKEN_AUX, token_index, us};
use super::types::{Group, MAP, MAX_BATCHES, MAX_TASKS, ORDER_REVERSE, ORDER_SIZE, Slot, Task};
use crate::perf::pipe_far::{self, lists, quiet, third};
use crate::perf::pipe_path::early;
use crate::perf::sector_owner::paused::{HELD, Paused, may_sleep};
use crate::perf::v3_register;

/// FNV-1a's offset basis.
const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's prime.
const FNV_PRIME: u64 = 0x0100_0000_01b3;
/// The map's smallest size.
const MAP_SMALLEST: u32 = 1024;
/// How far ahead the map's slots are asked for (24 hides L3/NUMA latency on Zen3/Zen4/Raptor Lake).
const MAP_AHEAD: u32 = 24;
/// Power-of-two ring length holding precomputed map slot hashes `MAP_AHEAD` steps ahead.
const SLOT_RING_LEN: usize = 32;
/// Mask for indexing the precomputed slot ring buffer.
const SLOT_RING_MASK: usize = SLOT_RING_LEN - 1;
/// Direct-mapped L1 leader cache slots in `leaders_and_turns` (power of two).
const LEADER_CACHE_SLOTS: usize = 4;
/// Number of `u64` words in the L1-resident `FULL_BITS` bitset covering `MAX_TASKS`.
const FULL_WORDS: usize = MAX_TASKS / 64;
/// Relative cost weight of a full update vs a cheap update for LPT group scheduling (`X4MP_OWN_PATH=2`).
const FULL_WORK_WEIGHT: u32 = 4;
/// L1-resident direct counting buckets (`0..128`) for `radix_schedule`; larger keys use the sorted overflow tail.
const RADIX_BUCKETS: usize = 128;

/// Active token address for helper-overlapped parallel `batch_hashes` (0 when synchronous).
static ACTIVE_HASH_TOKEN: Cell<usize> = Cell::new(0);
/// Compact per-task `is_full` (`cheap == 0`) bitset populated by `leaders_and_turns` and read by `groups_build`
/// (pathing thread only; 1.25 KiB for 10,000 tasks — avoids a 400 KiB rescan of `ppar_tasks` in `groups_build`).
static FULL_BITS: Cell<[u64; FULL_WORDS]> = Cell::new([0; FULL_WORDS]);

/// FNV-1a over `bytes` from `hash` (C's path_det_fnv).
#[inline]
fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Compute one batch's FNV-1a key hash over `ids[first .. first + count]`.
#[inline]
fn hash_one_batch(ids_base: Address, first: u32, count: u32) -> u64 {
    let mut bh = FNV_BASIS;
    for i in 0..count {
        let key = ids_base.offset((first + i) as usize * size_of::<u64>()).load_plain::<u64>();
        bh = fnv(bh, &key.to_le_bytes());
    }
    bh
}

/// Publish helper-overlapped batch hashing for `t` immediately after `PHASE_KEYS` completes.
pub fn begin_parallel_hashes(t: Address, batches: u32) {
    let Some(idx) = token_index(t) else {
        ACTIVE_HASH_TOKEN.set(0);
        return;
    };
    let n = (batches as usize).min(MAX_BATCHES) as u32;
    let aux = &TOKEN_AUX[idx];
    aux.hash_next.store(0, Ordering::Relaxed);
    aux.hash_done.store(0, Ordering::Relaxed);
    aux.hash_total.store(n, Ordering::Relaxed);
    aux.hash_ready.store(1, Ordering::Release);
    ACTIVE_HASH_TOKEN.set(t.value());
}

/// Claim and hash any remaining batches for token `t` (safe for waiting helpers and the pathing thread).
pub fn help_hashes(t: Address) -> bool {
    let Some(idx) = token_index(t) else {
        return false;
    };
    let aux = &TOKEN_AUX[idx];
    if aux.hash_ready.load(Ordering::Acquire) == 0 {
        return false;
    }
    let total = aux.hash_total.load(Ordering::Relaxed);
    let ids_base = Address::new(STATE.tables.ids.get() as usize);
    let mut did = false;
    loop {
        let b = aux.hash_next.fetch_add(1, Ordering::Relaxed);
        if b >= total {
            break;
        }
        let j = STATE.jobs.at(b as usize);
        let bh = hash_one_batch(ids_base, j.first, j.count);
        aux.hash_results[b as usize].store(bh, Ordering::Release);
        aux.hash_done.fetch_add(1, Ordering::Release);
        did = true;
    }
    did
}

/// Drain and deactivate any active helper-overlapped batch hash stage when `pass()` aborts before `walk_finish()`.
pub fn cancel_parallel_hashes(t: Address) {
    let token_val = ACTIVE_HASH_TOKEN.get();
    if token_val == 0 {
        return;
    }
    ACTIVE_HASH_TOKEN.set(0);
    if let Some(idx) = token_index(t) {
        let aux = &TOKEN_AUX[idx];
        let _ = help_hashes(t);
        let total = aux.hash_total.load(Ordering::Relaxed);
        sleep::joined(|| aux.hash_done.load(Ordering::Acquire) >= total);
        aux.hash_ready.store(0, Ordering::Release);
    }
}

/// Join helper-overlapped batch hashing (or compute synchronously when standalone) and fold into pass hash.
fn finish_batch_hashes() -> u64 {
    let token_val = ACTIVE_HASH_TOKEN.get();
    if token_val != 0 {
        ACTIVE_HASH_TOKEN.set(0);
        let t = Address::new(token_val);
        if let Some(idx) = token_index(t) {
            let aux = &TOKEN_AUX[idx];
            let _ = help_hashes(t);
            let total = aux.hash_total.load(Ordering::Relaxed);
            sleep::joined(|| aux.hash_done.load(Ordering::Acquire) >= total);
            aux.hash_ready.store(0, Ordering::Release);
            let mut hash = FNV_BASIS;
            for b in 0..total as usize {
                let mut j = STATE.jobs.at(b);
                let bh = aux.hash_results[b].load(Ordering::Acquire);
                j.hash = bh;
                STATE.jobs.set_at(b, j);
                hash = fnv(hash, &j.ordinal.to_le_bytes());
                hash = fnv(hash, &bh.to_le_bytes());
            }
            return hash;
        }
    }
    batch_hashes()
}

/// Entry `i` of a u32 table.
#[inline]
fn word(base: *mut u32, i: u32) -> Address {
    Address::new(base as usize).offset(i as usize * size_of::<u32>())
}

/// The map sized for `t` tasks, its epoch moved on (every slot empty again when the epoch wraps).
pub(super) fn map_open(t: u32) {
    let mut size = MAP_SMALLEST;
    while size < 2 * t && (size as usize) < MAP {
        size <<= 1;
    }
    STATE.map_mask.set(size - 1);
    let epoch = STATE.map_epoch.get().wrapping_add(1);
    STATE.map_epoch.set(epoch);
    if epoch == 0 {
        for s in 0..MAP as u32 {
            slot_at(s).store_plain(Slot { agent: 0, task: 0, epoch: 0 });
        }
        STATE.map_epoch.set(1);
    }
}

/// Every task in the map; each unkeyed task (or all when `all` is false) joined to its batch's first one;
/// their count. Reuses precomputed slot hashes across the `MAP_AHEAD` prefetch ring and walks batch ranges
/// to avoid per-task `Task.batch` loads.
pub(super) fn map_and_unkeyed_with_all(t: u32, all: bool) -> u64 {
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let parent_base = Address::new(STATE.tables.parent.get() as usize);
    let map_base = Address::new(STATE.tables.map.get() as usize);
    let mask = STATE.map_mask.get();
    let epoch = STATE.map_epoch.get();
    let mut slot_ring = [0u32; SLOT_RING_LEN];
    let prime = MAP_AHEAD.min(t);
    for k in 0..prime {
        let a = tasks_base.offset(k as usize * size_of::<Task>()).load_plain::<usize>();
        let s = slot_of_masked(a, mask);
        slot_ring[(k as usize) & SLOT_RING_MASK] = s;
        prefetch(map_base.offset(s as usize * size_of::<Slot>()));
    }
    let batches = (STATE.pass_batches.get() as usize).min(MAX_BATCHES);
    let mut unmapped = 0u64;
    if all {
        let mut unmapped_first = [u32::MAX; MAX_BATCHES];
        for i in 0..t {
            if i + MAP_AHEAD < t {
                let ahead = i + MAP_AHEAD;
                let a = tasks_base.offset(ahead as usize * size_of::<Task>()).load_plain::<usize>();
                let s = slot_of_masked(a, mask);
                slot_ring[(ahead as usize) & SLOT_RING_MASK] = s;
                prefetch(map_base.offset(s as usize * size_of::<Slot>()));
            }
            let k_addr = tasks_base.offset(i as usize * size_of::<Task>());
            let agent = k_addr.load_plain::<usize>();
            let mapped = k_addr.offset(offset_of!(Task, mapped)).load_plain::<u8>();
            parent_base.offset(i as usize * size_of::<u32>()).store_plain::<u32>(i);
            map_put_at(map_base, mask, epoch, slot_ring[(i as usize) & SLOT_RING_MASK], agent, i);
            if mapped == 0 {
                let b = usize::from(k_addr.offset(offset_of!(Task, batch)).load_plain::<u16>());
                unmapped += 1;
                if unmapped_first[b] == u32::MAX {
                    unmapped_first[b] = i;
                } else {
                    union_at(parent_base, unmapped_first[b], i);
                }
            }
        }
        if unmapped != 0 {
            for (b, &first) in unmapped_first.iter().enumerate().take(batches) {
                if first != u32::MAX {
                    let mut j = STATE.jobs.at(b);
                    j.unmapped_first = first;
                    STATE.jobs.set_at(b, j);
                }
            }
        }
    } else {
        for b in 0..batches {
            let mut j = STATE.jobs.at(b);
            let first = j.first;
            let end = first.saturating_add(j.count).min(t);
            if first >= end {
                continue;
            }
            j.unmapped_first = first;
            STATE.jobs.set_at(b, j);
            for i in first..end {
                if i + MAP_AHEAD < t {
                    let ahead = i + MAP_AHEAD;
                    let a = tasks_base.offset(ahead as usize * size_of::<Task>()).load_plain::<usize>();
                    let s = slot_of_masked(a, mask);
                    slot_ring[(ahead as usize) & SLOT_RING_MASK] = s;
                    prefetch(map_base.offset(s as usize * size_of::<Slot>()));
                }
                let agent = tasks_base.offset(i as usize * size_of::<Task>()).load_plain::<usize>();
                parent_base.offset(i as usize * size_of::<u32>()).store_plain::<u32>(first);
                map_put_at(map_base, mask, epoch, slot_ring[(i as usize) & SLOT_RING_MASK], agent, i);
            }
            unmapped += u64::from(end - first);
        }
    }
    unmapped
}

/// Every task in the map; each unkeyed task (or all when actor_all is off) joined to its batch's first one.
fn map_and_unkeyed(t: u32) -> u64 {
    map_and_unkeyed_with_all(t, c_api::actor_all_on() != 0)
}

/// Each batch's hash of its keys, and the pass's hash of the batches (synchronous fallback).
pub(super) fn batch_hashes() -> u64 {
    let ids_base = Address::new(STATE.tables.ids.get() as usize);
    batch_hashes_by(|b| {
        let j = STATE.jobs.at(b);
        hash_one_batch(ids_base, j.first, j.count)
    })
}

/// The same, each batch's hash from `of`.
pub(super) fn batch_hashes_by(of: impl Fn(usize) -> u64) -> u64 {
    let mut hash = FNV_BASIS;
    for b in 0..STATE.pass_batches.get() as usize {
        let bh = of(b);
        let mut j = STATE.jobs.at(b);
        j.hash = bh;
        STATE.jobs.set_at(b, j);
        hash = fnv(hash, &j.ordinal.to_le_bytes());
        hash = fnv(hash, &bh.to_le_bytes());
    }
    hash
}

/// Every formation member joined with its leader in the pass; the keyed turns' cheap flags; (members, full).
fn leaders_and_turns(t: u32) -> (u64, u32) {
    let now = u64::from(STATE.now.get());
    let tick_turn = if now != 0 { early::tick() % now } else { 0 };
    leaders_and_turns_with_turn(t, now, tick_turn)
}

/// Inner implementation of `leaders_and_turns` parameterized by `(now, tick_turn)` for unit tests.
///
/// Walks per-batch ranges (eliminating `Task.batch` loads), fast-paths self-leaders (`leader_agent == agent`)
/// without probing `ppar_map`, uses a 4-slot L1 leader cache for interleaved wingmen, skips `keyed_cheap_fast`
/// on `kind == 0` batches, and accumulates `FULL_BITS` in a register word.
pub(super) fn leaders_and_turns_with_turn(t: u32, now: u64, tick_turn: u64) -> (u64, u32) {
    let leaders_base = Address::new(STATE.tables.leaders.get() as usize);
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let ids_base = Address::new(STATE.tables.ids.get() as usize);
    let parent_base = Address::new(STATE.tables.parent.get() as usize);
    let map_base = Address::new(STATE.tables.map.get() as usize);
    let mask = STATE.map_mask.get();
    let epoch = STATE.map_epoch.get();
    let batches = (STATE.pass_batches.get() as usize).min(MAX_BATCHES);
    // first and last task, kind, then the turns: how many, and whose it is
    let mut batch_ranges = [(0u32, 0u32, 0u8, 0u64, 0u64); MAX_BATCHES];
    let jobs = if now != 0 { third::jobs() } else { None };
    let mut covered = 0u32;
    for (b, slot) in batch_ranges.iter_mut().enumerate().take(batches) {
        let j = STATE.jobs.at(b);
        let kind = if now != 0 && j.batch != 0 { Address::new(j.batch).load_plain::<u8>() } else { 0 };
        let end = j.first.saturating_add(j.count).min(t);
        let (turns, turn) = jobs.as_ref().and_then(|jobs| third::turn(jobs, b)).unwrap_or((now, tick_turn));
        *slot = (j.first, end, kind, turns, turn);
        covered = covered.max(end);
    }
    let mut slot_ring = [0u32; SLOT_RING_LEN];
    let prime = MAP_AHEAD.min(t);
    for k in 0..prime {
        let la = leaders_base.offset(k as usize * 8).load_plain::<usize>();
        if la != 0 {
            let s = slot_of_masked(la, mask);
            slot_ring[(k as usize) & SLOT_RING_MASK] = s;
            prefetch(map_base.offset(s as usize * size_of::<Slot>()));
        }
    }
    let (mut members, mut full) = (0u64, 0u32);
    // 4-slot direct-mapped L1 leader cache catches interleaved wingmen across formations without map probes.
    let mut lcache_agent = [0usize; LEADER_CACHE_SLOTS];
    let mut lcache_task: [Option<u32>; LEADER_CACHE_SLOTS] = [None; LEADER_CACHE_SLOTS];
    let mut lcache_id = [0u64; LEADER_CACHE_SLOTS];
    let full_words = (t as usize).div_ceil(64).min(FULL_WORDS);
    let mut far = quiet::Leaver::begin(if now != 0 { t } else { 0 });
    let mut register = v3_register::Turns::begin();
    let mut paused = Paused::begin();
    FULL_BITS.with_mut(|bits| {
        bits[..full_words].fill(0);
        let mut cur_word_idx = 0usize;
        let mut cur_word = 0u64;
        for &(first, end, kind, turns, turn) in batch_ranges.iter().take(batches) {
            for i in first..end {
                if i + MAP_AHEAD < t {
                    let ahead = i + MAP_AHEAD;
                    let ahead_leader = leaders_base.offset(ahead as usize * 8).load_plain::<usize>();
                    if ahead_leader != 0 {
                        let s = slot_of_masked(ahead_leader, mask);
                        slot_ring[(ahead as usize) & SLOT_RING_MASK] = s;
                        prefetch(map_base.offset(s as usize * size_of::<Slot>()));
                    }
                }
                let k_addr = tasks_base.offset(i as usize * size_of::<Task>());
                let leader_agent = leaders_base.offset(i as usize * 8).load_plain::<usize>();
                let mut leader_id = 0u64;
                let mut has_leader = false;
                let mut joins = None;
                if leader_agent != 0 {
                    let self_agent = k_addr.load_plain::<usize>();
                    let cslot = (leader_agent >> 6) & (LEADER_CACHE_SLOTS - 1);
                    if leader_agent == self_agent {
                        // Self-leader: skip 512 KiB map probe & no-op union; prime cache for wingmen. Its ID in a near
                        // batch too: a wingman in a far one takes it from here or from the map, as the cache's slot
                        // (an address) falls, and its turn must be the same either way.
                        let my_id = if now != 0 {
                            ids_base.offset(i as usize * size_of::<u64>()).load_plain::<u64>()
                        } else {
                            0
                        };
                        lcache_agent[cslot] = leader_agent;
                        lcache_task[cslot] = Some(i);
                        lcache_id[cslot] = my_id;
                        leader_id = my_id;
                        has_leader = true;
                        members += 1;
                    } else {
                        let found = if lcache_agent[cslot] == leader_agent {
                            leader_id = lcache_id[cslot];
                            lcache_task[cslot]
                        } else {
                            let f = map_get_at(
                                map_base,
                                mask,
                                epoch,
                                slot_ring[(i as usize) & SLOT_RING_MASK],
                                leader_agent,
                            );
                            let lid = match f {
                                Some(lt) if now != 0 => {
                                    ids_base.offset(lt as usize * size_of::<u64>()).load_plain::<u64>()
                                }
                                _ => 0,
                            };
                            lcache_agent[cslot] = leader_agent;
                            lcache_task[cslot] = f;
                            lcache_id[cslot] = lid;
                            leader_id = lid;
                            f
                        };
                        if found.is_some() {
                            joins = found;
                            has_leader = true;
                            members += 1;
                        }
                    }
                }
                let mut turn_key = 0;
                let mut waits = 0; // it is not its turn
                let cheap = if now != 0 {
                    if kind == 0 {
                        // Near batch: full update (`cheap == 0`) or none (`HELD`), skip `ids[i]` & `keyed_cheap_fast`.
                        let c = paused.near(k_addr.load_plain::<usize>());
                        k_addr.offset(offset_of!(Task, cheap)).store_plain::<u8>(c);
                        c
                    } else {
                        let key = if has_leader && leader_id != 0 {
                            leader_id
                        } else {
                            ids_base.offset(i as usize * size_of::<u64>()).load_plain::<u64>()
                        };
                        turn_key = key;
                        waits = keyed_cheap_fast(key, 1, turns, turn);
                        let agent = k_addr.load_plain::<usize>();
                        let rests = paused.rests(agent, key, leader_agent != 0);
                        let c = if paused.holds(agent) {
                            HELD
                        } else {
                            u8::from(waits != 0 || paused.keeps(agent) || rests)
                        };
                        k_addr.offset(offset_of!(Task, cheap)).store_plain::<u8>(c);
                        c
                    }
                } else {
                    k_addr.offset(offset_of!(Task, cheap)).load_plain::<u8>()
                };
                // A ship left out of the pass (X4MP_PIPE_FAR) joins no group: its update is not run. By its own turn, also
                // where the ship's sector stands (`paused`): a sleeper is visited then. One that is `HELD` does not sleep.
                let sleeps = may_sleep(waits != 0, cheap);
                let left =
                    now != 0 && (far.leaves(i, sleeps) | register.leaves(i, kind != 0, turn_key, sleeps));
                if let Some(leader) = joins
                    && !left
                {
                    union_at(parent_base, i, leader);
                }
                if cheap == 0 {
                    full += 1;
                    let w = (i as usize) >> 6;
                    if w != cur_word_idx {
                        bits[cur_word_idx] |= cur_word;
                        cur_word_idx = w;
                        cur_word = 0;
                    }
                    cur_word |= 1u64 << (i & 63);
                }
            }
        }
        if cur_word != 0 && cur_word_idx < full_words {
            bits[cur_word_idx] |= cur_word;
        }
    });
    far.done();
    register.done();
    paused.done();
    (members, full)
}

/// The groups: each root's tasks in the inline order (task index order), linked first..last; `Group.pad`
/// caches each group's exact full-update count for LPT scheduling; returns `(groups, largest)`.
///
/// Exploits the strict ascending invariant `parent[x] <= x` from `union_at`: sweeping `i = 0..t` guarantees
/// `parent[p]` is already the final root for every `p < i`, compressing the entire forest in O(1) per task
/// with zero `find_at` loops.
pub(super) fn groups_build(t: u32) -> (u32, u32) {
    let root_group = STATE.tables.root_group.get();
    let parent_base = Address::new(STATE.tables.parent.get() as usize);
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let groups_base = Address::new(STATE.tables.groups.get() as usize);
    let mut g = 0u32;
    let mut largest = 0u32;
    let far = pipe_far::pass_mode() == pipe_far::ON;
    let register = v3_register::leaving();
    FULL_BITS.with_mut(|bits| {
        let mut full_word = if t != 0 { bits[0] } else { 0 };
        for i in 0..t {
            let bit = i & 63;
            if bit == 0 && i != 0 {
                full_word = bits[(i as usize) >> 6];
            }
            let is_full = ((full_word >> bit) & 1) as u32;
            let p_addr = parent_base.offset(i as usize * size_of::<u32>());
            let p = p_addr.load_plain::<u32>();
            if p == i {
                word(root_group, i).store_plain::<u32>(g);
                groups_base.offset(g as usize * size_of::<Group>()).store_plain(Group {
                    first: i,
                    last: i,
                    // a ship left out counts none: alone in its group, the group sorts last and is not run
                    count: u32::from(!(far && quiet::left(i) || register && v3_register::left(i))),
                    pad: is_full,
                });
                if largest == 0 {
                    largest = 1;
                }
                g += 1;
                continue;
            }
            // Ascending invariant (`p < i`): `parent[p]` is already fully compressed to its root.
            let r = parent_base.offset(p as usize * size_of::<u32>()).load_plain::<u32>();
            if r != p {
                p_addr.store_plain::<u32>(r);
            }
            let at =
                groups_base.offset(word(root_group, r).load_plain::<u32>() as usize * size_of::<Group>());
            let mut group = at.load_plain::<Group>();
            tasks_base
                .offset(group.last as usize * size_of::<Task>() + offset_of!(Task, next))
                .store_plain::<u32>(i);
            group.last = i;
            group.count = group.count.max(1) + 1;
            group.pad += is_full;
            if group.count > largest {
                largest = group.count;
            }
            at.store_plain(group);
        }
    });
    (g, largest)
}

/// X4MP_PIPE_FAR: every task of this pass is the last pass's (asked before the layout is told: the frame thread's
/// answer moves what it compares with).
pub fn tasks_same(t: u32) -> bool {
    let batches = STATE.pass_batches.get() as usize;
    lists::same_tasks(
        t,
        (0..batches).map(|b| {
            let j = STATE.jobs.at(b);
            lists::Start { batch: j.batch, node: j.start, first: j.first, count: j.count }
        }),
    )
}

/// With the `same` tasks and none unkeyed the map as it is holds them all. Verify asks it for each one and still has
/// it filled.
fn map_holds(t: u32, same: bool) -> bool {
    if !same || STATE.timings.last_unmapped.get() != 0 || c_api::actor_all_on() == 0 {
        return false;
    }
    if pipe_far::mode() == pipe_far::ON {
        return true;
    }
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let agent = |i: u32| tasks_base.offset(i as usize * size_of::<Task>()).load_plain::<usize>();
    if !(0..t).all(|i| map_get(agent(i)) == Some(i)) {
        lists::map_wrong();
    }
    false
}

/// Every task the root of its own set (as `map_and_unkeyed` leaves keyed ones).
fn parents_alone(t: u32) {
    let parents = slice_mut(STATE.tables.parent.get(), t as usize);
    for (i, parent) in parents.iter_mut().enumerate() {
        *parent = i as u32;
    }
}

/// What the walk's end counts.
pub(super) struct End {
    /// Tasks without a key.
    pub unmapped: u64,
    /// Formation members whose leader is in the pass.
    pub members: u64,
    /// Full updates.
    pub full: u32,
    /// The groups.
    pub groups: u32,
    /// The largest one's tasks.
    pub largest: u32,
    /// The pass's hash.
    pub hash: u64,
}

/// The walk finished: map, unions, hashes, leaders, turns and groups (always true: C's answer).
pub fn walk_finish() -> bool {
    walk_finish_with(false)
}

/// The same; `same`: `tasks_same`.
pub fn walk_finish_with(same: bool) -> bool {
    let q0 = os::performance_counter();
    let t = STATE.ntasks.get();
    let quick = v3_register::order().is_some();
    let due = if quick { super::walk_due::finish(t) } else { None };
    let End { unmapped, members, full, groups: g, largest, hash } = due.unwrap_or_else(|| {
        if quick {
            super::walk_due::unlink_all(t); // a ship without a key: everybody is laid out
        }
        let unmapped = if map_holds(t, same && !quick) {
            parents_alone(t);
            0
        } else {
            map_open(t);
            map_and_unkeyed(t)
        };
        let (members, full) = leaders_and_turns(t);
        super::dock_group::merge(t);
        let (groups, largest) = groups_build(t);
        End { unmapped, members, full, groups, largest, hash: finish_batch_hashes() }
    });
    let timings = &STATE.timings;
    timings.last_hash.set(hash);
    timings.last_unmapped.set(unmapped);
    timings.last_members.set(members);
    timings.last_full.set(full);
    STATE.ngroups.set(g);
    timings.last_groups.set(g);
    timings.last_largest.set(largest);
    let q1 = os::performance_counter();
    timings.last_groups_us.set(us(q0, q1));
    timings.sum_groups_us.set(timings.sum_groups_us.get().wrapping_add(timings.last_groups_us.get()));
    true
}

/// Sort key for group `g`: work-weighted (`count + full * (FULL_WORK_WEIGHT - 1)`) when `prioritize_full` is
/// enabled, or plain group size `count` otherwise.
#[cfg(test)]
#[inline]
pub(super) fn schedule_key(g: Group, prioritize_full: bool) -> u32 {
    if prioritize_full {
        let full = g.pad.min(g.count);
        g.count.saturating_add(full.saturating_mul(FULL_WORK_WEIGHT - 1))
    } else {
        g.count
    }
}

/// Deterministic 2-pass counting/radix bucket sort of `groups` into `schedule` using `keys` as scratch:
/// keys in `0..128` scatter in O(N) through L1-resident stack buckets; overflow keys `>= 128` are placed at
/// the front and sorted deterministically by `(key desc, orig_idx asc)`.
pub(super) fn radix_schedule(
    groups: &[Group],
    keys: &mut [u32],
    schedule: &mut [u32],
    prioritize_full: bool,
) {
    let n = groups.len();
    if n == 0 || keys.len() < n || schedule.len() < n {
        return;
    }
    let mut counts = [0u32; RADIX_BUCKETS];
    let mut overflow = 0usize;
    let keys = &mut keys[..n];
    let schedule = &mut schedule[..n];
    if prioritize_full {
        for (i, (&g, key_slot)) in groups.iter().zip(keys.iter_mut()).enumerate() {
            let k = if g.count == 1 {
                if g.pad != 0 { FULL_WORK_WEIGHT } else { 1 }
            } else {
                let full = g.pad.min(g.count);
                g.count.saturating_add(full.saturating_mul(FULL_WORK_WEIGHT - 1))
            };
            *key_slot = k;
            if let Some(cnt) = counts.get_mut(k as usize) {
                *cnt += 1;
            } else {
                schedule[overflow] = i as u32;
                overflow += 1;
            }
        }
    } else {
        for (i, (&g, key_slot)) in groups.iter().zip(keys.iter_mut()).enumerate() {
            let k = g.count;
            *key_slot = k;
            if let Some(cnt) = counts.get_mut(k as usize) {
                *cnt += 1;
            } else {
                schedule[overflow] = i as u32;
                overflow += 1;
            }
        }
    }
    if overflow > 1 {
        schedule[..overflow]
            .sort_unstable_by(|&a, &b| keys[b as usize].cmp(&keys[a as usize]).then_with(|| a.cmp(&b)));
    }
    let mut offsets = [0u32; RADIX_BUCKETS];
    let mut at = overflow as u32;
    for b in (0..RADIX_BUCKETS).rev() {
        offsets[b] = at;
        at += counts[b];
    }
    for (i, &k) in keys.iter().enumerate() {
        if let Some(slot) = offsets.get_mut(k as usize) {
            let pos = *slot as usize;
            *slot = (pos + 1) as u32;
            if let Some(dst) = schedule.get_mut(pos) {
                *dst = i as u32;
            }
        }
    }
}

/// The schedule: indices of the groups. Largest first balances the workers (deterministic 2-pass counting/radix
/// bucket sort by key descending, then index ascending); forward and reverse (by first task) are the order
/// tests. The order does not change the result.
pub fn make_schedule(order: i32) {
    let n = STATE.ngroups.get();
    if n == 0 {
        return;
    }
    let schedule_ptr = STATE.tables.schedule.get();
    if order != ORDER_SIZE {
        for i in 0..n {
            word(schedule_ptr, i).store_plain::<u32>(if order == ORDER_REVERSE { n - 1 - i } else { i });
        }
        return;
    }
    // `root_group` is free once `groups_build` finishes: reuse it as the per-group key scratch buffer.
    let len = n as usize;
    let groups = slice(STATE.tables.groups.get(), len);
    let keys = slice_mut(STATE.tables.root_group.get(), len);
    let schedule = slice_mut(schedule_ptr, len);
    let prioritize_full = perf_hooks::m2_own_path_mode() == 2;
    radix_schedule(groups, keys, schedule, prioritize_full);
}

/// The groups the workers run: all, or with X4MP_PIPE_FAR those that hold a ship to update, first in the schedule by
/// size.
pub fn groups_to_run(order: i32) -> u32 {
    let n = STATE.ngroups.get();
    let far = pipe_far::pass_mode() != 0;
    if order != ORDER_SIZE || !(far || v3_register::leaving()) {
        return n;
    }
    let groups = slice(STATE.tables.groups.get(), n as usize);
    let run = groups.iter().filter(|group| group.count != 0).count() as u32;
    if far {
        quiet::runs(run);
    }
    run
}

#[cfg(test)]
mod tests {
    use super::{Group, radix_schedule, schedule_key};

    /// Helper constructing a synthetic group with `(count, full_count)`.
    const fn mk(count: u32, full_count: u32) -> Group {
        Group { first: 0, last: 0, count, pad: full_count }
    }

    /// Reference deterministic ordering `(key desc, orig_idx asc)` for cross-checking `radix_schedule`.
    fn reference_order(groups: &[Group], prioritize_full: bool, out: &mut [u32]) {
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = i as u32;
        }
        out.sort_by(|&a, &b| {
            let ka = schedule_key(groups[a as usize], prioritize_full);
            let kb = schedule_key(groups[b as usize], prioritize_full);
            kb.cmp(&ka).then_with(|| a.cmp(&b))
        });
    }

    /// Weighted `schedule_key` ranks heavy full formations first, full singletons before cheap, and clamps malformed pad.
    #[test]
    fn schedule_key_orders_weighted_full_and_clamps_pad() {
        let full_20 = schedule_key(mk(20, 20), true);
        let full_10 = schedule_key(mk(10, 10), true);
        let cheap_20 = schedule_key(mk(20, 0), true);
        let mixed_10 = schedule_key(mk(10, 3), true);
        let full_1 = schedule_key(mk(1, 1), true);
        let cheap_2 = schedule_key(mk(2, 0), true);
        let cheap_1 = schedule_key(mk(1, 0), true);
        assert!(full_20 > full_10);
        assert!(full_10 > cheap_20);
        assert!(cheap_20 > mixed_10);
        assert!(mixed_10 > full_1);
        assert!(full_1 > cheap_2);
        assert!(cheap_2 > cheap_1);
        assert_eq!(schedule_key(mk(5, 99), true), schedule_key(mk(5, 5), true));
        assert_eq!(schedule_key(mk(5, 5), false), 5);
        assert_eq!(schedule_key(mk(1, 1), false), 1);
    }

    /// 2-pass radix/counting sort matches reference `(key desc, orig_idx asc)` across small buckets and overflow tail.
    #[test]
    fn radix_schedule_matches_reference_across_buckets_and_overflow() {
        let groups = [
            mk(1, 0),
            mk(128, 0),
            mk(5, 2),
            mk(512, 10),
            mk(1, 1),
            mk(127, 0),
            mk(128, 0),
            mk(0, 0),
            mk(300, 300),
            mk(5, 0),
            mk(40, 40),
            mk(127, 127),
            mk(1, 0),
            mk(512, 10),
            mk(2, 0),
            mk(129, 1),
        ];
        for prioritize_full in [false, true] {
            let mut keys = [0u32; 16];
            let mut actual = [0u32; 16];
            let mut expected = [0u32; 16];
            radix_schedule(&groups, &mut keys, &mut actual, prioritize_full);
            reference_order(&groups, prioritize_full, &mut expected);
            assert_eq!(actual, expected, "mismatch for prioritize_full={prioritize_full}");
        }
    }

    /// Large mixed pass (512 groups with ties, singletons, and multiple overflows) matches reference bit-for-bit.
    #[test]
    fn radix_schedule_deterministic_on_large_mixed_pass() {
        let mut groups = [mk(0, 0); 512];
        let mut state = 0x1234_5678u32;
        for g in &mut groups {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let count = match state & 15 {
                0 => 128 + (state >> 20) % 600,
                1..=3 => 2 + (state >> 16) % 126,
                _ => 1,
            };
            let full = (state >> 8) % (count + 1);
            *g = mk(count, full);
        }
        for prioritize_full in [false, true] {
            let mut keys = [0u32; 512];
            let mut actual = [0u32; 512];
            let mut expected = [0u32; 512];
            radix_schedule(&groups, &mut keys, &mut actual, prioritize_full);
            reference_order(&groups, prioritize_full, &mut expected);
            assert_eq!(actual, expected, "large mismatch for prioritize_full={prioritize_full}");
        }
    }

    /// Realistic 10,000-agent microbenchmark for `walk_lists`, `walk_finish` sub-stages, and `radix_schedule`.
    #[test]
    fn ws_b_bench_path_parallel_serial_setup_10k() {
        extern crate std;
        use std::vec;
        use std::vec::Vec;
        use x4::data::{pathing_batch, pathing_list_node};
        use x4::{Address, os};

        use super::super::lists_walk::{BATCH_MEMBERS, NODE_NEXT, heads_and_rounds_unguarded};
        use super::super::state::STATE;
        use super::super::tables_make::tables;
        use super::super::types::{JOB_EMPTY, ORDER_SIZE};
        use super::{
            groups_build, leaders_and_turns_with_turn, make_schedule, map_and_unkeyed_with_all, map_open,
        };

        let _state_guard = super::super::state::lock_state();
        assert!(tables());

        // 16 batches totaling 10,000 agents (mirroring a live game: 9,830 agents, ~5,721 groups).
        let batch_sizes: [usize; 16] =
            [2500, 2000, 1100, 850, 700, 600, 500, 400, 300, 250, 200, 180, 150, 120, 100, 50];
        let total: usize = batch_sizes.iter().sum();
        assert_eq!(total, 10_000);

        // Allocate shuffled linked-list nodes (24 bytes each: prev, next, agent) and fake agent slots.
        let mut node_pool: Vec<[usize; 3]> = vec![[0usize; 3]; total + batch_sizes.len()];
        let batch_hdrs: Vec<[u64; 8]> = vec![[0u64; 8]; batch_sizes.len()];
        let fake_agents: Vec<[u64; 4]> = vec![[0u64; 4]; total];

        // Deterministic Fisher-Yates permutation of node pool indices to simulate heap pointer dispersion.
        let mut perm: Vec<usize> = (batch_sizes.len()..total + batch_sizes.len()).collect();
        let mut rng = 0x9e37_79b9_7f4a_7c15u64;
        for i in (1..perm.len()).rev() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = ((rng >> 33) as usize) % (i + 1);
            perm.swap(i, j);
        }

        let node_base = node_pool.as_ptr() as usize;
        let agent_base = fake_agents.as_ptr() as usize;
        let mut cursor = 0usize;
        for (b, &sz) in batch_sizes.iter().enumerate() {
            let sent_addr = node_base + b * 24;
            let first_idx = perm[cursor];
            let first_addr = node_base + first_idx * 24;
            let last_idx = perm[cursor + sz - 1];
            let last_addr = node_base + last_idx * 24;
            node_pool[b] = [last_addr, first_addr, 0];
            for k in 0..sz {
                let idx = perm[cursor + k];
                let prev_addr = if k == 0 { sent_addr } else { node_base + perm[cursor + k - 1] * 24 };
                let next_addr = if k + 1 == sz { sent_addr } else { node_base + perm[cursor + k + 1] * 24 };
                let agent_addr = agent_base + (cursor + k) * 32;
                node_pool[idx] = [prev_addr, next_addr, agent_addr];
            }
            // Batch header: +0 kind (1 for far ships on large batches), +8 members, +0x10 sentinel, +0x18 resume.
            let hdr_addr = batch_hdrs.as_ptr() as usize + b * 64;
            Address::new(hdr_addr).store_plain::<u8>(u8::from(b < 8));
            Address::new(hdr_addr).offset(BATCH_MEMBERS).store_plain::<u64>(sz as u64);
            Address::new(hdr_addr).offset(pathing_batch::proposed::SENTINEL).store_plain::<usize>(sent_addr);
            Address::new(hdr_addr).offset(pathing_batch::RESUME_NODE).store_plain::<usize>(first_addr);
            let _ = pathing_list_node::proposed::AGENT;
            let _ = NODE_NEXT;
            let mut job = JOB_EMPTY;
            job.batch = hdr_addr;
            job.ordinal = (b + 1) as u32;
            STATE.jobs.set_at(b, job);
            cursor += sz;
        }
        STATE.pass_batches.set(batch_sizes.len() as u32);
        STATE.keyed.set(12);
        STATE.alts.set(0);

        let freq = os::performance_frequency() as f64;
        let iters = 40usize;

        // Warmup + benchmark walk_lists (unguarded core = heads + rounds).
        let walked_t = heads_and_rounds_unguarded(1000).expect("walk");
        assert_eq!(walked_t, total as u32);
        STATE.ntasks.set(walked_t);
        let t0 = os::performance_counter();
        for _ in 0..iters {
            let wt = heads_and_rounds_unguarded(1000).expect("walk");
            assert_eq!(wt, total as u32);
        }
        let t1 = os::performance_counter();
        let lists_ns = ((t1 - t0) as f64 * 1e9 / freq) / iters as f64;

        // Populate ids & leaders (~42% in formations of size 2..6, including self-leaders, rest solo).
        let ids_base = Address::new(STATE.tables.ids.get() as usize);
        let leaders_base = Address::new(STATE.tables.leaders.get() as usize);
        let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
        let mut form_leader_addr = 0usize;
        let mut form_rem = 0u32;
        for i in 0..total as u32 {
            let k_addr = tasks_base.offset(i as usize * size_of::<super::Task>());
            let agent_addr = k_addr.load_plain::<usize>();
            let id = (u64::from(i) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
            ids_base.offset(i as usize * 8).store_plain::<u64>(id);
            k_addr.offset(core::mem::offset_of!(super::Task, mapped)).store_plain::<u8>(1);
            if form_rem == 0 {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                if (rng >> 60) < 3 {
                    // Start a formation of size 2..=6; leader points to self, wingmen point to leader.
                    form_leader_addr = agent_addr;
                    form_rem = 1 + ((rng >> 56) as u32 % 5);
                    leaders_base.offset(i as usize * 8).store_plain::<usize>(form_leader_addr);
                } else {
                    leaders_base.offset(i as usize * 8).store_plain::<usize>(0);
                }
            } else {
                leaders_base.offset(i as usize * 8).store_plain::<usize>(form_leader_addr);
                form_rem -= 1;
            }
        }

        // Benchmark walk_finish sub-stages individually with actor_all=true.
        let t = total as u32;
        map_open(t);
        let _ = map_and_unkeyed_with_all(t, true);
        let _ = leaders_and_turns_with_turn(t, 12, 4);
        let (ng, _) = groups_build(t);
        STATE.ngroups.set(ng);
        make_schedule(ORDER_SIZE);

        let mut map_qpc = 0i64;
        let mut lead_qpc = 0i64;
        let mut grp_qpc = 0i64;
        let mut sched_qpc = 0i64;
        let mut last_ng = 0u32;
        let mut last_members = 0u64;
        let mut last_full = 0u32;
        for _ in 0..iters {
            let q0 = os::performance_counter();
            map_open(t);
            let _ = map_and_unkeyed_with_all(t, true);
            let q1 = os::performance_counter();
            let (m, f) = leaders_and_turns_with_turn(t, 12, 4);
            last_members = m;
            last_full = f;
            let q2 = os::performance_counter();
            let (g, _) = groups_build(t);
            last_ng = g;
            STATE.ngroups.set(g);
            let q3 = os::performance_counter();
            make_schedule(ORDER_SIZE);
            let q4 = os::performance_counter();
            map_qpc += q1 - q0;
            lead_qpc += q2 - q1;
            grp_qpc += q3 - q2;
            sched_qpc += q4 - q3;
        }
        let to_ns = |q: i64| (q as f64 * 1e9 / freq) / iters as f64;
        std::println!(
            "WS_B_BENCH path_parallel_10k: lists={:.0}ns map={:.0}ns leaders={:.0}ns groups_build={:.0}ns schedule={:.0}ns total_finish={:.0}ns (groups={}, members={}, full={})",
            lists_ns,
            to_ns(map_qpc),
            to_ns(lead_qpc),
            to_ns(grp_qpc),
            to_ns(sched_qpc),
            to_ns(map_qpc + lead_qpc + grp_qpc + sched_qpc),
            last_ng,
            last_members,
            last_full,
        );
    }

    /// Prove optimized `walk_finish` (`map_and_unkeyed`, `leaders_and_turns`, ascending O(1) `groups_build`,
    /// `radix_schedule`) matches naive reference union-find + leader/turn + group-link + sort bit-for-bit across
    /// self-leaders, cross-batch wingmen, external missing leaders, unmapped tasks, and `kind == 0 / 1` batches.
    #[test]
    fn walk_finish_optimized_matches_naive_reference_bit_for_bit() {
        extern crate std;
        use std::vec;
        use std::vec::Vec;
        use x4::Address;

        use super::super::state::STATE;
        use super::super::tables_make::tables;
        use super::super::types::{JOB_EMPTY, List, ORDER_SIZE};
        use super::{
            Group, Task, groups_build, keyed_cheap_fast, leaders_and_turns_with_turn, make_schedule,
            map_and_unkeyed_with_all, map_open,
        };

        let _state_guard = super::super::state::lock_state();
        assert!(tables());

        // 4 batches: b0 (kind=0 near, 60 tasks), b1 (kind=1 far, 90 tasks), b2 (kind=1 far, 70 tasks), b3 (kind=0, 40 tasks).
        let batch_sizes: [u32; 4] = [60, 90, 70, 40];
        let batch_kinds: [u8; 4] = [0, 1, 1, 0];
        let total: u32 = batch_sizes.iter().sum();
        let batch_hdrs: Vec<[u64; 8]> = vec![[0u64; 8]; batch_sizes.len()];
        let fake_agents: Vec<[u64; 4]> = vec![[0u64; 4]; total as usize];

        let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
        let ids_base = Address::new(STATE.tables.ids.get() as usize);
        let leaders_base = Address::new(STATE.tables.leaders.get() as usize);
        let groups_base = Address::new(STATE.tables.groups.get() as usize);
        let schedule_base = Address::new(STATE.tables.schedule.get() as usize);

        let mut agents: Vec<usize> = Vec::with_capacity(total as usize);
        let mut ids: Vec<u64> = Vec::with_capacity(total as usize);
        let mut mapped: Vec<u8> = Vec::with_capacity(total as usize);
        let mut task_batch: Vec<u32> = Vec::with_capacity(total as usize);
        let mut leaders: Vec<usize> = Vec::with_capacity(total as usize);

        let mut first = 0u32;
        for (b, (&sz, &kind)) in batch_sizes.iter().zip(batch_kinds.iter()).enumerate() {
            let hdr_addr = batch_hdrs.as_ptr() as usize + b * 64;
            Address::new(hdr_addr).store_plain::<u8>(kind);
            let mut job = JOB_EMPTY;
            job.batch = hdr_addr;
            job.first = first;
            job.count = sz;
            job.ordinal = (b + 1) as u32;
            STATE.jobs.set_at(b, job);
            for k in 0..sz {
                let idx = (first + k) as usize;
                let a = fake_agents.as_ptr() as usize + idx * 32;
                agents.push(a);
                // Mix of mapped (keyed) and unmapped (id = 0) tasks.
                let is_mapped = u8::from(idx % 11 != 0);
                let id =
                    if is_mapped != 0 { (idx as u64 + 1).wrapping_mul(0x517c_c1b7_2722_0a95) | 1 } else { 0 };
                ids.push(id);
                mapped.push(is_mapped);
                task_batch.push(b as u32);
            }
            first += sz;
        }
        STATE.pass_batches.set(batch_sizes.len() as u32);
        STATE.ntasks.set(total);

        // Tricky leader graph: self-leaders, backward wingmen, forward wingmen across batches, interleaved
        // wingmen (stressing 4-slot L1 cache evictions), and unknown external leader pointers (not in pass).
        for i in 0..total as usize {
            let la = match i % 13 {
                0 => agents[i],                             // self-leader
                1 => agents[i.saturating_sub(1)],           // immediate wingman
                2 => agents[(i * 7 + 19) % total as usize], // cross-batch wingman
                3 => 0xdead_beef_0000 + i * 16,             // external leader not in pass
                4 => agents[(i + 65) % total as usize],     // forward leader (larger task index!)
                _ => 0,                                     // solo
            };
            leaders.push(la);
        }
        // The last of a near batch leads the first of the far one behind it, straight out of the leader cache, at the
        // leader's own turn: every wingman's update is a full one.
        leaders[59] = agents[59];
        for leader in &mut leaders[60..68] {
            *leader = agents[59];
        }

        let now = 12u64;
        let tick_turn = x4::lockstep::mix(ids[59]) % now;

        for &actor_all in &[true, false] {
            STATE.now.set(if actor_all { now as u32 } else { 0 });
            for i in 0..total as usize {
                let mut t = Task {
                    agent: agents[i],
                    node: 0,
                    list: List { head: 0, size: 0 },
                    next: u32::MAX,
                    batch: task_batch[i] as u16,
                    cheap: 0,
                    mapped: mapped[i],
                };
                if !actor_all {
                    t.cheap = u8::from(i % 3 == 0);
                }
                tasks_base.offset(i * size_of::<Task>()).store_plain(t);
                ids_base.offset(i * 8).store_plain(ids[i]);
                leaders_base.offset(i * 8).store_plain(leaders[i]);
            }

            // Run optimized pipeline.
            map_open(total);
            let actual_unmapped = map_and_unkeyed_with_all(total, actor_all);
            let (actual_members, actual_full) = leaders_and_turns_with_turn(total, now, tick_turn);
            let (actual_ng, actual_largest) = groups_build(total);
            STATE.ngroups.set(actual_ng);
            make_schedule(ORDER_SIZE);

            // Naive reference implementation.
            let mut ref_parent: Vec<u32> = (0..total).collect();
            let ref_find = |p: &mut [u32], mut x: u32| -> u32 {
                while p[x as usize] != x {
                    x = p[x as usize];
                }
                x
            };
            let ref_union = |p: &mut [u32], a: u32, b: u32| {
                let ra = ref_find(p, a);
                let rb = ref_find(p, b);
                if ra != rb {
                    if ra < rb {
                        p[rb as usize] = ra;
                    } else {
                        p[ra as usize] = rb;
                    }
                }
            };
            let mut ref_unmapped = 0u64;
            let mut batch_unmapped_first = [u32::MAX; 4];
            for i in 0..total {
                if !actor_all || mapped[i as usize] == 0 {
                    ref_unmapped += 1;
                    let b = task_batch[i as usize] as usize;
                    if batch_unmapped_first[b] == u32::MAX {
                        batch_unmapped_first[b] = i;
                    } else {
                        ref_union(&mut ref_parent, batch_unmapped_first[b], i);
                    }
                }
            }
            let mut ref_members = 0u64;
            let mut ref_full = 0u32;
            let mut ref_cheap = vec![0u8; total as usize];
            for i in 0..total as usize {
                let la = leaders[i];
                let mut leader_id = 0u64;
                if la != 0 {
                    if let Some(lt) = agents.iter().position(|&a| a == la) {
                        ref_union(&mut ref_parent, i as u32, lt as u32);
                        ref_members += 1;
                        leader_id = ids[lt];
                    }
                }
                let kind = batch_kinds[task_batch[i] as usize];
                let key = if leader_id != 0 { leader_id } else { ids[i] };
                let c = keyed_cheap_fast(key, kind, now, tick_turn);
                ref_cheap[i] = c;
                if c == 0 {
                    ref_full += 1;
                }
            }
            let mut ref_root_group = vec![u32::MAX; total as usize];
            let mut ref_groups: Vec<Group> = Vec::new();
            let mut ref_next = vec![u32::MAX; total as usize];
            let mut ref_largest = 0u32;
            for i in 0..total {
                let r = ref_find(&mut ref_parent, i) as usize;
                let full_inc = u32::from(ref_cheap[i as usize] == 0);
                if ref_root_group[r] == u32::MAX {
                    ref_root_group[r] = ref_groups.len() as u32;
                    ref_groups.push(Group { first: i, last: i, count: 1, pad: full_inc });
                } else {
                    let gi = ref_root_group[r] as usize;
                    let prev_last = ref_groups[gi].last;
                    ref_next[prev_last as usize] = i;
                    ref_groups[gi].last = i;
                    ref_groups[gi].count += 1;
                    ref_groups[gi].pad += full_inc;
                    ref_largest = ref_largest.max(ref_groups[gi].count);
                }
                if ref_groups[ref_root_group[r] as usize].count > ref_largest {
                    ref_largest = ref_groups[ref_root_group[r] as usize].count;
                }
            }
            let mut ref_sched = vec![0u32; ref_groups.len()];
            let prioritize_full = super::perf_hooks::m2_own_path_mode() == 2;
            reference_order(&ref_groups, prioritize_full, &mut ref_sched);

            assert_eq!(actual_unmapped, ref_unmapped, "unmapped mismatch actor_all={actor_all}");
            assert_eq!(actual_members, ref_members, "members mismatch actor_all={actor_all}");
            assert_eq!(actual_full, ref_full, "full mismatch actor_all={actor_all}");
            assert_eq!(actual_ng as usize, ref_groups.len(), "ngroups mismatch actor_all={actor_all}");
            assert_eq!(actual_largest, ref_largest, "largest mismatch actor_all={actor_all}");
            for i in 0..total as usize {
                let actual_task = tasks_base.offset(i * size_of::<Task>()).load_plain::<Task>();
                assert_eq!(actual_task.cheap, ref_cheap[i], "task {i} cheap mismatch");
                assert_eq!(actual_task.next, ref_next[i], "task {i} next mismatch");
            }
            for (gi, rg) in ref_groups.iter().enumerate() {
                let ag = groups_base.offset(gi * size_of::<Group>()).load_plain::<Group>();
                assert_eq!(ag.first, rg.first, "group {gi} first mismatch");
                assert_eq!(ag.last, rg.last, "group {gi} last mismatch");
                assert_eq!(ag.count, rg.count, "group {gi} count mismatch");
                assert_eq!(ag.pad, rg.pad, "group {gi} full-count mismatch");
                let actual_s = schedule_base.offset(gi * size_of::<u32>()).load_plain::<u32>();
                assert_eq!(actual_s, ref_sched[gi], "schedule[{gi}] mismatch");
            }
        }
    }

    /// A `kind == 0` (near) self-leader must prime `lcache` with its real ID so a `kind == 1` (far) wingman
    /// gets the exact same turn whether its lookup hits `lcache` or misses into the hash map after eviction.
    #[test]
    fn near_self_leader_lcache_hit_and_miss_agree() {
        extern crate std;
        use core::mem::size_of;
        use std::vec;
        use std::vec::Vec;
        use x4::Address;

        use super::super::state::STATE;
        use super::super::tables_make::tables;
        use super::super::types::{JOB_EMPTY, List};
        use super::{Task, leaders_and_turns_with_turn, map_and_unkeyed_with_all, map_open};

        let _state_guard = super::super::state::lock_state();
        assert!(tables());

        let batch_hdrs = vec![[0u64; 8]; 2];
        // Stride 256 bytes so every fake agent maps to the exact same 4-slot `lcache` index `(addr >> 6) & 3`.
        let fake_agents = vec![[0u64; 32]; 4];
        let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
        let ids_base = Address::new(STATE.tables.ids.get() as usize);
        let leaders_base = Address::new(STATE.tables.leaders.get() as usize);

        let a_leader = fake_agents.as_ptr() as usize;
        let a_evictor = fake_agents.as_ptr() as usize + 256;
        let a_wingman = fake_agents.as_ptr() as usize + 512;
        assert_eq!((a_leader >> 6) & 3, (a_evictor >> 6) & 3);

        let leader_id = 0x1234_5678_9abc_def1u64;
        let evictor_id = 0x9988_7766_5544_3321u64;
        let wingman_id = 0xfedc_ba98_7654_3211u64;
        let now = 12u64;
        let leader_turn = x4::lockstep::mix(leader_id) % now;
        let wingman_turn = x4::lockstep::mix(wingman_id) % now;
        assert_ne!(leader_turn, wingman_turn, "test IDs must fall on distinct turns");

        let run_case = |evict: bool, tick_turn: u64| -> (u8, u32) {
            // Batch 0 (kind=0, near): leader (and optionally an evictor in the same cslot).
            // Batch 1 (kind=1, far): wingman following `a_leader`.
            let hdr0 = batch_hdrs.as_ptr() as usize;
            let hdr1 = hdr0 + 64;
            Address::new(hdr0).store_plain::<u8>(0);
            Address::new(hdr1).store_plain::<u8>(1);

            let near_count = if evict { 2u32 } else { 1u32 };
            let total = near_count + 1;
            let mut job0 = JOB_EMPTY;
            job0.batch = hdr0;
            job0.first = 0;
            job0.count = near_count;
            job0.ordinal = 1;
            let mut job1 = JOB_EMPTY;
            job1.batch = hdr1;
            job1.first = near_count;
            job1.count = 1;
            job1.ordinal = 2;
            STATE.jobs.set_at(0, job0);
            STATE.jobs.set_at(1, job1);
            STATE.pass_batches.set(2);
            STATE.ntasks.set(total);
            STATE.now.set(now as u32);

            let mut entries: Vec<(usize, u64, usize, u16)> = vec![(a_leader, leader_id, a_leader, 0)];
            if evict {
                entries.push((a_evictor, evictor_id, a_evictor, 0));
            }
            entries.push((a_wingman, wingman_id, a_leader, 1));

            for (i, &(agent, id, leader, batch)) in entries.iter().enumerate() {
                let t = Task {
                    agent,
                    node: 0,
                    list: List { head: 0, size: 0 },
                    next: u32::MAX,
                    batch,
                    cheap: 0,
                    mapped: 1,
                };
                tasks_base.offset(i * size_of::<Task>()).store_plain(t);
                ids_base.offset(i * 8).store_plain(id);
                leaders_base.offset(i * 8).store_plain(leader);
            }

            map_open(total);
            let _ = map_and_unkeyed_with_all(total, true);
            let (_members, full) = leaders_and_turns_with_turn(total, now, tick_turn);
            let wingman_task =
                tasks_base.offset((total as usize - 1) * size_of::<Task>()).load_plain::<Task>();
            (wingman_task.cheap, full)
        };

        // On leader's turn: both lcache hit and lcache miss must update the wingman in full (cheap == 0).
        let (hit_on, _) = run_case(false, leader_turn);
        let (miss_on, _) = run_case(true, leader_turn);
        assert_eq!(hit_on, 0, "lcache hit must honor near self-leader's real ID on its turn");
        assert_eq!(hit_on, miss_on, "lcache hit and miss must agree on leader's turn");

        // On wingman's own turn (not leader's turn): both must keep the wingman cheap (cheap == 1).
        let (hit_off, _) = run_case(false, wingman_turn);
        let (miss_off, _) = run_case(true, wingman_turn);
        assert_eq!(hit_off, 1, "lcache hit must not fall back to wingman's own ID");
        assert_eq!(hit_off, miss_off, "lcache hit and miss must agree off leader's turn");
    }
}

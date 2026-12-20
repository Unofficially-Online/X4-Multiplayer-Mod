//! Step 3 of the walk, on the pathing thread once every key piece is done (C: ppar_walk_finish,
//! ppar_make_schedule): the map in task order (an agent in two batches keeps its first task; the walk check
//! refuses such a pass), the unkeyed agents of each batch joined, the batches' order hashes, every formation
//! member with its leader when the leader is in the pass, the keyed turns' cheap flags, the groups; then the
//! schedule.
use core::mem::offset_of;

use x4::mem::prefetch;
use x4::{Address, Cell, Ordering, gate, os, perf_hooks};

use super::c_api;
use super::groups_run::spin;
use super::keyed_turns::keyed_cheap_fast;
use super::map_find::{find_at, map_get_at, map_put_at, slot_at, slot_of_masked, union_at};
use super::state::STATE;
use super::tables_make::{TOKEN_AUX, task_at, token_index, us};
use super::types::{Group, MAP, MAX_BATCHES, MAX_TASKS, ORDER_REVERSE, ORDER_SIZE, Slot, Task};

/// FNV-1a's offset basis.
const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's prime.
const FNV_PRIME: u64 = 0x0100_0000_01b3;
/// The map's smallest size.
const MAP_SMALLEST: u32 = 1024;
/// How far ahead the map's slots are asked for.
const MAP_AHEAD: u32 = 8;
/// Power-of-two ring length holding precomputed map slot hashes `MAP_AHEAD` steps ahead.
const SLOT_RING_LEN: usize = 16;
/// Mask for indexing the precomputed slot ring buffer.
const SLOT_RING_MASK: usize = SLOT_RING_LEN - 1;
/// Relative cost weight of a full update vs a cheap update for LPT group scheduling (`X4MP_OWN_PATH=2`).
const FULL_WORK_WEIGHT: u32 = 4;
/// Largest group size that fits the weighted counting-sort table inside `root_group` (`MAX_TASKS` entries).
const MAX_WEIGHTED_LARGEST: u32 = (MAX_TASKS as u32 - 1) / FULL_WORK_WEIGHT;

/// Active token address for helper-overlapped parallel `batch_hashes` (0 when synchronous).
static ACTIVE_HASH_TOKEN: Cell<usize> = Cell::new(0);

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
        let mut spins = 0u32;
        while aux.hash_done.load(Ordering::Acquire) < total {
            spin(&mut spins);
        }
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
            let mut spins = 0u32;
            while aux.hash_done.load(Ordering::Acquire) < total {
                spin(&mut spins);
            }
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
fn map_open(t: u32) {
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

/// Every task in the map; each unkeyed task (or all when actor_all is off) joined to its batch's first one;
/// their count. Reuses precomputed slot hashes across the `MAP_AHEAD` prefetch ring.
fn map_and_unkeyed(t: u32) -> u64 {
    let all = c_api::actor_all_on() != 0;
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
    let mut unmapped = 0u64;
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
        if mapped == 0 || !all {
            let b = usize::from(k_addr.offset(offset_of!(Task, batch)).load_plain::<u16>());
            let mut j = STATE.jobs.at(b);
            unmapped += 1;
            if j.unmapped_first == u32::MAX {
                j.unmapped_first = i;
                STATE.jobs.set_at(b, j);
            } else {
                union_at(parent_base, j.unmapped_first, i);
            }
        }
    }
    unmapped
}

/// Each batch's hash of its keys, and the pass's hash of the batches (synchronous fallback).
fn batch_hashes() -> u64 {
    let ids_base = Address::new(STATE.tables.ids.get() as usize);
    let mut hash = FNV_BASIS;
    for b in 0..STATE.pass_batches.get() as usize {
        let mut j = STATE.jobs.at(b);
        let bh = hash_one_batch(ids_base, j.first, j.count);
        j.hash = bh;
        STATE.jobs.set_at(b, j);
        hash = fnv(hash, &j.ordinal.to_le_bytes());
        hash = fnv(hash, &bh.to_le_bytes());
    }
    hash
}

/// Every formation member joined with its leader in the pass; the keyed turns' cheap flags; (members, full).
fn leaders_and_turns(t: u32) -> (u64, u32) {
    let leaders_base = Address::new(STATE.tables.leaders.get() as usize);
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let ids_base = Address::new(STATE.tables.ids.get() as usize);
    let parent_base = Address::new(STATE.tables.parent.get() as usize);
    let map_base = Address::new(STATE.tables.map.get() as usize);
    let mask = STATE.map_mask.get();
    let epoch = STATE.map_epoch.get();
    let now = u64::from(STATE.now.get());
    let tick_turn = if now != 0 { gate::tick() % now } else { 0 };
    let mut batch_kind = [0u8; MAX_BATCHES];
    if now != 0 {
        for (b, slot) in batch_kind.iter_mut().enumerate().take(STATE.pass_batches.get() as usize) {
            *slot = Address::new(STATE.jobs.at(b).batch).load_plain::<u8>();
        }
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
    for i in 0..t {
        if i + MAP_AHEAD < t {
            let ahead = i + MAP_AHEAD;
            let ahead_leader = leaders_base.offset(ahead as usize * 8).load_plain::<usize>();
            if ahead_leader != 0 {
                let s = slot_of_masked(ahead_leader, mask);
                slot_ring[(ahead as usize) & SLOT_RING_MASK] = s;
                prefetch(map_base.offset(s as usize * size_of::<Slot>()));
            }
        }
        let leader_agent = leaders_base.offset(i as usize * 8).load_plain::<usize>();
        let leader = if leader_agent != 0 {
            map_get_at(map_base, mask, epoch, slot_ring[(i as usize) & SLOT_RING_MASK], leader_agent)
        } else {
            None
        };
        if let Some(leader) = leader {
            union_at(parent_base, i, leader);
            members += 1;
        }
        let k = tasks_base.offset(i as usize * size_of::<Task>());
        let cheap = if now != 0 {
            let key = match leader {
                Some(leader) => {
                    let lid = ids_base.offset(leader as usize * size_of::<u64>()).load_plain::<u64>();
                    if lid != 0 {
                        lid
                    } else {
                        ids_base.offset(i as usize * size_of::<u64>()).load_plain::<u64>()
                    }
                }
                None => ids_base.offset(i as usize * size_of::<u64>()).load_plain::<u64>(),
            };
            let batch_idx = usize::from(k.offset(offset_of!(Task, batch)).load_plain::<u16>());
            let c = keyed_cheap_fast(key, batch_kind[batch_idx], now, tick_turn);
            k.offset(offset_of!(Task, cheap)).store_plain::<u8>(c);
            c
        } else {
            k.offset(offset_of!(Task, cheap)).load_plain::<u8>()
        };
        full += u32::from(cheap == 0);
    }
    (members, full)
}

/// The groups: each root's tasks in the inline order (task index order), linked first..last; `Group.pad`
/// caches each group's exact full-update count for LPT scheduling; returns `(groups, largest)`.
fn groups_build(t: u32) -> (u32, u32) {
    let root_group = STATE.tables.root_group.get();
    let parent_base = Address::new(STATE.tables.parent.get() as usize);
    let tasks_base = Address::new(STATE.tables.tasks.get() as usize);
    let groups_base = Address::new(STATE.tables.groups.get() as usize);
    let mut g = 0u32;
    let mut largest = 0u32;
    for i in 0..t {
        let is_full = u32::from(
            tasks_base.offset(i as usize * size_of::<Task>() + offset_of!(Task, cheap)).load_plain::<u8>()
                == 0,
        );
        let r = find_at(parent_base, i);
        if r == i {
            word(root_group, i).store_plain::<u32>(g);
            groups_base.offset(g as usize * size_of::<Group>()).store_plain(Group {
                first: i,
                last: i,
                count: 1,
                pad: is_full,
            });
            if largest == 0 {
                largest = 1;
            }
            g += 1;
            continue;
        }
        let at = groups_base.offset(word(root_group, r).load_plain::<u32>() as usize * size_of::<Group>());
        let mut group = at.load_plain::<Group>();
        tasks_base
            .offset(group.last as usize * size_of::<Task>() + offset_of!(Task, next))
            .store_plain::<u32>(i);
        group.last = i;
        group.count += 1;
        group.pad += is_full;
        if group.count > largest {
            largest = group.count;
        }
        at.store_plain(group);
    }
    (g, largest)
}

/// The walk finished: map, unions, hashes, leaders, turns and groups (always true: C's answer).
pub fn walk_finish() -> bool {
    let q0 = os::performance_counter();
    let t = STATE.ntasks.get();
    map_open(t);
    let unmapped = map_and_unkeyed(t);
    let (members, full) = leaders_and_turns(t);
    super::dock_group::merge(t);
    let (g, largest) = groups_build(t);
    let hash = finish_batch_hashes();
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

/// Work-weighted LPT bucket for `make_schedule` (`X4MP_OWN_PATH=2`): full updates weigh `FULL_WORK_WEIGHT`
/// vs 1 for cheap updates so the heaviest full formations launch at `t = 0`, full singletons before cheap.
pub(super) fn work_slot(largest: u32, count: u32, full_count: u32) -> u32 {
    let max_work = largest.saturating_mul(FULL_WORK_WEIGHT);
    let full = full_count.min(count);
    let work = count.saturating_add(full.saturating_mul(FULL_WORK_WEIGHT - 1));
    max_work.saturating_sub(work)
}

/// Fallback counting-sort bucket when weighted buckets exceed table size or in legacy size-only mode.
pub(super) fn priority_slot(largest: u32, count: u32, first_cheap: u8, prioritize_full: bool) -> u32 {
    if prioritize_full && count == 1 && first_cheap != 0 { largest } else { largest.saturating_sub(count) }
}

/// The schedule: indices of the groups. Largest first balances the workers (a counting sort by size, then
/// index); forward and reverse (by first task) are the order tests. The order does not change the result.
pub fn make_schedule(order: i32) {
    let n = STATE.ngroups.get();
    if n == 0 {
        return;
    }
    let schedule = STATE.tables.schedule.get();
    if order != ORDER_SIZE {
        for i in 0..n {
            word(schedule, i).store_plain::<u32>(if order == ORDER_REVERSE { n - 1 - i } else { i });
        }
        return;
    }
    // the root map is free once the groups are built: it holds the counting sort's starts
    let start = STATE.tables.root_group.get();
    let largest = STATE.timings.last_largest.get();
    let prioritize_full = perf_hooks::m2_own_path_mode() == 2;
    let use_weighted = prioritize_full && largest > 0 && largest <= MAX_WEIGHTED_LARGEST;
    let max_bucket = if use_weighted { largest * FULL_WORK_WEIGHT } else { largest };
    for d in 0..=max_bucket {
        word(start, d).store_plain::<u32>(0);
    }
    let groups_base = Address::new(STATE.tables.groups.get() as usize);
    let slot = |i: u32| {
        let g = groups_base.offset(i as usize * size_of::<Group>()).load_plain::<Group>();
        if use_weighted {
            work_slot(largest, g.count, g.pad)
        } else {
            let cheap = if prioritize_full && g.count == 1 {
                task_at(g.first).offset(offset_of!(Task, cheap)).load_plain::<u8>()
            } else {
                0
            };
            priority_slot(largest, g.count, cheap, prioritize_full)
        }
    };
    for i in 0..n {
        let s = word(start, slot(i));
        s.store_plain::<u32>(s.load_plain::<u32>() + 1);
    }
    let mut at = 0u32;
    for d in 0..=max_bucket {
        let s = word(start, d);
        let c = s.load_plain::<u32>();
        s.store_plain::<u32>(at);
        at += c;
    }
    for i in 0..n {
        let s = word(start, slot(i));
        let place = s.load_plain::<u32>();
        word(schedule, place).store_plain::<u32>(i);
        s.store_plain::<u32>(place + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::{FULL_WORK_WEIGHT, priority_slot, work_slot};

    /// `X4MP_OWN_PATH=2` weighted LPT places heavy full formations first, full singletons before cheap.
    #[test]
    fn work_slot_orders_heaviest_full_groups_first_and_cheap_singletons_last() {
        let largest = 20u32;
        let full_20 = work_slot(largest, 20, 20);
        let full_10 = work_slot(largest, 10, 10);
        let cheap_20 = work_slot(largest, 20, 0);
        let mixed_10 = work_slot(largest, 10, 3);
        let full_1 = work_slot(largest, 1, 1);
        let cheap_2 = work_slot(largest, 2, 0);
        let cheap_1 = work_slot(largest, 1, 0);
        assert_eq!(full_20, 0);
        assert!(full_20 < full_10);
        assert!(full_10 < cheap_20);
        assert!(cheap_20 < mixed_10);
        assert!(mixed_10 < full_1);
        assert!(full_1 < cheap_2);
        assert!(cheap_2 < cheap_1);
        assert_eq!(cheap_1, largest * FULL_WORK_WEIGHT - 1);
        // Clamps malformed `full_count > count` safely without underflow.
        assert_eq!(work_slot(largest, 5, 99), work_slot(largest, 5, 5));
    }

    /// Fallback `priority_slot` puts multi-agent groups first, full singletons next, cheap singletons last.
    #[test]
    fn priority_slot_orders_full_singletons_before_cheap_singletons() {
        let largest = 5u32;
        assert_eq!(priority_slot(largest, 5, 0, true), 0);
        assert_eq!(priority_slot(largest, 2, 0, true), 3);
        assert_eq!(priority_slot(largest, 1, 0, true), 4);
        assert_eq!(priority_slot(largest, 1, 1, true), 5);
        // Default mode (`prioritize_full == false`) keeps legacy size-only buckets unchanged.
        assert_eq!(priority_slot(largest, 1, 0, false), 4);
        assert_eq!(priority_slot(largest, 1, 1, false), 4);
        // Degenerate all-singleton pass (`largest == 1`) still separates full (0) before cheap (1).
        assert_eq!(priority_slot(1, 1, 0, true), 0);
        assert_eq!(priority_slot(1, 1, 1, true), 1);
    }
}

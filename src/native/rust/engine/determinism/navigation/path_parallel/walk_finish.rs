//! Step 3 of the walk, on the pathing thread once every key piece is done (C: ppar_walk_finish,
//! ppar_make_schedule): the map in task order (an agent in two batches keeps its first task; the walk check
//! refuses such a pass), the unkeyed agents of each batch joined, the batches' order hashes, every formation
//! member with its leader when the leader is in the pass, the keyed turns' cheap flags, the groups; then the
//! schedule.
use core::mem::offset_of;

use x4::c::{slice, slice_mut};
use x4::mem::prefetch;
use x4::{Address, Cell, Ordering, gate, os, perf_hooks};

use super::c_api;
use super::groups_run::spin;
use super::keyed_turns::keyed_cheap_fast;
use super::map_find::{find_at, map_get_at, map_put_at, slot_at, slot_of_masked, union_at};
use super::state::STATE;
use super::tables_make::{TOKEN_AUX, token_index, us};
use super::types::{Group, MAP, MAX_BATCHES, MAX_TASKS, ORDER_REVERSE, ORDER_SIZE, Slot, Task};

/// FNV-1a's offset basis.
const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a's prime.
const FNV_PRIME: u64 = 0x0100_0000_01b3;
/// The map's smallest size.
const MAP_SMALLEST: u32 = 1024;
/// How far ahead the map's slots are asked for (16 hides L3/NUMA latency on Threadripper/Zen3).
const MAP_AHEAD: u32 = 16;
/// Power-of-two ring length holding precomputed map slot hashes `MAP_AHEAD` steps ahead.
const SLOT_RING_LEN: usize = 32;
/// Mask for indexing the precomputed slot ring buffer.
const SLOT_RING_MASK: usize = SLOT_RING_LEN - 1;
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
    let batches = (STATE.pass_batches.get() as usize).min(MAX_BATCHES);
    let mut unmapped_first = [u32::MAX; MAX_BATCHES];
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
    // 1-entry register cache skips repeated hash probes & `ids[leader]` loads across adjacent wingmen.
    let mut last_leader_agent = 0usize;
    let mut last_leader_task: Option<u32> = None;
    let mut last_leader_id = 0u64;
    let full_words = (t as usize).div_ceil(64).min(FULL_WORDS);
    FULL_BITS.with_mut(|bits| {
        bits[..full_words].fill(0);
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
                if leader_agent == last_leader_agent {
                    last_leader_task
                } else {
                    let found = map_get_at(
                        map_base,
                        mask,
                        epoch,
                        slot_ring[(i as usize) & SLOT_RING_MASK],
                        leader_agent,
                    );
                    last_leader_agent = leader_agent;
                    last_leader_task = found;
                    last_leader_id = match found {
                        Some(lt) if now != 0 => {
                            ids_base.offset(lt as usize * size_of::<u64>()).load_plain::<u64>()
                        }
                        _ => 0,
                    };
                    found
                }
            } else {
                None
            };
            if let Some(leader) = leader {
                union_at(parent_base, i, leader);
                members += 1;
            }
            let k = tasks_base.offset(i as usize * size_of::<Task>());
            let cheap = if now != 0 {
                let key = if leader.is_some() && last_leader_id != 0 {
                    last_leader_id
                } else {
                    ids_base.offset(i as usize * size_of::<u64>()).load_plain::<u64>()
                };
                let batch_idx = usize::from(k.offset(offset_of!(Task, batch)).load_plain::<u16>());
                let c = keyed_cheap_fast(key, batch_kind[batch_idx], now, tick_turn);
                k.offset(offset_of!(Task, cheap)).store_plain::<u8>(c);
                c
            } else {
                k.offset(offset_of!(Task, cheap)).load_plain::<u8>()
            };
            if cheap == 0 {
                full += 1;
                bits[(i as usize) >> 6] |= 1u64 << (i & 63);
            }
        }
    });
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
    FULL_BITS.with_mut(|bits| {
        for i in 0..t {
            let is_full = ((bits[(i as usize) >> 6] >> (i & 63)) & 1) as u32;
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
    });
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

/// Sort key for group `g`: work-weighted (`count + full * (FULL_WORK_WEIGHT - 1)`) when `prioritize_full` is
/// enabled, or plain group size `count` otherwise.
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
pub(super) fn radix_schedule(groups: &[Group], keys: &mut [u32], schedule: &mut [u32], prioritize_full: bool) {
    let n = groups.len();
    if n == 0 || keys.len() < n || schedule.len() < n {
        return;
    }
    let mut counts = [0u32; RADIX_BUCKETS];
    let mut overflow = 0usize;
    for (i, (&g, key_slot)) in groups.iter().zip(keys[..n].iter_mut()).enumerate() {
        let k = schedule_key(g, prioritize_full);
        *key_slot = k;
        if (k as usize) < RADIX_BUCKETS {
            counts[k as usize] += 1;
        } else {
            schedule[overflow] = i as u32;
            overflow += 1;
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
    for (i, &k) in keys[..n].iter().enumerate() {
        if (k as usize) < RADIX_BUCKETS {
            let slot = &mut offsets[k as usize];
            let pos = *slot as usize;
            *slot = (pos + 1) as u32;
            schedule[pos] = i as u32;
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
}

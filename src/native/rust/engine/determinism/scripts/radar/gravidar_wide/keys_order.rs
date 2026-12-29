//! Sort by class, then key. A tie is a refusal even when the two zones are unnamed.
use x4::data::{component, gravidar_zone_group};
use x4::guard::{self, Filter};
use x4::{Address, CText};

use super::c_api as c;
use super::plans_cache;
use super::state::{add, table};
use super::types::{GROUP, NONE, PRIME};

/// The volatile gather callback reads the zone pointer and runtime ID under one outer fault filter.
pub fn gather_raw(groups: Address, count: usize, out: Address) -> bool {
    for index in 0..count {
        let key = groups.offset(index * GROUP).offset(gravidar_zone_group::proposed::KEY.offset);
        let zone = key.load_plain::<Address>();
        if zone.is_null() {
            return false;
        }
        let id = zone.offset(component::RUNTIME_ID.offset).load_plain::<u64>();
        out.offset(index * size_of::<u64>()).store_plain(id);
        if id == 0 {
            return false;
        }
    }
    true
}

/// Convert only access violations and guard-page faults into an unavailable zone.
pub fn gather(groups: Address, count: usize) -> bool {
    guard::catch(Filter::AccessOrGuardPage, || c::gather(groups, count as u32) != 0).unwrap_or(false)
}

/// The test override has the same fallback as the identity registry when it supplies no key.
pub fn key_of(runtime: u64) -> (u64, u32) {
    let mut class = NONE;
    let key = c::identity_key(runtime, &mut class);
    if key == 0 { (runtime, NONE) } else { (key, class) }
}

/// Insertion-sort run size for hybrid bottom-up merge sort.
const RUN: usize = 24;

/// Class and key are ordered in the same direction.
#[inline(always)]
fn before_slices(classes: &[u8], keys: &[u64], a: u32, b: u32) -> bool {
    let (a, b) = (a as usize, b as usize);
    let ca = classes[a];
    let cb = classes[b];
    if ca != cb { ca < cb } else { keys[a] < keys[b] }
}

/// Stable insertion sort over a small run of original indices.
#[inline]
fn insertion_run(classes: &[u8], keys: &[u64], slice: &mut [u32]) {
    for i in 1..slice.len() {
        let old = slice[i];
        let mut j = i;
        while j != 0 && before_slices(classes, keys, old, slice[j - 1]) {
            slice[j] = slice[j - 1];
            j -= 1;
        }
        slice[j] = old;
    }
}

/// Stable O(N log N) hybrid insertion + bottom-up merge sort over slice views, then strict-order check and
/// FNV-1a named-zone digest update. Returns `None` on a strict-order collision (leaving `*order_hash` at the
/// exact prefix hashed before the colliding pair).
pub(crate) fn sort_perm_slices(
    classes: &[u8],
    keys: &[u64],
    perm: &mut [u32],
    scratch: &mut [u32],
    order_hash: &mut u64,
) -> Option<u32> {
    let n = perm.len();
    if n <= RUN {
        insertion_run(classes, keys, perm);
    } else {
        // 1. Insertion-sort fixed-size runs in place.
        let mut start = 0;
        while start < n {
            let end = (start + RUN).min(n);
            insertion_run(classes, keys, &mut perm[start..end]);
            start = end;
        }
        // 2. Bottom-up stable merge ping-ponging between `perm` and `scratch`.
        let mut width = RUN;
        let mut in_scratch = false;
        while width < n {
            let (src, dst): (&[u32], &mut [u32]) =
                if in_scratch { (&scratch[..n], &mut perm[..n]) } else { (&perm[..n], &mut scratch[..n]) };
            let mut lo = 0;
            while lo < n {
                let mid = (lo + width).min(n);
                let hi = (mid + width).min(n);
                if mid == hi || !before_slices(classes, keys, src[mid], src[mid - 1]) {
                    dst[lo..hi].copy_from_slice(&src[lo..hi]);
                } else {
                    let mut i = lo;
                    let mut j = mid;
                    let mut k = lo;
                    while i < mid && j < hi {
                        if !before_slices(classes, keys, src[j], src[i]) {
                            dst[k] = src[i];
                            i += 1;
                        } else {
                            dst[k] = src[j];
                            j += 1;
                        }
                        k += 1;
                    }
                    if i < mid {
                        dst[k..hi].copy_from_slice(&src[i..mid]);
                    } else if j < hi {
                        dst[k..hi].copy_from_slice(&src[j..hi]);
                    }
                }
                lo = hi;
            }
            in_scratch = !in_scratch;
            width <<= 1;
        }
        if in_scratch {
            perm.copy_from_slice(&scratch[..n]);
        }
    }
    let mut moved = 0u32;
    let mut hash = *order_hash;
    for (i, &old) in perm.iter().enumerate() {
        if i != 0 && !before_slices(classes, keys, perm[i - 1], old) {
            *order_hash = hash;
            return None;
        }
        let cls = classes[old as usize];
        if u32::from(cls) != NONE {
            let word = (u64::from(cls) << 62) ^ keys[old as usize];
            hash = (hash ^ word).wrapping_mul(PRIME);
        }
        moved += u32::from(i != old as usize);
    }
    *order_hash = hash;
    Some(moved)
}

/// Reuse a validated permutation or rebuild it from the current runtime IDs.
pub fn order(plan: Option<usize>, first: usize, count: usize) -> Option<u32> {
    if let Some(moved) = plan.and_then(|i| plans_cache::reuse(i, first, count)) {
        return Some(moved);
    }
    let mut unnamed = 0u32;
    let perm = table(&c::perm);
    for i in 0..count {
        let (key, class) = key_of(table(&c::now_runtime).at(i));
        table(&c::keys).set_at(i, key);
        table(&c::classes).set_at(i, class as u8);
        perm.set_at(first + i, i as u32);
        unnamed += u32::from(class == NONE);
    }
    add(&c::unmapped, u64::from(unnamed));
    add(&c::unnamed_now, u64::from(unnamed));
    // `c::rank` is always populated *after* `order()` returns, so it serves as zero-allocation merge scratch.
    let mut hash = c::order_hash.get();
    let moved = perm.with_mut(|slots| {
        table(&c::classes).with_mut(|classes| {
            table(&c::keys).with_mut(|keys| {
                table(&c::rank).with_mut(|scratch| {
                    sort_perm_slices(
                        classes,
                        keys,
                        &mut slots[first..first + count],
                        &mut scratch[..count],
                        &mut hash,
                    )
                })
            })
        })
    });
    c::order_hash.set(hash);
    let Some(moved) = moved else {
        c::set_stage(CText::of(c"sort_collision"));
        return None;
    };
    if let Some(index) = plan {
        plans_cache::save(index, first, count, moved, unnamed);
    }
    Some(moved)
}

#[cfg(test)]
mod tests {
    /// Reference O(N^2) insertion sort matching the original `keys_order::sort` semantics.
    fn reference_insertion_sort(
        classes: &[u8],
        keys: &[u64],
        perm: &mut [u32],
        order_hash: &mut u64,
    ) -> Option<u32> {
        let before = |a: u32, b: u32| -> bool {
            let (a, b) = (a as usize, b as usize);
            match classes[a].cmp(&classes[b]) {
                core::cmp::Ordering::Equal => keys[a] < keys[b],
                order => order.is_lt(),
            }
        };
        for i in 1..perm.len() {
            let old = perm[i];
            let mut j = i;
            while j != 0 && before(old, perm[j - 1]) {
                perm[j] = perm[j - 1];
                j -= 1;
            }
            perm[j] = old;
        }
        let mut moved = 0u32;
        let mut hash = *order_hash;
        for (i, &old) in perm.iter().enumerate() {
            if i != 0 && !before(perm[i - 1], old) {
                *order_hash = hash;
                return None;
            }
            let cls = classes[old as usize];
            if u32::from(cls) != super::NONE {
                let word = (u64::from(cls) << 62) ^ keys[old as usize];
                hash = (hash ^ word).wrapping_mul(super::PRIME);
            }
            moved += u32::from(i != old as usize);
        }
        *order_hash = hash;
        Some(moved)
    }

    /// Prove hybrid bottom-up merge sort produces bit-for-bit identical permutations, moved counts, hashes, and
    /// collision behavior against the O(N^2) reference across edge sizes (0..=64, 128, 512, 2048).
    #[test]
    fn hybrid_merge_sort_matches_insertion_bit_for_bit() {
        extern crate std;
        use std::vec;
        use std::vec::Vec;

        let mut sizes: Vec<usize> = (0..=64).collect();
        sizes.extend_from_slice(&[95, 96, 97, 128, 255, 512, 1024, 2048]);
        for &n in &sizes {
            let mut rng = 0x1234_5678_9abc_def0u64 ^ (n as u64);
            let mut classes = Vec::with_capacity(n);
            let mut keys = Vec::with_capacity(n);
            for i in 0..n {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                classes.push(((rng >> 62) % 3) as u8);
                keys.push(rng ^ (i as u64));
            }
            let mut perm_ref: Vec<u32> = (0..n as u32).collect();
            let mut perm_new = perm_ref.clone();
            let mut scratch = vec![0u32; n];
            let mut hash_ref = 0xcbf2_9ce4_8422_2325u64;
            let mut hash_new = hash_ref;
            let moved_ref = reference_insertion_sort(&classes, &keys, &mut perm_ref, &mut hash_ref);
            let moved_new =
                super::sort_perm_slices(&classes, &keys, &mut perm_new, &mut scratch, &mut hash_new);
            assert_eq!(moved_new, moved_ref, "moved mismatch at n={n}");
            assert_eq!(hash_new, hash_ref, "hash mismatch at n={n}");
            assert_eq!(perm_new, perm_ref, "perm mismatch at n={n}");
        }
        // Duplicate key collision must return None with identical partial hash.
        let classes = [0u8, 1, 0, 1];
        let keys = [10u64, 20, 10, 30];
        let mut perm_ref = [0u32, 1, 2, 3];
        let mut perm_new = perm_ref;
        let mut scratch = [0u32; 4];
        let mut hash_ref = 0xcbf2_9ce4_8422_2325u64;
        let mut hash_new = hash_ref;
        assert_eq!(reference_insertion_sort(&classes, &keys, &mut perm_ref, &mut hash_ref), None);
        assert_eq!(
            super::sort_perm_slices(&classes, &keys, &mut perm_new, &mut scratch, &mut hash_new),
            None
        );
        assert_eq!(hash_new, hash_ref);
    }

    /// Microbenchmark optimized `gravidar_wide::keys_order::sort_perm_slices` across 128, 512, and 2,048 zone groups.
    #[test]
    fn ws_b_bench_gravidar_wide_sort() {
        extern crate std;
        use std::vec;
        use std::vec::Vec;
        use x4::os;

        let expected_hashes = [
            (128usize, 0xe31a_452e_7b58_b0afu64),
            (512, 0xc7b1_78cc_6f9b_f2a1),
            (2048, 0x3115_d2a3_f699_4449),
        ];
        let freq = os::performance_frequency() as f64;
        for &(n, expected_hash) in &expected_hashes {
            let mut rng = 0x1234_5678_9abc_def0u64 ^ (n as u64);
            let mut classes = Vec::with_capacity(n);
            let mut keys = Vec::with_capacity(n);
            for i in 0..n {
                rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                classes.push(((rng >> 62) % 3) as u8);
                keys.push(rng ^ (i as u64));
            }
            let iters = if n <= 512 { 500usize } else { 100usize };
            let mut perm: Vec<u32> = (0..n as u32).collect();
            let mut scratch = vec![0u32; n];
            let mut last_hash = 0u64;
            let t0 = os::performance_counter();
            for _ in 0..iters {
                for (i, slot) in perm.iter_mut().enumerate() {
                    *slot = i as u32;
                }
                let mut hash = 0xcbf2_9ce4_8422_2325u64;
                let moved = super::sort_perm_slices(&classes, &keys, &mut perm, &mut scratch, &mut hash)
                    .expect("strict order");
                assert!(moved > 0);
                last_hash = hash;
            }
            let t1 = os::performance_counter();
            assert_eq!(last_hash, expected_hash, "hash diverged from baseline at n={n}");
            let ns = ((t1 - t0) as f64 * 1e9 / freq) / iters as f64;
            std::println!(
                "WS_B_BENCH gravidar_wide_sort n={}: {:.0}ns/sort (hash={:#018x})",
                n,
                ns,
                last_hash
            );
        }
    }
}

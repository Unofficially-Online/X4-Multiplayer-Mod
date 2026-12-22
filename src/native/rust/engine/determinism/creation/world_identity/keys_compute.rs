//! Portable keys: the saved ID, else (when world_created armed them) the created ID, each with its class.
use x4::{Address, Ordering};

use super::c_api;
use super::caches_read::sealed_slab_here;
use super::ids_record::{bucket, cached_lookup, lookup, probe_at};
use super::state::{CREATED_GENERATION, PORTABLE_CREATED, SEALED, STATE, TABLE};
use super::types::{CACHE_ENTRIES, CacheSlab, CacheTable, Entry, KEY_CREATED, KEY_NONE, KEY_SAVED, Table};

/// Per-chunk hoisted reader for sealed `world_identity` + `world_created` lookups in `PATH_PARALLEL::PHASE_KEYS`.
///
/// Captures `TABLE`, the calling worker's cache-line-isolated `CacheSlab` + `CacheTable`, and `portable`
/// once per chunk (256 tasks) instead of re-validating 6 globals + TLS + C FFI on every agent.
/// Accumulates `hits`/`misses` locally in registers and flushes once on drop.
pub(crate) struct PassKeyReader {
    /// Sealed saved-ID table (`None` if unsealed, `memo_mode != 0`, or unallocated -> falls back to `key()`).
    fast: Option<(Table, &'static CacheSlab, CacheTable)>,
    /// Hoisted `PORTABLE_CREATED != 0`.
    portable: bool,
    /// Worker-local cache hit count flushed to `slab.hits` on drop.
    local_hits: u64,
    /// Worker-local cache miss count flushed to `slab.misses` on drop.
    local_misses: u64,
}

impl PassKeyReader {
    /// Snapshot sealed table and this worker's slab once before a `keys_range` chunk.
    #[inline]
    pub(crate) fn capture() -> Self {
        let portable = PORTABLE_CREATED.load(Ordering::Acquire) != 0;
        let fast = if SEALED.load(Ordering::Acquire) != 0
            && STATE.memo_mode.load(Ordering::Relaxed) == 0
            && let Some(table) = TABLE.get()
            && let Some((_, slab, entries)) = sealed_slab_here()
        {
            Some((table, slab, entries))
        } else {
            None
        };
        Self { fast, portable, local_hits: 0, local_misses: 0 }
    }

    /// Prefetch this worker's cache slab slot for `runtime` with zero TLS/global/FFI overhead.
    #[inline(always)]
    pub(crate) fn prefetch(&self, runtime: u64) {
        if let Some((_, _, entries)) = self.fast {
            let at = bucket(runtime) & (CACHE_ENTRIES - 1);
            x4::mem::prefetch(Address::new(entries.as_ptr().wrapping_add(at) as usize));
        } else {
            super::ids_record::prefetch(runtime);
        }
    }

    /// Resolve `(key, class)` for `runtime` while caller holds `world_created::read_guard()`.
    #[inline(always)]
    pub(crate) fn key_unlocked(&mut self, runtime: u64) -> (u64, u32) {
        if runtime == 0 {
            return (0, KEY_NONE);
        }
        let Some((table, _, entries)) = self.fast else {
            return key(runtime);
        };
        let hash = bucket(runtime);
        let at = hash & (CACHE_ENTRIES - 1);
        let cached = entries.at(at);
        let saved = if cached.runtime == runtime {
            self.local_hits += 1;
            cached.saved
        } else {
            let found = probe_at(table, runtime, hash);
            entries.set_at(at, Entry { runtime, saved: found });
            self.local_misses += 1;
            found
        };
        if saved != 0 {
            return (saved, KEY_SAVED);
        }
        if self.portable {
            let created = crate::determinism::creation::world_created::find_runtime_unlocked(runtime);
            if created != 0 {
                return (created, KEY_CREATED);
            }
        }
        (0, KEY_NONE)
    }
}

impl Drop for PassKeyReader {
    /// Flush accumulated chunk-local slab hit/miss counters once per chunk.
    #[inline]
    fn drop(&mut self) {
        if let Some((_, slab, _)) = self.fast {
            if self.local_hits != 0 {
                slab.hits.set(slab.hits.get().wrapping_add(self.local_hits));
            }
            if self.local_misses != 0 {
                slab.misses.set(slab.misses.get().wrapping_add(self.local_misses));
            }
        }
    }
}

/// The portable keys include created IDs (C's world_key_portable).
#[inline]
pub fn portable() -> bool {
    PORTABLE_CREATED.load(Ordering::Acquire) != 0
}

/// The portable key of `runtime` and its class: saved, else created, else (0, NONE) (C's world_identity_key).
///
/// Unified single-validation fast path for the sealed common case (eliminates triple redundant
/// `SEALED`/`EPOCH`/`COUNT`/`SLAB_HERE` validation and 8-slot front-cache thrashing).
#[inline]
pub fn key(runtime: u64) -> (u64, u32) {
    if runtime == 0 {
        return (0, KEY_NONE);
    }
    let saved = if SEALED.load(Ordering::Acquire) != 0
        && STATE.memo_mode.load(Ordering::Relaxed) == 0
        && let Some(table) = TABLE.get()
        && let Some((_, slab, entries)) = sealed_slab_here()
    {
        cached_lookup(table, runtime, slab, entries)
    } else {
        lookup(runtime)
    };
    if saved != 0 {
        return (saved, KEY_SAVED);
    }
    if portable() {
        let created = c_api::created_lookup(runtime);
        if created != 0 {
            return (created, KEY_CREATED);
        }
    }
    (0, KEY_NONE)
}

/// The keys' generation for consumers' caches: the created table's, 0 while the portable keys are off (the
/// saved table never changes after the seal) (C's world_identity_generation).
#[inline]
pub fn generation() -> u64 {
    if portable() { CREATED_GENERATION.load(Ordering::Acquire) as u64 } else { 0 }
}

#[cfg(test)]
mod tests {
    /// Microbenchmark `world_identity::key` on 10,000 saved+created runtime IDs (1T and 8T parallel).
    #[test]
    fn ws_b_bench_world_identity_10k() {
        extern crate std;
        use std::sync::Arc;
        use std::thread;
        use std::vec::Vec;
        use x4::{Ordering, os};

        use super::super::caches_read::table_address;
        use super::super::ids_record::record;
        use super::super::state::{COUNT, EPOCH, PORTABLE_CREATED, SEALED, STATE, TABLE};
        use super::super::types::{CACHE_SLABS, CacheTable, KEY_SAVED, Table};
        use super::key;

        if TABLE.get().is_none() {
            TABLE.set(Table::allocate());
        }
        assert!(TABLE.get().is_some());
        SEALED.store(0, Ordering::SeqCst);
        EPOCH.store(0, Ordering::SeqCst);
        PORTABLE_CREATED.store(0, Ordering::SeqCst);

        let n = 10_000usize;
        let mut rts = Vec::with_capacity(n);
        for i in 0..n {
            let rt = ((i as u64 + 1) << 25) | ((i as u64) + 100);
            let saved = (i as u64 + 1).wrapping_mul(0x517c_c1b7_2722_0a95) | 1;
            let _ = record(rt, saved);
            rts.push((rt, saved));
        }
        SEALED.store(1, Ordering::SeqCst);
        STATE.epochs.bump();
        let ep = STATE.epochs.get();
        EPOCH.store(ep, Ordering::SeqCst);
        let cnt = COUNT.load(Ordering::Acquire);
        let tbl = table_address();
        // Pre-allocate cache slabs so refresh_slab doesn't invoke C mem_count::buffer in unit tests.
        for s in 0..CACHE_SLABS {
            let slab = &STATE.slabs[s].slab;
            if slab.entries.get().is_none() {
                slab.entries.set(CacheTable::allocate());
            }
            slab.epoch.set(ep);
            slab.count.set(cnt);
            slab.table.set(tbl);
        }

        // Warm thread slab and verify correctness.
        for &(rt, expected) in &rts {
            let (got, cls) = key(rt);
            assert_eq!(got, expected);
            assert_eq!(cls, KEY_SAVED);
        }

        let freq = os::performance_frequency() as f64;
        let iters = 40usize;
        let mut sink = 0u64;
        let t0 = os::performance_counter();
        for _ in 0..iters {
            for &(rt, _) in &rts {
                let (k, _) = key(rt);
                sink ^= k;
            }
        }
        let t1 = os::performance_counter();
        let st_ns = ((t1 - t0) as f64 * 1e9 / freq) / iters as f64;

        // 8-thread steady-state parallel lookup benchmark (mirrors persistent workers in PATH_PARALLEL PHASE_KEYS,
        // without OS thread::spawn latency masking cache-line scaling).
        let shared = Arc::new(rts);
        let bench_8t = |use_pass_reader: bool| -> (f64, u64) {
            let barrier = Arc::new(std::sync::Barrier::new(8));
            let start_qpc = Arc::new(std::sync::atomic::AtomicI64::new(0));
            let mut handles = Vec::with_capacity(8);
            for tid in 0..8usize {
                let data = Arc::clone(&shared);
                let bar = Arc::clone(&barrier);
                let sq = Arc::clone(&start_qpc);
                handles.push(thread::spawn(move || {
                    let chunk = data.len() / 8;
                    let slice = &data[tid * chunk..(tid + 1) * chunk];
                    for &(rt, _) in slice {
                        let _ = key(rt);
                    }
                    bar.wait();
                    if tid == 0 {
                        sq.store(os::performance_counter(), std::sync::atomic::Ordering::Release);
                    }
                    bar.wait();
                    let mut local = 0u64;
                    if use_pass_reader {
                        for _ in 0..iters {
                            let mut reader = super::PassKeyReader::capture();
                            for &(rt, expected) in slice {
                                let (k, cls) = reader.key_unlocked(rt);
                                debug_assert_eq!(k, expected);
                                debug_assert_eq!(cls, KEY_SAVED);
                                local ^= k;
                            }
                        }
                    } else {
                        for _ in 0..iters {
                            for &(rt, _) in slice {
                                let (k, _) = key(rt);
                                local ^= k;
                            }
                        }
                    }
                    bar.wait();
                    let end = if tid == 0 { os::performance_counter() } else { 0 };
                    (local, end)
                }));
            }
            let mut acc = 0u64;
            let mut end_qpc = 0i64;
            for (tid, h) in handles.into_iter().enumerate() {
                let (l, e) = h.join().unwrap();
                acc ^= l;
                if tid == 0 {
                    end_qpc = e;
                }
            }
            let ns = ((end_qpc - start_qpc.load(std::sync::atomic::Ordering::Acquire)) as f64 * 1e9 / freq)
                / iters as f64;
            (ns, acc)
        };
        let (mt_ns, s1) = bench_8t(false);
        let (pass_8t_ns, s2) = bench_8t(true);
        sink ^= s1 ^ s2;
        assert_ne!(sink, u64::MAX);
        std::println!(
            "WS_B_BENCH world_identity_10k: 1T={:.0}ns ({:.1}ns/key) 8T_steady={:.0}ns ({:.2}x) PassKeyReader_8T_steady={:.0}ns ({:.2}x)",
            st_ns,
            st_ns / n as f64,
            mt_ns,
            st_ns / mt_ns,
            pass_8t_ns,
            st_ns / pass_8t_ns,
        );
    }
}

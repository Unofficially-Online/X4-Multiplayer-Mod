//! The window from the radar pass's publish to the pathing join: a hook's way in and out, the failure count, the
//! open (a new, empty side table) and the close (waits for the hooks inside to leave).
use x4::Ordering;

use super::c_api;
use super::state::STATE;

/// Spins of `pause` before the close yields its time slice instead.
const SPINS_BEFORE_YIELD: u32 = 4096;

/// A hook's way in: true inside an open window, counted so the close waits for it to leave (C's gshadow_enter).
pub fn enter() -> bool {
    // C's volatile read, then the Interlocked recheck after the count.
    if STATE.open.load(Ordering::Relaxed) == 0 {
        return false;
    }
    STATE.active.fetch_add(1, Ordering::SeqCst);
    if STATE.open.load(Ordering::SeqCst) != 0 {
        return true;
    }
    STATE.active.fetch_sub(1, Ordering::SeqCst);
    false
}

/// A hook's way out (C's gshadow_leave).
pub fn leave() {
    STATE.active.fetch_sub(1, Ordering::SeqCst);
}

/// A copy that could not be made: this module's and the Gravidar's failure counts (C's gshadow_fail; stop 62).
pub fn fail() {
    STATE.counts.failures.fetch_add(1, Ordering::SeqCst);
    c_api::gravidar_failure_count();
}

/// At the publish, the Gravidar thread held at Run's first lock: a new, empty table, then the window open
/// (C's gshadow_window_open; the table's restart is one kept C expression, as C's lock block).
pub fn open() {
    if !STATE.installed.is_set() {
        return;
    }
    c_api::marking_set(0);
    // Under the kept table's lock: the next generation (never 0), the chunks reused from the first, sizes 0.
    c_api::table_restart();
    STATE.counts.windows.set(STATE.counts.windows.get() + 1);
    STATE.open.swap(1, Ordering::SeqCst);
}

/// At the pathing join: no reader is left; the hooks pass through once those inside have left
/// (C's gshadow_window_close).
pub fn close() {
    if STATE.open.load(Ordering::Relaxed) == 0 {
        return;
    }
    // Before the close: a write after it is marked for the verify only when verification is enabled.
    if STATE.verify_on.load(Ordering::Relaxed) != 0 {
        c_api::marking_set(1);
    }
    STATE.open.swap(0, Ordering::SeqCst);
    let mut spins: u32 = 0;
    while STATE.active.load(Ordering::SeqCst) != 0 {
        if spins < SPINS_BEFORE_YIELD {
            core::hint::spin_loop();
        } else {
            x4::thread::yield_now();
        }
        spins = spins.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use x4::Ordering;

    use super::super::state::STATE;
    use super::super::types::{BUCKETS, Bucket};

    /// Verify default `verify_on` is 1 for synthetic tests and can be gated to 0 for production.
    #[test]
    fn verify_gate_defaults_on_and_toggles() {
        assert_eq!(STATE.verify_on.load(Ordering::Relaxed), 1);
        STATE.verify_on.store(0, Ordering::Relaxed);
        assert_eq!(STATE.verify_on.load(Ordering::Relaxed), 0);
        STATE.verify_on.store(1, Ordering::Relaxed);
    }

    /// Microbenchmark SRWLock-guarded vs lock-free Acquire bucket lookups over 100k probes (models `gshadow_lookup` / `gshadow_snap`).
    #[test]
    fn ws_b_bench_gravidar_shadow_lookup() {
        extern crate std;
        use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering as StdOrd};
        use std::vec;
        use x4::os;
        use x4::sync::SrwLock;

        /// Bucket layout matching `gshadow_bucket` for lock-free Acquire lookup measurement.
        #[repr(C)]
        struct BenchBucket {
            /// Generation tag.
            generation: AtomicU32,
            /// Padding.
            _pad: u32,
            /// Head pointer.
            head: AtomicUsize,
        }

        let lock = SrwLock::new();
        let mut table_plain = vec![Bucket::default(); BUCKETS];
        let table_atomic: std::vec::Vec<BenchBucket> = (0..BUCKETS)
            .map(|_| BenchBucket { generation: AtomicU32::new(0), _pad: 0, head: AtomicUsize::new(0) })
            .collect();
        let current_gen = 7u32;
        for id in 1u64..=2000 {
            let slot = (id.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 50) as usize;
            table_plain[slot].generation = current_gen;
            table_plain[slot].head = x4::Address::new(id as usize);
            table_atomic[slot].head.store(id as usize, StdOrd::Release);
            table_atomic[slot].generation.store(current_gen, StdOrd::Release);
        }

        let n = 100_000usize;
        let freq = os::performance_frequency() as f64;
        let mut sink_locked = 0usize;
        let t0 = os::performance_counter();
        for i in 0..n {
            let id = ((i % 2000) + 1) as u64;
            let slot = (id.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 50) as usize;
            // Original `gshadow_lookup` took SRWLockShared TWICE (once for pin, once for snap).
            let pin = lock.with_shared(|| {
                let b = &table_plain[slot];
                if b.generation == current_gen { b.head.value() } else { 0 }
            });
            let snap = lock.with_shared(|| {
                let b = &table_plain[slot];
                if b.generation == current_gen { b.head.value() } else { 0 }
            });
            sink_locked = sink_locked.wrapping_add(pin ^ snap);
        }
        let t1 = os::performance_counter();

        let pins_window = AtomicU32::new(0);
        let mut sink_lf = 0usize;
        let t2 = os::performance_counter();
        for i in 0..n {
            let id = ((i % 2000) + 1) as u64;
            let slot = (id.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 50) as usize;
            let pin = if pins_window.load(StdOrd::Relaxed) != 0 {
                let b = &table_atomic[slot];
                if b.generation.load(StdOrd::Acquire) == current_gen {
                    b.head.load(StdOrd::Acquire)
                } else {
                    0
                }
            } else {
                0
            };
            let b = &table_atomic[slot];
            let snap = if b.generation.load(StdOrd::Acquire) == current_gen {
                b.head.load(StdOrd::Acquire)
            } else {
                0
            };
            sink_lf = sink_lf.wrapping_add(pin ^ snap);
        }
        let t3 = os::performance_counter();

        assert_ne!(sink_lf, 0);
        assert_eq!(sink_locked, 0);
        let locked_ns = (t1 - t0) as f64 * 1e9 / freq;
        let lf_ns = (t3 - t2) as f64 * 1e9 / freq;
        std::println!(
            "WS_B_BENCH gravidar_shadow_lookup_100k: srwlock_2x={:.0}ns ({:.1}ns/op) lockfree_nopins={:.0}ns ({:.1}ns/op) ({:.2}x)",
            locked_ns,
            locked_ns / n as f64,
            lf_ns,
            lf_ns / n as f64,
            locked_ns / lf_ns,
        );
    }
}

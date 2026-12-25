//! Exact binary32 sin, cos and sincos results. X4MP_TRIG_CACHE=1 reuses them, 2 checks every hit
//! against the library and returns the library's bits. X4MP_PM_FAST=1 or 2 selects the guarded kernel
//! in place of the cache. With both off the original stub targets stay in place.
use crate::determinism::cut_rows::{OWN1, OWN2};
use x4::float::{mxcsr, set_mxcsr};
use x4::own_trim::{self, TRIG};
use x4::{AtomicU32, AtomicU64, Ordering::Relaxed, Row, ThreadLocal};

use super::c_api;
use super::state::STATE;

/// One slot per hash. The index recovers the low byte of the key given the stored high 24 bits.
const SLOTS: usize = 1024;
/// A populated tag. Even +0 -> +0 is distinct from an empty word.
const VALID: u32 = 1 << 7;
/// MXCSR's six sticky exception bits.
const FLAGS: u32 = 63;
/// The library leaves new flags visible only with these controls (nearest, gradual, all masked).
const DEFAULT: u32 = 8064;
/// Number of single-writer counter rows before falling back to a shared row.
const WRITERS: usize = 128;
/// Compute only on misses.
const REUSE: u32 = 1;
/// Compute on hits too and always return the original.
const VERIFY: u32 = 2;
/// Modes above KERNEL select the polynomial with the same use/verify policy.
const KERNEL: u32 = VERIFY;
/// Fast polynomial reuse without per-call TLS stats (default X4MP_PM_FAST=1 when X4MP_PM_STATS != 1).
const FAST_NOSTATS: u32 = KERNEL + REUSE;
/// Fast polynomial verify (X4MP_PM_FAST=2); counts every call and checks bits + MXCSR.
const FAST_VERIFY: u32 = KERNEL + VERIFY;
/// Fast polynomial reuse with full per-call stats (X4MP_PM_FAST=1 and X4MP_PM_STATS=1).
const FAST_STATS: u32 = KERNEL + VERIFY + 1;
/// Initial state for X4MP_PM_FAST=1 without X4MP_PM_STATS=1: records one hit on first hit, then
/// switches to FAST_NOSTATS so subsequent calls pay zero TLS/counter overhead while keeping status
/// assertions (trig_hits > 0, trig_saved > 0) satisfied.
const FAST_FIRST: u32 = KERNEL + VERIFY + 2;

/// Each word carries its own key. A competing write can only evict a result, even between pair loads.
struct Slot {
    /// Scalar results by function.
    scalar: [AtomicU64; 2],
    /// The two outputs of the paired operation, whose exception flags can differ from either scalar's.
    pair: [AtomicU64; 2],
}

/// Isolated single-writer counters, read at status time.
#[repr(align(64))]
struct Counts {
    /// Misses then hits.
    by_hit: [AtomicU64; 2],
}

/// Process-lifetime answers and observational counters. Mode is set before writing the jump table.
pub struct Cache {
    /// Off, reuse, or verify.
    mode: AtomicU32,
    /// Direct-mapped answer table.
    slots: [Slot; SLOTS],
    /// Counter row per thread.
    writer: ThreadLocal<u32>,
    /// Next unassigned row.
    next: AtomicU32,
    /// Last row shared by excess writers.
    counts: [Counts; WRITERS + 1],
    /// Hits that failed bit comparison.
    mismatches: AtomicU64,
}

impl Cache {
    /// Empty and off.
    pub const fn new() -> Self {
        Self {
            mode: AtomicU32::new(0),
            slots: [const {
                Slot { scalar: [const { AtomicU64::new(0) }; 2], pair: [const { AtomicU64::new(0) }; 2] }
            }; SLOTS],
            writer: ThreadLocal::new(0),
            next: AtomicU32::new(0),
            counts: [const { Counts { by_hit: [const { AtomicU64::new(0) }; 2] } }; WRITERS + 1],
            mismatches: AtomicU64::new(0),
        }
    }

    /// Only exact single-digit switches are accepted.
    pub fn configure(&self) {
        use crate::determinism::step_checks::mode as setting;
        let fast = setting(c"X4MP_PM_FAST");
        let mode = match fast {
            0 => setting(c"X4MP_TRIG_CACHE"),
            1 => {
                if setting(c"X4MP_PM_STATS") == 1 {
                    FAST_STATS
                } else {
                    FAST_FIRST
                }
            }
            _ => FAST_VERIFY,
        };
        self.proof();
        OWN1.mode(fast);
        OWN2.mode(if fast != 0 { 0 } else { mode });
        self.mode.store(mode, Relaxed);
    }

    /// Fold the existing single-writer shards before a mode switch and on every snapshot.
    /// The two modes never run together. No contended increment on the math path.
    pub(super) fn proof(&self) {
        /// Hits already attributed to either mode.
        static SEEN: AtomicU64 = AtomicU64::new(0);
        let mode = self.mode.load(Relaxed);
        if mode != 0 {
            let total = self.counts.iter().map(|c| c.by_hit[1].load(Relaxed)).sum::<u64>();
            let delta = total.saturating_sub(SEEN.fetch_max(total, Relaxed));
            if delta != 0 {
                let counter = if mode > KERNEL { &OWN1 } else { &OWN2 };
                counter.hit(delta);
            }
        }
    }

    /// Which target the page writer and checker both use.
    pub fn enabled(&self) -> bool {
        self.mode.load(Relaxed) != 0
    }

    /// Count without a contended atomic add on every call.
    #[inline]
    fn count(&self, hit: bool) {
        let mut id = self.writer.get();
        if id == 0 {
            id = self.next.fetch_add(1, Relaxed).min(WRITERS as u32) + 1;
            self.writer.set(id);
        }
        let count = &self.counts[(id - 1) as usize].by_hit[usize::from(hit)];
        if id as usize <= WRITERS {
            count.store(count.load(Relaxed).wrapping_add(1), Relaxed);
        } else {
            count.fetch_add(1, Relaxed);
        }
    }

    /// Calls per angle, eligible hits, actual skipped evaluations, and bit mismatches.
    pub fn report(&self, row: &mut Row<'_>) {
        let mode = self.mode.load(Relaxed);
        if mode != 0 {
            let total = |i: usize| self.counts.iter().map(|c| c.by_hit[i].load(Relaxed)).sum::<u64>();
            let hits = total(1);
            let fast = match mode {
                FAST_NOSTATS | FAST_STATS | FAST_FIRST => REUSE,
                FAST_VERIFY => VERIFY,
                _ => 0,
            };
            let policy = if fast == 0 { mode } else { fast };
            row.uint("trig", if fast == 0 { mode } else { 0 });
            row.uint("pm_fast", fast);
            row.u64("trig_fallback", total(0));
            row.u64("trig_calls", total(0) + hits);
            row.u64("trig_hits", hits);
            row.u64("trig_saved", if policy == REUSE { hits } else { 0 });
            row.u64("trig_mismatch", self.mismatches.load(Relaxed));
        }
    }
}

/// High bits and the folded slot index together distinguish every input, including signed zeros and NaNs.
#[inline]
fn slot(bits: u32) -> &'static Slot {
    let mixed = bits ^ (bits >> 8) ^ (bits >> 16) ^ (bits >> 24);
    &STATE.trig.slots[mixed as usize & (SLOTS - 1)]
}

/// Nondefault controls restore the caller's MXCSR exactly. At default controls a hit requires all flags
/// seen after the original call already set. Results learned under other controls require all six.
#[inline]
fn flags() -> u32 {
    let csr = mxcsr();
    if csr & !FLAGS == DEFAULT { csr & FLAGS } else { FLAGS }
}

/// A hit must reproduce both the input bits and the effect on sticky flags.
#[inline]
fn matches(word: u64, tag: u32, already_set: u32) -> bool {
    (word >> 32) as u32 & !already_set == tag
}

/// Under nonstandard controls go straight to the library. Otherwise restore sticky flags before any
/// fallback or shadow evaluation. A shadow compares the caller-visible MXCSR as well as every result bit.
#[inline]
fn kernel<const N: usize>(x: f32, cosine: bool, mode: u32, original: impl FnOnce() -> [u32; N]) -> [u32; N] {
    let before = mxcsr();
    let answer =
        if before & !FLAGS == DEFAULT { super::trig_kernel::compute::<N>(x.to_bits(), cosine) } else { None };
    if mode == FAST_NOSTATS {
        if let Some(result) = answer {
            return result;
        }
        let after = mxcsr();
        if before != after {
            set_mxcsr(before);
        }
        return original();
    }
    if mode == FAST_FIRST {
        if let Some(result) = answer {
            let cache = &STATE.trig;
            cache.count(true);
            cache.mode.store(FAST_NOSTATS, Relaxed);
            return result;
        }
        let after = mxcsr();
        if before != after {
            set_mxcsr(before);
        }
        return original();
    }
    let timer = OWN1.sample();
    let cache = &STATE.trig;
    cache.count(answer.is_some());
    if mode == FAST_STATS
        && let Some(result) = answer
    {
        return result;
    }
    let answer = core::hint::black_box(answer);
    let after = mxcsr();
    if before != after {
        set_mxcsr(before);
    }
    let reference = if answer.is_some() { OWN1.reference(timer.is_some(), original) } else { original() };
    if let Some(result) = answer
        && (reference != result || mxcsr() != after)
    {
        cache.mismatches.fetch_add(1, Relaxed);
    }
    reference
}

/// Compute the original on a miss or to check a hit. Cache only the result actually returned.
#[inline]
fn evaluate_cached<const N: usize>(
    x: f32,
    mode: u32,
    cells: &[AtomicU64; N],
    original: impl FnOnce() -> [u32; N],
) -> [u32; N] {
    let timer = OWN2.sample();
    let tag = (x.to_bits() & !u32::from(u8::MAX)) | VALID;
    let words: [u64; N] = core::array::from_fn(|i| cells[i].load(Relaxed));
    let before = flags();
    let hit = words.iter().all(|&word| matches(word, tag, before));
    let cache = &STATE.trig;
    cache.count(hit);
    if hit {
        let cached = words.map(|word| word as u32);
        if mode == REUSE {
            return cached;
        }
        let answer = OWN2.reference(timer.is_some(), original);
        if answer != cached || flags() != before {
            cache.mismatches.fetch_add(1, Relaxed);
        }
        return answer;
    }
    let answer = OWN2.reference(timer.is_some(), original);
    let header = u64::from(tag | flags()) << 32;
    for (cell, bits) in cells.iter().zip(answer) {
        cell.store(header | u64::from(bits), Relaxed);
    }
    answer
}

/// One scalar target. Sine and cosine never substitute for one another.
pub fn scalar(x: f32, cosine: bool) -> f32 {
    let mode = STATE.trig.mode.load(Relaxed);
    let orig = || {
        let y = if cosine { c_api::cosine(x) } else { c_api::sine(x) };
        [y.to_bits()]
    };
    let [bits] = if mode > KERNEL {
        kernel(x, cosine, mode, orig)
    } else if mode == 0 {
        orig()
    } else {
        let cell = &slot(x.to_bits()).scalar[usize::from(cosine)];
        evaluate_cached(x, mode, core::array::from_ref(cell), orig)
    };
    f32::from_bits(bits)
}

/// Evaluate one sincos pair given a preloaded `mode`.
#[inline]
fn pair_with_mode(mode: u32, x: f32) -> [u32; 2] {
    let orig = || {
        let (mut sin, mut cos) = (0.0, 0.0);
        c_api::sine_cosine(x, &mut sin, &mut cos);
        [sin.to_bits(), cos.to_bits()]
    };
    if mode > KERNEL {
        kernel(x, false, mode, orig)
    } else if mode == 0 {
        orig()
    } else {
        evaluate_cached(x, mode, &slot(x.to_bits()).pair, orig)
    }
}

/// The paired target, packed low sine then high cosine for the SSE lane adapter.
pub fn pair(x: f32) -> u64 {
    let mode = STATE.trig.mode.load(Relaxed);
    let [s, c] = pair_with_mode(mode, x);
    u64::from(s) | (u64::from(c) << 32)
}

/// X4MP_OWN_TRIM part 8: both angles in the two lanes of one register (`trig_kernel::compute_two`); None leaves them to
/// the kernel one after the other, with the caller's MXCSR. Compared, the answer is the kernel's.
#[inline]
fn side_by_side(a: f32, b: f32) -> Option<[u32; 4]> {
    let before = mxcsr();
    if before & !FLAGS != DEFAULT {
        return None;
    }
    let answer = super::trig_kernel::compute_two(a.to_bits(), b.to_bits());
    if own_trim::on(TRIG) && answer.is_some() {
        return answer;
    }
    let after = mxcsr();
    if before != after {
        set_mxcsr(before);
    }
    let Some(answer) = answer else {
        own_trim::left(TRIG);
        return None;
    };
    let ([sa, ca], [sb, cb]) = (pair_with_mode(FAST_NOSTATS, a), pair_with_mode(FAST_NOSTATS, b));
    let kernel = [sa, ca, sb, cb];
    own_trim::compared(TRIG, answer == kernel && mxcsr() == after);
    Some(kernel)
}

/// Two paired targets in one call (`pmath_cached_two`), sharing the mode load and avoiding a second boundary crossing.
pub fn pair_two(a: f32, b: f32, out: *mut f32) {
    let mode = STATE.trig.mode.load(Relaxed);
    if mode == FAST_NOSTATS
        && (own_trim::on(TRIG) || own_trim::compares(TRIG))
        && let Some(four) = side_by_side(a, b)
    {
        x4::c::slice_mut(out, 4).copy_from_slice(&four.map(f32::from_bits));
        return;
    }
    let [sa, ca] = pair_with_mode(mode, a);
    let [sb, cb] = pair_with_mode(mode, b);
    let dst = x4::c::slice_mut(out, 4);
    dst[0] = f32::from_bits(sa);
    dst[1] = f32::from_bits(ca);
    dst[2] = f32::from_bits(sb);
    dst[3] = f32::from_bits(cb);
}

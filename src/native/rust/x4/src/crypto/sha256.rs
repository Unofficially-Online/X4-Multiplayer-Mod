//! Pure in-process FIPS 180-4 SHA-256 preserving the exact `Sha256Algorithm` / `Sha256Hash` handle ABI.
//! Eliminates Windows `bcrypt.dll` / Wine GnuTLS FFI overhead during tick-1 `world_hash` (522k+ objects),
//! arm-time pin verification, and per-tick digests while staying 100% bit-identical to BCrypt SHA-256.
use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use super::sha256_ni;

/// Initial SHA-256 chaining values (FIPS 180-4 5.3.3).
const IV: [u32; 8] =
    [0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19];

/// SHA-256 round constants (FIPS 180-4 4.2.2).
const K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Who compresses the blocks: 0 `Sha256Ctx::compress` one by one (the CPU's instructions where it has them), 1 the
/// run of blocks (`sha256_ni`) compared with the scalar function, whose result is used, 2 the run of blocks. The
/// result is the same in every mode.
static BLOCK_MODE: AtomicU32 = AtomicU32::new(0);
/// Blocks the CPU's instructions compressed (modes 1 and 2; a plain load and store: near enough for a counter).
static NI_BLOCKS: AtomicU64 = AtomicU64::new(0);
/// Mode 1: calls whose two results differed.
static NI_DIFFER: AtomicU64 = AtomicU64::new(0);

/// Choose the block function (`BLOCK_MODE`'s values); a CPU without the instructions stays at 0. The mode in force.
pub fn sha256_block_mode(mode: u32) -> u32 {
    let mode = if mode != 0 && sha256_ni::present() { mode.min(2) } else { 0 };
    BLOCK_MODE.store(mode, Ordering::Release);
    mode
}

/// Blocks compressed by the CPU's instructions and, in mode 1, the calls that differed from the plain function.
pub fn sha256_block_counts() -> (u64, u64) {
    (NI_BLOCKS.load(Ordering::Relaxed), NI_DIFFER.load(Ordering::Relaxed))
}

/// Every whole 64-byte block of `data` into the chaining value `h`.
#[inline]
fn compress_blocks(h: &mut [u32; 8], data: &[u8]) {
    let mode = BLOCK_MODE.load(Ordering::Relaxed);
    if mode == 0 {
        for block in data.chunks_exact(64) {
            Sha256Ctx::compress(h, block);
        }
        return;
    }
    let before = *h;
    // SAFETY: a mode other than 0 is only set after sha256_ni::present().
    unsafe { sha256_ni::compress(h, data, &K) };
    NI_BLOCKS.store(NI_BLOCKS.load(Ordering::Relaxed) + (data.len() / 64) as u64, Ordering::Relaxed);
    if mode == 1 {
        let mut plain = before;
        for block in data.chunks_exact(64) {
            Sha256Ctx::compress_scalar(&mut plain, block);
        }
        if plain != *h {
            NI_DIFFER.fetch_add(1, Ordering::Relaxed);
            *h = plain;
        }
    }
}

/// Fixed-capacity `.bss` pool size for concurrent `Sha256Hash` streams (zero heap allocation).
const POOL_CAP: usize = 64;

/// Cached runtime x86_64 SHA-NI probe state: `0` unprobed, `1` scalar only, `2` SHA-NI + SSSE3 available.
#[cfg(target_arch = "x86_64")]
static SHA_NI_STATE: AtomicU8 = AtomicU8::new(0);

/// Probe CPUID once for SSSE3 (leaf 1 ECX bit 9) and SHA-NI (leaf 7 subleaf 0 EBX bit 29).
#[cfg(target_arch = "x86_64")]
#[inline]
fn sha_ni_available() -> bool {
    let cached = SHA_NI_STATE.load(Ordering::Relaxed);
    if cached != 0 {
        return cached == 2;
    }
    let leaf0 = core::arch::x86_64::__cpuid(0);
    let supported = if leaf0.eax >= 7 {
        let leaf1 = core::arch::x86_64::__cpuid(1);
        let leaf7 = core::arch::x86_64::__cpuid_count(7, 0);
        (leaf1.ecx & (1 << 9)) != 0 && (leaf7.ebx & (1 << 29)) != 0
    } else {
        false
    };
    SHA_NI_STATE.store(if supported { 2 } else { 1 }, Ordering::Relaxed);
    supported
}

/// Compress one 64-byte block into `h` using x86_64 SHA-NI + SSSE3 instructions (bit-identical to scalar).
///
/// # Safety
/// Caller must verify SSSE3 and SHA-NI support via `sha_ni_available()` and pass `block.len() >= 64`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sha,ssse3")]
unsafe fn compress_shani(h: &mut [u32; 8], block: &[u8]) {
    use core::arch::x86_64::*;

    macro_rules! step_init {
        ($state0:ident, $state1:ident, $m:expr, $k0:expr, $k1:expr, $k2:expr, $k3:expr) => {{
            let mut msg_k = _mm_add_epi32($m, _mm_set_epi32($k3 as i32, $k2 as i32, $k1 as i32, $k0 as i32));
            $state1 = _mm_sha256rnds2_epu32($state1, $state0, msg_k);
            msg_k = _mm_shuffle_epi32(msg_k, 0x0e);
            $state0 = _mm_sha256rnds2_epu32($state0, $state1, msg_k);
        }};
    }
    macro_rules! step {
        ($state0:ident, $state1:ident, $m0:ident, $m1:ident, $m2:ident, $m3:ident, $k0:expr, $k1:expr, $k2:expr, $k3:expr) => {{
            let tmp = _mm_sha256msg1_epu32($m0, $m1);
            $m0 = _mm_sha256msg2_epu32(_mm_add_epi32(tmp, _mm_alignr_epi8($m3, $m2, 4)), $m3);
            step_init!($state0, $state1, $m0, $k0, $k1, $k2, $k3);
        }};
    }

    let bswap = _mm_setr_epi8(3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12);
    let ptr = block.as_ptr();
    // SAFETY: Caller guarantees `block.len() >= 64`, so all four unaligned 16-byte loads are in bounds.
    let (mut m0, mut m1, mut m2, mut m3) = unsafe {
        (
            _mm_shuffle_epi8(_mm_loadu_si128(ptr.cast::<__m128i>()), bswap),
            _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(16).cast::<__m128i>()), bswap),
            _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(32).cast::<__m128i>()), bswap),
            _mm_shuffle_epi8(_mm_loadu_si128(ptr.add(48).cast::<__m128i>()), bswap),
        )
    };
    let mut state0 = _mm_set_epi32(h[0] as i32, h[1] as i32, h[4] as i32, h[5] as i32);
    let mut state1 = _mm_set_epi32(h[2] as i32, h[3] as i32, h[6] as i32, h[7] as i32);
    let save0 = state0;
    let save1 = state1;

    step_init!(state0, state1, m0, 0x428a_2f98u32, 0x7137_4491u32, 0xb5c0_fbcfu32, 0xe9b5_dba5u32);
    step_init!(state0, state1, m1, 0x3956_c25bu32, 0x59f1_11f1u32, 0x923f_82a4u32, 0xab1c_5ed5u32);
    step_init!(state0, state1, m2, 0xd807_aa98u32, 0x1283_5b01u32, 0x2431_85beu32, 0x550c_7dc3u32);
    step_init!(state0, state1, m3, 0x72be_5d74u32, 0x80de_b1feu32, 0x9bdc_06a7u32, 0xc19b_f174u32);
    step!(state0, state1, m0, m1, m2, m3, 0xe49b_69c1u32, 0xefbe_4786u32, 0x0fc1_9dc6u32, 0x240c_a1ccu32);
    step!(state0, state1, m1, m2, m3, m0, 0x2de9_2c6fu32, 0x4a74_84aau32, 0x5cb0_a9dcu32, 0x76f9_88dau32);
    step!(state0, state1, m2, m3, m0, m1, 0x983e_5152u32, 0xa831_c66du32, 0xb003_27c8u32, 0xbf59_7fc7u32);
    step!(state0, state1, m3, m0, m1, m2, 0xc6e0_0bf3u32, 0xd5a7_9147u32, 0x06ca_6351u32, 0x1429_2967u32);
    step!(state0, state1, m0, m1, m2, m3, 0x27b7_0a85u32, 0x2e1b_2138u32, 0x4d2c_6dfcu32, 0x5338_0d13u32);
    step!(state0, state1, m1, m2, m3, m0, 0x650a_7354u32, 0x766a_0abbu32, 0x81c2_c92eu32, 0x9272_2c85u32);
    step!(state0, state1, m2, m3, m0, m1, 0xa2bf_e8a1u32, 0xa81a_664bu32, 0xc24b_8b70u32, 0xc76c_51a3u32);
    step!(state0, state1, m3, m0, m1, m2, 0xd192_e819u32, 0xd699_0624u32, 0xf40e_3585u32, 0x106a_a070u32);
    step!(state0, state1, m0, m1, m2, m3, 0x19a4_c116u32, 0x1e37_6c08u32, 0x2748_774cu32, 0x34b0_bcb5u32);
    step!(state0, state1, m1, m2, m3, m0, 0x391c_0cb3u32, 0x4ed8_aa4au32, 0x5b9c_ca4fu32, 0x682e_6ff3u32);
    step!(state0, state1, m2, m3, m0, m1, 0x748f_82eeu32, 0x78a5_636fu32, 0x84c8_7814u32, 0x8cc7_0208u32);
    step!(state0, state1, m3, m0, m1, m2, 0x90be_fffau32, 0xa450_6cebu32, 0xbef9_a3f7u32, 0xc671_78f2u32);

    state0 = _mm_add_epi32(state0, save0);
    state1 = _mm_add_epi32(state1, save1);
    let mut first = [0u32; 4];
    let mut second = [0u32; 4];
    // SAFETY: Stack arrays of 4 `u32` (16 bytes) each.
    unsafe {
        _mm_storeu_si128(first.as_mut_ptr().cast::<__m128i>(), state0);
        _mm_storeu_si128(second.as_mut_ptr().cast::<__m128i>(), state1);
    }
    h[0] = first[3];
    h[1] = first[2];
    h[2] = second[3];
    h[3] = second[2];
    h[4] = first[1];
    h[5] = first[0];
    h[6] = second[1];
    h[7] = second[0];
}

/// Streaming FIPS 180-4 SHA-256 context.
#[repr(C, align(64))]
struct Sha256Ctx {
    /// Current 256-bit chaining value.
    h: [u32; 8],
    /// Total input bytes absorbed into the current stream.
    total_bytes: u64,
    /// Pending partial 64-byte block.
    buf: [u8; 64],
    /// Valid prefix length in `buf` (`0..64`).
    buf_len: usize,
}

impl Sha256Ctx {
    /// Const-initialize an idle SHA-256 context.
    const fn new() -> Self {
        Self { h: IV, total_bytes: 0, buf: [0; 64], buf_len: 0 }
    }

    /// Reset context to initial IV for a fresh or reused stream.
    #[inline]
    fn reset(&mut self) {
        self.h = IV;
        self.total_bytes = 0;
        self.buf_len = 0;
    }

    /// Compress one 64-byte block into `h` (using x86_64 SHA-NI when available, scalar fallback otherwise).
    #[inline]
    fn compress(h: &mut [u32; 8], block: &[u8]) {
        #[cfg(target_arch = "x86_64")]
        if sha_ni_available() && block.len() >= 64 {
            // SAFETY: `sha_ni_available()` verified SSSE3 + SHA-NI and `block.len() >= 64`.
            unsafe { compress_shani(h, block) };
            return;
        }
        Self::compress_scalar(h, block);
    }

    /// Scalar FIPS 180-4 compression of one 64-byte block into `h`.
    #[inline]
    fn compress_scalar(h: &mut [u32; 8], block: &[u8]) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks_exact(4).take(16).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let sum1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choose = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(sum1).wrapping_add(choose).wrapping_add(K[i]).wrapping_add(w[i]);
            let sum0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = sum0.wrapping_add(majority);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    /// Absorb `data` into the streaming hash.
    #[inline]
    fn update(&mut self, mut data: &[u8]) {
        if data.is_empty() {
            return;
        }
        self.total_bytes = self.total_bytes.wrapping_add(data.len() as u64);
        if self.buf_len != 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                compress_blocks(&mut self.h, &self.buf);
                self.buf_len = 0;
            }
        }
        let whole = data.len() & !63;
        if whole != 0 {
            compress_blocks(&mut self.h, &data[..whole]);
            data = &data[whole..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    /// Finalize the 32-byte digest into `out` and reset state for reusable BCrypt semantics.
    #[inline]
    fn finish(&mut self, out: &mut [u8; 32]) {
        let total_bits = self.total_bytes.wrapping_mul(8);
        let mut idx = self.buf_len;
        self.buf[idx] = 0x80;
        idx += 1;
        if idx > 56 {
            self.buf[idx..64].fill(0);
            compress_blocks(&mut self.h, &self.buf);
            idx = 0;
        }
        self.buf[idx..56].fill(0);
        self.buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        compress_blocks(&mut self.h, &self.buf);
        for (slot, word) in out.chunks_exact_mut(4).zip(self.h) {
            slot.copy_from_slice(&word.to_be_bytes());
        }
        self.reset();
    }

    /// One-shot hash into `out` when the stream is fresh (common fast path for short `world_hash` rows).
    #[inline]
    fn digest(&mut self, data: &[u8], out: &mut [u8; 32]) {
        if self.total_bytes == 0 && self.buf_len == 0 && data.len() <= 55 {
            let mut block = [0u8; 64];
            block[..data.len()].copy_from_slice(data);
            block[data.len()] = 0x80;
            block[56..64].copy_from_slice(&((data.len() as u64) * 8).to_be_bytes());
            let mut h = IV;
            Self::compress(&mut h, &block);
            for (slot, word) in out.chunks_exact_mut(4).zip(h) {
                slot.copy_from_slice(&word.to_be_bytes());
            }
            return;
        }
        self.update(data);
        self.finish(out);
    }
}

/// Sync wrapper for the lock-free `.bss` `Sha256Ctx` pool (exclusive access per slot via `POOL_MASK` CAS).
struct Pool([UnsafeCell<Sha256Ctx>; POOL_CAP]);

// SAFETY: Each pool slot is exclusively owned by the handle that claimed its bit in `POOL_MASK`.
unsafe impl Sync for Pool {}

/// Sentinel byte backing `Sha256Algorithm`'s opaque non-null handle pointer.
static ALGO_SENTINEL: u8 = 0x5a;
/// Bitmask of currently claimed `POOL` slots (`1` = claimed, `0` = free).
static POOL_MASK: AtomicU64 = AtomicU64::new(0);
/// Static `.bss` storage for up to 64 concurrent SHA-256 stream contexts.
static POOL: Pool = Pool([const { UnsafeCell::new(Sha256Ctx::new()) }; POOL_CAP]);

/// Allocate one exclusive `Sha256Ctx` slot from `POOL` and reset it.
fn alloc_ctx() -> Option<NonNull<c_void>> {
    loop {
        let mask = POOL_MASK.load(Ordering::Acquire);
        let free = !mask;
        if free == 0 {
            return None;
        }
        let slot = free.trailing_zeros() as usize;
        let bit = 1u64 << slot;
        if POOL_MASK.compare_exchange_weak(mask, mask | bit, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            let ptr = POOL.0[slot].get();
            // SAFETY: We just claimed exclusive ownership of `slot` via atomic bit flip.
            unsafe { (*ptr).reset() };
            return NonNull::new(ptr.cast::<c_void>());
        }
    }
}

/// Resolve a live `Sha256Hash` pointer back to its `POOL` slot index, if valid.
#[inline]
fn slot_index(ptr: *mut c_void) -> Option<usize> {
    let base = POOL.0[0].get() as usize;
    let addr = ptr as usize;
    let stride = core::mem::size_of::<UnsafeCell<Sha256Ctx>>();
    if addr < base {
        return None;
    }
    let off = addr - base;
    if !off.is_multiple_of(stride) {
        return None;
    }
    let idx = off / stride;
    (idx < POOL_CAP).then_some(idx)
}

/// The SHA-256 algorithm provider (preserves C's `BCRYPT_ALG_HANDLE` layout).
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sha256Algorithm(NonNull<c_void>);

/// A reusable SHA-256 hash object (preserves C's `BCRYPT_HASH_HANDLE` layout).
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sha256Hash(NonNull<c_void>);

// SAFETY: both are transparent non-null pointers, so their Option is C's handle with None as NULL.
unsafe impl crate::c::SameLayout<*mut c_void> for Option<Sha256Algorithm> {}
// SAFETY: as above.
unsafe impl crate::c::SameLayout<*mut c_void> for Option<Sha256Hash> {}
// SAFETY: an array of those is C's array of handles (world_hash's `BCRYPT_HASH_HANDLE world_sha_roots[4]`).
unsafe impl<const N: usize> crate::c::SameLayout<[*mut c_void; N]> for [Option<Sha256Hash>; N] {}

impl Sha256Algorithm {
    /// Open the in-process SHA-256 provider (always succeeds, zero OS/BCrypt calls).
    pub fn open() -> Option<Sha256Algorithm> {
        NonNull::new((&raw const ALGO_SENTINEL as *mut u8).cast::<c_void>()).map(Sha256Algorithm)
    }

    /// Create a reusable in-process SHA-256 stream object from the static pool.
    pub fn create_hash(self) -> Option<Sha256Hash> {
        alloc_ctx().map(Sha256Hash)
    }

    /// Create a one-stream in-process SHA-256 stream object from the static pool.
    pub fn create_hash_once(self) -> Option<Sha256Hash> {
        alloc_ctx().map(Sha256Hash)
    }

    /// Close the algorithm provider (no-op for in-process provider).
    pub fn close(self) -> bool {
        true
    }
}

impl Sha256Hash {
    /// Feed `data` into the SHA-256 stream (zero syscalls, supports arbitrary slices).
    pub fn update(self, data: &[u8]) -> bool {
        let Some(idx) = slot_index(self.0.as_ptr()) else {
            return false;
        };
        if (POOL_MASK.load(Ordering::Acquire) & (1u64 << idx)) == 0 {
            return false;
        }
        // SAFETY: Valid claimed pool slot; caller holds exclusive stream access as with BCrypt handles.
        unsafe { (*self.0.as_ptr().cast::<Sha256Ctx>()).update(data) };
        true
    }

    /// Finalize the 32-byte digest into `out` and reset the context for reuse.
    pub fn finish(self, out: &mut [u8; 32]) -> bool {
        let Some(idx) = slot_index(self.0.as_ptr()) else {
            return false;
        };
        if (POOL_MASK.load(Ordering::Acquire) & (1u64 << idx)) == 0 {
            return false;
        }
        // SAFETY: Valid claimed pool slot; resets to IV for BCrypt reusable semantics.
        unsafe { (*self.0.as_ptr().cast::<Sha256Ctx>()).finish(out) };
        true
    }

    /// Hash `data` and finalize into `out` in a single handle check (equivalent to `update(data) && finish(out)`).
    #[inline]
    pub fn digest(self, data: &[u8], out: &mut [u8; 32]) -> bool {
        let Some(idx) = slot_index(self.0.as_ptr()) else {
            return false;
        };
        if (POOL_MASK.load(Ordering::Acquire) & (1u64 << idx)) == 0 {
            return false;
        }
        // SAFETY: Valid claimed pool slot; leaves context reset for BCrypt reusable semantics.
        unsafe { (*self.0.as_ptr().cast::<Sha256Ctx>()).digest(data, out) };
        true
    }

    /// Release this hash object back into the static pool.
    pub fn destroy(self) -> bool {
        let Some(idx) = slot_index(self.0.as_ptr()) else {
            return false;
        };
        let bit = 1u64 << idx;
        (POOL_MASK.fetch_and(!bit, Ordering::AcqRel) & bit) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8; 32]) -> [u8; 64] {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let mut out = [0u8; 64];
        for (i, &b) in bytes.iter().enumerate() {
            out[2 * i] = DIGITS[(b >> 4) as usize];
            out[2 * i + 1] = DIGITS[(b & 0x0f) as usize];
        }
        out
    }

    #[test]
    fn fips_180_4_vectors_and_reusable_streams() {
        let alg = Sha256Algorithm::open().expect("open");
        let h = alg.create_hash().expect("create_hash");
        let mut digest = [0u8; 32];

        // Empty string ""
        assert!(h.finish(&mut digest));
        assert_eq!(&hex(&digest), b"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");

        // Reused stream: "abc"
        assert!(h.update(b"a"));
        assert!(h.update(b"bc"));
        assert!(h.finish(&mut digest));
        assert_eq!(&hex(&digest), b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

        // Multi-block 448-bit boundary (56 bytes)
        let msg56 = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert!(h.update(&msg56[..17]));
        assert!(h.update(&msg56[17..]));
        assert!(h.finish(&mut digest));
        assert_eq!(&hex(&digest), b"248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");

        assert!(h.destroy());
        assert!(!h.destroy());
        assert!(alg.close());
    }

    /// Verify hardware SHA-NI compression and one-shot `digest` match scalar SHA-256 across block boundaries.
    #[test]
    fn shani_and_digest_match_scalar() {
        let alg = Sha256Algorithm::open().expect("open");
        let h = alg.create_hash().expect("create_hash");
        let mut data = [0u8; 257];
        for (i, b) in data.iter_mut().enumerate() {
            *b = ((i * 37) ^ (i >> 2) ^ 0xa5) as u8;
        }
        for &len in &[0usize, 1, 16, 20, 55, 56, 63, 64, 65, 119, 128, 257] {
            let slice = &data[..len];
            let mut got_digest = [0u8; 32];
            assert!(h.digest(slice, &mut got_digest));
            let mut got_stream = [0u8; 32];
            assert!(h.update(slice));
            assert!(h.finish(&mut got_stream));
            assert_eq!(got_digest, got_stream, "digest mismatch at len={len}");
            // Reference scalar computation
            let mut scalar = Sha256Ctx::new();
            let mut rest = slice;
            scalar.total_bytes = len as u64;
            while rest.len() >= 64 {
                Sha256Ctx::compress_scalar(&mut scalar.h, &rest[..64]);
                rest = &rest[64..];
            }
            scalar.buf[..rest.len()].copy_from_slice(rest);
            scalar.buf_len = rest.len();
            let mut idx = scalar.buf_len;
            scalar.buf[idx] = 0x80;
            idx += 1;
            if idx > 56 {
                scalar.buf[idx..64].fill(0);
                Sha256Ctx::compress_scalar(&mut scalar.h, &scalar.buf);
                idx = 0;
            }
            scalar.buf[idx..56].fill(0);
            scalar.buf[56..64].copy_from_slice(&((len as u64) * 8).to_be_bytes());
            Sha256Ctx::compress_scalar(&mut scalar.h, &scalar.buf);
            let mut expected = [0u8; 32];
            for (slot, word) in expected.chunks_exact_mut(4).zip(scalar.h) {
                slot.copy_from_slice(&word.to_be_bytes());
            }
            assert_eq!(got_digest, expected, "scalar mismatch at len={len}");
        }
        assert!(h.destroy());
        assert!(alg.close());
    }

    /// The CPU's instructions and the plain function agree on every length around the block edges, whole and split.
    #[test]
    fn cpu_blocks_equal_the_plain_ones() {
        if !sha256_ni::present() {
            return;
        }
        let mut data = [0u8; 700];
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        for b in &mut data {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = x as u8;
        }
        for len in 0..data.len() {
            let mut plain = IV;
            let mut fast = IV;
            let whole = &data[..len & !63];
            for block in whole.chunks_exact(64) {
                Sha256Ctx::compress_scalar(&mut plain, block);
            }
            // SAFETY: present() above.
            unsafe { sha256_ni::compress(&mut fast, whole, &K) };
            assert_eq!(plain, fast, "{len}");
        }
        let alg = Sha256Algorithm::open().expect("open");
        let h = alg.create_hash().expect("create_hash");
        let digest_of = |mode: u32, split: usize| {
            BLOCK_MODE.store(mode, Ordering::Release);
            let mut digest = [0u8; 32];
            assert!(h.update(&data[..split]) && h.update(&data[split..]) && h.finish(&mut digest));
            BLOCK_MODE.store(0, Ordering::Release);
            digest
        };
        for split in [0, 1, 63, 64, 65, 200, 699, 700] {
            let plain = digest_of(0, split);
            assert_eq!(plain, digest_of(2, split), "{split}");
            assert_eq!(plain, digest_of(1, split), "{split}");
        }
        assert_eq!(sha256_block_counts().1, 0);
        assert!(h.destroy());
        assert!(alg.close());
    }
}

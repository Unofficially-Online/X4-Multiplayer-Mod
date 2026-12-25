//! The CPU's own SHA-256 instructions for `sha256.rs`'s block function: the same FIPS 180-4 result as the plain
//! one, bit for bit, in a fraction of the time. Used only after `present()` said the CPU has them.
use core::arch::x86_64::*;

/// Whether this CPU has the SHA instructions and the two shuffles the block function needs (CPUID leaf 7 EBX bit
/// 29; leaf 1 ECX bits 9 and 19: SSSE3 and SSE4.1).
pub(super) fn present() -> bool {
    #[allow(unused_unsafe)]
    // SAFETY: CPUID exists on every x86-64 CPU; leaf 7 is asked only when leaf 0 lists it.
    let (highest, one) = unsafe { (__cpuid(0).eax, __cpuid(1)) };
    if highest < 7 {
        return false;
    }
    #[allow(unused_unsafe)]
    // SAFETY: as above.
    let seven = unsafe { __cpuid_count(7, 0) };
    seven.ebx & (1 << 29) != 0 && one.ecx & (1 << 9) != 0 && one.ecx & (1 << 19) != 0
}

/// Every whole 64-byte block of `data` compressed into `h` with the round constants `k`.
///
/// # Safety
/// The CPU has the SHA, SSSE3 and SSE4.1 instructions (`present`).
#[target_feature(enable = "sha,sse2,ssse3,sse4.1")]
pub(super) unsafe fn compress(h: &mut [u32; 8], data: &[u8], k: &[u32; 64]) {
    // SAFETY: every load and store is unaligned and inside `h`, `k` or a 64-byte chunk of `data`; the
    // instructions are there (this function's contract).
    unsafe {
        let big_endian = _mm_set_epi64x(0x0c0d_0e0f_0809_0a0b, 0x0405_0607_0001_0203);
        let low = _mm_loadu_si128(h.as_ptr().cast());
        let high = _mm_loadu_si128(h.as_ptr().add(4).cast());
        let cdab = _mm_shuffle_epi32(low, 0xb1);
        let efgh = _mm_shuffle_epi32(high, 0x1b);
        let mut abef = _mm_alignr_epi8(cdab, efgh, 8);
        let mut cdgh = _mm_blend_epi16(efgh, cdab, 0xf0);
        for block in data.chunks_exact(64) {
            let (abef_before, cdgh_before) = (abef, cdgh);
            let mut w = [_mm_setzero_si128(); 4];
            for (i, words) in w.iter_mut().enumerate() {
                *words = _mm_shuffle_epi8(_mm_loadu_si128(block.as_ptr().add(16 * i).cast()), big_endian);
            }
            for round in 0..16 {
                if round >= 4 {
                    // w[0..4] are the last sixteen words, oldest first: the next four take the oldest's place.
                    let mixed =
                        _mm_add_epi32(_mm_sha256msg1_epu32(w[0], w[1]), _mm_alignr_epi8(w[3], w[2], 4));
                    w = [w[1], w[2], w[3], _mm_sha256msg2_epu32(mixed, w[3])];
                }
                let words = if round < 4 { w[round] } else { w[3] };
                let keyed = _mm_add_epi32(words, _mm_loadu_si128(k.as_ptr().add(4 * round).cast()));
                cdgh = _mm_sha256rnds2_epu32(cdgh, abef, keyed);
                abef = _mm_sha256rnds2_epu32(abef, cdgh, _mm_shuffle_epi32(keyed, 0x0e));
            }
            abef = _mm_add_epi32(abef, abef_before);
            cdgh = _mm_add_epi32(cdgh, cdgh_before);
        }
        let feba = _mm_shuffle_epi32(abef, 0x1b);
        let dchg = _mm_shuffle_epi32(cdgh, 0xb1);
        _mm_storeu_si128(h.as_mut_ptr().cast(), _mm_blend_epi16(feba, dchg, 0xf0));
        _mm_storeu_si128(h.as_mut_ptr().add(4).cast(), _mm_alignr_epi8(dchg, feba, 8));
    }
}

/* Portable math, kept C part: the replacements X4 jumps to (they keep X4's SSE lane ABI), the aim-angle
 * watch with its rows, and the site table, whose targets are those C functions and the library's. The thread
 * freezer follows in c_freezer.h. Included by portable_math.h (C) or by rust.h; the Rust module reads the
 * table by imports. */

/* ---- The replacements: X4's sin/cos helpers keep their lane ABI ---- */

/* 0x1750210 [sin x, cos x, 0, 0]; the native helper leaves lanes 2-3 undefined. */
static __m128 pmath_sincosf_one(float x) {
    float s, c;
    x4pm_sincosf(x, &s, &c);
    return _mm_setr_ps(s, c, 0.0f, 0.0f);
}
/* 0x1750253 [sin a, cos a, sin b, cos b] */
static __m128 pmath_sincosf_two(float a, float b) {
    float sa, ca, sb, cb;
    x4pm_sincosf(a, &sa, &ca);
    x4pm_sincosf(b, &sb, &cb);
    return _mm_setr_ps(sa, ca, sb, cb);
}
/* 0x1b42f20 [sin x, cos x] */
static __m128d pmath_sincos_one(double x) {
    double s, c;
    x4pm_sincos(x, &s, &c);
    return _mm_setr_pd(s, c);
}

/* ---- The aim-angle watch (diagnostic) ---- */

static pmath_acos_row pmath_acos_rows[PMATH_ACOS_ROWS];
static volatile LONG pmath_acos_n;
static volatile LONG64 pmath_acos_dropped;
static __attribute__((noinline)) float pmath_acosf_watch(float x) {
    const float r = x4pm_acosf(x);
    if ((uintptr_t)__builtin_return_address(0) == (uintptr_t)X4P(PMATH_ACOS_RET)) {
        const LONG k = InterlockedIncrement(&pmath_acos_n) - 1;
        if (k < (LONG)PMATH_ACOS_ROWS) {
            pmath_acos_rows[k].tick = stats.issued;
            memcpy(&pmath_acos_rows[k].x, &x, 4);
            memcpy(&pmath_acos_rows[k].r, &r, 4);
        } else {
            InterlockedIncrement64(&pmath_acos_dropped);
        }
    }
    return r;
}

/* ---- Sites: X4's entries, pinned, and their replacements ---- */

static const pmath_site pmath_sites[] = {
        {"sincosf_one", 0x1750210u, 0x43u, PMATH_P1,
         "755042c5b869f5435b67606a5382c172cb2d0c3502766c6f8b14be3215b1580e", (void *)pmath_sincosf_one},
        {"sincosf_two", 0x1750253u, 0xdu, PMATH_P2,
         "f86f5fecbc91380930213754abf57383eb68bd497bc382a26fd22783994d2897", (void *)pmath_sincosf_two},
        {"log2f", 0x1a10928u, 0x8u, PMATH_F1,
         "8222d40caa8f1c2d6680765176fe6487fe38dd383929356a59cc63bd0c3aaf6a", (void *)x4pm_log2f},
        {"exp2f", 0x1a11848u, 0xeeu, PMATH_F1,
         "cbce71d42d5158da1f843c0ef27242b4e8f94867d627efa021cfeb8a0b9f2255", (void *)x4pm_exp2f},
        {"acosf", 0x1a19250u, 0x22cu, PMATH_F1,
         "69ed9abac17653ec3b63050e5f968c54a39be0da57ad07b292010ccfa38444d5", (void *)pmath_acosf_watch},
        {"sinf", 0x1a19480u, 0x6f6u, PMATH_F1,
         "8f322391ace606c3ef0aad82c9e857f684356d0629fb45018c4c38d7de073581", (void *)x4pm_sinf},
        {"cosf", 0x1a19b80u, 0x4ffu, PMATH_F1,
         "0528c1f622973552df394bd4eb09f0a4f86c332de49b88b34bdec5f2c9235560", (void *)x4pm_cosf},
        {"atan2f", 0x1a1a398u, 0x3f7u, PMATH_F2,
         "989455d5894a8434f90113b2f999fe2e687270d09fb39aab575412b5753af766", (void *)x4pm_atan2f},
        {"powf", 0x1a1a790u, 0xec6u, PMATH_F2,
         "21dea6d7e3e3554d2dad15a87e22606e708ce69b098b8ee40b338082dc7919e8", (void *)x4pm_powf},
        {"pow", 0x1a1e840u, 0x1691u, PMATH_D2,
         "1f2cfcdafa7cc796ec54d8635d63b950db7f897058599c2f1cd289512d49a91f", (void *)x4pm_pow},
        {"atanf", 0x1a23e64u, 0x1ecu, PMATH_F1,
         "9d67369a08b5086464a75000eacf285283e876011cec1f92fd8ac421d085a071", (void *)x4pm_atanf},
        {"tanf", 0x1a240d0u, 0x673u, PMATH_F1,
         "63eb0d62a9a1e4171c16289d2e27ac206638dfd907b76246846090b931b41681", (void *)x4pm_tanf},
        {"log2", 0x1a24744u, 0x327u, PMATH_D1,
         "8ca8889afd6ad6ae95260e12ba38c2f9e453b0eaa3ae058519265935aecc9efd", (void *)x4pm_log2},
        {"exp2", 0x1a250ccu, 0xf2u, PMATH_D1,
         "2a537e2f2b22f1bbe0bb3d37e75960cbe9448cdbe0b65b40ab716ae7f02f1634", (void *)x4pm_exp2},
        {"acos", 0x1a251c0u, 0x29eu, PMATH_D1,
         "428d1f92ce7ae1ad1f285f22cbb3334632ab5cfb6f89f8453b34831bcba2c7ef", (void *)x4pm_acos},
        {"asin", 0x1a25460u, 0x284u, PMATH_D1,
         "d1cc6ba74006e54a2afe8dde90c31ab306decf0e1c282bdd4674e90c8196d497", (void *)x4pm_asin},
        {"atan", 0x1a256e4u, 0x215u, PMATH_D1,
         "8f492285337fbf9a78c5ace9d9a31baed3ec4ef1975dd6df28716c752236d67d", (void *)x4pm_atan},
        {"atan2", 0x1a258fcu, 0x701u, PMATH_D2,
         "b4b1c09274d1980d78f3844a369ed753a0d7a90095c78237ee90adc53ba0bfe7", (void *)x4pm_atan2},
        {"cos", 0x1a260d0u, 0x57au, PMATH_D1,
         "5c01bf9532552ac5de9d8c7227fcc15a4f7e553c80377fe777def8a67bf8bd48", (void *)x4pm_cos},
        {"exp", 0x1a26650u, 0x3f5u, PMATH_D1,
         "b72e5c9194267b9b81ded7471b9d7e150e0399e32cf957af6d62b021c526f63a", (void *)x4pm_exp},
        {"log", 0x1a26a50u, 0x52bu, PMATH_D1,
         "1fcc52d9efa650f612f4541a2a35522f06ba45e067d7390baf7d7a3fd43893f0", (void *)x4pm_log},
        {"sin", 0x1a26f80u, 0x56au, PMATH_D1,
         "ee6eb01fb2e8bbca19dd4ae3b5c59f738ea03a00992a86cd5c54485a7c73cfba", (void *)x4pm_sin},
        {"tan", 0x1a274f0u, 0x5b3u, PMATH_D1,
         "806672e3687d7d928db45d1a9c5d9423c801c0a91011252809039d1168aef5e1", (void *)x4pm_tan},
        {"log10", 0x1a38060u, 0x5abu, PMATH_D1,
         "42971550b3e056e16c958311ada63b0ddf12760a5b0646223091ab92b269ddfb", (void *)x4pm_log10},
        {"sincos_one", 0x1b42f20u, 0x49u, PMATH_PD,
         "857a4d99ad6d8cebd304ed9a3b40facbe2c3532a3bc69af6e3d734816f4e6e19", (void *)pmath_sincos_one},
        {"asinf", 0x1b43ce0u, 0x1eau, PMATH_F1,
         "e99225b86062b23afb5af7d7599fd5834855157d873267cd433397f66f0f86f6", (void *)x4pm_asinf},
        {"expf", 0x1b43ed0u, 0x2a7u, PMATH_F1,
         "c91f280f5f70c73aae1ac25626ea7ea5d69752960b0ebda0130e25574433599a", (void *)x4pm_expf},
        {"log10f", 0x1b44460u, 0x4d5u, PMATH_F1,
         "a47351dd8dc4f1435565daa5f72d833b53b550c12ee3b1110e3fc9ccb82dc539", (void *)x4pm_log10f},
        {"logf", 0x1b44940u, 0x3f6u, PMATH_F1,
         "282d0f9e91ce53809cbccd42c59b5db221b8f041ae0257b0a0a6747b8d43f95e", (void *)x4pm_logf},
};
_Static_assert(sizeof(pmath_sites) / sizeof(*pmath_sites) == PMATH_COUNT, "PMATH_COUNT");
#ifdef X4MP_RUST_PORTABLE_MATH
#include "determinism/float/portable_math/c_freezer.h"

/* Rust returns the two binary32 words in a register. Keep the original SSE return ABI at both sites. */
float x4pmath_cached_sin(float x);
float x4pmath_cached_cos(float x);
uint64_t x4pmath_cached_pair(float x);
void x4pmath_cached_two(float a, float b, float *out);
static __m128 pmath_cached_one(float x) {
    return _mm_castsi128_ps(_mm_cvtsi64_si128((long long)x4pmath_cached_pair(x)));
}
static __m128 pmath_cached_two(float a, float b) {
    float out[4];
    x4pmath_cached_two(a, b, out);
    return _mm_loadu_ps(out);
}
#endif

/* Resolve by the original function, independent of table order. The checker uses this same selection. */
#if defined(X4MP_RUST_PORTABLE_MATH) || defined(X4_GATE_UNIT)
static inline uintptr_t pmath_trig_target(unsigned i, int cached) {
    uintptr_t target = (uintptr_t)pmath_sites[i].target;
#ifdef X4MP_RUST_PORTABLE_MATH
    if (cached) {
        if (target == (uintptr_t)x4pm_sinf) {
            return (uintptr_t)x4pmath_cached_sin;
        }
        if (target == (uintptr_t)x4pm_cosf) {
            return (uintptr_t)x4pmath_cached_cos;
        }
        if (target == (uintptr_t)pmath_sincosf_one) {
            return (uintptr_t)pmath_cached_one;
        }
        if (target == (uintptr_t)pmath_sincosf_two) {
            return (uintptr_t)pmath_cached_two;
        }
    }
#else
    (void)cached;
#endif
    return target;
}
#endif

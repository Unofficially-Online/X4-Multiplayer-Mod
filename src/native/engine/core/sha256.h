/* SHA-256: a portable SHA-256 (FIPS 180-4) for code that cannot use BCrypt.
 * Users: the Linux gate (its pins and gate.sha256), the NAT module's HMAC and the hybrid census.
 * Always on: a helper; on Linux x86-64 it uses the CPU's SHA instructions when present.
 * Limits: the same results as BCrypt SHA-256 (vectors in linux/test_gate_linux.c); original code.
 * History: docs/native/history/sha256.md */

#ifndef X4MP_RUST_SHA256 /* the C module; Rust: src/native/rust/engine */
/* Entry points (any thread).
 *   lockstep_sha256(data, n, out)                                 one digest
 *   lockstep_sha256_init / _update / _final                       a digest in pieces (NAT's HMAC, the census)
 * Test hooks: LOCKSTEP_SHA256_DISABLE_HARDWARE, LOCKSTEP_SHA256_TEST_CPUID (the Linux tests). */

#ifndef LOCKSTEP_SHA256_H
#define LOCKSTEP_SHA256_H
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#if !defined(LOCKSTEP_SHA256_DISABLE_HARDWARE) && defined(__linux__) && defined(__x86_64__) && \
        (defined(__GNUC__) || defined(__clang__))
#include <cpuid.h>
#include <immintrin.h>
#define LOCKSTEP_SHA256_X86 1
#else
#define LOCKSTEP_SHA256_X86 0
#endif

/* ---- Context and constants (FIPS 180-4) ---- */

#include "core/sha256/types.h"
static const uint32_t lockstep_sha256_k[64] = {
        0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u, 0x3956c25bu, 0x59f111f1u, 0x923f82a4u,
        0xab1c5ed5u, 0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u, 0x72be5d74u, 0x80deb1feu,
        0x9bdc06a7u, 0xc19bf174u, 0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu, 0x2de92c6fu,
        0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau, 0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u,
        0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u, 0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu,
        0x53380d13u, 0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u, 0xa2bfe8a1u, 0xa81a664bu,
        0xc24b8b70u, 0xc76c51a3u, 0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u, 0x19a4c116u,
        0x1e376c08u, 0x2748774cu, 0x34b0bcb5u, 0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u,
        0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u, 0x90befffau, 0xa4506cebu, 0xbef9a3f7u,
        0xc67178f2u};

/* ---- Scalar rounds ---- */

static uint32_t lockstep_sha256_ror(uint32_t x, unsigned n) {
    return (x >> n) | (x << (32u - n));
}
static void lockstep_sha256_compress_scalar(lockstep_sha256_ctx *c, const unsigned char *p) {
    uint32_t w[64], a, b, d, e, f, g, h, s;
    for (unsigned i = 0; i < 16; i++) {
        w[i] = (uint32_t)p[4 * i] << 24 | (uint32_t)p[4 * i + 1] << 16 | (uint32_t)p[4 * i + 2] << 8 |
               p[4 * i + 3];
    }
    for (unsigned i = 16; i < 64; i++) {
        uint32_t s0 =
                lockstep_sha256_ror(w[i - 15], 7) ^ lockstep_sha256_ror(w[i - 15], 18) ^ (w[i - 15] >> 3);
        uint32_t s1 =
                lockstep_sha256_ror(w[i - 2], 17) ^ lockstep_sha256_ror(w[i - 2], 19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16] + s0 + w[i - 7] + s1;
    }
    a = c->h[0];
    b = c->h[1];
    s = c->h[2];
    d = c->h[3];
    e = c->h[4];
    f = c->h[5];
    g = c->h[6];
    h = c->h[7];
    for (unsigned i = 0; i < 64; i++) {
        uint32_t t1 = h +
                      (lockstep_sha256_ror(e, 6) ^ lockstep_sha256_ror(e, 11) ^ lockstep_sha256_ror(e, 25)) +
                      ((e & f) ^ (~e & g)) + lockstep_sha256_k[i] + w[i];
        uint32_t t2 = (lockstep_sha256_ror(a, 2) ^ lockstep_sha256_ror(a, 13) ^ lockstep_sha256_ror(a, 22)) +
                      ((a & b) ^ (a & s) ^ (b & s));
        h = g;
        g = f;
        f = e;
        e = d + t1;
        d = s;
        s = b;
        b = a;
        a = t1 + t2;
    }
    c->h[0] += a;
    c->h[1] += b;
    c->h[2] += s;
    c->h[3] += d;
    c->h[4] += e;
    c->h[5] += f;
    c->h[6] += g;
    c->h[7] += h;
}

/* ---- Hardware rounds (Linux x86-64) ---- */

/* SHA256RNDS2 does two rounds; SHA256MSG1/2 extend four schedule words over a rotating 16-word window.
 * The round vectors hold [F,E,B,A] and [H,G,D,C], low lane first. */
#if LOCKSTEP_SHA256_X86
#define LOCKSTEP_SHA256_STEP_INIT(m, k0, k1, k2, k3)                                                    \
    do {                                                                                                \
        __m128i msg_k = _mm_add_epi32((m), _mm_set_epi32((int)(k3), (int)(k2), (int)(k1), (int)(k0))); \
        state1 = _mm_sha256rnds2_epu32(state1, state0, msg_k);                                          \
        msg_k = _mm_shuffle_epi32(msg_k, 0x0e);                                                         \
        state0 = _mm_sha256rnds2_epu32(state0, state1, msg_k);                                          \
    } while (0)
#define LOCKSTEP_SHA256_STEP(m0, m1, m2, m3, k0, k1, k2, k3)                                            \
    do {                                                                                                \
        __m128i tmp = _mm_sha256msg1_epu32((m0), (m1));                                                 \
        (m0) = _mm_sha256msg2_epu32(_mm_add_epi32(tmp, _mm_alignr_epi8((m3), (m2), 4)), (m3));          \
        LOCKSTEP_SHA256_STEP_INIT((m0), (k0), (k1), (k2), (k3));                                        \
    } while (0)
__attribute__((target("sha,ssse3"))) static void
lockstep_sha256_compress_hardware(lockstep_sha256_ctx *context, const unsigned char *input_bytes) {
    const __m128i bswap = _mm_setr_epi8(3, 2, 1, 0, 7, 6, 5, 4, 11, 10, 9, 8, 15, 14, 13, 12);
    __m128i m0 = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i *)(const void *)(input_bytes + 0)), bswap);
    __m128i m1 = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i *)(const void *)(input_bytes + 16)), bswap);
    __m128i m2 = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i *)(const void *)(input_bytes + 32)), bswap);
    __m128i m3 = _mm_shuffle_epi8(_mm_loadu_si128((const __m128i *)(const void *)(input_bytes + 48)), bswap);
    __m128i state0 =
            _mm_set_epi32((int)context->h[0], (int)context->h[1], (int)context->h[4], (int)context->h[5]);
    __m128i state1 =
            _mm_set_epi32((int)context->h[2], (int)context->h[3], (int)context->h[6], (int)context->h[7]);
    const __m128i save0 = state0, save1 = state1;
    LOCKSTEP_SHA256_STEP_INIT(m0, 0x428a2f98u, 0x71374491u, 0xb5c0fbcfu, 0xe9b5dba5u);
    LOCKSTEP_SHA256_STEP_INIT(m1, 0x3956c25bu, 0x59f111f1u, 0x923f82a4u, 0xab1c5ed5u);
    LOCKSTEP_SHA256_STEP_INIT(m2, 0xd807aa98u, 0x12835b01u, 0x243185beu, 0x550c7dc3u);
    LOCKSTEP_SHA256_STEP_INIT(m3, 0x72be5d74u, 0x80deb1feu, 0x9bdc06a7u, 0xc19bf174u);
    LOCKSTEP_SHA256_STEP(m0, m1, m2, m3, 0xe49b69c1u, 0xefbe4786u, 0x0fc19dc6u, 0x240ca1ccu);
    LOCKSTEP_SHA256_STEP(m1, m2, m3, m0, 0x2de92c6fu, 0x4a7484aau, 0x5cb0a9dcu, 0x76f988dau);
    LOCKSTEP_SHA256_STEP(m2, m3, m0, m1, 0x983e5152u, 0xa831c66du, 0xb00327c8u, 0xbf597fc7u);
    LOCKSTEP_SHA256_STEP(m3, m0, m1, m2, 0xc6e00bf3u, 0xd5a79147u, 0x06ca6351u, 0x14292967u);
    LOCKSTEP_SHA256_STEP(m0, m1, m2, m3, 0x27b70a85u, 0x2e1b2138u, 0x4d2c6dfcu, 0x53380d13u);
    LOCKSTEP_SHA256_STEP(m1, m2, m3, m0, 0x650a7354u, 0x766a0abbu, 0x81c2c92eu, 0x92722c85u);
    LOCKSTEP_SHA256_STEP(m2, m3, m0, m1, 0xa2bfe8a1u, 0xa81a664bu, 0xc24b8b70u, 0xc76c51a3u);
    LOCKSTEP_SHA256_STEP(m3, m0, m1, m2, 0xd192e819u, 0xd6990624u, 0xf40e3585u, 0x106aa070u);
    LOCKSTEP_SHA256_STEP(m0, m1, m2, m3, 0x19a4c116u, 0x1e376c08u, 0x2748774cu, 0x34b0bcb5u);
    LOCKSTEP_SHA256_STEP(m1, m2, m3, m0, 0x391c0cb3u, 0x4ed8aa4au, 0x5b9cca4fu, 0x682e6ff3u);
    LOCKSTEP_SHA256_STEP(m2, m3, m0, m1, 0x748f82eeu, 0x78a5636fu, 0x84c87814u, 0x8cc70208u);
    LOCKSTEP_SHA256_STEP(m3, m0, m1, m2, 0x90befffau, 0xa4506cebu, 0xbef9a3f7u, 0xc67178f2u);
    state0 = _mm_add_epi32(state0, save0);
    state1 = _mm_add_epi32(state1, save1);
    uint32_t first_lanes[4], second_lanes[4];
    _mm_storeu_si128((__m128i *)(void *)first_lanes, state0);
    _mm_storeu_si128((__m128i *)(void *)second_lanes, state1);
    context->h[0] = first_lanes[3];
    context->h[1] = first_lanes[2];
    context->h[2] = second_lanes[3];
    context->h[3] = second_lanes[2];
    context->h[4] = first_lanes[1];
    context->h[5] = first_lanes[0];
    context->h[6] = second_lanes[1];
    context->h[7] = second_lanes[0];
}
#undef LOCKSTEP_SHA256_STEP_INIT
#undef LOCKSTEP_SHA256_STEP
#endif

/* ---- Feature probe ---- */

#if LOCKSTEP_SHA256_X86
/* Apart from CPUID, so the denial paths can be tested on a machine that has the feature. */
static int lockstep_sha256_features_supported(unsigned max_leaf, unsigned leaf1_ecx, unsigned leaf7_ebx) {
    return max_leaf >= 7 && (leaf1_ecx & (1u << 9)) && (leaf7_ebx & (1u << 29));
}
static int lockstep_sha256_probe(void) {
    unsigned max_leaf, leaf1_ecx = 0, leaf7_ebx = 0;
#ifdef LOCKSTEP_SHA256_TEST_CPUID
    lockstep_sha256_test_cpuid(&max_leaf, &leaf1_ecx, &leaf7_ebx);
#else
    unsigned eax, ebx, ecx, edx;
    max_leaf = __get_cpuid_max(0, NULL);
    if (max_leaf >= 1 && __get_cpuid(1, &eax, &ebx, &ecx, &edx)) {
        leaf1_ecx = ecx;
    }
    if (max_leaf >= 7 && __get_cpuid_count(7, 0, &eax, &ebx, &ecx, &edx)) {
        leaf7_ebx = ebx;
    }
#endif
    return lockstep_sha256_features_supported(max_leaf, leaf1_ecx, leaf7_ebx);
}
#endif

/* Published atomically: racing first calls may both probe but never see partial data. */
static int lockstep_sha256_hardware_available(void) {
#if LOCKSTEP_SHA256_X86
    static int cached;
    int value = __atomic_load_n(&cached, __ATOMIC_ACQUIRE);
    if (!value) {
        value = lockstep_sha256_probe() ? 2 : 1;
        __atomic_store_n(&cached, value, __ATOMIC_RELEASE);
    }
    return value == 2;
#else
    return 0;
#endif
}
static void lockstep_sha256_compress(lockstep_sha256_ctx *c, const unsigned char *p) {
#if LOCKSTEP_SHA256_X86
    if (c->hardware) {
        lockstep_sha256_compress_hardware(c, p);
        return;
    }
#endif
    lockstep_sha256_compress_scalar(c, p);
}

/* ---- Streaming API ---- */

static void lockstep_sha256_init(lockstep_sha256_ctx *c) {
    static const uint32_t start[8] = {0x6a09e667u, 0xbb67ae85u, 0x3c6ef372u, 0xa54ff53au,
                                      0x510e527fu, 0x9b05688cu, 0x1f83d9abu, 0x5be0cd19u};
    memcpy(c->h, start, sizeof(start));
    c->bytes = 0;
    c->used = 0;
    c->hardware = lockstep_sha256_hardware_available();
}
static void lockstep_sha256_update(lockstep_sha256_ctx *c, const void *data, size_t length) {
    const unsigned char *p = (const unsigned char *)data;
    c->bytes += length; /* C and C++ */
    if (c->used) {
        size_t take = 64 - c->used < length ? 64 - c->used : length;
        memcpy(c->block + c->used, p, take);
        c->used += take;
        p += take;
        length -= take;
        if (c->used < 64) {
            return;
        }
        lockstep_sha256_compress(c, c->block);
        c->used = 0;
    }
    for (; length >= 64; p += 64, length -= 64) {
        lockstep_sha256_compress(c, p);
    }
    if (length) {
        memcpy(c->block, p, length);
        c->used = length;
    }
}
static void lockstep_sha256_final(lockstep_sha256_ctx *c, unsigned char out[32]) {
    uint64_t bits = c->bytes * 8u;
    unsigned char pad[72] = {0x80};
    size_t n = c->used < 56 ? 56 - c->used : 120 - c->used;
    for (unsigned i = 0; i < 8; i++) {
        pad[n + i] = (unsigned char)(bits >> (56 - 8 * i));
    }
    lockstep_sha256_update(c, pad, n + 8);
    for (unsigned i = 0; i < 8; i++) {
        for (unsigned j = 0; j < 4; j++) {
            out[4 * i + j] = (unsigned char)(c->h[i] >> (24 - 8 * j));
        }
    }
}
static void lockstep_sha256(const void *data, size_t length, unsigned char out[32]) {
    lockstep_sha256_ctx c;
    lockstep_sha256_init(&c);
    lockstep_sha256_update(&c, data, length);
    lockstep_sha256_final(&c, out);
}
#endif
#ifdef X4MP_RUST_SHELL_CHECK
#include "core/sha256/rust_check.h"
#endif
#else
#include "core/sha256/rust.h"
#endif

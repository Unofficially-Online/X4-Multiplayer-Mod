/* C and Rust library comparison. Also built into test_gate through test_portable_math.h.
 * Standalone: compile with X4MP_RUST_PORTABLE_MATH and link the portable Rust archive.
 * Both versions see the same inputs, output canaries, addresses and MXCSR. */
#include <float.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <xmmintrin.h>
#include "../portable_math/portable_math.h"
#include "../portable_math/portable_decimal.h"
#include "../portable_math/exact_reciprocal_emit.h"
#ifndef XRCP_WINDOWS
#include "determinism/float/exact_reciprocal_sites.h"
#endif
#include "../portable_math/preload/exact_reciprocal_linux_sites.h"

/* Keep the selected rs_* declarations. Compile the original C under names of its own here only (tc_*): the build links
 * the C library itself too, under the plain names. */
#undef X4MP_RUST_PORTABLE_MATH
#undef x4pm_sin
#define x4pm_sin tc_x4pm_sin
#undef x4pm_cos
#define x4pm_cos tc_x4pm_cos
#undef x4pm_tan
#define x4pm_tan tc_x4pm_tan
#undef x4pm_sincos
#define x4pm_sincos tc_x4pm_sincos
#undef x4pm_asin
#define x4pm_asin tc_x4pm_asin
#undef x4pm_acos
#define x4pm_acos tc_x4pm_acos
#undef x4pm_atan
#define x4pm_atan tc_x4pm_atan
#undef x4pm_atan2
#define x4pm_atan2 tc_x4pm_atan2
#undef x4pm_exp
#define x4pm_exp tc_x4pm_exp
#undef x4pm_exp2
#define x4pm_exp2 tc_x4pm_exp2
#undef x4pm_expm1
#define x4pm_expm1 tc_x4pm_expm1
#undef x4pm_log
#define x4pm_log tc_x4pm_log
#undef x4pm_log2
#define x4pm_log2 tc_x4pm_log2
#undef x4pm_log10
#define x4pm_log10 tc_x4pm_log10
#undef x4pm_log1p
#define x4pm_log1p tc_x4pm_log1p
#undef x4pm_pow
#define x4pm_pow tc_x4pm_pow
#undef x4pm_fmod
#define x4pm_fmod tc_x4pm_fmod
#undef x4pm_hypot
#define x4pm_hypot tc_x4pm_hypot
#undef x4pm_cbrt
#define x4pm_cbrt tc_x4pm_cbrt
#undef x4pm_sinh
#define x4pm_sinh tc_x4pm_sinh
#undef x4pm_cosh
#define x4pm_cosh tc_x4pm_cosh
#undef x4pm_tanh
#define x4pm_tanh tc_x4pm_tanh
#undef x4pm_sinf
#define x4pm_sinf tc_x4pm_sinf
#undef x4pm_cosf
#define x4pm_cosf tc_x4pm_cosf
#undef x4pm_tanf
#define x4pm_tanf tc_x4pm_tanf
#undef x4pm_sincosf
#define x4pm_sincosf tc_x4pm_sincosf
#undef x4pm_asinf
#define x4pm_asinf tc_x4pm_asinf
#undef x4pm_acosf
#define x4pm_acosf tc_x4pm_acosf
#undef x4pm_atanf
#define x4pm_atanf tc_x4pm_atanf
#undef x4pm_atan2f
#define x4pm_atan2f tc_x4pm_atan2f
#undef x4pm_expf
#define x4pm_expf tc_x4pm_expf
#undef x4pm_exp2f
#define x4pm_exp2f tc_x4pm_exp2f
#undef x4pm_expm1f
#define x4pm_expm1f tc_x4pm_expm1f
#undef x4pm_logf
#define x4pm_logf tc_x4pm_logf
#undef x4pm_log2f
#define x4pm_log2f tc_x4pm_log2f
#undef x4pm_log10f
#define x4pm_log10f tc_x4pm_log10f
#undef x4pm_log1pf
#define x4pm_log1pf tc_x4pm_log1pf
#undef x4pm_powf
#define x4pm_powf tc_x4pm_powf
#undef x4pm_fmodf
#define x4pm_fmodf tc_x4pm_fmodf
#undef x4pm_hypotf
#define x4pm_hypotf tc_x4pm_hypotf
#undef x4pm_cbrtf
#define x4pm_cbrtf tc_x4pm_cbrtf
#undef x4pm_sinhf
#define x4pm_sinhf tc_x4pm_sinhf
#undef x4pm_coshf
#define x4pm_coshf tc_x4pm_coshf
#undef x4pm_tanhf
#define x4pm_tanhf tc_x4pm_tanhf
#undef x4pm_kat
#define x4pm_kat tc_x4pm_kat
#undef x4pd_parse64
#define x4pd_parse64 tc_x4pd_parse64
#undef x4pd_parse32
#define x4pd_parse32 tc_x4pd_parse32
#define x4pd_fast tc_x4pd_fast
#undef xrcp_fnv
#undef xrcp_decode
#undef xrcp_rsp_op
#undef xrcp_rip_op
#undef xrcp_lea_rsp
#undef xrcp_emit_exact
#undef xrcp_emit_window
#undef X4_EXACT_RECIPROCAL_FUNCTIONS_H
#include "../portable_math/exact_reciprocal_emit.h"
#include "../portable_math/portable_math.c"
#include "../portable_math/portable_decimal.c"

#define PM_CASES 1000000u
#define PM_COUNT(a) (sizeof(a) / sizeof((a)[0]))

static uint64_t pm_bits_next(uint64_t *state) {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    return *state;
}

static void pm_bits_check(const char *name, uint64_t x, uint64_t y, uint64_t c, uint64_t rust) {
    if (c != rust) {
        fprintf(stderr, "%s(%016llx,%016llx) C=%016llx Rust=%016llx\n", name, (unsigned long long)x,
                (unsigned long long)y, (unsigned long long)c, (unsigned long long)rust);
        abort();
    }
}

static void pm_bits_pair(uint64_t a, uint64_t b, uint32_t f, uint32_t g) {
    double x = asdouble(a), y = asdouble(b), s, c, rs, rc;
    float u = asfloat(f), v = asfloat(g), sf, cf, rsf, rcf;
#define PM_ONE(name)                                                                   \
    pm_bits_check(#name, a, b, asuint64(x4pm_##name(x)), asuint64(rs_x4pm_##name(x))); \
    pm_bits_check(#name "f", f, g, asuint(x4pm_##name##f(u)), asuint(rs_x4pm_##name##f(u)))
#define PM_TWO(name)                                                                         \
    pm_bits_check(#name, a, b, asuint64(x4pm_##name(x, y)), asuint64(rs_x4pm_##name(x, y))); \
    pm_bits_check(#name "f", f, g, asuint(x4pm_##name##f(u, v)), asuint(rs_x4pm_##name##f(u, v)))
    PM_ONE(sin);
    PM_ONE(cos);
    PM_ONE(tan);
    PM_ONE(asin);
    PM_ONE(acos);
    PM_ONE(atan);
    PM_TWO(atan2);
    PM_ONE(exp);
    PM_ONE(exp2);
    PM_ONE(expm1);
    PM_ONE(log);
    PM_ONE(log2);
    PM_ONE(log10);
    PM_ONE(log1p);
    PM_TWO(pow);
    PM_TWO(fmod);
    PM_TWO(hypot);
    PM_ONE(cbrt);
    PM_ONE(sinh);
    PM_ONE(cosh);
    PM_ONE(tanh);
#undef PM_ONE
#undef PM_TWO
    x4pm_sincos(x, &s, &c);
    rs_x4pm_sincos(x, &rs, &rc);
    x4pm_sincosf(u, &sf, &cf);
    rs_x4pm_sincosf(u, &rsf, &rcf);
    pm_bits_check("sincos.s", a, b, asuint64(s), asuint64(rs));
    pm_bits_check("sincos.c", a, b, asuint64(c), asuint64(rc));
    pm_bits_check("sincosf.s", f, g, asuint(sf), asuint(rsf));
    pm_bits_check("sincosf.c", f, g, asuint(cf), asuint(rcf));
}

static void pm_bits_edges(const uint64_t *wide, size_t count) {
    const uint32_t negf = 1u << 31, inff = 255u << 23, quietf = inff | PM_QNANF_BIT;
    const uint32_t narrow[] = {0,
                               negf,
                               1,
                               negf | 1,
                               asuint(FLT_MIN) - 1,
                               asuint(FLT_MIN),
                               asuint(-FLT_MIN),
                               asuint(FLT_MAX),
                               asuint(-FLT_MAX),
                               inff,
                               negf | inff,
                               quietf,
                               negf | quietf | 1,
                               quietf | 12345,
                               negf | quietf | 54321,
                               inff | 1,
                               negf | inff | 76543,
                               asuint(1.0f) - 1,
                               asuint(1.0f),
                               asuint(1.0f) + 1,
                               asuint(-1.0f),
                               asuint(2.0f),
                               asuint(4.0f),
                               asuint(3.14159265f),
                               asuint(0.25f),
                               63u << 23,
                               190u << 23,
                               asuint(0.5f) - 1,
                               asuint(16777218.0f),
                               asuint(1.57079633f),
                               asuint(0.5f)};
    for (unsigned i = 0; i < count; i++) {
        for (unsigned j = 0; j < count; j++) {
            for (int delta = -1; delta <= 1; delta++) {
                pm_bits_pair(wide[i] + delta, wide[j], narrow[i % PM_COUNT(narrow)] + delta,
                             narrow[j % PM_COUNT(narrow)]);
            }
        }
    }
}

static void pm_bits_fixed(void) {
    /* Boundary neighbors, NaN precedence, and both sets of reciprocal preload inputs. */
    const uint64_t neg = UINT64_C(1) << 63, inf = UINT64_C(2047) << 52, quiet = inf | PM_QNAN_BIT;
    const uint64_t wide[] = {
            0, neg, 1, neg | 1, asuint64(DBL_MIN) - 1, asuint64(DBL_MIN), asuint64(-DBL_MIN),
            asuint64(DBL_MAX), asuint64(-DBL_MAX), inf, neg | inf, quiet | 12345, neg | quiet | 54321,
            inf | 1, neg | inf | 76543, asuint64(1.0) - 1, asuint64(1.0), asuint64(1.0) + 1, asuint64(-1.0),
            asuint64(2.0), asuint64(0.5), asuint64(1.5707963267948966), asuint64(3.141592653589793),
            asuint64(4.71238898038469), asuint64(708.3964185322641), asuint64(-745.1332191019411),
            asuint64(4503599627370497.0), asuint64(1e-8), asuint64(1e300), asuint64(1073741824.0),
            asuint64(-4503599627370496.0), asuint64(0.7853981633974483), asuint64(1647099.0),
            /* In exp, (tail + r) + quadratic differs by one output bit from tail + (r + quadratic). */
            asuint64(0.5446872391917652),
            /* Rounding scale * tmp before adding scale changes the last bit here. */
            asuint64(0.48177908111627776)};
    pm_bits_edges(wide, PM_COUNT(wide));
}

static void pm_bits_solver(void) {
    /* test_own_solver.h time steps, limits and turn coefficients, then the CRT redirect test pairs.
     * solver_init_sites.h records allocator calls, not runtime FP operands. */
    static const double step[] = {0.02,  1.0 / 35.0, 1.0 / 30.0, 1.0 / 35.0 - 0.02,
                                  0.0,   1.0,        60.0,       200.0,
                                  0.5f,  0.6f,       0.78f,      0.8f,
                                  1.03f, 2.67f,      3.0f,       0.25f,
                                  50.0f, 2.0f,       1.25f,      -0.75f,
                                  -3.0f, 0.3f,       100.0f,     1.5f,
                                  1e-3f, 7.0f,       0.875f,     0.125f,
                                  -2.0f};
    for (unsigned i = 0; i < PM_COUNT(step); i++) {
        for (unsigned j = 0; j < PM_COUNT(step); j++) {
            pm_bits_pair(asuint64(step[i]), asuint64(step[j]), asuint((float)step[i]),
                         asuint((float)step[j]));
        }
    }
}

static void pm_bits_decimal(const char *text, unsigned char sep, uint64_t seed, unsigned flags) {
    const char *ce = "", *re = ce;
    unsigned char ca = 165, ra = ca;
    double c = x4pd_parse64(text, sep, flags & 1 ? &ce : NULL, flags & 2 ? &ca : NULL, asdouble(seed));
    double r = rs_x4pd_parse64(text, sep, flags & 1 ? &re : NULL, flags & 2 ? &ra : NULL, asdouble(seed));
    pm_bits_check("parse64", seed, sep, asuint64(c), asuint64(r));
    pm_bits_check("parse64.end", seed, sep, (uintptr_t)ce, (uintptr_t)re);
    pm_bits_check("parse64.error", seed, sep, ca, ra);
    ce = re = "";
    ca = ra = 165;
    float cf =
            x4pd_parse32(text, sep, flags & 1 ? &ce : NULL, flags & 2 ? &ca : NULL, asfloat((uint32_t)seed));
    float rf = rs_x4pd_parse32(text, sep, flags & 1 ? &re : NULL, flags & 2 ? &ra : NULL,
                               asfloat((uint32_t)seed));
    pm_bits_check("parse32", seed, sep, asuint(cf), asuint(rf));
    pm_bits_check("parse32.end", seed, sep, (uintptr_t)ce, (uintptr_t)re);
    pm_bits_check("parse32.error", seed, sep, ca, ra);
}

static void pm_bits_fields(void) {
    static const char *const fields[] = {NULL,
                                         "",
                                         ";",
                                         "-",
                                         "-0;",
                                         "-.0e88",
                                         "0.000000000000000000000001",
                                         "  #ignored;more",
                                         "1#bad",
                                         " -.5 / comment;\n 2e+0.00;",
                                         "1e%101;",
                                         "2e-%10",
                                         "1e#ignored;",
                                         "1e4294967296;",
                                         "1e-2147483648",
                                         "1.00.01",
                                         "1e",
                                         "1e-;",
                                         "-1e-9999;",
                                         "1e9999;",
                                         "-0.1",
                                         "2.2250738585072014e-308",
                                         "4.9406564584124654e-324",
                                         "2.4703282292062327e-324",
                                         "2.4703282292062328e-324",
                                         "1.7976931348623157e308",
                                         "1.7976931348623159e308",
                                         "3.4028234663852886e38",
                                         "1.401298464324817e-45",
                                         "1.000000059604644775390624",
                                         "1.000000059604644775390625",
                                         "1.000000059604644775390626",
                                         "1.00000000000000011102230246251565404236316680908203125",
                                         "1.00000000000000011102230246251565404236316680908203126",
                                         "16777217",
                                         "9007199254740993"};
    for (unsigned i = 0; i < PM_COUNT(fields); i++) {
        for (unsigned flags = 0; flags < 4; flags++) {
            pm_bits_decimal(fields[i], ';', PM_DEFAULT_NAN | PM_DEFAULT_NANF | 12345, flags);
        }
    }
    char sticky[910];
    strcpy(sticky, "1.000000059604644775390625");
    size_t start = strlen(sticky);
    memset(sticky + start, '0', 900 - start);
    strcpy(sticky + 900, "1;");
    pm_bits_decimal(sticky, ';', 0, 3);
}

static void pm_bits_random_field(uint64_t a, uint64_t b) {
    static const char chars[] = "0123456789/;\n \t\t#%.+-eE?";
    static const unsigned char separators[] = {';', 0, 'E', 'e', '.', ',', '0', ' ', '#', '/'};
    unsigned char sep = ';';
    char field[64];
    size_t n = 0;
    if ((a & 7) == 0) {
        sep = separators[b % PM_COUNT(separators)];
        for (unsigned i = 0; i < 16; i++) {
            field[n++] = chars[((i < 8 ? a : b) >> (8 * (i % 8)) & 255) % (sizeof(chars) - 1)];
        }
    } else {
        if (a & 8) {
            field[n++] = '-';
        }
        unsigned point = (unsigned)(b % 19);
        uint64_t digits = a;
        for (unsigned i = 0; i < 18; i++) {
            if (i == point) {
                field[n++] = '.';
            }
            field[n++] = (char)('0' + digits % 10);
            digits /= 10;
        }
        if (a & 16) {
            field[n++] = 'e';
            if (b & 1) {
                field[n++] = '-';
            }
            unsigned exponent = (unsigned)((b >> 1) % 351);
            field[n++] = (char)('0' + exponent / 100);
            field[n++] = (char)('0' + exponent / 10 % 10);
            field[n++] = (char)('0' + exponent % 10);
        }
        field[n++] = ';';
    }
    field[n] = 0;
    pm_bits_decimal(field, sep, b, 3);
}

/* Use the same slot twice so relative displacements must agree byte for byte. */
static void pm_bits_output(const char *name, uint64_t seed, unsigned ok, unsigned rust_ok, unsigned n,
                           unsigned rn, const unsigned char *expected, const unsigned char *out) {
    pm_bits_check(name, seed, 0, ok, rust_ok);
    pm_bits_check(name, seed, 1, n, rn);
    if (memcmp(expected, out, XRCP_SLOT)) {
        for (unsigned i = 0; i < XRCP_SLOT; i++) {
            pm_bits_check(name, seed, i, expected[i], out[i]);
        }
    }
}

/* Construct a virtual RIP target without pointer arithmetic outside a C object. The emitter uses
 * only its integer address and must never dereference it. */
static const unsigned char *pm_bits_target(uintptr_t address) {
    const unsigned char *p;
    memcpy(&p, &address, sizeof(p));
    return p;
}

/* Scalar SSE prefix, optional REX, two-byte opcode and register-direct ModRM. */
static unsigned pm_bits_instruction(unsigned char *p, unsigned kind, unsigned d, unsigned s, int rex) {
    static const unsigned char prefix[] = "\xf3", opcode[] = "\x0f\x52\x53";
    unsigned n = 0;
    p[n++] = prefix[0];
    if (rex) {
        p[n++] = (unsigned char)((1u << 6) | (d >= 8 ? 4 : 0) | (s >= 8));
    }
    p[n++] = opcode[0];
    p[n++] = opcode[kind == XRCP_RSQRTSS || kind == XRCP_SQRT ? 1 : 2];
    p[n++] = (unsigned char)((3u << 6) | (d & 7) << 3 | (s & 7));
    return n;
}

static void pm_bits_original(unsigned char *original, xrcp_window w, uint64_t seed) {
    for (unsigned i = 0; i < XRCP_MAX_WINDOW; i++) {
        original[i] = (unsigned char)(seed >> ((i & 7) * 8));
    }
    /* The committed windows record offsets, lengths, instruction kinds and relocation offsets.
     * Fill those exact shapes with legal register pairs without reading the game's instruction bytes. */
    for (unsigned i = 0; i < w.count; i++) {
        const xrcp_insn *x = &w.insn[i];
        if (x->kind == XRCP_COPY) {
            if (x->rip) {
                int32_t displacement = (int32_t)(seed & UINT16_MAX);
                memcpy(original + x->offset + x->rip, &displacement, 4);
            }
            continue;
        }
        unsigned d = (unsigned)(seed >> (i * 8)) & (x->length == 5 ? 15 : 7);
        unsigned s = (unsigned)(seed >> (i * 8 + 4)) & (x->length == 5 ? 15 : 7);
        if (x->kind == XRCP_CHAIN_END) {
            s = d;
        }
        if ((x->kind == XRCP_MOVE_END || x->kind == XRCP_COPY_END) && d == s) {
            s ^= 1;
        }
        unsigned char *p = original + x->offset;
        pm_bits_instruction(p, x->kind, d, s, x->length == 5);
    }
}

static void pm_bits_window(const xrcp_window *window, uint64_t seed, unsigned drop, int fault) {
    unsigned char out[XRCP_SLOT], expected[XRCP_SLOT], original[XRCP_MAX_WINDOW];
    xrcp_window w = *window;
    unsigned n = UINT32_MAX, rn = n;
    pm_bits_original(original, w, seed);
    const unsigned char *site = pm_bits_target((uintptr_t)out + w.rva);
    const unsigned char *constants = pm_bits_target((uintptr_t)out - XRCP_CONSTANTS);
    switch (fault) {
        case 1:
            w.length = 0;
            break;
        case 2:
            w.insn[0].kind = 99;
            break;
        case 3:
            original[0] = 0;
            break;
        case 4:
            site = pm_bits_target((uintptr_t)out + (UINT64_C(1) << 32));
            break;
        case 5:
            constants = pm_bits_target((uintptr_t)out + (UINT64_C(1) << 32));
            break;
        case 6:
            w.insn[0].kind = XRCP_COPY;
            w.insn[0].rip = w.insn[0].length;
            break;
    }
    memset(out, 204, sizeof(out));
    unsigned ok = xrcp_emit_window(out, &w, original, site, constants, drop, &n);
    memcpy(expected, out, sizeof(out));
    memset(out, 204, sizeof(out));
    unsigned rok = rs_xrcp_emit_window(out, &w, original, site, constants, drop, &rn);
    pm_bits_output("emit_window", seed, ok, rok, n, rn, expected, out);
    if (!fault) {
        pm_bits_check("valid window", w.rva, drop, 1, ok);
    }
}

static void pm_bits_decode(uint64_t a, uint64_t b) {
    unsigned char bytes[16];
    memcpy(bytes, &a, 8);
    memcpy(bytes + 8, &b, 8);
    size_t count = (size_t)(a % 17);
    pm_bits_check("fnv", a, b, xrcp_fnv(bytes, count), rs_xrcp_fnv(bytes, count));
    unsigned d = (unsigned)a & 15, s = (unsigned)(a >> 4) & 15, kind = (unsigned)(b % 7);
    unsigned len = (unsigned)(b >> 8) & 7;
    if (a & 512) {
        len = pm_bits_instruction(bytes, kind, d, s, d >= 8 || s >= 8);
        if (a & 1024) {
            bytes[(b >> 16) % len] ^= (unsigned char)(b >> 24);
        }
    }
    unsigned cd = 99, cs = 98, rd = cd, rs = cs;
    unsigned ok = xrcp_decode(bytes, len, kind, &cd, &cs);
    unsigned rok = rs_xrcp_decode(bytes, len, kind, &rd, &rs);
    pm_bits_check("decode", a, b, ok, rok);
    pm_bits_check("decode.d", a, b, cd, rd);
    pm_bits_check("decode.s", a, b, cs, rs);
}
static void pm_bits_emitter(uint64_t a, uint64_t b) {
    pm_bits_decode(a, b);
    unsigned char out[XRCP_SLOT], expected[XRCP_SLOT];
    unsigned d = (unsigned)a & 15, s = (unsigned)(a >> 4) & 15, kind = (unsigned)(b % 7);
    unsigned op = (unsigned)(a >> 8) & 255, drop = a & 256 ? 16 : 144;
    unsigned ok, rok;
    unsigned n, rn;
#define PM_BEFORE()                    \
    do {                               \
        memset(out, 204, sizeof(out)); \
        n = rn = UINT32_MAX;           \
    } while (0)
#define PM_BETWEEN()                        \
    do {                                    \
        memcpy(expected, out, sizeof(out)); \
        memset(out, 204, sizeof(out));      \
    } while (0)
    PM_BEFORE();
    n = xrcp_rsp_op(out, op, d);
    PM_BETWEEN();
    rn = rs_xrcp_rsp_op(out, op, d);
    pm_bits_output("rsp_op", a, 1, 1, n, rn, expected, out);
    int delta = (a & 4096) ? (int)(b % 513) - 256 : (int)b;
    PM_BEFORE();
    n = xrcp_lea_rsp(out, delta);
    PM_BETWEEN();
    rn = rs_xrcp_lea_rsp(out, delta);
    pm_bits_output("lea_rsp", b, 1, 1, n, rn, expected, out);
    intptr_t distance = (int32_t)b;
    if (a & 2048) {
        distance = (a & 8192 ? (intptr_t)INT32_MAX : INT32_MIN) + (int)(b % 96) - 16;
    }
    const unsigned char *target = pm_bits_target((uintptr_t)out + distance);
    PM_BEFORE();
    ok = xrcp_rip_op(out, op, d, target, &n);
    PM_BETWEEN();
    rok = rs_xrcp_rip_op(out, op, d, target, &rn);
    pm_bits_output("rip_op", b, ok, rok, n, rn, expected, out);
    PM_BEFORE();
    ok = xrcp_emit_exact(out, kind, d, s, target, drop, &n);
    PM_BETWEEN();
    rok = rs_xrcp_emit_exact(out, kind, d, s, target, drop, &rn);
    pm_bits_output("emit_exact", a, ok, rok, n, rn, expected, out);
#undef PM_BEFORE
#undef PM_BETWEEN
    const xrcp_window *window =
            drop == 16 ? &xrcp_windows[b % XRCP_WINDOWS] : &xrcp_linux_windows[b % XRCP_LINUX_WINDOWS];
    pm_bits_window(window, a, drop, (int)((b >> 52) % 10));
}

static void test_portable_math_bits(void) {
    unsigned saved = _mm_getcsr();
    _mm_setcsr(PM_CSR_DEFAULT);
    pm_bits_fixed();
    pm_bits_solver();
    pm_bits_fields();
    for (unsigned i = 0; i < XRCP_WINDOWS; i++) {
        pm_bits_window(&xrcp_windows[i], xrcp_windows[i].digest, 16, 0);
    }
    for (unsigned i = 0; i < XRCP_LINUX_WINDOWS; i++) {
        pm_bits_window(&xrcp_linux_windows[i], xrcp_linux_windows[i].digest, 144, 0);
    }
    for (unsigned delta = 0; delta < 4; delta++) {
        unsigned controls = PM_CSR_DEFAULT | (delta << 13) | _MM_FLUSH_ZERO_ON | (1u << 6) |
                            _MM_EXCEPT_INVALID | _MM_EXCEPT_INEXACT;
        _mm_setcsr(controls);
        pm_bits_fixed();
        pm_bits_solver();
        pm_bits_check("MXCSR", delta, 0, controls, _mm_getcsr());
    }
    _mm_setcsr(PM_CSR_DEFAULT);
    uint64_t state = UINT64_C(6355789981500583985);
    for (unsigned i = 0; i < PM_CASES; i++) {
        uint64_t a = pm_bits_next(&state);
        uint64_t b = pm_bits_next(&state);
        uint32_t f = (uint32_t)(a >> 32), g = (uint32_t)b;
        uint64_t x = a, y = b;
        if (i & 1) {
            /* Fill the middle exponents as well as the unrestricted bit-pattern sweep. */
            x = (a & ~(UINT64_C(2047) << 52)) | ((1007 + ((a >> 52) & 31)) << 52);
            y = (b & ~(UINT64_C(2047) << 52)) | ((1007 + ((b >> 52) & 31)) << 52);
            f = (f & ~(255u << 23)) | ((111 + ((f >> 23) & 31)) << 23);
            g = (g & ~(255u << 23)) | ((111 + ((g >> 23) & 31)) << 23);
        }
        pm_bits_pair(x, y, f, g);
        pm_bits_random_field(a, b);
        pm_bits_emitter(a, b);
    }
    /* The zero-argument entry has exactly one fixed sequence. */
    uint64_t expected = x4pm_kat();
    pm_bits_check("kat", 0, 0, X4PM_KAT_EXPECTED, expected);
    pm_bits_check("kat", 0, 0, expected, rs_x4pm_kat());
    _mm_setcsr(saved);
    printf("portable math bits: %u random cases per input function, %u window shapes, KAT %016llx PASS\n",
           PM_CASES, XRCP_WINDOWS + XRCP_LINUX_WINDOWS, (unsigned long long)expected);
}
#undef PM_CASES
#undef PM_COUNT

#undef x4pm_sin
#undef x4pm_cos
#undef x4pm_tan
#undef x4pm_sincos
#undef x4pm_asin
#undef x4pm_acos
#undef x4pm_atan
#undef x4pm_atan2
#undef x4pm_exp
#undef x4pm_exp2
#undef x4pm_expm1
#undef x4pm_log
#undef x4pm_log2
#undef x4pm_log10
#undef x4pm_log1p
#undef x4pm_pow
#undef x4pm_fmod
#undef x4pm_hypot
#undef x4pm_cbrt
#undef x4pm_sinh
#undef x4pm_cosh
#undef x4pm_tanh
#undef x4pm_sinf
#undef x4pm_cosf
#undef x4pm_tanf
#undef x4pm_sincosf
#undef x4pm_asinf
#undef x4pm_acosf
#undef x4pm_atanf
#undef x4pm_atan2f
#undef x4pm_expf
#undef x4pm_exp2f
#undef x4pm_expm1f
#undef x4pm_logf
#undef x4pm_log2f
#undef x4pm_log10f
#undef x4pm_log1pf
#undef x4pm_powf
#undef x4pm_fmodf
#undef x4pm_hypotf
#undef x4pm_cbrtf
#undef x4pm_sinhf
#undef x4pm_coshf
#undef x4pm_tanhf
#undef x4pm_kat
#undef x4pd_parse64
#undef x4pd_parse32
#undef x4pd_fast

/* Restore the library selector for the rest of the gate tests. */
#define X4MP_RUST_PORTABLE_MATH 1
#undef X4_PORTABLE_MATH_H
#undef X4_PORTABLE_DECIMAL_H
#undef X4_EXACT_RECIPROCAL_FUNCTIONS_H
#include "../portable_math/portable_math.h"
#include "../portable_math/portable_decimal.h"
#include "../portable_math/exact_reciprocal_emit.h"

#ifndef PM_BITS_EMBEDDED
int main(void) {
    test_portable_math_bits();
    return 0;
}
#endif

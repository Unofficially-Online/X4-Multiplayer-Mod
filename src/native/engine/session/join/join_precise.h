/* Join precise: the join save is written and read at full precision, so a joiner starts from exact numbers.
 * X4 saves six significant digits and parses them back inexactly, so saved times came back rounded.
 * During the join save X4 writes 17 digits; during the joiner's load long numbers are read exactly.
 * Turn on: native_gate_join_precise, a join default: on in every play session with joinable slots.
 * Limits: two parser calls that cross a cache line stay native. The Linux gate does not take part.
 * History: docs/native/history/join_precise.md */

#ifndef X4MP_RUST_JOIN_PRECISE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * While the join save runs, the save's number conversions (double and float) go through one thunk slot.
 * They write 17 significant digits, which name every double uniquely. In every save of ours, precise or not, the
 * same slot writes a number that is none (infinite, or not a number) as 0: X4's formatter would throw and end X4.
 * From the load to the admission the parser's calls go through another slot: a string of 16 or more digits is
 * read exactly, every shorter one by X4's own parser. Each call is taken by swapping its rel32. */

/* Entry points.
 *   join_fmt_stand(), join_fmt_restore()         core/gate: the session's start and its end
 *   join_fmt_install(), join_fmt_leave()         session/join/join.h, around every save of ours
 *   join_parse_install(), join_parse_restore()   session/join/join.h, from the joiner's load to its admission
 *   join_fmt_hook(out, value, precision)         called by X4 through thunk slot JOIN_FMT_THUNK: a number
 *                                                to text
 *   join_parse_hook(text, ..., otherwise)        called by X4 through thunk slot JOIN_PARSE_THUNK: text to a
 *                                                number, `otherwise` for a text that is none
 *   join_precise_take(...), join_precise_give(...)   session/join/join_sref.h too: redirect a list of calls
 *   join_precise_on                              session/join/join_lua.h gate.join_precise(on) */

/* Switches and status (join defaults: tools/dev/native_gate_join_overlays.py precise_sets).
 *   native_gate_join_precise   on with joinable slots; package version 13 for the parse side
 *   Status: the JOIN status field precise= (session/join/join.h). */

#include "session/join/join_precise/c_shared.h"

/* ---- Writing 17 digits ---- */

/* The precision argument that makes the conversion write 17 significant digits of v (finite, not 0). */
static unsigned join_fmt_precision(double v) {
    const double a = fabs(v);
    if (a < 1.0) {
        return 16u;
    }
    const int d = (int)floor(log10(a));
    return d >= 16 ? 0u : (unsigned)(16 - d);
}
#include "session/join/join_precise/c_kept_fmt.h"

/* ---- Reading exactly ---- */

/* A decimal string's significant digits (up to 32) and its decimal exponent (value = 0.d1d2.. x 10^exp);
 * 0: not a plain decimal. */
static int join_precise_digits(const char *s, char *digits, unsigned *n, int *exp10) {
    unsigned k = 0;
    int point = -1, lead = 1, e = 0, before = 0;
    const char *p = s;
    if (*p == '-' || *p == '+') {
        ++p;
    }
    for (;; ++p) {
        if (*p == '.') {
            if (point >= 0) {
                return 0;
            }
            point = 0;
            continue;
        }
        if (*p < '0' || *p > '9') {
            break;
        }
        if (lead && *p == '0') {
            if (point >= 0) {
                --e;
            }
            continue;
        }
        lead = 0;
        if (point < 0) {
            ++before;
        }
        if (k < 32u) {
            digits[k++] = *p;
        }
    }
    if (lead) {
        return 0; /* zero: the native parser */
    }
    if (*p == 'e' || *p == 'E') {
        int sign = 1, x = 0, any = 0;
        ++p;
        if (*p == '-' || *p == '+') {
            if (*p == '-') {
                sign = -1;
            }
            ++p;
        }
        for (; *p >= '0' && *p <= '9'; ++p) {
            x = x * 10 + (*p - '0');
            any = 1;
            if (x > 100000) {
                return 0;
            }
        }
        if (!any) {
            return 0;
        }
        e += sign * x;
    }
    if (*p && *p != ';' && *p != ' ') {
        return 0;
    }
    while (k > 1 && digits[k - 1] == '0') {
        --k;
    }
    *n = k;
    *exp10 = before + e;
    return 1;
}
/* Does v's 17-digit decimal form name these digits? */
static int join_precise_names(double v, const char *digits, unsigned n, int exp10) {
    char b[64], mine[32];
    unsigned k = 0;
    int e = 0;
    if (snprintf(b, sizeof(b), "%.16e", v) <= 0) {
        return 0;
    }
    const char *p = b;
    if (*p == '-') {
        ++p;
    }
    for (; *p && *p != 'e'; ++p) {
        if (*p >= '0' && *p <= '9' && k < 32u) {
            mine[k++] = *p;
        }
    }
    if (*p != 'e') {
        return 0;
    }
    e = atoi(p + 1) + 1;
    while (k > 1 && mine[k - 1] == '0') {
        --k;
    }
    return k == n && e == exp10 && !memcmp(mine, digits, n);
}
#include "session/join/join_precise/c_kept_parse.h"
#ifdef X4MP_RUST_SHELL_CHECK
#include "session/join/join_precise/rust_check.h"
#endif
#else
#include "session/join/join_precise/rust.h"
#endif

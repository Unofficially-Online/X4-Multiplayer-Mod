/* Join precise, kept C part: the number-to-text hook X4 calls through thunk slot JOIN_FMT_THUNK during a
 * save of ours (double and float callers, told apart by return address) and the stand-ins tests set. Included by
 * session/join/join_precise.h at this spot, and at the end of join_precise/rust.h. */

#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
extern void x4nones_asked(uint32_t call); /* rust determinism/attention/none_saved: counted, for its status row */
extern void x4nones_guard(uint32_t in, uint32_t open); /* the same: X4's calls that come to the hook, and that do not */
#endif
typedef void *(*join_fmt_fn)(void *, double, unsigned);
static void *join_fmt_native(void *out, double v, unsigned precision) {
    return ((join_fmt_fn)(void *)(X4P(JOIN_FMT_ENTRY)))(out, v, precision);
}
static void *(*join_fmt_next)(void *, double, unsigned) = join_fmt_native;   /* tests replace it */
typedef void *(*join_fmtf_fn)(void *, float, unsigned);
static void *join_fmtf_native(void *out, float v, unsigned precision) {
    return ((join_fmtf_fn)(void *)(X4P(JOIN_FMTF_ENTRY)))(out, v, precision);
}
static void *(*join_fmtf_next)(void *, float, unsigned) = join_fmtf_native;   /* tests replace it */
/* A float site's call (its return address the site + 5, the site taken). */
static int join_fmtf_caller(uintptr_t ret) {
    for (unsigned i = 0; i < JOIN_FMTF_SITES; i++) {
        if (join_fmtf_taken[i] && ret == (uintptr_t)X4P(join_fmtf_sites[i]) + 5u) {
            return 1;
        }
    }
    return 0;
}
/* A number that is none (infinite, or not a number) has no digits: X4's formatter throws at it, nobody catches
 * that, and every PC's X4 ends in the same save. It is written as 0 and counted. (READ in X4: it throws at an infinite
 * one only and writes 'nan' for the other, which says nothing either.) */
static double join_fmt_number(double v, uintptr_t ret) {
    if (isfinite(v)) {
        return v;
    }
    InterlockedExchange(&join_fmt_none_call, (LONG)(X4R(ret)));
    InterlockedIncrement64(&join_fmt_none);
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
    x4nones_asked((uint32_t)(X4R(ret)));
#endif
    return 0.0;
}
static __attribute__((noinline)) void *join_fmt_hook(void *out, double v, unsigned precision) {
    const uintptr_t ret = (uintptr_t)__builtin_return_address(0);
    const LONG several = join_fmt_several;
    if (!several) {
        InterlockedIncrement64(&join_fmt_calls);
    }
    /* a float site's call: the float is in the low lane */
    if (join_fmtf_caller(ret)) {
        float f;
        memcpy(&f, &v, sizeof(f));
        f = (float)join_fmt_number((double)f, ret);
        if (join_fmt_thread && (several || join_fmt_thread == GetCurrentThreadId()) && f != 0.0f) {
            precision = join_fmt_precision((double)f);
            if (!several) {
                InterlockedIncrement64(&join_fmtf_raised);
            }
        }
        return join_fmtf_next(out, f, precision);
    }
    v = join_fmt_number(v, ret);
    if (join_fmt_thread && (several || join_fmt_thread == GetCurrentThreadId()) && v != 0.0) {
        precision = join_fmt_precision(v);
        if (!several) {
            InterlockedIncrement64(&join_fmt_raised);
        }
    }
    return join_fmt_next(out, v, precision);
}

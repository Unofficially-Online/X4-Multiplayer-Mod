/* Field scan, part: the state, the helpers and the fault. */

/* ---- State ---- */

static int fsc_mode;
static volatile LONG fsc_fault;
static fsc_ctx_t fsc_ctxs[FSC_CTXS];
static fsc_native_fn fsc_native_test;
static volatile LONG64 fsc_full_whole, fsc_full_numbers, fsc_fines, fsc_fine_boxed, fsc_fine_marked;
static volatile LONG64 fsc_built, fsc_grids, fsc_flats, fsc_no_class, fsc_no_negative, fsc_no_geometry,
        fsc_no_field, fsc_no_many, fsc_no_full, fsc_bad_verdict, fsc_bad_chain, fsc_bad_counter,
        fsc_bad_frame, fsc_bad_position, fsc_contended, fsc_fault_index, fsc_fault_count;

/* ---- Helpers and the fault ---- */

static inline uint64_t fsc_step(uint64_t s) {
    s = s * FSC_A + FSC_C;
    return (s >> 30) | (s << 34);
}
static inline float fsc_f(const unsigned char *at) {
    float v;
    memcpy(&v, at, 4);
    return v;
}
/* The first function of each kind that made a fill's class unknown (its 9.00 RVA; 1: no object): a boundary's
 * "contains", a boundary's shape test, a tube's group test, a piece's shape test; a refused field's offset
 * function and its "near the arrival" one. For the status row. */
static volatile LONG fsc_odd[FSC_ODDS];
static void fsc_odd_note(unsigned kind, const void *function) {
    InterlockedCompareExchange(&fsc_odd[kind], function ? (LONG)X4R(function) : 1, 0);
}
#include "determinism/attention/field_scan/c_kept.h"
/* X4MP_FIELD_ENDS=0: every shape is a capsule around its axis, as before (geometry.h). */
static int fsc_ends_off;
static void fsc_reset(void) {
    char ends[4];
    fsc_ends_off = GetEnvironmentVariableA("X4MP_FIELD_ENDS", ends, sizeof(ends)) == 1 && ends[0] == '0';
    fsc_mode = FSC_OFF;
    fsc_fault = 0;
    for (unsigned i = 0; i < FSC_ODDS; i++) {
        fsc_odd[i] = 0;
    }
    fsc_shapes_free();
    memset(fsc_ctxs, 0, sizeof(fsc_ctxs));
    fsc_full_whole = fsc_full_numbers = fsc_fines = fsc_fine_boxed = fsc_fine_marked = 0;
    fsc_built = fsc_grids = fsc_flats = fsc_no_class = fsc_no_negative = fsc_no_geometry = fsc_no_field =
            fsc_no_many = fsc_no_full = 0;
    fsc_bad_verdict = fsc_bad_chain = fsc_bad_counter = fsc_bad_frame = fsc_bad_position = 0;
    fsc_contended = fsc_fault_index = fsc_fault_count = 0;
}
/* A counter over every thread's context (FSC_SUM, FSC_MAX: types.h). */
static uint64_t fsc_sum(size_t at, int highest) {
    uint64_t total = 0;
    for (unsigned i = 0; i < FSC_CTXS; i++) {
        const uint64_t v = *(const volatile uint64_t *)((const unsigned char *)&fsc_ctxs[i] + at);
        total = highest ? (v > total ? v : total) : total + v;
    }
    return total;
}
/* A difference: counted, and the skip is off for the rest of the session (the first one names the fault). */
static void fsc_fail(int why, volatile LONG64 *counter, uint32_t index, uint32_t count) {
    InterlockedIncrement64(counter);
    if (!InterlockedCompareExchange(&fsc_fault, why, 0)) {
        fsc_fault_index = index;
        fsc_fault_count = count;
    }
}

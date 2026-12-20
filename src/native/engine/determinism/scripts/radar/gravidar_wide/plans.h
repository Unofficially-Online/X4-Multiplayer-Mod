/* Gravidar wide, part: 'sort', the plans kept per sector entry. */

/* A sector entry's plan, kept by its index in the worker's vector: the zones' runtime IDs in address order,
 * their keys and classes, the permutation, the moved and unnamed counts. A sort whose runtime IDs and unsaved
 * keys are unchanged takes the kept permutation. Plans are used only while the identity table is sealed. */
#include "determinism/scripts/radar/gravidar_wide/c_shared_plans.h"
/* Parallel bit per plan: 1 if any zone in the plan is not WORLD_KEY_SAVED (keeps gwide_plan_t layout fixed). */
static uint8_t gwide_plan_unsaved[GWIDE_PLANS];
static void gwide_plan_flush(void) {
    memset(gwide_plans, 0, sizeof(gwide_plans));
    memset(gwide_plan_unsaved, 0, sizeof(gwide_plan_unsaved));
    gwide_plan_used = 0;
    ++gwide_plan_flushes;
}
/* 1: the kept plans may answer (the identity table is sealed and the one they were made with). The other
 * platform's gate has its own identity table without a seal generation: no plans there, every sort plans
 * every sector as before. */
static int gwide_plan_usable(void) {
#ifdef GWIDE_OWN_PLATFORM
    return 0;
#else
    if (!gwide_plan_on || !world_identity_sealed) {
        return 0;
    }
    const int64_t epoch = (int64_t)world_id_epoch, count = (int64_t)world_identity_count;
    const void *table = world_identities;
    if (!epoch) {
        return 0;
    }
    if (epoch != gwide_plan_epoch || count != gwide_plan_count || table != gwide_plan_table) {
        gwide_plan_flush();
        gwide_plan_epoch = epoch;
        gwide_plan_count = count;
        gwide_plan_table = table;
    }
    gwide_plan_generation =
            world_key_portable() ? world_identity_generation() + 1u : 0;   /* 0: no created keys at all */
    return 1;
#endif
}
#ifndef GWIDE_OWN_PLATFORM
static int gwide_gather_raw(const unsigned char *groups, unsigned n, uint64_t *out) {
    for (unsigned i = 0; i < n; i++) {
        const unsigned char *zone;
        memcpy(&zone, groups + (size_t)i * GWIDE_GROUP, 8);
        if (!zone) {
            return 0;
        }
        memcpy(&out[i], zone + X4_OFF_COMPONENT_RUNTIME_ID, 8);
        if (!out[i]) {
            return 0;
        }
    }
    return 1;
}
/* Through an opaque pointer: clang's __try covers faults only inside calls (as sample_read). */
#include "determinism/scripts/radar/gravidar_wide/c_shared_gather.h"
static int gwide_gather(const unsigned char *groups, unsigned n, uint64_t *out) {
    int ok = 0;
    __try {
        ok = gwide_gather_fn(groups, n, out);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION || GetExceptionCode() == EXCEPTION_GUARD_PAGE
                        ? EXCEPTION_EXECUTE_HANDLER
                        : EXCEPTION_CONTINUE_SEARCH) {
        ok = 0;
    }
    return ok;
}
#else
/* The other platform's gate: its guarded reads, a zone at a time (not compiled or run with the plans, 4 Dec).
 */
static int gwide_gather(const unsigned char *groups, unsigned n, uint64_t *out) {
    for (unsigned i = 0; i < n; i++) {
        const unsigned char *zone = NULL;
        if (!read_local(groups + (size_t)i * GWIDE_GROUP, &zone, 8) || !zone ||
            !read_local(zone + 8, &out[i], 8) || !out[i]) {
            return 0;
        }
    }
    return 1;
}
#endif
static uint64_t gwide_key_of(uint64_t runtime, unsigned *klass) {
    uint64_t key = gwide_key_test ? gwide_key_test(runtime, klass) : world_identity_key(runtime, klass);
    if (!key) {
        key = runtime;
        *klass = WORLD_KEY_NONE;
    }
    return key;
}

/* Shield state: a ship's stored shield as text, read without X4's lazy recharge getter, which writes.
 * X4 rewrites a shield to full the first time anybody reads it after its recharge ends, so a client
 * whose UI shows the bar changed the state alone. The census hashes what a read at the capture time
 * would leave: when full, value = maximum and time = 0. The actor reads call X4's getter first.
 * On in every session: native_gate_world_hash_shields = 'canonical', native_gate_shield_refresh = true.
 * History: docs/native/history/shield_state.md */

#ifndef X4MP_RUST_SHIELD_STATE /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   shield_state(object, out)            session/world_hash.h census, the gate's actor reads
 *   shield_state_at(object, out, &now)   the census in canonical form: the state a read at now leaves
 *   shield_full_at(...)                  also session/join/join_world.h and the Linux gate
 *   shield_refresh_native(object)        the gate's actor reads, with native_gate_shield_refresh
 *   shield_canonical_pins()              Lua gate.world_hash_shields: native_gate_world_hash_shields's arm
 * The Linux gate defines SHIELD_OWN_PLATFORM: it reads its own layout and shares shield_full_at.
 * The Lua methods are in determinism/physics/lua/shield_state_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_world_hash_shields   'canonical' (default): the census hashes the canonical form
 *   native_gate_shield_refresh       default on: the actor reads call X4's getter at a shared boundary */

/* ---- The refresh at a shared boundary ---- */

#ifndef SHIELD_OWN_PLATFORM
static uint64_t shield_refresh_calls, shield_refresh_failures;
static int shield_refresh_verified;
static int shield_refresh_native(unsigned char *object) {
    /* X4's getter writes only once the recharge is complete at this thread's clock: run it, then read. */
    if (!shield_refresh_verified) {
        if (!hash_ok(X4P(X4_RVA_DESTRUCTIBLE_GET_SHIELD_PERCENT), 210,
                     "08ccd11a0e4609d2eb0b02482402e3409ae84a14a40bd9887ce0d45edbefd243") ||
            !hash_ok(X4P(0x79ddb0), 376,
                     "3902e1ea32691f964ebafb2d5d930c34b96a6f4058ffe83de28df3cdc0504a21") ||
            !hash_ok(X4P(0x79ef60), 13, "de904b36971fcd4570eb1c8cc934d46ed992ced4fd26fd4e5376f63aaecbf17a")) {
            return 0;
        }
        shield_refresh_verified = 1;
    }
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    double time;
    if (!tls || !tls[0] || !read_local((unsigned char *)tls[0] + 0x300, &time, 8) || !isfinite(time) ||
        time < 0) {
        return 0;
    }
    typedef float (*percent_fn)(void *, double);
    float percent = ((percent_fn)(X4P(X4_RVA_DESTRUCTIBLE_GET_SHIELD_PERCENT)))(object, time);
    ++shield_refresh_calls;
    return isfinite(percent) && percent >= 0 && percent <= 100.0f;
}
#endif

/* ---- The canonical form ---- */

/* A shield as X4's getter would leave it at the capture time. The getters are reproduced: nothing of
 * X4 is called and nothing is written. The pins (the read, the three getters, the source's slots) are
 * checked when armed. */
static int shield_canonical;
static uint64_t shield_canonical_count;
#ifndef SHIELD_OWN_PLATFORM
static int shield_canonical_pins(void) {
    return hash_ok(X4P(0x79ddb0), 376, "3902e1ea32691f964ebafb2d5d930c34b96a6f4058ffe83de28df3cdc0504a21") &&
           hash_ok(X4P(0x7c5f0c), 0xc, "2738d3ac99f46d09b62acf72b99b177250fe443ca97dc813c315e045f0d2f369") &&
           hash_ok(X4P(0x790950), 0x34, "30fd22408fd8abc4111aa92c26be9f75678b662721c4bf92bff8d458a0e5d70c") &&
           hash_ok(X4P(0x790990), 0x11, "f276621c3747d4e3f9021682b677d9a8c760a339fd837aaabac595ba5cb48608") &&
           hash_ok(X4P(0x7909b0), 0x11, "30626c23cdd7e1d2278aeff331998995f66b7197da7053f9f9221e0cefa7fe81") &&
           hash_ok(X4P(0x791660), 0x6d, "5955d393a6f264f66f32072dc02e572385533b0b17fa0b92bb3262345d97e96a") &&
           hash_ok(X4P(0x7916d0), 0x6e, "e8bdf6b9e511c779121391c0bd0583732d451c8deac30af87b9c9a84ee1a9693") &&
           *(void **)(X4P(0x2b19708)) == (void *)(X4P(0x790950)) &&
           *(void **)(X4P(0x2b19710)) == (void *)(X4P(0x790990)) &&
           *(void **)(X4P(0x2b19718)) == (void *)(X4P(0x7909b0));
}
#endif
/* X4's test for a complete recharge at now, with the getters' arithmetic (float where they are float). */
static int shield_full_at(double value, double changed, double maximum, double delay, float rate,
                          float factor, uint64_t count, const float mods[3], double now, double *max_out) {
    const double max = (double)mods[0] * maximum;
    if (!(fabs(max) >= 1e-7)) {
        return 0;
    }
    /* Already full: the value is the maximum whatever the changed time; the first hit overwrites it. */
    if (fabs(value - max) < 1e-7) {
        *max_out = max;
        return 1;
    } /* false for a NaN value */
    if (!(fabs(value - max) >= 1e-7)) {
        return 0; /* NaN */
    }
    const double ready = changed + (count ? ((double)mods[1] * delay) / (double)(int64_t)count : 0.0);
    if (!(now > ready)) {
        return 0;
    }
    float per = rate;
    if (count) {
        per = per / (float)count;
    }
    per = per * factor * mods[2];
    if (!(fabsf(per) >= 9.99999975e-05f)) {
        return 0;
    }
    if (!(now >= (max - value) / (double)per + ready)) {
        return 0;
    }
    *max_out = max;
    return 1;
}

/* ---- The state as text ---- */

#ifndef SHIELD_OWN_PLATFORM
/* The reading time is an argument, not a static: the census may read beside the frame thread (perf/pipe_checks), whose
 * actor sample reads shields at the same time. NULL: the stored fields. */
static int shield_text_at(unsigned char *object, char out[192], const double *now);
static double shield_canonical_now;
static int shield_state(unsigned char *object, char out[192]) {
    return shield_text_at(object, out, NULL);
}
static int shield_state_at(unsigned char *object, char out[192], const double *now) {
    if (!now) {
        return shield_state(object, out);
    }
    unsigned char *group, *source;
    if (!sample_read(object + 0x290, &group, 8)) {
        return 0;
    }
    if (group && (!sample_read(group + 0x78, &source, 8) || source != group + 0x90)) {
        return 0;
    }
    return shield_text_at(object, out, now);
}
static int shield_text_at(unsigned char *object, char out[192], const double *now) {
    unsigned char *group, *source_group, *modifiers;
    void *source_vtable;
    uintptr_t begin, end;
    uint64_t value, changed, maximum, delay;
    uint32_t rate, factor, mods[3] = {0x3f800000, 0x3f800000, 0x3f800000};
    if (!sample_read(object + 0x290, &group, 8)) {
        return 0;
    }
    if (!group) {
        strcpy(out, "none");
        return 1;
    }
    if (!sample_read(group + 0x90, &source_vtable, 8) ||
        source_vtable != X4P(X4_RVA_SHIELD_RECHARGE_SOURCE_VTABLE) ||
        !sample_read(group + 0x98, &source_group, 8) || source_group != group ||
        !sample_read(group + 0x10, &begin, 8) || !sample_read(group + 0x18, &end, 8) || end < begin ||
        (end - begin) % 8 || (end - begin) / 8 > 4096 || !sample_read(group + 0x68, &value, 8) ||
        !sample_read(group + 0x70, &changed, 8) || !sample_read(group + 0x40, &maximum, 8) ||
        !sample_read(group + 0x48, &delay, 8) || !sample_read(group + 0x28, &rate, 4) ||
        !sample_read(group + 0x50, &factor, 4) || !sample_read(group + 0xa0, &modifiers, 8) ||
        (modifiers && !sample_read(modifiers + 0x18, mods, 12))) {
        return 0;
    }
    if (now) {
        double v, c, m, d, full;
        float r, f, fm[3];
        memcpy(&v, &value, 8);
        memcpy(&c, &changed, 8);
        memcpy(&m, &maximum, 8);
        memcpy(&d, &delay, 8);
        memcpy(&r, &rate, 4);
        memcpy(&f, &factor, 4);
        memcpy(fm, mods, 12);
        if (shield_full_at(v, c, m, d, r, f, (uint64_t)((end - begin) / 8), fm, *now, &full)) {
            uint64_t bits;
            memcpy(&bits, &full, 8);
            if (bits != value || changed) {
                ++shield_canonical_count; /* a rewrite (an already canonical full shield is not one) */
            }
            value = bits;
            changed = 0;
        }
    }
    snprintf(out, 192, "%016llx%016llx%016llx%016llx%08x%08x%016llx%u%08x%08x%08x", (unsigned long long)value,
             (unsigned long long)changed, (unsigned long long)maximum, (unsigned long long)delay, rate,
             factor, (unsigned long long)((end - begin) / 8), modifiers != NULL, mods[0], mods[1], mods[2]);
    return 1;
}
#endif
#else
#include "determinism/physics/shield_state/rust.h"
#endif

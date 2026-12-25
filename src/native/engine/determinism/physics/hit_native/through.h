/* Hit native, part: what stands behind a player's ship on a bullet's ray (X4MP_HIT_THROUGH: 0 off, the default |
 * 1 verify | 2 on).
 * The hole it closes: a player's ship's hit is blanked and the ray counts as a miss, so another ship behind it within
 * the same step's ray is not hit. A client on which the same ray just misses the player's ship hits that other ship:
 * one bullet more in one client's world. Mode 2 looks on behind a blanked hit: the same ray is cast once more, with
 * every player's ship left out, so the nearest other thing is hit on both clients, bit for bit the same.
 * What stays: the player's ship's own hit is the owner's claim, as before. Nothing changes for a ray that met no
 * player's ship, whatever the mode. A player alone: the same rule, for the same reason (their ship's hit is a claim
 * there too), so a bullet that met their ship can hit what stands within one step's flight behind it. Before, it hit
 * that only when it stood further away, in the bullet's next steps.
 * How a ship is left out: X4 hands every hit of a ray to its collector (XCastRayCollectorClosestHit, table slot 5),
 * which keeps the nearest and never shortens the ray. The slot points here while the mode is not 0; during the
 * second cast a hit on a player's ship is not handed on. X4's own code computes every number of every hit.
 * Verify (1): nothing of a result changes; every hit on something else is cast a second time that way and must be
 * the same result (_same / _differ), and a blanked one counts what mode 2 would have hit (_behind).
 * The mode is part of the simulation: every client of a session needs the same one, 0 or 1 against 2 is not. */

#define HITN_THROUGH_SLOT 0x2a2b340u /* +0x28 of the collector's table 0x2a2b318 */
#define HITN_RESULT 0x38u            /* a cast's result: point, normal, fraction, component, its part's node */

typedef void (*hitn_nearest_fn)(unsigned char *collector, const void *hit);
static unsigned hitn_through_mode;           /* read when the hits are armed */
static int hitn_through_installed;
static volatile LONG hitn_through_open;      /* the UI thread's second cast is running */
static uint64_t hitn_through_looked, hitn_through_behind, hitn_through_left_out, hitn_through_same,
        hitn_through_differ;

/* X4's collector gets a hit (any thread that casts a ray for the nearest hit). */
static void hitn_through_hit(unsigned char *collector, const void *hit) {
    const hitn_nearest_fn original = (hitn_nearest_fn)(X4P(HITN_NEAREST));
    if (hitn_through_open && GetCurrentThreadId() == ui_thread) {
        /* X4's own code names the hit's component: the hit goes into a result of its own first. */
        unsigned char one[0x40] __attribute__((aligned(16))) = {0};
        unsigned char *place = one, *result, *component;
        *(float *)(one + 0x20) = -1.0f;
        memcpy(&result, collector + 0x30, 8);
        memcpy(collector + 0x30, &place, 8);
        original(collector, hit);
        memcpy(collector + 0x30, &result, 8);
        memcpy(&component, one + 0x28, 8);
        if (component && hitn_slot_of(component)) {
            ++hitn_through_left_out;
            return;
        }
    }
    original(collector, hit);
}
/* The ray once more without the players' ships; out is a result block as UpdateFlight prepares it. */
static void hitn_through_cast(hitn_cast_fn original, void *system, unsigned char *out, const float *origin,
                              const float *ray, const hitn_cast_tail *tail) {
    memset(out, 0, HITN_RESULT);
    *(float *)(out + 0x20) = -1.0f;
    hitn_through_open = 1;
    original(system, out, origin, ray, HITN_TAIL(tail));
    hitn_through_open = 0;
}
static int hitn_through_met(const unsigned char *result) {
    return *(const float *)(result + 0x20) >= 0.0f && *(void *const *)(result + 0x28);
}
/* A hit on a player's ship was blanked in result (UI thread, inside UpdateFlight). */
static void hitn_through_blanked(hitn_cast_fn original, void *system, unsigned char *result, const float *origin,
                                 const float *ray, const hitn_cast_tail *tail) {
    unsigned char next[0x40] __attribute__((aligned(16)));
    if (!hitn_through_mode) {
        return;
    }
    hitn_through_cast(original, system, next, origin, ray, tail);
    ++hitn_through_looked;
    if (hitn_through_met(next)) {
        ++hitn_through_behind;
        if (hitn_through_mode == 2) {
            memcpy(result, next, HITN_RESULT);
        }
    }
}
/* Verify: a hit on anything else, cast again without the players' ships, is the same hit. */
static void hitn_through_verify(hitn_cast_fn original, void *system, const unsigned char *result,
                                const float *origin, const float *ray, const hitn_cast_tail *tail) {
    unsigned char next[0x40] __attribute__((aligned(16)));
    if (hitn_through_mode != 1) {
        return;
    }
    hitn_through_cast(original, system, next, origin, ray, tail);
    if (memcmp(result, next, 0x24) || memcmp(result + 0x28, next + 0x28, HITN_RESULT - 0x28)) { /* +0x24: unused */
        ++hitn_through_differ;
    } else {
        ++hitn_through_same;
    }
}

/* ---- The collector's slot: 8 bytes of X4's read-only data ---- */

static int hitn_through_swap(uintptr_t expected, uintptr_t value) {
    unsigned char from[8], to[8];
    memcpy(from, &expected, 8);
    memcpy(to, &value, 8);
    return x4_code_compare_and_swap(HITN_THROUGH_SLOT, from, to, 8);
}
/* 1: the mode needs nothing, or our function is in the slot. */
static int hitn_through_owned(void) {
    uintptr_t now = 0;
    return !hitn_through_installed ||
           (read_local(X4P(HITN_THROUGH_SLOT), &now, 8) && now == (uintptr_t)hitn_through_hit);
}
static int hitn_through_install(void) {
    char value[4];
    const DWORD got = GetEnvironmentVariableA("X4MP_HIT_THROUGH", value, sizeof(value));
    hitn_through_mode = got == 1 && (value[0] == '1' || value[0] == '2') ? (unsigned)(value[0] - '0') : 0;
    if (hitn_through_mode && !hitn_through_installed) {
        hitn_through_installed = hitn_through_swap((uintptr_t)(X4P(HITN_NEAREST)), (uintptr_t)hitn_through_hit);
    }
    return !hitn_through_mode || hitn_through_installed;
}
/* X4's pointer goes back; a value someone else wrote stays. A cast already inside our function returns through it. */
static int hitn_through_restore(void) {
    if (hitn_through_installed &&
        hitn_through_swap((uintptr_t)hitn_through_hit, (uintptr_t)(X4P(HITN_NEAREST)))) {
        hitn_through_installed = 0;
    }
    return !hitn_through_installed;
}

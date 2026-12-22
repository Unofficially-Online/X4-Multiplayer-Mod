/* Ship sound RNG on Native Linux ELF64 (611726 & 634655): the Linux twin of
 * presentation/ui/ship_sound.h (native_gate_ship_sound_rng).
 * Wraps the seven ship classes' sound-start vtable slot (+0x2448, slot 1161 -> 0x1173440) so ship
 * sound starts draw from a private word lockstep_seed("X4LSSDND", ++counter, 0, 0, 0, 0) instead of
 * the calling thread's simulation RNG word.
 *
 * Verified ELF64 611726 vtables (all delta 0 on 634655; target 0x1173440 delta +256 on 634655):
 *   Ship 0x3c74908, ShipExtraSmall 0x3d282a8, ShipSmall 0x3d21748, ShipMedium 0x3d23cd0,
 *   ShipLarge 0x3d41418, ShipExtraLarge 0x3d3ee90, SpaceSuit 0x3d2a830.
 * Stop reason 140 on slot tampering. Included by gate_linux.c only. */

#define LX_SS_TARGET_VA 0x1173440u
#define LX_SS_SLOT 0x2448u
#define LX_SS_VTABLES 7u
#define LX_SS_STOP_REASON 140u
#define LX_SS_DOMAIN 0x58344c5353444e44ULL /* "X4LSSDND" */

enum {
    LX_SS_OFF = 0,
    LX_SS_SPLIT = 1,
    LX_SS_OBSERVE = 2
};

typedef uintptr_t (*lx_ss_fn)(void *, void *, void *, uintptr_t);

static const uint32_t lx_ss_vtables[LX_SS_VTABLES] = {
        0x3c74908u, /* U::Ship */
        0x3d282a8u, /* U::ShipExtraSmall */
        0x3d21748u, /* U::ShipSmall */
        0x3d23cd0u, /* U::ShipMedium */
        0x3d41418u, /* U::ShipLarge */
        0x3d3ee90u, /* U::ShipExtraLarge */
        0x3d2a830u, /* U::SpaceSuit */
};

static const unsigned char lx_ss_head[12] = {
        0x41, 0x57, 0x41, 0x56, 0x49, 0x89, 0xd6, 0x41, 0x55, 0x41, 0x54, 0x49,
};

static int lx_ss_mode, lx_ss_installed, lx_ss_restored;
static unsigned char lx_ss_swapped[LX_SS_VTABLES];
static volatile LONG lx_ss_active;
static volatile LONG64 lx_ss_calls, lx_ss_drew, lx_ss_draws, lx_ss_unknown, lx_ss_foreign,
        lx_ss_counter, lx_ss_failures;
static uint64_t lx_ss_tick = UINT64_MAX, lx_ss_frame_calls, lx_ss_frame_drew, lx_ss_frame_draws;
static lx_ss_fn lx_ss_original_override; /* tests */
static const char *lx_ss_stage = "idle";

static int lx_ss_pins(void) {
    unsigned char head[sizeof(lx_ss_head)];
    if (!gate_read_local(LX(LX_SS_TARGET_VA), head, sizeof(head)) ||
        memcmp(head, lx_ss_head, sizeof(head))) {
        return 0;
    }
    void *target = LX(LX_SS_TARGET_VA);
    for (unsigned i = 0; i < LX_SS_VTABLES; i++) {
        void *slot = NULL;
        if (!gate_read_local(LX(lx_ss_vtables[i] + LX_SS_SLOT), &slot, 8)) {
            return 0;
        }
        if (slot != target && !(lx_ss_installed && lx_ss_swapped[i])) {
            return 0;
        }
    }
    return 1;
}

static int lx_ss_slot_swap(uint32_t slot_va, void *expected, void *value) {
    unsigned char *slot = LX(slot_va);
    uintptr_t page_base = (uintptr_t)slot & ~(uintptr_t)(GATE_PAGE - 1u);
    if (mprotect((void *)page_base, GATE_PAGE, PROT_READ | PROT_WRITE)) {
        return 0;
    }
    void *cur = expected;
    int ok = __atomic_compare_exchange_n((void **)slot, &cur, value, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
    mprotect((void *)page_base, GATE_PAGE, PROT_READ);
    return ok;
}

static uintptr_t lx_ss_run(lx_ss_fn original, uint64_t *rng, void *self, void *list, void *data,
                           uintptr_t flag) {
    InterlockedIncrement64(&lx_ss_calls);
    if (!rng || !InterlockedCompareExchange(&lx_ss_active, 0, 0)) {
        return original(self, list, data, flag);
    }
    int is_main = GetCurrentThreadId() == ui_thread;
    int split = lx_ss_mode == LX_SS_SPLIT;
    if (!is_main) {
        InterlockedIncrement64(&lx_ss_foreign);
    }
    uint64_t saved = *rng, seed = saved;
    if (split) {
        seed = lockstep_seed(LX_SS_DOMAIN, (uint64_t)InterlockedIncrement64(&lx_ss_counter), 0, 0, 0, 0);
        *rng = seed;
    }
    uintptr_t result = original(self, list, data, flag);
    uint64_t exit_word = *rng;
    if (split) {
        *rng = saved;
    }
    uint32_t draws = actor_all_steps(seed, exit_word);
    if (draws == UINT32_MAX) {
        InterlockedIncrement64(&lx_ss_unknown);
    } else if (draws) {
        InterlockedIncrement64(&lx_ss_drew);
        InterlockedAdd64(&lx_ss_draws, draws);
    }
    if (is_main) {
        if (lx_ss_tick != stats.issued) {
            lx_ss_tick = stats.issued;
            lx_ss_frame_calls = lx_ss_frame_drew = lx_ss_frame_draws = 0;
        }
        ++lx_ss_frame_calls;
        if (draws && draws != UINT32_MAX) {
            ++lx_ss_frame_drew;
            lx_ss_frame_draws += draws;
        }
    }
    return result;
}

static __attribute__((noinline)) uintptr_t lx_ss_wrapper(void *self, void *list, void *data,
                                                         uintptr_t flag) {
    lx_ss_fn orig = lx_ss_original_override ? lx_ss_original_override
                                            : (lx_ss_fn)(void *)LX(LX_SS_TARGET_VA);
    return lx_ss_run(orig, gate_tls_rng(gate_tls_self()), self, list, data, flag);
}

static int lx_ss_owned(void) {
    if (!lx_ss_installed) {
        return 1;
    }
    for (unsigned i = 0; i < LX_SS_VTABLES; i++) {
        void *cur = NULL;
        if (lx_ss_swapped[i] && (!gate_read_local(LX(lx_ss_vtables[i] + LX_SS_SLOT), &cur, 8) ||
                                 cur != (void *)lx_ss_wrapper)) {
            return 0;
        }
    }
    return 1;
}

static int lx_ss_unswap(void) {
    int all = 1;
    void *target = LX(LX_SS_TARGET_VA);
    for (unsigned i = 0; i < LX_SS_VTABLES; i++) {
        if (lx_ss_swapped[i]) {
            if (lx_ss_slot_swap(lx_ss_vtables[i] + LX_SS_SLOT, (void *)lx_ss_wrapper, target)) {
                lx_ss_swapped[i] = 0;
            } else {
                all = 0;
            }
        }
    }
    return all;
}

static int lx_ss_arm(int mode) {
    if (lx_ss_installed) {
        return stats.active && mode == lx_ss_mode;
    }
    if ((mode != LX_SS_SPLIT && mode != LX_SS_OBSERVE) || !stats.active || (boot_mode && boot_phase) ||
        stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!lx_ss_pins()) {
        lx_ss_stage = "pins";
        return 0;
    }
    lx_ss_calls = lx_ss_drew = lx_ss_draws = lx_ss_unknown = lx_ss_foreign = lx_ss_counter =
            lx_ss_failures = 0;
    lx_ss_tick = UINT64_MAX;
    lx_ss_frame_calls = lx_ss_frame_drew = lx_ss_frame_draws = 0;
    lx_ss_mode = mode;
    InterlockedExchange(&lx_ss_active, 1);
    lx_ss_installed = 1;
    void *target = LX(LX_SS_TARGET_VA);
    for (unsigned i = 0; i < LX_SS_VTABLES; i++) {
        if (!lx_ss_slot_swap(lx_ss_vtables[i] + LX_SS_SLOT, target, (void *)lx_ss_wrapper)) {
            InterlockedExchange(&lx_ss_active, 0);
            lx_ss_unswap();
            lx_ss_installed = 0;
            lx_ss_stage = "slot";
            return 0;
        }
        lx_ss_swapped[i] = 1;
    }
    lx_ss_restored = 0;
    lx_ss_stage = "armed";
    return 1;
}

static int lx_ss_check(void) {
    if (!lx_ss_installed) {
        return 1;
    }
    const char *why = !lx_ss_owned() ? "slot_changed" : !lx_ss_pins() ? "block_changed" : NULL;
    if (why) {
        lx_ss_stage = why;
        InterlockedIncrement64(&lx_ss_failures);
        return 0;
    }
    return 1;
}

static void lx_ss_restore(void) {
    InterlockedExchange(&lx_ss_active, 0);
    if (!lx_ss_installed) {
        return;
    }
    if (!lx_ss_unswap()) {
        return;
    }
    lx_ss_installed = 0;
    lx_ss_restored = 1;
}

static int lx_ss_status(char *out, size_t capacity) {
    int fresh = lx_ss_tick == stats.issued;
    int n = snprintf(
            out, capacity,
            "mode=%s installed=%d frame=%llu calls=%llu drew=%llu draws=%llu "
            "total_calls=%lld total_drew=%lld total_draws=%lld unknown=%lld foreign=%lld "
            "restored=%d stage=%s failures=%lld",
            lx_ss_mode == LX_SS_SPLIT ? "split" : lx_ss_mode == LX_SS_OBSERVE ? "observe" : "off",
            lx_ss_installed, (unsigned long long)(lx_ss_tick == UINT64_MAX ? 0 : lx_ss_tick),
            (unsigned long long)(fresh ? lx_ss_frame_calls : 0),
            (unsigned long long)(fresh ? lx_ss_frame_drew : 0),
            (unsigned long long)(fresh ? lx_ss_frame_draws : 0), (long long)lx_ss_calls,
            (long long)lx_ss_drew, (long long)lx_ss_draws, (long long)lx_ss_unknown,
            (long long)lx_ss_foreign, lx_ss_restored, lx_ss_stage, (long long)lx_ss_failures);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lua_ship_sound_rng(lua_State *L) {
    size_t len = 0;
    const char *s = p_lua_tolstring(L, 1, &len);
    int mode = (s && len == 5 && !memcmp(s, "split", 5))     ? LX_SS_SPLIT
               : (s && len == 7 && !memcmp(s, "observe", 7)) ? LX_SS_OBSERVE
                                                             : LX_SS_OFF;
    p_lua_pushnumber(L, accept_ui() && mode != LX_SS_OFF && lx_ss_arm(mode) ? 1 : 0);
    return 1;
}

static int lua_ship_sound_rng_status(lua_State *L) {
    char out[512];
    int n = accept_ui() ? lx_ss_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

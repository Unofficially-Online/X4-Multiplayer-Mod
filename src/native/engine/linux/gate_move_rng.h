/* Move RNG on Native Linux ELF64 (611726 & 634655): the Linux twin of determinism/random/move_rng.h
 * (native_gate_move_rng). Station people (U::NPC), signal leaks (U::SignalLeak), and players
 * (U::Player via gate_player_timer.h) run their Move on a keyed RNG word
 * lockstep_seed("X4LMOVER", tick, id, site, ordinal, klass) matching Windows bit-for-bit so
 * client-local rendering/proximity draws never shift the simulation RNG stream.
 * Included by gate_linux.c only, after gate_actor_all.h and before gate_player_timer.h. */

#define LX_MRNG_DOMAIN 0x58344c4d4f564552ULL /* "X4LMOVER" */
#define LX_MRNG_SITES 2u
#define LX_MRNG_KINDS 3u
#define LX_MRNG_PLAYER 2u
#define LX_MRNG_ROWS 65536u

#define LX_MRNG_NPC_SLOT_VA 0x3b3c0d0u  /* U::NPC 0x3b3ab78 + 0x1558 */
#define LX_MRNG_NPC_MOVE_VA 0x1473750u  /* U::NPC::Move (611726; delta +256 on 634655) */
#define LX_MRNG_LEAK_SLOT_VA 0x3d277b0u /* U::SignalLeak 0x3d26258 + 0x1558 */
#define LX_MRNG_LEAK_MOVE_VA 0x126b4a0u /* U::SignalLeak::Move (611726; delta +256 on 634655) */

typedef void (*lx_mrng_fn)(void *);
typedef struct {
    uint64_t tick, id, parent;
    uint32_t draws, site;
} lx_mrng_row_t;

static const struct {
    uint32_t slot_va, move_va;
    const char *name;
} lx_mrng_sites[LX_MRNG_SITES] = {
        {LX_MRNG_NPC_SLOT_VA, LX_MRNG_NPC_MOVE_VA, "npc"},
        {LX_MRNG_LEAK_SLOT_VA, LX_MRNG_LEAK_MOVE_VA, "leak"},
};

static int lx_mrng_installed, lx_mrng_restored;
static unsigned char lx_mrng_swapped[LX_MRNG_SITES];
static volatile LONG lx_mrng_active, lx_mrng_rows_on;
static volatile LONG64 lx_mrng_calls[LX_MRNG_KINDS], lx_mrng_drew[LX_MRNG_KINDS],
        lx_mrng_draws[LX_MRNG_KINDS], lx_mrng_unkeyed, lx_mrng_foreign, lx_mrng_unknown, lx_mrng_failures;
static uint64_t lx_mrng_tick = UINT64_MAX;
static uint32_t lx_mrng_ordinal[LX_MRNG_KINDS];
static lx_mrng_row_t *lx_mrng_ring;
static volatile LONG64 lx_mrng_row_cursor;
static lx_mrng_fn lx_mrng_original_override; /* tests */
static const char *lx_mrng_stage = "idle";

static void lx_mrng_npc(void *self);
static void lx_mrng_leak(void *self);
static void *lx_mrng_wrapper(unsigned site) {
    return site ? (void *)lx_mrng_leak : (void *)lx_mrng_npc;
}

static void lx_mrng_run(unsigned site, lx_mrng_fn original, uint64_t *rng, void *self, uint64_t fallback) {
    InterlockedIncrement64(&lx_mrng_calls[site]);
    if (!rng || !InterlockedCompareExchange(&lx_mrng_active, 0, 0) || !stats.active || boot_phase != 3 ||
        !stats.issued) {
        original(self);
        return;
    }
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&lx_mrng_foreign);
        original(self);
        return;
    }
    if (lx_mrng_tick != stats.issued) {
        lx_mrng_tick = stats.issued;
        memset(lx_mrng_ordinal, 0, sizeof(lx_mrng_ordinal));
    }
    uint64_t runtime = 0, id = 0, ordinal = 0;
    unsigned klass = 0;
    if (gate_read_local((unsigned char *)self + 8, &runtime, 8) && runtime) {
        id = world_identity_key(runtime, &klass);
    }
    if (!id && fallback) {
        id = fallback;
    }
    if (!id) {
        ordinal = ++lx_mrng_ordinal[site];
        InterlockedIncrement64(&lx_mrng_unkeyed);
    }
    const uint64_t saved = *rng;
    const uint64_t seed = lockstep_seed(LX_MRNG_DOMAIN, stats.issued, id, site, ordinal, klass);
    *rng = seed;
    original(self);
    const uint64_t exit_word = *rng;
    *rng = saved;
    const uint32_t draws = actor_all_steps(seed, exit_word);
    if (draws == UINT32_MAX) {
        InterlockedIncrement64(&lx_mrng_unknown);
    } else if (draws) {
        InterlockedIncrement64(&lx_mrng_drew[site]);
        InterlockedAdd64(&lx_mrng_draws[site], draws);
    }
    if (draws && lx_mrng_ring && InterlockedCompareExchange(&lx_mrng_rows_on, 0, 0)) {
        unsigned char *parent = NULL;
        uint64_t parent_runtime = 0, parent_id = 0;
        unsigned parent_class = 0;
        if (gate_read_local((unsigned char *)self + 0x70, &parent, 8) && parent &&
            gate_read_local(parent + 8, &parent_runtime, 8) && parent_runtime) {
            parent_id = world_identity_key(parent_runtime, &parent_class);
        }
        const LONG64 idx = InterlockedIncrement64(&lx_mrng_row_cursor) - 1;
        lx_mrng_ring[(uint64_t)idx % LX_MRNG_ROWS] =
                (lx_mrng_row_t){stats.issued, id, parent_id, draws, site};
    }
}

static __attribute__((noinline)) void lx_mrng_npc(void *self) {
    lx_mrng_run(0u,
                lx_mrng_original_override ? lx_mrng_original_override
                                          : (lx_mrng_fn)(void *)LX(LX_MRNG_NPC_MOVE_VA),
                actor_all_tls_rng(), self, 0u);
}

static __attribute__((noinline)) void lx_mrng_leak(void *self) {
    lx_mrng_run(1u,
                lx_mrng_original_override ? lx_mrng_original_override
                                          : (lx_mrng_fn)(void *)LX(LX_MRNG_LEAK_MOVE_VA),
                actor_all_tls_rng(), self, 0u);
}

/* Called by gate_player_timer.h (pt_run) for U::Player::Move in admitted steps. */
static void lx_mrng_player(lx_mrng_fn original, void *self, uint64_t fallback) {
    lx_mrng_run(LX_MRNG_PLAYER, original, actor_all_tls_rng(), self, fallback);
}

static int lx_mrng_pins(void) {
    for (unsigned i = 0; i < LX_MRNG_SITES; i++) {
        void *slot = NULL;
        if (!gate_read_local(LX(lx_mrng_sites[i].slot_va), &slot, 8)) {
            return 0;
        }
        if (slot != (void *)LX(lx_mrng_sites[i].move_va) && !(lx_mrng_installed && lx_mrng_swapped[i])) {
            return 0;
        }
    }
    return 1;
}

static int lx_mrng_owned(void) {
    if (!lx_mrng_installed) {
        return 1;
    }
    for (unsigned i = 0; i < LX_MRNG_SITES; i++) {
        void *slot = NULL;
        if (lx_mrng_swapped[i] && (!gate_read_local(LX(lx_mrng_sites[i].slot_va), &slot, 8) ||
                                   slot != lx_mrng_wrapper(i))) {
            return 0;
        }
    }
    return 1;
}

static int lx_mrng_unswap(void) {
    int all = 1;
    for (unsigned i = 0; i < LX_MRNG_SITES; i++) {
        if (lx_mrng_swapped[i]) {
            if (gate_data_swap64(LX(lx_mrng_sites[i].slot_va), (uint64_t)(uintptr_t)lx_mrng_wrapper(i),
                                 (uint64_t)(uintptr_t)LX(lx_mrng_sites[i].move_va))) {
                lx_mrng_swapped[i] = 0;
            } else {
                all = 0;
            }
        }
    }
    return all;
}

static void lx_mrng_restore(void) {
    InterlockedExchange(&lx_mrng_active, 0);
    InterlockedExchange(&lx_mrng_rows_on, 0);
    if (!lx_mrng_installed) {
        return;
    }
    if (lx_mrng_unswap()) {
        lx_mrng_installed = 0;
        lx_mrng_restored = 1;
        lx_mrng_stage = "restored";
    }
}

static int lx_mrng_arm(void) {
    if (lx_mrng_installed) {
        return stats.active != 0;
    }
    if (!stats.active || (boot_mode && boot_phase) || stats.issued || GetCurrentThreadId() != ui_thread) {
        lx_mrng_stage = "late";
        return 0;
    }
    if (!lx_mrng_pins()) {
        lx_mrng_stage = "pins";
        return 0;
    }
    memset((void *)lx_mrng_calls, 0, sizeof(lx_mrng_calls));
    memset((void *)lx_mrng_drew, 0, sizeof(lx_mrng_drew));
    memset((void *)lx_mrng_draws, 0, sizeof(lx_mrng_draws));
    lx_mrng_unkeyed = lx_mrng_foreign = lx_mrng_unknown = lx_mrng_failures = 0;
    lx_mrng_tick = UINT64_MAX;
    memset(lx_mrng_ordinal, 0, sizeof(lx_mrng_ordinal));
    lx_mrng_restored = 0;
    for (unsigned i = 0; i < LX_MRNG_SITES; i++) {
        if (!gate_data_swap64(LX(lx_mrng_sites[i].slot_va),
                              (uint64_t)(uintptr_t)LX(lx_mrng_sites[i].move_va),
                              (uint64_t)(uintptr_t)lx_mrng_wrapper(i))) {
            lx_mrng_unswap();
            lx_mrng_stage = "cas";
            return 0;
        }
        lx_mrng_swapped[i] = 1;
    }
    lx_mrng_installed = 1;
    InterlockedExchange(&lx_mrng_active, 1);
    lx_mrng_stage = "armed";
    return 1;
}

static int lx_mrng_status(char *out, size_t size) {
    int n = snprintf(
            out, size,
            "installed=%d restored=%d npc=%lld/%lld/%lld leak=%lld/%lld/%lld player=%lld/%lld/%lld "
            "unkeyed=%lld foreign=%lld unknown=%lld failures=%lld owned=%d stage=%s",
            lx_mrng_installed, lx_mrng_restored,
            (long long)InterlockedCompareExchange64(&lx_mrng_calls[0], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_drew[0], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_draws[0], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_calls[1], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_drew[1], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_draws[1], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_calls[2], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_drew[2], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_draws[2], 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_unkeyed, 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_foreign, 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_unknown, 0, 0),
            (long long)InterlockedCompareExchange64(&lx_mrng_failures, 0, 0),
            lx_mrng_owned(), lx_mrng_stage);
    return n > 0 && (size_t)n < size ? n : 0;
}

static int lua_move_rng(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && lx_mrng_arm() ? 1 : 0);
    return 1;
}

static int lua_move_rng_status(lua_State *L) {
    char out[768];
    int n = accept_ui() ? lx_mrng_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_move_rng_rows(lua_State *L) {
    int ok = 0;
    if (accept_ui() && lx_mrng_installed && !stats.issued) {
        if (!lx_mrng_ring) {
            lx_mrng_ring = (lx_mrng_row_t *)calloc(LX_MRNG_ROWS, sizeof(*lx_mrng_ring));
        }
        if (lx_mrng_ring) {
            lx_mrng_row_cursor = 0;
            InterlockedExchange(&lx_mrng_rows_on, 1);
            ok = 1;
        }
    }
    p_lua_pushnumber(L, ok);
    return 1;
}

static int lua_move_rng_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    if (!accept_ui() || !lx_mrng_ring || !isfinite(index) || index < 0.0 || floor(index) != index) {
        p_lua_pushnil(L);
        return 1;
    }
    uint64_t total = (uint64_t)InterlockedCompareExchange64(&lx_mrng_row_cursor, 0, 0);
    uint64_t idx = (uint64_t)index;
    if (idx >= total || (total > LX_MRNG_ROWS && idx < total - LX_MRNG_ROWS)) {
        p_lua_pushnil(L);
        return 1;
    }
    const lx_mrng_row_t r = lx_mrng_ring[idx % LX_MRNG_ROWS];
    static const char *const names[LX_MRNG_KINDS] = {"npc", "leak", "player"};
    char out[192];
    int n = snprintf(out, sizeof(out), "tick=%llu site=%s id=%016llx parent=%016llx draws=%u",
                     (unsigned long long)r.tick, r.site < LX_MRNG_KINDS ? names[r.site] : "?",
                     (unsigned long long)r.id, (unsigned long long)r.parent, r.draws);
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

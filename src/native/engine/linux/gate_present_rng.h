/* Present RNG on Native Linux ELF64 (611726 & 634655): the Linux twin of
 * determinism/random/present_rng.h (native_gate_present_rng).
 * Isolates both SpawnEffect (0x17976b0) and PlayerCombatCheck (0x136ffe0) off the simulation
 * thread's RNG word so client-dependent hull-hit effects and combat-music checks never shift
 * simulation RNG draws, and skips PlayerCombatCheck in music modes 4/5 when a created slot player
 * has no music pick yet (player+0x6988 == NULL).
 *
 * Verified ELF64 611726 sites (all mapped in build_table_linux.h for 634655):
 *   Entry 0 (SpawnEffect):       0x17976b0 (delta +256), 6-byte prologue inside aligned 16B line:
 *                                55 48 89 e5 41 57  (push rbp; mov rbp,rsp; push r15)
 *   Entry 1 (PlayerCombatCheck): 0x136ffe0 (delta +256), 9-byte prologue inside aligned 16B line:
 *                                41 57 31 d2 be 70 00 00 00  (push r15; xor edx,edx; mov esi,0x70)
 *   Music state pointer:         0x3df71d8 (delta 0); mode at *music_state; pick at player+0x6988.
 *
 * Stop reason 251 on entry tampering. Included by gate_linux.c only. */

#define LX_PRNG_STOP_REASON 251u
#define LX_PRNG_ENTRIES 2u
#define LX_PRNG_DOMAIN 0x58344c5052455345ULL /* "X4LPRESE" */
#define LX_PRNG_EFFECT_VA 0x17976b0u
#define LX_PRNG_COMBAT_VA 0x136ffe0u
#define LX_PRNG_MUSIC_STATE_VA 0x3df71d8u
#define LX_PRNG_MUSIC_PICK 0x6988u
#define LX_PRNG_EFFECT_KEYS 1024u
#define LX_PRNG_ROWS 8192u

typedef uint64_t (*lx_prng_effect_fn)(void *, void *, void *, void *, uint64_t, uint64_t, double, uint64_t);
typedef void (*lx_prng_combat_fn)(void *);

typedef struct {
    uint64_t tick, owner, first_shared;
    uint32_t site, ordinal, shared, local, kind, scope, swapped, found, draws;
} lx_prng_row_t;

static const struct {
    uint32_t va;
    unsigned head;
    const char *name;
    unsigned char bytes[9];
} lx_prng_entries[LX_PRNG_ENTRIES] = {
        {LX_PRNG_EFFECT_VA, 6u, "effect", {0x55, 0x48, 0x89, 0xe5, 0x41, 0x57, 0, 0, 0}},
        {LX_PRNG_COMBAT_VA, 9u, "combat", {0x41, 0x57, 0x31, 0xd2, 0xbe, 0x70, 0x00, 0x00, 0x00}},
};

static int lx_prng_installed;
static unsigned lx_prng_on, lx_prng_swap = 3u;
static unsigned char *lx_prng_page;
static unsigned char lx_prng_patched[LX_PRNG_ENTRIES][9];
static const char *lx_prng_why = "-", *lx_prng_check_why = "-";
static volatile LONG64 lx_prng_failures, lx_prng_foreign, lx_prng_unpicked;
static uint64_t lx_prng_calls[LX_PRNG_ENTRIES], lx_prng_drew[LX_PRNG_ENTRIES],
        lx_prng_draws[LX_PRNG_ENTRIES], lx_prng_counter;
static uint64_t *(*lx_prng_word_test)(void);
static int (*lx_prng_unpicked_test)(void *);
static lx_prng_effect_fn lx_prng_effect_original_test;
static lx_prng_combat_fn lx_prng_combat_original_test;

static struct {
    uint32_t site;
    uint64_t owner;
    uint32_t count;
} lx_prng_effect_keys[LX_PRNG_EFFECT_KEYS];
static unsigned lx_prng_effect_key_count;
static uint64_t lx_prng_effect_tick = UINT64_MAX, lx_prng_effect_overflow;

static lx_prng_row_t lx_prng_rows_ring[LX_PRNG_ROWS];
static volatile LONG64 lx_prng_rows;
static uint64_t lx_prng_trace_first = 1, lx_prng_trace_last = 0;
static uint64_t lx_prng_ids_shared, lx_prng_ids_local;

static int lx_prng_live(void) {
    return lx_prng_installed && stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread;
}

static uint64_t lx_prng_private(void) {
    return lockstep_seed(LX_PRNG_DOMAIN, ++lx_prng_counter, 0, 0, 0, 0);
}

static uint64_t lx_prng_effect_owner(uint64_t argument) {
    uint64_t runtime = 0;
    unsigned klass = WORLD_KEY_NONE;
    if (argument < 0x10000u || argument >= 0x800000000000ull ||
        !gate_read_local((const void *)(uintptr_t)(argument + 8), &runtime, 8) || !runtime) {
        return 0;
    }
    return world_identity_key(runtime, &klass);
}

static uint32_t lx_prng_effect_ordinal(uint32_t site, uint64_t owner) {
    if (lx_prng_effect_tick != stats.issued) {
        lx_prng_effect_tick = stats.issued;
        lx_prng_effect_key_count = 0;
    }
    for (unsigned i = 0; i < lx_prng_effect_key_count; i++) {
        if (lx_prng_effect_keys[i].site == site && lx_prng_effect_keys[i].owner == owner) {
            return lx_prng_effect_keys[i].count++;
        }
    }
    if (lx_prng_effect_key_count == LX_PRNG_EFFECT_KEYS) {
        ++lx_prng_effect_overflow;
        return 0x80000000u | lx_prng_effect_key_count;
    }
    lx_prng_effect_keys[lx_prng_effect_key_count].site = site;
    lx_prng_effect_keys[lx_prng_effect_key_count].owner = owner;
    lx_prng_effect_keys[lx_prng_effect_key_count].count = 1;
    ++lx_prng_effect_key_count;
    return 0;
}

static uint64_t *lx_prng_word(void) {
    return lx_prng_word_test ? lx_prng_word_test() : gate_tls_rng(gate_tls_self());
}

static uint64_t *lx_prng_enter_with(unsigned which, uint64_t seed, uint64_t *saved) {
    if (!lx_prng_live()) {
        if (GetCurrentThreadId() != ui_thread) {
            InterlockedIncrement64(&lx_prng_foreign);
        }
        return NULL;
    }
    uint64_t *word = lx_prng_word();
    if (!word) {
        return NULL;
    }
    ++lx_prng_calls[which];
    *saved = *word;
    *word = seed;
    return word;
}

static void lx_prng_leave(unsigned which, uint64_t *word, uint64_t saved, uint64_t seed) {
    uint64_t exit_word = *word;
    *word = saved;
    if (exit_word != seed) {
        ++lx_prng_drew[which];
        uint32_t steps = actor_all_steps(seed, exit_word);
        if (steps != UINT32_MAX) {
            lx_prng_draws[which] += steps;
        }
    }
}

static void lx_prng_row_add(lx_prng_row_t row) {
    LONG64 at = InterlockedIncrement64(&lx_prng_rows) - 1;
    lx_prng_rows_ring[(uint64_t)at % LX_PRNG_ROWS] = row;
}

static uint32_t lx_prng_site_of(uintptr_t back) {
    if (!image || back < (uintptr_t)image) {
        return 0u;
    }
    size_t rva = X4R((void *)back);
    return rva < 0x3000000u ? (uint32_t)rva : 0u;
}

static __attribute__((noinline)) uint64_t lx_prng_effect(void *a1, void *a2, void *a3, void *a4,
                                                         uint64_t a5, uint64_t a6, double time,
                                                         uint64_t a7) {
    lx_prng_effect_fn orig = lx_prng_effect_original_test
                                     ? lx_prng_effect_original_test
                                     : (lx_prng_effect_fn)(void *)(lx_prng_page + 0x40);
    int live = lx_prng_live();
    unsigned scope = live ? lx_nlh_scope() : 0u;
    if (!live && GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&lx_prng_foreign);
    }
    int traced = live && stats.issued >= lx_prng_trace_first && stats.issued <= lx_prng_trace_last;
    uintptr_t back = (uintptr_t)__builtin_return_address(0);
    if ((lx_prng_swap & 1u) && live && scope == 0u) {
        uint64_t saved = 0;
        uint32_t site = lx_prng_site_of(back);
        uint64_t owner = lx_prng_effect_owner(a7);
        uint32_t ordinal = lx_prng_effect_ordinal(site, owner);
        uint64_t seed = lockstep_seed(LX_PRNG_DOMAIN, stats.issued, site, owner, ordinal, 1);
        uint64_t *word = lx_prng_enter_with(0, seed, &saved);
        if (word) {
            uint64_t result = orig(a1, a2, a3, a4, a5, a6, time, a7);
            uint64_t exit_word = *word;
            lx_prng_leave(0, word, saved, seed);
            if (traced) {
                uint32_t steps = exit_word == seed ? 0u : actor_all_steps(seed, exit_word);
                lx_prng_row_add((lx_prng_row_t){stats.issued, owner, 0, site, ordinal, 0, 0, 1, scope, 1,
                                                (uint32_t)saved, steps});
            }
            return result;
        }
    }
    if (!traced) {
        return orig(a1, a2, a3, a4, a5, a6, time, a7);
    }
    uint64_t *word = lx_prng_word();
    uint64_t found = word ? *word : 0;
    uint64_t result = orig(a1, a2, a3, a4, a5, a6, time, a7);
    uint64_t exit_word = word ? *word : 0;
    uint32_t steps = exit_word == found ? 0u : actor_all_steps(found, exit_word);
    lx_prng_row_add((lx_prng_row_t){stats.issued, lx_prng_effect_owner(a7), 0, lx_prng_site_of(back), 0, 0,
                                    0, 1, scope, 0, (uint32_t)found, steps});
    return result;
}

static int lx_prng_combat_unpicked(void *player) {
    if (lx_prng_unpicked_test) {
        return lx_prng_unpicked_test(player);
    }
    uint64_t state = 0, pick = 1;
    int32_t mode = 0;
    if (!player || !gate_read_local(LX(LX_PRNG_MUSIC_STATE_VA), &state, 8) || !state ||
        !gate_read_local((const void *)(uintptr_t)state, &mode, 4)) {
        return 0;
    }
    if ((uint32_t)(mode - 4) > 1u) {
        return 0;
    }
    return gate_read_local((const unsigned char *)player + LX_PRNG_MUSIC_PICK, &pick, 8) && !pick;
}

static __attribute__((noinline)) void lx_prng_combat(void *player) {
    lx_prng_combat_fn orig = lx_prng_combat_original_test
                                     ? lx_prng_combat_original_test
                                     : (lx_prng_combat_fn)(void *)(lx_prng_page + 0x80);
    if (lx_prng_combat_unpicked(player)) {
        InterlockedIncrement64(&lx_prng_unpicked);
        return;
    }
    uint64_t saved = 0, seed = 0;
    uint64_t *word = NULL;
    if ((lx_prng_swap & 2u) && lx_prng_live()) {
        seed = lx_prng_private();
        word = lx_prng_enter_with(1, seed, &saved);
    } else if (!lx_prng_live() && GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&lx_prng_foreign);
    }
    if (!word) {
        orig(player);
        return;
    }
    orig(player);
    lx_prng_leave(1, word, saved, seed);
}

static int lx_prng_swap_entry(unsigned idx, const unsigned char *expected, const unsigned char *desired) {
    unsigned char cur[16], want[16];
    uint32_t va = lx_prng_entries[idx].va;
    unsigned head = lx_prng_entries[idx].head;
    if (!gate_read_local(LX(va), cur, 16) || memcmp(cur, expected, head)) {
        return 0;
    }
    memcpy(want, cur, 16);
    memcpy(want, desired, head);
    unsigned __int128 e, v;
    memcpy(&e, cur, 16);
    memcpy(&v, want, 16);
    return gate_code_swap128(LX(va), e, v);
}

static int lx_prng_pins(void) {
    for (unsigned i = 0; i < LX_PRNG_ENTRIES; i++) {
        unsigned char got[9];
        if (!gate_read_local(LX(lx_prng_entries[i].va), got, lx_prng_entries[i].head) ||
            memcmp(got, lx_prng_entries[i].bytes, lx_prng_entries[i].head)) {
            return 0;
        }
    }
    return 1;
}

static void lx_prng_restore(void) {
    if (!lx_prng_installed) {
        return;
    }
    int ok = 1;
    for (unsigned i = 0; i < LX_PRNG_ENTRIES; i++) {
        if (lx_prng_on & (1u << i)) {
            if (lx_prng_swap_entry(i, lx_prng_patched[i], lx_prng_entries[i].bytes)) {
                lx_prng_on &= ~(1u << i);
            } else {
                ok = 0;
            }
        }
    }
    if (ok) {
        lx_prng_installed = 0;
    } else {
        lx_prng_why = "restore";
    }
}

static int lx_prng_arm_mode(unsigned swap_mask) {
    if (lx_prng_installed) {
        return stats.active && lx_prng_swap == swap_mask;
    }
    if (swap_mask > 3u || !stats.active || (boot_mode && boot_phase) || stats.issued ||
        GetCurrentThreadId() != ui_thread) {
        lx_prng_why = "late";
        return 0;
    }
    if (!lx_prng_pins()) {
        lx_prng_why = "pins";
        return 0;
    }
    if (!lx_prng_page) {
        lx_prng_page = gate_near_page(LX(LX_PRNG_EFFECT_VA));
    }
    if (!lx_prng_page) {
        lx_prng_why = "page";
        return 0;
    }
    intptr_t rel[LX_PRNG_ENTRIES];
    for (unsigned i = 0; i < LX_PRNG_ENTRIES; i++) {
        rel[i] = (intptr_t)(lx_prng_page + 0x20u * i) - (intptr_t)(LX(lx_prng_entries[i].va) + 5);
        if (rel[i] != (intptr_t)(int32_t)rel[i]) {
            lx_prng_why = "page";
            return 0;
        }
    }
    if (mprotect(lx_prng_page, GATE_PAGE, PROT_READ | PROT_WRITE)) {
        lx_prng_why = "page";
        return 0;
    }
    memset(lx_prng_page, 0xcc, GATE_PAGE);
    static const unsigned char jmp_abs[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *handlers[LX_PRNG_ENTRIES] = {(void *)lx_prng_effect, (void *)lx_prng_combat};
    for (unsigned i = 0; i < LX_PRNG_ENTRIES; i++) {
        /* Stub at +0x20*i: jmp [rip+0] -> handler */
        memcpy(lx_prng_page + 0x20u * i, jmp_abs, 6);
        memcpy(lx_prng_page + 0x20u * i + 6, &handlers[i], 8);
        /* Trampoline at +0x40 + 0x40*i: head bytes + jmp [rip+0] -> LX(va + head) */
        unsigned head = lx_prng_entries[i].head;
        unsigned char *tramp = lx_prng_page + 0x40u + 0x40u * i;
        void *resume = LX(lx_prng_entries[i].va + head);
        memcpy(tramp, lx_prng_entries[i].bytes, head);
        memcpy(tramp + head, jmp_abs, 6);
        memcpy(tramp + head + 6, &resume, 8);
    }
    if (mprotect(lx_prng_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        lx_prng_why = "page";
        return 0;
    }
    memset(lx_prng_calls, 0, sizeof(lx_prng_calls));
    memset(lx_prng_drew, 0, sizeof(lx_prng_drew));
    memset(lx_prng_draws, 0, sizeof(lx_prng_draws));
    lx_prng_counter = lx_prng_effect_overflow = lx_prng_ids_shared = lx_prng_ids_local = 0;
    lx_prng_effect_tick = UINT64_MAX;
    lx_prng_effect_key_count = 0;
    lx_prng_failures = lx_prng_foreign = lx_prng_unpicked = lx_prng_rows = 0;
    lx_prng_swap = swap_mask;
    lx_prng_on = 0;
    lx_prng_installed = 1;
    for (unsigned i = 0; i < LX_PRNG_ENTRIES; i++) {
        int32_t r32 = (int32_t)rel[i];
        memset(lx_prng_patched[i], 0x90, sizeof(lx_prng_patched[i]));
        lx_prng_patched[i][0] = 0xe9;
        memcpy(lx_prng_patched[i] + 1, &r32, 4);
        if (lx_prng_entries[i].head == 9u) {
            static const unsigned char nop4[4] = {0x0f, 0x1f, 0x40, 0x00};
            memcpy(lx_prng_patched[i] + 5, nop4, 4);
        }
        if (!lx_prng_swap_entry(i, lx_prng_entries[i].bytes, lx_prng_patched[i])) {
            lx_prng_restore();
            lx_prng_why = "entry";
            return 0;
        }
        lx_prng_on |= 1u << i;
    }
    lx_prng_why = "-";
    lx_prng_check_why = "-";
    return 1;
}

static int lx_prng_check(void) {
    if (!lx_prng_installed) {
        return 1;
    }
    for (unsigned i = 0; i < LX_PRNG_ENTRIES; i++) {
        unsigned char cur[9];
        if (!gate_read_local(LX(lx_prng_entries[i].va), cur, lx_prng_entries[i].head) ||
            memcmp(cur, lx_prng_patched[i], lx_prng_entries[i].head)) {
            lx_prng_check_why = "entry_lost";
            return 0;
        }
    }
    return 1;
}

static int lx_prng_row_text(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&lx_prng_rows, 0, 0);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)LX_PRNG_ROWS && index < (uint64_t)(count - (LONG64)LX_PRNG_ROWS)) {
        int n = snprintf(out, cap, "index=%llu evicted=1", (unsigned long long)index);
        return n > 0 && (size_t)n < cap ? n : 0;
    }
    lx_prng_row_t r = lx_prng_rows_ring[index % LX_PRNG_ROWS];
    int n = snprintf(
            out, cap,
            "index=%llu tick=%llu site=%x owner=%016llx ordinal=%u shared=%u local=%u "
            "first_shared=%llx kind=%u scope=%u swapped=%u found=%08x draws=%u",
            (unsigned long long)index, (unsigned long long)r.tick, r.site, (unsigned long long)r.owner,
            r.ordinal, r.shared, r.local, (unsigned long long)r.first_shared, r.kind, r.scope, r.swapped,
            r.found, r.draws);
    return n > 0 && (size_t)n < cap ? n : 0;
}

static int lx_prng_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "installed=%d on=%u swap=%u effect=%llu/%llu/%llu combat=%llu/%llu/%llu "
            "foreign=%lld failures=%lld why=%s check=%s overflow=%llu ids=%llu/%llu rows=%lld unpicked=%lld",
            lx_prng_installed, lx_prng_on, lx_prng_swap, (unsigned long long)lx_prng_calls[0],
            (unsigned long long)lx_prng_drew[0], (unsigned long long)lx_prng_draws[0],
            (unsigned long long)lx_prng_calls[1], (unsigned long long)lx_prng_drew[1],
            (unsigned long long)lx_prng_draws[1], (long long)lx_prng_foreign, (long long)lx_prng_failures,
            lx_prng_why, lx_prng_check_why, (unsigned long long)lx_prng_effect_overflow,
            (unsigned long long)lx_prng_ids_shared, (unsigned long long)lx_prng_ids_local,
            (long long)lx_prng_rows, (long long)lx_prng_unpicked);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

static int lua_present_rng(lua_State *L) {
    size_t len = 0;
    const char *s = p_lua_tolstring(L, 1, &len);
    unsigned mask = 3u;
    if (s && len) {
        if (len == 6 && !memcmp(s, "effect", 6)) {
            mask = 1u;
        } else if (len == 6 && !memcmp(s, "combat", 6)) {
            mask = 2u;
        } else if (len == 5 && !memcmp(s, "hooks", 5)) {
            mask = 0u;
        } else {
            p_lua_pushnumber(L, 0);
            return 1;
        }
    }
    p_lua_pushnumber(L, accept_ui() && lx_prng_arm_mode(mask) ? 1 : 0);
    return 1;
}

static int lua_present_rng_status(lua_State *L) {
    char out[512];
    int n = accept_ui() ? lx_prng_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_present_rng_row(lua_State *L) {
    double idx = p_lua_tonumber(L, 1);
    char out[512];
    int n = accept_ui() && isfinite(idx) && idx >= 0.0 && floor(idx) == idx
                    ? lx_prng_row_text((uint64_t)idx, out, sizeof(out))
                    : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

static int lua_present_rng_trace(lua_State *L) {
    double first = p_lua_tonumber(L, 1), last = p_lua_tonumber(L, 2);
    int ok = accept_ui() && isfinite(first) && isfinite(last) && first >= 1.0 && last >= first &&
             floor(first) == first && floor(last) == last;
    if (ok) {
        lx_prng_trace_first = (uint64_t)first;
        lx_prng_trace_last = (uint64_t)last;
    }
    p_lua_pushnumber(L, ok ? 1 : 0);
    return 1;
}

/* Parallel pathing, part: the patch, original-byte view, pins, arm, check. */

/* ---- The patch ---- */

static int ppar_disp_fits(unsigned site_end, const unsigned char *target) {
    intptr_t d = (intptr_t)target - (intptr_t)(X4P(site_end));
    return d >= INT32_MIN && d <= INT32_MAX;
}
static unsigned char *ppar_page_near(void) {
    uintptr_t at = (uintptr_t)(X4P(PPAR_WAIT_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, PPAR_PAGE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            if (ppar_disp_fits(PPAR_WAIT_SITE + 6, p)) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int ppar_swap8(unsigned site, uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(site), 8, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    uint64_t actual = (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)(X4P(site)), (LONG64)value,
                                                             (LONG64)expected);
    VirtualProtect(X4P(site), 8, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(site), 8);
    return actual == expected;
}

/* ---- Original-byte view (core/gate.c fp_patch_view) ---- */

static int ppar_overlaps(const void *source, size_t bytes) {
    if (!ppar_wait_installed || !image || !source || !bytes) {
        return 0;
    }
    const unsigned char *p = source;
    return p < X4P(PPAR_WAIT_WORD) + 8 && p + bytes > X4P(PPAR_WAIT_WORD);
}
static void ppar_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!ppar_overlaps(source, bytes)) {
        return;
    }
    const unsigned char *p = source, *at = X4P(PPAR_WAIT_WORD),
                        *ours = (const unsigned char *)&ppar_wait_patched,
                        *original = (const unsigned char *)&ppar_wait_original;
    size_t lo = at < p ? (size_t)(p - at) : 0, hi = at + 8 > p + bytes ? (size_t)(p + bytes - at) : 8;
    unsigned char *c = (unsigned char *)copy + (at + lo - p);
    if (!memcmp(c, ours + lo, hi - lo)) {
        memcpy(c, original + lo, hi - lo);
    }
}

/* ---- Pins, check, restore, arm ---- */

static int ppar_pins(void) {
    return hash_ok(X4P(0xeae9b2), 0x21,
                   "c56392f7c8b27f2f94479e34db12b5e44b6be120226d3791e9c847c59daa34ff") && /* the barrier wait */
           hash_ok(X4P(X4_RVA_PATHING_MANAGER_UPDATE_BATCH), 0xb0,
                   "b83d2ecd5752c4ae0de3a7e250064a720a983b3bd427bc530baeceaba558922f") && /* UpdateBatch to the agent call */
           hash_ok(X4P(X4_RVA_PATHING_MANAGER_UPDATE_BATCH_AGENT_RETURN), 0x32,
                   "43bec30b2b75922e98319ab9f52ace80e449e1f92389f668f629301a29921e05") && /* .. to the budget block */
           hash_ok(X4P(X4_RVA_PATHING_MANAGER_UPDATE_BATCH_NEXT_AGENT), 0xcc,
                   "b8d49b105a37822e560cf00fa4ad750cbac19ba3143bff5b664e49883a51f3fd") && /* its tail: barrier, readers */
           hash_ok(X4P(0xe9189d), 89,
                   "16bd114b404ed99f27ca3953c15fde2ca6bb44881a6645b437cfec9e5711db8a"); /* the formation reads (+0xf20, +0x48) */
}
static int ppar_owned(void) {
    if (!ppar_installed) {
        return 1;
    }
    if (ppar_wait_installed && *(volatile uint64_t *)(X4P(PPAR_WAIT_WORD)) != ppar_wait_patched) {
        return 0;
    }
    if (ppar_page && *(void *volatile *)ppar_page != (void *)ppar_wait) {
        return 0;
    }
    return 1;
}
/* The picture preparation (Rust perf/background, perf/picture) has no C form: a C build has nothing to do here. */
static void ppar_picture_wait(void) {
}
static void ppar_picture_presented(void) {
}
/* X4MP_PIPE_PATH (Rust perf/pipe_path) has no C form either: the pass is joined at its release. */
static void ppar_pipe_before(void) {
}
static int ppar_pipe_begin(unsigned char *manager) {
    (void)manager;
    return 0;
}
static int ppar_pipe_plain(unsigned char *manager, void *done, DWORD ms) {
    (void)manager;
    (void)done;
    (void)ms;
    return 0;
}
static int ppar_pipe_rest(unsigned char *manager) {
    (void)manager;
    return 0;
}
static void ppar_pipe_joined(void) {
}
static int ppar_pipe_radar(void) {
    return 0;
}
static void ppar_radar_joined(void) {
}
static void ppar_pipe_stop(void) {
}
static int ppar_early_taken(void) {
    return 0;
}
static void ppar_ui_thread_install(void) {
}
static void ppar_ui_thread_restore(void) {
}
static void ppar_ui_thread_pass(uint64_t tick) {
    (void)tick;
}
static int ppar_ui_thread_move(void *self) {
    (void)self;
    return 0;
}
/* Main-thread tick check; any failure stops the gate with reason 242. */
static int ppar_check(void) {
    if (!ppar_installed) {
        return 1;
    }
    if (InterlockedCompareExchange64(&ppar_failures, 0, 0)) {
        return 0;
    }
    if (!ppar_owned()) {
        ppar_fail("site_changed");
        return 0;
    }
    if (!ppass_owned()) {
        ppar_fail("pass_site");
        return 0;
    } /* determinism/navigation/path_pass.h */
    return 1;
}
static void ppar_restore(void) {
    if (!ppar_installed) {
        return;
    }
    InterlockedExchange(&ppar_active, 0);
    if (ppar_wait_installed && ppar_swap8(PPAR_WAIT_WORD, ppar_wait_patched, ppar_wait_original)) {
        ppar_wait_installed = 0;
    }
    ppar_restored = !ppar_wait_installed;
    if (ppar_restored) {
        ppar_installed = 0;
    }
}
/* The original word read and the patched one made (the page's slot holds ppar_wait). 0: another build. */
static int ppar_prepare(unsigned char *page) {
    memcpy(&ppar_wait_original, X4P(PPAR_WAIT_WORD), 8);
    const unsigned char *w = (const unsigned char *)&ppar_wait_original;
    int32_t iat;
    memcpy(&iat, w + 2, 4);
    if (w[0] != 0xff || w[1] != 0x15 || X4P(PPAR_WAIT_SITE) + 6 + iat != X4P(PPAR_WAIT_IAT)) {
        ppar_stage = "wait_site";
        return 0;
    }
    void *entry = (void *)ppar_wait;
    memcpy(page, &entry, 8);
    ppar_wait_patched = ppar_wait_original;
    int32_t to_slot = (int32_t)((intptr_t)page - (intptr_t)(X4P(PPAR_WAIT_SITE) + 6));
    memcpy((unsigned char *)&ppar_wait_patched + 2, &to_slot, 4);
    return 1;
}
/* Armed state and the barrier wait re-pointed (ppar_prepare first). */
static int ppar_install(unsigned helpers, int order) {
    ppar_helpers = helpers;
    ppar_order = order;
    ppar_pass_open = 0;
    ppar_count = 0;
    ppar_failures = 0;
    for (unsigned i = 0; i <= PPAR_TOKENS; i++) {
        ppar_tokens[i].refs = 0;
        ppar_tokens[i].total = 0;
        ppar_tokens[i].next = 0;
        ppar_tokens[i].done = 0;
    }
    ppar_installed = 1;
    ppar_restored = 0;
    InterlockedExchange(&ppar_active, 1);
    if (!ppar_swap8(PPAR_WAIT_WORD, ppar_wait_original, ppar_wait_patched)) {
        InterlockedExchange(&ppar_active, 0);
        ppar_installed = 0;
        ppar_stage = "wait_cas";
        return 0;
    }
    ppar_wait_installed = 1;
    ppar_stage = "armed";
    return 1;
}
/* gate.path_parallel(H, order): UI thread before the first admitted frame, after travel and path_budget. */
static int ppar_arm(unsigned helpers, int order) {
    if (ppar_installed) {
        return stats.active && helpers == ppar_helpers && order == ppar_order;
    }
    if (helpers > PPAR_MAX_HELPERS || order < PPAR_ORDER_SIZE || order > PPAR_ORDER_REVERSE) {
        ppar_stage = "value";
        return 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        ppar_stage = "state";
        return 0;
    }
    if (!travel_installed || tsnap_installed || !pbud_installed || (agent_installed && !agent_seeded)) {
        ppar_stage = "needs";
        return 0;
    }
    if (!ppar_tables()) {
        ppar_stage = "tables";
        return 0;
    }
    if (!ppar_pins()) {
        ppar_stage = "pins";
        return 0;
    }
    if (!ppar_page) {
        ppar_page = ppar_page_near();
    }
    if (!ppar_page) {
        ppar_stage = "page";
        return 0;
    }
    if (!ppar_prepare(ppar_page)) {
        return 0;
    }
    return ppar_install(helpers, order);
}
#define PPAR_PERIOD_MAX 48u /* the longest turn; the row shows and times turns below PPAR_KEYED_MAX */
/* gate.path_keyed(P, N, every, count, P1, ..): after gate.path_parallel, before the first admitted frame. */
static int ppar_keyed_arm(unsigned period, unsigned deal, unsigned every, const unsigned *alts,
                          unsigned count) {
    static int set;
    if (period > PPAR_PERIOD_MAX || count > PPAR_ALTS || (every != 0) != (count != 0)) {
        return 0;
    }
    for (unsigned i = 0; i < count; i++) {
        if (alts[i] > PPAR_PERIOD_MAX) {
            return 0;
        }
    }
    if (set && ppar_installed) { /* the UI's reload after the load arms again */
        return stats.active && period == ppar_keyed && deal == ppar_deal_every && every == ppar_alt_every &&
               count == ppar_alts && !memcmp(alts, ppar_alt, sizeof(*alts) * count);
    }
    if (!ppar_installed || !stats.active || !boot_mode || boot_phase || stats.issued) {
        return 0;
    }
    ppar_keyed = period;
    ppar_deal_every = deal;
    ppar_alt_every = every;
    memcpy(ppar_alt, alts, sizeof(*alts) * count);
    ppar_alts = count;
    set = 1;
    return 1;
}

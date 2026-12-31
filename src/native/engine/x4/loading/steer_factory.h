#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/dice.rs: where a sector has an owner that PC alone may make a behaviour, or in another step than the others. It
 * is made with a word of the ship's own, and the step's word is put back: what draws behind it draws the same on every PC. */
extern uint64_t x4sown_steer_begins(uint64_t runtime, uint32_t kind); /* the word to put back; 0: none */
extern void x4sown_steer_made(uint64_t before, uint64_t with, uintptr_t ship);
#else
static uint64_t x4sown_steer_begins(uint64_t runtime, uint32_t kind) {
    (void)runtime;
    (void)kind;
    return 0;
}
static void x4sown_steer_made(uint64_t before, uint64_t with, uintptr_t ship) {
    (void)before;
    (void)with;
    (void)ship;
}
#endif
/* The word to put back behind a call behind the load, 0: X4 has the step's. */
static uint64_t lstr_begins(uint64_t *rng, uint64_t runtime, uint32_t kind) {
    if (!lstr_own_test) {
        return x4sown_steer_begins(runtime, kind);
    }
    const uint64_t before = *rng;
    *rng = lstr_own_test ^ runtime ^ kind;
    return before;
}
/* A call behind the load. */
static void *lstr_behind_load(lstr_fn original, void *model, int type, void *r8, void *r9) {
    unsigned char *ship;
    const uint64_t runtime = lstr_runtime((const unsigned char *)model, &ship);
    uint64_t *rng = lstr_word();
    DWORD error = GetLastError();
    const uint64_t before = rng ? lstr_begins(rng, runtime, (uint32_t)type) : 0;
    const uint64_t with = before ? *rng : 0;
    void *result = NULL;
    SetLastError(error);
    __try {
        result = original(model, type, r8, r9);
    } __finally {
        if (before) {
            error = GetLastError();
            if (lstr_own_test) {
                *rng = before;
            } else {
                x4sown_steer_made(before, with, (uintptr_t)ship);
            }
            SetLastError(error);
        }
    }
    return result;
}
/* The factory ABI passes the trailing registers through unchanged. Protect its word across the call. */
static void *lstr_dispatch(void *model, int type, void *r8, void *r9) {
    const lstr_fn original =
            lstr_original_test ? lstr_original_test : (lstr_fn)(void *)(lstr_page + LSTR_TRAMPOLINE);
    if (lstr_mode == LSTR_OFF || !lstr_loading()) {
        if (lstr_mode == LSTR_OFF || !stats.active) {
            return original(model, type, r8, r9);
        }
        InterlockedIncrement64(&lstr_counts.passed);
        return lstr_mode == LSTR_ON ? lstr_behind_load(original, model, type, r8, r9)
                                    : original(model, type, r8, r9);
    }
    InterlockedIncrement64(&lstr_counts.calls);
    uint64_t *rng = lstr_word();
    if (!rng) {
        InterlockedIncrement64(&lstr_counts.failures);
        lstr_why = "word";
        return original(model, type, r8, r9);
    }
    const uint64_t saved = lstr_ship((const unsigned char *)model);
    const uint64_t ordinal = saved ? 0 : (uint64_t)InterlockedIncrement64(&lstr_counts.unmapped);
    const uint64_t owner = saved ? saved : LSTR_UNMAPPED;
    const uint64_t key = lockstep_seed(LSTR_DOMAIN, 0, owner, (uint64_t)(uint32_t)type, ordinal, 0);
    const uint64_t natural = *rng, start = lstr_mode == LSTR_ON ? key : natural;
    void *result = NULL;
    uint64_t exit = start, pm = 0, tls_time = 0, game = 0;
    lstr_clocks(&pm, &tls_time, &game);
    DWORD error = GetLastError();
    if (lstr_mode == LSTR_ON) {
        *rng = key;
    }
    SetLastError(error);
    __try {
        result = original(model, type, r8, r9);
        exit = *rng;
    } __finally {
        if (lstr_mode == LSTR_ON) {
            error = GetLastError();
            *rng = natural;
            SetLastError(error);
        }
        if (AbnormalTermination()) {
            InterlockedIncrement64(&lstr_counts.failures);
            lstr_why = "unwound";
        }
    }
    int timed = 0;
    if (lstr_mode == LSTR_ON) {
        InterlockedIncrement64(&lstr_counts.keyed);
        timed = lstr_retime((unsigned char *)result, pm, game);
        timed |= lstr_retime_crazy((unsigned char *)result, pm, game, start);
    }
    if (exit != start) {
        InterlockedIncrement64(&lstr_counts.drew);
    }
    if (exit != start || timed) {
        lstr_note(owner, type, start, ordinal, (const unsigned char *)result);
    }
    return result;
}
__attribute__((noinline)) static void *lstr_entry(void *model, int type, void *r8, void *r9) {
    return lstr_dispatch(model, type, r8, r9);
}

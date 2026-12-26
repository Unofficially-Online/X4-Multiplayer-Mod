/* The factory ABI passes the trailing registers through unchanged. Protect its word across the call. */
static void *lstr_dispatch(void *model, int type, void *r8, void *r9) {
    const lstr_fn original =
            lstr_original_test ? lstr_original_test : (lstr_fn)(void *)(lstr_page + LSTR_TRAMPOLINE);
    if (lstr_mode == LSTR_OFF || !lstr_loading()) {
        if (lstr_mode != LSTR_OFF && stats.active) {
            InterlockedIncrement64(&lstr_counts.passed);
        }
        return original(model, type, r8, r9);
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

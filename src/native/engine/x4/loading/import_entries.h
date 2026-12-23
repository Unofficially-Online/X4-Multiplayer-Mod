/* C ABI entry points. Preserve the caller and restore the RNG word across nested engine calls. */
static void *lkey_import_dispatch(void *a, void *b, void *c, void *d, uint64_t e, uint32_t caller) {
    const lkey_import_fn original = lkey_import_test
                                            ? lkey_import_test
                                            : (lkey_import_fn)(void *)(lkey_page + LKEY_PAGE_TRAMPOLINE(0));
    if (!lkey_in_load()) {
        return original(a, b, c, d, e);
    }
    InterlockedIncrement64(&lkey_counts.calls[LKEY_KIND_IMPORT]);
    const int other = lkey_other_thread(1);
    const uint64_t ordinal = (uint64_t)InterlockedIncrement64(&lkey_counts.imports);
    if (ordinal == 1) {
        lkey_construction_start();
    }
    const uint64_t key = lockstep_seed(LKEY_DOMAIN, 0, LKEY_KIND_IMPORT, 0, 0, ordinal);
    uint64_t natural = 0, start = 0;
    double time = 0;
    uint64_t *rng = lkey_enter(key, &natural, &start, &time, caller, other);
    if (!rng) {
        return original(a, b, c, d, e);
    }
    const unsigned depth = lkey_thread.depth;
    void *result = NULL;
    uint64_t exit = start;
    __try {
        result = original(a, b, c, d, e);
        exit = *rng;
    } __finally {
        lkey_leave(rng, natural, AbnormalTermination());
    }
    if (exit != start) {
        unsigned char *component = NULL;
        uint64_t saved = 0;
        if (b && read_local(b, &component, 8)) {
            saved = lkey_saved_of(component);
        }
        InterlockedIncrement64(&lkey_counts.drew[LKEY_KIND_IMPORT]);
        lkey_note(LKEY_KIND_IMPORT, saved, 0, (uint32_t)ordinal, start, exit, time, lkey_game_time(), depth,
                  other, LKEY_BY_SAVED, caller);
    }
    return result;
}
static uint64_t lkey_attention_dispatch(void *object, uint64_t level, void *r8, void *r9, uint32_t caller) {
    const lkey_attention_fn original =
            lkey_attention_test ? lkey_attention_test
                                : (lkey_attention_fn)(void *)(lkey_page + LKEY_PAGE_TRAMPOLINE(1));
    if (!lkey_in_load()) {
        return original(object, level, r8, r9);
    }
    /* Count menu draws on the original word until the first import. */
    if (!lkey_counts.load_thread) {
        InterlockedIncrement64(&lkey_counts.early);
        uint64_t *const w = lstr_word();
        const uint64_t before = w ? *w : 0;
        const uint64_t result = original(object, level, r8, r9);
        if (w && *w != before) {
            InterlockedIncrement64(&lkey_counts.early_drew);
        }
        return result;
    }
    InterlockedIncrement64(&lkey_counts.calls[LKEY_KIND_ATTENTION]);
    const int other = lkey_other_thread(0);
    const uint64_t runtime = lkey_runtime_of((const unsigned char *)object);
    const uint64_t saved = runtime ? world_identity_lookup(runtime) : 0;
    if (!saved) {
        InterlockedIncrement64(&lkey_counts.unmapped);
    }
    const unsigned how = saved ? LKEY_BY_SAVED : runtime ? LKEY_BY_RUNTIME : LKEY_BY_ORDER;
    const uint64_t ordinal = how == LKEY_BY_ORDER     ? (uint64_t)InterlockedIncrement64(&lkey_counts.byorder)
                             : how == LKEY_BY_RUNTIME ? runtime
                                                      : 0;
    const uint64_t owner = saved ? saved : LKEY_UNMAPPED;
    const uint32_t lvl = (uint32_t)level;
    const uint64_t key = lockstep_seed(LKEY_DOMAIN, 0, LKEY_KIND_ATTENTION, owner, lvl, ordinal);
    uint64_t natural = 0, start = 0;
    double time = 0;
    uint64_t *rng = lkey_enter(key, &natural, &start, &time, caller, other);
    if (!rng) {
        return original(object, level, r8, r9);
    }
    const unsigned depth = lkey_thread.depth;
    uint64_t result = 0, exit = start;
    __try {
        result = original(object, level, r8, r9);
        exit = *rng;
    } __finally {
        lkey_leave(rng, natural, AbnormalTermination());
    }
    if (exit != start) {
        InterlockedIncrement64(&lkey_counts.drew[LKEY_KIND_ATTENTION]);
        lkey_note(LKEY_KIND_ATTENTION, how == LKEY_BY_RUNTIME ? runtime : owner, lvl,
                  how == LKEY_BY_ORDER ? (uint32_t)ordinal : 0, start, exit, time, lkey_game_time(), depth,
                  other, how, caller);
    }
    return result;
}
/* Reached by a jump from X4's entry (stub, no call): the return address is X4's caller. */
__attribute__((noinline)) static void *lkey_import_entry(void *a, void *b, void *c, void *d, uint64_t e) {
    return lkey_import_dispatch(a, b, c, d, e, lkey_caller_rva(__builtin_return_address(0)));
}
__attribute__((noinline)) static uint64_t lkey_attention_entry(void *object, uint64_t level, void *r8,
                                                               void *r9) {
    return lkey_attention_dispatch(object, level, r8, r9, lkey_caller_rva(__builtin_return_address(0)));
}

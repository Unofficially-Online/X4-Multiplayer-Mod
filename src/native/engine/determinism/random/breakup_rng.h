/* Break-up RNG: an asteroid's break-up into pieces runs on a keyed RNG word, so every piece holds the same
 * wares on every client.
 * X4's Asteroid and MiningNode slot 960 (the break-up) give each piece a share of the parent's wares with
 * Random::U64 / Random::U32, and place the pieces with FloatRange draws, all from the calling thread's word.
 * That word is moved per client (the UI frame draws from it too), so one picked-up piece could fill a miner's
 * hold by a different amount per client: its mass and the AI script's cargo check parted (the miner desync).
 * Here both slots run X4's original on a word seeded from the step and the parent's portable ID (a late
 * joiner has other runtime IDs); the caller's word is put back. Admitted steps on the UI thread only, else as X4.
 * On in every session: installed at the first admitted step when both slots hold X4's originals; nothing to
 * switch. C only in both builds (no Rust twin). Counters in gate.poll (breakup_*), a BREAKUP_RNG_STOP row. */

/* Entry points (callers in core/gate.c's parts).
 *   brk_tick()         core/gate/tick_body.h: every admitted gate tick, UI thread (installs once, checks)
 *   brk_restore()      core/gate/finish.h: at the stop, X4's slots back
 *   brk_seed(t, id)    the keyed word (tests)
 * Read by others: brk_installed, brk_keyed, brk_other, brk_lost (gate.poll). */

/* ---- The X4 sites ---- */

#define BRK_SLOT_OFFSET 0x1e00u /* slot 960 */
#define BRK_ASTEROID_ENTRY (X4_RVA_ASTEROID_VTABLE + BRK_SLOT_OFFSET)
#define BRK_MINING_NODE_ENTRY (X4_RVA_MINING_NODE_VTABLE + BRK_SLOT_OFFSET)
#define BRK_ASTEROID_BREAKUP 0x36d930u    /* U::Asteroid slot 960 */
#define BRK_MINING_NODE_BREAKUP 0x36c7d0u /* U::MiningNode slot 960 */
#define BRK_DOMAIN 0x4252454b5f555031ULL  /* "BREK_UP1" */

/* this, the pieces' list, then five integer arguments (no float in the call); the return is passed on. */
typedef uint64_t (*brk_fn)(void *, void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);

static int brk_installed, brk_refused;
static unsigned brk_owned; /* 1 Asteroid, 2 MiningNode */
static volatile LONG64 brk_keyed, brk_other, brk_failures;
static uint64_t brk_lost;

/* The word of a keyed break-up: the step and the parent's portable ID; without one its runtime ID. */
static uint64_t brk_seed(uint64_t tick, uint64_t runtime) {
    unsigned klass;
    const uint64_t key = world_identity_key(runtime, &klass);
    return lockstep_mix(lockstep_mix(BRK_DOMAIN ^ tick) ^ (key ? key : runtime));
}

/* The calling thread's random word (NULL without a thread state). */
static uint64_t *brk_word(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return slots && slots[0] ? (uint64_t *)((unsigned char *)slots[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
}

/* Where brk_run finds the word (tests point it at their own). */
static uint64_t *(*brk_word_at)(void) = brk_word;

/* Runs one break-up on the keyed word when it can; the caller's word is put back, also when X4 throws. */
static uint64_t brk_run(brk_fn original, void *self, void *pieces, uint64_t a, uint64_t b, uint64_t c, uint64_t d,
                        uint64_t e) {
    uint64_t *word = NULL, runtime = 0;
    if (stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread && self &&
        read_local((unsigned char *)self + 8, &runtime, 8) && runtime) {
        word = brk_word_at();
    }
    if (!word) {
        InterlockedIncrement64(&brk_other);
        return original(self, pieces, a, b, c, d, e);
    }
    const uint64_t saved = *word;
    uint64_t result = 0;
    __try {
        *word = brk_seed(stats.issued, runtime);
        result = original(self, pieces, a, b, c, d, e);
    } __finally {
        DWORD error = GetLastError();
        *word = saved;
        if (AbnormalTermination()) {
            InterlockedIncrement64(&brk_failures);
        }
        SetLastError(error);
    }
    InterlockedIncrement64(&brk_keyed);
    return result;
}
static uint64_t brk_asteroid(void *self, void *pieces, uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e) {
    return brk_run((brk_fn)(X4P(BRK_ASTEROID_BREAKUP)), self, pieces, a, b, c, d, e);
}
static uint64_t brk_mining_node(void *self, void *pieces, uint64_t a, uint64_t b, uint64_t c, uint64_t d,
                                uint64_t e) {
    return brk_run((brk_fn)(X4P(BRK_MINING_NODE_BREAKUP)), self, pieces, a, b, c, d, e);
}

/* ---- Install, check and restore ---- */

/* One vtable entry by compare-and-swap (VirtualProtect around it). */
static int brk_swap(unsigned entry, void *expected, void *value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(entry), 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)(X4P(entry)), value, expected);
    VirtualProtect(X4P(entry), 8, old, &ignored);
    return actual == expected;
}
static void brk_restore(void) {
    if ((brk_owned & 1) && brk_swap(BRK_ASTEROID_ENTRY, (void *)brk_asteroid, X4P(BRK_ASTEROID_BREAKUP))) {
        brk_owned &= ~1u;
    }
    if ((brk_owned & 2) &&
        brk_swap(BRK_MINING_NODE_ENTRY, (void *)brk_mining_node, X4P(BRK_MINING_NODE_BREAKUP))) {
        brk_owned &= ~2u;
    }
    brk_installed = 0;
}
/* Both entries must hold X4's originals (any other build or another hook: refused, X4 unchanged). */
static void brk_install(void) {
    if (*(void **)(X4P(BRK_ASTEROID_ENTRY)) != X4P(BRK_ASTEROID_BREAKUP) ||
        *(void **)(X4P(BRK_MINING_NODE_ENTRY)) != X4P(BRK_MINING_NODE_BREAKUP)) {
        brk_refused = 1;
        return;
    }
    if (brk_swap(BRK_ASTEROID_ENTRY, X4P(BRK_ASTEROID_BREAKUP), (void *)brk_asteroid)) {
        brk_owned |= 1u;
    }
    if (brk_swap(BRK_MINING_NODE_ENTRY, X4P(BRK_MINING_NODE_BREAKUP), (void *)brk_mining_node)) {
        brk_owned |= 2u;
    }
    if (brk_owned != 3u) {
        brk_restore();
        brk_refused = 1;
        return;
    }
    brk_installed = 1;
}
/* Every admitted gate tick on the UI thread: the first one installs; later ones count a lost entry. */
static void brk_tick(void) {
    if (brk_refused || !stats.active || boot_phase != 3) {
        return;
    }
    if (!brk_installed) {
        brk_install();
        return;
    }
    if (*(void **)(X4P(BRK_ASTEROID_ENTRY)) != (void *)brk_asteroid ||
        *(void **)(X4P(BRK_MINING_NODE_ENTRY)) != (void *)brk_mining_node) {
        ++brk_lost;
    }
}

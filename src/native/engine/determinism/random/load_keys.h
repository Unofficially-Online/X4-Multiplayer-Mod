/* Start the load sequence at the first import. Each import uses its ordinal.
 * Activation uses the saved identity, then runtime identity, then ordinal as a last resort.
 * Scopes may nest. Save the thread's incoming RNG word and restore it on every exit. */
#define LKEY_STOP_REASON 128u /* an entry no longer ours, or a failure */
#define LKEY_DOMAIN 0x58344c4c4f41444bULL /* "X4LLOADK" */
#define LKEY_UNMAPPED 0x7f4c4b45594e4f4eULL /* "\x7fLKEYNON" */
#define LKEY_ROWS 131072u /* kob3 (10 Dec): 59121 drawing imports before the attention passes */
#define LKEY_SITES 2u
enum {
    LKEY_KIND_IMPORT = 0,
    LKEY_KIND_ATTENTION = 1,
    LKEY_KIND_GAP = 2
};
enum {
    LKEY_BY_SAVED = 0,
    LKEY_BY_RUNTIME = 1,
    LKEY_BY_ORDER = 2
};
static const char *const lkey_kind_name[3] = {"import", "attention", "gap"};
enum {
    LKEY_OFF,
    LKEY_ON,
    LKEY_OBSERVE
};
typedef struct {
    uint64_t key, word, exit;
    double time, gt;
    uint32_t kind, level, ordinal, depth, other, how, caller;
} lkey_row;
static struct {
    volatile LONG64 calls[LKEY_SITES], drew[LKEY_SITES], imports, unmapped, outside, passed, joiner;
    volatile LONG64 failures, dropped, other, byorder, early, early_drew;
    volatile LONG load_thread, lock;
    uint64_t set;
    lkey_row rows[LKEY_ROWS];
    unsigned nrows;
} lkey_counts;
static __thread struct {
    unsigned depth;
    int have_exit;
    uint64_t last_exit, last_key;
} lkey_thread;
#include "x4/loading/import_fields.h"
/* 1 on a thread other than the load's (counted): such a scope's ordinal or unmapped order is the
 * threads' race. */
static int lkey_other_thread(int import) {
    const LONG me = (LONG)GetCurrentThreadId();
    LONG t = lkey_counts.load_thread;
    if (t == me) {
        return 0;
    }
    if (import && !t) {
        InterlockedCompareExchange(&lkey_counts.load_thread, me, 0);
        t = lkey_counts.load_thread;
    }
    if (!t || t == me) {
        return 0;
    }
    InterlockedIncrement64(&lkey_counts.other);
    return 1;
}
static int lkey_joining(void) {
    return lkey_joiner_test >= 0 ? lkey_joiner_test : join_import_active();
}
static void lkey_note(unsigned kind, uint64_t key, uint32_t level, uint32_t ordinal, uint64_t word,
                      uint64_t exit, double time, double gt, unsigned depth, int other, unsigned how,
                      uint32_t caller) {
    lkey_row r;
    memset(&r, 0, sizeof(r));
    r.kind = kind;
    r.key = key;
    r.level = level;
    r.ordinal = ordinal;
    r.word = word;
    r.exit = exit;
    r.time = time;
    r.gt = gt;
    r.depth = depth;
    r.other = (uint32_t)other;
    r.how = how;
    r.caller = caller;
    const uint64_t item =
            lockstep_mix(lockstep_mix(lockstep_mix(key ^ (uint64_t)kind << 56 ^ (uint64_t)how << 48) ^
                                      ((uint64_t)level << 32 | ordinal)) ^
                         exit);
    while (InterlockedCompareExchange(&lkey_counts.lock, 1, 0)) {
        YieldProcessor();
    }
    if (kind != LKEY_KIND_GAP) {
        lkey_counts.set += item; /* a gap's words are the loading thread's own: not in the set */
    }
    if (lkey_counts.nrows < LKEY_ROWS) {
        lkey_counts.rows[lkey_counts.nrows++] = r;
    } else {
        InterlockedIncrement64(&lkey_counts.dropped);
    }
    InterlockedExchange(&lkey_counts.lock, 0);
}
/* Whether this call is the load's: counted either way. */
static int lkey_in_load(void) {
    if (lkey_mode == LKEY_OFF || !lstr_loading()) {
        if (lkey_mode != LKEY_OFF && stats.active) {
            InterlockedIncrement64(&lkey_counts.passed);
        }
        return 0;
    }
    if (lkey_joining()) {
        InterlockedIncrement64(&lkey_counts.joiner);
        return 0;
    }
    return 1;
}
/* A scope's entry: the thread's word (NULL: a failure), the moved-between-scopes count, the key set
 * for 'on'. */
static uint64_t *lkey_enter(uint64_t key, uint64_t *natural, uint64_t *start, double *time, uint32_t caller,
                            int other) {
    uint64_t *rng = lstr_word();
    if (!rng) {
        InterlockedIncrement64(&lkey_counts.failures);
        lkey_why = "word";
        return NULL;
    }
    *natural = *rng;
    *time = lkey_tls_time(rng);
    if (!lkey_thread.depth && lkey_thread.have_exit && *natural != lkey_thread.last_exit) {
        const uint64_t gap = (uint64_t)InterlockedIncrement64(&lkey_counts.outside);
        lkey_note(LKEY_KIND_GAP, lkey_thread.last_key, 0, (uint32_t)gap, lkey_thread.last_exit, *natural,
                  *time, lkey_game_time(), 0, other, 0, caller);
    }
    if (!lkey_thread.depth) {
        lkey_thread.last_key = key;
    }
    *start = lkey_mode == LKEY_ON ? key : *natural;
    if (lkey_mode == LKEY_ON) {
        *rng = key;
    }
    ++lkey_thread.depth;
    return rng;
}
static void lkey_leave(uint64_t *rng, uint64_t natural, int unwound) {
    --lkey_thread.depth;
    if (lkey_mode == LKEY_ON) {
        *rng = natural;
    }
    if (unwound) {
        InterlockedIncrement64(&lkey_counts.failures);
        lkey_why = "unwound";
    }
    if (!lkey_thread.depth) {
        lkey_thread.last_exit = *rng;
        lkey_thread.have_exit = 1;
    }
}
/* Saved construction entries are allocated sequentially. Start above the client-local prefix
 * on the first import only, keeping any higher counter and the full construction receipt. */
#define LKEY_CID_BASE 0x10000ull
static uint64_t lkey_cid_before, lkey_cid_after;
static void lkey_construction_start(void) {
    if (lkey_mode != LKEY_ON || stats.issued || !uicons_cid_on || !uicons_ready || !uibuild_armed ||
        !pnat_base || pnat_base != image) {
        return;
    }
    CRITICAL_SECTION *lock = uicons_cid_lock();
    if (!lock->LockCount && !lock->DebugInfo && !lock->SpinCount) {
        return;
    }
    const DWORD error = GetLastError();
    EnterCriticalSection(lock);
    lkey_cid_before = *uicons_cid_counter();
    if (lkey_cid_before < LKEY_CID_BASE) {
        *uicons_cid_counter() = LKEY_CID_BASE;
    }
    lkey_cid_after = *uicons_cid_counter();
    LeaveCriticalSection(lock);
    SetLastError(error);
}
#include "x4/loading/import_entries.h"
#include "x4/loading/import_sites.h"
/* Every gated tick: a failure or a lost entry stops the gate (the probe's status check). */
static int lkey_check(void) {
    return !InterlockedCompareExchange64(&lkey_counts.failures, 0, 0) && lkey_intact();
}
static int lkey_row_text(unsigned i, char *out, size_t capacity) {
    if (i >= lkey_counts.nrows) {
        return 0;
    }
    const lkey_row *r = &lkey_counts.rows[i];
    char key[32];
    if (r->kind == LKEY_KIND_ATTENTION && r->how == LKEY_BY_ORDER) {
        snprintf(key, sizeof(key), "unmapped");
    } else if (r->kind == LKEY_KIND_ATTENTION && r->how == LKEY_BY_RUNTIME) {
        snprintf(key, sizeof(key), "rid:%llx", (unsigned long long)r->key);
    } else {
        snprintf(key, sizeof(key), "%016llx", (unsigned long long)r->key);
    }
    const int n = snprintf(
            out, capacity,
            "kind=%s key=%s level=%u ordinal=%u word=%016llx exit=%016llx time=%.6f gt=%.6f "
            "depth=%u thread=%s caller=%x",
            lkey_kind_name[r->kind < 3u ? r->kind : 2u], key, r->level, r->ordinal,
            (unsigned long long)r->word, (unsigned long long)r->exit, r->time, r->gt, r->depth,
            r->other ? "other" : "load", r->caller);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int lkey_status(char *out, size_t capacity) {
    const int n = snprintf(
            out, capacity,
            "mode=%s installed=%d intact=%d why=%s import=%lld:%lld attention=%lld:%lld unmapped=%lld "
            "outside=%lld rows=%u dropped=%lld set=%016llx passed=%lld joiner=%lld failures=%lld "
            "other=%lld byorder=%lld early=%lld:%lld cid=%llu:%llu",
            lkey_mode == LKEY_ON        ? "on"
            : lkey_mode == LKEY_OBSERVE ? "observe"
                                        : "off",
            lkey_installed, lkey_intact(), lkey_why, (long long)lkey_counts.calls[0],
            (long long)lkey_counts.drew[0], (long long)lkey_counts.calls[1], (long long)lkey_counts.drew[1],
            (long long)lkey_counts.unmapped, (long long)lkey_counts.outside, lkey_counts.nrows,
            (long long)lkey_counts.dropped, (unsigned long long)lkey_counts.set,
            (long long)lkey_counts.passed, (long long)lkey_counts.joiner, (long long)lkey_counts.failures,
            (long long)lkey_counts.other, (long long)lkey_counts.byorder, (long long)lkey_counts.early,
            (long long)lkey_counts.early_drew, (unsigned long long)lkey_cid_before,
            (unsigned long long)lkey_cid_after);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

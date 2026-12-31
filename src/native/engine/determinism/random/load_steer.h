/* A steering factory call during a load uses the saved ship and behaviour type.
 * Unmapped ships use their call order. The thread's prior word is restored even on unwind.
 * Behind the load X4's word stands, but where sectors have owners (lstr_behind_load).
 * The creation clock reads and the build-specific field layouts live in x4/loading. */
#define LSTR_STOP_REASON 127u /* the entry no longer ours, or a failure */
#define LSTR_DOMAIN 0x58344c5354454552ULL /* "X4LSTEER" */
#define LSTR_UNMAPPED 0x7f4c53545245554eULL /* "\x7fLSTREUN" */
#define LSTR_ROWS 512u
enum {
    LSTR_OFF,
    LSTR_ON,
    LSTR_OBSERVE
};
#define LSTR_RAW 96u /* a row's copy of the class's carried fields */
typedef struct {
    uint64_t key, word, fields, pm_time, tls_time, game_time;
    uint32_t type, vtable;
    int32_t side;
    uint32_t ordinal, raw_n;
    unsigned char raw[LSTR_RAW];
} lstr_row;
static struct {
    volatile LONG64 calls, keyed, unmapped, drew, passed, failures, dropped, timed, untimed;
    volatile LONG lock;
    uint64_t set;
    lstr_row rows[LSTR_ROWS];
    unsigned nrows;
} lstr_counts;
#include "x4/loading/steer_fields.h"
static int lstr_loading(void) {
    return stats.active && boot_mode && boot_phase < 3;
}
static void lstr_note(uint64_t key, int type, uint64_t word, uint64_t ordinal,
                      const unsigned char *behaviour) {
    lstr_row r;
    memset(&r, 0, sizeof(r));
    r.key = key;
    r.type = (uint32_t)type;
    r.word = word;
    r.ordinal = (uint32_t)ordinal;
    r.fields = lstr_fields(behaviour, &r.vtable, &r.side, r.raw, &r.raw_n);
    lstr_clocks(&r.pm_time, &r.tls_time, &r.game_time);
    const uint64_t item =
            lockstep_mix(lockstep_mix(lockstep_mix(key ^ (uint64_t)r.type << 32) ^ r.vtable) ^ r.fields);
    while (InterlockedCompareExchange(&lstr_counts.lock, 1, 0)) {
        YieldProcessor();
    }
    lstr_counts.set += item;
    if (lstr_counts.nrows < LSTR_ROWS) {
        lstr_counts.rows[lstr_counts.nrows++] = r;
    } else {
        InterlockedIncrement64(&lstr_counts.dropped);
    }
    InterlockedExchange(&lstr_counts.lock, 0);
}
#include "x4/loading/steer_factory.h"
#include "x4/loading/steer_sites.h"
/* Every gated tick: a failure or a lost entry stops the gate (the probe's status check). */
static int lstr_check(void) {
    return !InterlockedCompareExchange64(&lstr_counts.failures, 0, 0) && lstr_intact();
}
static int lstr_row_text(unsigned i, char *out, size_t capacity) {
    if (i >= lstr_counts.nrows) {
        return 0;
    }
    const lstr_row *r = &lstr_counts.rows[i];
    int n = snprintf(
            out, capacity,
            "key=%016llx type=%u ordinal=%u class=%x word=%016llx fields=%016llx side=%d pm=%016llx "
            "tls=%016llx gt=%016llx raw=",
            (unsigned long long)r->key, r->type, r->ordinal, r->vtable, (unsigned long long)r->word,
            (unsigned long long)r->fields, r->side, (unsigned long long)r->pm_time,
            (unsigned long long)r->tls_time, (unsigned long long)r->game_time);
    for (unsigned k = 0; k < r->raw_n && n > 0 && (size_t)n + 3 < capacity; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%02x", r->raw[k]);
    }
    if (!r->raw_n && n > 0 && (size_t)n + 2 < capacity) {
        out[n++] = '-';
        out[n] = 0;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int lstr_status(char *out, size_t capacity) {
    const int n = snprintf(
            out, capacity,
            "mode=%s installed=%d intact=%d why=%s calls=%lld keyed=%lld unmapped=%lld drew=%lld "
            "rows=%u dropped=%lld "
            "set=%016llx timed=%lld untimed=%lld passed=%lld models=%lld failures=%lld",
            lstr_mode == LSTR_ON        ? "on"
            : lstr_mode == LSTR_OBSERVE ? "observe"
                                        : "off",
            lstr_installed, lstr_intact(), lstr_why, (long long)lstr_counts.calls,
            (long long)lstr_counts.keyed, (long long)lstr_counts.unmapped, (long long)lstr_counts.drew,
            lstr_counts.nrows, (long long)lstr_counts.dropped, (unsigned long long)lstr_counts.set,
            (long long)lstr_counts.timed, (long long)lstr_counts.untimed, (long long)lstr_counts.passed,
            (long long)flight_wander_starts, (long long)lstr_counts.failures);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

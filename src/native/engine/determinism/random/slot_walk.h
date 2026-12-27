/* Key a built module's equipment draws by owner, group kind, tick and walk number (owners with a key of
 * their own; a shared owner walks as 0, so the walk order cannot matter), and take the module's groups by
 * their names (x4/ui/slot_walk/names.h): their numbers are this PC's own. Restore
 * the calling thread's RNG word even on an unwind. Menu walks have their own stream and
 * consume neither a simulation ordinal nor a place in the simulation sums.
 * Turn on with native_gate_slot_walk (session default). Stop 266 on a changed site or failed walk. */
#include "x4/ui/slot_access.h"
#include "x4/ui/slot_walk/names.h"

static void slotw_fail(const char *why) {
    slotw.stage = why;
    InterlockedIncrement64(&slotw.failures);
}
/* The count of earlier walks of (tick, owner, kind) in this tick. */
static uint32_t slotw_ordinal(uint64_t tick, uint64_t owner, uint64_t kind) {
    uint64_t h = lockstep_mix(lockstep_mix(owner ^ kind) ^ tick) | 1;
    uint32_t n = 0;
    AcquireSRWLockExclusive(&slotw.lock);
    if (slotw.ordinal_tick != tick) {
        memset(slotw.ordinals, 0, sizeof(slotw.ordinals));
        slotw.ordinal_tick = tick;
    }
    for (unsigned i = 0; i < SLOTW_ORDINALS; i++) {
        unsigned at = (unsigned)(h + i) & (SLOTW_ORDINALS - 1);
        if (slotw.ordinals[at].hash == h) {
            n = slotw.ordinals[at].count++;
            break;
        }
        if (!slotw.ordinals[at].hash) {
            slotw.ordinals[at].hash = h;
            slotw.ordinals[at].count = 1;
            break;
        }
    }
    ReleaseSRWLockExclusive(&slotw.lock);
    return n;
}
static void slotw_record(uint64_t key, uint64_t tick, uint64_t owner, uint64_t kind, unsigned klass,
                         uint32_t ordinal, int ui, uint32_t draws, uint32_t made, const char *macro) {
    if (ui) {
        InterlockedIncrement64(&slotw.ui);
    }
    InterlockedIncrement64(klass == SLOTW_OWNER_SAVED || klass == SLOTW_OWNER_CREATED ? &slotw.keyed
                           : klass == SLOTW_OWNER_PARENT                              ? &slotw.parent
                                                                                      : &slotw.unkeyed);
    if (klass == SLOTW_OWNER_CREATED) {
        InterlockedIncrement64(&slotw.created);
    }
    InterlockedExchangeAdd64(&slotw.draws, draws);
    InterlockedExchangeAdd64(&slotw.made, made);
    if (!ui) {
        InterlockedExchangeAdd64(&slotw.keyset, (LONG64)lockstep_mix(key));
        InterlockedExchangeAdd64(&slotw.drawset, (LONG64)lockstep_mix(key ^ ((uint64_t)draws << 32 | made)));
    }
    if (slotw.rows_on) {
        LONG64 seq = InterlockedIncrement64(&slotw.row_seq) - 1;
        slotw_row *r = &slotw.ring[(uint64_t)seq % SLOTW_ROWS];
        r->tick = tick;
        r->owner = owner;
        r->kind = (uint32_t)kind;
        r->klass = klass;
        r->ordinal = ordinal;
        r->draws = draws;
        r->made = made;
        r->ui = (uint32_t)ui;
        r->os_thread = GetCurrentThreadId();
        memcpy(r->macro, macro, sizeof(r->macro));
    }
}
static void slotw_entry(uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4, uint64_t a5, uint64_t a6,
                        uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11, uint64_t a12,
                        uint64_t a13, uint64_t a14, uint64_t a15) {
    slotw_fn native = slotw_function();
    InterlockedIncrement64(&slotw.calls);
    uint64_t *rng = slotw_word();
    if (!rng) {
        slotw_fail("no_word");
        native(a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15);
        return;
    }
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&slotw.threads);
    }
    char macro[44];
    unsigned klass;
    const uint64_t owner = slotw_owner_of(a8 ? a8 : a1, macro, sizeof(macro), &klass);
    const uint64_t tick = stats.issued, kind = (uint32_t)a9;
    const int ui = slotw_from_lua();
    /* Only an owner of its own (a saved or created key) numbers its walks in the tick. A module made
     * this frame has no key yet: its owner (station key or none, with the macro id) is shared by every
     * module of that macro there, and the order X4 walks those in can differ between PCs, which moved
     * a partly filled group's turret and shield onto another mount on one PC. Shared owners all walk
     * as ordinal 0: the same streams whatever the order. */
    const int own = klass == SLOTW_OWNER_SAVED || klass == SLOTW_OWNER_CREATED;
    const uint32_t ordinal = ui || !own ? 0 : slotw_ordinal(tick, owner, kind), before = slotw_count(a5);
    uint64_t key = lockstep_seed(SLOTW_DOMAIN, tick, owner, kind, ordinal, klass | (ui ? SLOTW_UI_MARK : 0)),
             natural = *rng, exit = key;
    DWORD error = GetLastError();
    *rng = key;
    slotw.menu = ui;
    SetLastError(error);
    __try {
        native(a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15);
        exit = *rng;
    } __finally {
        error = GetLastError();
        *rng = natural;
        if (AbnormalTermination()) {
            slotw_fail("unwound");
        }
        SetLastError(error);
    }
    const uint32_t steps = script_rng_steps(key, exit), draws = steps == UINT32_MAX ? 0 : steps;
    const uint32_t after = slotw_count(a5), made = after >= before ? after - before : 0;
    slotw_record(key, tick, owner, kind, klass, ordinal, ui, draws, made, macro);
}

#include "x4/ui/slot_sites.h"

static int slotw_rows_arm(void) {
    if (!slotw.installed) {
        return 0;
    }
    slotw.rows_on = 1;
    return 1;
}
static int slotw_owned(void) {
    if (!slotw.installed) {
        return 1;
    }
    unsigned char want[SLOTW_STUB];
    slotw_write_stub(want);
    return slotw_state() == 1 && !memcmp(slotw.page, want, SLOTW_STUB) && slotw_name_owned();
}
static int slotw_check(void) {
    if (InterlockedCompareExchange64(&slotw.failures, 0, 0)) {
        return 0;
    }
    const char *why = !slotw_owned() ? "site_changed" : !slotw_pins() ? "block_changed" : NULL;
    if (why) {
        slotw_fail(why);
        return 0;
    }
    return 1;
}
static int slotw_status(char *out, size_t cap) {
    int n = snprintf(out, cap,
                     "installed=%d calls=%lld keyed=%lld created=%lld parent=%lld unkeyed=%lld "
                     "threads=%lld ui=%lld draws=%lld made=%lld keyset=%016llx drawset=%016llx "
                     "named=%lld moved=%lld unnamed=%lld numbers=%016llx "
                     "rows=%lld restored=%d stage=%s failures=%lld",
                     slotw.installed, (long long)slotw.calls, (long long)slotw.keyed,
                     (long long)slotw.created, (long long)slotw.parent, (long long)slotw.unkeyed,
                     (long long)slotw.threads, (long long)slotw.ui, (long long)slotw.draws,
                     (long long)slotw.made, (unsigned long long)slotw.keyset,
                     (unsigned long long)slotw.drawset, (long long)slotw.named, (long long)slotw.moved,
                     (long long)slotw.unnamed, (unsigned long long)slotw.numbers, (long long)slotw.row_seq,
                     slotw.restored, slotw.stage, (long long)slotw.failures);
    if (n <= 0 || (size_t)n >= cap) {
        return 0;
    }
    const int names = slotw_names_status(out + n, cap - (size_t)n);
    return names ? n + names : 0;
}
/* One row per call; seq absolute; 0 past the end; an evicted row says so. */
static int slotw_row_text(uint64_t seq, char *out, size_t cap) {
    static const char *const owners[4] = {"saved", "created", "parent", "none"};
    LONG64 end = InterlockedCompareExchange64(&slotw.row_seq, 0, 0);
    if ((LONG64)seq >= end) {
        return 0;
    }
    int n;
    if (end > (LONG64)SLOTW_ROWS && seq < (uint64_t)(end - (LONG64)SLOTW_ROWS)) {
        n = snprintf(out, cap, "seq=%llu evicted=1", (unsigned long long)seq);
    } else {
        const slotw_row *r = &slotw.ring[seq % SLOTW_ROWS];
        n = snprintf(out, cap,
                     "seq=%llu tick=%llu kind=%u owner=%s key=%016llx ordinal=%u macro=%s draws=%u "
                     "made=%u ui=%u os_thread=%u",
                     (unsigned long long)seq, (unsigned long long)r->tick, r->kind,
                     owners[r->klass < 4 ? r->klass : 3], (unsigned long long)r->owner, r->ordinal,
                     r->macro[0] ? r->macro : "-", r->draws, r->made, r->ui, r->os_thread);
    }
    return n > 0 && (size_t)n < cap ? n : 0;
}

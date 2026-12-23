/* Gravidar shadow overlap on the Linux X4 9.00 executable: the Linux twin of
 * determinism/scripts/radar/gravidar_shadow/. Included by gate_gravidar.h only.
 *
 * Allows the gated Gravidar pass to run in parallel with the pathing pass while preserving
 * 100% bit-identical AvoidanceCache::Refresh reads (pre-pass contacts and timestamps):
 *   1. AvoidanceCache::Refresh calls Gravidar::FindUnit (0x10f0490) at 0x142ca4d under the bucket lock.
 *      During the shadow window, this redirects to lxg_shadow_lookup, which returns a thread-local
 *      stand-in ActiveGravidarUnit populated from the pre-pass snapshot.
 *   2. Active/passive unit create/replace calls GravidarMap::find_or_insert (0x10f4e10) at 0x10fc9fc
 *      and 0x1caf169 under the bucket lock. During the shadow window, any existing ActiveGravidarUnit
 *      at node+0x28 is snapshotted and pinned before X4 overwrites or destroys it.
 *   3. ActiveGravidarUnit::Apply (vtable+0x40, already hooked by gravidar_unit) calls lxg_shadow_cow(unit)
 *      before mutating the unit's contacts or timestamps.
 *
 * Linux ActiveGravidarUnit (0xd0 bytes): vtable 0x3b2e138, runtime_id +0x08, XLib::Mutex +0x18 (0x30B,
 * initialized via 0x1a23520), contacts std::vector<uint64_t> {begin +0x70, end +0x78, cap +0x80},
 * scan times double[3] +0xb0. All VAs translate via LX() for 611726 and 634655. */
#ifndef X4MP_LINUX_GATE_GRAVIDAR_SHADOW_H
#define X4MP_LINUX_GATE_GRAVIDAR_SHADOW_H

#define LXGS_REFRESH_CALL_VA 0x142ca4du
#define LXGS_ACTIVE_CREATE_CALL_VA 0x10fc9fcu
#define LXGS_PASSIVE_CREATE_CALL_VA 0x1caf169u
#define LXGS_MAP_INSERT_VA 0x10f4e10u
#define LXGS_MUTEX_INIT_VA 0x1a23520u

#define LXGS_UNIT_CONTACTS_BEGIN 0x70u
#define LXGS_UNIT_CONTACTS_END 0x78u
#define LXGS_UNIT_CONTACTS_CAP 0x80u
#define LXGS_UNIT_STANDIN_BYTES 0xd0u

#define LXGS_BUCKETS (1u << 14)
#define LXGS_CHUNK (4u * 1024u * 1024u)
#define LXGS_IDS_MAX (1u << 18)

#define GRAVIDAR_OVERLAP_OFF 0
#define GRAVIDAR_OVERLAP_SHADOW 5

typedef void *(*lxgs_lookup_fn)(void *, uint64_t);
typedef unsigned char *(*lxgs_map_insert_fn)(void *, const uint64_t *);

typedef struct lxgs_entry {
    struct lxgs_entry *next;
    uint64_t id;
    void *unit;
    void *pinned;
    uint64_t count;
    double time[3];
    uint64_t ids[];
} lxgs_entry;

typedef struct {
    lxgs_entry *head;
    uint64_t gen;
} lxgs_bucket;

typedef struct lxgs_chunk {
    struct lxgs_chunk *next;
    size_t size;
    size_t used;
    size_t pad;
} lxgs_chunk;

#define LXGS_TLS_SLOTS 64u

typedef struct {
    unsigned char unit[LXGS_UNIT_STANDIN_BYTES] __attribute__((aligned(16)));
    uint64_t *scratch;
    size_t scratch_cap;
    volatile DWORD tid;
    int ready;
} __attribute__((aligned(64))) lxgs_tls_slot;

static volatile LONG gravidar_overlap_mode;
static int gravidar_pending;
static uint64_t gravidar_overlap_kicks, gravidar_overlap_joins, gravidar_overlap_wait_us,
        gravidar_overlap_sum_wait_us, gravidar_overlap_idle;

static SRWLOCK lxgs_lock = SRWLOCK_INIT;
static lxgs_bucket *lxgs_table;
static lxgs_chunk *lxgs_chunks, *lxgs_chunk_now;
static uint64_t lxgs_gen, lxgs_entries, lxgs_max_entries, lxgs_ids, lxgs_max_ids, lxgs_chunk_count;
static uint64_t lxgs_windows;
static volatile LONG lxgs_open, lxgs_active;
static volatile int32_t lxgs_pins_window;
static volatile int64_t lxgs_lookups, lxgs_shadowed, lxgs_cors, lxgs_cows, lxgs_replaced, lxgs_pins,
        lxgs_failures;
static int lxgs_installed, lxgs_restored;
static unsigned char *lxgs_page;
static unsigned char lxgs_orig_refresh[5], lxgs_patch_refresh[5];
static unsigned char lxgs_orig_act[5], lxgs_patch_act[5];
static unsigned char lxgs_orig_pas[5], lxgs_patch_pas[5];
static int lxgs_patch_refresh_on, lxgs_patch_act_on, lxgs_patch_pas_on;
static lxgs_tls_slot lxgs_tls[LXGS_TLS_SLOTS];

static lxgs_tls_slot *lxgs_tls_get(void) {
    const DWORD self = GetCurrentThreadId();
    unsigned idx = (self * 2654435761u) & (LXGS_TLS_SLOTS - 1u);
    for (unsigned n = 0; n < LXGS_TLS_SLOTS; n++, idx = (idx + 1u) & (LXGS_TLS_SLOTS - 1u)) {
        DWORD owner = __atomic_load_n(&lxgs_tls[idx].tid, __ATOMIC_ACQUIRE);
        if (owner == self) {
            return &lxgs_tls[idx];
        }
        if (owner == 0) {
            DWORD expected = 0;
            if (__atomic_compare_exchange_n(&lxgs_tls[idx].tid, &expected, self, 0, __ATOMIC_ACQ_REL,
                                            __ATOMIC_ACQUIRE)) {
                return &lxgs_tls[idx];
            }
            if (expected == self) {
                return &lxgs_tls[idx];
            }
        }
    }
    return NULL;
}

static inline unsigned lxgs_slot(uint64_t id) {
    return (unsigned)((id * 0x9e3779b97f4a7c15ULL) >> 50);
}

static void lxgs_fail(void) {
    InterlockedIncrement64(&lxgs_failures);
    InterlockedIncrement64(&gravidar_failures);
}

static inline int lxgs_enter(void) {
    if (!__atomic_load_n(&lxgs_open, __ATOMIC_ACQUIRE)) {
        return 0;
    }
    __atomic_add_fetch(&lxgs_active, 1, __ATOMIC_SEQ_CST);
    if (!__atomic_load_n(&lxgs_open, __ATOMIC_SEQ_CST)) {
        __atomic_sub_fetch(&lxgs_active, 1, __ATOMIC_SEQ_CST);
        return 0;
    }
    return 1;
}

static inline void lxgs_leave(void) {
    __atomic_sub_fetch(&lxgs_active, 1, __ATOMIC_SEQ_CST);
}

static void *lxgs_alloc(size_t bytes) {
    bytes = (bytes + 15u) & ~(size_t)15u;
    if (bytes > LXGS_CHUNK - sizeof(lxgs_chunk)) {
        return NULL;
    }
    lxgs_chunk *c = lxgs_chunk_now;
    if (!c || c->used + bytes > c->size) {
        lxgs_chunk *next = c ? c->next : lxgs_chunks;
        if (!next) {
            void *mem = mmap(NULL, LXGS_CHUNK, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
            if (mem == MAP_FAILED) {
                return NULL;
            }
            next = (lxgs_chunk *)mem;
            next->next = NULL;
            next->size = LXGS_CHUNK - sizeof(lxgs_chunk);
            if (c) {
                c->next = next;
            } else {
                lxgs_chunks = next;
            }
            ++lxgs_chunk_count;
        }
        next->used = 0;
        lxgs_chunk_now = c = next;
    }
    void *p = (unsigned char *)c + sizeof(lxgs_chunk) + c->used;
    c->used += bytes;
    return p;
}

static lxgs_entry *lxgs_find(uint64_t id, const void *unit) {
    const lxgs_bucket *b = &lxgs_table[lxgs_slot(id)];
    if (b->gen != lxgs_gen) {
        return NULL;
    }
    for (lxgs_entry *e = b->head; e; e = e->next) {
        if (e->id == id && e->unit == unit) {
            return e;
        }
    }
    return NULL;
}

static void lxgs_link(lxgs_entry *e) {
    lxgs_bucket *b = &lxgs_table[lxgs_slot(e->id)];
    if (b->gen != lxgs_gen) {
        b->gen = lxgs_gen;
        b->head = NULL;
    }
    e->next = b->head;
    b->head = e;
    ++lxgs_entries;
    if (lxgs_entries > lxgs_max_entries) {
        lxgs_max_entries = lxgs_entries;
    }
}

static int lxgs_capture(lxgs_tls_slot *slot, void *unit, double time_out[3], uint64_t *count_out) {
    if (!slot) {
        return 0;
    }
    unsigned char *u = (unsigned char *)unit;
    for (;;) {
        lxg_lock(u + LXG_UNIT_LOCK);
        const uint64_t *begin = NULL, *end = NULL;
        memcpy(&begin, u + LXGS_UNIT_CONTACTS_BEGIN, 8);
        memcpy(&end, u + LXGS_UNIT_CONTACTS_END, 8);
        const uintptr_t span = (uintptr_t)end - (uintptr_t)begin;
        if (end < begin || (!begin && end) || (span & 7u) || span / 8u > LXGS_IDS_MAX) {
            lxg_unlock(u + LXG_UNIT_LOCK);
            return 0;
        }
        const size_t n = (size_t)(span / 8u);
        if (n <= slot->scratch_cap) {
            memcpy(time_out, u + LXG_UNIT_TIMES, 24);
            if (n) {
                memcpy(slot->scratch, begin, n * 8u);
            }
            lxg_unlock(u + LXG_UNIT_LOCK);
            *count_out = (uint64_t)n;
            return 1;
        }
        lxg_unlock(u + LXG_UNIT_LOCK);
        const size_t want = n + n / 2u + 64u;
        uint64_t *grown = (uint64_t *)realloc(slot->scratch, want * 8u);
        if (!grown) {
            return 0;
        }
        slot->scratch = grown;
        slot->scratch_cap = want;
    }
}

static const lxgs_entry *lxgs_snap(lxgs_tls_slot *slot, uint64_t id, void *unit, volatile int64_t *counter) {
    AcquireSRWLockShared(&lxgs_lock);
    lxgs_entry *e = lxgs_find(id, unit);
    ReleaseSRWLockShared(&lxgs_lock);
    if (e) {
        return e;
    }
    double times[3];
    uint64_t n = 0;
    if (!lxgs_capture(slot, unit, times, &n)) {
        return NULL;
    }
    AcquireSRWLockExclusive(&lxgs_lock);
    e = lxgs_find(id, unit);
    if (!e && (e = (lxgs_entry *)lxgs_alloc(sizeof(lxgs_entry) + (size_t)n * 8u))) {
        e->id = id;
        e->unit = unit;
        e->pinned = NULL;
        e->count = n;
        memcpy(e->time, times, 24);
        if (n) {
            memcpy(e->ids, slot->scratch, (size_t)n * 8u);
        }
        lxgs_link(e);
        lxgs_ids += n;
        if (lxgs_ids > lxgs_max_ids) {
            lxgs_max_ids = lxgs_ids;
        }
        InterlockedIncrement64(counter);
    }
    ReleaseSRWLockExclusive(&lxgs_lock);
    return e;
}

static int lxgs_pin(uint64_t id, void *unit) {
    AcquireSRWLockExclusive(&lxgs_lock);
    lxgs_entry *e = lxgs_find(id, NULL);
    if (!e && (e = (lxgs_entry *)lxgs_alloc(sizeof(lxgs_entry)))) {
        e->id = id;
        e->unit = NULL;
        e->pinned = unit;
        e->count = 0;
        memset(e->time, 0, sizeof(e->time));
        lxgs_link(e);
        __atomic_add_fetch(&lxgs_pins_window, 1, __ATOMIC_RELEASE);
        InterlockedIncrement64(&lxgs_pins);
    }
    ReleaseSRWLockExclusive(&lxgs_lock);
    return e != NULL;
}

/* Hook for AvoidanceCache::Refresh's call to Gravidar::FindUnit (0x142ca4d, bucket lock held). */
static void *lxg_shadow_lookup(void *worker, uint64_t id) {
    const lxgs_lookup_fn original = (lxgs_lookup_fn)(void *)LX(LXG_UNIT_LOOKUP_VA);
    if (!lxgs_enter()) {
        return original(worker, id);
    }
    InterlockedIncrement64(&lxgs_lookups);
    const lxgs_entry *pin = NULL;
    void *unit = NULL;
    if (__atomic_load_n(&lxgs_pins_window, __ATOMIC_ACQUIRE) != 0) {
        AcquireSRWLockShared(&lxgs_lock);
        pin = lxgs_find(id, NULL);
        unit = pin ? pin->pinned : NULL;
        ReleaseSRWLockShared(&lxgs_lock);
    }
    if (!pin) {
        unit = original(worker, id);
    }
    void *active_vt = (void *)LX(LXG_UNIT_VTABLE);
    void *vt = pin ? active_vt : NULL;
    if (unit && !pin) {
        memcpy(&vt, unit, 8);
    }
    if (!unit || vt != active_vt) {
        lxgs_leave();
        return unit;
    }
    lxgs_tls_slot *s = lxgs_tls_get();
    const lxgs_entry *e = lxgs_snap(s, id, unit, &lxgs_cors);
    if (!e || !s) {
        lxgs_fail();
        lxgs_leave();
        return pin ? NULL : unit;
    }
    if (!s->ready) {
        memset(s->unit, 0, sizeof(s->unit));
        ((void (*)(void *))(void *)LX(LXGS_MUTEX_INIT_VA))(s->unit + LXG_UNIT_LOCK);
        s->ready = 1;
    }
    const uint64_t *begin = e->ids, *end = e->ids + e->count;
    memcpy(s->unit, &active_vt, 8);
    memcpy(s->unit + 8, &id, 8);
    memcpy(s->unit + LXGS_UNIT_CONTACTS_BEGIN, &begin, 8);
    memcpy(s->unit + LXGS_UNIT_CONTACTS_END, &end, 8);
    memcpy(s->unit + LXGS_UNIT_CONTACTS_CAP, &end, 8);
    memcpy(s->unit + LXG_UNIT_TIMES, e->time, 24);
    InterlockedIncrement64(&lxgs_shadowed);
    lxgs_leave();
    return s->unit;
}

/* Hook for active unit replace (0x10fc9fc, bucket lock held): snapshot & pin before replace. */
static unsigned char *lxg_shadow_map_insert_active(void *tree, const uint64_t *id_ptr) {
    const lxgs_map_insert_fn original = (lxgs_map_insert_fn)(void *)LX(LXGS_MAP_INSERT_VA);
    unsigned char *node = original(tree, id_ptr);
    if (!node || !id_ptr || !lxgs_enter()) {
        return node;
    }
    void *old = NULL;
    memcpy(&old, node + 0x28, 8);
    if (old) {
        void *vt = NULL;
        memcpy(&vt, old, 8);
        if (vt == (void *)LX(LXG_UNIT_VTABLE)) {
            uint64_t id = *id_ptr;
            lxgs_tls_slot *s = lxgs_tls_get();
            if (!lxgs_snap(s, id, old, &lxgs_replaced) || !lxgs_pin(id, old)) {
                lxgs_fail();
            }
        }
    }
    lxgs_leave();
    return node;
}

/* Forward declarations for gate_radar_walk.h composition at 0x1caf169. */
static unsigned char *lxrw_warm_lookup(void *tree, const uint64_t *id_ptr);
static void lxrw_warm_handover_to_shadow(void);

/* Hook for passive unit create/check (0x1caf169, bucket lock held):
 * X4 only replaces node+0x28 when *(uint32_t*)(old + 0x64) != 0; otherwise it leaves old intact. */
static unsigned char *lxg_shadow_map_insert_passive(void *tree, const uint64_t *id_ptr) {
    unsigned char *node = lxrw_warm_lookup(tree, id_ptr);
    if (!node || !id_ptr || !lxgs_enter()) {
        return node;
    }
    unsigned char *old = NULL;
    memcpy(&old, node + 0x28, 8);
    if (old) {
        uint32_t replace_flag = 0;
        memcpy(&replace_flag, old + 0x64, 4);
        if (replace_flag != 0) {
            void *vt = NULL;
            memcpy(&vt, old, 8);
            if (vt == (void *)LX(LXG_UNIT_VTABLE)) {
                uint64_t id = *id_ptr;
                lxgs_tls_slot *s = lxgs_tls_get();
                if (!lxgs_snap(s, id, old, &lxgs_replaced) || !lxgs_pin(id, old)) {
                    lxgs_fail();
                }
            }
        }
    }
    lxgs_leave();
    return node;
}

/* Copy-on-write hook called from gravidar_unit before ActiveGravidarUnit::Apply mutates the unit. */
static void lxg_shadow_cow(void *unit) {
    if (!lxgs_installed || !lxgs_enter()) {
        return;
    }
    uint64_t id = 0;
    memcpy(&id, (const unsigned char *)unit + 8, 8);
    if (!lxgs_snap(lxgs_tls_get(), id, unit, &lxgs_cows)) {
        lxgs_fail();
    }
    lxgs_leave();
}

static void lxg_shadow_window_open(void) {
    if (!lxgs_installed) {
        return;
    }
    AcquireSRWLockExclusive(&lxgs_lock);
    if (!++lxgs_gen) {
        memset(lxgs_table, 0, LXGS_BUCKETS * sizeof(*lxgs_table));
        lxgs_gen = 1;
    }
    lxgs_chunk_now = NULL;
    lxgs_entries = lxgs_ids = 0;
    __atomic_store_n(&lxgs_pins_window, 0, __ATOMIC_RELEASE);
    ReleaseSRWLockExclusive(&lxgs_lock);
    ++lxgs_windows;
    __atomic_store_n(&lxgs_open, 1, __ATOMIC_SEQ_CST);
}

static void lxg_shadow_window_close(void) {
    if (!__atomic_load_n(&lxgs_open, __ATOMIC_ACQUIRE)) {
        return;
    }
    __atomic_store_n(&lxgs_open, 0, __ATOMIC_SEQ_CST);
    for (unsigned spins = 0; __atomic_load_n(&lxgs_active, __ATOMIC_SEQ_CST); spins++) {
        if (spins < 4096u) {
            YieldProcessor();
        } else {
            sched_yield();
        }
    }
}

static int lxgs_call5_swap(void *site, const unsigned char expected[5], const unsigned char put[5]) {
    if (!site) {
        return 0;
    }
    pthread_mutex_lock(&gate_code_lock);
    int ok = 0;
    if (memcmp(site, expected, 5) == 0) {
        uintptr_t page = (uintptr_t)site & ~(uintptr_t)(GATE_PAGE - 1u);
        size_t span = ((uintptr_t)site + 5u - page > GATE_PAGE) ? (2u * GATE_PAGE) : GATE_PAGE;
        if (mprotect((void *)page, span, PROT_READ | PROT_WRITE | PROT_EXEC) == 0) {
            memcpy(site, put, 5);
            __builtin___clear_cache((char *)site, (char *)site + 5);
            ok = mprotect((void *)page, span, PROT_READ | PROT_EXEC) == 0;
        }
    }
    pthread_mutex_unlock(&gate_code_lock);
    return ok;
}

static int lxgs_prepare_call5(uintptr_t site_va, uintptr_t target_va, unsigned char *stub,
                              unsigned char orig[5], unsigned char patched[5]) {
    unsigned char *site = LX(site_va);
    if (!site || site[0] != 0xe8) {
        return 0;
    }
    int32_t orig_rel = 0;
    memcpy(&orig_rel, site + 1, 4);
    if ((uintptr_t)(site + 5) + (intptr_t)orig_rel != (uintptr_t)LX(target_va)) {
        return 0;
    }
    intptr_t dist = (intptr_t)stub - (intptr_t)(site + 5);
    if (dist < INT32_MIN || dist > INT32_MAX) {
        return 0;
    }
    memcpy(orig, site, 5);
    patched[0] = 0xe8;
    int32_t rel = (int32_t)dist;
    memcpy(patched + 1, &rel, 4);
    return 1;
}

static int lxg_shadow_owned(void) {
    if (!lxgs_installed) {
        return 1;
    }
    return (!lxgs_patch_refresh_on || memcmp(LX(LXGS_REFRESH_CALL_VA), lxgs_patch_refresh, 5) == 0) &&
           (!lxgs_patch_act_on || memcmp(LX(LXGS_ACTIVE_CREATE_CALL_VA), lxgs_patch_act, 5) == 0) &&
           (!lxgs_patch_pas_on || memcmp(LX(LXGS_PASSIVE_CREATE_CALL_VA), lxgs_patch_pas, 5) == 0);
}

static void lxg_shadow_restore(void) {
    lxg_shadow_window_close();
    if (!lxgs_installed && !lxgs_patch_refresh_on && !lxgs_patch_act_on && !lxgs_patch_pas_on) {
        return;
    }
    if (lxgs_patch_refresh_on &&
        lxgs_call5_swap(LX(LXGS_REFRESH_CALL_VA), lxgs_patch_refresh, lxgs_orig_refresh)) {
        lxgs_patch_refresh_on = 0;
    }
    if (lxgs_patch_act_on &&
        lxgs_call5_swap(LX(LXGS_ACTIVE_CREATE_CALL_VA), lxgs_patch_act, lxgs_orig_act)) {
        lxgs_patch_act_on = 0;
    }
    if (lxgs_patch_pas_on &&
        lxgs_call5_swap(LX(LXGS_PASSIVE_CREATE_CALL_VA), lxgs_patch_pas, lxgs_orig_pas)) {
        lxgs_patch_pas_on = 0;
    }
    lxgs_restored = !lxgs_patch_refresh_on && !lxgs_patch_act_on && !lxgs_patch_pas_on;
    if (lxgs_restored) {
        lxgs_installed = 0;
    }
}

static int lxg_shadow_install(void) {
    if (lxgs_installed) {
        return 1;
    }
    if (!lxgs_table) {
        lxgs_table = (lxgs_bucket *)calloc(LXGS_BUCKETS, sizeof(*lxgs_table));
        if (!lxgs_table) {
            return 0;
        }
    }
    if (!lxgs_page) {
        lxgs_page = gate_near_page(LX(LXGS_REFRESH_CALL_VA));
        if (!lxgs_page) {
            return 0;
        }
        memset(lxgs_page, 0xcc, GATE_PAGE);
        lxw_jump_write(lxgs_page + 0x00, (void *)lxg_shadow_lookup);
        lxw_jump_write(lxgs_page + 0x10, (void *)lxg_shadow_map_insert_active);
        lxw_jump_write(lxgs_page + 0x20, (void *)lxg_shadow_map_insert_passive);
        if (mprotect(lxgs_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
            munmap(lxgs_page, GATE_PAGE);
            lxgs_page = NULL;
            return 0;
        }
    }
    lxrw_warm_handover_to_shadow();
    if (!lxgs_prepare_call5(LXGS_REFRESH_CALL_VA, LXG_UNIT_LOOKUP_VA, lxgs_page + 0x00, lxgs_orig_refresh,
                            lxgs_patch_refresh) ||
        !lxgs_prepare_call5(LXGS_ACTIVE_CREATE_CALL_VA, LXGS_MAP_INSERT_VA, lxgs_page + 0x10, lxgs_orig_act,
                            lxgs_patch_act) ||
        !lxgs_prepare_call5(LXGS_PASSIVE_CREATE_CALL_VA, LXGS_MAP_INSERT_VA, lxgs_page + 0x20, lxgs_orig_pas,
                            lxgs_patch_pas)) {
        return 0;
    }
    lxgs_patch_refresh_on = lxgs_call5_swap(LX(LXGS_REFRESH_CALL_VA), lxgs_orig_refresh, lxgs_patch_refresh);
    lxgs_patch_act_on =
            lxgs_patch_refresh_on &&
            lxgs_call5_swap(LX(LXGS_ACTIVE_CREATE_CALL_VA), lxgs_orig_act, lxgs_patch_act);
    lxgs_patch_pas_on =
            lxgs_patch_act_on &&
            lxgs_call5_swap(LX(LXGS_PASSIVE_CREATE_CALL_VA), lxgs_orig_pas, lxgs_patch_pas);
    if (!lxgs_patch_pas_on) {
        lxg_shadow_restore();
        return 0;
    }
    lxgs_installed = 1;
    lxgs_restored = 0;
    return 1;
}

static int lxg_overlap_arm(const char *mode, size_t len) {
    if (!mode || len != 6 || memcmp(mode, "shadow", 6) != 0) {
        return 0;
    }
    if (__atomic_load_n(&gravidar_overlap_mode, __ATOMIC_ACQUIRE) == GRAVIDAR_OVERLAP_SHADOW) {
        return 1;
    }
    /* Safe to arm any time before the first Gravidar pass kicks (including tick 1 lxg_before_release
     * where stats.issued is already 1, while Gravidar is idle and pathing has not released yet). */
    if (!gravidar_installed || !stats.active || gravidar_frames || gravidar_pending) {
        return 0;
    }
    if (!lxg_shadow_install()) {
        return 0;
    }
    __atomic_store_n(&gravidar_overlap_mode, GRAVIDAR_OVERLAP_SHADOW, __ATOMIC_SEQ_CST);
    return 1;
}

static void lxg_overlap_env_once(void) {
    static int checked;
    if (checked || __atomic_load_n(&gravidar_overlap_mode, __ATOMIC_ACQUIRE) != GRAVIDAR_OVERLAP_OFF) {
        return;
    }
    if (!gravidar_installed || !stats.active) {
        return;
    }
    checked = 1;
    const char *env = getenv("X4MP_GRAVIDAR_OVERLAP");
    if (env && env[0]) {
        if (!strcmp(env, "shadow") && !gravidar_frames && !gravidar_pending) {
            (void)lxg_overlap_arm("shadow", 6);
        }
        return;
    }
    /* Default ON for headless native Linux servers (100% lockstep-identical shadow overlap);
     * opt out with X4MP_GRAVIDAR_OVERLAP=0 or X4MP_GRAVIDAR_OVERLAP=off. */
    const char *hl = getenv("X4LS_HEADLESS");
    if (hl && (hl[0] == '1' || hl[0] == 't' || hl[0] == 'T' || hl[0] == 'y' || hl[0] == 'Y') &&
        !gravidar_frames && !gravidar_pending) {
        (void)lxg_overlap_arm("shadow", 6);
    }
}

static int lxg_overlap_status(char *out, size_t capacity) {
    const LONG mode = __atomic_load_n(&gravidar_overlap_mode, __ATOMIC_ACQUIRE);
    const char *name = mode == GRAVIDAR_OVERLAP_SHADOW ? "shadow" : "off";
    int n = snprintf(out, capacity,
                     "armed=%d mode=%s pending=%d kicks=%llu joins=%llu wait_us=%llu sum_wait_us=%llu "
                     "idle=%llu shadow_installed=%d windows=%llu lookups=%lld shadowed=%lld cors=%lld "
                     "cows=%lld replaced=%lld pins=%lld max_entries=%llu max_ids=%llu chunks=%llu "
                     "failures=%lld restored=%d",
                     (int)mode, name, gravidar_pending, (unsigned long long)gravidar_overlap_kicks,
                     (unsigned long long)gravidar_overlap_joins, (unsigned long long)gravidar_overlap_wait_us,
                     (unsigned long long)gravidar_overlap_sum_wait_us, (unsigned long long)gravidar_overlap_idle,
                     lxgs_installed, (unsigned long long)lxgs_windows, (long long)lxgs_lookups,
                     (long long)lxgs_shadowed, (long long)lxgs_cors, (long long)lxgs_cows,
                     (long long)lxgs_replaced, (long long)lxgs_pins, (unsigned long long)lxgs_max_entries,
                     (unsigned long long)lxgs_max_ids, (unsigned long long)lxgs_chunk_count,
                     (long long)lxgs_failures, lxgs_restored);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

#endif

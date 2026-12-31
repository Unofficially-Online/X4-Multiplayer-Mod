/* Nav octrees, part: the input snapshot. */

/* The session's shapes, each worked out once, on cores of their own (rust perf/octree_store). */
#ifdef X4_RUST_BRIDGE
extern int32_t x4octs_on(void);
extern void x4octs_offer(uintptr_t parts, uint32_t count, uintptr_t bounds, uint32_t flag);
extern uint64_t x4octs_ticket(uintptr_t parts, uint32_t count, uintptr_t bounds, uint32_t flag);
extern uintptr_t x4octs_take(uint64_t ticket);
extern void x4octs_give(uint64_t ticket, uintptr_t octree);
extern void x4octs_clear(void);
extern void x4octs_end(void);
#else /* a C build has no store: every octree comes from X4's own builder */
static int32_t x4octs_on(void) {
    return 0;
}
static void x4octs_offer(uintptr_t parts, uint32_t count, uintptr_t bounds, uint32_t flag) {
    (void)parts;
    (void)count;
    (void)bounds;
    (void)flag;
}
static uint64_t x4octs_ticket(uintptr_t parts, uint32_t count, uintptr_t bounds, uint32_t flag) {
    (void)parts;
    (void)count;
    (void)bounds;
    (void)flag;
    return 0;
}
static uintptr_t x4octs_take(uint64_t ticket) {
    (void)ticket;
    return 0;
}
static void x4octs_give(uint64_t ticket, uintptr_t octree) {
    (void)ticket;
    (void)octree;
}
static void x4octs_clear(void) {
}
static void x4octs_end(void) {
}
#endif

/* ---- The input snapshot ---- */

static unsigned noct_snap_slot(uint64_t key) {
    uint64_t h = key * 0xc2b2ae3d27d4eb4full;
    return (unsigned)(h >> 48) & (NOCT_SNAPS - 1);
}
static noct_snap *noct_snap_find(uint64_t key) {
    for (unsigned i = noct_snap_slot(key), n = 0; n < NOCT_SNAPS; i = (i + 1) & (NOCT_SNAPS - 1), n++) {
        if (noct_snaps[i].state == NOCT_S_FREE) {
            return NULL;
        }
        if (noct_snaps[i].key == key) {
            return &noct_snaps[i];
        }
    }
    return NULL;
}
static void noct_snap_erase(noct_snap *e) {
    unsigned i = (unsigned)(e - noct_snaps), j = i;
    free(e->parts);
    memset(&noct_snaps[i], 0, sizeof(noct_snaps[i]));
    --noct_snap_count;
    for (;;) {
        j = (j + 1) & (NOCT_SNAPS - 1);
        if (noct_snaps[j].state == NOCT_S_FREE) {
            return;
        }
        unsigned home = noct_snap_slot(noct_snaps[j].key);
        if ((j > i && (home <= i || home > j)) || (j < i && home <= i && home > j)) {
            noct_snaps[i] = noct_snaps[j];
            memset(&noct_snaps[j], 0, sizeof(noct_snaps[j]));
            i = j;
        }
    }
}
/* Under the lock: a request marks (object, flag) for the next join's snapshot. */
static void noct_snap_note(uint64_t id, uint32_t flag) {
    uint64_t key = id * 2 + (flag & 1u);
    if (!noct_snapshot || !id || noct_snap_find(key)) {
        return;
    }
    if (noct_snap_count >= NOCT_SNAPS * 3 / 4 || noct_snap_fresh_count >= NOCT_FRESH) {
        noct_fail("snapshots_full");
        return;
    }
    unsigned i = noct_snap_slot(key);
    while (noct_snaps[i].state != NOCT_S_FREE) {
        i = (i + 1) & (NOCT_SNAPS - 1);
    }
    memset(&noct_snaps[i], 0, sizeof(noct_snaps[i]));
    noct_snaps[i].key = key;
    noct_snaps[i].state = NOCT_S_PENDING;
    noct_bloom_mark(id);
    ++noct_snap_count;
    noct_snap_fresh[noct_snap_fresh_count++] = key;
    if (noct_snap_event) {
        ResetEvent(noct_snap_event); /* the last join left it set: the builder thread would wait in a circle */
    }
}
/* Under the lock: an invalidation drops the object's snapshots. */
static void noct_snap_drop(uint64_t id) {
    for (unsigned flag = 0; flag < 2; flag++) {
        noct_snap *e = noct_snap_find(id * 2 + flag);
        if (e) {
            noct_snap_erase(e);
            ++noct_snap_dropped;
        }
    }
}
static void noct_shapes_clear(void); /* shapes.h */
/* At arm: every snapshot dropped. */
static void noct_snap_clear(void) {
    for (unsigned i = 0; i < NOCT_SNAPS; i++) {
        free(noct_snaps[i].parts);
    }
    memset(noct_snaps, 0, sizeof(noct_snaps));
    noct_snap_count = 0;
    noct_snap_fresh_count = 0;
    noct_shapes_clear();
    noct_models_clear();
    x4octs_clear();
}
/* The engine's per-thread block (TLS slot 0, as gs:[0x58] in X4); its +0x314 is the thread's bank view.
 * Unit tests point noct_view_override at a buffer of their own. */
#include "determinism/navigation/nav_octree/c_shared.h"
static unsigned char *noct_tls_block(void) {
    if (noct_view_override) {
        return noct_view_override;
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return slots ? (unsigned char *)slots[0] : NULL;
}
/* The engine's release of a reference taken by 0x86fc70 (count +0x40, state +0x44, holder +0x38). */
static void noct_object_release(unsigned char *object) {
    if (InterlockedDecrement((volatile LONG *)(object + X4_OFF_COMPONENT_REFERENCE_COUNT))) {
        return;
    }
    if (InterlockedCompareExchange((volatile LONG *)(object + X4_OFF_COMPONENT_REFERENCE_STATE), 3, 2) == 2) {
        void **holder = (void **)(object + 0x38);
        ((void (*)(void *))(*(void ***)holder)[0])(holder);
    }
}
/* The step's game time. The main thread's own clock is as old as the last picture it drew. */
static double noct_game_time(void) {
    return noct_view_override ? stats.game : *(volatile double *)(X4P(X4_RVA_TIMER_GAME_TIME));
}
/* What an octree is worked out from, as it stands now: in the scratch room until the next collection. */
typedef struct {
    unsigned char *parts;
    uint32_t count;
    unsigned char box[sizeof(((noct_snap *)0)->box)];
    uint64_t us;
} noct_parts;
/* Two numbers made of them, the same on every PC: which parts there are, whatever their order, and where each is. */
typedef struct {
    uint64_t names, places;
} noct_mark;
/* Join, main thread (MoveWorker parked): slot 1 on a scratch builder. 0: not whole, and the module has failed. */
static int noct_collect(void *object, unsigned flag, noct_parts *now) {
    unsigned char *tls = noct_tls_block();
    unsigned char *b = noct_scratch_builder, *begin = noct_snap_scratch,
                  *cap = noct_snap_scratch + (size_t)NOCT_SNAP_PARTS * NOCT_SNAP_ENTRY;
    memset(b, 0, NOCT_BUILDER_SIZE);
    memcpy(b + NOCT_B_OBJECT, &object, 8);
    b[0x180] = (unsigned char)flag;
    memcpy(b + 0x188, &begin, 8);
    memcpy(b + 0x190, &begin, 8);
    memcpy(b + 0x198, &cap, 8);
    LONG view = InterlockedCompareExchange(&noct_builder_view, 0, 0), saved = 0;
    double clock = 0;
    if (tls) {
        const double now_there = noct_game_time();
        memcpy(&clock, tls + X4_OFF_THREAD_STATE_GAME_TIME, 8);
        memcpy(tls + X4_OFF_THREAD_STATE_GAME_TIME, &now_there, 8);
        memcpy(&saved, tls + X4_OFF_THREAD_STATE_VIEW_SELECTOR, 4);
        noct_main_view = saved;
        LONG want = view >= 0 ? view : 0;
        memcpy(tls + X4_OFF_THREAD_STATE_VIEW_SELECTOR, &want, 4);
    }
    LARGE_INTEGER t0, t1, frequency;
    QueryPerformanceCounter(&t0);
    InterlockedExchange(&noct_collector, (LONG)GetCurrentThreadId());
    noct_slot1_original(b);
    InterlockedExchange(&noct_collector, 0);
    QueryPerformanceCounter(&t1);
    QueryPerformanceFrequency(&frequency);
    if (tls) {
        memcpy(tls + X4_OFF_THREAD_STATE_VIEW_SELECTOR, &saved, 4);
        memcpy(tls + X4_OFF_THREAD_STATE_GAME_TIME, &clock, 8);
    }
    unsigned char *got = NULL, *end = NULL;
    memcpy(&got, b + 0x188, 8);
    memcpy(&end, b + 0x190, 8);
    if (got != begin || end < begin || (size_t)(end - begin) % NOCT_SNAP_ENTRY) {
        return noct_fail("snapshot_parts"); /* never reached: the scratch never fills */
    }
    now->parts = begin;
    now->count = (uint32_t)((size_t)(end - begin) / NOCT_SNAP_ENTRY);
    memcpy(now->box, b + 0x20, sizeof(now->box));
    now->us = noct_us(t0, t1, frequency);
    return 1;
}
static int noct_keeps_own(void *object); /* shapes.h, as the next two */
static noct_mark noct_parts_mark(const noct_parts *now);
static void noct_shape_captured(uint64_t key, noct_mark mark);
/* Join, main thread (MoveWorker parked): the parts of every pending (object, flag). */
static void noct_snap_capture(uint64_t tick) {
    if (!noct_snapshot || !noct_lock_ready) {
        return;
    }
    static uint64_t keys[NOCT_FRESH];
    unsigned n;
    EnterCriticalSection(&noct_lock);
    n = noct_snap_fresh_count;
    memcpy(keys, noct_snap_fresh, n * sizeof(*keys));
    noct_snap_fresh_count = 0;
    if (n) {
        noct_models_open(tick);
    }
    LeaveCriticalSection(&noct_lock);
    if (!n) {
        return;
    }
    if (noct_snap_event) {
        ResetEvent(noct_snap_event);
    }
    for (unsigned k = 0; k < n; k++) {
        noct_roots[k] = 0;
        EnterCriticalSection(&noct_lock);
        noct_snap *e = noct_snap_find(keys[k]);
        int pending = e && e->state == NOCT_S_PENDING;
        LeaveCriticalSection(&noct_lock);
        if (!pending) {
            continue;
        }
        void *object = NULL;
        noct_lookup_original(&object, keys[k] >> 1);
        if (!object) {
            EnterCriticalSection(&noct_lock);
            if ((e = noct_snap_find(keys[k]))) {
                e->state = NOCT_S_GONE;
            }
            LeaveCriticalSection(&noct_lock);
            ++noct_snap_gone;
            continue;
        }
        noct_parts now;
        const int whole = noct_collect(object, (unsigned)(keys[k] & 1u), &now), own = noct_keeps_own(object);
        const noct_mark mark = whole && own ? noct_parts_mark(&now) : (noct_mark){0, 0};
        noct_roots[k] = noct_model_of(object);
        noct_object_release(object);
        if (!whole) {
            return;
        }
        const uint32_t count = now.count;
        const uint64_t us = now.us;
        unsigned char *parts = count ? malloc((size_t)count * NOCT_SNAP_ENTRY) : NULL;
        if (count && !parts) {
            noct_fail("snapshot_memory");
            return;
        }
        if (count) {
            memcpy(parts, now.parts, (size_t)count * NOCT_SNAP_ENTRY);
        }
        EnterCriticalSection(&noct_lock);
        if ((e = noct_snap_find(keys[k])) && e->state == NOCT_S_PENDING) {
            e->parts = parts;
            e->count = count;
            memcpy(e->box, now.box, sizeof(e->box));
            e->tick = tick;
            e->state = NOCT_S_CAPTURED;
            if (own) {
                noct_shape_captured(keys[k], mark);
            }
            parts = NULL;
            x4octs_offer((uintptr_t)e->parts, e->count, (uintptr_t)e->box, (uint32_t)(keys[k] & 1u));
            ++noct_snap_captured;
            noct_snap_us += us;
            if (us > noct_snap_max_us) {
                noct_snap_max_us = us;
            }
            if (count > noct_snap_max_parts) {
                noct_snap_max_parts = count;
            }
        }
        LeaveCriticalSection(&noct_lock);
        free(parts);
    }
    EnterCriticalSection(&noct_lock);
    noct_models_settle(keys, n, tick);
    LeaveCriticalSection(&noct_lock);
    if (InterlockedCompareExchange64(&noct_failures, 0, 0)) {
        return;
    }
    if (noct_snap_event) {
        SetEvent(noct_snap_event);
    }
}
static void noct_live_note(const unsigned char *builder); /* live_note.h */
/* How often a copy has been taken anew (under the lock), and how often it was when this thread's builder got its parts. */
static uint64_t noct_snap_turn;
static _Thread_local uint64_t noct_tls_turn;
/* Builder slot 1 (vtable entry): from the snapshot when the object has one. */
static void noct_slot1_with(noct_slot1_fn original, noct_append_fn append, unsigned char *builder) {
    noct_tls_snapshot = 0;
    if (!noct_snapshot || !noct_lock_ready || !noct_installed) {
        original(builder);
        return;
    }
    int main = GetCurrentThreadId() == main_thread;
    unsigned char *tls = noct_tls_block();
    if (!main && tls) {
        LONG view;
        memcpy(&view, tls + X4_OFF_THREAD_STATE_VIEW_SELECTOR, 4);
        InterlockedExchange(&noct_builder_view, view);
    }
    unsigned char *object = NULL;
    uint64_t id = 0;
    if (!created_read(builder + NOCT_B_OBJECT_READ, &object, 8) || !object ||
        !created_read(object + 8, &id, 8) || !id) {
        ++noct_snap_live;
        noct_live_note(builder);
        original(builder);
        return;
    }
    uint64_t key = id * 2 + (builder[0x180] & 1u);
    for (;;) {
        EnterCriticalSection(&noct_lock);
        if (noct_unwanted(key)) { /* its snapshot went with the request: no parts, and no octree */
            noct_tls_unwanted = 1;
            LeaveCriticalSection(&noct_lock);
            return;
        }
        const noct_snap *e = NULL;
        const int from = noct_model_source(key, noct_snap_find(key), &e);
        int state = e ? e->state : NOCT_S_FREE;
        if (from == NOCT_FROM_WAIT && !main) {
            state = NOCT_S_PENDING; /* the model's choice is not made before the join's captures are all in */
        }
        if (state == NOCT_S_CAPTURED) {
            noct_model_count_use(key);
            memcpy(builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_BOUNDS, e->box, sizeof(e->box));
            for (uint32_t i = 0; i < e->count; i++) {
                unsigned char *entry = e->parts + (size_t)i * NOCT_SNAP_ENTRY, *end = NULL, *cap = NULL;
                memcpy(&end, builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_PARTS_END, 8);
                memcpy(&cap, builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_PARTS_CAPACITY, 8);
                if (end != cap) {
                    memcpy(end, entry, NOCT_SNAP_ENTRY);
                    end += NOCT_SNAP_ENTRY;
                    memcpy(builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_PARTS_END, &end, 8);
                } else {
                    append(builder + X4_OFF_OBJECT_NAV_OCTREE_BUILDER_PARTS, end, entry, entry + 0x10);
                }
            }
            ++noct_snap_used;
            noct_tls_snapshot = 1;
            noct_tls_turn = noct_snap_turn;
            LeaveCriticalSection(&noct_lock);
            return;
        }
        int wait = state == NOCT_S_PENDING && !main && noct_installed &&
                   !InterlockedCompareExchange64(&noct_failures, 0, 0);
        if (wait) {
            ++noct_snap_waits;
        } else {
            noct_model_count_use(key); /* from the living object: own */
        }
        LeaveCriticalSection(&noct_lock);
        if (!wait) {
            break;
        }
        WaitForSingleObject(noct_snap_event, 50);
    }
    ++noct_snap_live;
    noct_live_note(builder);
    original(builder);
}
static void noct_slot1(void *builder) {
    noct_slot1_with(noct_slot1_original, noct_append_original, builder);
}
/* The request whose octree the builder works out; 0: none. */
static uint64_t noct_snap_request(const unsigned char *builder) {
    unsigned char *object = NULL;
    uint64_t id = 0;
    if (!created_read(builder + NOCT_B_OBJECT_READ, &object, 8) || !object ||
        !created_read(object + 8, &id, 8) || !id) {
        return 0;
    }
    return id * 2 + (builder[0x180] & 1u);
}
/* The ticket of the shape the builder's octree is worked out from; 0: none. turn: see noct_snap_turn. */
static uint64_t noct_snap_ticket(const unsigned char *builder, uint64_t *turn) {
    if (!x4octs_on() || !noct_snapshot || !noct_lock_ready || !noct_installed) {
        return 0;
    }
    const uint64_t key = noct_snap_request(builder);
    uint64_t ticket = 0;
    if (!key) {
        return 0;
    }
    EnterCriticalSection(&noct_lock);
    *turn = noct_snap_turn;
    const noct_snap *e = NULL;
    const int from = noct_model_source(key, noct_snap_find(key), &e);
    if (from != NOCT_FROM_WAIT && e && e->state == NOCT_S_CAPTURED) {
        ticket = x4octs_ticket((uintptr_t)e->parts, e->count, (uintptr_t)e->box, (uint32_t)(key & 1u));
    }
    LeaveCriticalSection(&noct_lock);
    return ticket;
}
/* The octree of the builder's object: a copy when its shape is worked out, else X4 works it out. It is kept under the ticket
 * only when it was worked out from the copy the ticket is for: a station's may be taken anew in between (shapes.h). */
static void *noct_snap_octree(noct_octree_fn original, void *builder) {
    uint64_t turn = 0;
    const uint64_t ticket = noct_snap_ticket(builder, &turn);
    void *octree = ticket ? (void *)x4octs_take(ticket) : NULL;
    if (octree) {
        noct_tls_snapshot = 1;
        EnterCriticalSection(&noct_lock);
        noct_model_count_use(noct_snap_request(builder));
        LeaveCriticalSection(&noct_lock);
        return octree;
    }
    octree = original(builder);
    if (ticket) {
        const int is_its = noct_tls_snapshot && noct_tls_turn == turn;
        x4octs_give(ticket, is_its ? (uintptr_t)octree : 0); /* 0: not to be kept */
    }
    return octree;
}

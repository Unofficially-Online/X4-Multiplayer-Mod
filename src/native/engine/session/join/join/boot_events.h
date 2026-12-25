/* Join part: the joiner's boot event passes held, and which kept events are due.
 * Included by session/join/join.h only. */

/* ---- The joiner's boot event passes held ---- */

/* native_gate_join_hold_boot_events: a load delivers the events due at its time before the first gated tick,
 * in two boot event passes; the session delivers them in its pass of T+1. The hold is by class: the classes
 * the session had due at T (EVQT, the rebuilt classes apart), computed at the package's load. From then to
 * the admission both pass calls go through join_boot_events (shared thunk slot 80, a rel32 CAS each). It
 * flushes the command queue, swaps every due event of those classes in its source's tree for a stand-in that
 * nobody listens to, and keeps the event. After the admission the kept events go back to their sources at
 * their times: the pass of T+1 delivers them. */
#define JOIN_BOOTEV_FN 0x99bb50u
#define JOIN_BOOTEV_THUNK 80u
#define JOIN_BOOTEV_SITES 2u
#ifndef X4MP_RUST_JOIN /* in Rust: patches_install.rs */
static const uint32_t join_bootev_site[JOIN_BOOTEV_SITES] = {0x9f0a43u, 0x9fdf86u};
static int32_t join_bootev_original[JOIN_BOOTEV_SITES], join_bootev_patched[JOIN_BOOTEV_SITES];
static int join_bootev_installed[JOIN_BOOTEV_SITES];
#endif /* X4MP_RUST_JOIN */
static int join_bootev_on;
static volatile LONG64 join_bootev_calls, join_bootev_held;
static void join_bootev_native(void) {
    ((void (*)(void))(void *)(X4P(JOIN_BOOTEV_FN)))();
}
static void (*join_bootev_fn)(void) = join_bootev_native; /* tests replace it */
#define JOIN_BOOTEV_CLASSES 16u
#define JOIN_BOOTEV_STANDIN_TYPE 0x7ffffff0
#define JOIN_BOOTEV_FLUSH 0x99abe0u /* U::EventSystem_FlushCommandQueue */
#ifndef X4MP_RUST_JOIN /* in Rust: events_hold.rs, dues_find.rs, attention_filter.rs */
static uint32_t join_bootev_class[JOIN_BOOTEV_CLASSES];
static unsigned join_bootev_nclasses;
#endif /* X4MP_RUST_JOIN */
typedef struct {
    unsigned char *source, *event;
    double time;
} join_bootev_item;
static join_bootev_item *join_bootev_items;
static uint32_t join_bootev_n, join_bootev_cap, join_bootev_reposted;
/* The stand-in: vtable, the count the pass would raise, a context of none. */
static void join_bootev_standin_free(void *self, int flags) {
    (void)flags;
    free(self);
}
static int join_bootev_standin_type(void *self) {
    (void)self;
    return JOIN_BOOTEV_STANDIN_TYPE;
}
static uint64_t join_bootev_standin_zero(void *self) {
    (void)self;
    return 0;
}
static void *join_bootev_standin_vt[8] = {(void *)join_bootev_standin_free, (void *)join_bootev_standin_type,
                                          (void *)join_bootev_standin_zero, (void *)join_bootev_standin_zero,
                                          (void *)join_bootev_standin_zero, (void *)join_bootev_standin_zero,
                                          (void *)join_bootev_standin_zero, (void *)join_bootev_standin_zero};
#ifndef X4MP_RUST_JOIN /* in Rust: events_hold.rs, dues_find.rs, attention_filter.rs */
/* The classes the session had due at T: its EVQT records at or before T's game time, the rebuilt classes
 * apart. */
static void join_bootev_classes(void) {
    double now;
    memcpy(&now, &join_rx.t.gate.game, 8);
    join_bootev_nclasses = 0;
    for (uint32_t i = 0; i < join_rx.t.nevqt; i++) {
        const join_evqt_rec *r = &join_rx.t.evqt[i];
        double t;
        memcpy(&t, &r->time, 8);
        unsigned k = 0;
        if (!r->cls || (r->flags & JOIN_EVQT_PAYLOAD) || t > now + 1e-9 || join_evqt_is_rebuilt(r->cls)) {
            continue;
        }
        while (k < join_bootev_nclasses && join_bootev_class[k] != r->cls) {
            ++k;
        }
        if (k == join_bootev_nclasses && k < JOIN_BOOTEV_CLASSES) {
            join_bootev_class[join_bootev_nclasses++] = r->cls;
        }
    }
}
/* native_gate_join_hold_all_events, with native_gate_join_bootev_session: the hold keeps every due event of
 * any class, and the session filter gives back only what the session had due. A bay's load posted a fence
 * animation event the session never had; held by class or delivered at the boot, it led to a nav mesh rebuild
 * apart. */
static int join_bootev_all;
static int join_bootev_held_class(uintptr_t vt) {
    if (join_bootev_all) {
        return vt >= (uintptr_t)image &&
               X4R(vt) < JOIN_FLIGHT_IMAGE; /* any of X4's classes, never a stand-in */
    }
    for (unsigned k = 0; k < join_bootev_nclasses; k++) {
        if (vt == (uintptr_t)X4P(join_bootev_class[k])) {
            return 1;
        }
    }
    return 0;
}
/* Every due event of a held class swapped for a stand-in and kept. */
static void join_bootev_stash(void) {
    double now;
    memcpy(&now, &join_rx.t.gate.game, 8);
    uint64_t count = 0;
    unsigned char *node = NULL;
    if ((!join_bootev_nclasses && !join_bootev_all) || !join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) ||
        !count || !join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        return;
    }
    for (uint64_t i = 0; i < count && i < 200000u && node; i++, node = join_evq_next(node)) {
        double key = 0;
        unsigned char *src = NULL, *q = NULL, *e = NULL;
        uint64_t n = 0;
        if (!join_read(node + 0x20, &key, 8) || key > now + 1e-9) {
            break; /* the schedule by its sources' next times */
        }
        if (!join_read(node + 0x28, &src, 8) || !src || !join_read(src + 0x20, &q, 8) || !q ||
            !join_read(q + 0x28, &n, 8) || !join_read(q + 0x20, &e, 8)) {
            continue;
        }
        for (uint64_t k = 0; k < n && k < 4096u && e; k++, e = join_evq_next(e)) {
            unsigned char *ev = NULL;
            uintptr_t vt = 0;
            double t = 0;
            if (!join_read(e + 0x20, &t, 8) || t > now + 1e-9) {
                break;
            }
            if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &vt, 8) ||
                !join_bootev_held_class(vt)) {
                continue;
            }
            void **standin = calloc(1, 0x40);
            join_bootev_item it = {src, ev, t};
            if (!standin || !JOIN_PUSH(join_bootev_items, join_bootev_n, join_bootev_cap, it)) {
                free(standin);
                return;
            }
            standin[0] = (void *)join_bootev_standin_vt;
            *(void **)(e + 0x28) = standin;
        }
    }
}
#endif /* X4MP_RUST_JOIN */
/* Thunk slot 80: the boot event passes until the admission; during ATTN set's calls, SetAttention's PostEvent
 * sites, whose event is destroyed unheard (session/join/join_world.h join_attn_reconcile). */
static __attribute__((noinline)) void join_boot_events(void *source, unsigned char *event) {
    if (InterlockedCompareExchange(&join_attn_post_on, 0, 0)) {
        (void)source;
        if (event) {
            join_event_destroy(event);
        }
        InterlockedIncrement64(&join_attn_set_posted);
        return;
    }
    InterlockedIncrement64(&join_bootev_calls);
    if (join_rx.loaded && !join_rx.admitted && join_rx.t.version >= 13) {
        InterlockedIncrement64(&join_bootev_held);
        if (join_bootev_fn == join_bootev_native) {
            ((void (*)(void))(void *)(X4P(JOIN_BOOTEV_FLUSH)))(); /* the queued posts first */
        }
        join_bootev_stash();
    }
    join_bootev_fn();
}
#ifndef X4MP_RUST_JOIN /* in Rust: events_hold.rs, dues_find.rs, attention_filter.rs */
/* WARP: the place-th kept warp event of a source, in the order the stash kept them; their count. */
static unsigned char *join_bootev_warp(unsigned char *source, uint32_t place, uint32_t *n) {
    uint32_t seen = 0;
    unsigned char *hit = NULL;
    for (uint32_t i = 0; i < join_bootev_n; i++) {
        uintptr_t vt = 0;
        if (join_bootev_items[i].source != source || !join_read(join_bootev_items[i].event, &vt, 8) ||
            vt != (uintptr_t)X4P(JOIN_WARP_VTABLE)) {
            continue;
        }
        if (seen == place && !hit) {
            hit = join_bootev_items[i].event;
        }
        ++seen;
    }
    if (n) {
        *n = seen;
    }
    return hit;
}
#endif /* X4MP_RUST_JOIN */

/* ---- The events' due checks: ATTN set, EVQT, NPC payloads ---- */

/* ATTN set (session/join/join_world.h join_attn_reconcile): count_only remembers the schedule's due events,
 * stand-ins apart. Else every due event the count did not see, what the calls queued, is swapped for a
 * stand-in and destroyed, unless the session's EVQT names its source with that class due at T (kept, *kept).
 * The queue is flushed first. */
#define JOIN_ATTN_EVENT 0x2ba8160u /* U::ChangedAttentionEvent */
#define JOIN_ATTN_ADJ_EVENT 0x2ac1748u /* U::ChangedAdjacentZoneAttentionEvent */
static unsigned char **join_attn_seen;
static uint32_t join_attn_nseen, join_attn_seencap;
static int join_attn_ptr_cmp(const void *a, const void *b) {
    uintptr_t x = (uintptr_t)*(unsigned char *const *)a, y = (uintptr_t)*(unsigned char *const *)b;
    return x < y ? -1 : x > y;
}
#ifndef X4MP_RUST_JOIN /* in Rust: events_hold.rs, dues_find.rs, attention_filter.rs */
static int join_attn_was_seen(unsigned char *ev) {
    uint32_t lo = 0, hi = join_attn_nseen;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;
        if ((uintptr_t)join_attn_seen[mid] < (uintptr_t)ev) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    return lo < join_attn_nseen && join_attn_seen[lo] == ev;
}
/* Whether an event of the source `value` was due at T on the session: of class cls (0: any but the rebuilt
 * ones, join_evqt_is_rebuilt), the value a portable ID or, with runtime, the session's runtime ID. A portable ID and a runtime ID of two objects can be
 * the same number, so the record's flag must agree. */
static int join_evqt_source_due(uint64_t value, int runtime, uint32_t cls, double now) {
    uint32_t lo = 0, hi = join_rx.t.nevqt;
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;
        if (join_rx.t.evqt[mid].portable < value) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    for (uint32_t i = lo; i < join_rx.t.nevqt && join_rx.t.evqt[i].portable == value; i++) {
        const join_evqt_rec *r = &join_rx.t.evqt[i];
        double t;
        memcpy(&t, &r->time, 8);
        if ((cls ? r->cls == cls : !join_evqt_is_rebuilt(r->cls)) && !(r->flags & JOIN_EVQT_PAYLOAD) &&
            !(r->flags & JOIN_EVQT_RUNTIME) == !runtime && t <= now + 1e-9) {
            return 1;
        }
    }
    return 0;
}
static int join_evqt_session_due(uint64_t portable, uint32_t cls, double now) {
    return join_evqt_source_due(portable, 0, cls, now);
}
static int join_evqt_runtime_named(uint64_t saved, double now) {
    return saved && join_evqt_source_due(saved, 1, 0, now);
}
/* How many due events the session names by a runtime ID and the repost has to bring back. */
static uint32_t join_evqt_runtime_dues(double now) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < join_rx.t.nevqt; i++) {
        const join_evqt_rec *r = &join_rx.t.evqt[i];
        double t;
        memcpy(&t, &r->time, 8);
        n += (r->flags & JOIN_EVQT_RUNTIME) && !(r->flags & JOIN_EVQT_PAYLOAD) && t <= now + 1e-9 &&
             !join_evqt_is_rebuilt(r->cls);
    }
    return n;
}
/* The NPC created events the session had due at T, by their NPC: an EVQT PAYLOAD record of that class due at
 * T whose value is the NPC's portable ID, or, flagged RUNTIME, its runtime ID. */
static int join_evqt_payload_due(uint64_t value, int runtime, double now) {
    uint32_t lo = 0, hi = join_rx.t.nevqt;
    if (!value) {
        return 0;
    }
    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;
        if (join_rx.t.evqt[mid].portable < value) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    for (uint32_t i = lo; i < join_rx.t.nevqt && join_rx.t.evqt[i].portable == value; i++) {
        const join_evqt_rec *r = &join_rx.t.evqt[i];
        double t;
        memcpy(&t, &r->time, 8);
        if ((r->flags & JOIN_EVQT_PAYLOAD) && !(r->flags & JOIN_EVQT_RUNTIME) == !runtime &&
            r->cls == JOIN_NPC_CREATED_EVENT && t <= now + 1e-9) {
            return 1;
        }
    }
    return 0;
}
static uint32_t
join_npc_payloads(double now) { /* 0: a saver without PAYLOAD records, the hold re-posts as before */
    uint32_t n = 0;
    for (uint32_t i = 0; i < join_rx.t.nevqt; i++) {
        const join_evqt_rec *r = &join_rx.t.evqt[i];
        double t;
        memcpy(&t, &r->time, 8);
        if ((r->flags & JOIN_EVQT_PAYLOAD) && r->cls == JOIN_NPC_CREATED_EVENT && t <= now + 1e-9) {
            ++n;
        }
    }
    return n;
}
static int join_npc_event_is(const unsigned char *event) {
    uintptr_t vt = 0;
    return event && join_read(event, &vt, 8) && vt >= (uintptr_t)image && X4R(vt) == JOIN_NPC_CREATED_EVENT;
}
static int join_npc_event_session(const unsigned char *event, double now) {
    uint64_t npc = 0;
    unsigned klass = 0;
    if (!event || !join_read(event + JOIN_NPC_CREATED_NPC, &npc, 8) || !npc) {
        return 0;
    }
    return join_evqt_payload_due(join_key(npc, &klass), 0, now) || join_evqt_payload_due(npc, 1, now);
}
static uint64_t join_attn_events_drop(int count_only, uint64_t *kept) {
    double now;
    memcpy(&now, &join_rx.t.gate.game, 8);
    uint64_t count = 0, out = 0;
    unsigned char *node = NULL;
    if (join_bootev_fn == join_bootev_native) {
        ((void (*)(void))(void *)(X4P(JOIN_BOOTEV_FLUSH)))(); /* the queued posts first */
    }
    if (count_only) {
        join_attn_nseen = 0;
    }
    if (!join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) || !count ||
        !join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        if (!count_only) {
            free(join_attn_seen);
            join_attn_seen = NULL;
            join_attn_nseen = join_attn_seencap = 0;
        }
        return 0;
    }
    for (uint64_t i = 0; i < count && i < 200000u && node; i++, node = join_evq_next(node)) {
        double key = 0;
        unsigned char *src = NULL, *q = NULL, *e = NULL;
        uint64_t n = 0, runtime = 0;
        if (!join_read(node + 0x20, &key, 8) || key > now + 1e-9) {
            break;
        }
        if (!join_read(node + 0x28, &src, 8) || !src || !join_read(src + 0x20, &q, 8) || !q ||
            !join_read(q + 0x28, &n, 8) || !join_read(q + 0x20, &e, 8)) {
            continue;
        }
        for (uint64_t k = 0; k < n && k < 4096u && e; k++, e = join_evq_next(e)) {
            unsigned char *ev = NULL;
            uintptr_t vt = 0;
            double t = 0;
            if (!join_read(e + 0x20, &t, 8) || t > now + 1e-9) {
                break;
            }
            if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &vt, 8) ||
                vt == (uintptr_t)join_bootev_standin_vt) {
                continue;
            }
            if (count_only) {
                ++out;
                if (!JOIN_PUSH(join_attn_seen, join_attn_nseen, join_attn_seencap, ev)) {
                    return out;
                }
                continue;
            }
            if (join_attn_was_seen(ev)) {
                continue;
            }
            unsigned klass = 0;
            const uint64_t portable =
                    join_read(src + 8, &runtime, 8) && runtime ? join_key(runtime, &klass) : 0;
            if (portable && join_evqt_session_due(portable, (uint32_t)(X4R(vt)), now)) {
                if (kept) {
                    ++*kept;
                }
                continue;
            }
            void **standin = calloc(1, 0x40);
            if (!standin) {
                return out;
            }
            standin[0] = (void *)join_bootev_standin_vt;
            *(void **)(e + 0x28) = standin;
            join_event_destroy(ev);
            ++out;
        }
    }
    if (count_only) {
        if (join_attn_nseen > 1) {
            qsort(join_attn_seen, join_attn_nseen, sizeof(*join_attn_seen), join_attn_ptr_cmp);
        }
    } else {
        free(join_attn_seen);
        join_attn_seen = NULL;
        join_attn_nseen = join_attn_seencap = 0;
    }
    return out;
}
#endif /* X4MP_RUST_JOIN */

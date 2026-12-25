/* Find order: the candidate lists of the find_* script actions are in saved-ID order on every PC.
 * X4 collects them in container insertion order (find_ship, find_station ...) or in the address order of the
 * spaces (find_cluster_in_range, find_sector_in_range), so scripts that shuffle and take the first differed.
 * On in every session: native_gate_find_order = 'sort'; 'observe' measures without writing.
 * Limits: objects without a portable identity keep their native relative order; failures stop (stop 92).
 * History: docs/native/history/find_order.md */

#ifndef X4MP_RUST_FIND_ORDER /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each find's call of its result store goes through a thunk to our wrapper, which then tail-jumps to the
 * store, so the native return address stays. 'sort' rewrites the candidates in place: a repeated object keeps
 * its first place; saved IDs first in order, then created IDs, then the rest in native order. The component
 * finds' list is a vector; the range finds' is a tree whose (component, jumps) pairs are rewritten along the
 * in-order walk. Both sites install or neither. The Linux gate includes this file with its own sites. */

/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in determinism/scripts/lua/find_order_lua.h.
 *   find_order_arm(mode)             gate.find_order, before load: both call sites through the thunks
 *   find_order_assign(...)           called by X4 through THUNK_JUMP 4080: the component finds' store
 *   find_order_space_assign(...)     called by X4 through THUNK_JUMP 48: the range finds' store
 *   find_order_process(...)          the component finds' body, with a reader (also the Linux gate)
 *   find_order_space_process(...)    the range finds' body, with a reader (also the Linux gate)
 *   find_order_owned()               every gate tick, with the other sites
 *   find_order_restore()             at the stop: X4's calls back
 *   find_order_status(out, size)     the FIND_ORDER status row
 *   find_order_row(index, out, size) one FIND_ORDER_ROW */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_find_order   'sort' (default) | 'observe'
 * Stop reason: 92 (core/gate.c), after any failure. */

#include "determinism/scripts/find_order/types.h"

/* ---- State ---- */

/* Install (UI thread at arm, main thread at the stop). */
static volatile LONG find_order_active;
static int find_order_armed, find_order_installed, find_order_restored, find_order_mode,
        find_order_space_installed;
static int32_t find_order_original_rel, find_order_patched_rel;
#ifdef FIND_ORDER_SPACE_SITE
static int32_t find_order_space_original_rel, find_order_space_patched_rel;
#endif
/* One call's work (the UI thread only: a call is admitted only there). */
static uintptr_t find_order_space_nodes[FIND_ORDER_SPACE_MAX];
static int32_t find_order_space_jumps[FIND_ORDER_SPACE_MAX];
static volatile LONG64 find_order_space_calls, find_order_space_candidates, find_order_space_reordered;
static find_order_entry find_order_work[FIND_ORDER_MAX];
static uintptr_t find_order_raw[FIND_ORDER_MAX];
static struct {
    uintptr_t pointer;
    uint32_t stamp;
} find_order_seen[2 * FIND_ORDER_MAX];
static uint32_t find_order_stamp;
static find_order_scope_t find_order_scopes[FIND_ORDER_SCOPES];
static uint64_t find_order_scopes_tick = UINT64_MAX;
/* Rows, and the counters of the status row (Interlocked). */
static find_order_row_t find_order_ring[FIND_ORDER_RING];
static volatile LONG64 find_order_calls, find_order_applied, find_order_observed, find_order_passed,
        find_order_threads, find_order_empty, find_order_candidates, find_order_duplicates,
        find_order_unmapped, find_order_reordered, find_order_collisions, find_order_oversize,
        find_order_unreadable, find_order_foreign, find_order_cursor, find_order_failures, find_order_created;

/* ---- Canonical order ---- */

static int find_order_entry_less(const find_order_entry *a, const find_order_entry *b) {
    if (a->klass != b->klass) {
        return a->klass < b->klass; /* saved, then created, then none */
    }
    if (a->klass != WORLD_KEY_NONE && a->saved != b->saved) {
        return a->saved < b->saved;
    }
    if (a->klass == WORLD_KEY_NONE && a->runtime != b->runtime) {
        if (!a->runtime) {
            return 0;
        }
        if (!b->runtime) {
            return 1;
        }
        return a->runtime < b->runtime; /* unmapped: shared runtime ID order */
    }
    return a->index < b->index;
}
static int find_order_compare(const void *x, const void *y) {
    const find_order_entry *a = x, *b = y;
    return find_order_entry_less(a, b) ? -1 : find_order_entry_less(b, a) ? 1 : 0;
}
/* Per-(tick, scope) ordinal; 0 when the bounded table is exhausted. */
static uint64_t find_order_ordinal(uint64_t tick, uint64_t scope) {
    if (find_order_scopes_tick != tick) {
        memset(find_order_scopes, 0, sizeof(find_order_scopes));
        find_order_scopes_tick = tick;
    }
    unsigned first = (unsigned)(lockstep_mix(scope ^ lockstep_mix(tick)) & (FIND_ORDER_SCOPES - 1));
    for (unsigned n = 0; n < 64; n++) {
        find_order_scope_t *s = &find_order_scopes[(first + n) & (FIND_ORDER_SCOPES - 1)];
        if (!s->used) {
            s->used = 1;
            s->tick = tick;
            s->scope = scope;
            s->count = 1;
            return 1;
        }
        if (s->scope == scope) {
            return ++s->count;
        }
    }
    return 0;
}
/* First occurrence of a pointer in this call; the table is cleared lazily by stamp. */
static int find_order_first(uintptr_t pointer, unsigned mask) {
    unsigned at = (unsigned)(lockstep_mix(pointer) & mask);
    for (unsigned n = 0; n <= mask; n++) {
        unsigned i = (at + n) & mask;
        if (find_order_seen[i].stamp != find_order_stamp) {
            find_order_seen[i].stamp = find_order_stamp;
            find_order_seen[i].pointer = pointer;
            return 1;
        }
        if (find_order_seen[i].pointer == pointer) {
            return 0;
        }
    }
    return 0;
}
static void find_order_record(uint64_t tick, uint64_t scope, const char *name, uint64_t ordinal, uint64_t set,
                              uint64_t native, uint32_t raw, uint32_t duplicates, uint32_t unmapped,
                              uint32_t count, uint32_t moved, unsigned mode, unsigned site) {
    LONG64 index = InterlockedIncrement64(&find_order_cursor) - 1;
    find_order_row_t *r = &find_order_ring[(uint64_t)index % FIND_ORDER_RING];
    memset(r, 0, sizeof(*r));
    r->tick = tick;
    r->scope = scope;
    r->ordinal = ordinal;
    r->set = set;
    r->native = native;
    r->raw = raw;
    r->duplicates = duplicates;
    r->unmapped = unmapped;
    r->count = count;
    r->moved = moved;
    r->mode = (uint8_t)mode;
    r->site = (uint8_t)site;
    r->shown = count < FIND_ORDER_IDS ? count : FIND_ORDER_IDS;
    for (unsigned i = 0; i < r->shown; i++) {
        r->ids[i] = find_order_work[i].saved;
    }
    if (name) {
        size_t n = strlen(name);
        if (n >= sizeof(r->name)) {
            n = sizeof(r->name) - 1;
        }
        memcpy(r->name, name, n);
    }
}
typedef struct {
    uint32_t count, duplicates, unmapped, created, moved;
    uint64_t set, native;
} find_order_measure_t;
static void find_order_fail(volatile LONG64 *counter) {
    InterlockedIncrement64(counter);
    InterlockedIncrement64(&find_order_failures);
}
/* The shared core of both sites: find_order_raw[0..raw) -> find_order_work in canonical order (a repeated
 * pointer keeps its first position), the portable keys' order-free set, the native sequence hash and the
 * moved count. 0 on a failure, counted (unreadable component, two components with one key). */
static int find_order_measure(uint32_t raw, int (*reader)(const void *, void *, size_t),
                              find_order_lookup_fn lookup, find_order_measure_t *m) {
    unsigned mask = 1;
    while (mask < 2 * raw) {
        mask <<= 1;
    }
    mask -= 1;
    if (!++find_order_stamp) {
        memset(find_order_seen, 0, sizeof(find_order_seen));
        find_order_stamp = 1;
    }
    uint32_t count = 0, duplicates = 0, unmapped = 0, created = 0;
    uint64_t set = 0, native = 0x58344c46494e444fULL; /* "X4LFINDO" */
    for (uint32_t i = 0; i < raw; i++) {
        uintptr_t p = find_order_raw[i];
        if (!find_order_first(p, mask)) {
            ++duplicates;
            continue;
        }
        uint64_t runtime = 0, saved = 0;
        unsigned klass = WORLD_KEY_NONE;
        if (p && (!reader((unsigned char *)p + X4_OFF_COMPONENT_RUNTIME_ID, &runtime, 8))) {
            find_order_fail(&find_order_unreadable);
            return 0;
        }
        if (p && runtime) {
            saved = lookup(runtime, &klass);
        }
        if (!saved || klass > WORLD_KEY_NONE) {
            klass = WORLD_KEY_NONE;
        }
        find_order_entry *e = &find_order_work[count];
        e->saved = saved;
        e->runtime = runtime;
        e->pointer = p;
        e->index = count;
        e->klass = klass;
        if (!saved) {
            ++unmapped;
        } else {
            set += lockstep_mix(saved);
            created += klass == WORLD_KEY_CREATED;
        }
        native = lockstep_mix(native ^ saved);
        ++count;
    }
    set += (uint64_t)unmapped * 0x9e3779b97f4a7c15ULL;
    if (count > 1) {
        if (count <= 32) {
            for (uint32_t i = 1; i < count; i++) {
                find_order_entry v = find_order_work[i];
                uint32_t j = i;
                while (j && find_order_entry_less(&v, &find_order_work[j - 1])) {
                    find_order_work[j] = find_order_work[j - 1];
                    --j;
                }
                find_order_work[j] = v;
            }
        } else {
            qsort(find_order_work, count, sizeof(*find_order_work), find_order_compare);
        }
    }
    uint32_t moved = 0;
    for (uint32_t i = 0; i < count; i++) {
        if (find_order_work[i].index != i) {
            ++moved;
        }
        if (i && find_order_work[i].klass != WORLD_KEY_NONE &&
            find_order_work[i].klass == find_order_work[i - 1].klass &&
            find_order_work[i].saved == find_order_work[i - 1].saved) {
            find_order_fail(&find_order_collisions);
            return 0;
        }
    }
    m->count = count;
    m->duplicates = duplicates;
    m->unmapped = unmapped;
    m->created = created;
    m->moved = moved;
    m->set = set;
    m->native = native;
    return 1;
}
/* Counters and the row of one measured call (after its write, if any). */
static void find_order_finish(uint32_t raw, const find_order_measure_t *m, unsigned site) {
    if (!raw) {
        InterlockedIncrement64(&find_order_empty);
    }
    find_order_candidates += raw;
    find_order_duplicates += m->duplicates;
    find_order_unmapped += m->unmapped;
    find_order_created += m->created;
    if (m->moved || m->duplicates) {
        ++find_order_reordered;
    }
    if (site == FIND_ORDER_SITE_SPACE) {
        find_order_space_candidates += raw;
        if (m->moved) {
            ++find_order_space_reordered;
        }
    }
    if (find_order_mode == FIND_ORDER_SORT) {
        InterlockedIncrement64(&find_order_applied);
    } else {
        InterlockedIncrement64(&find_order_observed);
    }
    const script_rng_frame *f = script_rng_current, *o = f ? f->owner : NULL;
    uint64_t scope = o ? o->key : 0, tick = stats.issued, ordinal = find_order_ordinal(tick, scope);
    find_order_record(tick, scope, o ? o->id.name : (f ? f->id.name : NULL), ordinal, m->set, m->native, raw,
                      m->duplicates, m->unmapped, m->count, m->moved, (unsigned)find_order_mode, site);
}
/* Admission shared by both sites: 1 to measure, 0 failed or passed through (counted). */
static int find_order_admit(uintptr_t back, uintptr_t expected) {
    if (back != expected) {
        find_order_fail(&find_order_foreign);
        return 0;
    }
    if (!InterlockedCompareExchange(&find_order_active, 0, 0) || !stats.active ||
        find_order_mode == FIND_ORDER_OFF) {
        InterlockedIncrement64(&find_order_passed);
        return 0;
    }
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&find_order_threads);
        return 0;
    }
    return 1;
}

/* ---- Component finds ---- */

/* Canonicalizes (sort) or measures (observe) one candidate vector. reader reads foreign memory; lookup maps a
 * runtime ID to its portable key and class (world_identity_key: the saved ID, a created ID with portable keys
 * on, else 0). */
static void find_order_process(uintptr_t back, void *vector, int (*reader)(const void *, void *, size_t),
                               find_order_lookup_fn lookup) {
    InterlockedIncrement64(&find_order_calls);
    if (!find_order_admit(back, (uintptr_t)(X4P(FIND_ORDER_SITE) + 5))) {
        return;
    }
    uintptr_t head[3];
    if (!vector || !reader(vector, head, sizeof(head)) || head[1] < head[0] || head[2] < head[1] ||
        ((head[1] - head[0]) & 7) || (head[0] & 7)) {
        find_order_fail(&find_order_unreadable);
        return;
    }
    uint64_t raw = (head[1] - head[0]) / 8;
    if (raw > FIND_ORDER_MAX) {
        find_order_fail(&find_order_oversize);
        return;
    }
    if (raw && !reader((void *)head[0], find_order_raw, (size_t)raw * 8)) {
        find_order_fail(&find_order_unreadable);
        return;
    }
    find_order_measure_t m;
    if (!find_order_measure((uint32_t)raw, reader, lookup, &m)) {
        return;
    }
    if (find_order_mode == FIND_ORDER_SORT && (m.moved || m.duplicates)) {
        int ok = 0;
        __try {
            uintptr_t *out = (uintptr_t *)head[0];
            for (uint32_t i = 0; i < m.count; i++) {
                out[i] = find_order_work[i].pointer;
            }
            ((uintptr_t *)vector)[1] = head[0] + (uintptr_t)m.count * 8;
            ok = 1;
        } __except (EXCEPTION_EXECUTE_HANDLER) {
            ok = 0;
        }
        if (!ok) {
            find_order_fail(&find_order_unreadable);
            return;
        }
    }
    find_order_finish((uint32_t)raw, &m, FIND_ORDER_SITE_COMPONENT);
}

/* ---- Range finds ---- */

/* In-order successor in the range tree (the walk of the store and of Execute): the leftmost node of the right
 * subtree, else the first ancestor reached from its left subtree; the tree object itself ends the walk (the
 * root's parent, whose +8 is the root). 0 on an unreadable or misaligned link or a walk longer than
 * FIND_ORDER_SPACE_DEPTH. */
static uintptr_t find_order_space_next(uintptr_t node, int (*reader)(const void *, void *, size_t)) {
    uintptr_t right = 0, link = 0;
    if (!reader((void *)(node + 0x10), &right, 8)) {
        return 0;
    }
    if (right) {
        for (unsigned n = 0; n < FIND_ORDER_SPACE_DEPTH; n++) {
            if ((right & 7) || !reader((void *)(right + 8), &link, 8)) {
                return 0;
            }
            if (!link) {
                return right;
            }
            right = link;
        }
        return 0;
    }
    uintptr_t child = node, parent = 0;
    for (unsigned n = 0; n < FIND_ORDER_SPACE_DEPTH; n++) {
        if (!reader((void *)child, &parent, 8) || !parent || (parent & 7) ||
            !reader((void *)(parent + 8), &link, 8)) {
            return 0;
        }
        if (link == child) {
            return parent;
        }
        child = parent;
    }
    return 0;
}
/* Canonicalizes (sort) or measures (observe) the range tree of one find_cluster_in_range /
 * find_sector_in_range before its store walks it: the in-order walk gets the (Component*, jumps) pairs in
 * saved-ID order. A walk that does not end at the tree object after exactly count nodes, an unreadable node
 * or a repeated Component* (a tree's keys are unique) fails. */
static void find_order_space_process(uintptr_t back, void *tree, int (*reader)(const void *, void *, size_t),
                                     find_order_lookup_fn lookup) {
    InterlockedIncrement64(&find_order_calls);
    InterlockedIncrement64(&find_order_space_calls);
#ifdef FIND_ORDER_SPACE_SITE
    if (!find_order_admit(back, (uintptr_t)(X4P(FIND_ORDER_SPACE_SITE) + 5))) {
        return;
    }
#else
    (void)back;
    find_order_fail(&find_order_foreign);
    return; /* no second site on this platform */
#endif
    uintptr_t t = (uintptr_t)tree, node = 0;
    uint64_t raw = 0;
    if (!t || (t & 7) || !reader((void *)(t + X4_OFF_RANGE_TREE_FIRST), &node, 8) ||
        !reader((void *)(t + X4_OFF_RANGE_TREE_COUNT), &raw, 8)) {
        find_order_fail(&find_order_unreadable);
        return;
    }
    if (raw > FIND_ORDER_SPACE_MAX) {
        find_order_fail(&find_order_oversize);
        return;
    }
    for (uint32_t i = 0; i < (uint32_t)raw; i++) {
        uintptr_t key = 0;
        int32_t jumps = 0;
        if (!node || node == t || (node & 7) ||
            !reader((void *)(node + X4_OFF_RANGE_TREE_NODE_COMPONENT), &key, 8) ||
            !reader((void *)(node + X4_OFF_RANGE_TREE_NODE_JUMPS), &jumps, 4)) {
            find_order_fail(&find_order_unreadable);
            return;
        }
        find_order_space_nodes[i] = node;
        find_order_raw[i] = key;
        find_order_space_jumps[i] = jumps;
        node = find_order_space_next(node, reader);
    }
    if (node != t) {
        find_order_fail(&find_order_unreadable);
        return;
    }
    find_order_measure_t m;
    if (!find_order_measure((uint32_t)raw, reader, lookup, &m)) {
        return;
    }
    if (m.duplicates || m.count != (uint32_t)raw) {
        find_order_fail(&find_order_unreadable);
        return;
    }
    if (find_order_mode == FIND_ORDER_SORT && m.moved) {
        int ok = 0;
        __try {
            for (uint32_t i = 0; i < m.count; i++) {
                unsigned char *n = (unsigned char *)find_order_space_nodes[i];
                int32_t jumps = find_order_space_jumps[find_order_work[i].index];
                memcpy(n + X4_OFF_RANGE_TREE_NODE_COMPONENT, &find_order_work[i].pointer, 8);
                memcpy(n + X4_OFF_RANGE_TREE_NODE_JUMPS, &jumps, 4);
            }
            ok = 1;
        } __except (EXCEPTION_EXECUTE_HANDLER) {
            ok = 0;
        }
        if (!ok) {
            find_order_fail(&find_order_unreadable);
            return;
        }
    }
    find_order_finish((uint32_t)raw, &m, FIND_ORDER_SITE_SPACE);
}

/* ---- Install ---- */

/* The Linux gate has its own hooks, pins and swap. */
#ifndef FIND_ORDER_OWN_PLATFORM
#include "determinism/scripts/find_order/c_kept.h"
/* Execute with the call site (the store's entry may carry another observer). */
static int find_order_pinned(void) {
    return hash_ok(X4P(FIND_ORDER_EXECUTE), 275,
                   "b0e683b728526d447edd027a564797983e766ca0ebba80981f857fa45f937a69");
}
/* The range finds' Execute (tree layout, filter, the site), the store and its
 * in-order walk, whole: the node layout and the walk are what the sort relies on. */
static int find_order_space_pinned(void) {
    return hash_ok(X4P(FIND_ORDER_SPACE_EXECUTE), 0x6f3,
                   "ee0fa41fbaaf6089224fd3a63ec2cb8a197993d4b8f8e62d5a49dc6fa48530b1") &&
           hash_ok(X4P(FIND_ORDER_SPACE_ASSIGN), 0x21b,
                   "bb0d89f37086bed1f87cdaaccb1df8be8511483fbd38eec978176d3cc296a449") &&
           hash_ok(X4P(FIND_ORDER_SPACE_STORE), 0x315,
                   "4537797de1b6f7d80f86f69d89cadeae6dba24dd841008cacba55f3405dc84ec");
}
#include "determinism/scripts/find_order/c_kept_swap.h"
#endif
/* E8 at site to target; the rel32 that sends it to the thunk slot instead. */
static int find_order_site_prepare(unsigned site, unsigned target, unsigned slot, int32_t *original,
                                   int32_t *patched) {
    unsigned char call[5];
    int32_t rel;
    if (!read_local(X4P(site), call, 5) || call[0] != 0xe8) {
        return 0;
    }
    memcpy(&rel, call + 1, 4);
    if ((uintptr_t)(X4P(site) + 5) + (intptr_t)rel != (uintptr_t)(X4P(target))) {
        return 0;
    }
    intptr_t distance = (intptr_t)(thunk + slot) - (intptr_t)(X4P(site) + 5);
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    *original = rel;
    *patched = (int32_t)distance;
    return 1;
}
static int find_order_prepare(void) {
    return find_order_site_prepare(FIND_ORDER_SITE, FIND_ORDER_ASSIGN, FIND_ORDER_THUNK,
                                   &find_order_original_rel, &find_order_patched_rel);
}
/* Not on Linux: its gate hooks jumps into an inlined store (linux/gate_find_order.h). */
#if defined(FIND_ORDER_SPACE_SITE) && !defined(FIND_ORDER_SPACE_OWN_SITE)
static int find_order_space_prepare(void) {
    return find_order_site_prepare(FIND_ORDER_SPACE_SITE, FIND_ORDER_SPACE_ASSIGN, FIND_ORDER_SPACE_THUNK,
                                   &find_order_space_original_rel, &find_order_space_patched_rel);
}
#endif
static int find_order_owned(void) {
    int32_t rel = 0;
#ifdef FIND_ORDER_SPACE_SITE
    if (find_order_space_installed) {
        memcpy(&rel, X4P(FIND_ORDER_SPACE_SITE) + 1, 4);
        if (rel != find_order_space_patched_rel) {
            return 0;
        }
    }
#endif
    if (!find_order_installed) {
        return 1;
    }
    memcpy(&rel, X4P(FIND_ORDER_SITE) + 1, 4);
    return rel == find_order_patched_rel;
}
/* Armed once at boot, before load (idempotent on a loading-UI reload with the same mode). Needs the world
 * identity map: without it every entry is unmapped. Where the second site exists, both sites install or
 * neither does. */
static int find_order_arm(int mode) {
    if (mode != FIND_ORDER_OBSERVE && mode != FIND_ORDER_SORT) {
        return 0;
    }
    if (find_order_armed) {
        return stats.active && find_order_installed && find_order_mode == mode;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        !thunk || !world_identity_installed || !find_order_pinned() || !thunk_slot_ready(FIND_ORDER_THUNK) ||
        !find_order_prepare()) {
        return 0;
    }
#ifdef FIND_ORDER_SPACE_SITE
    if (!find_order_space_pinned() || !thunk_slot_ready(FIND_ORDER_SPACE_THUNK) ||
        !find_order_space_prepare()) {
        return 0;
    }
#endif
    if (!find_order_swap(find_order_original_rel, find_order_patched_rel)) {
        return 0;
    }
#ifdef FIND_ORDER_SPACE_SITE
    if (!find_order_space_swap(find_order_space_original_rel, find_order_space_patched_rel)) {
        (void)find_order_swap(find_order_patched_rel, find_order_original_rel);
        return 0;
    }
    find_order_space_installed = 1;
#endif
    find_order_mode = mode;
    find_order_installed = 1;
    find_order_armed = 1;
    InterlockedExchange(&find_order_active, 1);
    return 1;
}
static void find_order_restore(void) {
    if (!find_order_armed) {
        return;
    }
    InterlockedExchange(&find_order_active, 0);
#ifdef FIND_ORDER_SPACE_SITE
    if (find_order_space_installed &&
        find_order_space_swap(find_order_space_patched_rel, find_order_space_original_rel)) {
        find_order_space_installed = 0;
    }
#endif
    if (find_order_installed && find_order_swap(find_order_patched_rel, find_order_original_rel)) {
        find_order_installed = 0;
    }
    find_order_restored = !find_order_installed && !find_order_space_installed;
}

/* ---- Status and rows ---- */

static int find_order_status(char *out, size_t cap) {
    LONG64 cursor = InterlockedCompareExchange64(&find_order_cursor, 0, 0);
    LONG64 dropped = cursor > (LONG64)FIND_ORDER_RING ? cursor - (LONG64)FIND_ORDER_RING : 0;
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", find_order_armed);
    status_int(&row, "installed", find_order_installed);
    status_int(&row, "active", find_order_active);
    status_int(&row, "mode", find_order_mode);
    status_int(&row, "restored", find_order_restored);
    status_i64(&row, "calls", find_order_calls);
    status_i64(&row, "applied", find_order_applied);
    status_i64(&row, "observed", find_order_observed);
    status_i64(&row, "passed", find_order_passed);
    status_i64(&row, "threads", find_order_threads);
    status_i64(&row, "empty", find_order_empty);
    status_i64(&row, "candidates", find_order_candidates);
    status_i64(&row, "duplicates", find_order_duplicates);
    status_i64(&row, "unmapped", find_order_unmapped);
    status_i64(&row, "reordered", find_order_reordered);
    status_i64(&row, "collisions", find_order_collisions);
    status_i64(&row, "oversize", find_order_oversize);
    status_i64(&row, "unreadable", find_order_unreadable);
    status_i64(&row, "foreign", find_order_foreign);
    status_i64(&row, "records", cursor);
    status_i64(&row, "dropped", dropped);
    status_uint(&row, "ring", FIND_ORDER_RING);
    status_i64(&row, "failures", find_order_failures);
    status_i64(&row, "created", find_order_created);
    status_int(&row, "space_installed", find_order_space_installed);
    status_i64(&row, "space_calls", find_order_space_calls);
    status_i64(&row, "space_candidates", find_order_space_candidates);
    status_i64(&row, "space_reordered", find_order_space_reordered);
    return status_end(&row);
}
/* One census row per call; evicted rows report evicted=1 so the probe keeps going. */
static int find_order_row(uint64_t index, char *out, size_t cap) {
    LONG64 cursor = InterlockedCompareExchange64(&find_order_cursor, 0, 0);
    if ((LONG64)index >= cursor) {
        return 0;
    }
    status_row row = status_begin(out, cap);
    if (cursor > (LONG64)FIND_ORDER_RING && index < (uint64_t)(cursor - (LONG64)FIND_ORDER_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const find_order_row_t *r = &find_order_ring[index % FIND_ORDER_RING];
    char name[sizeof(r->name)];
    memcpy(name, r->name, sizeof(name));
    name[sizeof(name) - 1] = 0;
    for (size_t i = 0; name[i]; i++) {
        if ((unsigned char)name[i] <= 32 || (unsigned char)name[i] > 126 || name[i] == '|' ||
            name[i] == ',') {
            name[i] = '_';
        }
    }
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_hex64(&row, "scope", r->scope);
    status_u64(&row, "ord", r->ordinal);
    status_uint(&row, "mode", r->mode);
    status_uint(&row, "raw", r->raw);
    status_uint(&row, "dups", r->duplicates);
    status_uint(&row, "unmapped", r->unmapped);
    status_uint(&row, "n", r->count);
    status_uint(&row, "moved", r->moved);
    status_hex64(&row, "set", r->set);
    status_hex64(&row, "native", r->native);
    status_text(&row, "name", name[0] ? name : "-");
    status_key(&row, "ids");
    for (unsigned i = 0; i < r->shown && i < FIND_ORDER_IDS; i++) {
        status_append_text(&row, i ? "," : "");
        status_append_hex_u64(&row, r->ids[i]);
    }
    if (!r->shown) {
        status_append_text(&row, "-");
    }
    status_text(&row, "site", r->site == FIND_ORDER_SITE_SPACE ? "space" : "component");
    return status_end(&row);
}
#else
#include "determinism/scripts/find_order/rust.h"
#endif

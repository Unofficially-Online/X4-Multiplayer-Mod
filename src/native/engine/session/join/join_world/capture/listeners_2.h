#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: SRCS, the sources a script listener is registered on. Included by
 * session/join/join_world.h only. */

/* ---- SRCS: the sources a script listener is registered on ---- */

/* A script that listens on its ship's sector keeps the sector of its start: the session's pilot heard its old
 * sector's signal after a jump, where the joiner's load had registered it on the new one. The saver records
 * each keyed script context's keyed sources. With native_gate_join_srcs (a join default) the joiner moves a
 * context whose sources differ by exactly one: it registers the context on the session's source for every
 * type of its own source's entry, as the engine's registrations do, and drops it from its own, before LSTN
 * orders the vectors. A context that shares its key, or differs otherwise too, is left. Counted in the JOIN
 * status row (srcs=, srcs_cap=).
 * The registration alone is not enough: with it X4 keeps the source's runtime ID as a value of the script's
 * stack, and a condition whose event comes from another object than its value is not true. So a moved
 * context's values that name its own source name the session's now (srcs_values=values:contexts without one).
 * A list of sources (value type 0x57) is left. */
#define JOIN_SRCS_BOOK 0x10u
#define JOIN_SRCS_ENTRY 0x50u
#define JOIN_SRCS_TYPES 0x232u
#define JOIN_SRCS_MAX 256u
/* the C twin's only */
#define JOIN_SRCS_GET 0x999ae0u /* a source's vector of a type (source, type, create) */
#define JOIN_SRCS_APPEND 0x999120u /* (vector, source, listener) */
#define JOIN_SRCS_DROP 0x999ef0u /* (source, listener) */
#define JOIN_SRCS_FLUSH 0x99abe0u /* the pending listener changes, before each registration */
/* a source's vtable slot: it takes no listener; the next slot, with the type, when it is the listener
 * itself */
#define JOIN_SRCS_REFUSE 0x11b0u
/* An AIScriptContext's stack context, its script and its first value in the stack; the values its script's
 * interrupt handlers keep (the blocking action's follow them). The stack context's values (a vector of
 * {type, , value}) and its running script context. Type 10 is a component by its runtime ID. The same in 9.00
 * and in 634655 (0x1062d10 | 0x1062e30, equal byte for byte). */
#define JOIN_SRCS_STACK 0x138u
#define JOIN_SRCS_SCRIPT 0xd8u
#define JOIN_SRCS_BASE 0x140u
#define JOIN_SRCS_HANDLERS 0x250u
#define JOIN_SRCS_VALUES 0xa0u
#define JOIN_SRCS_TOP 0xc8u
#define JOIN_SRCS_VALUE 0x10u
#define JOIN_SRCS_COMPONENT 10u
enum {
    JOIN_SRCS_UNMAPPED = 1u
};
typedef struct {
    uint64_t owner, script;
    uint32_t kind, dup;
    unsigned char *ctx;
} join_srcs_ctx;
/* in Rust: session/join/join_world/state.rs */
static int join_srcs_on;
static uint64_t join_srcs_contexts, join_srcs_added, join_srcs_removed, join_srcs_equal, join_srcs_missing,
        join_srcs_dup, join_srcs_unmapped, join_srcs_values, join_srcs_valueless;
static uint32_t join_srcs_capn;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: native_calls.rs */
static int join_srcs_register_native(unsigned char *source, uint32_t type, unsigned char *listener) {
    void **vt = *(void ***)source;
    const unsigned char refuse =
            listener == source
                    ? ((unsigned char (*)(void *, uint32_t))vt[(JOIN_SRCS_REFUSE + 8u) / 8u])(source, type)
                    : ((unsigned char (*)(void *))vt[JOIN_SRCS_REFUSE / 8u])(source);
    if (refuse) {
        return 0;
    }
    ((void (*)(void))(void *)(X4P(JOIN_SRCS_FLUSH)))();
    void *vector =
            ((void *(*)(void *, uint32_t, unsigned char))(void *)(X4P(JOIN_SRCS_GET)))(source, type, 1);
    if (!vector) {
        return 0;
    }
    ((void (*)(void *, void *, void *))(void *)(X4P(JOIN_SRCS_APPEND)))(vector, source, listener);
    return 1;
}
static void join_srcs_drop_native(unsigned char *source, unsigned char *listener) {
    ((void (*)(void *, void *))(void *)(X4P(JOIN_SRCS_DROP)))(source, listener);
}
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
/* tests replace them */
static int (*join_srcs_register)(unsigned char *, uint32_t, unsigned char *) = join_srcs_register_native;
static void (*join_srcs_drop)(unsigned char *, unsigned char *) = join_srcs_drop_native;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/listener_sources.rs */
static int join_srcs_key_cmp(const join_srcs_ctx *x, const join_srcs_ctx *y) {
    if (x->kind != y->kind) {
        return x->kind < y->kind ? -1 : 1;
    }
    if (x->owner != y->owner) {
        return x->owner < y->owner ? -1 : 1;
    }
    return x->script < y->script ? -1 : x->script > y->script;
}
static int join_srcs_ctx_cmp(const void *a, const void *b) {
    return join_srcs_key_cmp(a, b);
}
/* The listener kinds SRCS records, a bit per join_lstn_key kind: the script contexts. Components' sources
 * follow the component tree, and a record per object would make the section large. Tests add components. */
static unsigned join_srcs_kinds = (1u << 1) | (1u << 2);
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: listener_sources.rs */
static uint32_t join_srcs_hash(uintptr_t p, uint32_t cap) {
#ifdef JW_PLANT_R3HASH
    p >>= 1;
#endif
    return (uint32_t)(((uint64_t)(p >> 4) * 0x9e3779b97f4a7c15ull) >> 32) & (cap - 1u);
}
static int join_srcs_set_add(join_srcs_set *s, uintptr_t p) { /* 1 new, 0 present, -1 memory */
    if ((s->n + 1u) * 2u > s->cap) {
        const uint32_t nc = s->cap ? s->cap * 2u : 65536u;
        uintptr_t *ns;
        if (nc > (1u << 26) || !(ns = calloc(nc, sizeof(*ns)))) {
            return -1;
        }
        for (uint32_t i = 0; i < s->cap; i++) {
            if (s->slot[i]) {
                uint32_t h = join_srcs_hash(s->slot[i], nc);
                while (ns[h]) {
                    h = (h + 1u) & (nc - 1u);
                }
                ns[h] = s->slot[i];
            }
        }
        free(s->slot);
        s->slot = ns;
        s->cap = nc;
    }
    uint32_t h = join_srcs_hash(p, s->cap);
    while (s->slot[h]) {
        if (s->slot[h] == p) {
#ifdef JW_PLANT_R3DUP
            return 1;
#else
            return 0;
#endif
        }
        h = (h + 1u) & (s->cap - 1u);
    }
    s->slot[h] = p;
    ++s->n;
    return 1;
}
/* A source's portable ID (0: not a keyed component). */
static uint64_t join_srcs_portable(unsigned char *x) {
    uint64_t runtime = 0;
    unsigned klass;
    return x && join_read(x + 8, &runtime, 8) && runtime && join_object(runtime) == x
                   ? join_key(runtime, &klass)
                   : 0;
}
/* A listener's keyed sources, at most JOIN_SRCS_MAX, their entries' addresses into at; their count, -1 when
 * unreadable. */
static int join_srcs_of(unsigned char *ctx, unsigned char **out, uintptr_t *at) {
    uintptr_t book = 0, v[2] = {0, 0};
    int n = 0;
    if (!join_read(ctx + JOIN_SRCS_BOOK, &book, 8)) {
        return -1;
    }
    if (!book) {
        return 0;
    }
    if (!join_read((void *)book, v, 16) || v[1] < v[0] || (v[1] - v[0]) % JOIN_SRCS_ENTRY ||
        (v[1] - v[0]) / JOIN_SRCS_ENTRY > 4096u) {
        return -1;
    }
    for (uintptr_t p = v[0]; p < v[1]; p += JOIN_SRCS_ENTRY) {
        unsigned char *x = NULL;
        if (!join_read((void *)p, &x, 8)) {
            return -1;
        }
        if (x == ctx || !join_srcs_portable(x)) {
            continue; /* itself, or not a keyed component */
        }
        if (n >= (int)JOIN_SRCS_MAX) {
            return -1;
        }
        if (at) {
            at[n] = p;
        }
        out[n++] = x;
    }
    return n;
}
/* Every keyed listener on a keyed source of the table, once, sorted by key; dup: another listener has its
 * key. */
static join_srcs_ctx *join_srcs_listeners(const join_tables *t, uint32_t *count) {
    const join_engine e = join_lstn_engine();
    join_srcs_set seen = {0};
    join_srcs_ctx *c = NULL;
    uint32_t n = 0, cap = 0;
    *count = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        unsigned char *o = t->ids[i].portable ? join_object(t->ids[i].runtime) : NULL;
        uintptr_t table = 0, v[2] = {0, 0};
        if (!o || !join_read(o + JOIN_LSTN_TABLE, &table, 8) || !table || !join_read((void *)table, v, 16) ||
            v[1] < v[0] || (v[1] - v[0]) % JOIN_LSTN_ENTRY || (v[1] - v[0]) / JOIN_LSTN_ENTRY > 4096u) {
            continue;
        }
        for (uintptr_t p = v[0]; p < v[1]; p += JOIN_LSTN_ENTRY) {
            uintptr_t lv[2] = {0, 0};
            if (!join_read((void *)(p + 8), lv, 16) || lv[1] < lv[0] || (lv[1] - lv[0]) & 7u ||
                (lv[1] - lv[0]) / 8u > 65536u) {
                continue;
            }
            for (uintptr_t q = lv[0]; q < lv[1]; q += 8u) {
                uintptr_t l = 0;
                int fresh;
                if (!join_read((void *)q, &l, 8) || !l) {
                    continue;
                }
                if ((fresh = join_srcs_set_add(&seen, l)) < 0) {
                    free(seen.slot);
                    free(c);
                    return NULL;
                }
                if (!fresh) {
                    continue;
                }
                join_srcs_ctx x;
                memset(&x, 0, sizeof(x));
                x.ctx = (unsigned char *)l;
                x.kind = join_lstn_key(&e, x.ctx, &x.owner, &x.script);
                if (x.kind > 3u || !(join_srcs_kinds >> x.kind & 1u) || !x.owner) {
                    continue;
                }
                if (!JOIN_PUSH(c, n, cap, x)) {
                    free(seen.slot);
                    free(c);
                    return NULL;
                }
            }
        }
    }
    free(seen.slot);
    if (n > 1) {
        qsort(c, n, sizeof(*c), join_srcs_ctx_cmp);
    }
    for (uint32_t i = 1; i < n; i++) {
        if (!join_srcs_key_cmp(&c[i - 1], &c[i])) {
            c[i - 1].dup = c[i].dup = 1u;
        }
    }
    *count = n;
    return c;
}
static void join_capture_srcs(join_tables *t) {
    uint32_t n = 0;
    join_srcs_ctx *c = join_srcs_listeners(t, &n);
    static unsigned char *src[JOIN_SRCS_MAX];
    join_srcs_capn = 0;
    for (uint32_t i = 0; c && i < n; i++) {
        const int ns = c[i].dup ? -1 : join_srcs_of(c[i].ctx, src, NULL);
        for (int k = 0; k < ns; k++) {
            join_srcs_rec r;
            memset(&r, 0, sizeof(r));
            r.kind = c[i].kind;
            r.owner = c[i].owner;
            r.script = c[i].script;
            r.index = (uint32_t)k;
            r.source = join_srcs_portable(src[k]);
            if (!JOIN_PUSH(t->srcs, t->nsrcs, join_srcs_capn, r)) {
                free(c);
                return;
            }
        }
    }
    free(c);
}
static int join_srcs_find(unsigned char *const *v, int n, const unsigned char *x) {
    for (int k = 0; k < n; k++) {
        if (v[k] == x) {
            return k;
        }
    }
    return -1;
}
/* The values a moved listener's conditions compare an event's source with: those that name `from` name `to`.
 * An AIScriptContext (kind 1) listens for its blocking action, whose values follow its handlers' and end the
 * stack, and only the running one blocks; a stack context (kind 2) listens for the handlers of all its
 * scripts. The number changed. */
static unsigned join_srcs_revalue(unsigned kind, unsigned char *l, unsigned char *from, unsigned char *to) {
    unsigned char *stack = l, *top = NULL, *script = NULL;
    uintptr_t v[2] = {0, 0};
    uint64_t base = 0, handlers = 0, old = 0, now = 0;
    unsigned changed = 0;
    if ((kind == 1u && (!join_read(l + JOIN_SRCS_STACK, &stack, 8) || !stack)) || (kind != 1u && kind != 2u) ||
        !join_read(stack + JOIN_SRCS_TOP, &top, 8) || !top || (kind == 1u && top != l) ||
        !join_read(top + JOIN_SRCS_SCRIPT, &script, 8) || !script ||
        !join_read(script + JOIN_SRCS_HANDLERS, &handlers, 8) || !join_read(top + JOIN_SRCS_BASE, &base, 8) ||
        !join_read(stack + JOIN_SRCS_VALUES, v, 16) || v[1] < v[0] || (v[1] - v[0]) % JOIN_SRCS_VALUE ||
        !join_read(from + 8, &old, 8) || !join_read(to + 8, &now, 8) || !old || !now) {
        return 0;
    }
    const uint64_t n = (v[1] - v[0]) / JOIN_SRCS_VALUE;
    if (n > 65536u || base > n || handlers > n - base) {
        return 0;
    }
    const uint64_t first = kind == 1u ? base + handlers : 0u, end = kind == 1u ? n : base + handlers;
    for (uint64_t i = first; i < end; i++) {
        const uintptr_t at = v[0] + (uintptr_t)i * JOIN_SRCS_VALUE;
        uint32_t type = 0;
        uint64_t value = 0;
        if (join_read((void *)at, &type, 4) && type == JOIN_SRCS_COMPONENT && join_read((void *)(at + 8u), &value, 8) &&
            value == old) {
            changed += join_poke(at + 8u, &now, 8) != 0;
        }
    }
    return changed;
}
/* Each moved script by name, the first 64 of a join: a script that acts on one PC alone behind it can be looked for
 * here. values=0: only half moved (a list of sources, or a stack that is not as known). C only. */
#define JOIN_SRCS_NOTES 64u
static uint32_t join_srcs_notes;
static void join_srcs_note(const join_srcs_rec *g, unsigned char *from, unsigned char *to, unsigned values) {
    char row[240];
    if (join_srcs_notes >= JOIN_SRCS_NOTES) {
        return;
    }
    ++join_srcs_notes;
    const int n = snprintf(row, sizeof(row),
                           "JOIN_SRCS kind=%u owner=%016llx script=%016llx from=%016llx to=%016llx values=%u\r\n", g->kind,
                           (unsigned long long)g->owner, (unsigned long long)g->script,
                           (unsigned long long)join_srcs_portable(from), (unsigned long long)join_srcs_portable(to), values);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
static void join_admit_srcs(const join_tables *s, const join_tables *mine) {
    join_srcs_notes = 0;
    join_srcs_contexts = join_srcs_added = join_srcs_removed = join_srcs_equal = join_srcs_missing =
            join_srcs_dup = join_srcs_unmapped = join_srcs_values = join_srcs_valueless = 0;
    if (!join_srcs_on || !s->nsrcs) {
        return;
    }
    uint32_t n = 0;
    join_srcs_ctx *c = join_srcs_listeners(mine, &n);
    if (!c) {
        return;
    }
    static unsigned char *want[JOIN_SRCS_MAX], *have[JOIN_SRCS_MAX];
    static uintptr_t have_at[JOIN_SRCS_MAX];
    for (uint32_t i = 0; i < s->nsrcs;) {
        const join_srcs_rec *g = &s->srcs[i];
        uint32_t j = i + 1u;
        while (j < s->nsrcs && s->srcs[j].kind == g->kind && s->srcs[j].owner == g->owner &&
               s->srcs[j].script == g->script) {
            ++j;
        }
        ++join_srcs_contexts;
        join_srcs_ctx key;
        memset(&key, 0, sizeof(key));
        key.kind = g->kind;
        key.owner = g->owner;
        key.script = g->script;
        const join_srcs_ctx *f = n ? bsearch(&key, c, n, sizeof(*c), join_srcs_ctx_cmp) : NULL;
        if (!f) {
            ++join_srcs_missing;
            i = j;
            continue;
        }
        if (f->dup) {
            ++join_srcs_dup;
            i = j;
            continue;
        }
        int nw = 0, lost = 0;
        for (uint32_t k = i; k < j && nw < (int)JOIN_SRCS_MAX; k++) {
            unsigned char *x = s->srcs[k].flags & JOIN_SRCS_UNMAPPED
                                       ? NULL
                                       : join_object(join_runtime_of(mine, s->srcs[k].source));
            if (x) {
                want[nw++] = x;
            } else {
                lost = 1;
            }
        }
        const int nh = join_srcs_of(f->ctx, have, have_at);
        int only_s = -1, only_j = -1, ns = 0, nj = 0;
        for (int k = 0; k < nw; k++) {
            if (join_srcs_find(have, nh < 0 ? 0 : nh, want[k]) < 0) {
                only_s = k;
                ++ns;
            }
        }
        for (int k = 0; k < nh; k++) {
            if (join_srcs_find(want, nw, have[k]) < 0) {
                only_j = k;
                ++nj;
            }
        }
        if (nh < 0 || lost) {
            ++join_srcs_unmapped;
            i = j;
            continue;
        }
        if (!ns && !nj) {
            ++join_srcs_equal;
            i = j;
            continue;
        }
        if (ns != 1 || nj != 1) {
            ++join_srcs_unmapped;
            i = j;
            continue;
        }
        /* the types of its entry for its own source, read before the registrations move the list */
        uint64_t bits[9];
        if (!join_read((void *)(have_at[only_j] + 8u), bits, sizeof(bits))) {
            ++join_srcs_unmapped;
            i = j;
            continue;
        }
        unsigned char *to = want[only_s], *from = have[only_j];
        for (uint32_t type = 0; type < JOIN_SRCS_TYPES; type++) {
            if (bits[type >> 6] >> (type & 63u) & 1u) {
                join_srcs_added += (uint64_t)join_srcs_register(to, type, f->ctx);
            }
        }
        join_srcs_drop(from, f->ctx);
        ++join_srcs_removed;
        const unsigned values = join_srcs_revalue(g->kind, f->ctx, from, to);
        join_srcs_values += values;
        join_srcs_valueless += !values;
        join_srcs_note(g, from, to, values);
        i = j;
    }
    free(c);
}
#endif /* X4MP_RUST_JOIN_WORLD */

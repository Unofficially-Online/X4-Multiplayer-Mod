/* Loadout order: what a station wants to restock does not depend on where its macros sit in the heap.
 * X4 recomputes a station's wanted wares from maps keyed by macro address: the address order decides who gets
 * a unit allowance's rest and the order of the wanted list, so two PCs restocked different drones.
 * On in every session: native_gate_loadout_order = 'canonical' (macro ID order); 'observe' only writes rows.
 * Limits: an order that cannot be set (over 64 nodes, an unreadable macro ID) stops the session (stop 172).
 * History: docs/native/history/loadout_order.md */

#ifndef X4MP_RUST_LOADOUT_ORDER /* the C module; Rust: src/native/rust/engine */

/* How it works.
 * Six calls of GetWantedSupplyOrders and its helpers go through stubs to our entries, and its two rest loops
 * are replaced by ll_rest (the same arithmetic, the nodes in ID order). The generators' result maps are
 * relinked as a chain in macro ID order before X4 walks them; they are local, never searched again and freed
 * by their node chunks. The ware list, the existing-users map and the random pick's candidates that feed them
 * are put in ID order too. The Linux gate includes this file with LL_OWN_PLATFORM. */

/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in determinism/scripts/lua/loadout_order_lua.h.
 *   ll_window(from, to), ll_arm(mode)   gate.loadout_order, before the snapshot load: stubs and patches
 *   ll_*_entry(...)                     called by X4 through the six call stubs, while it evaluates a station
 *   ll_rest(map, todo, left, detour)    called by X4 through the two rest-loop stubs
 *   ll_owned()                          every gate tick, with the other sites
 *   ll_check()                          every gate tick: sites and pins unchanged, else stop 172
 *   ll_restore()                        at the stop: X4's bytes back
 *   ll_status(out, size)                the LOADOUT_ORDER status row
 *   ll_row(index, out, size)            one LOADOUT_ROW of the window
 *   ll_macro_name, ll_sort_candidates   also order_canon.h; ll_next also pick_order.h */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_loadout_order        'canonical' (default) | 'observe'
 *   native_gate_loadout_order_rows   diagnostic: {from, to} ticks, at most 600; needs the world identities
 * Stop reason: LL_STOP_REASON. */

#include "determinism/scripts/loadout_order/types.h"

/* ---- State ---- */

/* Install (UI thread at arm, main thread at the check and the stop). */
static int ll_mode, ll_installed, ll_restored;
static unsigned ll_done; /* bit i: call i; bit LL_CALLS + j: rest loop j */
#include "determinism/scripts/loadout_order/c_shared.h"
static ll_row_t *ll_ring;
/* Counters: rows and failures Interlocked; the rest by the thread that evaluates a station (rows only). */
static volatile LONG64 ll_rows, ll_failures;
static uint64_t ll_from, ll_to, ll_count[LL_CALLS], ll_rests, ll_moved, ll_relinked;
static const char *ll_stage = "idle";
static ll_fn ll_native[LL_CALLS]; /* tests substitute */
static void ll_fail(const char *why) {
    ll_stage = why;
    InterlockedIncrement64(&ll_failures);
}

/* ---- Macro IDs and X4's maps ---- */

/* The macro ID: MSVC std::string at +0x20 (size +0x10, capacity +0x18). 0 when unreadable. */
#ifndef LL_OWN_PLATFORM
static size_t ll_macro_name(const void *macro, char *out, size_t cap) {
    unsigned char s[0x20];
    uint64_t size, capacity, p;
    out[0] = 0;
    if (!macro || !read_local((const unsigned char *)macro + 0x20, s, sizeof(s))) {
        return 0;
    }
    memcpy(&size, s + 0x10, 8);
    memcpy(&capacity, s + 0x18, 8);
    memcpy(&p, s, 8);
    if (!size || capacity < size) {
        return 0;
    }
    size_t n = size < cap - 1 ? (size_t)size : cap - 1;
    if (capacity < 16) {
        if (size > 15) {
            return 0;
        }
        memcpy(out, s, n);
    } else if (!read_local((const void *)(uintptr_t)p, out, n)) {
        out[0] = 0;
        return 0;
    }
    out[n] = 0;
    return n;
}
#else
static size_t ll_macro_name(const void *macro, char *out, size_t cap);
#endif
/* index := names in ascending order; 0 for an empty name or a tie. */
static int ll_sorted(char names[][LL_NAME], unsigned count, unsigned char *index) {
    for (unsigned i = 0; i < count; i++) {
        unsigned char at = (unsigned char)i;
        unsigned k = i;
        while (k && strcmp(names[index[k - 1]], names[at]) > 0) {
            index[k] = index[k - 1];
            k--;
        }
        index[k] = at;
    }
    for (unsigned i = 0; i < count; i++) {
        if (!names[index[i]][0] || (i && !strcmp(names[index[i - 1]], names[index[i]]))) {
            return 0;
        }
    }
    return 1;
}
/* The game's map: node {parent, left, right, _, key +0x20}, header {self, root, ..., first +0x20, size
 * +0x28}. */
static unsigned char *ll_next(const unsigned char *node) {
    unsigned char *right = *(unsigned char *const *)(node + 0x10);
    if (right) {
        for (unsigned char *left; (left = *(unsigned char **)(right + 8)) != NULL;) {
            right = left;
        }
        return right;
    }
    unsigned char *parent = *(unsigned char *const *)node;
    while (*(const unsigned char *const *)(parent + 8) != node) {
        node = parent;
        parent = *(unsigned char **)parent;
    }
    return parent;
}
/* The nodes in map order; UINT_MAX when they do not fit or the walk does not match the size. */
static unsigned ll_nodes(unsigned char *map, unsigned char **nodes) {
    uint64_t size = *(uint64_t *)(map + X4_OFF_X4_MAP_SIZE);
    if (size > LL_NODES) {
        return 0xffffffffu;
    }
    unsigned k = 0;
    unsigned char *n = *(unsigned char **)(map + X4_OFF_X4_MAP_FIRST);
    while (n != map) {
        if (k >= LL_NODES) {
            return 0xffffffffu;
        }
        nodes[k++] = n;
        n = ll_next(n);
    }
    return k == size ? k : 0xffffffffu;
}
static void ll_relink(unsigned char *map, unsigned char **nodes, const unsigned char *index, unsigned count) {
    for (unsigned i = 0; i < count; i++) {
        unsigned char *n = nodes[index[i]];
        *(unsigned char **)n = i ? nodes[index[i - 1]] : map;
        *(unsigned char **)(n + 8) = NULL;
        *(unsigned char **)(n + 0x10) = i + 1 < count ? nodes[index[i + 1]] : NULL;
    }
    *(unsigned char **)(map + 8) = count ? nodes[index[0]] : NULL;
    *(unsigned char **)(map + X4_OFF_X4_MAP_FIRST) = count ? nodes[index[0]] : map;
}
/* A result map or the existing-users map as a chain in id order (the second key, when set, breaks the tie).
 */
static void ll_canonical_map(unsigned char *map, int second_key) {
    unsigned char *nodes[LL_NODES], index[LL_NODES];
    char names[LL_NODES][LL_NAME];
    unsigned count = ll_nodes(map, nodes);
    if (count == 0xffffffffu) {
        ll_fail("nodes");
        return;
    }
    if (count < 2) {
        return;
    }
    for (unsigned i = 0; i < count; i++) {
        size_t n = ll_macro_name(*(const void **)(nodes[i] + X4_OFF_X4_TREE_NODE_KEY), names[i], LL_NAME);
        if (n && second_key && n + 2 < LL_NAME) {
            names[i][n] = '/';
            ll_macro_name(*(const void **)(nodes[i] + 0x28), names[i] + n + 1, LL_NAME - n - 1);
        }
    }
    if (!ll_sorted(names, count, index)) {
        ll_fail("name");
        return;
    }
    ll_relink(map, nodes, index, count);
    ++ll_relinked;
}

/* ---- Rows ---- */

static int ll_in_window(void) {
    return ll_ring && ll_to && stats.active && boot_phase == 3 && stats.issued >= ll_from &&
           stats.issued <= ll_to;
}
static ll_row_t *ll_claim(LONG64 *index, const void *container, unsigned site, unsigned kind) {
    uint64_t runtime = 0, key = 0;
    unsigned klass = WORLD_KEY_NONE;
    if (container && read_local((const unsigned char *)container + 8, &runtime, 8) && runtime) {
        key = world_identity_key(runtime, &klass);
    }
    *index = InterlockedIncrement64(&ll_rows) - 1;
    ll_row_t *r = &ll_ring[(uint64_t)*index % LL_RING];
    InterlockedExchange64(&r->ready, -1);
    memset(r->ptr, 0, sizeof(r->ptr));
    memset(r->amount, 0, sizeof(r->amount));
    memset(r->stock, 0, sizeof(r->stock));
    memset(r->name, 0, sizeof(r->name));
    r->tick = stats.issued;
    r->key = key;
    r->site = (uint8_t)site;
    r->klass = (uint8_t)klass;
    r->kind = (uint8_t)kind;
    r->moved = 0;
    r->count = 0;
    r->todo = 0;
    r->rem = 0;
    return r;
}
/* The station's stock of a macro: the map at +0x510, count at +0x28 of the node. */
#ifndef LL_OWN_PLATFORM
static int32_t ll_stock(const unsigned char *container, const void *macro) {
    const unsigned char *map = container + X4_OFF_DEFENSIBLE_AMMUNITION_STORAGE, *best = map,
                        *n = *(const unsigned char *const *)(map + 8);
    while (n) {
        if (*(const uintptr_t *)(n + X4_OFF_X4_TREE_NODE_KEY) < (uintptr_t)macro) {
            n = *(const unsigned char *const *)(n + X4_OFF_X4_TREE_NODE_RIGHT);
        } else {
            best = n;
            n = *(const unsigned char *const *)(n + X4_OFF_X4_TREE_NODE_LEFT);
        }
    }
    return best != map && *(const uintptr_t *)(best + X4_OFF_X4_TREE_NODE_KEY) == (uintptr_t)macro
                   ? *(const int32_t *)(best + X4_OFF_X4_TREE_NODE_VALUE)
                   : 0;
}
#else
static int32_t ll_stock(const unsigned char *container, const void *macro);
#endif
/* After a generator, before any relinking: the target against the stock, in native order. */
static void ll_note_out(unsigned site, const unsigned char *container, unsigned char *map) {
    if (!ll_in_window()) {
        return;
    }
    unsigned char *nodes[LL_NODES];
    unsigned count = ll_nodes(map, nodes);
    if (count == 0xffffffffu) {
        return;
    }
    LONG64 index;
    ll_row_t *r = ll_claim(&index, container, site, LL_KIND_OUT);
    r->count = count;
    for (unsigned i = 0; i < count && i < LL_SHOWN; i++) {
        const void *macro = *(const void **)(nodes[i] + X4_OFF_X4_TREE_NODE_KEY);
        r->ptr[i] = (uint64_t)(uintptr_t)macro;
        r->amount[i] = *(const int32_t *)(nodes[i] + (site == LL_AMMO ? 0x28 : 0x30));
        r->stock[i] = container ? ll_stock(container, macro) : 0;
        ll_macro_name(macro, r->name[i], LL_ROW_NAME);
    }
    InterlockedExchange64(&r->ready, index);
}
static void ll_note_rest(unsigned detour, unsigned char **nodes, unsigned count, uint32_t todo, uint32_t rem,
                         int moved) {
    if (!ll_in_window()) {
        return;
    }
    LONG64 index;
    ll_row_t *r = ll_claim(&index, ll_current, LL_CALLS + detour, LL_KIND_REMAINDER);
    r->count = count;
    r->todo = todo;
    r->rem = rem;
    r->moved = (uint8_t)moved;
    for (unsigned i = 0; i < count && i < LL_SHOWN; i++) {
        const void *macro = *(const void **)(nodes[i] + X4_OFF_X4_TREE_NODE_KEY);
        r->ptr[i] = (uint64_t)(uintptr_t)macro;
        r->amount[i] = *(const int32_t *)(nodes[i] + X4_OFF_LOADOUT_MAP_NODE_AMOUNT);
        ll_macro_name(macro, r->name[i], LL_ROW_NAME);
    }
    InterlockedExchange64(&r->ready, index);
}

/* ---- The rest loops ---- */

/* The native rest loop, with the order chosen here; returns what is left of `left`.
 * Native: q = todo / size to each node, the first todo % size nodes one more, until todo is used up. */
static uint32_t ll_rest(unsigned char *map, uint32_t todo, uint32_t left, uint32_t detour) {
    uint64_t size = *(uint64_t *)(map + X4_OFF_X4_MAP_SIZE);
    if (!size) {
        return left;
    }
    uint32_t q = todo / (uint32_t)size, rem = todo % (uint32_t)size;
    unsigned char *nodes[LL_NODES], *order[LL_NODES];
    unsigned count = ll_nodes(map, nodes);
    if (count == 0xffffffffu) {
        if (ll_mode == LL_CANONICAL) {
            ll_fail("nodes");
        }
        for (unsigned char *n = *(unsigned char **)(map + X4_OFF_X4_MAP_FIRST); n != map && todo;
             n = ll_next(n)) {
            if (q) {
                *(uint32_t *)(n + X4_OFF_LOADOUT_MAP_NODE_AMOUNT) += q;
                todo -= q;
                left -= q;
            }
            if (rem && todo) {
                ++*(uint32_t *)(n + X4_OFF_LOADOUT_MAP_NODE_AMOUNT);
                --rem;
                --todo;
                --left;
            }
        }
        return left;
    }
    for (unsigned i = 0; i < count; i++) {
        order[i] = nodes[i];
    }
    if (rem) {
        ++ll_rests;
        char names[LL_NODES][LL_NAME];
        unsigned char index[LL_NODES];
        int moved = 0;
        for (unsigned i = 0; i < count; i++) {
            ll_macro_name(*(const void **)(nodes[i] + X4_OFF_X4_TREE_NODE_KEY), names[i], LL_NAME);
        }
        if (ll_sorted(names, count, index)) {
            /* Would the canonical order give the rest to other macros? */
            for (unsigned i = 0; i < rem && !moved; i++) {
                int found = 0;
                for (unsigned k = 0; k < rem; k++) {
                    if (index[k] == i) {
                        found = 1;
                    }
                }
                moved = !found;
            }
            if (moved) {
                ++ll_moved;
            }
            ll_note_rest(detour, nodes, count, todo, rem, moved);
            if (ll_mode == LL_CANONICAL) {
                for (unsigned i = 0; i < count; i++) {
                    order[i] = nodes[index[i]];
                }
            }
        } else {
            ll_note_rest(detour, nodes, count, todo, rem, 0);
            if (ll_mode == LL_CANONICAL) {
                ll_fail("name");
            }
        }
    }
    for (unsigned i = 0; i < count; i++) {
        unsigned char *n = order[i];
        if (q) {
            *(uint32_t *)(n + X4_OFF_LOADOUT_MAP_NODE_AMOUNT) += q;
            todo -= q;
            left -= q;
        }
        if (rem) {
            if (!todo) {
                break;
            }
            ++*(uint32_t *)(n + X4_OFF_LOADOUT_MAP_NODE_AMOUNT);
            --rem;
            --todo;
            --left;
        }
        if (!todo) {
            break;
        }
    }
    return left;
}

/* ---- The six calls ---- */

static uint64_t ll_forward(unsigned i, void *a, void *b, void *c, void *d, void *e, void *f, void *g,
                           void *h) {
    ll_fn fn = ll_native[i] ? ll_native[i] : (ll_fn)(void *)(X4P(ll_calls[i].target));
    return fn(a, b, c, d, e, f, g, h);
}
/* X4's ware sort sorts and uniques the ware list by address: a small vector, inline capacity 4, count +0x28.
 */
#ifndef LL_OWN_PLATFORM
static void ll_canonical_wares(unsigned char *vec) {
    uint64_t capacity = *(uint64_t *)(vec + X4_OFF_SMALL_VECTOR_CAPACITY),
             count = *(uint64_t *)(vec + X4_OFF_SMALL_VECTOR_COUNT);
    if (count < 2) {
        return;
    }
    if (count > LL_NODES) {
        ll_fail("nodes");
        return;
    }
    uint64_t *data = capacity == 4 ? (uint64_t *)vec : *(uint64_t **)vec, copy[LL_NODES];
    char names[LL_NODES][LL_NAME];
    unsigned char index[LL_NODES];
    for (unsigned i = 0; i < count; i++) {
        copy[i] = data[i];
        sw_ware_id_cap((const void *)(uintptr_t)data[i], names[i], LL_NAME);
        if (!strcmp(names[i], "?")) {
            names[i][0] = 0;
        }
    }
    if (!ll_sorted(names, (unsigned)count, index)) {
        ll_fail("name");
        return;
    }
    for (unsigned i = 0; i < count; i++) {
        data[i] = copy[index[i]];
    }
}
#else
static void ll_canonical_wares(unsigned char *vec);
#endif
static uint64_t ll_wares_entry(void *a, void *b, void *c, void *d, void *e, void *f, void *g, void *h) {
    uint64_t result = ll_forward(LL_WARES, a, b, c, d, e, f, g, h);
    ++ll_count[LL_WARES];
    if (ll_mode == LL_CANONICAL) {
        ll_canonical_wares(a);
    }
    return result;
}
/* Generator (container, result map, ...): the row, then the result in id order. */
static __attribute__((noinline)) uint64_t ll_generate(unsigned i, void *a, void *b, void *c, void *d, void *e,
                                                      void *f, void *g, void *h) {
    const void *saved = ll_current;
    ll_current = a;
    uint64_t result = ll_forward(i, a, b, c, d, e, f, g, h);
    ll_current = saved;
    ++ll_count[i];
    ll_note_out(i, a, b);
    if (ll_mode == LL_CANONICAL) {
        ll_canonical_map(b, 0);
    }
    return result;
}
static uint64_t ll_ammo_entry(void *a, void *b, void *c, void *d, void *e, void *f, void *g, void *h) {
    return ll_generate(LL_AMMO, a, b, c, d, e, f, g, h);
}
static uint64_t ll_deployable_entry(void *a, void *b, void *c, void *d, void *e, void *f, void *g, void *h) {
    return ll_generate(LL_DEPLOYABLE, a, b, c, d, e, f, g, h);
}
static uint64_t ll_unit_entry(void *a, void *b, void *c, void *d, void *e, void *f, void *g, void *h) {
    return ll_generate(LL_UNIT, a, b, c, d, e, f, g, h);
}
/* The existing-users walk (result, existing users, ...): it only walks the second map, keyed by macro and an
 * optional macro at +0x28. */
static uint64_t ll_existing_entry(void *a, void *b, void *c, void *d, void *e, void *f, void *g, void *h) {
    ++ll_count[LL_EXISTING];
    if (ll_mode == LL_CANONICAL) {
        ll_canonical_map(b, 1);
    }
    return ll_forward(LL_EXISTING, a, b, c, d, e, f, g, h);
}
/* The candidate pick (candidates, ...): a std::vector of 0x28-byte entries {ware, macro, ...}, built from a
 * map by address. NULL when sorted by macro ID, else why not. */
static const char *ll_sort_candidates(unsigned char *vec) {
    unsigned char *begin = *(unsigned char **)vec, *end = *(unsigned char **)(vec + 8);
    size_t count = (size_t)(end - begin) / 0x28u;
    if (count < 2) {
        return NULL;
    }
    if (count > LL_NODES) {
        return "nodes";
    }
    char names[LL_NODES][LL_NAME];
    unsigned char index[LL_NODES], copy[LL_NODES][0x28];
    for (size_t i = 0; i < count; i++) {
        memcpy(copy[i], begin + i * 0x28u, 0x28);
        ll_macro_name(*(const void **)(begin + i * 0x28u + 8), names[i], LL_NAME);
    }
    if (!ll_sorted(names, (unsigned)count, index)) {
        return "name";
    }
    for (size_t i = 0; i < count; i++) {
        memcpy(begin + i * 0x28u, copy[index[i]], 0x28);
    }
    return NULL;
}
static void ll_canonical_candidates(unsigned char *vec) {
    const char *why = ll_sort_candidates(vec);
    if (why) {
        ll_fail(why);
    }
}
static uint64_t ll_pick_entry(void *a, void *b, void *c, void *d, void *e, void *f, void *g, void *h) {
    ++ll_count[LL_PICK];
    if (ll_mode == LL_CANONICAL) {
        ll_canonical_candidates(a);
    }
    return ll_forward(LL_PICK, a, b, c, d, e, f, g, h);
}
/* C-twin stubs for -DX4MP_RUST_SHELL_CHECK; the shipped gate uses the Rust implementation in upgrade_groups.rs. */
static void ll_upgrade_groups_entry(uint8_t *vec) {
    (void)vec;
}
static void ll_gl_orig(uint8_t *out) {
    out[0] = 0x48u;
    out[1] = 0x8bu;
    out[2] = 0xc4u;
    out[3] = 0x48u;
    out[4] = 0x89u;
}
static int ll_gl_pin(const uint8_t *at, int patched) {
    unsigned char buf[32];
    if (!at || !read_local(at, buf, sizeof(buf))) {
        return 0;
    }
    return patched ? (buf[0] == 0xe9u && buf[5] == 0x58u && buf[6] == 0x20u)
                   : (buf[0] == 0x48u && buf[1] == 0x8bu && buf[2] == 0xc4u && buf[3] == 0x48u &&
                      buf[4] == 0x89u && buf[5] == 0x58u && buf[6] == 0x20u);
}
static void ll_gl_write_stub(uint8_t *out, const void *entry, const void *back) {
    memset(out, 0xcc, LL_GL_STUB_SIZE);
    memcpy(out + 0x50, &entry, 8);
    memcpy(out + 0x58, &back, 8);
}
#include "determinism/scripts/loadout_order/c_kept.h"
/* The row window; a configuration rerun with the same window is accepted. Before arming. */
static int ll_window(uint64_t from, uint64_t to) {
    if (ll_installed) {
        return from == ll_from && to == ll_to;
    }
    if (to && (from < 1 || to < from || to - from > 600)) {
        ll_stage = "window";
        return 0;
    }
    ll_from = from;
    ll_to = to;
    return 1;
}
#include "determinism/scripts/loadout_order/c_kept_arm.h"

/* ---- Status and rows ---- */

static const char *ll_site_name(unsigned site) {
    return site < LL_CALLS                ? ll_calls[site].name
           : site < LL_CALLS + LL_DETOURS ? ll_detours[site - LL_CALLS].name
                                          : "?";
}
static int ll_row(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&ll_rows, 0, 0);
    if (!ll_ring || (LONG64)index >= count) {
        return 0;
    }
    status_row row = status_begin(out, cap);
    if (count > (LONG64)LL_RING && index < (uint64_t)(count - (LONG64)LL_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const ll_row_t *r = &ll_ring[index % LL_RING];
    if (InterlockedCompareExchange64((volatile LONG64 *)&r->ready, 0, 0) != (LONG64)index) {
        return 0;
    }
    static const char *const classes[3] = {"saved", "created", "none"};
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "kind", r->kind == LL_KIND_OUT ? "out" : "remainder");
    status_text(&row, "site", ll_site_name(r->site));
    status_text(&row, "class", classes[r->klass < 3 ? r->klass : 2]);
    status_hex64(&row, "key", r->key);
    status_uint(&row, "count", r->count);
    status_uint(&row, "todo", r->todo);
    status_uint(&row, "rem", r->rem);
    status_uint(&row, "moved", r->moved);
    status_key(&row, "macros");
    for (unsigned i = 0; i < LL_SHOWN && i < r->count; i++) {
        status_append_text(&row, i ? "," : "");
        status_append_text(&row, r->name[i][0] ? r->name[i] : "?");
        status_append_text(&row, ":");
        status_append_int(&row, r->amount[i]);
        if (r->kind == LL_KIND_OUT) {
            status_append_text(&row, "/");
            status_append_int(&row, r->stock[i]);
        }
        status_append_text(&row, "@");
        status_append_hex_u64(&row, r->ptr[i]);
    }
    return status_end(&row);
}
static int ll_status(char *out, size_t cap) {
    static const char *const modes[3] = {"off", "observe", "canonical"};
    status_row row = status_begin(out, cap);
    status_int(&row, "installed", ll_installed);
    status_text(&row, "mode", modes[ll_mode >= 0 && ll_mode < 3 ? ll_mode : 0]);
    status_u64(&row, "frame", stats.issued);
    status_key(&row, "calls");
    status_append_u64(&row, ll_count[0]);
    status_append_text(&row, "/");
    status_append_u64(&row, ll_count[1]);
    status_append_text(&row, "/");
    status_append_u64(&row, ll_count[2]);
    status_append_text(&row, "/");
    status_append_u64(&row, ll_count[3]);
    status_append_text(&row, "/");
    status_append_u64(&row, ll_count[4]);
    status_append_text(&row, "/");
    status_append_u64(&row, ll_count[5]);
    status_u64(&row, "rests", ll_rests);
    status_u64(&row, "moved", ll_moved);
    status_u64(&row, "relinked", ll_relinked);
    status_i64(&row, "rows", ll_rows);
    status_key(&row, "window");
    status_append_u64(&row, ll_from);
    status_append_text(&row, "-");
    status_append_u64(&row, ll_to);
    status_int(&row, "restored", ll_restored);
    status_text(&row, "stage", ll_stage);
    status_i64(&row, "failures", ll_failures);
    return status_end(&row);
}
#else
#include "determinism/scripts/loadout_order/rust.h"
#endif

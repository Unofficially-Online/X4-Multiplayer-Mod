/* Order canon: generated loadouts and script tables follow macro and ware IDs, not heap addresses.
 * A macro's or ware's address is per process. Loadout generation took candidates in ware-address order, and
 * script tables keyed by a ware or macro sort by address, so picks, .keys.list and .random differed.
 * On in every session: native_gate_order_canon = 'canonical'; 'observe' counts what would differ.
 * Limits: a candidate list that cannot be ordered stops the session (stop 173).
 * History: docs/native/history/order_canon.md */

#ifndef X4MP_RUST_ORDER_CANON /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The 14 calls of GenerateLoadout's candidate pick go through one stub to oc_pick, which sorts the candidates
 * by macro ID first ('canonical'). The script table comparator is detoured where it compares the values
 * themselves: wares and macros compare by ID, every other type and equal IDs as X4 does. Every table goes
 * through that one comparator, fixed before the snapshot load builds any, so trees stay consistent.
 * The second half of the file is a read-only census of the macro and ware databases in address order. */

/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in determinism/scripts/lua/order_canon_lua.h.
 *   oc_window(from, to), oc_arm(mode)   gate.order_canon, before the snapshot load: stubs and patches
 *   oc_pick_entry(...)                  called by X4 through the stub, at each of the 14 pick calls
 *   oc_less(a, b)                       called by X4 through the comparator's stub, every table comparison
 *   oc_owned()                          every gate tick, with the other sites
 *   oc_check()                          in its turn of the gate's checks: sites and pins kept, else stop 173
 *   oc_restore()                        at the stop: X4's bytes back
 *   oc_status(out, size)                the ORDER_CANON status row
 *   oc_row(index, out, size)            one ORDER_CANON_ROW of the window
 *   ao_arm(tick)                        gate.address_order, before load: the first sample
 *   ao_on_tick()                        the row drain on the UI thread: the sample at the tick
 *   ao_walk(map, ...)                   also determinism/creation/macro_arena.h: a database map in key order
 *   ao_status(out, size), ao_row(...)   the ADDRESS_ORDER status row and rows */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_order_canon        'canonical' (default) | 'observe'
 *   native_gate_order_canon_rows   diagnostic: {from, to} ticks, at most 600; a row per pick of 2+ candidates
 *   native_gate_address_order      diagnostic: the tick of the second sample (census_address_order.py)
 * Stop reason: OC_STOP_REASON. */

#include "determinism/scripts/order_canon/types.h"

/* ---- State ---- */

/* Install (UI thread at arm, main thread at the check and the stop). */
static int oc_mode, oc_installed, oc_restored;
static unsigned oc_done, oc_orgsub_done; /* bit i: pick site i; bit OC_PICKS: the comparator */
#include "determinism/scripts/order_canon/c_shared.h"
static oc_row_t *oc_ring;
/* Counters: rows and failures Interlocked; the rest by the thread that picks or compares (rows only). */
static volatile LONG64 oc_rows, oc_failures, oc_orgsub_calls;
static uint64_t oc_from, oc_to, oc_picks_seen, oc_moved, oc_less_ware, oc_less_macro, oc_inverted_ware,
        oc_inverted_macro;
static const char *oc_stage = "idle";
static oc_fn oc_native; /* tests substitute */
static void oc_fail(const char *why) {
    oc_stage = why;
    InterlockedIncrement64(&oc_failures);
}

/* ---- IDs ---- */

/* An MSVC std::string in an object that lives for the whole process: size +0x10, capacity +0x18. */
static int oc_id(const unsigned char *object, unsigned at, const char **text, size_t *length) {
    if (!object) {
        return 0;
    }
    const unsigned char *s = object + at;
    uint64_t size = *(const uint64_t *)(s + X4_OFF_STD_STRING_SIZE),
             capacity = *(const uint64_t *)(s + X4_OFF_STD_STRING_CAPACITY);
    if (!size || size > 4096 || capacity < size) {
        return 0;
    }
    *text = capacity < 16 ? (const char *)s : *(const char *const *)s;
    *length = (size_t)size;
    return *text != NULL;
}
/* The comparator's type-0x47/0x49/0x50 answer: -1 no answer, else whether a sorts before b by id. */
static int oc_id_less(int type, const unsigned char *a, const unsigned char *b) {
    unsigned at = (type == OC_TYPE_WARE || type == OC_TYPE_FACTION) ? OC_WARE_ID : OC_MACRO_ID;
    const char *ta, *tb;
    size_t na, nb;
    if (!oc_id(a, at, &ta, &na) || !oc_id(b, at, &tb, &nb)) {
        return -1;
    }
    int c = memcmp(ta, tb, na < nb ? na : nb);
    if (!c && na == nb) {
        return -1;
    }
    return c ? c < 0 : na < nb;
}

/* ---- The comparator ---- */

/* Called from the comparator's stub: a and b are script values of the same type {int type; ...; value +8}. */
static uint64_t oc_less(const unsigned char *a, const unsigned char *b) {
    uint64_t x = *(const uint64_t *)(a + X4_OFF_VALUE_SCRIPT_VALUE_PAYLOAD),
             y = *(const uint64_t *)(b + X4_OFF_VALUE_SCRIPT_VALUE_PAYLOAD);
    int native = x < y, type = *(const int *)a;
    if ((type == OC_TYPE_WARE || type == OC_TYPE_FACTION || type == OC_TYPE_MACRO) && x != y) {
        if (type == OC_TYPE_WARE) {
            ++oc_less_ware;
        } else if (type == OC_TYPE_MACRO) {
            ++oc_less_macro;
        }
        int by_id =
                oc_id_less(type, (const unsigned char *)(uintptr_t)x, (const unsigned char *)(uintptr_t)y);
        if (by_id >= 0 && by_id != native) {
            if (type == OC_TYPE_WARE) {
                ++oc_inverted_ware;
            } else if (type == OC_TYPE_MACRO) {
                ++oc_inverted_macro;
            }
            if (oc_mode == OC_CANONICAL) {
                return (uint64_t)by_id;
            }
        }
    }
    return (uint64_t)native;
}

/* ---- Loadout picks ---- */

static int oc_in_window(void) {
    return oc_ring && oc_to && stats.active && boot_phase == 3 && stats.issued >= oc_from &&
           stats.issued <= oc_to;
}
static void oc_note(uint32_t site, const uint64_t *macros, unsigned count, int moved) {
    LONG64 index = InterlockedIncrement64(&oc_rows) - 1;
    oc_row_t *r = &oc_ring[(uint64_t)index % OC_RING];
    InterlockedExchange64(&r->ready, -1);
    memset(r->ptr, 0, sizeof(r->ptr));
    memset(r->name, 0, sizeof(r->name));
    r->tick = stats.issued;
    r->site = site;
    r->count = count;
    r->moved = (uint8_t)moved;
    for (unsigned i = 0; i < count && i < OC_SHOWN; i++) {
        r->ptr[i] = macros[i];
        ll_macro_name((const void *)(uintptr_t)macros[i], r->name[i], LL_ROW_NAME);
    }
    InterlockedExchange64(&r->ready, index);
}
/* All 14 sites call this through one stub: the site is the return address. */
static __attribute__((noinline)) uint64_t oc_pick(uint32_t site, void *a, void *b, void *c, void *d, void *e,
                                                  void *f, void *g, void *h) {
    ++oc_picks_seen;
    unsigned char *vec = a, *begin = *(unsigned char **)vec,
                  *end = *(unsigned char **)(vec + X4_OFF_VECTOR_END);
    size_t count = (size_t)(end - begin) / X4_EQUIPMENT_CANDIDATE_SIZE;
    if (count >= 2) {
        uint64_t before[LL_NODES], after;
        unsigned shown = count < LL_NODES ? (unsigned)count : LL_NODES;
        for (unsigned i = 0; i < shown; i++) {
            before[i] = *(const uint64_t *)(begin + i * X4_EQUIPMENT_CANDIDATE_SIZE + 8);
        }
        int moved = 0;
        if (oc_mode == OC_CANONICAL) {
            const char *why = ll_sort_candidates(vec);
            if (why) {
                oc_fail(why);
            }
            for (unsigned i = 0; i < shown && !moved; i++) {
                after = *(const uint64_t *)(begin + i * X4_EQUIPMENT_CANDIDATE_SIZE + 8);
                moved = after != before[i];
            }
        } else {
            /* Would id order differ? */
            char names[2][LL_NAME];
            for (unsigned i = 0; i + 1 < shown && !moved; i++) {
                ll_macro_name((const void *)(uintptr_t)before[i], names[0], LL_NAME);
                ll_macro_name((const void *)(uintptr_t)before[i + 1], names[1], LL_NAME);
                moved = strcmp(names[0], names[1]) > 0;
            }
        }
        if (moved) {
            ++oc_moved;
        }
        if (oc_in_window()) {
            oc_note(site, before, shown, moved);
        }
    }
    oc_fn fn = oc_native ? oc_native : (oc_fn)(void *)(X4P(OC_TARGET));
    return fn(a, b, c, d, e, f, g, h);
}
#include "determinism/scripts/order_canon/c_kept.h"
static int oc_window(uint64_t from, uint64_t to) {
    if (oc_installed) {
        return from == oc_from && to == oc_to;
    }
    if (to && (from < 1 || to < from || to - from > 600)) {
        oc_stage = "window";
        return 0;
    }
    oc_from = from;
    oc_to = to;
    return 1;
}
#include "determinism/scripts/order_canon/c_kept_arm.h"

/* ---- Status and rows ---- */

static int oc_row(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&oc_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if (!oc_ring || (LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)OC_RING && index < (uint64_t)(count - (LONG64)OC_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const oc_row_t *r = &oc_ring[index % OC_RING];
    if (InterlockedCompareExchange64((volatile LONG64 *)&r->ready, 0, 0) != (LONG64)index) {
        return 0;
    }
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_hex(&row, "site", r->site);
    status_uint(&row, "count", r->count);
    status_uint(&row, "moved", r->moved);
    status_key(&row, "macros");
    if (!status_fits(&row)) {
        return 0;
    }
    for (unsigned i = 0; i < OC_SHOWN && i < r->count; i++) {
        status_append_text(&row, i ? "," : "");
        status_append_text(&row, r->name[i][0] ? r->name[i] : "?");
        status_append_text(&row, "@");
        status_append_hex_u64(&row, r->ptr[i]);
        if (!status_fits(&row)) {
            return 0;
        }
    }
    return status_length(&row);
}
static int oc_status(char *out, size_t cap) {
    static const char *const modes[3] = {"off", "observe", "canonical"};
    status_row row = status_begin(out, cap);
    status_int(&row, "installed", oc_installed);
    status_text(&row, "mode", modes[oc_mode >= 0 && oc_mode < 3 ? oc_mode : 0]);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "picks", oc_picks_seen);
    status_u64(&row, "moved", oc_moved);
    status_key(&row, "less");
    status_append_u64(&row, oc_less_ware);
    status_append_text(&row, "/");
    status_append_u64(&row, oc_less_macro);
    status_key(&row, "inverted");
    status_append_u64(&row, oc_inverted_ware);
    status_append_text(&row, "/");
    status_append_u64(&row, oc_inverted_macro);
    status_i64(&row, "rows", oc_rows);
    status_key(&row, "window");
    status_append_u64(&row, oc_from);
    status_append_text(&row, "-");
    status_append_u64(&row, oc_to);
    status_int(&row, "restored", oc_restored);
    status_text(&row, "stage", oc_stage);
    status_i64(&row, "failures", oc_failures);
    status_key(&row, "orgsub");
    status_append_u64(&row, (uint64_t)(oc_orgsub_done != 0));
    status_append_text(&row, "/");
    status_append_u64(&row, (uint64_t)InterlockedCompareExchange64(&oc_orgsub_calls, 0, 0));
    return status_end(&row);
}

/* ---- Address order census (diagnostic) ---- */

/* native_gate_address_order: the macro and ware databases listed in address order, read only, at arm and at a
 * tick. The databases are maps of the ID's hash to the object. */
/* Rows and samples (UI thread at arm and at the tick; rows Interlocked). */
static ao_row_t *ao_ring;
static volatile LONG64 ao_rows;
static uint64_t ao_tick, ao_totals[2][2];
static int ao_armed;
static volatile LONG ao_sampled;
static const char *ao_stage = "idle";
static int ao_by_address(const void *a, const void *b) {
    uint64_t x = ((const ao_entry_t *)a)->address, y = ((const ao_entry_t *)b)->address;
    return x < y ? -1 : x > y;
}
/* The map walked through guarded reads: another thread may be creating macros. Returns entries, *partial when
 * the walk broke off. */
static size_t ao_walk(const unsigned char *map, ao_entry_t *entries, size_t room, int *partial) {
    uint64_t first = 0;
    size_t k = 0;
    *partial = 0;
    if (!read_local(map + 0x20, &first, 8)) {
        *partial = 1;
        return 0;
    }
    const unsigned char *n = (const unsigned char *)(uintptr_t)first;
    while (n && n != map) {
        unsigned char node[0x30];
        if (k >= room || !read_local(n, node, sizeof(node))) {
            *partial = 1;
            break;
        }
        uint64_t id, object, right;
        memcpy(&id, node + X4_OFF_X4_TREE_NODE_KEY, 8);
        memcpy(&object, node + X4_OFF_X4_TREE_NODE_VALUE, 8);
        memcpy(&right, node + X4_OFF_X4_TREE_NODE_RIGHT, 8);
        entries[k].address = object;
        entries[k].id = (uint32_t)id;
        k++;
        if (right) {
            const unsigned char *r = (const unsigned char *)(uintptr_t)right;
            unsigned guard = 0;
            for (;;) {
                uint64_t left = 0;
                if (++guard > 4096 || !x4_x4_tree_node_read_left_at(r, &left, 8)) {
                    *partial = 1;
                    return k;
                }
                if (!left) {
                    break;
                }
                r = (const unsigned char *)(uintptr_t)left;
            }
            n = r;
        } else {
            uint64_t parent = 0, left = 0;
            const unsigned char *c = n;
            unsigned guard = 0;
            for (;;) {
                if (++guard > 4096 || !read_local(c, &parent, 8) ||
                    !x4_x4_tree_node_read_left_at((const unsigned char *)(uintptr_t)parent, &left, 8)) {
                    *partial = 1;
                    return k;
                }
                if (left == (uint64_t)(uintptr_t)c) {
                    break;
                }
                c = (const unsigned char *)(uintptr_t)parent;
            }
            n = (const unsigned char *)(uintptr_t)parent;
        }
    }
    return k;
}
static void ao_emit(unsigned when, unsigned kind, const ao_entry_t *entries, size_t total, int partial) {
    for (size_t at = 0, part = 0; at < total || part == 0; at += AO_IDS_PER_ROW, part++) {
        LONG64 index = InterlockedIncrement64(&ao_rows) - 1;
        if ((uint64_t)index >= AO_RING) {
            return;
        }
        ao_row_t *r = &ao_ring[index];
        unsigned count = total - at < AO_IDS_PER_ROW ? (unsigned)(total - at) : AO_IDS_PER_ROW;
        for (unsigned i = 0; i < count; i++) {
            r->ids[i] = entries[at + i].id;
        }
        r->at = count ? entries[at].address : 0;
        r->total = (uint32_t)total;
        r->part = (uint32_t)part;
        r->count = count;
        r->when = (uint8_t)when;
        r->kind = (uint8_t)kind;
        r->partial = (uint8_t)partial;
    }
}
static void ao_sample_map(unsigned when, unsigned kind, const unsigned char *map) {
    ao_entry_t *entries =
            VirtualAlloc(NULL, sizeof(ao_entry_t) * AO_MAX, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!entries) {
        ao_stage = "page";
        return;
    }
    int partial = 0;
    size_t total = ao_walk(map, entries, AO_MAX, &partial);
    qsort(entries, total, sizeof(*entries), ao_by_address);
    ao_totals[when][kind] = total;
    ao_emit(when, kind, entries, total, partial);
    VirtualFree(entries, 0, MEM_RELEASE);
}
static void ao_sample(unsigned when) {
    uint64_t macro = 0, ware = 0;
    if (read_local(X4P(AO_MACRO_DB), &macro, 8) && macro) {
        ao_sample_map(when, 0, (const unsigned char *)(uintptr_t)macro + AO_MACRO_MAP);
    }
    if (read_local(X4P(AO_WARE_DB), &ware, 8) && ware) {
        ao_sample_map(when, 1, (const unsigned char *)(uintptr_t)ware + AO_WARE_MAP);
    }
}
/* At arm, on the MoveWorker; the second sample comes from ao_on_tick. A rerun with the same tick is
 * accepted. */
static int ao_arm(uint64_t tick) {
    if (ao_armed) {
        return ao_tick == tick;
    }
    if (tick < 1 || tick > 18000) {
        ao_stage = "tick";
        return 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!ao_ring) {
        ao_ring = VirtualAlloc(NULL, sizeof(ao_row_t) * AO_RING, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        SESSION_BUFFER(ao_ring);
    }
    if (!ao_ring) {
        ao_stage = "page";
        return 0;
    }
    ao_tick = tick;
    ao_rows = 0;
    ao_sampled = 0;
    ao_armed = 1;
    ao_stage = "armed";
    ao_sample(0);
    return 1;
}
/* From the row drain, on the UI thread: gate_tick does not run there, so a check of ui_thread would never
 * pass from it. */
static void ao_on_tick(void) {
    if (ao_armed && stats.active && boot_phase == 3 && stats.issued >= ao_tick &&
        GetCurrentThreadId() == ui_thread && !InterlockedCompareExchange(&ao_sampled, 1, 0)) {
        ao_sample(1);
        ao_stage = "sampled";
    }
}
static int ao_row(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&ao_rows, 0, 0);
    if (!ao_ring || (LONG64)index >= count || index >= AO_RING) {
        return 0;
    }
    const ao_row_t *r = &ao_ring[index];
    status_row row = status_begin(out, cap);
    status_u64(&row, "index", index);
    status_text(&row, "when", r->when ? "tick" : "arm");
    status_text(&row, "kind", r->kind ? "ware" : "macro");
    status_uint(&row, "total", r->total);
    status_uint(&row, "part", r->part);
    status_uint(&row, "partial", r->partial);
    status_hex_u64(&row, "at", r->at);
    status_key(&row, "ids");
    for (unsigned i = 0; i < r->count; i++) {
        status_append_text(&row, i ? "," : "");
        status_append_hex_digits(&row, r->ids[i], 8);
    }
    return status_end(&row);
}
static int ao_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", ao_armed);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "tick", ao_tick);
    status_int(&row, "sampled", ao_sampled);
    status_key(&row, "macros");
    status_append_u64(&row, ao_totals[0][0]);
    status_append_text(&row, "/");
    status_append_u64(&row, ao_totals[1][0]);
    status_key(&row, "wares");
    status_append_u64(&row, ao_totals[0][1]);
    status_append_text(&row, "/");
    status_append_u64(&row, ao_totals[1][1]);
    status_i64(&row, "rows", ao_rows);
    status_text(&row, "stage", ao_stage);
    return status_end(&row);
}
#else
#include "determinism/scripts/order_canon/rust.h"
#endif

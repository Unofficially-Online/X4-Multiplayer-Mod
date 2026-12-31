/* Island order: the contacts of a physics island are solved in an order every client computes alike.
 * Jolt sorts each island's contact constraints by a key built from BodyIDs, which a hot joiner or another
 * process hands out differently. Before the sort, a stub gives every constraint a key of what every client
 * holds alike: the bodies' owners by portable ID, the normal, the points.
 * On in every session: native_gate_island_order = true (needs native_gate_world_identities).
 * Limits: a body without a keyed owner (a thing made in this step) adds where it stands (counted unkeyed).
 * History: docs/native/history/island_order.md */

#ifndef X4MP_RUST_ISLAND_ORDER /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   iorder_arm()                    Lua gate.island_order, UI thread, before the first frame (a joiner
 *                                   alike); an identical rerun after a loading-UI reload is accepted
 *   iorder_sort(begin, end, mgr)    called by X4 through the stub, on the thread that solves the island
 *   iorder_owned(), iorder_check()  core/gate.c: the code check; every gate tick (stop 215)
 *   iorder_restore()                at the stop
 *   iorder_status(out, capacity)    Lua gate.island_order_status: the ISLAND_ORDER row
 * The Linux gate's twin (linux/gate_island_order.h) hashes the same bytes; the tests check one golden key.
 * The Lua methods are in determinism/physics/lua/island_order_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_island_order      default on: the rekey
 * Stop: IORDER_STOP_REASON (215), an unreadable constraint, or a changed site or pin.
 * Counted: sorts, constraints, unkeyed bodies, ties left after the sort, pointer-like words among the
 * hashed bytes (a layout check, 0 expected) and out-of-range point counts. */

/* ---- The site, its pins and the state ---- */

#include "determinism/physics/island_order/types.h"
#define IORDER_SITE 0x13d71ddu
#define IORDER_SORT 0x13eb190u
static const struct {
    unsigned rva, size;
    const char *sha;
} iorder_pins[] = {
        {0x13d71b0u, 0x32u,
         "743c199599b6f654802c8fe34c4c32c06d2884aa0b73c47e0ac6f03b5001dc52"}, /* the deterministic block, the sort call */
        {0x13eb280u, 0x49u,
         "43ea1f4363b09227a14024d60460bc9c684b71d78ab179e78a4fbd4a420fea3a"}, /* the comparator: key +0x10, BodyIDs */
        {0x13e4776u, 0x2eu,
         "6a8c3a3ec82bb8168bc8cf46c98e90a026bef597ef42435c3958063dfc0cd7e5"}, /* AddContactConstraint: 0x360, bodies, key */
};
static unsigned char *iorder_stub;
/* rekey 0: the stub for the CONSTRAINT trace alone */
static int iorder_installed, iorder_restored, iorder_rekey;
static const char *iorder_stage = "idle";
static volatile LONG64 iorder_failures;
static uint64_t iorder_sorts, iorder_constraints, iorder_unkeyed, iorder_ties, iorder_pointerish,
        iorder_badcount;
static uint64_t iorder_owner_key_native(uint64_t runtime) {
    unsigned klass;
    return world_identity_key(runtime, &klass);
}
static uint64_t (*iorder_owner_key)(uint64_t) = iorder_owner_key_native; /* tests replace it */
static void (*iorder_original)(uint32_t *, uint32_t *, void *); /* tests replace it (0: the image's sort) */

/* ---- The key ---- */

static uint64_t iorder_fnv(uint64_t h, const void *p, size_t n) {
    const unsigned char *b = p;
    for (size_t i = 0; i < n; i++) {
        h ^= b[i];
        h *= 0x100000001b3ull;
    }
    return h;
}
/* A qword that reads like a user-space pointer (the high dword 1 .. 0x7fff): two floats would make it a
 * denormal. */
static int iorder_pointer_like(const unsigned char *p, size_t n) {
    int hits = 0;
    for (size_t i = 0; i + 8 <= n; i += 8) {
        uint64_t q;
        memcpy(&q, p + i, 8);
        const uint32_t hi = (uint32_t)(q >> 32);
        if (hi >= 1u && hi <= 0x7fffu) {
            ++hits;
        }
    }
    return hits;
}
/* A body's part of the key: its owner's portable ID and record (keyed 1), else its place (keyed 0). */
static int iorder_body(const unsigned char *body, uint64_t *key, unsigned char *which) {
    unsigned char *record = NULL, *owner = NULL, *records[2] = {NULL, NULL};
    uint64_t runtime = 0;
    *key = 0;
    *which = 4; /* nobody's record */
    if (body && read_local(body + 0x50, &record, 8) && record && read_local(record, &owner, 8) && owner &&
        read_local(owner + 8, &runtime, 8) && runtime && read_local(owner + 0x260, records, 16)) {
        const uint64_t k = iorder_owner_key(runtime);
        if (record == records[0] || record == records[1]) {
            *which = record == records[0] ? 0u : 1u;
            if (k) {
                *key = k;
                return 1;
            }
            *which += 2u; /* both records' bodies can stand at one place */
        }
    }
    if (body) {
        unsigned char place[0x20]; /* the position's three floats, the turn's four at +0x10 */
        if (read_local(body, place, sizeof(place))) {
            *key = iorder_fnv(iorder_fnv(0xcbf29ce484222325ull, place, 12), place + 0x10, 16);
        }
    }
    return 0;
}
/* The key of one constraint, the FNV-1a hash of the bodies' parts, the normal through the inertia scales,
 * the point count and each point's first 24 bytes; 0 when unreadable. */
static uint64_t iorder_key(const unsigned char *c) {
    unsigned char *body[2] = {NULL, NULL}, fields[0x20], point[24];
    uint32_t count = 0;
    uint64_t h = 0xcbf29ce484222325ull;
    if (!read_local(c, body, 16) || !read_local(c + 0x18, fields, 0x20) || !read_local(c + 0x38, &count, 4)) {
        return 0;
    }
    for (unsigned k = 0; k < 2; k++) {
        uint64_t key;
        unsigned char which;
        if (!iorder_body(body[k], &key, &which)) {
            ++iorder_unkeyed;
        }
        h = iorder_fnv(h, &key, 8);
        h = iorder_fnv(h, &which, 1);
    }
    iorder_pointerish += (uint64_t)iorder_pointer_like(fields, 0x20);
    h = iorder_fnv(h, fields, 0x20);
    if (!count || count > IORDER_POINTS) {
        ++iorder_badcount;
        count = 0;
    }
    h = iorder_fnv(h, &count, 4);
    for (uint32_t k = 0; k < count; k++) {
        if (!read_local(c + 0x40 + IORDER_POINT * k, point, 24)) {
            return 0;
        }
        iorder_pointerish += (uint64_t)iorder_pointer_like(point, 24);
        h = iorder_fnv(h, point, 24);
    }
    return h ? h : 1u;
}
/* The keys of the constraints [begin, end) of the manager's array; 1, 0 when one was unreadable. */
static int iorder_rekey_range(uint32_t *begin, uint32_t *end, const unsigned char *manager) {
    unsigned char *array = NULL;
    if (!begin || end < begin || !manager || !read_local(manager + IORDER_ARRAY, &array, 8) || !array) {
        return 0;
    }
    for (uint32_t *i = begin; i < end; i++) {
        unsigned char *c = array + (size_t)*i * IORDER_STRIDE;
        const uint64_t key = iorder_key(c);
        if (!key) {
            return 0;
        }
        memcpy(c + 0x10, &key, 8);
    }
    return 1;
}
static uint64_t iorder_ties_in(const uint32_t *begin, const uint32_t *end, const unsigned char *manager) {
    unsigned char *array = NULL;
    uint64_t ties = 0, prev = 0;
    if (!read_local(manager + IORDER_ARRAY, &array, 8) || !array) {
        return 0;
    }
    for (const uint32_t *i = begin; i < end; i++) {
        uint64_t key = 0;
        read_local(array + (size_t)*i * IORDER_STRIDE + 0x10, &key, 8);
        if (i > begin && key == prev) {
            ++ties;
        }
        prev = key;
    }
    return ties;
}

/* ---- The sort hook and the trace's actor ---- */

/* The new keys, then X4's sort; the key is the only input of the solve order this changes. */
static void iorder_sort(uint32_t *begin, uint32_t *end, void *manager) {
    iorder_sort_fn original = iorder_original ? iorder_original : (iorder_sort_fn)(void *)(X4P(IORDER_SORT));
    const int rekey = iorder_rekey && end > begin + 1;
    if (rekey) {
        ++iorder_sorts;
        iorder_constraints += (uint64_t)(end - begin);
        if (!iorder_rekey_range(begin, end, manager)) {
            InterlockedIncrement64(&iorder_failures);
        }
    }
    original(begin, end, manager);
    if (rekey) {
        iorder_ties += iorder_ties_in(begin, end, manager);
    }
}
/* ---- Install, check, restore ---- */

static int32_t iorder_rel_to(const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(IORDER_SITE) + 5));
}
/* 0 original, 1 ours, -1 anything else. */
static int iorder_call_state(void) {
    unsigned char now[5];
    int32_t d;
    if (!read_local(X4P(IORDER_SITE), now, 5) || now[0] != 0xe8) {
        return -1;
    }
    memcpy(&d, now + 1, 4);
    if (d == iorder_rel_to(X4P(IORDER_SORT))) {
        return 0;
    }
    return iorder_stub && d == iorder_rel_to(iorder_stub) ? 1 : -1;
}
/* The pinned blocks, with our call displacement read as X4's. */
static int iorder_pins_ok(void) {
    static unsigned char copy[0x80];
    for (unsigned p = 0; p < sizeof(iorder_pins) / sizeof(*iorder_pins); p++) {
        const unsigned rva = iorder_pins[p].rva, size = iorder_pins[p].size;
        if (size > sizeof(copy) || !read_local(X4P(rva), copy, size)) {
            return 0;
        }
        if (IORDER_SITE >= rva && IORDER_SITE + 5 <= rva + size) {
            if (iorder_call_state() < 0) {
                return 0;
            }
            const int32_t d = iorder_rel_to(X4P(IORDER_SORT));
            memcpy(copy + (IORDER_SITE - rva) + 1, &d, 4);
        }
        if (!hash_ok(copy, size, iorder_pins[p].sha)) {
            return 0;
        }
    }
    return 1;
}
static unsigned char *iorder_alloc_near(void) {
    const uintptr_t at = (uintptr_t)(X4P(IORDER_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance),
                                            IORDER_STUB_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            const intptr_t lo = (intptr_t)p - (intptr_t)(X4P(IORDER_SITE) + 5),
                           hi = (intptr_t)(p + IORDER_STUB_SIZE) - (intptr_t)(X4P(IORDER_SITE) + 5);
            if (lo >= INT32_MIN && hi <= INT32_MAX) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int iorder_stub_owned(void) {
    void *t = NULL;
    return iorder_stub && iorder_stub[0] == 0xff && iorder_stub[1] == 0x25 &&
           read_local(iorder_stub + 6, &t, 8) && t == (void *)iorder_sort;
}
static int iorder_cas(int32_t expected, int32_t value) {
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(IORDER_SITE + 1, e, v, 4);
}
static int iorder_install(int rekey) {
    if (!stats.active || (boot_mode && boot_phase) || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (iorder_call_state() != 0) {
        iorder_stage = "site";
        return 0;
    }
    if (!iorder_pins_ok()) {
        iorder_stage = "pins";
        return 0;
    }
    if (!iorder_stub) {
        iorder_stub = iorder_alloc_near();
    }
    if (!iorder_stub) {
        iorder_stage = "memory";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(iorder_stub, IORDER_STUB_SIZE, PAGE_READWRITE, &old)) {
        iorder_stage = "stub";
        return 0;
    }
    {
        static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
        void *target = (void *)iorder_sort;
        memset(iorder_stub, 0xcc, 64);
        memcpy(iorder_stub, jump, 6);
        memcpy(iorder_stub + 6, &target, 8);
    }
    if (!VirtualProtect(iorder_stub, IORDER_STUB_SIZE, PAGE_EXECUTE_READ, &ignored)) {
        iorder_stage = "stub";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), iorder_stub, IORDER_STUB_SIZE);
    iorder_sorts = iorder_constraints = iorder_unkeyed = iorder_ties = iorder_pointerish = iorder_badcount =
            0;
    iorder_failures = 0;
    iorder_rekey = rekey;
    if (!iorder_cas(iorder_rel_to(X4P(IORDER_SORT)), iorder_rel_to(iorder_stub))) {
        iorder_rekey = 0;
        iorder_stage = "cas";
        return 0;
    }
    iorder_installed = 1;
    iorder_restored = 0;
    iorder_stage = "armed";
    return 1;
}
static int iorder_arm(void) {
    if (iorder_installed && iorder_rekey) {
        return stats.active; /* identical rerun after a loading-UI reload */
    }
    if (!stats.active || (boot_mode && boot_phase) || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!world_identity_installed) {
        iorder_stage = "needs";
        return 0;
    }
    if (iorder_installed) {
        iorder_rekey = 1;
        iorder_stage = "armed";
        return 1;
    } /* the trace's stub, now rekeying */
    return iorder_install(1);
}
static int iorder_owned(void) {
    return !iorder_installed || (iorder_call_state() == 1 && iorder_stub_owned());
}
/* Every gate tick on the main thread; any failure stops the gate with reason 215. */
static int iorder_check(void) {
    if (InterlockedCompareExchange64(&iorder_failures, 0, 0)) {
        iorder_stage = "unreadable";
        return 0;
    }
    const char *why = !iorder_owned() ? "site_changed" : !iorder_pins_ok() ? "block_changed" : NULL;
    if (why) {
        iorder_stage = why;
        InterlockedIncrement64(&iorder_failures);
        return 0;
    }
    return 1;
}
static void iorder_restore(void) {
    if (!iorder_installed) {
        return;
    }
    if (iorder_call_state() == 1 && iorder_cas(iorder_rel_to(iorder_stub), iorder_rel_to(X4P(IORDER_SORT)))) {
        iorder_installed = 0;
        iorder_restored = 1;
    }
}

/* ---- Status ---- */

static int iorder_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_int(&row, "installed", iorder_installed && iorder_rekey);
    status_u64(&row, "sorts", iorder_sorts);
    status_u64(&row, "constraints", iorder_constraints);
    status_u64(&row, "unkeyed", iorder_unkeyed);
    status_u64(&row, "ties", iorder_ties);
    status_u64(&row, "pointerish", iorder_pointerish);
    status_u64(&row, "badcount", iorder_badcount);
    status_int(&row, "restored", iorder_restored);
    status_text(&row, "stage", iorder_stage);
    status_i64(&row, "failures", iorder_failures);
    status_text(&row, "nameless", "place");
    return status_end(&row);
}
#else
#include "determinism/physics/island_order/rust.h"
#endif

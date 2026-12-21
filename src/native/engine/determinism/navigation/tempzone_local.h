/* Temporary zones local: a client's own display never makes a temporary zone or stamps a zone's use.
 * X4's map, menus and course plotting ask for zones themselves, so a course a player plotted made a zone,
 * or kept one alive, in one client's world only, and the runtime IDs parted. Here a call from this client's
 * own stack (the runtime IDs' UI rules) gets the sector itself or no zone, and its lookups stamp nothing.
 * The simulation's calls stay X4's, on every client.
 * On in every session: native_gate_tempzone_local (Windows gate); needs native_gate_runtime_ids_local.
 * History: docs/native/history/tempzone_local.md */

#ifndef X4MP_RUST_TEMPZONE_LOCAL /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * CreateTempZone's and the zone reference stamp's first instructions jump to stubs on the module's near page.
 * A local call: GetZoneAt and the mission objective's route get the sector itself (the course is plotted on
 * the sector with the offset); the map's order display, route search, and build plot placement get no zone;
 * unknown callers get X4's zone (counted). A local lookup stamps nothing, and a temporary zone it found
 * for a course is answered as none, so a course never holds a zone of one client's alone. */

/* Entry points (callers in core/gate.c unless named).
 *   tzl_arm()                               gate.tempzone_local(1): UI thread, before the load
 *   tzl_create_hook(sector, zone, pose)     called by X4 at CreateTempZone's entry, any thread
 *   tzl_stamp_hook(zone, slot)              called by X4 at the zone reference stamp's entry, any thread
 *   tzl_intact()                            every gate boundary: both entries still ours
 *   tzl_restore()                           at the stop
 *   tzl_status(out, capacity)               gate.tempzone_local_status
 *   tzl_course_sector, tzl_course_seq       gate.tempzone_local_course: the UI replay core's menu answer
 * The gate.* methods are in determinism/navigation/lua/tempzone_local_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_tempzone_local   on; needs native_gate_runtime_ids_local
 * Status: local creates by caller (sector=, refused=, x4=), stamps skipped, zones found for a course,
 * simulation creates, the last course sector, the last local caller and tick. */

#include "determinism/navigation/tempzone_local/types.h"

/* ---- State ---- */

/* tzl_on interlocked; the rest set on the UI thread at arm and restore. */
static volatile LONG tzl_on;
static int tzl_installed;
static const char *tzl_why = "-";
static unsigned char *tzl_page;
static unsigned char tzl_create_patched[5], tzl_stamp_patched[5];
/* Interlocked counters, any thread. */
static volatile LONG64 tzl_local_creates[TZL_SITES], tzl_stamps_skipped, tzl_sim_creates, tzl_last_tick;
static volatile LONG tzl_last_site = -1;
/* Temporary zones found for a course and answered as none (found=zone_at:N,objective:N), and the thread whose
 * GetZoneAt the find did that for: its CreateTempZone call next is this client's own (0: none pending). */
static volatile LONG64 tzl_found[TZL_FINDERS];
static volatile LONG tzl_handoff;
/* The sector the last GetZoneAt of this client's own was handed, as a runtime ID, and how many such answers so far: the
 * probe reads them (gate.tempzone_local_course) to answer the menus' "is the course this object". */
static volatile LONG64 tzl_course_sector, tzl_course_seq;
static tzl_create_fn tzl_create_test; /* tests: X4's CreateTempZone */
static tzl_stamp_fn tzl_stamp_test; /* tests: X4's stamp */
static int (*tzl_local_test)(void); /* tests: whether the caller is this client's own */
static int tzl_objective_test; /* tests: whether the objective route's return is on the stack */
static unsigned tzl_finder_test; /* tests: FindZoneAt's caller */

/* ---- Whose call is it ---- */

/* Which caller a return address is (the running build's addresses of the 9.00 RVAs, x4/builds.h). */
static unsigned tzl_site(uintptr_t from, uintptr_t base) {
    const unsigned char *b = (const unsigned char *)base;
    return from == (uintptr_t)X4B(b, TZL_ZONE_AT_RET)    ? TZL_SITE_ZONE_AT
           : from == (uintptr_t)X4B(b, TZL_MAP_RET)      ? TZL_SITE_MAP
           : from == (uintptr_t)X4B(b, TZL_ROUTE_RET)    ? TZL_SITE_ROUTE
           : from == (uintptr_t)X4B(b, TZL_PLOT_RET)     ? TZL_SITE_PLOT
           : from == (uintptr_t)X4B(b, TZL_FINDMAKE_RET) ? TZL_SITE_FINDMAKE
                                                         : TZL_SITE_OTHER;
}
#ifndef RID_OWN_PLATFORM
/* FindZoneAt's caller: the frame right above the stamp's return in FindZoneAt (9.00 RVAs). */
static unsigned tzl_finder_of(const uint32_t *frames, unsigned count) {
    for (unsigned i = 0; i + 1 < count; i++) {
        if (frames[i] == TZL_FIND_STAMP_RET) {
            return frames[i + 1] == TZL_ZONE_AT_FIND_RET    ? TZL_FINDER_ZONE_AT
                   : frames[i + 1] == TZL_FINDMAKE_FIND_RET ? TZL_FINDER_FINDMAKE
                                                            : TZL_FINDER_OTHER;
        }
    }
    return TZL_FINDER_OTHER;
}
/* This client's own call, by the runtime IDs' ui rules (rid_route_of, without its counters);
 * *objective: the objective route's call of the find-or-create is on the stack; *finder (when asked):
 * FindZoneAt's caller under a stamp. */
static int tzl_local_native(int *objective, unsigned *finder) {
    if (!InterlockedCompareExchange(&rid_local_on, 0, 0) || !rid_sealed) {
        return 0;
    }
    uint32_t frames[RID_STACK];
    const unsigned count = rid_frames_of(NULL, frames);
    for (unsigned i = 0; objective && i < count; i++) {
        if (frames[i] == TZL_OBJECTIVE_RET) {
            *objective = 1;
        }
    }
    if (finder) {
        *finder = tzl_finder_of(frames, count);
    }
    const DWORD me = GetCurrentThreadId();
    if (me == ui_thread && InterlockedCompareExchange(&pres_open, 0, 0)) {
        return 1;
    }
    if (me == ui_thread && InterlockedCompareExchange(&uirep_dispatch_depth, 0, 0) > 0) {
        return 1;
    }
    if (rid_scope_thread && rid_scope_thread == me) {
        return 1;
    }
    if (rid_site_route(frames, count, InterlockedCompareExchange(&rid_probe_frame, 0, 0) != 0) ==
        RID_ROUTE_UI) {
        return 1;
    }
    if (InterlockedCompareExchange(&glocal_on, 0, 0)) {
        for (unsigned i = 0; i < count; i++) {
            if (frames[i] == GLOCAL_ROUTE_RET) {
                return 1;
            }
        }
    }
    return 0;
}
#else
static int tzl_local_native(int *objective, unsigned *finder) {
    (void)objective;
    (void)finder;
    return 0;
}
#endif
static int tzl_local(int *objective, unsigned *finder) {
    if (!tzl_local_test) {
        return tzl_local_native(objective, finder);
    }
    if (objective) {
        *objective = tzl_objective_test;
    }
    if (finder) {
        *finder = tzl_finder_test;
    }
    return tzl_local_test();
}

/* ---- CreateTempZone ---- */

static void tzl_note(unsigned site) {
    InterlockedIncrement64(&tzl_local_creates[site]);
    InterlockedExchange(&tzl_last_site, (LONG)site);
    InterlockedExchange64(&tzl_last_tick, (LONG64)stats.issued);
}
/* CreateTempZone through this module: a local caller gets no zone (GetZoneAt: the sector; map, route, and
 * build plot placement: 0/refused; callers not known here: X4's); the objective route's find-or-create gets
 * the sector in any context (it runs for this client's own course in the simulation's frame too, every few
 * seconds); the simulation X4's. GetZoneAt's call right after its find was answered as none here (the
 * hand-over, this thread) is this client's own without asking again. */
static int64_t *tzl_create_impl(tzl_create_fn original, uintptr_t from, void *sector, int64_t *zone,
                                const void *pose) {
    int objective = 0;
    const int on = InterlockedCompareExchange(&tzl_on, 0, 0) != 0;
    const unsigned site0 = on ? tzl_site(from, (uintptr_t)image) : TZL_SITE_OTHER;
    const LONG me = (LONG)GetCurrentThreadId();
    const int handed =
            on && site0 == TZL_SITE_ZONE_AT && InterlockedCompareExchange(&tzl_handoff, 0, me) == me;
    const int local = on && zone && (handed || tzl_local(&objective, NULL));
    if (on && zone && (local || (objective && site0 == TZL_SITE_FINDMAKE))) {
        unsigned site = site0;
        if (site == TZL_SITE_FINDMAKE && objective) {
            site = TZL_SITE_OBJECTIVE;
        }
        tzl_note(site);
        if (site == TZL_SITE_OTHER || site == TZL_SITE_FINDMAKE || !sector) {
            return original(sector, zone, pose); /* X4's, counted */
        }
        if (site == TZL_SITE_ZONE_AT || site == TZL_SITE_OBJECTIVE) {
            uint64_t id = 0;
            if (site == TZL_SITE_ZONE_AT && read_local((unsigned char *)sector + 8, &id, 8)) {
                InterlockedExchange64(&tzl_course_sector, (LONG64)id);
                InterlockedIncrement64(&tzl_course_seq);
            }
            *zone = (int64_t)(uintptr_t)sector;
        } else {
            *zone = 0;
        }
        return zone;
    }
    if (InterlockedCompareExchange(&tzl_on, 0, 0)) {
        InterlockedIncrement64(&tzl_sim_creates);
    }
    return original(sector, zone, pose);
}
static __attribute__((noinline)) int64_t *tzl_create_hook(void *sector, int64_t *zone, const void *pose) {
    return tzl_create_impl(tzl_create_test ? tzl_create_test
                                           : (tzl_create_fn)(void *)(tzl_page + TZL_CREATE_TRAMPOLINE),
                           (uintptr_t)__builtin_return_address(0), sector, zone, pose);
}

/* ---- The stamp ---- */

/* The stamp through this module: FindZoneAt's lookup for this client's display leaves the table alone. A temporary zone
 * it found for a course (this client's GetZoneAt, the objective route's find-or-create) is answered as none: `slot` is
 * FindZoneAt's (its rdi, handed over by the stub; read only when FindZoneAt is the caller and it still holds this zone). */
static uint64_t tzl_stamp_impl(tzl_stamp_fn original, uintptr_t from, void *zone, int64_t *slot) {
    int objective = 0;
    unsigned finder = TZL_FINDER_OTHER;
    if (InterlockedCompareExchange(&tzl_on, 0, 0) && from == (uintptr_t)X4P(TZL_FIND_STAMP_RET)) {
        const int local = tzl_local(&objective, &finder);
        if (local || objective) {
            InterlockedIncrement64(&tzl_stamps_skipped);
            if (slot && zone && *slot == (int64_t)(uintptr_t)zone &&
                ((local && finder == TZL_FINDER_ZONE_AT) || (objective && finder == TZL_FINDER_FINDMAKE))) {
                *slot = 0;
                InterlockedIncrement64(&tzl_found[finder]);
                if (finder == TZL_FINDER_ZONE_AT) {
                    InterlockedExchange(&tzl_handoff, (LONG)GetCurrentThreadId());
                }
            }
            return 0;
        }
    }
    return original(zone);
}
static __attribute__((noinline)) uint64_t tzl_stamp_hook(void *zone, int64_t *slot) {
    return tzl_stamp_impl(tzl_stamp_test ? tzl_stamp_test
                                         : (tzl_stamp_fn)(void *)(tzl_page + TZL_STAMP_TRAMPOLINE),
                          (uintptr_t)__builtin_return_address(0), zone, slot);
}

/* ---- Pins ---- */

#include "determinism/navigation/tempzone_local/find_bytes.h"
/* The image as this module believes it: the four functions, the four call sites, the two heads and FindZoneAt's slot. */
static int tzl_pins(const unsigned char *base) {
    int32_t a = 0, b = 0, c = 0, d = 0;
    memcpy(&a, X4B(base, TZL_ZONE_AT_RET - 4u), 4);
    memcpy(&b, X4B(base, TZL_FIND_STAMP_RET - 4u), 4);
    memcpy(&c, X4B(base, TZL_ZONE_AT_FIND_RET - 4u), 4);
    memcpy(&d, X4B(base, TZL_FINDMAKE_FIND_RET - 4u), 4);
    return hash_ok(X4B(base, TZL_CREATE), TZL_CREATE_PIN, TZL_CREATE_SHA) &&
           !memcmp(X4B(base, TZL_CREATE), tzl_create_head, sizeof(tzl_create_head)) &&
           hash_ok(X4B(base, TZL_ZONE_AT), TZL_ZONE_AT_SIZE, TZL_ZONE_AT_SHA) &&
           hash_ok(X4B(base, TZL_FIND), TZL_FIND_SIZE, TZL_FIND_SHA) &&
           hash_ok(X4B(base, TZL_STAMP), TZL_STAMP_SIZE, TZL_STAMP_SHA) &&
           !memcmp(X4B(base, TZL_STAMP), tzl_stamp_head, sizeof(tzl_stamp_head)) &&
           X4B(base, TZL_ZONE_AT_RET - 5u)[0] == 0xe8 && X4REL(TZL_ZONE_AT_RET, a) == TZL_CREATE &&
           X4B(base, TZL_FIND_STAMP_RET - 5u)[0] == 0xe8 && X4REL(TZL_FIND_STAMP_RET, b) == TZL_STAMP &&
           X4B(base, TZL_ZONE_AT_FIND_RET - 5u)[0] == 0xe8 && X4REL(TZL_ZONE_AT_FIND_RET, c) == TZL_FIND &&
           X4B(base, TZL_FINDMAKE_FIND_RET - 5u)[0] == 0xe8 && X4REL(TZL_FINDMAKE_FIND_RET, d) == TZL_FIND &&
           !memcmp(X4B(base, TZL_FIND_SLOT), tzl_find_slot, sizeof(tzl_find_slot)) &&
           !memcmp(X4B(base, TZL_FIND_STAMP_CALL), tzl_find_stamp_load, sizeof(tzl_find_stamp_load)) &&
           TZL_FIND_STAMP_CALL + 8u == TZL_FIND_STAMP_RET &&
           hash_ok(X4B(base, TZL_FINDMAKE), TZL_FINDMAKE_SIZE, TZL_FINDMAKE_SHA) &&
           hash_ok(X4B(base, TZL_OBJECTIVE_PIN), TZL_OBJECTIVE_PIN_SIZE, TZL_OBJECTIVE_PIN_SHA);
}

/* ---- The near page ---- */

/* One 16-byte CAS of n bytes at image+rva (pview_cas on this module's image: the arming comes before the pilot modules'). */
static int tzl_cas(unsigned rva, const unsigned char *expected, const unsigned char *value, unsigned n) {
    unsigned char *block = X4P((rva & ~15u));
    DWORD old, ignored;
    if (((rva + n - 1) & ~15u) != (rva & ~15u) || !VirtualProtect(block, 16, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    unsigned __int128 current, desired;
    memcpy(&current, (const void *)block, 16);
    desired = current;
    int ok = !memcmp((unsigned char *)&current + (rva & 15u), expected, n);
    if (ok) {
        memcpy((unsigned char *)&desired + (rva & 15u), value, n);
        ok = __sync_val_compare_and_swap((unsigned __int128 *)block, current, desired) == current;
    }
    VirtualProtect(block, 16, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), block, 16);
    return ok;
}
static unsigned char *tzl_alloc_page(void) {
    const uintptr_t at = (uintptr_t)(X4P(TZL_CREATE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), TZL_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            const intptr_t lo = (intptr_t)p - (intptr_t)(X4P(TZL_ZONE_AT)),
                           hi = (intptr_t)p - (intptr_t)(X4P(TZL_STAMP));
            if (lo > INT32_MIN + 0x1000000 && lo < INT32_MAX - 0x1000000 && hi > INT32_MIN + 0x1000000 &&
                hi < INT32_MAX - 0x1000000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}

/* ---- Arm, check, restore ---- */

/* gate.tempzone_local(1): with the runtime IDs' local lists (UI thread, before the load). 1: both entries are ours. */
static int tzl_arm(void) {
    DWORD old, ignored;
    int32_t rel;
    if (tzl_installed) {
        InterlockedExchange(&tzl_on, 1);
        return 1;
    }
    if (!image) {
        tzl_why = "no_image";
        return 0;
    }
    if (GetCurrentThreadId() != ui_thread) {
        tzl_why = "thread";
        return 0;
    }
    if (!InterlockedCompareExchange(&rid_local_on, 0, 0)) {
        tzl_why = "needs_runtime_ids_local";
        return 0;
    }
    if (!tzl_pins(image)) {
        tzl_why = "pins";
        return 0;
    }
    if (((TZL_CREATE + 4u) & ~15u) != (TZL_CREATE & ~15u) ||
        ((TZL_STAMP + 4u) & ~15u) != (TZL_STAMP & ~15u)) {
        tzl_why = "blocks";
        return 0;
    }
    if (!tzl_page && !(tzl_page = tzl_alloc_page())) {
        tzl_why = "page";
        return 0;
    }
    if (!VirtualProtect(tzl_page, TZL_PAGE, PAGE_READWRITE, &old)) {
        tzl_why = "protect";
        return 0;
    }
    memset(tzl_page, 0xcc, 0x80);
    pview_abs_jump(tzl_page + TZL_CREATE_STUB, (void *)tzl_create_hook);
    memcpy(tzl_page + TZL_CREATE_TRAMPOLINE, tzl_create_head, sizeof(tzl_create_head));
    pview_abs_jump(tzl_page + TZL_CREATE_TRAMPOLINE + sizeof(tzl_create_head),
                   X4P(TZL_CREATE) + sizeof(tzl_create_head));
    memcpy(tzl_page + TZL_STAMP_STUB, tzl_stamp_stub_head, sizeof(tzl_stamp_stub_head));
    pview_abs_jump(tzl_page + TZL_STAMP_STUB + sizeof(tzl_stamp_stub_head), (void *)tzl_stamp_hook);
    memcpy(tzl_page + TZL_STAMP_TRAMPOLINE, tzl_stamp_head, sizeof(tzl_stamp_head));
    pview_abs_jump(tzl_page + TZL_STAMP_TRAMPOLINE + sizeof(tzl_stamp_head),
                   X4P(TZL_STAMP) + sizeof(tzl_stamp_head));
    if (!VirtualProtect(tzl_page, TZL_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        tzl_why = "protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), tzl_page, TZL_PAGE);
    rel = (int32_t)((intptr_t)(tzl_page + TZL_CREATE_STUB) - (intptr_t)(X4P(TZL_CREATE) + 5));
    tzl_create_patched[0] = 0xe9;
    memcpy(tzl_create_patched + 1, &rel, 4);
    rel = (int32_t)((intptr_t)(tzl_page + TZL_STAMP_STUB) - (intptr_t)(X4P(TZL_STAMP) + 5));
    tzl_stamp_patched[0] = 0xe9;
    memcpy(tzl_stamp_patched + 1, &rel, 4);
    if (!tzl_cas(TZL_STAMP, tzl_stamp_head, tzl_stamp_patched, 5)) {
        tzl_why = "stamp_entry";
        return 0;
    }
    if (!tzl_cas(TZL_CREATE, tzl_create_head, tzl_create_patched, 5)) {
        (void)tzl_cas(TZL_STAMP, tzl_stamp_patched, tzl_stamp_head, 5);
        tzl_why = "create_entry";
        return 0;
    }
    tzl_installed = 1;
    tzl_why = "-";
    InterlockedExchange(&tzl_on, 1);
    return 1;
}
/* Every gate boundary: both entries still ours (another writer would bring X4's zones back to one client). */
static int tzl_intact(void) {
    if (!tzl_installed) {
        return 1;
    }
    return !memcmp(X4P(TZL_CREATE), tzl_create_patched, 5) && !memcmp(X4P(TZL_STAMP), tzl_stamp_patched, 5);
}
static void tzl_restore(void) {
    InterlockedExchange(&tzl_on, 0);
    if (!tzl_installed) {
        return;
    }
    const int a = tzl_cas(TZL_CREATE, tzl_create_patched, tzl_create_head, 5),
              b = tzl_cas(TZL_STAMP, tzl_stamp_patched, tzl_stamp_head, 5);
    if (a && b) {
        tzl_installed = 0;
    }
}

/* ---- Status ---- */

static int tzl_status(char *out, size_t capacity) {
    const LONG site = InterlockedCompareExchange(&tzl_last_site, 0, 0);
    static const char *const names[TZL_SITES] = {"zone_at", "map",       "route",   "plot",
                                                 "other",   "objective", "findmake"};
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", tzl_installed);
    status_int(&row, "intact", tzl_intact());
    status_int(&row, "on", InterlockedCompareExchange(&tzl_on, 0, 0));
    status_text(&row, "why", tzl_why);
    status_key(&row, "sector");
    status_append_text(&row, "zone_at:");
    status_append_i64(&row, tzl_local_creates[TZL_SITE_ZONE_AT]);
    status_append_text(&row, ",objective:");
    status_append_i64(&row, tzl_local_creates[TZL_SITE_OBJECTIVE]);
    status_key(&row, "refused");
    status_append_text(&row, "map:");
    status_append_i64(&row, tzl_local_creates[TZL_SITE_MAP]);
    status_append_text(&row, ",route:");
    status_append_i64(&row, tzl_local_creates[TZL_SITE_ROUTE]);
    status_append_text(&row, ",plot:");
    status_append_i64(&row, tzl_local_creates[TZL_SITE_PLOT]);
    status_key(&row, "x4");
    status_append_text(&row, "findmake:");
    status_append_i64(&row, tzl_local_creates[TZL_SITE_FINDMAKE]);
    status_append_text(&row, ",other:");
    status_append_i64(&row, tzl_local_creates[TZL_SITE_OTHER]);
    status_i64(&row, "stamps", tzl_stamps_skipped);
    status_key(&row, "found");
    status_append_text(&row, "zone_at:");
    status_append_i64(&row, tzl_found[TZL_FINDER_ZONE_AT]);
    status_append_text(&row, ",objective:");
    status_append_i64(&row, tzl_found[TZL_FINDER_FINDMAKE]);
    status_i64(&row, "sim", tzl_sim_creates);
    status_key(&row, "course");
    status_append_hex_u64(&row, tzl_course_sector);
    status_append_text(&row, "/");
    status_append_i64(&row, tzl_course_seq);
    status_key(&row, "last");
    status_append_text(&row, site >= 0 && site < TZL_SITES ? names[site] : "-");
    status_append_text(&row, "@");
    status_append_i64(&row, tzl_last_tick);
    return status_end(&row);
}
#else
#include "determinism/navigation/tempzone_local/rust.h"
#endif

/* Zone pending: X4's per-frame physics-body work runs in every frame on every PC.
 * X4 skips each half of that work when another thread holds its lock, so two PCs built the same bodies a
 * tick apart. In the frame's own call on the simulation thread, a busy lock is waited for (ZPEND_WAIT_MS at
 * most, then skipped as X4 would and counted as lost). Every other caller keeps X4's try-once behaviour.
 * On in every session: native_gate_zone_pending (Windows gate); needs native_gate_pilot_stock_slots.
 * History: docs/native/history/zone_pending.md */

#ifndef X4MP_RUST_ZONE_PENDING /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Both lock calls of the pass become `call stub` on the slots' near page. The stub hands the wrapper the
 * pass's return address, so the wrapper knows whether this is the frame's own call. It fails closed: the pass
 * is pinned and both sites and the frame's call must be what this build expects, else X4's calls stay. */

/* Entry points.
 *   zpend_arm()                  Lua gate.zone_pending(1), UI thread, once
 *                                the pilot modules know the image and the slots' near page exists
 *   zpend_enter(lock, caller)    called by X4 through the stub at both lock sites, any thread
 *   zpend_restore()              players/input/pilot_native.h when the pilot modules restore
 *   zpend_status(out, capacity)  Lua gate.zone_pending_status: the zone_pending_status row
 * The Lua methods are in determinism/physics/lua/zone_pending_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_zone_pending   default on (Windows gate); needs native_gate_pilot_stock_slots
 * Status: installed=<sites>/2 why= calls= waited= lost= (watched) nested= other=. */

/* ---- The pass and its sites ---- */

#include "determinism/physics/zone_pending/types.h"
static const unsigned zpend_sites[ZPEND_SITES] = {0x83e97bu, 0x83ec3au};
static int zpend_installed[ZPEND_SITES];
static unsigned char zpend_original[ZPEND_SITES][6], zpend_patched[ZPEND_SITES][5];
#include "determinism/physics/zone_pending/c_shared.h"
#ifdef X4_RUST_BRIDGE
int x4zpnd_zpend_event_guard_install(void);
void x4zpnd_zpend_event_guard_restore(void);
int x4zpnd_zpend_event_guard_in_body_pass(void);
uint32_t x4zpnd_zpend_event_guard_mask(void);
uint64_t x4zpnd_zpend_event_guard_flushes(void);
uint64_t x4zpnd_zpend_event_guard_offthread(void);
static int zpend_event_guard_install(void) {
    return x4zpnd_zpend_event_guard_install();
}
static void zpend_event_guard_restore(void) {
    x4zpnd_zpend_event_guard_restore();
}
static int zpend_event_guard_in_body_pass(void) {
    return x4zpnd_zpend_event_guard_in_body_pass();
}
static uint32_t zpend_event_guard_mask(void) {
    return x4zpnd_zpend_event_guard_mask();
}
static uint64_t zpend_event_guard_flushes(void) {
    return x4zpnd_zpend_event_guard_flushes();
}
static uint64_t zpend_event_guard_offthread(void) {
    return x4zpnd_zpend_event_guard_offthread();
}
#else
static int zpend_event_guard_install(void) {
    return 0;
}
static void zpend_event_guard_restore(void) {}
static int zpend_event_guard_in_body_pass(void) {
    return 0;
}
static uint32_t zpend_event_guard_mask(void) {
    return 0;
}
static uint64_t zpend_event_guard_flushes(void) {
    return 0;
}
static uint64_t zpend_event_guard_offthread(void) {
    return 0;
}
#endif
/* ---- The lock call ---- */

/* The lock as X4 asks for it, except in the frame's own call on the simulation thread of a running session:
 * there a busy lock is waited for, ZPEND_WAIT_MS at most. caller: the return address of the pass's call. */
static BOOL zpend_enter(CRITICAL_SECTION *lock, const unsigned char *caller) {
    InterlockedIncrement64(&zpend_calls);
    if (GetCurrentThreadId() != ui_thread || !stats.active) {
        InterlockedIncrement64(&zpend_other);
        return TryEnterCriticalSection(lock);
    }
    if (TryEnterCriticalSection(lock)) {
        return TRUE;
    }
    if (caller != X4P(ZPEND_FRAME_RETURN) && !zpend_event_guard_in_body_pass()) {
        InterlockedIncrement64(&zpend_nested);
        return FALSE;
    }
    InterlockedIncrement64(&zpend_waited);
    for (const ULONGLONG start = GetTickCount64(); GetTickCount64() - start < ZPEND_WAIT_MS;) {
        Sleep(1);
        if (TryEnterCriticalSection(lock)) {
            return TRUE;
        }
    }
    InterlockedIncrement64(&zpend_lost);
    return FALSE;
}

/* ---- Arm and restore ---- */

static int zpend_installed_count(void) {
    int n = 0;
    for (unsigned i = 0; i < ZPEND_SITES; i++) {
        n += zpend_installed[i] != 0;
    }
    return n;
}
/* gate.zone_pending(1), once the pilot modules know the game's image. 1: both sites are in (or were).
 * Only five of a site's six bytes are swapped: the first site crosses a 16-byte block, and one
 * compare-and-swap covers one block. */
static int zpend_arm(void) {
    if (zpend_installed_count() == (int)ZPEND_SITES) {
        (void)zpend_event_guard_install();
        return 1;
    }
    if (!pnat_base) {
        zpend_why = "no_image";
        return 0;
    }
    if (!pslot_page && !(pslot_page = pslot_alloc_page())) {
        zpend_why = "page";
        return 0;
    }
    if (!hash_ok(X4P(ZPEND_FN), ZPEND_FN_SIZE, ZPEND_FN_SHA)) {
        zpend_why = "pin";
        return 0;
    }
    int32_t frame_rel = 0;
    memcpy(&frame_rel, X4P(ZPEND_FRAME_CALL) + 1, 4);
    if (X4P(ZPEND_FRAME_CALL)[0] != 0xe8 || X4REL(ZPEND_FRAME_CALL + 5u, frame_rel) != ZPEND_FN) {
        zpend_why = "frame_call";
        return 0;
    }
    DWORD old, ignored;
    unsigned char *stub = pslot_page + ZPEND_STUB;
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        zpend_why = "page_protect";
        return 0;
    }
    /* The stub: who called the pass to the wrapper, its own return past the site's sixth byte, jump on. */
    static const unsigned char code[24] = {0x48, 0x8b, 0x54, 0x24, 0x60, 0x48, 0x83, 0x04,
                                           0x24, 0x01, 0xff, 0x25, 0x08, 0x00, 0x00, 0x00,
                                           0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc};
    void *wrapper = (void *)zpend_enter;
    unsigned char want[32], empty[32] = {0};
    memcpy(want, code, sizeof(code));
    memcpy(want + 0x18, &wrapper, 8);
    /* The stub's bytes must be untouched or already ours: never overwrite another module's stub. */
    if (memcmp(stub, empty, sizeof(empty)) && memcmp(stub, want, sizeof(want))) {
        VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored);
        zpend_why = "stub_taken";
        return 0;
    }
    memcpy(stub, want, sizeof(want));
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        zpend_why = "page_protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), pslot_page, PVIEW_PAGE);
    zpend_why = "-";
    for (unsigned i = 0; i < ZPEND_SITES; i++) {
        if (zpend_installed[i]) {
            continue;
        }
        const unsigned site = zpend_sites[i];
        int32_t disp = X4D(ZPEND_IMPORT, site + 6u); /* the running build's displacement to the import slot */
        zpend_original[i][0] = 0xff;
        zpend_original[i][1] = 0x15;
        memcpy(zpend_original[i] + 2, &disp, 4);
        int32_t rel = (int32_t)((intptr_t)stub - (intptr_t)(X4B(pnat_base, site) + 5));
        zpend_patched[i][0] = 0xe8;
        memcpy(zpend_patched[i] + 1, &rel, 4);
        if (memcmp(X4B(pnat_base, site), zpend_original[i], 6)) {
            zpend_why = "site";
            continue;
        }
        if (pview_cas(site, zpend_original[i], zpend_patched[i], 5)) {
            zpend_installed[i] = 1;
        } else {
            zpend_why = "site_swap";
        }
    }
    if (zpend_installed_count() == (int)ZPEND_SITES) {
        (void)zpend_event_guard_install();
        return 1;
    }
    return 0;
}
static void zpend_restore(void) {
    zpend_event_guard_restore();
    for (unsigned i = 0; i < ZPEND_SITES; i++) {
        if (zpend_installed[i] && pview_cas(zpend_sites[i], zpend_patched[i], zpend_original[i], 5)) {
            zpend_installed[i] = 0;
        }
    }
}

/* ---- Status ---- */

static int zpend_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_key(&row, "installed");
    status_append_int(&row, zpend_installed_count());
    status_append_text(&row, "/");
    status_append_uint(&row, ZPEND_SITES);
    status_text(&row, "why", zpend_why);
    status_i64(&row, "calls", zpend_calls);
    status_i64(&row, "waited", zpend_waited);
    status_i64(&row, "lost", zpend_lost);
    status_i64(&row, "nested", zpend_nested);
    status_i64(&row, "other", zpend_other);
    status_key(&row, "evq");
    status_append_uint(&row, zpend_event_guard_mask());
    status_append_text(&row, ":");
    status_append_u64(&row, zpend_event_guard_flushes());
    status_append_text(&row, ":");
    status_append_u64(&row, zpend_event_guard_offthread());
    return status_length(&row);
}
#else
#include "determinism/physics/zone_pending/rust.h"
#endif

/* Pilot death, part: a slot's player's scan and unlock routine, inside its scope, and its posts. */

/* ---- Scan and unlock ---- */

/* U::Player's update runs the scan and unlock routine (0x71cf10) for every player object outside every scope,
 * so a slot's missions never heard their player's unlocks. The routine's entry jumps here: for a seated
 * slot's player it runs inside that slot's scope; a scope that cannot open: X4's routine, counted.
 * Status: scan=installed/scoped/plain. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_SCAN 0x71cf10u
#define PVEHK_SCAN_SIZE 0x70u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_SCAN_SHA "da24aed61fc050968cfa30091a8b21a5ed05adc14eda67d29d518b11757781b7"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_SCAN_STUB 0x2c0u /* on the slots' near page, after the notices' (0x200..0x2a0) */
#define PVEHK_SCAN_TRAMPOLINE 0x2e0u /* the routine's first two instructions, then on at +6 */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: state.rs */
static const unsigned char pvehk_scan_head[6] = {0x48, 0x8b, 0xc4,
                                                 0x88, 0x50, 0x10}; /* mov rax,rsp; mov [rax+0x10],dl */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static int pvehk_scan_installed;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static unsigned char pvehk_scan_patched[5];
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static volatile LONG64 pvehk_scans_scoped, pvehk_scans_plain;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: callbacks.rs (the shell defines it) */
static void (*pvehk_scan_test)(void *player, unsigned char flag);
#endif
#include "x4/pilot_death/scanner.h"
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (scan.rs) */
/* The slot (2..N) whose seated player this is, when no scope is open; 0 otherwise. */
static unsigned pvehk_scan_slot(const unsigned char *player) {
    const unsigned k = pstk_scope_slot ? 0 : pvehk_scan_who(player);
    return k >= 2 ? k : 0;
}
static void pvehk_scan(unsigned char *player, unsigned char flag) {
    void (*const native)(void *, unsigned char) =
            pvehk_scan_test ? pvehk_scan_test
                            : (void (*)(void *, unsigned char))(void *)(pslot_page + PVEHK_SCAN_TRAMPOLINE);
    const unsigned k = pvehk_scan_slot(player), scoped = k && pslot_enter(k);
    if (k) {
        InterlockedIncrement64(scoped ? &pvehk_scans_scoped : &pvehk_scans_plain);
    }
    pvehk_scanner = pvehk_scan_who(player);
    native(player, flag);
    pvehk_scanner = 0;
    if (scoped) {
        (void)pslot_leave(k);
    }
}
#endif

/* ---- Its posts, for the scripts nobody owns ---- */

/* Five of the routine's six posts on its player go to the scripts nobody owns first, then X4's post runs
 * unchanged (the sixth crosses a 16-byte block). Pinned with the routine's body.
 * Status: scanposts=installed/5/forwarded. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_SCAN_BODY 0x71cf80u
#define PVEHK_SCAN_BODY_SIZE 0x20b5u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_SCAN_BODY_SHA "d562229b9cc2af6e4a8cae53299d4ef74c0dabd865c24e878a78657c13d77b53"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_SCAN_POST_STUB 0x460u /* on the slots' near page, after the speech queue's (0x420, 0x440) */
#endif
/* A slot's player's scan judges a leak's place on the screen in that player's own view (Rust only:
 * scan_view.rs; native_gate_pilot_scan_own_view): the body's call of the projection through this PC's
 * camera goes to the stub. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_SCAN_VIEW_SITE 0x71d6aeu
#define PVEHK_SCAN_VIEW_PROJECT 0x97ba70u
#define PVEHK_SCAN_VIEW_STUB 0x480u /* on the slots' near page, after the scan posts' (0x460) */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: state.rs */
static const unsigned pvehk_scan_post_sites[PVEHK_SCAN_POSTS] = {0x71d9d2u, 0x71d9e8u, 0x71db78u, 0x71ed2au,
                                                                 0x71efd7u};
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static unsigned char pvehk_scan_post_patched[PVEHK_SCAN_POSTS][5];
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static int pvehk_scan_posts_installed;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static volatile LONG64 pvehk_scan_posts_forwarded;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (scan.rs) */
static uintptr_t pvehk_scan_post(unsigned char *source, unsigned char *event, double time,
                                 unsigned char immediate) {
    const unsigned k = pstk_scope_slot;
    if (k >= 2 && k <= PILOT_SLOTS && source && source == pslots[k].player && event) {
        InterlockedIncrement64(&pvehk_scan_posts_forwarded);
        pvehk_forward(k, event, time);
    }
    return ((uintptr_t (*)(void *, void *, double, unsigned char))(
            void *)(X4B(pnat_base, PVEHK_EVENT_POST_NOW)))(source, event, time, immediate);
}
static void pvehk_scan_posts_install(void) {
    if (pvehk_scan_posts_installed || !pvehk_scan_installed ||
        !hash_ok(X4B(pnat_base, PVEHK_SCAN_BODY), PVEHK_SCAN_BODY_SIZE, PVEHK_SCAN_BODY_SHA)) {
        return;
    }
    for (unsigned i = 0; i < PVEHK_SCAN_POSTS; i++) {
        if (pres_site_install(pvehk_scan_post_sites[i], PVEHK_EVENT_POST_NOW, PVEHK_SCAN_POST_STUB,
                              (void *)pvehk_scan_post, pvehk_scan_post_patched[i])) {
            pvehk_scan_posts_installed++;
            continue;
        }
        while (i--) {
            if (pres_site_uninstall(pvehk_scan_post_sites[i], PVEHK_EVENT_POST_NOW,
                                    pvehk_scan_post_patched[i])) {
                pvehk_scan_posts_installed--;
            }
        }
        return; /* all five or none */
    }
}
static void pvehk_scan_posts_restore(void) {
    for (unsigned i = 0; i < PVEHK_SCAN_POSTS && pvehk_scan_posts_installed; i++) {
        if (pres_site_uninstall(pvehk_scan_post_sites[i], PVEHK_EVENT_POST_NOW, pvehk_scan_post_patched[i])) {
            pvehk_scan_posts_installed--;
        }
    }
}
static void pvehk_scan_install(void) {
    DWORD old, ignored;
    int32_t rel = 0;
    if (pvehk_scan_installed || !pslot_page || !pvehk_events_more ||
        !hash_ok(X4B(pnat_base, PVEHK_SCAN), PVEHK_SCAN_SIZE, PVEHK_SCAN_SHA) ||
        memcmp(X4B(pnat_base, PVEHK_SCAN), pvehk_scan_head, sizeof(pvehk_scan_head))) {
        return;
    }
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return;
    }
    pview_abs_jump(pslot_page + PVEHK_SCAN_STUB, (void *)pvehk_scan);
    memcpy(pslot_page + PVEHK_SCAN_TRAMPOLINE, pvehk_scan_head, sizeof(pvehk_scan_head));
    pview_abs_jump(pslot_page + PVEHK_SCAN_TRAMPOLINE + sizeof(pvehk_scan_head),
                   X4B(pnat_base, PVEHK_SCAN) + sizeof(pvehk_scan_head));
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return;
    }
    FlushInstructionCache(GetCurrentProcess(), pslot_page, PVIEW_PAGE);
    rel = (int32_t)((intptr_t)(pslot_page + PVEHK_SCAN_STUB) - (intptr_t)(X4B(pnat_base, PVEHK_SCAN) + 5));
    pvehk_scan_patched[0] = 0xe9;
    memcpy(pvehk_scan_patched + 1, &rel, 4);
    if (pview_cas(PVEHK_SCAN, pvehk_scan_head, pvehk_scan_patched, 5)) {
        pvehk_scan_installed = 1;
    }
}
static void pvehk_scan_restore(void) {
    if (pvehk_scan_installed && pview_cas(PVEHK_SCAN, pvehk_scan_patched, pvehk_scan_head, 5)) {
        pvehk_scan_installed = 0;
    }
}
#endif

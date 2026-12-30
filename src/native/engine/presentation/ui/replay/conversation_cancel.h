/* Conversation cancel: a menu one player opens never ends another player's conversation.
 * X4 cancels the world's one conversation whenever its UI opens a menu, but a menu is one client's own.
 * A local cancel from another player keeps the conversation. The owner sends back, close and skip
 * for replay in the same step on every client. Outside local input and menus, X4 handles its own calls.
 * When the talk itself opens a page, the menu that stood there closes for it; that ends no talk.
 * No switch of its own: armed with conversation_owner (native_gate_conversation_slots, on in every session).
 * Limits: when X4's code differs from the pinned build it stays off; the CONVERSATION_OWNER row says so.
 * History: docs/native/history/conversation_cancel.md */

#ifndef X4MP_RUST_CONVERSATION_CANCEL /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in presentation/ui/replay/conversation_owner.h).
 *   cvc_install()            cvo_arm: at arming, before the first tick; when it fails, cvc_why says why
 *   cvc_intact()             cvo_check, every tick: else conversation_owner stops with slot_changed
 *   cvc_restore()            cvo_restore, at the stop
 *   cvc_cancel(manager, f)   called by X4 in place of CancelConversation, through the page's stub
 *   cvo_status reads cvc_installed, the three counters and cvc_why: cancel= in the CONVERSATION_OWNER row. */

#include "presentation/ui/replay/conversation_cancel/types.h"
#include "presentation/ui/replay/conversation_cancel/c_shared.h" /* cvc_sites, cvc_head: both builds */

/* ---- State ---- */

/* The hook: its page, the entry's new bytes, why it is off. Written at arming and at the stop. */
static unsigned char *cvc_page;
static unsigned char cvc_patched[5];
static int cvc_installed;
static const char *cvc_why = "off";
static cvc_fn cvc_original_test;   /* tests: in place of the trampoline */
/* The last step in which a menu change is the talk's own page coming up (0: none was asked for), and so many ends of the
 * talk were not sent for that. UI thread; the count is interlocked. */
static uint64_t cvc_page_until;
static volatile LONG64 cvc_page_kept;
/* Interlocked capture counters and the handler verified at install. */
static struct {
    volatile LONG64 kept, refused, passed, sent;
    volatile LONG64 sites[CVC_SITES], phases[CVC_PHASES];
    volatile LONG64 dialog[CVC_DIALOG_KEYS * CVC_OUTCOMES];
    volatile LONG64 applied, skipped;
    cvc_dialog_fn handler;
    int (*current)(void);
} cvc_input;
#define cvc_kept cvc_input.kept
#define cvc_refused cvc_input.refused
#define cvc_passed cvc_input.passed
#define cvc_sent cvc_input.sent
#define cvc_site_hits cvc_input.sites
#define cvc_phase_hits cvc_input.phases
#define cvc_dialog cvc_input.dialog
#define cvc_skip_applied cvc_input.applied
#define cvc_skip_refused cvc_input.skipped
#define cvc_dialog_ptr cvc_input.handler
#define cvc_conv_current_test cvc_input.current

static int view_cas_bytes(unsigned rva, const unsigned char *expected, const unsigned char *value,
                          unsigned n);   /* determinism/attention/view_points/view_points.h */

/* ---- The rule ---- */

static int cvc_site_of(uintptr_t rva) {
    for (unsigned i = 0; i < CVC_SITES; i++) {
        if (cvc_sites[i] == rva) {
            return (int)i;
        }
    }
    return -1;
}

/* Local input dispatch also covers scripted keys in the probe. Its other calls remain native. */
static int cvc_phase(void) {
    if (!uirep_capture_now()) {
        return -1;
    }
    if (uirep_dispatch_depth > 0) {
        return 0;
    }
    if (InterlockedCompareExchange(&rid_probe_frame, 0, 0)) {
        return -1;
    }
    return uirep_ui_depth > 0 ? 1 : pres_open ? 2 : 3;
}

static int cvc_owner_rule(void) {
    const unsigned owner = cvo_owner_now() ? cvo_owner_now() : 1u, own = stats.slot ? stats.slot : 1u;
    return owner != own;
}

/* The talk of this client's player asks for its page (conversation_owner's menu slot). X4 only notes that; its Lua shows the
 * page behind the step, and shuts the menu that stood there. */
static void cvc_page_asked(void) {
    cvc_page_until = stats.issued + CVC_PAGE_STEPS;
}
/* An end of the talk that comes from that menu's closing: it opens X4's small menu, by Lua's OpenMenu. */
static int cvc_page_comes(uintptr_t ret_rva) {
    return cvc_page_until && stats.issued <= cvc_page_until && cvc_site_of(ret_rva) == 0;
}

static int cvc_rule(uintptr_t ret_rva) {
    if (!stats.active || GetCurrentThreadId() != ui_thread) {
        return -1;
    }
    return cvc_site_of(ret_rva) < 0 && cvc_phase() < 0 ? -1 : cvc_owner_rule();
}

static unsigned char cvc_dispatch(uintptr_t ret_rva, void *manager, unsigned char force) {
    const int rule = cvc_rule(ret_rva);
    if (rule >= 0) {
        const int site = cvc_site_of(ret_rva), phase = site < 0 ? cvc_phase() : -1;
        if (site >= 0) {
            InterlockedIncrement64(&cvc_site_hits[site]);
        } else if (phase >= 0) {
            InterlockedIncrement64(&cvc_phase_hits[phase]);
        }
    }
    if (rule == 1) {
        InterlockedIncrement64(&cvc_kept);
        return 1;
    }
    if (rule == 0 && cvc_page_comes(ret_rva)) {
        InterlockedIncrement64(&cvc_page_kept);
        return 1;
    }
    if (rule == 0) {
        if (uimis_send_dialog(UIMIS_C_CANCEL)) {
            InterlockedIncrement64(&cvc_sent);
            return 1;
        }
        InterlockedIncrement64(&cvc_refused);
        return 0;
    }
    InterlockedIncrement64(&cvc_passed);
    const cvc_fn native = cvc_original_test ? cvc_original_test : (cvc_fn)(void *)(cvc_page + CVC_TRAMPOLINE);
    return native(manager, force);
}
#include "presentation/ui/replay/conversation_cancel/c_kept.h" /* cvc_cancel: both builds */
#include "presentation/ui/replay/conversation_cancel/dialog.h"

/* ---- Install, check, restore ---- */

/* The entry's bytes and every site a call of the entry. */
static int cvc_pins(void) {
    if (!image || !hash_ok(X4P(CVC_ENTRY), CONV_CANCEL_SIZE, CONV_CANCEL_SHA) ||
        memcmp(X4P(CVC_ENTRY), cvc_head, CVC_HEAD)) {
        return 0;
    }
    for (unsigned i = 0; i < CVC_SITES; i++) {
        int32_t rel = 0;
        if (X4P(cvc_sites[i] - 5u)[0] != 0xe8) {
            return 0;
        }
        memcpy(&rel, X4P(cvc_sites[i] - 4u), 4);
        if (X4REL(cvc_sites[i], rel) != CVC_ENTRY) {
            return 0;
        }
    }
    return 1;
}
/* A page within a 32-bit jump of the entry, for the stub and the trampoline. */
static unsigned char *cvc_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(CVC_ENTRY)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            intptr_t d = (intptr_t)p - (intptr_t)(X4P(CVC_ENTRY));
            if (d > INT32_MIN / 2 && d < INT32_MAX / 2) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* mov rax, target; jmp rax */
static void cvc_abs_jump(unsigned char *p, const void *target) {
    p[0] = 0x48;
    p[1] = 0xb8;
    memcpy(p + 2, &target, 8);
    p[10] = 0xff;
    p[11] = 0xe0;
}
/* With the conversation owners' arming, before the first tick. 1: hooked. */
static int cvc_install(void) {
    if (cvc_installed) {
        return 1;
    }
    if (!cvc_pins()) {
        cvc_why = "pins";
        return 0;
    }
    if (!cvc_page && !(cvc_page = cvc_alloc_page())) {
        cvc_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(cvc_page, 0x1000, PAGE_READWRITE, &old)) {
        cvc_why = "page";
        return 0;
    }
    memset(cvc_page, 0xcc, 0x1000);
    cvc_abs_jump(cvc_page + CVC_STUB, (const void *)cvc_cancel);
    memcpy(cvc_page + CVC_TRAMPOLINE, cvc_head, CVC_HEAD);
    cvc_abs_jump(cvc_page + CVC_TRAMPOLINE + CVC_HEAD, X4P(CVC_ENTRY) + CVC_HEAD);
    if (!VirtualProtect(cvc_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        cvc_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), cvc_page, 0x1000);
    const int32_t rel = (int32_t)((intptr_t)(cvc_page + CVC_STUB) - (intptr_t)(X4P(CVC_ENTRY) + 5));
    cvc_patched[0] = 0xe9;
    memcpy(cvc_patched + 1, &rel, 4);
    cvc_kept = cvc_refused = cvc_passed = cvc_sent = 0;
    cvc_counts_reset();
    if (!view_cas_bytes(CVC_ENTRY, cvc_head, cvc_patched, 5)) {
        cvc_why = "entry";
        return 0;
    }
    unsigned char *dialog = X4B(image, CVC_DIALOG);
    cvc_dialog_ptr = hash_ok(dialog, CVC_DIALOG_SIZE, CVC_DIALOG_SHA) ? (cvc_dialog_fn)(void *)dialog : NULL;
    cvc_installed = 1;
    cvc_why = "-";
    return 1;
}
/* X4's bytes back at the stop; cvc_why says restore when the entry is no longer ours. */
static void cvc_restore(void) {
    cvc_dialog_ptr = NULL;
    if (cvc_installed && view_cas_bytes(CVC_ENTRY, cvc_patched, cvc_head, 5)) {
        cvc_installed = 0;
        cvc_why = "off";
    } else if (cvc_installed) {
        cvc_why = "restore";
    }
}
/* 1 while the entry is ours (or the guard is off). */
static int cvc_intact(void) {
    return !cvc_installed || !memcmp(X4P(CVC_ENTRY), cvc_patched, 5);
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/replay/conversation_cancel/rust_check.h"
#endif
#else
#include "presentation/ui/replay/conversation_cancel/rust.h"
#endif

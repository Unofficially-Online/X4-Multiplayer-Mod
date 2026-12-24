/* FPC base: a seated player's eye base is its seat on every PC, not the local camera.
 * X4 copies each PC's own camera into a player's first-person base, so the distances and ranges the
 * simulation reads from a player's entity differed per PC. Here a seated player's base is its seat's
 * UI anchor, for player 1 and every slot k; the UI's camera then leaves out the head and shake links.
 * Turn on: native_gate_fpc_base = true (on by default) | 'observe'.
 * History: docs/native/history/fpc_base.md */

#ifndef X4MP_RUST_FPC_BASE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * A jump at the entry of X4's base copy (FPCB_FN) leads to fpcb_copy. For player 1's controller at its seat,
 * and for slot k's at its seat, the base becomes X4's own seat anchor for that seat (FPCB_SEAT), with the
 * simulation's random word held. Anything else runs X4's copy through a trampoline on a private near page.
 * With the base at the seat, the UI's camera would take the head's and shakes' poses off a still eye and so
 * move the UI: slot 49 of those two link classes leaves their pose out for the UI's camera only. */

/* Entry points (Lua methods in players/camera/lua/fpc_base_lua.h; other callers named).
 *   fpcb_arm(mode)                     gate.fpc_base(1|2): the probe, before the first tick
 *   fpcb_copy(fpc)                     called by X4 through the entry's jump: a first update, a seated
 *                                      update, a view switch; simulation thread and presentation scopes
 *   fpcb_head_pose, fpcb_shake_pose    called by X4: slot 49 of the head and shake links (the UI's camera)
 *   fpcb_intact()                      core/gate.c, every gate tick
 *   fpcb_restore()                     core/gate.c, at the stop
 *   fpcb_pin_hash(base, rva, ...)      other modules' pins: X4's own bytes where this module patched
 *   fpcb_status(out, size)             gate.fpc_base_status(): the probe's FPC_BASE row
 *   fpcb_at_seat                        shared between the canonical update and UI link poses */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_fpc_base    true (default) | 'observe': counts the same calls and lets them through
 *   Stop reason: FPCB_STOP_REASON, the entry's jump was lost (checked every gate tick).
 *   Status: fpcb_status, the FPC_BASE row; tools parse its keys. */

#include "players/camera/fpc_base/types.h"

/* The hook: written at arming and restore, frame thread. */
static unsigned char fpcb_patched[5];
static unsigned char *fpcb_page;
static int fpcb_installed, fpcb_mode;
static const char *fpcb_why = "-";
/* Counters of the status: the simulation thread and presentation scopes, interlocked. */
static volatile LONG64 fpcb_calls, fpcb_p1, fpcb_seated, fpcb_original, fpcb_slots, fpcb_slot_seated,
        fpcb_slot_target, fpcb_kept;
static fpcb_seat_fn fpcb_seat;
static fpcb_fn fpcb_original_test; /* tests: X4's function */
#include "players/camera/fpc_base/c_shared.h"

/* ---- The canonical player's place ---- */

/* The canonical player's parent and control position as the simulation has them (a scope holds slot k's). */
static int fpcb_canonical_place(unsigned char *p1, unsigned char **parent, int *position) {
    if (InterlockedCompareExchange(&pres_open, 0, 0)) {
        *parent = pres_parent_saved;
        memcpy(position, &pres_position_saved, 4);
        return *parent != NULL;
    }
    return read_local(p1 + FPCB_PARENT, parent, 8) && *parent && read_local(p1 + FPCB_POSITION, position, 4);
}
/* X4's seat anchor of `component` relative to `parent` for `position`, into base (identity first); 1 found
 * and finite. The caller holds the simulation's random word. */
static int fpcb_anchor(void *component, float *base, void *parent, const int *position) {
    unsigned char found = 0;
    int fault = 0;
    memset(base, 0, 64);
    base[4] = base[9] = base[14] = 1.0f;
    __try {
        found = fpcb_seat(component, base, parent, position);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault || !found) {
        return 0;
    }
    for (unsigned i = 0; i < 16; i++) {
        if (!isfinite(base[i])) {
            return 0;
        }
    }
    return 1;
}

/* ---- Slots 2..N ---- */

/* The slot k (2..N) whose player owns this controller, or 0. A player owns its movement controller
 * and the one its stand-up made. */
static unsigned fpcb_slot_of(const unsigned char *fpc) {
    for (unsigned k = 2; fpc && k <= PILOT_SLOTS; k++) {
        const pslot_slot *s = &pslots[k];
        unsigned char *ctl = NULL;
        if (s->player &&
            (pfslots[k].fpc == fpc || (read_local(s->player + FPCB_MOVEMENT, &ctl, 8) && ctl == fpc))) {
            return k;
        }
    }
    return 0;
}
static void *fpcb_target(const pslot_slot *s) {
    void *target = NULL;
    if (!fpcb_target_of) {
        return NULL;
    }
    __try {
        target = fpcb_target_of(s);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        target = NULL;
    }
    return target;
}
/* Slot k's controller: 1 its seat's UI anchor is its base; -1 its base stays (off its seat, no seat,
 * a fault); 0 X4's copy (observe). Never this client's camera when on. */
static int fpcb_slot_base(unsigned char *fpc, unsigned k) {
    const pslot_slot *s = &pslots[k];
    unsigned char *parent = NULL, *cockpit = NULL;
    int position = 0, found = 0, target = 0;
    InterlockedIncrement64(&fpcb_slots);
    if (fpcb_mode != FPCB_ON || !fpcb_seat) {
        return 0;
    }
    if (!s->seated || s->walking || !s->ship || !read_local(s->player + FPCB_PARENT, &parent, 8) || !parent ||
        !read_local(s->player + FPCB_POSITION, &position, 4)) {
        return -1;
    }
    if (!read_local(s->ship + PSLOT_ROOM, &cockpit, 8)) {
        cockpit = NULL;
    }
    if (parent != s->ship && parent != s->room && parent != cockpit) {
        return -1; /* not at its seat */
    }
    __attribute__((aligned(16))) float base[16];
    uint64_t word = 0, *rng = pres_rng_hold(&word);
    found = fpcb_anchor(s->ship, base, parent, &position);
    if (!found) { /* the seat's own target (an L or XL bridge) */
        void *at = fpcb_target(s);
        if (at && at != (void *)s->ship) {
            found = fpcb_anchor(at, base, parent, &position);
            target = found;
        }
    }
    pres_rng_back(rng, word);
    if (!found) {
        return -1;
    }
    memcpy(fpc + FPCB_BASE, base, 64);
    InterlockedIncrement64(&fpcb_slot_seated);
    if (target) {
        InterlockedIncrement64(&fpcb_slot_target);
    }
    return 1;
}

#include "players/camera/fpc_base/c_kept.h"

/* ---- Player 1 and the entry ---- */

/* True when `position` is X4's "no control position" (on foot); 0 when unreadable (e.g. unit tests without
 * an image base). */
static int fpcb_is_position_none(int position) {
    int none = 0;
    return pnat_base && read_local(X4B(pnat_base, PEYE_POSITION_NONE), &none, 4) && position == none;
}
static void *fpcb_p1_lookup(unsigned char *parent, int position, void **ship_out) {
    void *target = NULL;
    *ship_out = NULL;
    if (!fpcb_p1_lookup_of) {
        return NULL;
    }
    __try {
        target = fpcb_p1_lookup_of(parent, position, ship_out);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        target = NULL;
        *ship_out = NULL;
    }
    return target;
}
/* The canonical player's base: 1 its seat, -1 seated with no anchor (kept, never local camera), 0 X4's copy. */
static int fpcb_p1_base(unsigned char *fpc, unsigned char *p1) {
    unsigned char *ship = pilot_slots[0].object, *parent = NULL, *cockpit = NULL;
    int position = 0;
    if (fpcb_mode != FPCB_ON || !fpcb_seat || !fpcb_canonical_place(p1, &parent, &position)) {
        return 0;
    }
    if (fpcb_is_position_none(position)) {
        return 0; /* on foot */
    }
    int at_own_ship = 0;
    if (ship) {
        if (!read_local(ship + PSLOT_ROOM, &cockpit, 8)) {
            cockpit = NULL;
        }
        at_own_ship = parent == ship || parent == cockpit;
    }
    __attribute__((aligned(16))) float base[16];
    uint64_t word = 0, *rng = pres_rng_hold(&word);
    int found = 0;
    if (at_own_ship) {
        found = fpcb_anchor(ship, base, parent, &position);
    }
    void *occ_ship = NULL;
    if (!found) {
        /* An L/XL bridge seat of pilot_slots[0].object (ship answered none), or seated aboard another ship
         * (e.g. teleported to a docked ship or secondary post while pilot_slots[0].object still holds the
         * previous ship). */
        void *at = fpcb_p1_lookup(parent, position, &occ_ship);
        if (occ_ship && occ_ship != (void *)ship) {
            found = fpcb_anchor(occ_ship, base, parent, &position);
        }
        if (!found && at && at != (void *)ship && at != occ_ship) {
            found = fpcb_anchor(at, base, parent, &position);
        }
    }
    pres_rng_back(rng, word);
    if (!found) {
        /* Seated aboard a ship without a found anchor: keep the base pose deterministic across clients
         * rather than copying this client's local camera. */
        return (at_own_ship || occ_ship) ? -1 : 0;
    }
    memcpy(fpc + FPCB_BASE, base, 64);
    InterlockedIncrement64(&fpcb_seated);
    return 1;
}
/* 1: the FPC got its seat as its base (the canonical player's or slot k's); -1: kept (never local camera);
 * 0: X4's copy. */
static int fpcb_seat_base(unsigned char *fpc) {
    unsigned char *p1 = pslot_p1, *ctl = NULL;
    InterlockedIncrement64(&fpcb_calls);
    if (!p1 || !fpc || !read_local(p1 + FPCB_MOVEMENT, &ctl, 8) || ctl != fpc) {
        const unsigned k = fpcb_slot_of(fpc);
        return k ? fpcb_slot_base(fpc, k) : 0;
    }
    InterlockedIncrement64(&fpcb_p1);
    const int seated = fpcb_p1_base(fpc, p1);
    InterlockedExchange(&fpcb_at_seat, seated > 0); /* stored once, after: the UI may ask on another thread */
    return seated;
}
static __attribute__((noinline)) void fpcb_copy(unsigned char *fpc) {
    const int seat = fpcb_seat_base(fpc);
    if (seat > 0) {
        return;
    }
    if (seat < 0) {
        InterlockedIncrement64(&fpcb_kept);
        return;
    }
    InterlockedIncrement64(&fpcb_original);
    fpcb_fn original =
            fpcb_original_test ? fpcb_original_test : (fpcb_fn)(void *)(fpcb_page + FPCB_TRAMPOLINE);
    original(fpc);
}

/* ---- Pins seen as X4 has them ---- */

/* Another module's pin of the hooked function sees the entry's five stock bytes in place of the jump.
 * The same for the camera's head functions under presentation/render/head_own.h's hooks. */
static int hown_pin_view(const unsigned char *base, unsigned rva, unsigned size, const char *sha, int *ok);
static int fpcb_pin_hash(const unsigned char *base, unsigned rva, unsigned size, const char *sha) {
    int seen = 0;
    if (hown_pin_view(base, rva, size, sha, &seen)) {
        return seen;
    }
    if (rva != FPCB_FN || !fpcb_installed || base != pnat_base || size > FPCB_SIZE) {
        return hash_ok(X4B(base, rva), size, sha);
    }
    unsigned char copy[FPCB_SIZE];
    memcpy(copy, X4B(base, rva), size);
    memcpy(copy, fpcb_head, sizeof(fpcb_head));
    return hash_ok(copy, size, sha);
}

/* ---- Install, check, restore ---- */

/* gate.fpc_base(1) on, (2) observe: before the first tick, on the frame thread. */
static int fpcb_arm(int mode) {
    DWORD old, ignored;
    int32_t rel;
    if (fpcb_installed) {
        if (mode == FPCB_ON || mode == FPCB_OBSERVE) {
            fpcb_mode = mode;
        }
        return fpcb_mode == mode;
    }
    if (mode != FPCB_ON && mode != FPCB_OBSERVE) {
        fpcb_why = "mode";
        return 0;
    }
    if (stats.issued || !pnat_base) {
        fpcb_why = stats.issued ? "late" : "no_image";
        return 0;
    }
    if (!hash_ok(X4B(pnat_base, FPCB_FN), FPCB_SIZE, FPCB_SHA) ||
        memcmp(X4B(pnat_base, FPCB_FN), fpcb_head, sizeof(fpcb_head)) ||
        !hash_ok(X4B(pnat_base, FPCB_SEAT), FPCB_SEAT_SIZE, FPCB_SEAT_SHA)) {
        fpcb_why = "pins";
        return 0;
    }
    if (!fpcb_page && !(fpcb_page = pslot_alloc_page())) {
        fpcb_why = "page";
        return 0;
    }
    if (!VirtualProtect(fpcb_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        fpcb_why = "protect";
        return 0;
    }
    pview_abs_jump(fpcb_page + FPCB_STUB, (void *)fpcb_copy);
    {
        unsigned char *t = fpcb_page + FPCB_TRAMPOLINE;
        static const unsigned char sub[4] = {0x48, 0x83, 0xec, 0x28},
                                   load[3] = {0x48, 0x8b, 0x00}; /* sub rsp,0x28 / mov rax,[rax] */
        memcpy(t, sub, 4);
        t += 4;
        t += pview_mov_rax(t, X4B(pnat_base, VPL_UNIVERSE)); /* mov rax,&universe */
        memcpy(t, load, 3);
        t += 3;
        pview_abs_jump(t, X4B(pnat_base, FPCB_RESUME));
    }
    if (!VirtualProtect(fpcb_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        fpcb_why = "protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), fpcb_page, PVIEW_PAGE);
    fpcb_seat = (fpcb_seat_fn)(void *)(X4B(pnat_base, FPCB_SEAT));
    rel = (int32_t)((intptr_t)(fpcb_page + FPCB_STUB) - (intptr_t)(X4B(pnat_base, FPCB_FN) + 5));
    fpcb_patched[0] = 0xe9;
    memcpy(fpcb_patched + 1, &rel, 4);
    fpcb_mode = mode;
    if (!pview_cas(FPCB_FN, fpcb_head, fpcb_patched, 5)) {
        fpcb_mode = FPCB_OFF;
        fpcb_why = "entry";
        return 0;
    }
    fpcb_installed = 1;
    fpcb_why = "-";
    fpcb_ui_arm();
    return 1;
}
/* Every gate tick: the entry still jumps to us (0: lost, stop FPCB_STOP_REASON). */
static int fpcb_intact(void) {
    return !fpcb_installed || !memcmp(X4B(pnat_base, FPCB_FN), fpcb_patched, 5);
}
static void fpcb_restore(void) {
    fpcb_ui_restore();
    InterlockedExchange(&fpcb_at_seat, 0);
    if (fpcb_installed && pview_cas(FPCB_FN, fpcb_patched, fpcb_head, 5)) {
        fpcb_installed = 0;
    }
    fpcb_mode = FPCB_OFF;
}

/* ---- Status ---- */

static int fpcb_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", fpcb_installed);
    status_int(&row, "on", fpcb_mode != FPCB_OFF);
    status_text(&row, "mode", fpcb_mode == FPCB_ON ? "on" : fpcb_mode == FPCB_OBSERVE ? "observe" : "off");
    status_i64(&row, "calls", fpcb_calls);
    status_i64(&row, "p1", fpcb_p1);
    status_i64(&row, "seated", fpcb_seated);
    status_i64(&row, "original", fpcb_original);
    status_i64(&row, "slots", fpcb_slots);
    status_i64(&row, "slot_seated", fpcb_slot_seated);
    status_i64(&row, "slot_target", fpcb_slot_target);
    status_i64(&row, "kept", fpcb_kept);
    status_text(&row, "why", fpcb_why);
    status_key(&row, "ui");
    status_append_int(&row, fpcb_ui_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, fpcb_ui_kept);
    status_append_text(&row, "/");
    status_append_i64(&row, fpcb_ui_now);
    status_append_text(&row, "/");
    status_append_i64(&row, fpcb_ui_max);
    return status_end(&row);
}
#else
#include "players/camera/fpc_base/rust.h"
#endif

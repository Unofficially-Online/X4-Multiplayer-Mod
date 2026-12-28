/* Undock screen: a player's undock, stand-up and sit-down change only that player's own screen.
 * X4 raises these UI events and game-plan changes wherever its code runs, and the gate runs it on every PC,
 * so one player's undock or stand-up closed the other players' menus. Here they pass only on the PC of the
 * slot whose scope is open (none: slot 1); elsewhere they are held and counted. The simulation is untouched.
 * On in every session: native_gate_undock_screen (Windows gate).
 * History: docs/native/history/undock_screen.md */

#ifndef X4MP_RUST_UNDOCK_SCREEN /* the C module; Rust: src/native/rust/engine */
/* Entry points (the Lua surface is presentation/ui/lua/undock_screen_lua.h).
 *   udscr_arm()                    gate.undock_screen(1): once the image is known (UI thread)
 *   udscr_raise(events, name)      called by X4: the UI's Lua event raise jumps here (UI thread)
 *   udscr_plan_sits / _foot / _stands(controller)
 *                                  called by X4: the UI controller's game-plan entries 1..3
 *   udscr_restore()                players/input/pilot_native.h: when the pilot modules restore
 *   udscr_status(out, capacity)    gate.undock_screen_status */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_undock_screen   default on; needs native_gate_pilot_stock_slots */

#include "presentation/ui/undock_screen/types.h"
#include "presentation/ui/undock_screen/c_shared.h" /* udscr_head: C in both builds (tests read it) */

/* ---- State (UI thread at arming and restore; the counters interlocked) ---- */

static unsigned char udscr_patched[5];
static int udscr_installed;
static const char *udscr_why = "-";
static volatile LONG64 udscr_shown[UDSCR_SITES], udscr_held[UDSCR_SITES];
static udscr_fn udscr_original_test; /* tests: X4's raise */
static unsigned (*udscr_scope_test)(void);

/* ---- Which event ---- */

/* Which of the sites a return address is. */
static unsigned udscr_site(uintptr_t from, uintptr_t base) {
    return from == X4B(base, UDSCR_UNDOCK_RET)     ? UDSCR_UNDOCK
           : from == X4B(base, UDSCR_UNDOCKED_RET) ? UDSCR_UNDOCKED
           : from == X4B(base, UDSCR_GETUP_RET)    ? UDSCR_GETUP
                                                   : UDSCR_OTHER;
}
/* 1: the event goes to this client's UI. A site's event is the undock (the stand-up) of the slot whose scope
 * is open (none: slot 1). */
static int udscr_pass(unsigned site, unsigned scope_slot, unsigned own_slot) {
    return site == UDSCR_OTHER || (scope_slot ? scope_slot : 1u) == own_slot;
}

/* ---- The raise ---- */

static uint64_t udscr_raise_impl(udscr_fn original, uintptr_t from, void *events, void *name) {
    const unsigned site = udscr_site(from, (uintptr_t)pnat_base);
    if (site != UDSCR_OTHER) {
        if (!udscr_pass(site, udscr_scope_test ? udscr_scope_test() : pstk_scope_slot, stats.slot)) {
            InterlockedIncrement64(&udscr_held[site]);
            return 0;
        }
        InterlockedIncrement64(&udscr_shown[site]);
    }
    return original(events, name);
}
#include "presentation/ui/undock_screen/c_kept.h" /* udscr_raise: reads its return address (C) */

/* ---- The game plan's three handlers ---- */

#include "presentation/ui/undock_screen/c_kept_plan.h" /* udscr_plan_rva: C in both builds */
static int udscr_plan_installed;
static volatile LONG64 udscr_plan_shown, udscr_plan_held;
static udscr_plan_fn udscr_plan_original[3]; /* X4's (tests set their own) */
/* 1: the call is this client's own player's (or must be left to X4). presenting: a client of slot 2..N whose
 * plan the presentation keeps. */
static int udscr_plan_pass(unsigned scope_slot, unsigned own_slot, int presenting) {
    if (own_slot >= 2 && !presenting) {
        return 1;
    }
    return (scope_slot ? scope_slot : 1u) == own_slot;
}
static void udscr_plan_call(unsigned which, void *controller) {
    const int presenting = pres_active && pres_slot == stats.slot && pres_walk_hud && pres_plan_state == 1;
    if (!udscr_plan_pass(udscr_scope_test ? udscr_scope_test() : pstk_scope_slot, stats.slot, presenting)) {
        InterlockedIncrement64(&udscr_plan_held);
        return;
    }
    InterlockedIncrement64(&udscr_plan_shown);
    udscr_plan_original[which](controller);
}
static void udscr_plan_sits(void *controller) {
    udscr_plan_call(0, controller);
}
static void udscr_plan_foot(void *controller) {
    udscr_plan_call(1, controller);
}
static void udscr_plan_stands(void *controller) {
    udscr_plan_call(2, controller);
}
#include "presentation/ui/undock_screen/c_kept_swap.h" /* udscr_plan_ours, udscr_plan_swap: C always */

/* ---- Pins ---- */

/* The image as this module believes it: the raise, the three chunks, their calls of the raise and the names;
 * the game plan's handlers (their vtable's entries are asked at the swap). */
static int udscr_pins(const unsigned char *base) {
    int32_t a = 0, b = 0, c = 0;
    memcpy(&a, X4B(base, UDSCR_UNDOCK_RET) - 4u, 4);
    memcpy(&b, X4B(base, UDSCR_UNDOCKED_RET) - 4u, 4);
    memcpy(&c, X4B(base, UDSCR_GETUP_RET) - 4u, 4);
    if (!hash_ok(X4B(base, UDSCR_GETUP_PIN), UDSCR_GETUP_PIN_SIZE, UDSCR_GETUP_PIN_SHA) ||
        X4B(base, UDSCR_GETUP_RET - 5u)[0] != 0xe8 || X4REL(UDSCR_GETUP_RET, c) != UDSCR_RAISE ||
        memcmp(X4B(base, UDSCR_GETUP_NAME), "playerGetUp", 12) ||
        !hash_ok(X4B(base, PRES_PLAN_COCKPIT), PRES_PLAN_SIZE, PRES_PLAN_COCKPIT_SHA) ||
        !hash_ok(X4B(base, PRES_PLAN_FIRSTPERSON), PRES_PLAN_SIZE, PRES_PLAN_FIRSTPERSON_SHA) ||
        !hash_ok(X4B(base, UDSCR_PLAN_STAND), UDSCR_PLAN_STAND_SIZE, UDSCR_PLAN_STAND_SHA)) {
        return 0;
    }
    return hash_ok(X4B(base, UDSCR_RAISE), UDSCR_RAISE_SIZE, UDSCR_RAISE_SHA) &&
           !memcmp(X4B(base, UDSCR_RAISE), udscr_head, sizeof(udscr_head)) &&
           hash_ok(X4B(base, UDSCR_UNDOCK_PIN), UDSCR_UNDOCK_PIN_SIZE, UDSCR_UNDOCK_PIN_SHA) &&
           hash_ok(X4B(base, UDSCR_UNDOCKED_PIN), UDSCR_UNDOCKED_PIN_SIZE, UDSCR_UNDOCKED_PIN_SHA) &&
           X4B(base, UDSCR_UNDOCK_RET - 5u)[0] == 0xe8 &&
           X4REL(UDSCR_UNDOCK_RET, a) == UDSCR_RAISE &&
           X4B(base, UDSCR_UNDOCKED_RET - 5u)[0] == 0xe8 &&
           X4REL(UDSCR_UNDOCKED_RET, b) == UDSCR_RAISE &&
           !memcmp(X4B(base, UDSCR_UNDOCK_NAME), "playerUndock", 13) &&
           !memcmp(X4B(base, UDSCR_UNDOCKED_NAME), "playerUndocked", 15);
}

/* ---- Arm and restore ---- */

/* gate.undock_screen(1), once the pilot modules know the game's image. 1: the entry is hooked (or was). */
static int udscr_arm(void) {
    DWORD old, ignored;
    int32_t rel = 0;
    if (udscr_installed) {
        return 1;
    }
    if (!pnat_base) {
        udscr_why = "no_image";
        return 0;
    }
    if (!pslot_page && !(pslot_page = pslot_alloc_page())) {
        udscr_why = "page";
        return 0;
    }
    if (!udscr_pins(pnat_base)) {
        udscr_why = "pins";
        return 0;
    }
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        udscr_why = "protect";
        return 0;
    }
    pview_abs_jump(pslot_page + UDSCR_STUB, (void *)udscr_raise);
    memcpy(pslot_page + UDSCR_TRAMPOLINE, udscr_head, sizeof(udscr_head));
    pview_abs_jump(pslot_page + UDSCR_TRAMPOLINE + sizeof(udscr_head),
                   X4B(pnat_base, UDSCR_RAISE) + sizeof(udscr_head));
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        udscr_why = "protect";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), pslot_page, PVIEW_PAGE);
    rel = (int32_t)((intptr_t)(pslot_page + UDSCR_STUB) - (intptr_t)(X4B(pnat_base, UDSCR_RAISE) + 5));
    udscr_patched[0] = 0xe9;
    memcpy(udscr_patched + 1, &rel, 4);
    for (unsigned i = 0; i < 3; i++) {
        udscr_plan_original[i] = (udscr_plan_fn)(void *)(X4B(pnat_base, udscr_plan_rva[i]));
    }
    if (!udscr_plan_swap((void **)(X4B(pnat_base, UDSCR_PLAN_VTABLE)), udscr_plan_original, udscr_plan_ours,
                         1)) {
        udscr_why = "plan";
        return 0;
    }
    udscr_plan_installed = 1;
    if (!pview_cas(UDSCR_RAISE, udscr_head, udscr_patched, 5)) {
        if (udscr_plan_swap((void **)(X4B(pnat_base, UDSCR_PLAN_VTABLE)), udscr_plan_ours,
                            udscr_plan_original, 1)) {
            udscr_plan_installed = 0;
        }
        udscr_why = "entry";
        return 0;
    }
    udscr_installed = 1;
    udscr_why = "-";
    return 1;
}
static void udscr_restore(void) {
    if (udscr_plan_installed && udscr_plan_swap((void **)(X4B(pnat_base, UDSCR_PLAN_VTABLE)), udscr_plan_ours,
                                                udscr_plan_original, 1)) {
        udscr_plan_installed = 0;
    }
    if (udscr_installed && pview_cas(UDSCR_RAISE, udscr_patched, udscr_head, 5)) {
        udscr_installed = 0;
    }
}

/* ---- Status ---- */

static int udscr_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", udscr_installed);
    status_text(&row, "why", udscr_why);
    status_key(&row, "undock");
    status_append_i64(&row, udscr_shown[UDSCR_UNDOCK]);
    status_append_text(&row, "/");
    status_append_i64(&row, udscr_held[UDSCR_UNDOCK]);
    status_key(&row, "undocked");
    status_append_i64(&row, udscr_shown[UDSCR_UNDOCKED]);
    status_append_text(&row, "/");
    status_append_i64(&row, udscr_held[UDSCR_UNDOCKED]);
    status_key(&row, "getup");
    status_append_i64(&row, udscr_shown[UDSCR_GETUP]);
    status_append_text(&row, "/");
    status_append_i64(&row, udscr_held[UDSCR_GETUP]);
    status_key(&row, "plan");
    status_append_int(&row, udscr_plan_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, udscr_plan_shown);
    status_append_text(&row, "/");
    status_append_i64(&row, udscr_plan_held);
    return status_length(&row);
}
#else
#include "presentation/ui/undock_screen/rust.h"
#endif

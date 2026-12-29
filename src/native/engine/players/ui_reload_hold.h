/* UI reload hold: X4's whole-UI reload waits until the session ends.
 * A reload ends the probe's Lua state and the client leaves; in the common wait it leaves the player's ship
 * without its steering. From the scripts' start in the load on X4's branch to the reload is a jump past it;
 * at the stop X4's bytes go back and X4 reloads in its next frame.
 * Turn on: native_gate_ui_reload_hold = true (default; needs native_gate_ui_guard and stock piloting).
 * Limits: a window resize or UI scale change shows only after the session.
 * History: docs/native/history/ui_reload_hold.md */

#ifndef X4MP_RUST_UI_RELOAD_HOLD /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   uirh_arm()                ui_guard_lua gate.ui_reload_hold: after gate.pilot_stock, before the first
 *                             tick; again in the load: the hold goes in
 *   uirh_pass(tick)           pilot_native: every pass from step 1 to the stop; 0 fails it with uirh_why
 *   uirh_uninstall()          pilot_native: at the stop and on any abort, before X4 runs on
 *   uirh_status(out, size)    ui_replay: the reload_hold= field of UI_REPLAY_STATUS */

/* Switches.
 *   native_gate_ui_reload_hold   default on; needs native_gate_ui_guard */

/* ---- X4 code: the frame update's test of the reload flag ---- */

#include "players/ui_reload_hold/types.h"
#include "players/ui_reload_hold/c_shared.h"

/* ---- State ---- */

static int uirh_armed, uirh_patched, uirh_held;
static int uirh_leave, uirh_dropped;
static uint64_t uirh_dropped_since;
static unsigned char *uirh_site; /* UIRH_JUMP in the image, or a test's site */
static const volatile unsigned char *uirh_flag; /* UIRH_FLAG in the image, or a test's byte */
static uint64_t uirh_first_tick, uirh_passes;
static const char *uirh_why = "-";

/* ---- The site ---- */

static int uirh_swap(uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!uirh_site || !VirtualProtect(uirh_site, 8, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    uint64_t actual = (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)uirh_site, (LONG64)value,
                                                             (LONG64)expected);
    VirtualProtect(uirh_site, 8, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), uirh_site, 8);
    return actual == expected;
}
/* Every pass from step 1 to the stop: the hold is in place and intact; a reload asked for is counted. */
static int uirh_pass(uint64_t tick) {
    if (!uirh_armed) {
        return 1;
    }
    if (uirh_patched) {
        uirh_test_pass(tick, uirh_flag);
    }
    if (!uirh_patched) {
        if (!uirh_swap(UIRH_ORIGINAL, UIRH_PATCHED)) {
            uirh_why = "reload_hold_install";
            return 0;
        }
        uirh_patched = 1;
    } else {
        uint64_t now = 0;
        if (!read_local(uirh_site, &now, 8) || now != UIRH_PATCHED) {
            uirh_why = "reload_hold_lost";
            return 0;
        }
    }
    if (uirh_flag && *uirh_flag) {
        if (!uirh_held) {
            uirh_held = 1;
            uirh_first_tick = tick;
        }
        ++uirh_passes;
    }
    return 1;
}
/* Drop only a reload already held when a resync is leaving for the start menu. */
static void uirh_drop(void) {
    if (!uirh_leave || uirh_dropped || !uirh_held || !uirh_flag || !*uirh_flag) {
        return;
    }
    *(volatile unsigned char *)uirh_flag = 0;
    uirh_dropped = 1;
    uirh_dropped_since = uirh_first_tick;
}
static int uirh_uninstall(void) {
    if (uirh_patched) {
        uirh_drop();
    }
    if (uirh_patched && uirh_swap(UIRH_PATCHED, UIRH_ORIGINAL)) {
        uirh_patched = 0;
    }
    return !uirh_patched;
}
/* The scripts start again while the save loads: X4 has made its menus for this game, so the hold goes in
 * now. X4 carries out a reload in the common wait otherwise, before the first pass. */
static int uirh_wait(void) {
    if (uirh_patched || !stats.active || !boot_mode || boot_phase < 1) {
        return 1;
    }
    if (!uirh_swap(UIRH_ORIGINAL, UIRH_PATCHED)) {
        uirh_why = "reload_hold_install";
        return 0;
    }
    uirh_patched = 1;
    uirh_test_pass(0, uirh_flag);
    return 1;
}
/* gate.ui_reload_hold(): after gate.pilot_stock, before the first tick. */
static int uirh_arm(void) {
    if (uirh_armed) {
        return uirh_wait();
    }
    if (stats.issued) {
        uirh_why = "reload_hold_after_first_tick";
        return 0;
    }
    if (!pnat_armed || pnat_mode != PNAT_MODE_STOCK) {
        uirh_why = "reload_hold_without_stock";
        return 0;
    }
    if (!hash_ok(X4P(UIRH_PIN), UIRH_PIN_SIZE, UIRH_PIN_SHA)) {
        uirh_why = "reload_hold_pins";
        return 0;
    }
    uirh_site = X4P(UIRH_JUMP);
    uirh_flag = X4P(UIRH_FLAG);
    uirh_patched = 0;
    uirh_held = 0;
    uirh_first_tick = 0;
    uirh_passes = 0;
    uirh_why = "-";
    uirh_leave = 0;
    uirh_dropped = 0;
    uirh_dropped_since = 0;
    uirh_test_read();
    uirh_armed = 1;
    return 1;
}

/* A leave announced after the restore drops the held request before the next frame.
 * The probe queries the same result before and after stopping. */
static int uirh_leave_now(char *out, size_t capacity) {
    uirh_leave = 1;
    if (uirh_armed && !uirh_patched) {
        uirh_drop();
    }
    int n = snprintf(out, capacity, "leave=1 held=%d dropped=%d held_since=%llu passes=%llu", uirh_held,
                     uirh_dropped, (unsigned long long)(uirh_dropped ? uirh_dropped_since : uirh_first_tick),
                     (unsigned long long)uirh_passes);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

/* ---- Status: armed:patched:held:first_tick:passes ---- */

static int uirh_status(char *out, size_t capacity) {
    int n = snprintf(out, capacity, " reload_hold=%d:%d:%d:%llu:%llu", uirh_armed, uirh_patched, uirh_held,
                     (unsigned long long)uirh_first_tick, (unsigned long long)uirh_passes);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/ui_reload_hold/rust_check.h"
#endif
#else
#include "players/ui_reload_hold/rust.h"
#endif

/* HUD weapons: every player's HUD weapon panel shows its active groups' weapons as selected, as X4 does.
 * X4's panel asks each weapon's shoot controller whether it is active, and in a session the guns carry the
 * gate's own controller (the lease that fires them on every client), so every weapon showed grey.
 * The panel's eight calls of the two tests go through this module: a no becomes X4's own active-group rule.
 * The panel's question about the reload writes nothing into the gun (X4's fills a clip that is due, on the asking
 * PC only): pilot_fire's receipt fills it in the same step on every PC.
 * Turn on: native_gate_hud_weapons (on in every session; needs native_gate_pilot_fire). Stop 248.
 * Limits: presentation only, UI thread only; no Linux twin.
 * History: docs/native/history/hud_weapons.md */

#ifndef X4MP_RUST_HUD_WEAPONS /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c; the Lua surface is presentation/ui/lua/hud_weapons_lua.h).
 *   hudw_arm()                       gate.hud_weapons: in a session (UI thread); a rerun after a UI reload: 1
 *   hudw_primary(w), hudw_secondary(w)
 *                                    called by X4: the eight redirected calls in the UI's five weapon readers
 *   hudw_refill(w, now)              called by X4: the ninth, the refill behind the readers' reload percent
 *   hudw_check()                     every gate tick: a site lost stops the gate with HUDW_STOP_REASON
 *   hudw_uninstall()                 at the stop: X4's calls back
 *   hudw_status(out, capacity)       gate.hud_weapons_status: HUD_WEAPONS_STATUS and HUD_WEAPONS_STOP */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_hud_weapons   default on; needs native_gate_pilot_fire */

#include "presentation/ui/hud_weapons/types.h"

/* ---- State ---- */

/* The hook: the UI thread at arming, the main thread at the check and the stop. */
static int hudw_armed, hudw_installed;
static const char *hudw_why = "-", *hudw_check_why = "-";
static unsigned char *hudw_page;
static unsigned char hudw_patched[HUDW_SITES][5];
static hudw_functions hudw_fn; /* X4's (hudw_pins), or a test's */
static unsigned char *(*hudw_ship_test)(void); /* tests: in place of the universe's player and its walk */
static int hudw_thread_any; /* tests: any thread asks */
/* The readers' counters: the UI thread (interlocked). */
static volatile LONG64 hudw_asks, hudw_yes, hudw_own, hudw_answered[2], hudw_unlisted, hudw_no_ship,
        hudw_elsewhere, hudw_slots[PILOT_SLOTS + 1], hudw_refills;

/* ---- The occupied ship and its groups ---- */

static unsigned char *hudw_load(const unsigned char *at) {
    unsigned char *p = NULL;
    return at && read_local(at, &p, 8) ? p : NULL;
}
/* X4's player's occupied ship as the readers find it: the universe's player, up its parents to the first of
 * class HUDW_SHIP_CLASS. */
static unsigned char *hudw_player_ship(void) {
    if (hudw_ship_test) {
        return hudw_ship_test();
    }
    unsigned char *universe = hudw_load(X4P(HUDW_UNIVERSE)),
                  *player = universe ? hudw_load(universe + HUDW_PLAYER) : NULL;
    unsigned char *p = player ? hudw_load(player + HUDW_PARENT) : NULL;
    for (unsigned depth = 0; p && depth < HUDW_DEPTH; depth++) {
        unsigned char *vtable = hudw_load(p), *of_class = vtable ? hudw_load(vtable + HUDW_IS_CLASS) : NULL;
        if (!of_class) {
            return NULL;
        }
        if (((unsigned char (*)(void *, unsigned))(void *)of_class)(p, HUDW_SHIP_CLASS)) {
            return p;
        }
        unsigned char *up = hudw_load(p + HUDW_PARENT);
        if (up == p) {
            return NULL;
        }
        p = up;
    }
    return NULL;
}
/* Is the ID in the ship's active group (0x4e4800 / 0x4e4850's vector)? */
static int hudw_listed(const unsigned char *ship, unsigned groups_at, unsigned active_at, uint64_t id) {
    unsigned char *groups[2] = {NULL, NULL}, *ids[2] = {NULL, NULL};
    int32_t active = -1;
    if (!id || !ship || !read_local(ship + groups_at, groups, 16) ||
        !read_local(ship + active_at, &active, 4) || active < 0 || !groups[0] || groups[1] < groups[0] ||
        (size_t)(groups[1] - groups[0]) % 0x18u ||
        (size_t)active >= (size_t)(groups[1] - groups[0]) / 0x18u ||
        !read_local(groups[0] + (size_t)active * 0x18u, ids, 16) || !ids[0] || ids[1] < ids[0] ||
        (size_t)(ids[1] - ids[0]) % 8u) {
        return 0;
    }
    for (unsigned char *at = ids[0]; at < ids[1]; at += 8) {
        uint64_t listed = 0;
        if (read_local(at, &listed, 8) && listed == id) {
            return 1;
        }
    }
    return 0;
}

/* ---- The rule ---- */

/* X4's answer x4 for the weapon, or X4's group rule for a no under another controller than X4's player one.
 */
static unsigned char hudw_rule(unsigned char *weapon, int secondary, unsigned char x4) {
    InterlockedIncrement64(&hudw_asks);
    if (x4) {
        InterlockedIncrement64(&hudw_yes);
        return x4;
    }
    if (!hudw_installed || !weapon) {
        return x4;
    }
    if (!hudw_thread_any && GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&hudw_elsewhere);
        return x4;
    }
    unsigned char *controller = hudw_load(weapon + HUDW_CONTROLLER),
                  *vtable = controller ? hudw_load(controller) : NULL;
    if (vtable == X4P(HUDW_PLAYER_VTABLE)) {
        InterlockedIncrement64(&hudw_own);
        return x4;
    } /* X4's own flags */
    unsigned char *ship = hudw_player_ship();
    if (!ship) {
        InterlockedIncrement64(&hudw_no_ship);
        return x4;
    }
    uint64_t id = 0;
    if (!read_local(weapon + HUDW_ID, &id, 8) || !hudw_listed(ship, secondary ? HUDW_GROUPS2 : HUDW_GROUPS,
                                                              secondary ? HUDW_ACTIVE2 : HUDW_ACTIVE, id)) {
        InterlockedIncrement64(&hudw_unlisted);
        return x4;
    }
    InterlockedIncrement64(&hudw_answered[secondary != 0]);
    const unsigned own = pstk_capture_slot;
    InterlockedIncrement64(&hudw_slots[own <= PILOT_SLOTS ? own : 0]);
    return 1;
}
static unsigned char hudw_primary(void *weapon) {
    return hudw_rule((unsigned char *)weapon, 0, hudw_fn.primary(weapon));
}
static unsigned char hudw_secondary(void *weapon) {
    return hudw_rule((unsigned char *)weapon, 1, hudw_fn.secondary(weapon));
}
/* The refill behind the reload percent: none. X4 fills a clip whose time has come when anybody asks and writes
 * 'now' into the gun; a picture's question comes on one PC alone. The percent is the same without it. */
static unsigned char hudw_refill(void *weapon, double now) {
    if (!hudw_installed) {
        return hudw_fn.refill(weapon, now);
    }
    InterlockedIncrement64(&hudw_refills);
    return 0;
}

/* ---- The trampolines and the sites (c_kept_call.h, c_kept.h: kept C) ---- */

#include "presentation/ui/hud_weapons/c_kept_call.h"
static int hudw_pins(void) {
    for (unsigned i = 0; i < HUDW_PIN_COUNT; i++) {
        if (!hash_ok(X4P(hudw_pins_list[i].rva), hudw_pins_list[i].size, hudw_pins_list[i].sha)) {
            pin_failed_rva = hudw_pins_list[i].rva;
            return 0;
        }
    }
    for (unsigned i = 0; i < HUDW_SITES; i++) {
        unsigned char want[5], now[5];
        hudw_call(hudw_sites[i].rva, X4P(hudw_sites[i].target), want);
        if (!read_local(X4P(hudw_sites[i].rva), now, 5) || memcmp(now, want, 5)) {
            pin_failed_rva = hudw_sites[i].rva;
            return 0;
        }
    }
    hudw_fn.primary = (hudw_test_fn)(void *)(X4P(HUDW_PRIMARY));
    hudw_fn.secondary = (hudw_test_fn)(void *)(X4P(HUDW_SECONDARY));
    hudw_fn.refill = (hudw_refill_fn)(void *)(X4P(HUDW_REFILL));
    return 1;
}
#include "presentation/ui/hud_weapons/c_kept.h"
/* Every gate tick (core/gate.c, stop HUDW_STOP_REASON). */
static int hudw_check(void) {
    if (!hudw_installed) {
        return 1;
    }
    for (unsigned i = 0; i < HUDW_SITES; i++) {
        unsigned char now[5];
        if (!read_local(X4P(hudw_sites[i].rva), now, 5) || memcmp(now, hudw_patched[i], 5)) {
            if (!strcmp(hudw_check_why, "-")) {
                hudw_check_why = "site_lost";
            }
            return 0;
        }
    }
    return 1;
}

/* ---- Arming and status ---- */

/* gate.hud_weapons(): in a session, on the UI thread; 1 armed (an identical rerun after a UI reload too). */
static int hudw_arm(void) {
    if (hudw_installed) {
        return 1;
    }
    if (!stats.active || GetCurrentThreadId() != ui_thread) {
        hudw_why = "late";
        return 0;
    }
    if (!hudw_pins()) {
        hudw_why = "pins";
        return 0;
    }
    if (!hudw_install()) {
        return 0;
    }
    hudw_armed = 1;
    hudw_why = "armed";
    return 1;
}
static int hudw_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", hudw_installed);
    status_text(&row, "why", hudw_why);
    status_text(&row, "check", hudw_check_why);
    status_i64(&row, "asks", hudw_asks);
    status_i64(&row, "yes", hudw_yes);
    status_i64(&row, "own", hudw_own);
    status_key(&row, "answered");
    status_append_i64(&row, hudw_answered[0]);
    status_append_text(&row, "/");
    status_append_i64(&row, hudw_answered[1]);
    status_i64(&row, "unlisted", hudw_unlisted);
    status_i64(&row, "no_ship", hudw_no_ship);
    status_i64(&row, "elsewhere", hudw_elsewhere);
    status_key(&row, "slots");
    for (unsigned k = 1; status_fits(&row) && k <= PILOT_SLOTS; k++) {
        status_append_text(&row, k > 1 ? "/" : "");
        status_append_i64(&row, hudw_slots[k]);
    }
    status_i64(&row, "refills", hudw_refills);
    return status_end(&row);
}
#else
#include "presentation/ui/hud_weapons/rust.h"
#endif

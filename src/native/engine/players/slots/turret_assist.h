/* Turret assist: a player 2..N ship's turrets in "attack my current target" fire at that player's target.
 * X4 answers mode 13 with its own player's soft target, which is slot 1's on every client. At that call the
 * rule keeps X4's answer for every other ship and, for a turret of the ship a slot 2..N player is seated in,
 * answers that player's soft target instead, the same on every client.
 * Turn on: native_gate_turret_assist = true (session default; needs pilot slots and the UI replay; stop 239).
 * Limits: Windows gate only (a mixed session leaves it off).
 * History: docs/native/history/turret_assist.md */

#ifndef X4MP_RUST_TURRET_ASSIST /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c unless named; the gate.* calls are in turret_assist_lua.h).
 *   tast_arm()                    gate.turret_assist: before the snapshot load and the first frame, UI thread
 *   tast_check()                  every gate tick; 0 stops with TAST_STOP_REASON (why site_lost)
 *   tast_uninstall()              at the stop: the call back by CAS
 *   tast_status(out, size)        gate.turret_assist_status: the TURRET_ASSIST row
 *   tast_rule(unused, out, t)     called by X4: the mode-13 target call, through the trampoline */

/* Switches.
 *   native_gate_turret_assist   default on; needs the pilot slots and the UI replay */

#include "players/slots/turret_assist/types.h"

/* ---- State ---- */

static int tast_armed, tast_installed;
static const char *tast_why = "-", *tast_check_why = "-";
static unsigned char *tast_page;
static unsigned char tast_patched[5];
static volatile LONG64 tast_calls, tast_answered[PILOT_SLOTS + 1], tast_changed, tast_none;
static tast_functions tast_fn; /* X4's (tast_pins), or a test's */

/* ---- Lookups ---- */

static void *(*tast_find_test)(uint64_t id); /* tests: in place of the map and X4's find */
static void *tast_find(uint64_t id) {
    void *map = NULL;
    if (tast_find_test) {
        return id ? tast_find_test(id) : NULL;
    }
    return id && read_local(X4P(TAST_MAP), &map, 8) && map ? tast_fn.find(map, id, 4) : NULL;
}
static int uitrade_ship_given(unsigned slot, const unsigned char *ship); /* included later: ui_trade/factions.h */
/* The slot 2..N whose seat's ship holds the turret (itself or up to TAST_DEPTH parents up), 0 none. */
static unsigned tast_slot_of(unsigned char *turret) {
    unsigned char *p = NULL;
    if (!turret || !read_local(turret + TAST_PARENT, &p, 8)) {
        return 0;
    }
    for (unsigned depth = 1; p && depth <= TAST_DEPTH; depth++) {
        for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
            if (pslots[k].player && pslots[k].seated && pslots[k].ship == p && !uitrade_ship_given(k, p)) {
                return k;
            }
        }
        unsigned char *up = NULL;
        if (!read_local(p + TAST_PARENT, &up, 8) || up == p) {
            break;
        }
        p = up;
    }
    return 0;
}

/* ---- The rule ---- */

/* The trampoline's target (any thread the ship's update runs on): X4's answer, or slot k's target for slot
 * k's turret. */
static void **tast_rule(void *unused, void **out, unsigned char *turret) {
    void **answer = tast_fn.target(unused, out);
    InterlockedIncrement64(&tast_calls);
    if (!tast_installed || !out) {
        return answer;
    }
    const unsigned k = tast_slot_of(turret);
    if (!k) {
        return answer;
    }
    uint64_t id = 0;
    void *target = read_local(pslots[k].player + TAST_SOFT_TARGET, &id, 8) && id ? tast_find(id) : NULL;
    if (!target) {
        InterlockedIncrement64(&tast_none);
    }
    if (target != *out) {
        InterlockedIncrement64(&tast_changed);
    }
    *out = target;
    InterlockedIncrement64(&tast_answered[k]);
    return answer;
}

/* ---- The site ---- */

/* mov r8, rdi; jmp [rip]; abs64 tast_rule */
static void tast_write_trampoline(unsigned char *p) {
    static const unsigned char code[9] = {0x4c, 0x8b, 0xc7, 0xff, 0x25, 0, 0, 0, 0};
    void *t = (void *)tast_rule;
    memcpy(p, code, 9);
    memcpy(p + 9, &t, 8);
}
static void tast_original(unsigned char out[5]) {
    const int32_t rel = (int32_t)((intptr_t)(X4P(TAST_PLAYER_TARGET)) - (intptr_t)(X4P(TAST_SITE) + 5));
    out[0] = 0xe8;
    memcpy(out + 1, &rel, 4);
}
static int tast_pins(void) {
    for (unsigned i = 0; i < sizeof(tast_pins_list) / sizeof(*tast_pins_list); i++) {
        if (!hash_ok(X4P(tast_pins_list[i].rva), tast_pins_list[i].size, tast_pins_list[i].sha)) {
            pin_failed_rva = tast_pins_list[i].rva;
            return 0;
        }
    }
    unsigned char want[5], now[5];
    tast_original(want);
    if (!read_local(X4P(TAST_SITE), now, 5) || memcmp(now, want, 5)) {
        pin_failed_rva = TAST_SITE;
        return 0;
    }
    tast_fn.target = (tast_out_fn)(void *)(X4P(TAST_PLAYER_TARGET));
    tast_fn.find = (tast_find_fn)(void *)(X4P(TAST_FIND));
    return 1;
}
static unsigned char *tast_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(TAST_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), TAST_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            const intptr_t d = (intptr_t)p - (intptr_t)(X4P(TAST_SITE) + 5);
            if (d > INT32_MIN + 0x10000 && d < INT32_MAX - 0x10000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* The trampoline and the site (CAS of the call). 0 refused, nothing written. */
static int tast_install(void) {
    if (tast_installed) {
        return 1;
    }
    if (!tast_page) {
        tast_page = tast_alloc_page();
    }
    if (!tast_page) {
        tast_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(tast_page, TAST_PAGE, PAGE_READWRITE, &old)) {
        tast_why = "page";
        return 0;
    }
    memset(tast_page, 0xcc, 64);
    tast_write_trampoline(tast_page);
    if (!VirtualProtect(tast_page, TAST_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        tast_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), tast_page, TAST_PAGE);
    unsigned char original[5];
    tast_original(original);
    const int32_t rel = (int32_t)((intptr_t)tast_page - (intptr_t)(X4P(TAST_SITE) + 5));
    tast_patched[0] = 0xe8;
    memcpy(tast_patched + 1, &rel, 4);
    tast_installed = 1; /* before the site: an update that reaches it already answers */
    if (!view_cas_bytes(TAST_SITE, original, tast_patched, 5)) {
        tast_installed = 0;
        tast_why = "site";
        return 0;
    }
    return 1;
}
static void tast_uninstall(void) {
    if (!tast_installed) {
        return;
    }
    tast_installed = 0; /* the rule answers X4's from here on */
    unsigned char original[5];
    tast_original(original);
    if (!view_cas_bytes(TAST_SITE, tast_patched, original, 5)) {
        tast_why = "restore";
    }
}
/* Every gate tick (core/gate.c, stop 239). */
static int tast_check(void) {
    if (!tast_installed) {
        return 1;
    }
    unsigned char now[5];
    if (read_local(X4P(TAST_SITE), now, 5) && !memcmp(now, tast_patched, 5)) {
        return 1;
    }
    if (!strcmp(tast_check_why, "-")) {
        tast_check_why = "site_lost";
    }
    return 0;
}

/* ---- Arming and status ---- */

/* gate.turret_assist(): before the snapshot load and the first admitted frame, on the UI thread; 1 armed. */
static int tast_arm(void) {
    if (tast_installed) {
        return stats.active != 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        tast_why = "late";
        return 0;
    }
    if (!tast_pins()) {
        tast_why = "pins";
        return 0;
    }
    if (!tast_install()) {
        return 0;
    }
    tast_armed = 1;
    return 1;
}
static int tast_status(char *out, size_t capacity) {
    int n = snprintf(out, capacity,
                     "installed=%d calls=%lld changed=%lld none=%lld why=%s check=%s slots=", tast_installed,
                     (long long)tast_calls, (long long)tast_changed, (long long)tast_none, tast_why,
                     tast_check_why);
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s%lld", k > 2 ? "/" : "", (long long)tast_answered[k]);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#else
#include "players/slots/turret_assist/rust.h"
#endif

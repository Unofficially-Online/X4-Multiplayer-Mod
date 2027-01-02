/* HUD events: X4's HUD scripts set up again for a player 2..N on its own screen.
 * X4 tells its HUD about weapon group changes, teleports and the active mission for player 1 only, so a
 * player 2..N's weapon panel showed player 1's guns and its mission panel player 1's mission.
 * The gate raises X4's own events in that client's presentation scope, so the scripts ask again for its ship.
 * Turn on: native_gate_hud_ship_refresh (weapons) and native_gate_missions_per_player (mission); both on.
 * Limits: presentation only, this client only; no Linux twin.
 * History: docs/native/history/hud_events.md */

#ifndef X4MP_RUST_HUD_EVENTS /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c; the Lua surface is presentation/ui/lua/hud_events_lua.h).
 *   hudev_raise(kind)              gate.hud_event: the UI replay's HUD watch, slot 2..N's client (UI thread),
 *                                  1 weaponGroupChanged, 2 teleportSucceeded, 6 the radar made anew (player 1's
 *                                  client too; slot 2..N's inside its presentation scope: the ship the player of
 *                                  that scope sits in is the one the radar hangs in)
 *   hudev_mission()                gate.hud_mission: the probe, at the window's start, a joiner's handover,
 *                                  on every client at one tick
 *   hudev_status(out, capacity)    gate.hud_event_status: the probe's HUD_MISSION line */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_hud_ship_refresh      default on: the weapon and ship events
 *   native_gate_missions_per_player   default on: the active mission's events */

#include "presentation/ui/hud_events/types.h"

/* ---- The state (UI thread) ---- */

static int hudev_checked, hudev_ok;
static const char *hudev_why = "-";
static uint64_t hudev_raised[HUDEV_KINDS], hudev_refused;
static int (*hudev_own_slot_test)(void); /* tests: this client's own slot */
static void *(*hudev_controller_test)(void); /* tests: the UI's controller */

/* ---- Pins and the UI controller ---- */

static int hudev_pins(void) {
    if (!hudev_checked) {
        hudev_checked = 1;
        hudev_ok = image != NULL;
        for (unsigned i = 0; hudev_ok && i < HUDEV_PIN_COUNT; i++) {
            hudev_ok = hash_ok(X4P(hudev_pins_list[i].rva), hudev_pins_list[i].size, hudev_pins_list[i].sha);
        }
    }
    return hudev_ok;
}
/* The UI's controller, if it is X4's class with X4's raise in its slot. */
static void *hudev_controller(void) {
    unsigned char *ui = NULL, *cell = NULL, *controller = NULL, *vtable = NULL;
    void *raise = NULL;
    if (hudev_controller_test) {
        controller = hudev_controller_test();
    } else if (!read_local(X4P(HUDEV_UI), &ui, 8) || !ui || !read_local(ui + HUDEV_UI_CELL, &cell, 8) ||
               !cell || !read_local(cell, &controller, 8)) {
        return NULL;
    }
    if (!controller || !read_local(controller, &vtable, 8) || vtable != X4P(HUDEV_VTABLE) ||
        !read_local(vtable + HUDEV_RAISE_SLOT, &raise, 8) || raise != (void *)X4P(HUDEV_RAISE)) {
        return NULL;
    }
    return controller;
}

/* ---- Weapon and ship events ---- */

static int hudev_refuse(const char *why) {
    hudev_why = why;
    ++hudev_refused;
    return 0;
}
/* X4's own radar option without its setting: off, then on. X4 has one radar; its HUD script takes it away at off and
 * makes it in the cockpit the player sits in at on. 0: the class is not the one read, or a fault. */
static int hudev_radar(unsigned char *controller) {
    unsigned char *vtable = NULL;
    void *tell = NULL;
    if (!read_local(controller, &vtable, 8) || !read_local(vtable + HUDEV_RADAR_SLOT, &tell, 8) ||
        tell != (void *)X4P(HUDEV_RADAR_TELL)) {
        return hudev_refuse("radar");
    }
    __try {
        ((hudev_radar_fn)tell)(controller, 0);
        ((hudev_radar_fn)tell)(controller, 1);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        hudev_ok = 0;
        return hudev_refuse("fault");
    }
    ++hudev_raised[HUDEV_RADAR];
    hudev_why = "-";
    return 1;
}
/* 1: the event is in the UI's queue. */
static int hudev_raise(int kind) {
    const int own = hudev_own_slot_test ? hudev_own_slot_test() : (int)stats.slot;
    if (kind <= 0 || kind >= HUDEV_KINDS) {
        return hudev_refuse("kind");
    }
    const int least = kind == HUDEV_RADAR ? 1 : 2;
    if (own < least || own > (int)PILOT_SLOTS) {
        return hudev_refuse("slot");
    }
    if (GetCurrentThreadId() != ui_thread) {
        return hudev_refuse("thread");
    }
    if (!hudev_pins()) {
        return hudev_refuse("pins");
    }
    void *controller = hudev_controller();
    if (!controller) {
        return hudev_refuse("controller");
    }
    if (kind == HUDEV_RADAR) {
        return hudev_radar(controller);
    }
    const hudev_view name = {hudev_names[kind], strlen(hudev_names[kind])};
    unsigned char queued = 0;
    __try {
        queued = ((hudev_raise_fn)(void *)X4P(HUDEV_RAISE))(controller, &name, 1);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        hudev_ok = 0;
        return hudev_refuse("fault");
    }
    if (!queued) {
        return hudev_refuse("ui"); /* X4's UI takes no events now (loading) */
    }
    ++hudev_raised[kind];
    hudev_why = "-";
    return 1;
}

/* ---- The active mission ---- */

static const hudev_mission_fns *hudev_mission_test; /* tests: X4's functions, the manager and the scope */
static int hudev_mission_checked, hudev_mission_ok;
static uint64_t hudev_missions, hudev_mission_shown;
static unsigned char *hudev_mission_manager(void) {
    return uimis_manager(UIMIS_MISSION_MANAGER);
}
static int hudev_mission_pins(void) {
    if (!hudev_mission_checked) {
        hudev_mission_checked = 1;
        hudev_mission_ok = image != NULL;
        for (unsigned i = 0; hudev_mission_ok && i < HUDEV_MISSION_PIN_COUNT; i++) {
            hudev_mission_ok = hash_ok(X4P(hudev_mission_pins_list[i].rva), hudev_mission_pins_list[i].size,
                                       hudev_mission_pins_list[i].sha);
        }
        void *type = NULL;
        if (hudev_mission_ok) {
            hudev_mission_ok =
                    read_local(X4P(HUDEV_HINT) + 8, &type, 8) && type == (void *)X4P(HUDEV_HINT_TYPE);
        }
    }
    return hudev_mission_ok;
}
/* 1: both events were posted. */
static int hudev_mission(void) {
    if (GetCurrentThreadId() != ui_thread) {
        return hudev_refuse("thread");
    }
    if (!hudev_mission_pins()) {
        return hudev_refuse("mission_pins");
    }
    const int own = hudev_own_slot_test ? hudev_own_slot_test() : (int)stats.slot;
    const hudev_mission_fns x4 = {
            (void (*)(void *, unsigned char, unsigned char))(void *)X4P(HUDEV_INFO),
            (void *(*)(size_t, uintptr_t, uintptr_t, uintptr_t, unsigned))(void *)X4P(HUDEV_ALLOCATE),
            (void (*)(void *, void *, double, unsigned char))(void *)X4P(HUDEV_POST),
            pnat_time_tls,
            hudev_mission_manager,
            pres_enter,
            pres_leave};
    const hudev_mission_fns *const f = hudev_mission_test ? hudev_mission_test : &x4;
    unsigned char *const m = f->manager();
    double now = 0;
    if (!m || !f->now(&now)) {
        return hudev_refuse("manager");
    }
    if (pstk_scope_slot || pres_open) {
        return hudev_refuse("scope");
    }
    const int scoped = own >= 2 && own <= (int)PILOT_SLOTS && f->enter();
    if (own >= 2 && !scoped) {
        return hudev_refuse("present"); /* not presenting its slot: X4's own mission would be shown again */
    }
    uint64_t id = 0, word = 0, *rng = pres_rng_hold(&word);
    int fault = 0, posted = 0;
    __try {
        (void)sample_read(m + MPP_MGR_ACTIVE, &id, 8);
        f->info(m, 0, 0);
        unsigned char *event = f->allocate(HUDEV_HINT_SIZE, 0, 0, 0, 16u);
        if (event) {
            void *vtable = X4P(HUDEV_HINT);
            memset(event, 0, HUDEV_HINT_SIZE);
            memcpy(event, &vtable, 8);
            memcpy(event + HUDEV_HINT_MISSION, &id, 8);
            f->post(m, event, now, 1);
            posted = 1;
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    pres_rng_back(rng, word);
    if (scoped) {
        f->leave();
    }
    if (fault) {
        hudev_mission_ok = 0;
        return hudev_refuse("mission_fault");
    }
    if (!posted) {
        return hudev_refuse("allocate");
    }
    ++hudev_missions;
    hudev_mission_shown = id;
    hudev_why = "-";
    return 1;
}

/* ---- Status ---- */

static int hudev_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_u64(&row, "weapons", hudev_raised[HUDEV_WEAPONS]);
    status_u64(&row, "ship", hudev_raised[HUDEV_SHIP]);
    status_u64(&row, "radar", hudev_raised[HUDEV_RADAR]);
    status_key(&row, "mission");
    status_append_u64(&row, hudev_missions);
    status_append_text(&row, ":");
    status_append_hex_u64(&row, hudev_mission_shown);
    status_u64(&row, "refused", hudev_refused);
    status_text(&row, "why", hudev_why);
    return status_end(&row);
}
#else
#include "presentation/ui/hud_events/rust.h"
#endif
#include "presentation/ui/hud_events/c_kept_news.h" /* another player's objective is no news here */

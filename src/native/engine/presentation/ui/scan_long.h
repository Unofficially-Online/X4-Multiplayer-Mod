/* Scan long: the long-range scan works for every player, the same on every client.
 * X4 charges it in player 1's per-frame update from fire states a session never hands it: nobody could scan.
 * Each slot's replay of the tick charges and sends it from the recorded secondary trigger, by X4's own rule,
 * and each client's screen shows its own player's charge at the drawn frame's time.
 * Turn on: native_gate_scan_long (on in every session; needs the stock slots and the replay's travel family).
 * Limits: no charge sound.
 * History: docs/native/history/scan_long.md */

#ifndef X4MP_RUST_SCAN_LONG /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The mode: the scan mode's action is replayed for every slot, and the travel adapter accepts it.
 * The charge: the record's secondary trigger goes down in the mode; its start is the press's capture time,
 * and its duration lies between X4's bounds, chosen by the tick and the slot. The send: the trigger goes up,
 * and the power at the release's capture time is what that player's screen showed. A slot's mode launches no
 * missiles. */

/* Entry points (callers in core/gate.c unless named; the Lua surface is presentation/ui/lua/scan_long_lua.h).
 *   scl_arm()                          gate.scan_long(1): after the stock slots and the UI replay
 *   scl_frame_slot(k, now)             players/input/pilot_native.h (slot 1), pilot_slots.h (slot k)
 *   scl_mode_on(slot)                  players/slots/pilot_fire.h, pilot_bomb.h: no missiles in the mode
 *   scl_may_start(player)              presentation/ui/replay/ui_replay.h: the travel adapter
 *   scl_present_enter / _leave         players/slots/pilot_present.h: client k's presentation scope
 *   scl_ring_enter / _leave            presentation/render/render_rng.h: around slot 10 on client 1
 *   scl_look(out, capacity, k, now)    gate.scan_long_look: the UI replay's scripted op 'lrs_look'
 *   scl_stop()                         at the stop
 *   scl_status(out, capacity)          gate.scan_long_status: SCAN_LONG and SCAN_LONG_ARMED
 * scl_armed and three prototypes are declared in players/input/pilot_stock.h, for modules included before. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_scan_long   default on; needs the stock slots, pilot fire and the replay's travel and
 *                           missiles families. No stop reason of its own. */

/* Parts: scan_long/types.h (X4's numbers, the pins, the slot record, X4's functions; C in both builds). */
#include "presentation/ui/scan_long/types.h"

/* ---- State (main thread; the ring's counters on the frame thread, interlocked) ---- */

static scl_slot_t scl_slots[PILOT_SLOTS];
static scl_fns scl_fn;
static int scl_pins_checked;
static uint64_t scl_starts, scl_sends, scl_lost, scl_cancelled, scl_refused, scl_no_resource, scl_last_tick;
static uint64_t scl_sound_starts, scl_sound_voices, scl_sound_stops, scl_sound_none;
static float scl_last_power;
static double
rdisp_display_offset(void); /* presentation/render/render_display.h: the frame's display offset in steps */
static double (*scl_offset_test)(void); /* tests */
static volatile LONG64 scl_ring_frames, scl_ring_moved, scl_ring_still, scl_ring_back, scl_ring_step_moved,
        scl_ring_step_still, scl_ring_step_back;
static float scl_ring_last = -1.0f, scl_ring_step_last = -1.0f;
static const char *scl_why = "-";
static int scl_pins(void) {
    if (!scl_pins_checked) {
        const double full = SCL_FULL;
        double image_full = 0;
        int ok = hash_ok(X4P(SCL_CAN), SCL_CAN_PIN, SCL_CAN_SHA) &&
                 hash_ok(X4P(SCL_SEND), SCL_SEND_PIN, SCL_SEND_SHA) &&
                 hash_ok(X4P(SCL_CHARGE), SCL_CHARGE_PIN, SCL_CHARGE_SHA) && /* the charge's start, as read */
                 hash_ok(X4P(SCL_POWER_SITE), SCL_POWER_SITE_PIN,
                         SCL_POWER_SITE_SHA) && /* the per-frame power */
                 read_local(X4P(SCL_FULL_GLOBAL), &image_full, 8) &&
                 image_full == full;
        scl_pins_checked = ok ? 1 : -1;
    }
    return scl_pins_checked == 1;
}
/* X4's five functions of the charge's sound are the ones read; else a scan stays silent, as before. */
static int scl_sound_pins(void) {
    const x4_function *const need[] = {&x4_pin_player_lrs_ship_scanner, &x4_pin_player_lrs_equipment_macro,
                                       &x4_fn_player_lrs_scanner_defaults, &x4_fn_player_lrs_charge_sound,
                                       &x4_fn_player_lrs_charge_sound_stop};
    for (unsigned i = 0; i < sizeof(need) / sizeof(need[0]); i++) {
        if (!hash_ok(X4P(need[i]->rva), need[i]->size, need[i]->sha900)) {
            return 0;
        }
    }
    return 1;
}
/* X4's own test for "this player can scan now" (in control of the ship it sits in, the ship's scanner). */
static int scl_may_start(unsigned char *player) {
    void *arg = NULL;
    if (!scl_armed || !player || !scl_fn.can || !read_local(X4B(pnat_base, SCL_CAN_ARG), &arg, 8)) {
        return 0;
    }
    return scl_fn.can(player, arg) != 0;
}
static int scl_mode_on(unsigned slot) {
    const unsigned char *player =
            scl_armed && slot >= 1 && slot <= PILOT_SLOTS ? uirep_slot_player(slot) : NULL;
    int activity = 0;
    return player && read_local(player + SCL_ACTIVITY, &activity, 4) && activity == SCL_SCAN;
}

/* ---- The charge's rule ---- */

/* The duration of a charge: between X4's bounds, by the tick and the slot (the same on every client). */
static float scl_duration(unsigned k, uint64_t tick) {
    unsigned char *settings = NULL;
    float low = 0, high = 0;
    if (!read_local(X4B(pnat_base, SCL_SETTINGS), &settings, 8) || !settings ||
        !read_local(settings + SCL_DURATION_MIN, &low, 4) ||
        !read_local(settings + SCL_DURATION_MAX, &high, 4) || !(low > 0.0f) || !(high >= low)) {
        return 0.0f;
    }
    uint64_t h = 0xcbf29ce484222325ULL;
    for (unsigned i = 0; i < 8; i++) {
        h ^= (tick >> (8 * i)) & 0xffu;
        h *= 0x100000001b3ULL;
    }
    h ^= k;
    h *= 0x100000001b3ULL;
    h ^= h >> 33;
    h *= 0xff51afd7ed558ccdULL;
    h ^= h >> 33;
    h *= 0xc4ceb9fe1a85ec53ULL;
    h ^= h >> 33; /* the slot reaches every bit */
    return low + (high - low) * (float)((h >> 40) & 0xffffffu) / 16777216.0f;
}
/* The session's input delay in game seconds: pilot_delay steps of this step's game time. */
static double scl_delay_test = -1.0; /* tests */
static double scl_delay(void) {
    if (scl_delay_test >= 0.0) {
        return scl_delay_test;
    }
    const double d = (double)pilot_delay * gate_step_dt();
    return isfinite(d) && d > 0.0 ? d : 0.0;
}
/* The power t seconds into a charge of that duration: ((t/duration)^2) up to the duration, 1 for the full
 * window after it, then lost (0, *lost set). */
static float scl_power_at(double t, float duration, double window, int *lost) {
    *lost = 0;
    if (!(duration > 0.0f) || !(t > 0.0)) {
        return 0.0f;
    }
    if (t <= (double)duration) {
        const float f = (float)t / duration;
        return f * f;
    }
    if (t <= (double)duration + window) {
        return 1.0f;
    }
    *lost = 1;
    return 0.0f;
}

/* ---- The charge's sound (scan_long/charge_sound.rs has the why) ---- */

static uint32_t scl_voice(const unsigned char *player) {
    uint32_t voice = 0;
    return read_local(player + SCL_VOICE, &voice, 4) ? voice : 0;
}
/* The sound of the scanner aboard the ship this player flies: X4's charge start, the same four steps. */
static unsigned char *scl_sound_of(const unsigned char *player) {
    void **at = NULL, **end = NULL, *ship = NULL, *scanner, *macro = NULL;
    unsigned char *holder = NULL, *defaults;
    if (!read_local(player + X4_OFF_PLAYER_CONTROLLED_OBJECTS, &at, 8) ||
        !read_local(player + X4_OFF_PLAYER_CONTROLLED_OBJECTS_END, &end, 8)) {
        return NULL;
    }
    for (; at < end && !ship; at++) {
        if (!read_local(at, &ship, 8)) {
            return NULL;
        }
    }
    if (!ship) {
        return NULL;
    }
    scanner = scl_fn.scanner(ship);
    if (scanner) {
        macro = scl_fn.equipment_macro(scanner);
    }
    if (!macro) {
        if (!read_local(X4B(pnat_base, SCL_DEFAULTS), &holder, 8) || !holder) {
            return NULL;
        }
        macro = holder + SCL_DEFAULT_SCANNER;
    }
    defaults = (unsigned char *)scl_fn.defaults(macro);
    return defaults ? defaults + SCL_SOUND : NULL;
}
static void scl_sound_begin(unsigned k, unsigned char *player) {
    if (!scl_fn.sound_start) {
        return;
    }
    unsigned char *sound = scl_sound_of(player); /* on every client alike */
    if (!sound) {
        ++scl_sound_none;
        return;
    }
    if (k != stats.slot) {
        return;
    }
    scl_fn.sound_start(player, sound);
    ++scl_sound_starts;
    if (scl_voice(player)) {
        ++scl_sound_voices;
    }
}
static void scl_sound_end(unsigned k, unsigned char *player) {
    if (scl_fn.sound_start && k == stats.slot && scl_voice(player)) {
        scl_fn.sound_stop(player);
        ++scl_sound_stops;
    }
}

/* ---- One slot per tick ---- */

/* One slot's step at its replay of the tick: slot 1 canonical, slot k inside its scope. */
static int scl_frame_slot(unsigned k, double now) {
    if (!scl_armed || k < 1 || k > PILOT_SLOTS) {
        return 1;
    }
    unsigned char *player = (unsigned char *)uirep_slot_player(k);
    scl_slot_t *s = &scl_slots[k - 1];
    if (!player) {
        s->charging = s->held = 0;
        return 1;
    }
    int activity = 0;
    void *resource = NULL;
    const int held = pstk_fire_tick[k - 1] == stats.issued && pstk_fire2_on[k - 1];
    const int mode = read_local(player + SCL_ACTIVITY, &activity, 4) && activity == SCL_SCAN;
    const int pressed = held && !s->held, released = !held && s->held;
    s->held = (unsigned char)held;
    if (!s->charging) {
        if (!pressed || !mode) {
            return 1;
        }
        if (!read_local(player + SCL_RESOURCE, &resource, 8) || !resource) {
            ++scl_no_resource;
            return 1;
        }
        if (!scl_may_start(player)) {
            ++scl_refused;
            return 1;
        }
        const float duration = scl_duration(k, stats.issued);
        if (!(duration > 0.0f)) {
            ++scl_refused;
            scl_why = "duration";
            return 1;
        }
        const double start = now - scl_delay(); /* the press's capture time: the input delay before now */
        s->charging = 1;
        s->start = start;
        s->duration = duration;
        player[SCL_CHARGING] = 1;
        if (k == 1) {
            memcpy(X4B(pnat_base, SCL_START), &start, 8);
            memcpy(X4B(pnat_base, SCL_DURATION), &duration, 4);
        }
        ++scl_starts;
        scl_last_tick = stats.issued;
        scl_sound_begin(k, player);
        return 1;
    }
    if (!mode) { /* the mode left while charging: the charge is gone, nothing is sent */
        const double none = -1.0;
        const float zero = 0.0f;
        s->charging = 0;
        player[SCL_CHARGING] = 0;
        memcpy(player + SCL_POWER, &zero, 4);
        if (k == 1) {
            memcpy(X4B(pnat_base, SCL_START), &none, 8);
        }
        ++scl_cancelled;
        scl_sound_end(k, player);
        return 1;
    }
    const double delay = scl_delay(), window = SCL_FULL + delay;
    float power = 0.0f;
    int lost = 0;
    if (s->start > -0.9999) { /* the power a release now decides: at its capture time */
        power = scl_power_at(now - delay - s->start, s->duration, window, &lost);
        if (lost) {
            s->start = -1.0;
            ++scl_lost;
        }
    }
    if (k >= 2) {
        memcpy(player + SCL_POWER, &power, 4); /* slot 1's own update draws from the two globals */
    } else if (s->start > -0.9999) {
        /* X4's update loses the charge SCL_FULL after its time; while the wider window lasts, the global
         * start moves along so X4 reads full as long as a release would decide full. */
        double held = s->start;
        const double t = now - s->start;
        if (t > (double)s->duration + SCL_FULL * 0.5 && t <= (double)s->duration + window) {
            held = now - (double)s->duration - SCL_FULL * 0.25;
        }
        memcpy(X4B(pnat_base, SCL_START), &held, 8);
    }
    if (released) {
        memcpy(player + SCL_POWER, &power, 4); /* the decided power (slot 1: not X4's last frame's) */
        memcpy(&scl_last_power, player + SCL_POWER, 4);
        s->charging = 0;
        ++scl_sends;
        scl_last_tick = stats.issued;
        scl_fn.send(player); /* clears +0x8a660 itself */
    }
    return 1;
}

/* ---- What the screen shows ---- */

/* Client k's presentation scope: the canonical player object shows slot k's charge for the length of the
 * scope; every byte comes back at its exit. now: the frame's game time. */
static unsigned char scl_present_saved_charging;
static float scl_present_saved_power, scl_present_saved_duration;
static double scl_present_saved_start;
static int scl_present_open;
static volatile LONG64 scl_presented;
/* The drawn frame's game time: the frame's step plus the render's display offset. */
static double scl_display_now(double now) {
    /* now: the drawing thread's game time, the step this frame's picture is of; the last simulated step's
     * would run ahead in a midstep frame. */
    const double offset = scl_offset_test ? scl_offset_test() : rdisp_display_offset();
    return now + (isfinite(offset) ? offset : 0.0) * gate_step_dt();
}
/* One drawn frame's ring (counted while a charge is between 0 and full): did it move on since the frame
 * before, by the display clock and by the step clock. */
static void scl_ring_count(float shown, float stepped) {
    if (!(shown > 0.0f && shown < 1.0f)) {
        scl_ring_last = scl_ring_step_last = -1.0f;
        return;
    }
    InterlockedIncrement64(&scl_ring_frames);
    if (scl_ring_last >= 0.0f) {
        InterlockedIncrement64(shown > scl_ring_last    ? &scl_ring_moved
                               : shown == scl_ring_last ? &scl_ring_still
                                                        : &scl_ring_back);
    }
    if (scl_ring_step_last >= 0.0f) {
        InterlockedIncrement64(stepped > scl_ring_step_last    ? &scl_ring_step_moved
                               : stepped == scl_ring_step_last ? &scl_ring_step_still
                                                               : &scl_ring_step_back);
    }
    scl_ring_last = shown;
    scl_ring_step_last = stepped;
}
static void scl_present_enter(unsigned char *p1, unsigned k, double now) {
    if (!scl_armed || scl_present_open || !p1 || k < 2 || k > PILOT_SLOTS || !pnat_base) {
        return;
    }
    const double step = now;
    now = scl_display_now(now);
    const scl_slot_t *s = &scl_slots[k - 1];
    scl_present_saved_charging = p1[SCL_CHARGING];
    memcpy(&scl_present_saved_power, p1 + SCL_POWER, 4);
    memcpy(&scl_present_saved_start, X4B(pnat_base, SCL_START), 8);
    memcpy(&scl_present_saved_duration, X4B(pnat_base, SCL_DURATION), 4);
    scl_present_open = 1;
    float power = 0.0f;
    int lost = 0;
    double start = -1.0;
    if (s->charging && s->start > -0.9999) {
        power = scl_power_at(now - s->start, s->duration, SCL_FULL + scl_delay(),
                             &lost); /* what a release now would decide */
        if (!lost) {
            start = s->start;
        }
        if (render_rng_in_slot) {
            int l2 = 0;
            scl_ring_count(power, scl_power_at(step - s->start, s->duration, SCL_FULL + scl_delay(), &l2));
        }
    }
    p1[SCL_CHARGING] = s->charging;
    memcpy(p1 + SCL_POWER, &power, 4);
    memcpy(X4B(pnat_base, SCL_START), &start, 8);
    memcpy(X4B(pnat_base, SCL_DURATION), &s->duration, 4);
    if (s->charging) {
        InterlockedIncrement64(&scl_presented);
    }
}
/* Slot 1's ring on client 1 for one slot 10 call: the canonical player's power at the frame's display time,
 * X4's own value back after the call. 1 when written. */
static float scl_ring_saved;
static int scl_ring_enter(void) {
    if (!scl_armed || stats.slot != 1 || !pnat_base) {
        return 0;
    }
    const scl_slot_t *s = &scl_slots[0];
    unsigned char *p1 = (unsigned char *)uirep_slot_player(1);
    double step = 0;
    if (!p1 || !s->charging || !(s->start > -0.9999) || !p1[SCL_CHARGING] || !pnat_fn.time ||
        !pnat_fn.time(&step)) {
        return 0;
    }
    int lost = 0, l2 = 0;
    const double window = SCL_FULL + scl_delay();
    const float power = scl_power_at(scl_display_now(step) - s->start, s->duration, window, &lost);
    if (lost) {
        return 0;
    }
    memcpy(&scl_ring_saved, p1 + SCL_POWER, 4);
    memcpy(p1 + SCL_POWER, &power, 4);
    scl_ring_count(power, scl_power_at(step - s->start, s->duration, window, &l2));
    return 1;
}
static void scl_ring_leave(int entered) {
    unsigned char *p1 = entered ? (unsigned char *)uirep_slot_player(1) : NULL;
    if (p1) {
        memcpy(p1 + SCL_POWER, &scl_ring_saved, 4);
    }
}
static void scl_present_leave(unsigned char *p1) {
    if (!scl_present_open) {
        return;
    }
    scl_present_open = 0;
    p1[SCL_CHARGING] = scl_present_saved_charging;
    memcpy(p1 + SCL_POWER, &scl_present_saved_power, 4);
    memcpy(X4B(pnat_base, SCL_START), &scl_present_saved_start, 8);
    memcpy(X4B(pnat_base, SCL_DURATION), &scl_present_saved_duration, 4);
}
/* What this client's player sees of its own charge now, for tests: charging, the power shown, and the power a
 * release captured now would decide. */
static int scl_look(char *out, size_t capacity, unsigned k, double now) {
    if (!scl_armed || k < 1 || k > PILOT_SLOTS) {
        status_row row = status_begin(out, capacity);
        status_word(&row, "lrs");
        status_int(&row, "armed", scl_armed);
        return status_length(&row);
    }
    const scl_slot_t *s = &scl_slots[k - 1];
    float shown = 0.0f, decided = 0.0f;
    int lost = 0;
    if (s->charging && s->start > -0.9999) {
        decided = scl_power_at(now - s->start, s->duration, SCL_FULL + scl_delay(), &lost);
    }
    if (k == 1) {
        const unsigned char *p1 = uirep_slot_player(1);
        if (p1) {
            memcpy(&shown, p1 + SCL_POWER, 4);
        }
    } else {
        shown = decided;
    }
    {
        status_row row = status_begin(out, capacity);
        status_word(&row, "lrs");
        status_int(&row, "charging", s->charging);
        status_fixed(&row, "shown", (double)shown, 4);
        status_fixed(&row, "decided", (double)decided, 4);
        status_fixed(&row, "t", s->charging && s->start > -0.9999 ? now - s->start : -1.0, 3);
        status_fixed(&row, "duration", s->duration, 3);
        status_fixed(&row, "window", SCL_FULL + scl_delay(), 3);
        const unsigned char *player = uirep_slot_player(k);
        status_int(&row, "voice", player && scl_voice(player) != 0);
        return status_length(&row);
    }
}

/* ---- Arming, stop, status ---- */

/* gate.scan_long(1): after the stock slots and the UI replay, before the first tick. */
static int scl_arm(void) {
    if (scl_armed) {
        return stats.active != 0; /* an identical re-arm after a loading-UI reload */
    }
    if (!stats.active || stats.issued || GetCurrentThreadId() != ui_thread) {
        scl_why = "late_or_thread";
        return 0;
    }
    if (!pnat_armed || pnat_mode != PNAT_MODE_STOCK || !uirep_armed ||
        !(uirep_families & UIREP_FAMILY_TRAVEL)) {
        scl_why = "needs_stock_and_travel";
        return 0;
    }
    if (!scl_pins()) {
        scl_why = "pins";
        return 0;
    }
    memset(scl_slots, 0, sizeof(scl_slots));
    scl_starts = scl_sends = scl_lost = scl_cancelled = scl_refused = scl_no_resource = scl_last_tick = 0;
    scl_sound_starts = scl_sound_voices = scl_sound_stops = scl_sound_none = 0;
    scl_last_power = 0.0f;
    scl_fn.can = (unsigned char (*)(void *, void *))(X4P(SCL_CAN));
    scl_fn.send = (void (*)(void *))(X4P(SCL_SEND));
    scl_fn.scanner = scl_fn.equipment_macro = scl_fn.defaults = NULL;
    scl_fn.sound_start = NULL;
    scl_fn.sound_stop = NULL;
    if (scl_sound_pins()) {
        scl_fn.scanner = (void *(*)(void *))(X4P(X4_RVA_PLAYER_LRS_SHIP_SCANNER));
        scl_fn.equipment_macro = (void *(*)(void *))(X4P(X4_RVA_PLAYER_LRS_EQUIPMENT_MACRO));
        scl_fn.defaults = (void *(*)(void *))(X4P(X4_RVA_PLAYER_LRS_SCANNER_DEFAULTS));
        scl_fn.sound_start = (void (*)(void *, void *))(X4P(X4_RVA_PLAYER_LRS_CHARGE_SOUND));
        scl_fn.sound_stop = (void (*)(void *))(X4P(X4_RVA_PLAYER_LRS_CHARGE_SOUND_STOP));
    }
    scl_armed = 1;
    scl_why = "-";
    return 1;
}
static void scl_stop(void) {
    scl_armed = 0;
    memset(scl_slots, 0, sizeof(scl_slots));
}
static int scl_status(char *out, size_t capacity) {
    char slots[PILOT_SLOTS * 48 + 2] = "-";
    int k = 0; /* a slot's text at its format's widest is 45 bytes; the append never passes the end */
    for (unsigned i = 0; i < PILOT_SLOTS && i < pilot_slot_count && (size_t)k + 48 <= sizeof(slots); i++) {
        k += snprintf(slots + k, sizeof(slots) - (size_t)k, "%s%u:%d%d%d", i ? "," : "", i + 1,
                      scl_mode_on(i + 1), scl_slots[i].held, scl_slots[i].charging);
    }
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", scl_armed);
    status_text(&row, "slots", slots);
    status_u64(&row, "starts", scl_starts);
    status_u64(&row, "sends", scl_sends);
    status_u64(&row, "lost", scl_lost);
    status_u64(&row, "cancelled", scl_cancelled);
    status_u64(&row, "refused", scl_refused);
    status_u64(&row, "no_resource", scl_no_resource);
    status_key(&row, "last");
    status_append_u64(&row, scl_last_tick);
    status_append_text(&row, "/");
    status_append_fixed(&row, scl_last_power, 4);
    status_text(&row, "why", scl_why);
    status_fixed(&row, "delay", scl_delay(), 3);
    status_i64(&row, "presented", scl_presented);
    status_key(&row, "ring");
    status_append_i64(&row, scl_ring_frames);
    status_append_text(&row, "/");
    status_append_i64(&row, scl_ring_moved);
    status_append_text(&row, "/");
    status_append_i64(&row, scl_ring_still);
    status_append_text(&row, "/");
    status_append_i64(&row, scl_ring_back);
    status_append_text(&row, "|");
    status_append_i64(&row, scl_ring_step_moved);
    status_append_text(&row, "/");
    status_append_i64(&row, scl_ring_step_still);
    status_key(&row, "sound");
    if (scl_fn.sound_start) {
        status_append_u64(&row, scl_sound_starts);
        status_append_text(&row, "/");
        status_append_u64(&row, scl_sound_voices);
        status_append_text(&row, "/");
        status_append_u64(&row, scl_sound_stops);
        status_append_text(&row, "/");
        status_append_u64(&row, scl_sound_none);
    } else {
        status_append_text(&row, "-");
    }
    return status_end(&row);
}
#else
#include "presentation/ui/scan_long/rust.h"
#endif

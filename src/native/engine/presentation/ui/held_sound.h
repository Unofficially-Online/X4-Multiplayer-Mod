/* A world that stands is quiet (native_gate_held_sound; docs/native/history/held_sound.md).
 * While all wait (a friend joins, a Resync, a save on its way), no step comes, but X4's engines, stations and alarms went on
 * sounding: X4 stops them in its own pause only. Here the volume of all sound goes to 0 when no step has come for
 * HSOUND_STILL_MS, and back to X4's own value from the first step on. At the start of a session the world stands as well.
 * This PC's ears only: no step knows of it, and the player's volumes in X4's settings are never written.
 * X4's own mute of a window that is not the active one keeps its meaning: the value X4 will give back is kept right. */
#ifndef X4MP_HELD_SOUND_H
#define X4MP_HELD_SOUND_H
/* Entry points:
 *   hsound_configure(on)            gate.held_sound: before the start
 *   hsound_arm(), hsound_restore()  with the left window's (presentation/render/minimize.h): a thread of its own, which
 *                                   waits for nobody; the restore ends it and gives X4's value back
 *   hsound_look(rule, ...)          that thread, every HSOUND_LOOK_MS; the module's test
 *   hsound_status(out, capacity)    gate.held_sound_status */
#include "x4/sound.h"

#define HSOUND_LOOK_MS 30u
#define HSOUND_STILL_MS 700u /* so long without a step: the world stands */
#define HSOUND_SETTLE_MS 10000u /* the first steps behind a stand come late: so long after the first of them ... */
#define HSOUND_STILL_BACK_MS 3000u /* ... the world stands only after this, or the sound would go up and down */
#define HSOUND_DOWN_MS 300.0f /* from full to quiet, and back */
#define HSOUND_UP_MS 800.0f
#define HSOUND_WATCH_MS 1000u /* so long behind the way back X4's value is looked after */

typedef struct {
    int on, installed;
    sound_get_fn get;
    sound_set_fn set;
    int ours; /* the value is ours now, X4's is in `base` */
    float base, level; /* level: 0 quiet .. 1 as X4 has it */
    int stepped, muted, wrote; /* a step came; X4's own mute; our value went out since that */
    uint64_t step, moved, last, full; /* the last step seen; when it came, the last look, when the level was full again */
    uint64_t woke; /* the first step behind the last quiet */
    uint64_t holds, backs, given; /* quiet reached; full again by steps; X4's value given back by a session's end */
    uint64_t kept, strange; /* X4's kept value put right; a value not to be had */
    uint64_t first_step, last_step, longest_ms;
} hsound_rule;
static hsound_rule hsound = {.level = 1.0f};
static const char *hsound_why = "off";
static HANDLE hsound_thread, hsound_stop;

/* X4's value, taken before the first change of ours. */
static int hsound_take(hsound_rule *r, const sound_state *x4) {
    float now = -1.0f;
    if (r->muted) {
        now = x4->kept;
    } else {
        r->get(SOUND_GAIN, &now);
    }
    if (!(now > 0.0f && now <= 16.0f)) { /* X4 is muting it at this moment, or there is no listener */
        ++r->strange;
        return 0;
    }
    r->base = now;
    r->ours = 1;
    return 1;
}
/* The value goes where X4 will look for it: into its keeping while it has muted the listener itself, else to OpenAL. */
static void hsound_put(hsound_rule *r, unsigned char *manager, const sound_state *x4, float value) {
    if (r->muted) {
        if (x4->kept != r->base) {
            memcpy(manager + SOUND_MANAGER_KEPT, &r->base, 4);
            ++r->kept;
        }
        if (r->wrote) { /* our last value may have come behind X4's 0 */
            r->set(SOUND_GAIN, 0.0f);
            r->wrote = 0;
        }
        return;
    }
    r->set(SOUND_GAIN, value);
    r->wrote = 1;
}
static void hsound_look(hsound_rule *r, unsigned char *manager, const sound_state *x4, uint64_t step, uint64_t now) {
    const float gone = (float)(now - r->last);
    r->last = now;
    if (step != r->step) {
        r->longest_ms = r->stepped && now - r->moved > r->longest_ms ? now - r->moved : r->longest_ms;
        r->step = step;
        r->moved = now;
        r->stepped = 1;
        r->woke = r->level == 0.0f ? now : r->woke;
    }
    const uint64_t still = r->woke && now - r->woke < HSOUND_SETTLE_MS ? HSOUND_STILL_BACK_MS : HSOUND_STILL_MS;
    const int stands = !r->stepped || now - r->moved >= still;
    if (!manager || (!stands && !r->ours)) {
        return;
    }
    r->muted = x4->muted;
    if (!r->ours && !hsound_take(r, x4)) {
        return;
    }
    const float was = r->level;
    r->level += stands ? -gone / HSOUND_DOWN_MS : gone / HSOUND_UP_MS;
    r->level = r->level < 0.0f ? 0.0f : r->level > 1.0f ? 1.0f : r->level;
    if (was > 0.0f && r->level == 0.0f) {
        ++r->holds;
        r->first_step = step;
    }
    if (was < 1.0f && r->level == 1.0f) {
        ++r->backs;
        r->last_step = step;
        r->full = now;
    }
    /* let go in a look that writes nothing: X4 may take its mute back right behind a 0 of ours */
    if (r->level == 1.0f && now - r->full >= HSOUND_WATCH_MS && !(r->muted && r->wrote)) {
        r->ours = 0;
        return;
    }
    hsound_put(r, manager, x4, r->base * r->level);
}
static DWORD WINAPI hsound_main(LPVOID unused) {
    (void)unused;
    while (WaitForSingleObject(hsound_stop, HSOUND_LOOK_MS) == WAIT_TIMEOUT) {
        sound_state x4 = {0};
        unsigned char *manager = sound_manager(&x4);
        hsound_look(&hsound, manager, &x4, stats.completed, GetTickCount64());
    }
    return 0;
}
static int hsound_configure(double on) {
    if (on != 0.0 && on != 1.0) {
        return 0;
    }
    if (hsound.installed) {
        return hsound.on == (int)on; /* X4's UI is loaded anew while the gate runs: the same again is right */
    }
    hsound.on = (int)on;
    return 1;
}
/* Never refuses the start: without it the sounds go on as before, and the row says why. */
static void hsound_arm(void) {
    if (hsound.installed || !hsound.on) {
        return;
    }
    hsound = (hsound_rule){.on = 1, .level = 1.0f, .step = stats.completed, .last = GetTickCount64()};
    if (!sound_pins(&hsound.get, &hsound.set)) {
        hsound_why = "pins";
        return;
    }
    hsound_stop = CreateEventW(NULL, TRUE, FALSE, NULL);
    hsound_thread = hsound_stop ? CreateThread(NULL, 0, hsound_main, NULL, 0, NULL) : NULL;
    if (!hsound_thread) {
        if (hsound_stop) {
            CloseHandle(hsound_stop);
        }
        hsound_stop = NULL;
        hsound_why = "thread";
        return;
    }
    hsound.installed = 1;
    hsound_why = "on";
}
/* The thread ends (it waits for nobody), then X4's own value is back whatever the world does. */
static void hsound_restore(void) {
    if (!hsound.installed) {
        return;
    }
    SetEvent(hsound_stop);
    if (WaitForSingleObject(hsound_thread, 5000) != WAIT_OBJECT_0) {
        hsound_why = "stop_timeout"; /* its event and its state stay: it ends at its next look */
        return;
    }
    CloseHandle(hsound_thread);
    CloseHandle(hsound_stop);
    hsound_thread = hsound_stop = NULL;
    sound_state x4 = {0};
    unsigned char *manager = sound_manager(&x4);
    if (hsound.ours && manager) {
        hsound.muted = x4.muted;
        hsound_put(&hsound, manager, &x4, hsound.base);
        ++hsound.given;
    }
    hsound.installed = hsound.ours = 0;
    hsound.level = 1.0f;
    hsound_why = "ended";
}
static int hsound_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_key(&row, "state");
    status_append_text(&row, hsound_why);
    status_u64(&row, "percent", (uint64_t)(hsound.level * 100.0f));
    status_u64(&row, "held", hsound.holds);
    status_u64(&row, "back", hsound.backs);
    status_u64(&row, "given", hsound.given);
    status_u64(&row, "muted", (uint64_t)hsound.muted);
    status_u64(&row, "kept", hsound.kept);
    status_u64(&row, "strange", hsound.strange);
    status_u64(&row, "first_step", hsound.first_step);
    status_u64(&row, "last_step", hsound.last_step);
    status_u64(&row, "longest_ms", hsound.longest_ms);
    return status_end(&row);
}
#endif

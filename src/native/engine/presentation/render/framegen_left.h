/* Frame generation rests while the window is left (native_gate_framegen_left; docs/native/history/framegen_left.md).
 * X4 alone draws nothing while minimized, or in full screen without the focus; ours goes on (minimize.h), and AMD's frame
 * generation then made pictures for a window that is not there: three players' X4 ended inside the graphics driver so.
 * X4's own byte "not in this picture" is kept at a level, looked at before every frame: 1 while the window is left and for
 * FRAMEGEN_BACK frames after the return, when X4 has made its images anew; else 0. Nothing in X4 writes it; no step knows it.
 * A session that ends while the window is away (a Resync: the same X4, a new copy of this library) leaves it at 1, for X4
 * draws on through the loading; the next copy brings it right. It lives in this X4 only.
 * Limit: X4 tells AMD's part with a picture of the world only; a loading screen begun before the loss keeps what was told. */
#ifndef X4MP_FRAMEGEN_LEFT_H
#define X4MP_FRAMEGEN_LEFT_H
/* Entry points:
 *   framegen_configure(on)               gate.framegen_left: before the start
 *   framegen_arm(), framegen_restore()   with the left window's (minimize.h): without that X4 draws nothing there
 *   framegen_frame()                     gate_original_once (core/gate/frame.h; Rust: gate/steps_run.rs), right before
 *                                        X4's frame: X4's main thread, no picture begun
 *   framegen_status(out, capacity)       gate.framegen_left_status */
#include "x4/graphics/framegen.h"

#define FRAMEGEN_BACK 60u /* so many frames after the return: X4 has made its images anew by then */

typedef struct {
    int on, installed;
    unsigned back; /* frames still to wait after the return */
    int left, held; /* the window and the byte, last looked at */
    uint64_t lefts, backs, holds, gives; /* times left, back; byte set, given back */
    uint64_t frames, made, unheard; /* frames with it; of these with frame generation in use, and AMD's part not told yet */
    uint64_t first_step, last_step; /* the last time: left, and back */
} framegen_rule;
static framegen_rule framegen = {.on = 0};
static const char *framegen_why = "off";

/* What the byte shall be in this frame. */
static int framegen_wanted(framegen_rule *r, int left, uint64_t step) {
    if (left != r->left) {
        r->left = left;
        ++*(left ? &r->lefts : &r->backs);
        *(left ? &r->first_step : &r->last_step) = step;
    }
    if (left) {
        r->back = FRAMEGEN_BACK;
    } else if (r->back) {
        --r->back;
    }
    return left || r->back != 0;
}
/* The byte in X4's object as it is now (0: none yet, or X4 makes it anew). */
static void framegen_hold(framegen_rule *r, unsigned char *object, int wanted) {
    r->held = object && wanted;
    if (!object) {
        return;
    }
    if (!object[FRAMEGEN_OFF] != !wanted) {
        object[FRAMEGEN_OFF] = (unsigned char)wanted;
        ++*(wanted ? &r->holds : &r->gives);
    }
    if (wanted) {
        ++r->frames;
        r->made += object[FRAMEGEN_ON] == 1;
        r->unheard += object[FRAMEGEN_ON] == 1 && object[FRAMEGEN_HEARD];
    }
}
static void framegen_frame(void) {
    if (!framegen.installed) {
        return;
    }
    const int wanted = framegen_wanted(&framegen, framegen_window_left(), stats.completed);
    framegen_hold(&framegen, framegen_object(), wanted);
}
static int framegen_configure(double on) {
    if (on != 0.0 && on != 1.0) {
        return 0;
    }
    if (framegen.installed) {
        return framegen.on == (int)on; /* X4's UI is loaded anew while the gate runs: the same again is right */
    }
    framegen.on = (int)on;
    return 1;
}
/* Never refuses the start: without it the game plays as before, and the row says why. */
static void framegen_arm(void) {
    if (framegen.installed || !framegen.on) {
        return;
    }
    framegen.installed = framegen_pins();
    framegen_why = framegen.installed ? "on" : "pins";
    if (framegen.installed) { /* the session before ended behind a left window: that return may be a moment ago */
        const unsigned char *object = framegen_object();
        framegen.back = object && object[FRAMEGEN_OFF] ? FRAMEGEN_BACK : 0;
    }
}
static void framegen_restore(void) {
    if (!framegen.installed) {
        return;
    }
    if (!framegen_window_left()) {
        framegen_hold(&framegen, framegen_object(), 0);
    }
    framegen.installed = framegen.left = 0;
    framegen.back = 0;
    framegen_why = "ended";
}
static int framegen_status(char *out, size_t capacity) {
    const unsigned char *object = framegen.installed ? framegen_object() : 0;
    uint32_t size[2] = {0};
    if (object) {
        memcpy(size, object + FRAMEGEN_WIDTH, sizeof(size));
    }
    status_row row = status_begin(out, capacity);
    status_key(&row, "state");
    status_append_text(&row, framegen_why);
    status_u64(&row, "generation", object ? object[FRAMEGEN_ON] : 0);
    status_u64(&row, "left", (uint64_t)framegen.left);
    status_u64(&row, "held", (uint64_t)framegen.held);
    status_u64(&row, "lefts", framegen.lefts);
    status_u64(&row, "backs", framegen.backs);
    status_u64(&row, "holds", framegen.holds);
    status_u64(&row, "gives", framegen.gives);
    status_u64(&row, "frames", framegen.frames);
    status_u64(&row, "made", framegen.made);
    status_u64(&row, "unheard", framegen.unheard);
    status_u64(&row, "first_step", framegen.first_step);
    status_u64(&row, "last_step", framegen.last_step);
    status_u64(&row, "width", size[0]);
    status_u64(&row, "height", size[1]);
    return status_end(&row);
}
#endif

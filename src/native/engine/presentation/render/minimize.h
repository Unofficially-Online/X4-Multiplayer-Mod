/* A participant whose window is minimized, or in full screen without the focus (Alt+Tab), must keep stepping. X4 does all it
 * did (window state, screen mode, mouse), only its suspend flag stays clear; every other suspension path and the way back are
 * intact. docs/native/history/window_left.md
 * A window nobody sees may get its images back seldom: presentation/render/picture_wait.h, taken and given back here.
 * No frame generation there: presentation/render/framegen_left.h, the same.
 * Quiet while the world stands: presentation/ui/held_sound.h, taken and given back here as well.
 * A video call opens when its caller is there: presentation/ui/call_open.h, likewise. */
#include "x4/graphics/minimize.h"
#include "presentation/render/framegen_left.h"
#include "presentation/ui/held_sound.h"
#include "presentation/ui/call_open.h"
static int minimize_installed; /* the two places of X4 are ours */
static int minimize_armed;     /* and what else belongs to a left window is there */
static unsigned minimize_found; /* times the window was left already when this went in */

static int minimize_owned(void) {
    return !minimize_installed || (!memcmp(minimize_site(), minimize_joined, sizeof(minimize_joined)) &&
                                   !memcmp(leave_site(), leave_joined, sizeof(leave_joined)));
}
/* The two places alone, as soon as the library is there (gate.left_window_early): between that and the arming X4 waits for the
 * others' common second, 23.6 s in one game, and a window left then would leave no frame to arm in. They hold no address of
 * ours, so a copy of the library whose session was called off before it began may leave them behind; the next one finds
 * them as it would make them and takes them over. */
static int minimize_early(void) {
    if (minimize_installed) {
        return minimize_owned();
    }
    minimize_installed = 1;
    if (!minimize_owned()) {
        minimize_installed = 0;
        if (!minimize_pins() || !leave_pins() ||
            !view_cas_bytes(MINIMIZE_SITE, minimize_original, minimize_joined, sizeof(minimize_joined))) {
            return 0;
        }
        if (!view_cas_bytes(LEAVE_SITE, leave_original, leave_joined, sizeof(leave_joined))) {
            view_cas_bytes(MINIMIZE_SITE, minimize_joined, minimize_original, sizeof(minimize_original));
            return 0;
        }
        minimize_installed = 1;
    }
    /* The window may be left already: X4 set its flags before these two places were ours, and behind the frame we are in it
     * starts no other until the player comes back, while the others play on (31 Dec, X4 minimized while its session was made
     * ready). So they are cleared, as if this had been here before. Nobody needs waking: while a frame runs X4's main loop
     * waits for its end and not for a message. MINIMIZE_HIDDEN stays, for X4's own way back asks for it. */
    volatile unsigned char *suspended = X4P(MINIMIZE_SUSPEND), *paused = X4P(MINIMIZE_PAUSED);
    minimize_found += *suspended != 0;
    *suspended = *paused = 0;
    picture_old_arm(); /* X4 may make its images anew from here on; never refuses */
    return 1;
}
static int minimize_arm(void) {
    if (minimize_armed) {
        return minimize_owned();
    }
    picture_arm(); /* never refuses: its row says why */
    hsound_arm(); /* the same */
    if (!minimize_early()) {
        return 0;
    }
    minimize_armed = 1;
    framegen_arm(); /* the same */
    return 1;
}
static int minimize_restore(void) {
    picture_restore();
    framegen_restore();
    hsound_restore();
    copen_restore();
    minimize_armed = 0;
    if (!minimize_installed) {
        return 1;
    }
    if (!minimize_owned() ||
        !view_cas_bytes(MINIMIZE_SITE, minimize_joined, minimize_original, sizeof(minimize_original)) ||
        !view_cas_bytes(LEAVE_SITE, leave_joined, leave_original, sizeof(leave_original))) {
        return 0;
    }
    minimize_installed = 0;
    return 1;
}

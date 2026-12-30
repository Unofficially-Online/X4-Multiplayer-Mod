/* A participant whose window is minimized, or in full screen without the focus (Alt+Tab), must keep stepping. X4 does all it
 * did (window state, screen mode, mouse), only its suspend flag stays clear; every other suspension path and the way back are
 * intact. docs/native/history/window_left.md
 * A window nobody sees may get its images back seldom: presentation/render/picture_wait.h, taken and given back here.
 * No frame generation there: presentation/render/framegen_left.h, the same. */
#include "x4/graphics/minimize.h"
#include "presentation/render/framegen_left.h"
static int minimize_installed;

static int minimize_owned(void) {
    return !minimize_installed || (!memcmp(minimize_site(), minimize_joined, sizeof(minimize_joined)) &&
                                   !memcmp(leave_site(), leave_joined, sizeof(leave_joined)));
}
static int minimize_arm(void) {
    if (minimize_installed) {
        return minimize_owned();
    }
    picture_arm(); /* never refuses: its row says why */
    if (!minimize_pins() || !leave_pins() ||
        !view_cas_bytes(MINIMIZE_SITE, minimize_original, minimize_joined, sizeof(minimize_joined))) {
        return 0;
    }
    if (!view_cas_bytes(LEAVE_SITE, leave_original, leave_joined, sizeof(leave_joined))) {
        view_cas_bytes(MINIMIZE_SITE, minimize_joined, minimize_original, sizeof(minimize_original));
        return 0;
    }
    minimize_installed = 1;
    framegen_arm(); /* the same */
    return 1;
}
static int minimize_restore(void) {
    picture_restore();
    framegen_restore();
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

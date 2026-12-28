/* Pilot foot, part: K3: mouse look without this process's device state. */

/* ---- K3: mouse look without this process's device state ---- */

/* X4's look step adds the bank's mouse look only when four values of this process allow it. With the module
 * live those tests are jumped over, so a replayed look turns the walker on every PC alike. The walker's own
 * client records a look value only while its own four values allow it. */
#include "players/on_foot/pilot_foot/c_kept.h" /* the look patch */
/* This process's four values as d7f2ed..d7f33e reads them: 1 = X4 would take a mouse look value now. */
static int pfoot_look_device(void) {
    unsigned char *input = pfoot_input(), *device = NULL, *flag_at = NULL, *holder = NULL, *inner = NULL;
    unsigned char on = 0, flag = 0, held = 0;
    void **vtable = NULL;
    volatile int ok = 0;
    if (!input || !read_local(input + 0x9053, &on, 1) || !on) {
        return 0;
    }
    if (!read_local(input + 0x64a0, &device, 8) || !device || !read_local(device, &vtable, 8) || !vtable) {
        return 0;
    }
    __try {
        ok = ((unsigned char (*)(void *))vtable[0x50 / 8])(device) != 0;
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        ok = 0;
    }
    if (!ok) {
        return 0;
    }
    if (!read_local(X4B(pnat_base, 0x6cf1578u), &flag_at, 8) || !flag_at || !read_local(flag_at, &flag, 1) ||
        !flag) {
        return 0;
    }
    if (!x4_builds[x4_build].steam) {
        return 1; /* GOG's X4 has no overlay to ask about, and its shop object ends before that byte */
    }
    if (!read_local(X4B(pnat_base, 0x6cf1568u), &holder, 8) || !holder) {
        return 0;
    }
    if (read_local(holder + 8, &inner, 8) && inner && (!read_local(inner + 0x197, &held, 1) || held)) {
        return 0;
    }
    return 1;
}
/* The capture of a look value on the walker's own client: 0 = this client's device would not take it. */
static int pfoot_look_record(void) {
    if (!pfoot_look_patched || pfoot_look_scripted || pfoot_look_device()) {
        return 1;
    }
    InterlockedIncrement64(&pfoot_look_held);
    return 0;
}

/* Both builds share the native setup and teardown sites and the selected controller. */
#include "x4/conversation_owner/mode_sites.h"
#ifndef X4MP_RUST_CONVERSATION_OWNER
/* The slot whose player the setup is for (0: X4's own, the universe's player). */
static unsigned cvo_mode_slot(void) {
    if (!cvo_armed) {
        return 0;
    }
    const unsigned next = cvo_waits.on ? cvo_waits_next(cvo_manager ? cvo_manager() : NULL) : CVO_WAIT_UNKNOWN;
    if (cvo_owner && !cvo_waits_over(next)) {
        return cvo_waits_hands(next) ? next : cvo_owner;
    }
    if (cvo_waits.on) {
        return next <= PILOT_SLOTS ? next : 0;
    }
    if (cvo_md_pending && stats.issued <= cvo_md_pending_tick + CVO_MD_PENDING) {
        return cvo_md_pending;
    }
    return 0;
}
static unsigned cvo_turn_owner(unsigned k, int entered, unsigned scope) {
    return entered || (k >= 2 && scope == k) ? k : 0;
}
#endif
#include "x4/conversation_owner/mode_hooks.h"
#ifndef X4MP_RUST_CONVERSATION_OWNER
/* Leave another slot's scope alone. Only a guest on the UI thread needs a scope. */
static int cvo_end_scope(unsigned k, unsigned scope, int ui) {
    if (!ui || k < 2 || k > PILOT_SLOTS) {
        return 0;
    }
    if (scope == k) {
        return 1;
    }
    return scope ? 3 : 2;
}
static void cvo_look_guard(void) {
    if (!cvo_armed || !cvo_idle()) {
        return;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; ++k) {
        if (cvo_target_live(k)) {
            cvo_record_stale(k);
        }
    }
}
#endif
#include "x4/conversation_owner/end_hooks.h"

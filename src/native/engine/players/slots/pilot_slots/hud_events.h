/* Pilot slots, part: X4's flight control events reach this client's HUD for its own slot, not for slot 1.
 * Their state and the sites' numbers: hud_state.h. */

/* ---- The HUD's flight control events ---- */

static int phud_is_ui(unsigned which, void *listener) {
    void *vtable = NULL;
    return listener && pnat_base && read_local(listener, &vtable, 8) &&
           vtable == (void *)(X4B(pnat_base, (which ? PHUD_STARTED_UI : PHUD_STOPPED_UI)));
}
static int phud_call(unsigned which, void *listener, double now) {
    int fault = 0;
    __try {
        (*(phud_handler_fn **)listener)[which ? PHUD_STARTED_HANDLER : PHUD_STOPPED_HANDLER](listener, NULL,
                                                                                             now, NULL);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    InterlockedIncrement64(fault ? &phud_faults : &phud_delivered);
    phud_record_delivery(which);
    return !fault;
}
static void phud_dispatch(unsigned which, void *event, void *listener, void *source, double time) {
    if (pstk_capture_slot >= 2 && phud_is_ui(which, listener)) {
        unsigned i = 0, known = 0;
        uint64_t id = 0;
        for (; i < PHUD_LISTENERS; i++) {
            if (phud_listeners[which][i] == listener) {
                known = 1;
                break;
            }
        }
        for (i = 0; !known && i < PHUD_LISTENERS; i++) {
            if (!phud_listeners[which][i]) {
                phud_listeners[which][i] = listener;
                InterlockedIncrement64(&phud_seen);
                if (phud_state == (int)which) {
                    phud_call(which, listener, time); /* noted late: the state its slot is in */
                }
                break;
            }
        }
        /* the source as X4 hands it on: the canonical player, by object or by ID */
        if (pslot_p1 && (source == (void *)pslot_p1 ||
                         (read_local(pslot_p1 + 8, &id, 8) && id && source == (void *)(uintptr_t)id))) {
            InterlockedIncrement64(&phud_kept);
            return;
        }
    }
    phud_original[which](event, listener, source, time);
}
static void phud_started(void *event, void *listener, void *source, double time) {
    phud_dispatch(1, event, listener, source, time);
}
static void phud_stopped(void *event, void *listener, void *source, double time) {
    phud_dispatch(0, event, listener, source, time);
}
/* The noted listeners of one class get their own typed handler called; when none is noted (Player 1
 * never fired that class, or a UI reload dropped it), fall back to queuing the named Lua event on X4's
 * UI controller so Client 2+'s center HUD (crosshair, boost bar, speed/hull bars) never stalls. */
static void phud_deliver(unsigned which, double now) {
    if (!phud_installed) {
        return;
    }
    unsigned delivered = 0;
    for (unsigned i = 0; i < PHUD_LISTENERS; i++) {
        void *listener = phud_listeners[which][i];
        if (!listener) {
            continue;
        }
        if (!phud_is_ui(which, listener)) {
            phud_listeners[which][i] = NULL;
            continue;
        } /* gone (a UI reload) */
        if (phud_call(which, listener, now)) {
            ++delivered;
        }
    }
    if (delivered) {
        phud_fallback_clear();
    } else if (phud_fallback_raise(which)) {
        InterlockedIncrement64(&phud_delivered);
        phud_record_delivery(which);
    }
}
/* This client's own slot's replayed SPACE edge (pilot_stock): its HUD's listeners of that class. */
static void phud_edge(unsigned slot, unsigned char active, double now) {
    if (slot < 2 || slot != pstk_capture_slot) {
        return;
    }
    const unsigned which = active ? 1u : 0u;
    phud_state = (int)which;
    phud_deliver(which, now);
}
static int phud_install(void) {
    if (phud_installed) {
        return 1;
    }
    if (!pnat_base || !hash_ok(X4B(pnat_base, PHUD_STARTED_DISPATCH), PHUD_DISPATCH_SIZE, PHUD_STARTED_SHA) ||
        !hash_ok(X4B(pnat_base, PHUD_STOPPED_DISPATCH), PHUD_DISPATCH_SIZE, PHUD_STOPPED_SHA)) {
        return 0;
    }
    phud_original[1] = (phud_dispatch_fn)(X4B(pnat_base, PHUD_STARTED_DISPATCH));
    phud_original[0] = (phud_dispatch_fn)(X4B(pnat_base, PHUD_STOPPED_DISPATCH));
    memset(phud_listeners, 0, sizeof(phud_listeners));
    phud_state = -1;
    phud_fallback_clear();
    if (!pnat_swap8(X4B(pnat_base, PHUD_STARTED_EVENT) + PHUD_DISPATCH_SLOT, (void *)phud_original[1],
                    (void *)phud_started, 1)) {
        return 0;
    }
    if (!pnat_swap8(X4B(pnat_base, PHUD_STOPPED_EVENT) + PHUD_DISPATCH_SLOT, (void *)phud_original[0],
                    (void *)phud_stopped, 1)) {
        (void)pnat_swap8(X4B(pnat_base, PHUD_STARTED_EVENT) + PHUD_DISPATCH_SLOT, (void *)phud_started,
                         (void *)phud_original[1], 1);
        return 0;
    }
    phud_installed = 1;
    return 1;
}
static int phud_uninstall(void) {
    if (!phud_installed) {
        return 1;
    }
    if (!pnat_swap8(X4B(pnat_base, PHUD_STARTED_EVENT) + PHUD_DISPATCH_SLOT, (void *)phud_started,
                    (void *)phud_original[1], 1) ||
        !pnat_swap8(X4B(pnat_base, PHUD_STOPPED_EVENT) + PHUD_DISPATCH_SLOT, (void *)phud_stopped,
                    (void *)phud_original[0], 1)) {
        return 0;
    }
    phud_installed = 0;
    memset(phud_listeners, 0, sizeof(phud_listeners));
    phud_fallback_clear();
    return 1;
}

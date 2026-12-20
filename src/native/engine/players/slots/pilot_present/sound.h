/* Pilot present, part: X4's sound update in the scope, so client k hears from slot k's seat. */

/* ---- The sound update (native_gate_pilot_present_sound) ---- */

/* On client k X4's sound update (VBI slot 9) runs in the scope, after X4's own listener routine for its
 * player, so every voice is placed and occluded from slot k's seat. The sound manager's room is put back
 * after it. A scope that cannot be opened runs X4's update as it is (plain=). A fault ends presenting. */
static volatile LONG64 pres_sound_scopes, pres_sound_plain, pres_sound_listener, pres_sound_faults;
static int pres_sound_pins(void) {
    return hash_ok(X4P(PRES_SOUND_MOVE), PRES_SOUND_MOVE_SIZE, PRES_SOUND_MOVE_SHA) &&
           hash_ok(X4P(PRES_LISTENER), PRES_LISTENER_SIZE, PRES_LISTENER_SHA) &&
           *(void **)(X4P(PRES_SOUND_ENTRY)) == (void *)(X4P(PRES_SOUND_MOVE));
}
static void pres_sound_move(void *self) {
    void (*const original)(void *) = pres_sound_original;
    pres_before_sound();
    if (!pres_enter()) {
        InterlockedIncrement64(&pres_sound_plain);
        original(self);
        return;
    }
    InterlockedIncrement64(&pres_sound_scopes);
    unsigned char *manager = NULL, *room = NULL;
    volatile int have = 0;
    uint64_t word = 0, *volatile rng = NULL;
    if (pres_listener_fn && read_local(X4B(pnat_base, PRES_SOUND_MANAGER), &manager, 8) && manager &&
        read_local(manager + PRES_LISTENER_ROOM, &room, 8)) {
        have = 1;
    }
    __try {
        if (have) {
            rng = pres_rng_hold(&word);
            pres_listener_fn(pslot_p1, 0);
            pres_rng_back(rng, word);
            rng = NULL;
            InterlockedIncrement64(&pres_sound_listener);
        }
        original(self);
        if (have) {
            *(unsigned char *volatile *)(manager + PRES_LISTENER_ROOM) = room;
        }
        pres_leave();
    } __except (pres_fault_filter(GetExceptionInformation(), "sound")) {
        if (rng) {
            pres_rng_back(rng, word);
        }
        if (have) {
            *(unsigned char *volatile *)(manager + PRES_LISTENER_ROOM) = room;
        }
        InterlockedIncrement64(&pres_sound_faults);
        pres_fault_stop();
    }
}
/* The entry ours (pres_start, clients 2..N) and X4's again (pres_unhook); the tick check reads installed. */
static int pres_sound_install(void) {
    if (pres_sound_installed) {
        return 1;
    }
    if (!pres_sound_original || !pnat_swap8(X4B(pnat_base, PRES_SOUND_ENTRY), (void *)pres_sound_original,
                                            (void *)pres_sound_move, 1)) {
        return 0;
    }
    pres_sound_installed = 1;
    return 1;
}
static void pres_sound_uninstall(void) {
    if (!pres_sound_installed) {
        return;
    }
    pres_sound_installed = 0;
    if (!pnat_swap8(X4B(pnat_base, PRES_SOUND_ENTRY), (void *)pres_sound_move, (void *)pres_sound_original,
                    1)) {
        pres_sound_installed = 1; /* not ours: the check names it */
    }
}
static int pres_sound_intact(void) {
    return !pres_sound_installed ||
           *(void *volatile *)(X4B(pnat_base, PRES_SOUND_ENTRY)) == (void *)pres_sound_move;
}

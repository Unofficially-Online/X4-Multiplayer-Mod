/* UI compslot, part: a received UICS_OP event's check, and its apply on every client at one tick.
 * Slot 1 canonically, slot k in its scope. A click whose state changed by then is stale. */

/* ---- The apply ---- */

/* A received event: its length, its name and a class this build lets the slot use. */
static int uics_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n,
                         const char **why) {
    (void)op;
    if (!uics_armed || n < UIREP_REF + 1 + 4 + 1 + 1u || data[UIREP_REF + 5] < 1 ||
        data[UIREP_REF + 5] > UICS_NAME_MAX || n < UIREP_REF + 6u + data[UIREP_REF + 5]) {
        *why = "ui_compslot";
        return 0;
    }
    uint32_t klass = 0;
    for (unsigned i = 0; i < 4; i++) {
        klass |= (uint32_t)data[UIREP_REF + 1 + i] << (8 * i);
    }
    const unsigned at = UIREP_REF + 6u + data[UIREP_REF + 5]; /* a hack: the type's id follows the name */
    if (klass == UICS_CLASS_HACK
                ? (n < at + 2u || data[at] < 1 || data[at] > UICS_TYPE_MAX || n != at + 1u + data[at])
                : n != at) {
        *why = "ui_compslot";
        return 0;
    }
    if (!uics_verdict(slot, klass)) {
        *why = "ui_compslot_class";
        return 0;
    } /* a class this build does not let the slot use */
    return 1;
}
/* Open for the acting slot. Its camera was consulted only when the event was captured. */
static const char *uics_crate_run(unsigned slot, unsigned char *crate) {
    unsigned char *vtable = NULL, *open = NULL, *player = NULL, *data[2] = {NULL, NULL};
    uint64_t wares = 0, money = 0;
    const char *why = NULL;
    if (slot < 1 || slot > PILOT_SLOTS ||
        (slot >= 2 && (pstk_scope_slot != slot || !pfslot_walking_fpc(slot)))) {
        why = "scope";
    } else if (!crate || !pnat_base || !x4_component_read_vtable_at(crate, &vtable, 8) || !vtable ||
               !read_local(vtable + 8u * UICS_CRATE_OPEN_SLOT, &open, 8) || open < pnat_base ||
               X4RB(pnat_base, open) != UICS_CRATE_OPEN) {
        why = "crate";   /* gone, or no crate now */
    } else if (!read_local(crate + UICS_CRATE_WARES, &wares, 8) ||
               !read_local(crate + UICS_CRATE_MONEY, &money, 8) ||
               !read_local(crate + UICS_CRATE_DATA, data, 16) || (!wares && !money && data[0] == data[1])) {
        why = "empty";   /* opened before */
    } else if (!(player = uics_slot_player(slot))) {
        why = "player";
    }
    if (why) {
        InterlockedIncrement64(&uics_stale);
        InterlockedIncrement64(&uics_crate_stale);
        return why;
    }
    if (!uics_crate_call(open, crate, player)) {
        InterlockedIncrement64(&uics_faults);
        InterlockedIncrement64(&uics_crate_stale);
        return "fault";
    }
    InterlockedIncrement64(&uics_applied);
    InterlockedIncrement64(&uics_crate_applied);
    return NULL;
}
/* Lockboxes and placed devices use the acting player's normal scoped perform. */
static int uics_bomb_run(unsigned slot, uint64_t runtime, const char *name, unsigned action, uint32_t klass,
                         const char **why) {
    if (pstk_scope_slot != slot) {
        InterlockedIncrement64(&uics_stale);
        InterlockedIncrement64(&uics_bomb_stale);
        return 1;
    }
    if (!uics_call(UICS_APPLY, runtime, name, action, klass)) {
        *why = "ui_compslot_fault";
        return 0;
    }
    InterlockedIncrement64(uics_ran ? &uics_applied : &uics_stale);
    InterlockedIncrement64(uics_ran ? &uics_bomb_applied : &uics_bomb_stale);
    return 1;
}
static int mpp_faction_enter(unsigned k); /* players/missions/mission_owners: slot k's company as the player's */
static void mpp_faction_leave(unsigned k);
/* A device switched on or off, or match speed (header, switches): X4's own perform, slot 1 canonically, slot k in its
 * scope and with its company as the player's: X4 switches only what the player's faction owns. */
static int uics_switch_run(unsigned slot, uint64_t runtime, const char *name, unsigned action, uint32_t klass,
                           const char **why) {
    if (slot >= 2 && pstk_scope_slot != slot) {
        InterlockedIncrement64(&uics_stale);
        InterlockedIncrement64(&uics_switch_stale);
        return 1;
    }
    const int company = slot >= 2 && mpp_faction_enter(slot);
    const int called = uics_call(UICS_APPLY, runtime, name, action, klass);
    if (company) {
        mpp_faction_leave(slot);
    }
    if (!called) {
        *why = "ui_compslot_fault";
        return 0;
    }
    InterlockedIncrement64(uics_ran ? &uics_applied : &uics_stale);
    InterlockedIncrement64(!uics_ran  ? &uics_switch_stale
                           : uics_did ? &uics_switch_applied
                                      : &uics_switch_refused);
    return 1;
}
/* The apply: slot 1 canonical, slot k in its scope (uirep_run_native). */
static int uics_run(unsigned slot, const unsigned char *data, const char **why) {
    uint64_t runtime = 0;
    unsigned char *component = NULL;
    char name[UICS_NAME_MAX + 1];
    uint32_t klass = 0;
    const int resolved = uirep_resolve(data, &runtime, &component);
    if (resolved < 0) {
        *why = "ui_ref_mismatch";
        return 0;
    }
    if (!resolved) {
        InterlockedIncrement64(&uics_stale);
        return 1;
    }
    for (unsigned i = 0; i < 4; i++) {
        klass |= (uint32_t)data[UIREP_REF + 1 + i] << (8 * i);
    }
    const unsigned length = data[UIREP_REF + 5];
    memcpy(name, data + UIREP_REF + 6, length);
    name[length] = 0;
    if (klass == UICS_CLASS_HACK) {
        /* The question's Yes (header, hack): X4's export, which hacks as X4's player, slot 1's canonically
         * and slot k's in its scope. A slot 2..N that no longer walks, or outside its scope, does nothing
         * anywhere. */
        void (*hack)(const void *, const char *) =
                uics_hack_test
                        ? uics_hack_test
                        : (uics_hack_index < UIGUARD_MAX
                                   ? (void (*)(const void *, const char *))uiguard_tramp[uics_hack_index]
                                   : NULL);
        const unsigned typed = data[UIREP_REF + 6 + length];
        char type[UICS_TYPE_MAX + 1];
        int fault = 0;
        const uics_slot_arg target = {runtime, name};
        memcpy(type, data + UIREP_REF + 7 + length, typed);
        type[typed] = 0;
        if (!hack || (slot >= 2 && (pstk_scope_slot != slot || !pfslot_walking_fpc(slot)))) {
            InterlockedIncrement64(&uics_stale);
            InterlockedIncrement64(&uics_hack_stale);
            return 1;
        }
        __try {
            hack(&target, type);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            InterlockedIncrement64(&uics_faults);
            *why = "ui_compslot_fault";
            return 0;
        }
        InterlockedIncrement64(&uics_applied);
        InterlockedIncrement64(&uics_hack_applied);
        return 1;
    }
    if (klass == UICS_CLASS_TELEPORT) {
        return uics_goto_run(slot, runtime, data[UIREP_REF], why); /* "Go to Ship" (header, go to) */
    }
    if (slot >= 2 && klass == UICS_CLASS_TRANSPORT) {
        /* A walking slot's travel to a place: X4's own export in the slot's scope, where its player is X4's
         * player. The event it posts is noted as the slot's (players/on_foot/pilot_foot_transport.h). Never a
         * zone: a slot's spacesuit is the airlock class below. */
        void (*transport)(const void *) =
                uics_transport_test ? uics_transport_test
                                    : (uics_transport_index < UIGUARD_MAX
                                               ? (void (*)(const void *))uiguard_tramp[uics_transport_index]
                                               : NULL);
        const uics_slot_arg target = {runtime, name};
        int fault = 0;
        if (!transport || !pftr_installed || uics_is_zone(component) || !pfslot_walking_fpc(slot) ||
            pstk_scope_slot != slot) {
            InterlockedIncrement64(&uics_stale);
            return 1;
        }
        pftr_wait *const wait = pftr_note(slot, runtime);
        const pftr_press press = pftr_before(slot, component, name);
        __try {
            transport(&target);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        pftr_after(slot, &press, fault ? NULL : wait);
        if (fault) {
            InterlockedIncrement64(&uics_faults);
            *why = "ui_compslot_fault";
            return 0;
        }
        InterlockedIncrement64(&uics_applied);
        return 1;
    }
    if (uics_is_switch(klass)) {
        return uics_switch_run(slot, runtime, name, data[UIREP_REF], klass, why);
    }
    if (slot >= 2 && uics_slot_performs(klass)) {
        return uics_bomb_run(slot, runtime, name, data[UIREP_REF], klass, why);
    }
    if (klass == UICS_CLASS_CRATE) {
        (void)uics_crate_run(slot, component);
        return 1;
    }
    if (uics_is_part(klass)) {
        (void)uics_part_run(slot, component, name);
        return 1;
    }
    if (slot >= 2 && klass == UICS_CLASS_CONTROL) { /* a seat in another ship than its own (c_kept_seat.h) */
        if (!uics_seat_walked_run(slot, component, name, length)) {
            *why = "ui_compslot_seat";
            return 0;
        }
        return 1;
    }
    /* Never X4's action for another player than its own: the slot's way out is the death module's. */
    if (slot >= 2) {
        InterlockedIncrement64(uics_slot_airlock(slot, klass, component) && pvehk_ask(slot, stats.issued)
                                       ? &uics_applied
                                       : &uics_stale);
        return 1;
    }
    /* Slot 1's "Use Spacesuit": X4's export, its eject (header, terminal). */
    if (klass == UICS_CLASS_TRANSPORT) {
        void (*transport)(const void *) =
                uics_transport_test ? uics_transport_test
                                    : (uics_transport_index < UIGUARD_MAX
                                               ? (void (*)(const void *))uiguard_tramp[uics_transport_index]
                                               : NULL);
        const int zone = uics_is_zone(component);
        /* A place: its transporter connection's name. */
        const uics_slot_arg target = {runtime, zone ? "" : name};
        int fault = 0;
        if (!transport) {
            InterlockedIncrement64(&uics_stale);
            return 1;
        }
        pftr_press press = {0};
        if (!zone) {
            /* Slot 1's own travel: its event is not a slot's (players/on_foot/pilot_foot_transport.h). */
            (void)pftr_note(1, runtime);
            press = pftr_before(1, component, name);
        }
        __try {
            transport(&target);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (!zone) {
            pftr_after(1, &press, NULL);
        }
        if (fault) {
            InterlockedIncrement64(&uics_faults);
            *why = "ui_compslot_fault";
            return 0;
        }
        InterlockedIncrement64(&uics_applied);
        if (zone) {
            pveh_allow(stats.issued); /* the walking pass may adopt the suit */
        }
        return 1;
    }
    if (!uics_call(UICS_APPLY, runtime, name, uics_seat_heard(klass, data[UIREP_REF], component), klass)) {
        *why = "ui_compslot_fault";
        return 0;
    }
    InterlockedIncrement64(uics_ran ? &uics_applied : &uics_stale);
    /* Slot 1's player is about to be in another vehicle: the walking pass may adopt it
     * (players/slots/pilot_death.h). Not at a post of another player's ship (header, post aboard): its own
     * ship stays its own there, and the walking pass knows the post (players/on_foot/pilot_foot.h
     * pfoot_post_other). */
    if (uics_ran && slot == 1 && klass == UICS_CLASS_CONTROL && uics_other_slot_seat(component)) {
        InterlockedIncrement64(&uics_posts_aboard);
        return 1;
    }
    if (uics_ran && slot == 1 && (klass == UICS_CLASS_AIRLOCK || klass == UICS_CLASS_CONTROL)) {
        pveh_allow(stats.issued);
    }
    return 1;
}

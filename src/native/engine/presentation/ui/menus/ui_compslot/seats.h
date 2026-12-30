/* UI compslot, part: a class's verdict for a slot, and the seats and airlocks a slot may use. */

/* ---- Verdicts and seats ---- */

/* The answer of a seat's check at slot 1's apply: yes. */
static unsigned char uics_possible_yes(void *action, void *component) {
    (void)action;
    (void)component;
    return 1;
}
/* The containers' perform hooks are wanted: the module is on. */
static int uics_hooks_wanted(void) {
    return uics_on;
}
/* The slots that may use this class, 0 none: its verdict row for this slot. */
static unsigned uics_verdict(unsigned slot, uint32_t klass) {
    if (!klass || (uics_is_part(klass) && !uics_parts_on)) {
        return 0;
    }
    for (unsigned i = 0; i < UICS_VERDICTS; i++) {
        if (uics_verdicts[i].klass == klass) {
            return uics_verdicts[i].slots & (slot == 1 ? UICS_SLOT_ONE : UICS_SLOT_OTHERS);
        }
    }
    return 0;
}
/* component is ship or inside it: a room, a cockpit, a control position, by the parent chain. */
static int uics_under(const unsigned char *component, const unsigned char *ship) {
    for (unsigned depth = 0; component && ship && depth < 8; depth++) {
        if (component == ship) {
            return 1;
        }
        if (!x4_component_read_parent_at(component, &component, 8)) {
            return 0;
        }
    }
    return 0;
}
static int uics_pilot_position(int *pilot) {
    return read_local(X4B(pnat_base, PSLOT_PILOT_POSITION), pilot, sizeof(*pilot));
}
static int uitrade_ship_given(unsigned slot, const unsigned char *ship); /* included later: ui_trade/factions.h */
/* The seat is one of the ship slot k stands in while that ship carries the one they flew last: the click names it
 * (PFOOT_SEAT_ABOARD), for it is not a seat of that docked ship. */
static int uics_seat_carried(unsigned k, const unsigned char *component) {
    unsigned char *carrier = pfslot_carrier(k);
    return carrier && component && pfslot_ship_of((unsigned char *)component) == carrier;
}
/* Slot k's click is on a seat of its own ship while it walks: its sit-down (header, seat). Or on a seat of
 * another ship of its faction it stands in: a secondary post's (players/on_foot/pilot_foot_slots.h
 * pfslot_may_post), or the pilot's seat of a ship it may sit in (pfslot_may_sit: a ship it just claimed,
 * nobody else's). Another player's ship stays refused. NULL: a seat click; else why not. */
static const char *uics_seat_term_at(unsigned k, uint32_t klass, const unsigned char *component,
                                     int position) {
    if (klass != UICS_CLASS_CONTROL || k < 2 || k > PILOT_SLOTS) {
        return "class";
    }
    if (!pfslot_own_walking()) {
        return "not_walking";
    }
    if (uics_under(component, pslots[k].ship)) {
        /* theirs without a question (a lost one too), but not once they gave it to another player */
        return uitrade_ship_given(k, pslots[k].ship) ? "owner" : NULL;
    }
    int pilot = 0;
    unsigned char *here = uics_seat_carried(k, component) ? pfslot_carrier(k) : pfslot_ship_here(k);
    if (!here) {
        return "no_ship_here";
    }
    if (!uics_under(component, here)) {
        return "elsewhere";
    }
    if (!uics_pilot_position(&pilot) || !pilot) {
        return "pilot_position";
    }
    if (!position || position == pilot) {
        return pdeath_armed ? pfslot_sit_term(k, here) : "death_off";
    }
    return pfslot_may_post(k, here) ? NULL : "post";
}
static const char *uics_seat_term(unsigned k, uint32_t klass, const unsigned char *component) {
    return uics_seat_term_at(k, klass, component, uics_seen_position);
}
/* Tests: the same as a yes or no. */
__attribute__((unused)) static int uics_slot_seat(unsigned k, uint32_t klass,
                                                  const unsigned char *component) {
    return !uics_seat_term(k, klass, component);
} /* tests */
/* A refused seat click names its term in the guard's row: UI_GUARD_REFUSED args=seat/<term>/pos<the action's
 * control position>.<the pilot's>/here<the ship around the slot>/at<the clicked component>. */
static void uics_seat_note(const char *term, unsigned k, const unsigned char *component) {
    int pilot = 0;
    uint64_t here = 0, at = 0;
    unsigned char *ship = k >= 2 && k <= PILOT_SLOTS ? pfslot_ship_aboard(k) : NULL;
    if (pnat_base) {
        (void)uics_pilot_position(&pilot);
    }
    if (ship) {
        (void)x4_component_read_runtime_id_at(ship, &here, 8);
    }
    if (component) {
        (void)x4_component_read_runtime_id_at(component, &at, 8);
    }
    snprintf(uiguard_detail, sizeof(uiguard_detail), "seat/%s/pos%d.%d/here%llx/at%llx", term,
             uics_seen_position, pilot, (unsigned long long)here, (unsigned long long)at);
}
/* The seat is on a ship a slot 2..N has as its own (its controlled ship or its seat's), not one they gave away. */
static int uics_other_slot_seat(const unsigned char *component) {
    unsigned char *ship = component ? pfslot_ship_of((unsigned char *)component) : NULL;
    if (!ship) {
        return 0;
    }
    for (unsigned j = 2; j <= PILOT_SLOTS && j <= pilot_slot_count; j++) {
        if (((pilot_slots[j - 1].resolved && pilot_slots[j - 1].object == ship) ||
             (pslots[j].seated && pslots[j].ship == ship)) &&
            !uitrade_ship_given(j, ship)) {
            return 1;
        }
    }
    return 0;
}
/* Slot 1's seat on another player's ship (header, post aboard): the peeked action's control position is a
 * secondary post, not the pilot's, and X4's player is on foot. */
static int uics_post_aboard_ok(void) {
    int pilot = uics_pilot_position_test;
    if (!pilot && (!pnat_base || !uics_pilot_position(&pilot))) {
        return 0;
    }
    if (!uics_seen_position || !pilot || uics_seen_position == pilot) {
        return 0;
    }
    return !(uics_post_seated_test ? uics_post_seated_test() : pfslot_canon_seated());
}
/* Slot k's click is on an airlock of its own ship while it walks and may leave (header, airlock). */
static int uics_slot_airlock(unsigned k, uint32_t klass, const unsigned char *component) {
    if (klass != UICS_CLASS_AIRLOCK || k < 2 || k > PILOT_SLOTS || !pvehk_may(k)) {
        return 0;
    }
    return uics_under(component, pslots[k].ship);
}

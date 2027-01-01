/* Pilot stock, part: which ids ride the record (replay), run on this client only (local) or are refused:
 * the decisions (the lists and the neighbours' names they read: c_kept_verdict.h). */

static int pstk_listed(const uint16_t *list, unsigned count, int id) {
    for (unsigned i = 0; i < count; i++) {
        if (list[i] == id) {
            return 1;
        }
    }
    return 0;
}

/* ---- The verdict ---- */

/* The map's keys for the autopilot (Shift+A), travel mode, SETA and the selected ship's last order: with the family
 * that captures what the map's script calls for them. The guidance key 0x13f: a course to this player's own target,
 * set and ended as the menus do it (a course is each client's own, determinism/creation/guidance_local.h). */
static int pstk_map_key(int id) {
    return ((id == 0xd0 || id == 0x13f) && (uirep_families & UIREP_FAMILY_AUTOPILOT)) ||
           (id == 0x142 && (uirep_families & UIREP_FAMILY_TRAVEL)) ||
           (id == 0x143 && seta_armed && (uirep_families & UIREP_FAMILY_TRAVEL)) ||
           (id == 0x107 && (uirep_families & UIREP_FAMILY_QUEUE));
}
static unsigned pstk_verdict(unsigned kind, int id) {
    if (mfs_key_replayed(kind, id)) {
        return PSTK_REPLAY;
    }
    if (pcov_key_replayed(kind, id)) {
        return PSTK_REPLAY; /* the cover and stance keys (players/slots/cover_slots.h) */
    }
    /* Slot 1 on foot (pilot_foot): the walking ids and GET_UP ride the record; mouselook too, split at the
     * local dispatch (pstk_dispatch_split); the pick's interaction click is refused everywhere. */
    if (pfoot_armed) {
        unsigned f = pfoot_id(kind, id);
        if (f == PFOOT_WALK_ID || f == PFOOT_SPLIT_ID) {
            return PSTK_REPLAY;
        }
        if (f == PFOOT_REFUSE_ID) {
            return PSTK_REFUSE;
        }
    }
    /* Match speed follows the soft target: with the target replayed it can be replayed too. */
    if (kind == PSTK_STATE && id == 0x5b && (uirep_families & UIREP_FAMILY_TARGET)) {
        return PSTK_REPLAY;
    }
    /* The UI replay's families: dock and weapon keys ride the record into X4's handlers in the slot's scope;
     * the autopilot key runs on the client's own dispatch, where the UI replay captures its start and
     * stop. */
    if (kind == PSTK_ACTION && (uirep_families & UIREP_FAMILY_DOCK) && (id == 0xaf || id == 0xd3)) {
        return PSTK_REPLAY;
    }
    if (kind == PSTK_ACTION && (uirep_families & UIREP_FAMILY_WEAPONS) &&
        ((id >= 0x8 && id <= 0xb) || (id >= 0x8b && id <= 0x9e) || id == 0x141)) {
        return PSTK_REPLAY;
    }
    if (kind == PSTK_ACTION && (uirep_families & UIREP_FAMILY_AUTOPILOT) && id == 0xb3) {
        return PSTK_LOCAL;
    }
    /* The scan mode's key (scan_mode): it rides the record into X4's mode handler like the travel key. */
    if (kind == PSTK_ACTION && id == 0x130 && scm_armed && (uirep_families & UIREP_FAMILY_TRAVEL)) {
        return PSTK_REPLAY;
    }
    /* The SETA key (session/seta.h): the same, into the handler's SETA case. */
    if (kind == PSTK_ACTION && id == 0xe1 && seta_armed && (uirep_families & UIREP_FAMILY_TRAVEL)) {
        return PSTK_REPLAY;
    }
    /* The scan key on a target: the client's own UI action handles it; the scan's start is captured. */
    if (kind == PSTK_ACTION && id == 0x147 && scm_scan_on && (uirep_families & UIREP_FAMILY_FLIGHT)) {
        return PSTK_LOCAL;
    }
    /* Flares, drones and the deploy keys (c_kept_item_keys.h): the record, into X4's handler in the slot's scope. */
    if (pstk_item_key(kind, id) && (uirep_families & UIREP_FAMILY_FLIGHT)) {
        return PSTK_REPLAY;
    }
    /* The last item again (ui_compslot/c_kept_repeat.h): this client knows which, its launch is captured. */
    if (pstk_repeat_key(kind, id) && (uirep_families & UIREP_FAMILY_FLIGHT)) {
        return PSTK_LOCAL;
    }
    /* The wing keys: this client's Lua core sends the order (ui_compslot/c_kept_wing.h). */
    if (kind == PSTK_ACTION && (id == 0x157 || id == 0x158) && uics_wing_on()) {
        return PSTK_LOCAL;
    }
    /* The comm key: X4's handler on this client, where the talk's start is captured. */
    if (kind == PSTK_ACTION && id == 0x81 && uics_comm_on()) {
        return PSTK_LOCAL;
    }
    /* The teleport keys: this client's Lua core sends it, as the map menu's Teleport
     * (ui_compslot/c_kept_teleport.h). */
    if (kind == PSTK_ACTION && (id == 0x16c || id == 0x16d) && uics_go_on()) {
        return PSTK_LOCAL;
    }
    /* The auto roll key and the aim assist key: both options are each player's own (c_kept_flight.h takes over
     * what X4's handler wrote; the aim assist's words are read on this PC only, for its own guns: pilot_aim). */
    if (kind == PSTK_ACTION && (id == PSTK_KEY_AUTO_ROLL || id == PSTK_KEY_AIM_ASSIST) && pstk_own_options) {
        return PSTK_LOCAL;
    }
    /* The open map's own keys: its script handles them, and the calls it makes are captured. */
    if (kind == PSTK_ACTION && pstk_map_key(id)) {
        return PSTK_LOCAL;
    }
    if (kind == PSTK_ACTION) {
        return pstk_listed(pstk_replay_actions, PSTK_COUNT(pstk_replay_actions), id)   ? PSTK_REPLAY
               : pstk_listed(pstk_refuse_actions, PSTK_COUNT(pstk_refuse_actions), id) ? PSTK_REFUSE
                                                                                       : PSTK_LOCAL;
    }
    if (kind == PSTK_STATE) {
        return pstk_listed(pstk_replay_states, PSTK_COUNT(pstk_replay_states), id)   ? PSTK_REPLAY
               : pstk_listed(pstk_refuse_states, PSTK_COUNT(pstk_refuse_states), id) ? PSTK_REFUSE
                                                                                     : PSTK_LOCAL;
    }
    if (kind == PSTK_RANGE) {
        return pstk_listed(pstk_replay_ranges, PSTK_COUNT(pstk_replay_ranges), id)   ? PSTK_REPLAY
               : pstk_listed(pstk_refuse_ranges, PSTK_COUNT(pstk_refuse_ranges), id) ? PSTK_REFUSE
                                                                                     : PSTK_LOCAL;
    }
    return PSTK_LOCAL;
}
static unsigned pstk_verdict_slot(unsigned kind, int id, unsigned slot) {
    unsigned v = pstk_verdict(kind, id);
    /* Slots 2..N walk only with native_gate_pilot_foot_slots (pilot_foot_slots consumes GET_UP). */
    if (slot >= 2 && v == PSTK_REPLAY && pfoot_armed && pfoot_id(kind, id) && !pfslot_armed) {
        return PSTK_REFUSE;
    }
    /* Travel, long-range scan (scan_long) and SETA (seta): the UI replay's adapter acts on the slot's
     * player. */
    if (slot >= 2 && v == PSTK_REPLAY && kind == PSTK_ACTION &&
        pstk_listed(pstk_slot_refused_actions, PSTK_COUNT(pstk_slot_refused_actions), id) &&
        !(id == 0x12f && (uirep_families & UIREP_FAMILY_TRAVEL)) &&
        !(id == 0x131 && scl_armed && (uirep_families & UIREP_FAMILY_TRAVEL)) &&
        !(id == 0xe1 && seta_armed && (uirep_families & UIREP_FAMILY_TRAVEL))) {
        return PSTK_REFUSE;
    }
    return v;
}
/* A record of slot: every event one that slot's record may carry. */
static int pstk_slot_record_ok(const pstk_record *r, unsigned slot) {
    for (unsigned i = 0; i < r->count; i++) {
        if (r->events[i].kind == PSTK_SPACE && slot >= 2 && r->events[i].id != 8) {
            return 0; /* FIRST_PERSON: slot 1's only */
        }
        if (r->events[i].kind == PSTK_SPACE && slot < 2 && r->events[i].value > 1) {
            return 0; /* the menu hold: slots 2..N only */
        }
        if (r->events[i].kind == PSTK_ACTION && r->events[i].value && r->events[i].id != PSTK_ACTION_SETA &&
            (slot < 2 || !pfslot_armed)) {
            return 0; /* the seat click: slots 2..N only */
        }
        if (r->events[i].kind != PSTK_SPACE &&
            pstk_verdict_slot(r->events[i].kind, r->events[i].id, slot) != PSTK_REPLAY) {
            return 0;
        }
    }
    /* slots 2..N aim with players/input/pilot_aim.h only */
    return slot < 2 || !(r->flags & PSTK_FLAG_AIM) || paim_armed;
}

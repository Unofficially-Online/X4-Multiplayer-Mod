/* Pilot join, part: the joiner's resume at T+1: R1 to R5 in order. */

/* The resume (steps R1-R5): a joiner's first pass at T+1 inside a running window, after the slots' resolve
 * and before the per-slot passes: the package's pilot_players and pilot_state, R5's checks
 * (players/slots/pilot_join_modules.h: what is not carried yet refuses before anything changes), the slots'
 * players and seats rebuilt with the session's IDs (R1) and their stores and flags, the slots' hook (its
 * update of frame T is in the save: the check's last tick is T), the body guard parked as the session's after
 * its park at T (R2), the native layer installed and the stock path's state (R3), the ring entries in flight
 * (R4), the per-slot modules' state (R5: death records, leased guns, the UI replay's staged sections and
 * order aliases, the hit claims in flight). Not covered yet (R6): the window's Lua state; a joiner runs on
 * with it as its own arming left it, which is why this is a diagnostic. */
static char pjoin_state_text[1u << 18];
static void
join_code_hold(int begin); /* session/join/join_world.h: the code counter held over the resume (CODE) */
static int pjoin_resume(uint64_t tick, unsigned char *controller) {
    char players[4096];
    const uint64_t base = join_tick_base();
    if (!join_package_line("pilot_players", players, sizeof(players)) || !pjoin_parse_players(players)) {
        if (!strcmp(pjoin_resume_why, "-")) {
            pjoin_resume_why = "no_players";
        }
        return 0;
    }
    if (!join_package_line("pilot_state", pjoin_state_text, sizeof(pjoin_state_text)) ||
        !pjoin_tables_parse(pjoin_state_text)) {
        if (!strcmp(pjoin_resume_why, "-")) {
            pjoin_resume_why = "no_state";
        }
        return 0;
    }
    if (pjoin_tables_t != base || tick != base + 1) {
        pjoin_resume_why = "state_tick";
        return 0;
    }
    if (pjoin_rx_slots != pslot_mask) {
        pjoin_resume_why = "slot_mask";
        return 0;
    }
    if (!pjoin_m5_check()) {
        return 0; /* R5's refusals, before anything changes */
    }
    if (!pjoin_m5_adopt_ships()) {
        return 0; /* a slot whose ship was built after the load: the session's, before R1 seats in it */
    }
    join_code_hold(1); /* the session made what follows before T: its codes are in the counter already */
    /* R1 */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!(pjoin_rx_mask >> (k - 1) & 1u)) {
            continue;
        }
        if (!pjoin_rebuild_slot(k)) {
            return 0;
        }
        if (pjoin_store_rx_len[k]) {
            if (pjoin_store_rx_len[k] > VPL_BLOCK_MAX) {
                pjoin_resume_why = "store_size";
                return 0;
            }
            pslot_store_release_pointers(pslots[k].store, pslots[k].length);
            memcpy(pslots[k].store, pjoin_store_rx[k], pjoin_store_rx_len[k]);
            if (!pjoin_store_pointers(pslots[k].store, pjoin_store_rx_len[k], 0)) {
                pjoin_resume_why = "store_pointer";
                return 0;
            }
        }
        pjoin_seat_unpack(k);
        pjoin_pk_unpack(k);
        pjoin_pctl_unpack(k);
        pjoin_attn_rebuilt(k);
        if (pslots[k].length != pjoin_store_rx_len[k]) {
            pjoin_resume_why = "store_length";
            return 0;
        }
        if (pjoin_ofd_rx_count[k]) {
            if (!pslot_enter(k)) {
                pjoin_resume_why = "ofd_scope";
                return 0;
            }
            pjoin_ofd_unpack(k);
            if (!pslot_leave(k)) {
                pjoin_resume_why = "ofd_leave";
                return 0;
            }
        }
    }
    /* The session's first stores (native_gate_pilot_first_stores), absent slots' too: a late seat or a
     * respawn here starts from the block every session client took, not from this client's canonical one. */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!pjoin_first_rx_len[k]) {
            continue;
        }
        if (!(pslot_mask >> (k - 1) & 1u)) {
            pjoin_resume_why = "first_slot";
            return 0;
        }
        memcpy(pslots[k].first, pjoin_first_rx[k], pjoin_first_rx_len[k]);
        if (!pjoin_store_pointers(pslots[k].first, pjoin_first_rx_len[k], 0)) {
            pjoin_resume_why = "first_pointer";
            return 0;
        }
        pslots[k].first_length = pjoin_first_rx_len[k];
        /* `first` is a template copied into `store` on reseat; it must never retain an owned/unowned pointer. */
        pslot_store_release_pointers(pslots[k].first, pslots[k].first_length);
    }
    /* The slots' frame hook as the session's take made it (pslot_seat_all installs it for every armed
     * session), so a joiner whose session had no other present slot needs it too (hook_lost). */
    /* no slot rebuilt: the canonical player from the singleton, as take-2 latches it with every slot
     * absent */
    if (pslot_mask && !pslot_p1) {
        unsigned char *universe = NULL, *p1 = NULL;
        if (!read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
            !read_local(universe + VPS_SINGLETON, &p1, 8) || !p1) {
            pjoin_resume_why = "p1_unknown";
            return 0;
        }
        pslot_p1 = p1;
    }
    if (pslot_mask && !pslot_hook_install()) {
        pjoin_resume_why = "slots_hook";
        return 0;
    }
    pslot_update_tick = base;
    pslot_stage = "live";
    /* R2 */
    if (pfbody_armed) {
        /* The body kill stub lives on the slots' near page, which R1's rebuild makes; a session whose only
         * present slot is 1 rebuilds none, so make it here. */
        if (!pslot_page && !(pslot_page = pslot_alloc_page())) {
            pjoin_resume_why = "slot_page";
            return 0;
        }
        if (!pfbody_kill_install()) {
            pjoin_resume_why = "body_kill_install";
            return 0;
        }
        pfbody_mask = 0;
        pfbody_parked = 1;
        pfbody_seated_since = 0;
        memset(pfbody_back, 0, sizeof(pfbody_back));
        pfbody_stage = "parked";
    }
    /* R3; slot 1 at a secondary post at T (m5 foot_state PFOOT_POST): as take+1 starts there
     * (players/input/pilot_native.h), X4's player loaded at its post of the stock slot's ship, no
     * PlayerController, the install on that ship */
    const uint32_t foot = pjoin_m5_foot_state();
    if (pnat_armed && (foot == PFOOT_POST || foot == PFOOT_WALKING || foot == PFOOT_DOCKED)) {
        /* ...and slot 1 on foot at T (PFOOT_WALKING): X4's player loaded walking, as take+1 starts there;
         * or in the pilot's seat of a docked ship (PFOOT_DOCKED): no PlayerController until it undocks; or where a
         * script put them, X4's position still the pilot's (pfoot_walking_start takes that one, as DOCKED) */
        unsigned char *ship =
                pstk_slot && pstk_slot <= pilot_slot_count ? pilot_slots[pstk_slot - 1].object : NULL;
        if (foot == PFOOT_WALKING  ? !pfoot_walking_start(tick, controller, ship)
            : foot == PFOOT_DOCKED ? !pfoot_docked_start(tick, controller, ship) &&
                                             !pfoot_walking_start(tick, controller, ship)
                                   : !pfoot_post_start(tick, controller, ship)) {
            pjoin_resume_why = foot == PFOOT_WALKING  ? "walking_start"
                               : foot == PFOOT_DOCKED ? "docked_start"
                                                      : "post_start";
            return 0;
        }
        if (!pnat_install_on(NULL, ship)) {
            pjoin_resume_why = "native_install";
            return 0;
        }
    } else if (pnat_armed && !pnat_install(controller)) {
        pjoin_resume_why = "native_install";
        return 0;
    }
    pjoin_stock_unpack();
    pjoin_pctl_unpack(1); /* X4's own controller, now pnat_controller */
    pnat_stage = "live";
    /* R4: the carried ring entries where the joiner's own catch-up has not staged the same tick yet */
    for (unsigned k = 0; k < PILOT_SLOTS; k++) {
        for (unsigned i = 0; i < PSTK_RING; i++) {
            if (pjoin_pstk_ring[k][i].present &&
                !(pstk_ring[k][i].present && pstk_ring[k][i].tick == pjoin_pstk_ring[k][i].tick)) {
                pstk_ring[k][i] = pjoin_pstk_ring[k][i];
            }
        }
    }
    for (unsigned i = 0; i < PILOT_RING; i++) {
        if (pjoin_pilot_ring[i].present &&
            !(pilot_ring[i].present && pilot_ring[i].tick == pjoin_pilot_ring[i].tick)) {
            pilot_ring[i] = pjoin_pilot_ring[i];
        }
    }
    /* R5 */
    pjoin_m5_apply();
    join_code_hold(0);
    pjoin_resume_why = "resumed";
    return 1;
}

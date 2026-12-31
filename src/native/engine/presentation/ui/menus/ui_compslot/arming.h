/* UI compslot, part: arming, which claims the guard's five entries, and the compslot part of the
 * UI_REPLAY row. */

/* ---- Arming and status ---- */

/* gate.ui_compslot(): after the replay and the guard's table are there, before the first tick. */
static int uics_arm(void) {
    if (uics_armed) {
        return 1;
    }
    if (!uirep_armed) {
        return uirep_refuse("compslot_needs_replay");
    }
    uics_index = UINT_MAX;
    for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
        if (uiguard_tab[i].kind == UIGUARD_FFI && uiguard_tab[i].name &&
            !strcmp(uiguard_tab[i].name, "PerformCompSlotPlayerAction")) {
            uics_index = i;
            break;
        }
    }
    if (uics_index == UINT_MAX) {
        return uirep_refuse("compslot_guard_entry");
    }
    if (!uiguard_claim(uics_index, uics_claim_decide)) {
        uics_index = UINT_MAX;
        return uirep_refuse(uiguard_claim_why);
    }
    /* The target system's instant action: with its two functions pinned; else the guard keeps refusing it. */
    uics_action_index = UINT_MAX;
    if (pnat_base && hash_ok(X4B(pnat_base, UICS_MESSAGE), UICS_MESSAGE_SIZE, UICS_MESSAGE_SHA) &&
        hash_ok(X4B(pnat_base, UICS_DETAILS), UICS_DETAILS_SIZE, UICS_DETAILS_SHA)) {
        uics_message_fn = (unsigned char *(*)(uint32_t))(void *)(X4B(pnat_base, UICS_MESSAGE));
        uics_details_fn = (uics_message_details *
                           (*)(uics_message_details *, uint32_t))(void *)(X4B(pnat_base, UICS_DETAILS));
        for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
            if (uiguard_tab[i].kind == UIGUARD_LUA && uiguard_tab[i].name &&
                !strcmp(uiguard_tab[i].name, "PerformAction")) {
                uics_action_index = i;
                break;
            }
        }
        if (uics_action_index != UINT_MAX && !uiguard_claim(uics_action_index, uics_action_decide)) {
            uics_action_index = UINT_MAX;
        }
    }
    /* The transporter menu's way out (header, terminal). */
    uics_transport_index = UINT_MAX;
    for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
        if (uiguard_tab[i].kind == UIGUARD_FFI && uiguard_tab[i].name &&
            !strcmp(uiguard_tab[i].name, "TransportPlayerToTarget")) {
            uics_transport_index = i;
            break;
        }
    }
    if (uics_transport_index != UINT_MAX && !uiguard_claim(uics_transport_index, uics_transport_decide)) {
        uics_transport_index = UINT_MAX;
    }
    uics_menus = uics_transports = 0;
    uics_scans = 0;
    uics_crate_stale = 0;
    uics_crate_applied = 0;
    uics_consoles = 0;
    /* "Go to Ship" (header, go to). */
    uics_teleport_index = UINT_MAX;
    for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
        if (uiguard_tab[i].kind == UIGUARD_FFI && uiguard_tab[i].name &&
            !strcmp(uiguard_tab[i].name, "TeleportPlayerTo")) {
            uics_teleport_index = i;
            break;
        }
    }
    if (uics_teleport_index != UINT_MAX && !uiguard_claim(uics_teleport_index, uics_teleport_decide)) {
        uics_teleport_index = UINT_MAX;
    }
    uics_goto_captured = uics_goto_refused = uics_goto_applied = uics_goto_stale = uics_goto_suits = 0;
    memset(uics_arrivals, 0, sizeof(uics_arrivals)); /* no teleport of another session waits */
    /* A station's control panel (header, hack): the question's Yes, with the execute and the query pinned. */
    uics_hack_index = UINT_MAX;
    uics_hack_pinned =
            pnat_base &&
            hash_ok(X4B(pnat_base, UICS_HACK_EXECUTE), UICS_HACK_EXECUTE_SIZE, UICS_HACK_EXECUTE_SHA) &&
            hash_ok(X4B(pnat_base, UICS_PANEL_INFO), UICS_PANEL_INFO_SIZE, UICS_PANEL_INFO_SHA);
    uics_panel_info_fn = uics_hack_pinned
                                 ? (void *(*)(void *, const void *))(void *)(X4B(pnat_base, UICS_PANEL_INFO))
                                 : NULL;
    if (uics_hack_pinned) {
        for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
            if (uiguard_tab[i].kind == UIGUARD_FFI && uiguard_tab[i].name &&
                !strcmp(uiguard_tab[i].name, "StartControlPanelHack")) {
                uics_hack_index = i;
                break;
            }
        }
    }
    if (uics_hack_index != UINT_MAX && !uiguard_claim(uics_hack_index, uics_hack_decide)) {
        uics_hack_index = UINT_MAX;
    }
    uics_hack_menus = uics_hack_refused = uics_hack_captured = uics_hack_applied = uics_hack_stale = 0;
    uics_bomb_applied = uics_bomb_stale = 0;
    uics_switch_applied = uics_switch_stale = uics_switch_refused = 0;
    /* Slot 1's seat at the apply (header, crosshair). */
    uics_seat_pinned = pnat_base &&
                       hash_ok(X4B(pnat_base, UICS_CONTROL_POSSIBLE), UICS_CONTROL_POSSIBLE_SIZE,
                               UICS_CONTROL_POSSIBLE_SHA) &&
                       hash_ok(X4B(pnat_base, UICS_CONTROL_EXECUTE), UICS_CONTROL_EXECUTE_SIZE,
                               UICS_CONTROL_EXECUTE_SHA);
    uics_chair_arm(uics_seat_pinned);
    uics_hint_slot = 0;
    uics_seat_whys = uics_seat_picks = 0;
    uics_seat_forced = uics_seat_plain = 0;
    uics_shadow_action = NULL;
    uics_parts_arm();
    uics_captured = uics_refused = uics_applied = uics_stale = uics_passed = uics_peeks = uics_faults = 0;
    uics_last = 0;
    uics_seat_clicks = 0;
    uics_instant = 0;
    uics_talk = 0;
    uics_go = 0;
    uics_wing = 0;
    uics_talks = uics_talks_taken = 0;
    InterlockedExchange(&uics_mode, UICS_PASS);
    uics_on = 1;
    uics_armed = 1;
    return 1;
}
/* uics_status's fields last= to instant= */
static void uics_status_part(status_row *row) {
    status_append_text(row, ":");
    status_append_i64(row, uics_captured);
    status_append_text(row, ":");
    status_append_i64(row, uics_refused);
    status_append_text(row, ":");
    status_append_i64(row, uics_applied);
    status_append_text(row, ":");
    status_append_i64(row, uics_stale);
    status_append_text(row, ":");
    status_append_i64(row, uics_passed);
    status_hex(row, "last", uics_last);
    status_key(row, "seat");
    status_append_i64(row, uics_seat_clicks);
    status_append_text(row, ":");
    status_append_i64(row, uics_seat_forced);
    status_append_text(row, ":");
    status_append_i64(row, uics_seat_plain);
    status_key(row, "instant");
}
/* The compslot part of the UI_REPLAY row. */
static void uics_parts_status(status_row *row) {
    status_key(row, "parts");
    status_append_int(row, uics_parts_on);
    status_append_text(row, ":");
    status_append_i64(row, uics_part_pressed);
    status_append_text(row, ":");
    status_append_i64(row, uics_part_toggled);
    status_append_text(row, ":");
    status_append_i64(row, uics_part_moving);
    status_append_text(row, ":");
    status_append_i64(row, uics_part_ended);
    status_append_text(row, ":");
    status_append_i64(row, uics_part_undocked);
    status_append_text(row, ":");
    status_append_i64(row, uics_part_none);
    status_append_text(row, ":");
    status_append_i64(row, uics_part_p1);
    status_key(row, "group_rest");
    status_append_int(row, uics_group_after_on);
    status_append_text(row, ":");
    status_append_int(row, uics_group_update_on);
    status_append_text(row, ":");
    status_append_i64(row, uics_group_calls);
    status_append_text(row, ":");
    status_append_i64(row, uics_group_rested);
    status_append_text(row, ":");
    status_append_i64(row, uics_update_rested);
    status_append_text(row, ":");
    status_append_i64(row, uics_group_cuts);
    status_key(row, "lift");
    status_append_int(row, pflift_on);
    status_append_text(row, ":");
    status_append_i64(row, pflift_windows);
    status_append_text(row, "/");
    status_append_i64(row, pflift_moved);
    status_append_text(row, "/");
    status_append_i64(row, pflift_held);
    status_append_text(row, "/");
    status_append_i64(row, pflift_ended);
    status_append_text(row, ":");
    status_append_text(row, pflift_why);
    status_key(row, "lift_shape");
    status_append_i64(row, pflift_forced);
    status_append_text(row, "/");
    status_append_i64(row, pflift_future);
    status_append_text(row, "/");
    status_append_i64(row, pflift_native);
    status_key(row, "lift_times");
    status_append_i64(row, pflift_timed);
    status_append_text(row, "/");
    status_append_i64(row, pflift_untimed);
    status_key(row, "lift_hull");
    status_append_int(row, pflift_hull_on);
    status_key(row, "lift_floor");
    status_append_int(row, pflift_floor_on);
    status_append_text(row, ":");
    status_append_i64(row, pflift_floor_used);
    status_append_text(row, "/");
    status_append_i64(row, pflift_floor_changed);
}
static void uics_menu_status(status_row *row) {
    status_i64(row, "posts_aboard", uics_posts_aboard);
    status_key(row, "talk");
    status_append_i64(row, uics_talks);
    status_append_text(row, ":");
    status_append_i64(row, uics_talks_taken);
    status_i64(row, "scans", uics_scans);
    status_i64(row, "consoles", uics_consoles);
    status_key(row, "crates");
    status_append_i64(row, uics_crate_applied);
    status_append_text(row, ":");
    status_append_i64(row, uics_crate_stale);
}

static int uics_status(char *out, size_t capacity) {
    status_row row = status_continue(out, capacity);
    status_key(&row, "compslot");
    status_append_int(&row, uics_on);
    status_append_text(&row, ":");
    status_append_int(&row, uics_index < UIGUARD_MAX && uiguard_claimed[uics_index] &&
                                    uiguard_claim_by[uics_index] == uics_claim_decide);
    uics_status_part(&row);
    status_append_int(&row, uics_action_index < UIGUARD_MAX && uiguard_claimed[uics_action_index] &&
                                    uiguard_claim_by[uics_action_index] == uics_action_decide);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_instant);
    status_key(&row, "terminal");
    status_append_int(&row, uics_transport_index < UIGUARD_MAX && uiguard_claimed[uics_transport_index] &&
                                    uiguard_claim_by[uics_transport_index] == uics_transport_decide);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_menus);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_transports);
    status_key(&row, "hack");
    status_append_int(&row, uics_hack_index < UIGUARD_MAX && uiguard_claimed[uics_hack_index] &&
                                    uiguard_claim_by[uics_hack_index] == uics_hack_decide);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_hack_menus);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_hack_refused);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_hack_captured);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_hack_applied);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_hack_stale);
    status_key(&row, "bombs");
    status_append_i64(&row, uics_bomb_applied);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_bomb_stale);
    status_key(&row, "switches");
    status_append_i64(&row, uics_switch_applied);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_switch_stale);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_switch_refused);
    status_i64(&row, "other_seats", uics_other_seats);
    if (status_fits(&row)) {
        status_key(&row, "goto");
        status_append_int(&row, uics_teleport_index < UIGUARD_MAX && uiguard_claimed[uics_teleport_index] &&
                                        uiguard_claim_by[uics_teleport_index] == uics_teleport_decide);
        status_append_text(&row, ":");
        status_append_i64(&row, uics_goto_captured);
        status_append_text(&row, ":");
        status_append_i64(&row, uics_goto_refused);
        status_append_text(&row, ":");
        status_append_i64(&row, uics_goto_applied);
        status_append_text(&row, ":");
        status_append_i64(&row, uics_goto_stale);
        status_append_text(&row, ":");
        status_append_i64(&row, uics_goto_suits);
        status_append_text(&row, ":");
        status_append_int(&row, uics_goto_suit_on);
    }
    uics_menu_status(&row);
    uics_parts_status(&row);
    if (uics_door_rest_on) {
        status_key(&row, "door_rest");
        status_append_i64(&row, uics_door_opened);
        status_append_text(&row, "/");
        status_append_i64(&row, uics_door_closed);
        status_append_text(&row, "/");
        status_append_i64(&row, uics_door_busy);
    }
    if (pflift_module_on) {
        status_key(&row, "lift_module");
        status_append_i64(&row, pflift_module_rides);
        status_append_text(&row, "/");
        status_append_i64(&row, pflift_module_missed);
    }
    status_key(&row, "seat_pick");
    status_append_int(&row, uics_seat_pick_on);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_seat_whys);
    status_append_text(&row, ":");
    status_append_i64(&row, uics_seat_picks);
    status_key(&row, "seat_why");
    status_append_text(&row, uics_seat_why_text);
    /* sector loading on: seats in another ship, carried out/brought there first/lost */
    if (uics_walked_count(0)) {
        status_key(&row, "seat_walked");
        status_append_i64(&row, uics_walked_count(0));
        status_append_text(&row, "/");
        status_append_i64(&row, uics_walked_count(1));
        status_append_text(&row, "/");
        status_append_i64(&row, uics_walked_count(2));
    }
    return status_end(&row);
}

/* Faction present, part: arming, restore and the status row. */

/* ---- Arm, restore, status ---- */

/* The session's end: the discoveries off, the six patches back to X4's. */
static void fpres_restore(void) {
    const unsigned char *const ui_owner_head = x4_ui_player_faction_of_player_entity_owner_jump_original;
    const unsigned ui_owner_site = X4_RVA_UI_PLAYER_FACTION_OF_PLAYER_ENTITY_OWNER_JUMP;
    const unsigned char *const hostile_head = x4_ui_player_hostile_to_player_entry_original;
    const unsigned hostile_entry = X4_RVA_UI_PLAYER_HOSTILE_TO_PLAYER_ENTRY;
    const unsigned char *const target_head = x4_ui_player_relation_of_component_entry_original;
    const unsigned target_entry = X4_RVA_UI_PLAYER_RELATION_OF_COMPONENT_ENTRY;
    if (view_after_connect == fpres_discover) {
        view_after_connect = NULL;
    }
    if (fpres_entries.target_on && pview_cas(target_entry, fpres_entries.target, target_head, 5)) {
        fpres_entries.target_on = 0;
    }
    if (fpres_entries.hostile_on && pview_cas(hostile_entry, fpres_entries.hostile, hostile_head, 5)) {
        fpres_entries.hostile_on = 0;
    }
    if (fpres_entries.ui_owner_on && pview_cas(ui_owner_site, fpres_entries.ui_owner, ui_owner_head, 5)) {
        fpres_entries.ui_owner_on = 0;
    }
    if (fpres_entries.cast_on && pview_cas(FPRES_CAST, fpres_entries.cast, fpres_cast_head, 5)) {
        fpres_entries.cast_on = 0;
    }
    if (fpres_entries.info_on && pview_cas(FPRES_INFO, fpres_entries.info, fpres_info_head, 5)) {
        fpres_entries.info_on = 0;
    }
    if (fpres_entries.known_on && pview_cas(FPRES_KNOWN, fpres_entries.known, fpres_known_head, 5)) {
        fpres_entries.known_on = 0;
    }
}
/* gate.faction_present(1): the pins, the three entries, the discoveries. 1 = armed; else fpres_why. */
static int fpres_arm(void) {
    if (fpres_armed) {
        return 1;
    }
    if (!fpres_pins()) {
        fpres_why = "pins";
        return 0;
    }
    fpres_swaps = fpres_refused = fpres_changed = fpres_broken = fpres_known_shared = fpres_info_own =
            fpres_sim_scopes = fpres_cast_player = fpres_ui_owner_answers = fpres_hostile_answers =
            fpres_hostile_scoped = fpres_target_answers = 0;
    fpres_why = "-";
    fpres_slot_last = 0;
    if (!fpres_known_install() || !fpres_info_install() || !fpres_cast_install()) {
        fpres_restore();
        return 0;
    }
    fpres_armed = 1;
    fpres_discovered = 0;
    view_after_connect = fpres_discover;
    return 1;
}
static int fpres_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", fpres_armed);
    status_int(&row, "open", fpres_open);
    status_uint(&row, "slot", fpres_slot_last);
    status_i64(&row, "swaps", fpres_swaps);
    status_i64(&row, "refused", fpres_refused);
    status_i64(&row, "changed", fpres_changed);
    status_i64(&row, "broken", fpres_broken);
    status_i64(&row, "known", fpres_known_shared);
    status_i64(&row, "info", fpres_info_own);
    status_i64(&row, "sim", fpres_sim_scopes);
    status_i64(&row, "cast", fpres_cast_player);
    status_i64(&row, "discovered", fpres_discovered);
    status_int(&row, "ui_owner", fpres_entries.ui_owner_on);
    status_i64(&row, "owner", fpres_ui_owner_answers);
    status_int(&row, "ui_hostile", fpres_entries.hostile_on);
    status_i64(&row, "hostile", fpres_hostile_answers);
    status_i64(&row, "hostile_scoped", fpres_hostile_scoped);
    status_int(&row, "ui_target", fpres_entries.target_on);
    status_i64(&row, "target", fpres_target_answers);
    status_i64(&row, "left", fpres_left);
    status_i64(&row, "moves", fpres_moves);
    status_i64(&row, "restored", fpres_restored);
    status_i64(&row, "kept", fpres_kept);
    status_i64(&row, "tick_moved", fpres_tick_moved);
    status_text(&row, "why", fpres_why);
    return status_end(&row);
}

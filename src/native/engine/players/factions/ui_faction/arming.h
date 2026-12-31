/* UI faction, part: arming and the replay's passes. */

/* ---- Arming and the replay's passes ---- */

/* The pins hold; checked once. pin_failed_rva names the first that differs. */
static int uifac_pins(void) {
    if (!uifac_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < uifac_pin_count; i++) {
            if (!(ok = hash_ok(X4P(uifac_pin_tab[i].rva), uifac_pin_tab[i].size, uifac_pin_tab[i].sha))) {
                pin_failed_rva = uifac_pin_tab[i].rva;
            }
        }
        uifac_pins_checked = ok ? 1 : -1;
    }
    return uifac_pins_checked == 1;
}
static int uifac_refuse(const char *why) {
    uifac_arm_why = why;
    return 0;
}
/* X4's readers of a rule, behind the claims: one the table lacks stays X4's. */
static void uifac_claim_reads(void) {
    for (unsigned r = 0; r < UIFAC_READS; r++) {
        uifac_rules.read_of[r] = UIGUARD_MAX;
        for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
            const int ours = uiguard_tab[i].group == UIGUARD_G_READS;
            if (ours && !strcmp(uiguard_tab[i].name, uifac_reads[r].name) &&
                uiguard_claim(i, uifac_claim_decide)) {
                uifac_rules.read_of[r] = (unsigned short)i;
            }
        }
    }
    uifac_rules.reads = uifac_rules.friends = uifac_rules.owners = 0;
}
/* After gate.ui_replay (with the family) and gate.ui_guard, before the guard installs: 1, or 0 and why. */
static int uifac_arm_using(void) {
    if (uifac_armed) {
        return 1;
    }
    if (!uirep_armed || !(uirep_families & UIREP_FAMILY_FACTION)) {
        return uifac_refuse("needs_family");
    }
    if (!uiguard_armed) {
        return uifac_refuse("needs_ui_guard");
    }
    if (uiguard_installed) {
        return uifac_refuse("after_install");
    }
    static char missing[80];
    for (unsigned c = 0; c < UIFAC_CLAIMS; c++) {
        unsigned found = UIGUARD_MAX;
        for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
            if (uiguard_tab[i].kind == UIGUARD_FFI && !strcmp(uiguard_tab[i].name, uifac_claims[c].name)) {
                found = i;
            }
        }
        if (found == UIGUARD_MAX) {
            snprintf(missing, sizeof(missing), "claim:%s", uifac_claims[c].name);
            return uifac_refuse(missing);
        }
        uifac_guard_of[c] = (unsigned short)found;
    }
    memset(uifac_claim_at, 0, sizeof(uifac_claim_at));
    uiguard_unclaim(uifac_claim_decide);
    for (unsigned c = 0; c < UIFAC_CLAIMS; c++) {
        if (!uiguard_claim(uifac_guard_of[c], uifac_claim_decide)) {
            /* Another family's entry: nothing claimed. */
            uiguard_unclaim(uifac_claim_decide);
            memset(uifac_claim_at, 0, sizeof(uifac_claim_at));
            snprintf(missing, sizeof(missing), "%s:%s", uiguard_claim_why, uifac_claims[c].name);
            return uifac_refuse(missing);
        }
        uifac_claim_at[uifac_guard_of[c]] = &uifac_claims[c];
    }
    uifac_claim_reads();
    memset(uifac_rx_slot, 0, sizeof(uifac_rx_slot));
    memset(uifac_map, 0, sizeof(uifac_map));
    uifac_map_count = uifac_map_next = 0;
    uifac_seq = 0;
    uifac_token_seq = 0;
    uifac_pad = uifac_pad_again = 0;
    uifac_hash = 0;
    uifac_ring_head = uifac_ring_tail = 0;
    uifac_captured = uifac_refused = uifac_records_out = uifac_parts_out = uifac_dropped = uifac_records_in =
            uifac_parts_in = uifac_torn = 0;
    uifac_ran = uifac_skipped = uifac_scopes = uifac_scope_same = uifac_tokens_mapped = uifac_tokens_unknown =
            0;
    uifac_views = uifac_views_nested = uifac_views_refused = 0;
    uifac_view_open = 0;
    uifac_why = "-";
    uifac_arm_why = "-";
    uifac_armed = 1;
    return 1;
}
/* gate.ui_faction(): before the first tick, on the UI thread; the pins first. */
static int uifac_arm(void) {
    if (uifac_armed) {
        return uifac_arm_using();
    }
    if (stats.issued) {
        return uifac_refuse("after_first_tick");
    }
    if (GetCurrentThreadId() != ui_thread) {
        return uifac_refuse("thread");
    }
    static char pin_why[40];
    if (!uifac_pins()) {
        snprintf(pin_why, sizeof(pin_why), "pins_ui_faction:%x", pin_failed_rva);
        return uifac_refuse(pin_why);
    }
    if (!uitrade_pins()) {
        snprintf(pin_why, sizeof(pin_why), "pins_ui_trade:%x", pin_failed_rva);
        return uifac_refuse(pin_why);
    } /* the scope, the owner */
    uifac_fn.entry = NULL;
    return uifac_arm_using();
}
/* The replay's first pass (fail closed): the family named but never armed would leave its entries to the guard's groups. */
static int uifac_ready(void) {
    if (!(uirep_families & UIREP_FAMILY_FACTION)) {
        return 1;
    }
    if (!uifac_armed) {
        uifac_why = "ui_faction_not_armed";
        return 0;
    }
    if (!uiguard_armed) {
        uifac_why = "ui_faction_need_guard";
        return 0;
    }
    return 1;
}
/* Every pass: neither a faction scope nor the view is open between frames. */
static int uifac_pass(uint64_t tick) {
    (void)tick;
    if (!uifac_armed) {
        return 1;
    }
    if (uifac_view_open) {
        uifac_view_leave();
        uifac_why = "ui_faction_view_open";
        return 0;
    }
    if (uitrade_scope_open) {
        uitrade_scope_leave();
        uifac_why = "ui_faction_scope_open";
        return 0;
    }
    if (!pss_pass(tick)) {
        uifac_why = pss_why;
        return 0;
    }
    return 1;
}

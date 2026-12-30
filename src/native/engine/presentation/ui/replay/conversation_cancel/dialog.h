/* The conversation manager's action handler. Its keys only affect the shared line at replay. */
static void cvc_counts_reset(void) {
    for (unsigned i = 0; i < CVC_SITES; i++) {
        cvc_site_hits[i] = 0;
    }
    for (unsigned i = 0; i < CVC_PHASES; i++) {
        cvc_phase_hits[i] = 0;
    }
    for (unsigned k = 0; k < CVC_DIALOG_KEYS; k++) {
        for (unsigned o = 0; o < CVC_OUTCOMES; o++) {
            CVC_COUNT(k, o) = 0;
        }
    }
    cvc_skip_applied = cvc_skip_refused = 0;
    cvc_page_until = 0;
    cvc_page_kept = 0;
}

static int cvc_conv_current(void) {
    if (cvc_conv_current_test) {
        return cvc_conv_current_test();
    }
    int state = -1, current = 0;
    return uimis_conv_state(&state, &current) && current;
}

/* One means the original input handler must be skipped, including a refused send. */
static int cvc_dialog_key(const void *handler, int id) {
    static const unsigned kinds[] = {UIMIS_C_BACK, UIMIS_C_CANCEL, UIMIS_C_SKIPLINE};
    const int key = id == CVC_ID_BACK       ? CVC_D_BACK
                    : id == CVC_ID_CLOSE    ? CVC_D_CLOSE
                    : id == CVC_ID_SKIPLINE ? CVC_D_SKIP
                                            : -1;
    if (key < 0 || !handler || handler != (const void *)cvc_dialog_ptr || !cvo_armed || !stats.active ||
        GetCurrentThreadId() != ui_thread || cvc_phase() < 0) {
        return 0;
    }
    if (!cvc_conv_current()) {
        InterlockedIncrement64(&CVC_COUNT(key, CVC_O_PASSED));
        return 0;
    }
    if (cvc_owner_rule()) {
        InterlockedIncrement64(&CVC_COUNT(key, CVC_O_KEPT));
        return 1;
    }
    const unsigned outcome = uimis_send_dialog(kinds[key]) ? CVC_O_SENT : CVC_O_REFUSED;
    InterlockedIncrement64(&CVC_COUNT(key, outcome));
    return 1;
}

static int cvc_skipline_apply(void) {
    if (!cvc_dialog_ptr || !cvc_conv_current()) {
        InterlockedIncrement64(&cvc_skip_refused);
        return 0;
    }
    cvc_dialog_ptr(CVC_ID_SKIPLINE);
    InterlockedIncrement64(&cvc_skip_applied);
    return 1;
}

static int cvc_status_more(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_append_text(&row, " ");
    status_key(&row, "cancel_by");
    for (unsigned i = 0; i < CVC_SITES; i++) {
        status_append_i64(&row, cvc_site_hits[i]);
        status_append_text(&row, "/");
    }
    for (unsigned i = 0; i < CVC_PHASES; i++) {
        if (i) {
            status_append_text(&row, "/");
        }
        status_append_i64(&row, cvc_phase_hits[i]);
    }
    status_key(&row, "dialog");
    if (!cvc_dialog_ptr) {
        status_append_text(&row, "-");
    } else {
        for (unsigned k = 0; k < CVC_DIALOG_KEYS; k++) {
            for (unsigned o = 0; o < CVC_OUTCOMES; o++) {
                status_append_text(&row, o ? "/" : k ? "," : "");
                status_append_i64(&row, CVC_COUNT(k, o));
            }
        }
    }
    status_i64(&row, "skip", cvc_skip_applied);
    status_append_text(&row, "/");
    status_append_i64(&row, cvc_skip_refused);
    status_i64(&row, "page", cvc_page_kept);
    return status_end(&row);
}

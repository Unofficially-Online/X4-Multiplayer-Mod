/* UI faction, part: running a record. */

/* ---- Running a record ---- */

/* A record run or skipped into the receipt's hash. */
static void uifac_fold(unsigned slot, unsigned claim, unsigned ran, int32_t result, const char *why) {
    unsigned char b[8];
    b[0] = (unsigned char)slot;
    b[1] = (unsigned char)claim;
    b[2] = (unsigned char)ran;
    b[3] = 0;
    for (unsigned i = 0; i < 4; i++) {
        b[4 + i] = (unsigned char)((uint32_t)result >> (8 * i));
    }
    uifac_hash = pstk_fnv(b, 8, uifac_hash ^ 0x5549464143543131ULL); /* "UIFACT11" */
    if (why) {
        uifac_hash = pstk_fnv((const unsigned char *)why, strlen(why), uifac_hash);
    }
}
/* Where a claimed function is: its guard entry (tests: a stand-in). */
static void *uifac_entry_of(unsigned claim) {
    if (uifac_fn.entry) {
        return uifac_fn.entry(claim);
    }
    return X4B(pnat_base, uiguard_tab[uifac_guard_of[claim]].rva);
}
/* The player slot whose company `owner` is; 0: no player's. */
static unsigned uifac_company_of(uintptr_t owner) {
    for (unsigned slot = 1; owner && slot <= pilot_slot_count && slot <= PILOT_SLOTS; slot++) {
        if ((uintptr_t)uitrade_slot_faction(slot) == owner) {
            return slot;
        }
    }
    return 0;
}
/* A rule ID of a record: a token becomes X4's ID; a positive ID must name a rule of `faction`. `holder`
 * given: another player's company's will do, and it becomes that player's slot. X4's pages offer a company
 * its own rules alone; a mod that knows one player keeps one list for all.
 * 1, 0 and why (skip), -1 and why (stop). */
static int uifac_rule_ok(unsigned kind, int32_t *id, void *faction, unsigned *holder, const char **why) {
    int32_t v = *id;
    if (uifac_is_token(v)) {
        int32_t real = 0;
        if (!uifac_map_find(kind, (uint32_t)v, &real)) {
            InterlockedIncrement64(&uifac_tokens_unknown);
            *why = "token";
            return 0;
        }
        if (!real) {
            *why = "depends";
            return 0;
        }
        v = real;
        *id = v;
    }
    if (v <= 0) {
        return 1; /* none named (-1: the controllable's own setting off), X4 answers it as it does */
    }
    void *owner = NULL;
    int found = uifac_rule_owner(kind, v, &owner);
    if (found < 0) {
        *why = "rules_unreadable";
        return -1;
    }
    if (!found) {
        *why = "gone";
        return 0;
    }
    if (owner != faction) {
        const unsigned whose = holder ? uifac_company_of((uintptr_t)owner) : 0;
        if (!whose) {
            *why = "not_owner";
            return 0;
        }
        InterlockedIncrement64(&uifac_rules.friends);
        *holder = whose;
    }
    return 1;
}
/* Why a fleet unit among the arguments is not the slot's to change; NULL: each is of its company's fleets. */
static const char *uifac_units_refused(const char *spec, const uint64_t a[UIFAC_ARGS], const void *faction) {
    for (unsigned i = 0; spec[i] && i < UIFAC_ARGS; i++) {
        if ((spec[i] != 'U' && spec[i] != 'u') || !a[i]) {
            continue;
        }
        const void *company = uifac_unit_company(a[i]);
        if (company != faction) {
            return company ? "not_owner" : "gone";
        }
    }
    return NULL;
}
/* Slot k's ready record, in the probe's frame during the apply, after the Lua half's subject check. `self` is
 * the slot faction's ID as the Lua half reads it; `refused` the Lua half's verdict or NULL.
 * 1 = X4's function ran, 0 = skipped (the same everywhere), -1 = stop; `what` says which. */
static int uifac_run(unsigned slot, const char *self, const char *refused, char *what, size_t capacity) {
    uifac_rx *x = slot >= 1 && slot <= PILOT_SLOTS ? &uifac_rx_slot[slot - 1] : NULL;
    status_row row = status_begin(what, capacity);
    status_word(&row, "ui_faction_run");
    if (!x || x->state != UIFAC_RX_READY) {
        return -1;
    }
    const uifac_claim *c = &uifac_claims[x->claim];
    x->state = UIFAC_RX_IDLE;
    if (uifac_view_open) {
        status_row row = status_begin(what, capacity);
        status_word(&row, "ui_faction_view_open");
        return -1;
    } /* an apply inside a menu's view: never */
    const char *skip = refused;
    void *faction = NULL;
    uint64_t a[UIFAC_ARGS] = {0};
    uint32_t bits = 0;
    int subject_at = -1;
    unsigned other_at = 0;
    uifac_arena_used = 0;
    if (!skip && (!self || !self[0] || strlen(self) > UIFAC_STRING_MAX)) {
        skip = "no_faction";
    }
    if (!skip) {
        uifac_reader r = {x->buf, x->length, 1 + (c->pred == UIFAC_PRED_TOKEN ? 4u : 0u), NULL, 1, self, 0};
        if (uifac_decode(c, &r, a, &bits, &subject_at) < 0) {
            status_row row = status_begin(what, capacity);
            status_word(&row, "ui_faction_record");
            return -1;
        }
        other_at = r.other_at;
    }
    /* The components, the subject, which the Lua half checked, and another one: gone is the same everywhere, a
     * check that differs stops. */
    for (unsigned i = 0; !skip && i < 2; i++) {
        const int at = i ? (int)other_at : subject_at;
        if (at <= 0) {
            continue;
        }
        unsigned char *component = NULL;
        uint64_t runtime = 0;
        int resolved = uirep_resolve(x->buf + at, &runtime, &component);
        if (resolved < 0) {
            status_row row = status_begin(what, capacity);
            status_word(&row, "ui_ref_mismatch");
            return -1;
        }
        if (!resolved) {
            skip = "gone";
        }
    }
    int relation = 0;
    if (!skip) {
        relation = uifac_slot_relation(slot, &faction);
        if (relation < 0) {
            skip = "no_faction";
        } else if (relation == 0 && strcmp(self, "player")) {
            status_row row = status_begin(what, capacity);
            status_word(&row, "ui_faction_view");
            return -1;
        } /* the two readings differ */
        else if (relation == 1 && !strcmp(self, "player")) {
            status_row row = status_begin(what, capacity);
            status_word(&row, "ui_faction_view");
            return -1;
        }
    }
    if (!skip && c->entity && relation && !pss_slot_ready(slot)) {
        skip = "player_entity";
    }
    /* Faction ID arguments: "player" is the slot's faction; another faction's settings are not the slot's to change. */
    for (unsigned i = 0; !skip && c->spec[i] && i < UIFAC_ARGS; i++) {
        if (c->spec[i] != 'F') {
            continue;
        }
        const char *s = (const char *)(uintptr_t)a[i];
        if (s && !strcmp(s, "player")) {
            a[i] = (uint64_t)(uintptr_t)self;
        } else if (!s || strcmp(s, self)) {
            skip = "not_owner";
        }
    }
    if (!skip) {
        skip = uifac_units_refused(c->spec, a, faction);
    }
    /* An order's place: an order this player made may have come in elsewhere than their menu had it. */
    for (unsigned i = 0; !skip && c->spec[i] && i < UIFAC_ARGS; i++) {
        if (c->spec[i] == 'q') {
            a[i] = uirep_q_map(slot, a[c->subject], (uint32_t)a[i], (uint32_t)(a[i] >> 32));
        }
    }
    /* Rule IDs: a token becomes X4's ID, a named rule must be the slot faction's; a create's is X4's. Another
     * player's company's may be given to a ship of one's own and be brought up to date, in its owner's scope:
     * X4 builds what the list lets through by whose it is. It is not removed and is nobody else's default. */
    unsigned scope_of = slot;
    for (unsigned i = 0; !skip && c->spec[i] && i < UIFAC_ARGS; i++) {
        int32_t *id = NULL, arg = 0;
        switch (c->spec[i]) {
            case 'r':
                arg = (int32_t)a[i];
                id = &arg;
                break;
            case 'B':
                id = (int32_t *)(void *)&((uifac_blacklist *)(uintptr_t)a[i])->id;
                break;
            case 'G':
                id = &((uifac_fightrule *)(uintptr_t)a[i])->id;
                break;
            case 'T':
                id = (int32_t *)(void *)&((uifac_traderule *)(uintptr_t)a[i])->id;
                break;
            default:
                break;
        }
        if (!id) {
            continue;
        }
        if (c->pred == UIFAC_PRED_TOKEN) {
            *id = 0;
            continue;
        }
        const char *why = NULL;
        const int named = c->spec[i] == 'r'; /* by its number alone */
        unsigned holder = slot;
        int ok = uifac_rule_ok(c->kind, id, faction, named && c->subject < 0 ? NULL : &holder, &why);
        if (ok < 0) {
            status_row row = status_begin(what, capacity);
            status_separate(&row);
            status_append_text(&row, "ui_faction_");
            status_append_text(&row, why);
            return -1;
        }
        if (!ok) {
            skip = why;
        }
        if (named) {
            a[i] = (uint64_t)(int64_t)arg;
        } else {
            scope_of = holder;
        }
    }
    if (skip) {
        if (c->pred == UIFAC_PRED_TOKEN && x->token) {
            uifac_map_put(c->kind, x->token, 0); /* its dependants are skipped too */
        }
        uifac_fold(slot, x->claim, 2, 0, skip);
        InterlockedIncrement64(&uifac_skipped);
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
        status_text(&row, "skipped", skip);
        return 0;
    }
    /* The Lua half makes the call, in the slot's scope and with what X4's page does around it: checked, and named. */
    if (c->ret == UIFAC_RET_LUA) {
        const char *says = NULL;
        for (unsigned i = 0; c->spec[i] && i < UIFAC_ARGS; i++) {
            if (c->spec[i] == 's' || c->spec[i] == 'X') {
                says = (const char *)(uintptr_t)a[i];
            }
        }
        uifac_fold(slot, x->claim, 1, 0, NULL);
        InterlockedIncrement64(&uifac_ran);
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
        status_text(&row, "says", says);
        return 1;
    }
    int scope = uitrade_scope_enter(scope_of);
    if (scope < 0) {
        if (c->pred == UIFAC_PRED_TOKEN && x->token) {
            uifac_map_put(c->kind, x->token, 0);
        }
        uifac_fold(slot, x->claim, 2, 0, "no_scope");
        InterlockedIncrement64(&uifac_skipped);
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
        status_text(&row, "skipped", "no_scope");
        return 0;
    }
    if (scope) {
        InterlockedIncrement64(&uifac_scopes);
    } else {
        InterlockedIncrement64(&uifac_scope_same);
    }
    /* Slot k's own player settings (factions mode): X4's player holds slot k's values for the call. */
    int settings = c->entity && relation;
    if (settings && !pss_apply_enter(slot)) {
        uitrade_scope_leave();
        status_row row = status_begin(what, capacity);
        status_word(&row, "player_settings_scope");
        return -1;
    }
    void *entry = uifac_entry_of(x->claim);
    uint64_t result = 0;
    int fault = 0;
    float f;
    memcpy(&f, &bits, 4);
    __try {
        if (c->spec[0] == 'f') {
            ((void (*)(float))entry)(f);
        } else if (c->spec[1] == 'f') {
            ((void (*)(uint64_t, float))entry)(a[0], f);
        } else if (c->spec[1] == 'h') {
            double hold;
            memcpy(&hold, &a[1], sizeof(hold));
            ((void (*)(uint64_t, double))entry)(a[0], hold);
        } else if (!strcmp(c->spec, "IFsffd")) {
            /* SetRelationBoostToFaction: a float in xmm3, a float and a double on the stack. */
            float value, decay;
            double delay;
            memcpy(&value, &a[3], 4);
            memcpy(&decay, &a[4], 4);
            memcpy(&delay, &a[5], 8);
            ((void (*)(uint64_t, const char *, const char *, float, float, double))entry)(
                    a[0], (const char *)(uintptr_t)a[1], (const char *)(uintptr_t)a[2], value, decay, delay);
        } else {
            result = ((uifac_call_fn)entry)(a[0], a[1], a[2], a[3], a[4], a[5]);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    int held = settings ? pss_apply_leave(!fault) : 1;
    int left = uitrade_scope_leave();
    if (fault) {
        status_row row = status_begin(what, capacity);
        status_word(&row, "ui_fault");
        return -1;
    }
    if (!left) {
        status_row row = status_begin(what, capacity);
        status_word(&row, "ui_faction_scope");
        return -1;
    }
    if (!held) {
        status_row row = status_begin(what, capacity);
        status_word(&row, "player_settings_scope");
        return -1;
    }
    int32_t value = c->ret == UIFAC_RET_ID     ? (int32_t)(uint32_t)result
                    : c->ret == UIFAC_RET_BOOL ? (int32_t)(result & 0xffu)
                                               : 0;
    if (c->pred == UIFAC_PRED_TOKEN) {
        uifac_map_put(c->kind, x->token, value);
    }
    uifac_fold(slot, x->claim, 1, value, NULL);
    InterlockedIncrement64(&uifac_ran);
    if (c->ret == UIFAC_RET_VOID) {
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
        status_append_text(&row, scope ? " scope" : "");
        status_append_text(&row, settings ? " settings" : "");
    } else {
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
        status_append_text(&row, scope ? " scope" : "");
        status_append_text(&row, settings ? " settings" : "");
        status_append_text(&row, "=");
        status_append_int(&row, (int)value);
    }
    return 1;
}

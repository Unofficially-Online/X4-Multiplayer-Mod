/* UI missions, part: capture: the UI guard's hook. */

/* ---- Capture: the UI guard's hook asks for every call it would refuse ---- */

/* One row for gate.ui_missions_rows; counted as lost when the ring is full. */
static void uimis_note(unsigned op, unsigned kind, uint64_t id) {
    if (uimis_row_head - uimis_row_tail >= UIMIS_RING) {
        InterlockedIncrement64(&uimis_rows_lost);
        return;
    }
    uimis_row *r = &uimis_rows[uimis_row_head % UIMIS_RING];
    r->tick = stats.issued;
    r->id = id;
    r->op = (unsigned char)op;
    r->kind = (unsigned char)kind;
    ++uimis_row_head;
}
/* Dialog keys and the owner's cancel travel as conversation events with no arguments. */
static int uimis_send_dialog(unsigned kind) {
    if (!uimis_armed || !(uirep_families & UIREP_FAMILY_CONVERSATION)) {
        return 0;
    }
    const unsigned char data[2] = {(unsigned char)kind, 0};
    if (!uirep_push(UIMIS_OP_CONVERSATION, data, sizeof(data))) {
        return 0;
    }
    if (kind < UIMIS_CONV_KINDS) {
        InterlockedIncrement64(&uimis_conv_captured[kind]);
    }
    uimis_note(UIMIS_OP_CONVERSATION, kind, 0);
    return 1;
}

static unsigned uimis_kind_of(const char *name) {
    for (unsigned k = 1; k < UIMIS_KINDS; k++) {
        if (!strcmp(name, uimis_exports[k].name)) {
            return k;
        }
    }
    return 0;
}
/* A conversation entry's wire number: the four globals without components, and the answer; 0 others. */
static unsigned uimis_conv_kind_of(const char *name) {
    for (unsigned k = UIMIS_C_CANCEL; k < UIMIS_CONV_KINDS; k++) {
        if (!strcmp(name, uimis_conv_names[k])) {
            return k; /* the four without components */
        }
    }
    if (!strcmp(name, "RaisePlayerInteractionEvent")) {
        return UIMIS_C_ANSWER; /* the answer to a notification's question */
    }
    return 0;
}
/* A mission offer's interaction (the target monitor's click on an offer: 'missionoffer interaction'):
 * its offer cue as a reference, so that every PC raises the same interaction as the clicking player
 * (the Lua core's apply); any other interaction ID stays refused. */
enum { UIMIS_OFFER_NOT, UIMIS_OFFER_PUSHED, UIMIS_OFFER_REFUSED };
static int uimis_offer_capture(const char *name, int id) {
    unsigned char data[1 + UIMIS_REF];
    const uint64_t cue = uimis_offer_monitor ? mdv_offer_interaction(id) : 0;
    if (!cue) {
        return UIMIS_OFFER_NOT;
    }
    data[0] = UIMIS_C_OFFER;
    if (!uimis_put_cue(data + 1, cue)) {
        InterlockedIncrement64(&uimis_unmapped);
        uirep_note_refusal(name, "offer_cue");
        return UIMIS_OFFER_REFUSED;
    }
    if (!uirep_push(UIMIS_OP_CONVERSATION, data, sizeof(data))) {
        return UIMIS_OFFER_REFUSED;
    }
    InterlockedIncrement64(&uimis_offer_talks);
    uimis_note(UIMIS_OP_CONVERSATION, UIMIS_C_OFFER, cue);
    return UIMIS_OFFER_PUSHED;
}
/* The guard's argument reader, declared by presentation/ui/replay/ui_guard.h. */
static uint64_t uiguard_arg(const uint64_t *frame, unsigned i);
/* 1 = captured (X4's function does not run here, *ret is its answer), 0 = not ours: the guard refuses as before. */
static int uimis_guard(const char *name, int lua, const uint64_t *frame, uint64_t *ret) {
    unsigned char data[UIREP_EVENT_MAX];
    unsigned n = 0;
    *ret = 0;
    if (!uirep_armed || !uimis_armed || !(uirep_families & UIMIS_FAMILIES)) {
        return 0;
    }
    /* Slots 2+ only with missions per player or as the conversation's owner. */
    const int answer =
            lua && (uirep_families & UIREP_FAMILY_CONVERSATION) && uimis_conv_kind_of(name) == UIMIS_C_ANSWER;
    if (answer ? (!cvo_armed && pstk_capture_slot != 1)
        : lua  ? (cvo_armed ? !cvo_may(pstk_capture_slot) : pstk_capture_slot != 1)
               : (pstk_capture_slot != 1 && !mpp_armed)) {
        return 0;
    }
    if (lua) {
        unsigned k = (uirep_families & UIREP_FAMILY_CONVERSATION) ? uimis_conv_kind_of(name) : 0;
        if (!k) {
            return 0;
        }
        data[n++] = (unsigned char)k;
        /* The answer carries the notification's sequence: an interaction ID is this client's own. */
        if (k == UIMIS_C_ANSWER) {
            /* Without conversation owners the conversation that follows is MD's player's: slot 1 only. */
            if (pstk_capture_slot != 1 && !cvo_armed) {
                uirep_note_refusal(name, "slot");
                return 0;
            }
            void *L = (void *)(uintptr_t)uiguard_arg(frame, 0);
            double id = L && uimis_lua_number ? uimis_lua_number(L, 1) : 0.0;
            double seq = id >= 1.0 && id <= 2147483647.0 && floor(id) == id
                                 ? (double)mdv_interaction_seq((int)id)
                                 : 0.0;
            if (!(seq >= 1.0)) {
                /* Not a question: a mission offer's interaction travels as its offer cue */
                const int offer = id >= 1.0 && id <= 2147483647.0 && floor(id) == id
                                          ? uimis_offer_capture(name, (int)id)
                                          : UIMIS_OFFER_NOT;
                if (offer != UIMIS_OFFER_NOT) {
                    return offer == UIMIS_OFFER_PUSHED;
                }
                InterlockedIncrement64(&uimis_unmapped);
                uirep_note_refusal(name, "not_a_question");
                return 0;
            }
            data[n++] = 1;
            data[n++] = 3;
            memcpy(data + n, &seq, 8);
            n += 8;
            if (!uirep_push(UIMIS_OP_CONVERSATION, data, n)) {
                return 0;
            }
            InterlockedIncrement64(&uimis_answers);
            uimis_note(UIMIS_OP_CONVERSATION, k, (uint64_t)seq);
            return 1;
        }
        /* The button, in the core codec's form: count 1, the number tag, the double's bytes. */
        if (k == UIMIS_C_SELECT) {
            void *L = (void *)(uintptr_t)uiguard_arg(frame, 0);
            double button = L && uimis_lua_number ? uimis_lua_number(L, 1) : -1.0;
            if (!(button >= 0.0 && button <= 255.0) || floor(button) != button) {
                InterlockedIncrement64(&uimis_unmapped);
                uirep_note_refusal(name, "argument");
                return 0;
            }
            data[n++] = 1;
            data[n++] = 3;
            memcpy(data + n, &button, 8);
            n += 8;
        } else {
            data[n++] = 0;
        }
        if (!uirep_push(UIMIS_OP_CONVERSATION, data, n)) {
            return 0;
        }
        InterlockedIncrement64(&uimis_conv_captured[k]);
        uimis_note(UIMIS_OP_CONVERSATION, k, 0);
        return 1;
    }
    unsigned k = (uirep_families & UIREP_FAMILY_MISSIONS) ? uimis_kind_of(name) : 0;
    if (!k) {
        return 0;
    }
    uint64_t id = uiguard_arg(frame, 0);
    data[n++] = (unsigned char)k;
    /* SetActiveMission(0), no active mission, travels as a reference of zeros. */
    if (k == UIMIS_ACTIVE && !id) {
        memset(data + n, 0, UIMIS_REF);
        n += UIMIS_REF;
    } else if (!uimis_put_cue(data + n, id)) {
        InterlockedIncrement64(&uimis_unmapped);
        uirep_note_refusal(name, "unmapped");
        return 0;
    } else {
        n += UIMIS_REF;
    }
    /* Another player's mission cue stays theirs; StopBriefing stays allowed so an open briefing can close. */
    if (mpp_armed && id && k != UIMIS_BRIEFING_STOP) {
        const unsigned owner = mpp_mission_owner(id);
        if (owner && owner != pstk_capture_slot) {
            uirep_note_refusal(name, "owner");
            return 0;
        }
    }
    if (k == UIMIS_BRIEFING_START) {
        const char *texture = (const char *)(uintptr_t)uiguard_arg(frame, 1);
        size_t length = texture ? strnlen(texture, UIMIS_TEXTURE_MAX + 1) : 0;
        if (!texture || length > UIMIS_TEXTURE_MAX) {
            uirep_note_refusal(name, "texture");
            return 0;
        }
        data[n++] = (unsigned char)((uiguard_arg(frame, 2) & 0xffu) != 0);
        data[n++] = (unsigned char)length;
        memcpy(data + n, texture, length);
        n += (unsigned)length;
    } else if (k == UIMIS_BRIEFING_STOP) {
        data[n++] = (unsigned char)((uiguard_arg(frame, 1) & 0xffu) != 0);
    }
    if (!uirep_push(UIMIS_OP_MISSION, data, n)) {
        return 0;
    }
    InterlockedIncrement64(&uimis_captured[k]);
    uimis_note(UIMIS_OP_MISSION, k, id);
    if (k == UIMIS_ACTIVE) {
        *ret = 1; /* the menus do not read it; the call took */
    }
    return 1;
}

/* The guard's dispatch (uiguard_claim_by) for the entries the families claim. */
static int uimis_claim(unsigned index, const uint64_t *frame, uint64_t *ret) {
    const uiguard_entry *e = &uiguard_tab[index];
    return uimis_guard(e->name, e->kind == UIGUARD_LUA, frame, ret);
}
/* Claims the families' entries: the five exports with missions, the four conversation functions without
 * components with conversation. 0 and uimis_why when another family holds one; then nothing is claimed. */
static int uimis_claim_entries(void) {
    uiguard_unclaim(uimis_claim);
    for (unsigned i = 0; i < uiguard_count && i < UIGUARD_MAX; i++) {
        const uiguard_entry *e = &uiguard_tab[i];
        int ours = e->kind == UIGUARD_LUA
                           ? ((uirep_families & UIREP_FAMILY_CONVERSATION) && uimis_conv_kind_of(e->name))
                           : ((uirep_families & UIREP_FAMILY_MISSIONS) && uimis_kind_of(e->name));
        if (ours && !uiguard_claim(i, uimis_claim)) {
            static char why[96];
            snprintf(why, sizeof(why), "ui_missions_%s:%s", uiguard_claim_why, e->name);
            uimis_why = why;
            uiguard_unclaim(uimis_claim);
            return 0;
        }
    }
    return 1;
}

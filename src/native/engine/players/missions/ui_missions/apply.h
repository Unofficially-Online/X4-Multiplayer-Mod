/* UI missions, part: validation and the apply of a record. */

/* ---- Validation: the slot, the family, exact lengths ---- */

/* A mission event's length from its kind and arguments, 0 when it cannot be one. */
static unsigned uimis_mission_length(const unsigned char *data, unsigned n) {
    if (!n || !data[0] || data[0] >= UIMIS_KINDS) {
        return 0;
    }
    unsigned at = 1u + UIMIS_REF;
    if (data[0] == UIMIS_BRIEFING_START) {
        if (n < at + 2u || data[at] > 1 || data[at + 1] > UIMIS_TEXTURE_MAX) {
            return 0;
        }
        at += 2u + data[at + 1];
    } else if (data[0] == UIMIS_BRIEFING_STOP) {
        if (n < at + 1u || data[at] > 1) {
            return 0;
        }
        at += 1u;
    }
    return at;
}
/* 1 when slot may send this event of op 0x48 or 0x49 as it is; else 0 and *why. */
static int uimis_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n,
                          const char **why) {
    if (op == UIMIS_OP_MISSION) {
        if (!(uirep_families & UIREP_FAMILY_MISSIONS) || (slot != 1 && !mpp_armed) ||
            uimis_mission_length(data, n) != n) {
            *why = "ui_missions";
            return 0;
        }
        return 1;
    }
    if (op == UIMIS_OP_CONVERSATION) {
        if (!(uirep_families & UIREP_FAMILY_CONVERSATION) || (slot != 1 && !cvo_armed) || n < 2 || !data[0] ||
            (data[0] > UIMIS_CONV_GLOBALS && data[0] != UIMIS_C_HIRE_MONEY && data[0] != UIMIS_C_ANSWER &&
             data[0] != UIMIS_C_SKIPLINE && data[0] != UIMIS_C_OFFER) ||
            (data[0] == UIMIS_C_SKIPLINE && (n != 2 || data[1])) ||
            (data[0] == UIMIS_C_OFFER && n != 1 + UIMIS_REF) ||
            (data[0] == UIMIS_C_ANSWER &&
             ((slot != 1 && !cvo_armed) || n != 11 || data[1] != 1 || data[2] != 3))) {
            *why = "ui_conversation";
            return 0;
        }
        return 1;
    }
    *why = "ui_op";
    return 0;
}

/* ---- Apply ---- */

/* Only the opener's client draws the briefing into the widget it named. */
static const char *uimis_briefing_texture(unsigned slot, unsigned own, const unsigned char *data,
                                          char out[UIMIS_TEXTURE_MAX + 1]) {
    const unsigned at = 1u + UIMIS_REF;
    if (slot != own) {
        memcpy(out, uimis_hidden_texture, sizeof(uimis_hidden_texture));
        return out;
    }
    memcpy(out, data + at + 2, data[at + 1]);
    out[data[at + 1]] = 0;
    return out;
}

/* One mission event, on every PC in the probe's frame: 1 and X4's answer in what; 0 and why nothing ran
 * (gone: the same everywhere); -1 stops (a reference that differs, a bad decode). */
static int uimis_run(unsigned slot, const unsigned char *data, unsigned n, char *what, size_t capacity) {
    uint64_t id = 0;
    int resolved = 1;
    snprintf(what, capacity, "refused");
    if ((slot != 1 && !mpp_armed) || !(uirep_families & UIREP_FAMILY_MISSIONS) ||
        uimis_mission_length(data, n) != n) {
        snprintf(what, capacity, "decode");
        return -1;
    }
    unsigned k = data[0];
    int none = k == UIMIS_ACTIVE && !memcmp(data + 1, "\0\0\0\0\0\0\0\0\0\0\0\0", UIMIS_REF);
    if (!none) {
        resolved = uimis_resolve(data + 1, &id);
    }
    if (resolved < 0) {
        snprintf(what, capacity, "ref_mismatch");
        return -1;
    }
    if (!resolved) {
        InterlockedIncrement64(&uimis_gone);
        InterlockedIncrement64(&uirep_stale);
        snprintf(what, capacity, "%s:gone", uimis_exports[k].name);
        return 0;
    }
    /* Another player's mission cue stays theirs; StopBriefing stays allowed so an open briefing can close. */
    if (mpp_armed && !none && k != UIMIS_BRIEFING_STOP) {
        const unsigned owner = mpp_mission_owner(id);
        if (owner && owner != slot) {
            snprintf(what, capacity, "%s:owner", uimis_exports[k].name);
            return 0;
        }
    }
    /* A dead player's click runs nowhere (their player has no ship, zone or place for a mission's script to read);
     * dead is the simulation's own state, the same on every client. An open briefing may close. */
    if (slot != 1 && k != UIMIS_BRIEFING_STOP && pilot_slots[slot - 1].dead) {
        snprintf(what, capacity, "%s:dead", uimis_exports[k].name);
        return 0;
    }
    if (!uimis_fn[k]) {
        snprintf(what, capacity, "no_function");
        return -1;
    }
    static char texture[UIMIS_TEXTURE_MAX + 1];
    uint64_t a1 = 0, a2 = 0, result;
    if (k == UIMIS_BRIEFING_START) {
        unsigned at = 1u + UIMIS_REF;
        a2 = data[at];
        a1 = (uint64_t)(uintptr_t)uimis_briefing_texture(slot, mpp_local_slot(), data, texture);
    } else if (k == UIMIS_BRIEFING_STOP) {
        a1 = data[1u + UIMIS_REF];
    }
    /* A click on a mission ends the clicking player's own course; a call of slot 1's runs on the mission every client
     * has as slot 1's active one, never on this client's course. */
    if (k == UIMIS_ACTIVE) {
        mpp_course_end(slot);
    }
    const unsigned lent = slot == 1 && k == UIMIS_ABORT ? mpp_a1_enter(0) : 0;
    /* Slot k's call in slot k's scope: MD's player is slot k's in what it reaches. */
    if (slot != 1 && !mpp_call_enter(slot)) {
        snprintf(what, capacity, "mpp_scope");
        return -1;
    }
    result = uimis_fn[k](id, a1, a2);
    if (lent) {
        mpp_a1_leave();
    }
    if (slot != 1 && !mpp_call_leave(slot)) {
        snprintf(what, capacity, "mpp_leave");
        return -1;
    }
    InterlockedIncrement64(&uimis_applied);
    if (k == UIMIS_ACTIVE) {
        snprintf(what, capacity, "%s(%llu)=%u", uimis_exports[k].name, (unsigned long long)id,
                 (unsigned)(result & 0xffu));
    } else if (k == UIMIS_BRIEFING_START) {
        snprintf(what, capacity, "%s(%llu,%s,%u)", uimis_exports[k].name, (unsigned long long)id, texture,
                 (unsigned)a2);
    } else if (k == UIMIS_BRIEFING_STOP) {
        snprintf(what, capacity, "%s(%llu,%u)", uimis_exports[k].name, (unsigned long long)id, (unsigned)a1);
    } else {
        snprintf(what, capacity, "%s(%llu)", uimis_exports[k].name, (unsigned long long)id);
    }
    return 1;
}

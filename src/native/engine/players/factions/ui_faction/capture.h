/* UI faction, part: capture: the guard's hook. */

/* ---- Capture: the guard's hook, a local phase of this client's UI ---- */

/* A record being written; why is set at the first failure and stops every later write. */
static void uifac_put(uifac_writer *w, const void *p, unsigned k) {
    if (w->why) {
        return;
    }
    if (k > w->cap - w->n) {
        w->why = "too_long";
        return;
    }
    memcpy(w->b + w->n, p, k);
    w->n += k;
}
static void uifac_put8(uifac_writer *w, unsigned v) {
    unsigned char b = (unsigned char)v;
    uifac_put(w, &b, 1);
}
static void uifac_put32(uifac_writer *w, uint32_t v) {
    unsigned char b[4];
    for (unsigned i = 0; i < 4; i++) {
        b[i] = (unsigned char)(v >> (8 * i));
    }
    uifac_put(w, b, 4);
}
static int uifac_read(const void *from, void *to, size_t n, uifac_writer *w) {
    if (w->why) {
        return 0;
    }
    if (!from || !read_local(from, to, n)) {
        w->why = "memory";
        return 0;
    }
    return 1;
}
/* A C string from the menu's memory, by guarded reads: 1, or 0 when unreadable or too long. */
static int uifac_cstr(const char *s, char *out, unsigned *length) {
    unsigned n = 0;
    while (s) {
        unsigned char chunk[32];
        unsigned want = 32;
        if (!read_local(s + n, chunk, want)) {
            if (!read_local(s + n, chunk, 1)) {
                return 0;
            }
            want = 1;
        }
        for (unsigned i = 0; i < want; i++) {
            if (!chunk[i]) {
                out[n] = 0;
                *length = n;
                return 1;
            }
            if (n >= UIFAC_STRING_MAX) {
                return 0;
            }
            out[n++] = (char)chunk[i];
        }
    }
    return 0;
}
static void uifac_string(uifac_writer *w, const char *s, int nullable) {
    char text[UIFAC_STRING_MAX + 1];
    unsigned length = 0;
    if (w->why) {
        return;
    }
    if (!s) {
        if (nullable) {
            uifac_put8(w, UIFAC_STR_NULL);
        } else {
            w->why = "string";
        }
        return;
    }
    if (!uifac_cstr(s, text, &length)) {
        w->why = "string";
        return;
    }
    uifac_put8(w, length);
    uifac_put(w, text, length);
}
/* Another faction's ID; a player's company is not one: a war between players is not a click of the faction page. */
static void uifac_other_faction(uifac_writer *w, const char *s) {
    const unsigned from = w->n + 1;
    uifac_string(w, s, 0);
    if (w->why) {
        return;
    }
    const char *const id = (const char *)w->b + from;
    const unsigned n = w->n - from;
    if ((n == sizeof(UIFAC_HOSTS) - 1 && !memcmp(id, UIFAC_HOSTS, n)) ||
        (n >= sizeof(UIFAC_POOL) - 1 && !memcmp(id, UIFAC_POOL, sizeof(UIFAC_POOL) - 1))) {
        w->why = "company";
    }
}
static unsigned uifac_count(uint64_t v, uifac_writer *w) {
    if (v > UIFAC_ARRAY_MAX) {
        if (!w->why) {
            w->why = "array";
        }
        return 0;
    }
    return (unsigned)v;
}
static void uifac_strings(uifac_writer *w, const char *const *list, uint64_t count) {
    unsigned n = uifac_count(count, w);
    if (n && !list && !w->why) {
        w->why = "array";
    }
    uifac_put8(w, n);
    for (unsigned i = 0; i < n && !w->why; i++) {
        const char *s = NULL;
        if (uifac_read(list + i, &s, 8, w)) {
            uifac_string(w, s, 0);
        }
    }
}
/* A float argument in xmm0..3, where the guard's shared routine saved them below the frame. */
static uint32_t uifac_xmm(const uint64_t *frame, unsigned i) {
    uint32_t v = 0;
    memcpy(&v, (const unsigned char *)frame - 0x40 + 16 * i, 4);
    return v;
}
/* The call's arguments into the record, by the claim's spec: 1, or 0 and w->why. */
static int uifac_encode(const uifac_claim *c, const uint64_t *frame, uifac_writer *w) {
    for (unsigned i = 0; c->spec[i] && !w->why; i++) {
        uint64_t a = uiguard_arg(frame, i);
        switch (c->spec[i]) {
            case 'C':
                uifac_put8(w, a != 0);
                if (!a) {
                    break;
                } /* else as a component */
                __attribute__((fallthrough));
            case 'I':
                if (!a || !uirep_component(a) || !uirep_check_of(a)) {
                    w->why = "unmapped";
                } else {
                    unsigned char ref[UIREP_REF];
                    uirep_put_ref(ref, a);
                    uifac_put(w, ref, UIREP_REF);
                }
                break;
            case 'U':
            case 'u':
                if (!uifac_unit_company(a) && (a || c->spec[i] == 'U')) {
                    w->why = "unmapped";
                    break;
                }
                uifac_put32(w, (uint32_t)a);
                uifac_put32(w, (uint32_t)(a >> 32));
                break;
            case 'r':
            case 'i':
                uifac_put32(w, (uint32_t)a);
                break;
            case 's':
            case 'F':
                uifac_string(w, (const char *)(uintptr_t)a, 0);
                break;
            case 'X':
                uifac_other_faction(w, (const char *)(uintptr_t)a);
                break;
            case 'w': {
                char reason[UIFAC_STRING_MAX + 1];
                unsigned length = 0;
                if (!uifac_cstr((const char *)(uintptr_t)a, reason, &length) ||
                    strcmp(reason, UIFAC_WAR_REASON)) {
                    w->why = "no_war";
                }
                break;
            }
            case 'v': {
                const float step = UIFAC_WAR_STEP;
                const uint32_t given = uifac_xmm(frame, i);
                if (memcmp(&given, &step, sizeof(given))) {
                    w->why = "no_war";
                }
                break;
            }
            case 'b':
                uifac_put8(w, (a & 0xffu) != 0);
                break;
            case 'f':
                uifac_put32(w, i >= 4 ? (uint32_t)a : uifac_xmm(frame, i));
                break;
            case 'd':
                if (i < 4) {
                    w->why = "double";
                } else {
                    uifac_put32(w, (uint32_t)a);
                    uifac_put32(w, (uint32_t)(a >> 32));
                }
                break;
            case 'n':
            case 'H':
                break;
            case 'h': {
                double asked = 0;
                memcpy(&asked, (const unsigned char *)frame - 0x40 + 16 * i, sizeof(asked));
                if (!(asked > 0 && asked <= UIFAC_PAD_HOLD)) {
                    w->why = "duration";
                }
                break;
            }
            case 'P': {
                uint32_t place[UIFAC_PLACE];
                if (uifac_read((const void *)(uintptr_t)a, place, sizeof(place), w)) {
                    for (unsigned e = 0; e < UIFAC_PLACE; e++) {
                        uifac_put32(w, place[e]);
                    }
                }
                break;
            }
            case 'B': {
                uifac_blacklist b;
                if (!uifac_read((const void *)(uintptr_t)a, &b, sizeof(b), w)) {
                    break;
                }
                uifac_put32(w, b.id);
                uifac_string(w, b.type, 0);
                uifac_string(w, b.name, 0);
                uifac_put8(w, b.usemacrowhitelist != 0);
                uifac_strings(w, b.macros, b.nummacros);
                uifac_put8(w, b.usefactionwhitelist != 0);
                uifac_strings(w, b.factions, b.numfactions);
                uifac_string(w, b.relation, 1);
                uifac_put8(w, b.hazardous != 0);
                break;
            }
            case 'G': {
                uifac_fightrule g;
                if (!uifac_read((const void *)(uintptr_t)a, &g, sizeof(g), w)) {
                    break;
                }
                unsigned n = uifac_count(g.numfactions, w);
                if (n && !g.factions && !w->why) {
                    w->why = "array";
                }
                uifac_put32(w, (uint32_t)g.id);
                uifac_string(w, g.name, 0);
                uifac_put8(w, n);
                for (unsigned e = 0; e < n && !w->why; e++) {
                    uifac_fsetting s;
                    if (!uifac_read(g.factions + e, &s, sizeof(s), w)) {
                        break;
                    }
                    uifac_string(w, s.faction, 0);
                    uifac_string(w, s.civilian, 1);
                    uifac_string(w, s.military, 1);
                }
                break;
            }
            case 'T': {
                uifac_traderule t;
                if (!uifac_read((const void *)(uintptr_t)a, &t, sizeof(t), w)) {
                    break;
                }
                uifac_put32(w, t.id);
                uifac_string(w, t.name, 0);
                uifac_strings(w, t.factions, t.numfactions);
                uifac_put8(w, t.iswhitelist != 0);
                break;
            }
            case 'L': {
                uifac_logo l;
                if (!uifac_read((const void *)(uintptr_t)a, &l, sizeof(l), w)) {
                    break;
                }
                uifac_string(w, l.file, 0); /* X4 reads it without a look */
                uifac_string(w, l.icon, 1);
                uifac_put8(w, l.ispersonal != 0);
                break;
            }
            case 'q': /* with the orders of this player's this PC has seen made, as an event of the queue family */
                if (a > UINT32_MAX) {
                    w->why = "index";
                    break;
                }
                uifac_put32(w, (uint32_t)a);
                uifac_put32(w, uirep_q_own_applied());
                break;
            case 'W': {
                const unsigned n = uifac_count((uint32_t)uiguard_arg(frame, i + 1), w);
                uifac_put8(w, n);
                for (unsigned e = 0; e < n && !w->why; e++) {
                    uifac_weapon v;
                    if (!uifac_read((const uifac_weapon *)(uintptr_t)a + e, &v, sizeof(v), w)) {
                        break;
                    }
                    uifac_string(w, v.id, 0);
                    uifac_put8(w, v.active != 0);
                }
                break;
            }
            case 'O': {
                unsigned n = uifac_count(uiguard_arg(frame, i + 1), w);
                if (n && !a && !w->why) {
                    w->why = "array";
                }
                uifac_put8(w, n);
                for (unsigned e = 0; e < n && !w->why; e++) {
                    uifac_supply s;
                    if (!uifac_read((const uifac_supply *)(uintptr_t)a + e, &s, sizeof(s), w)) {
                        break;
                    }
                    uifac_string(w, s.macro, 1);
                    uifac_put32(w, (uint32_t)s.amount);
                }
                break;
            }
            default:
                w->why = "spec";
                break;
        }
    }
    return !w->why;
}
/* A whole record goes out as parts, all of them or none: 1, or 0 and why (nothing ran anywhere). */
static int uifac_send(const unsigned char *record, unsigned n, const char **why) {
    unsigned parts = (n + UIFAC_PART_DATA - 1) / UIFAC_PART_DATA, pushed = 0;
    if (!n || parts > UIFAC_PARTS_MAX) {
        *why = "too_long";
        return 0;
    }
    if (UIREP_QUEUE - uirep_queue_count < parts) {
        *why = "queue_full";
        return 0;
    }
    for (unsigned p = 0; p < parts; p++) {
        unsigned char part[UIREP_EVENT_MAX];
        unsigned at = p * UIFAC_PART_DATA, k = n - at < UIFAC_PART_DATA ? n - at : UIFAC_PART_DATA;
        part[0] = uifac_seq;
        part[1] = (unsigned char)p;
        part[2] = (unsigned char)parts;
        memcpy(part + UIFAC_PART_HEAD, record + at, k);
        if (!uirep_push(UIFAC_OP_PART, part, UIFAC_PART_HEAD + k)) {
            break;
        }
        ++pushed;
    }
    ++uifac_seq;
    if (pushed != parts) {
        InterlockedIncrement64(&uifac_dropped);
        *why = pushed ? "torn" : "refused";
        return 0;
    }
    InterlockedIncrement64(&uifac_records_out);
    InterlockedExchangeAdd64(&uifac_parts_out, (LONG64)parts);
    return 1;
}
/* One of X4's readers in a local phase: a number a create of ours answered becomes X4's, and X4's function
 * answers for it. 0: nothing of ours, or not known yet: X4's function is asked as it was. */
static int uifac_read_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    for (unsigned r = 0; r < UIFAC_READS; r++) {
        if (uifac_rules.read_of[r] != index) {
            continue;
        }
        const int32_t token = (int32_t)uiguard_arg(frame, uifac_reads[r].id_at);
        int32_t id = 0;
        if (!uifac_is_token(token) || !uifac_map_find(uifac_reads[r].kind, (uint32_t)token, &id)) {
            return 0;
        }
        const uint64_t real = (uint32_t)id;
        uint64_t (*ask)(uint64_t, uint64_t) =
                (uint64_t(*)(uint64_t, uint64_t))X4B(pnat_base, uiguard_tab[index].rva);
        *ret = uifac_reads[r].id_at ? ask(uiguard_arg(frame, 0), real) : ask(real, 0);
        InterlockedIncrement64(&uifac_rules.reads);
        return 1;
    }
    return 0;
}
/* In a script's word that is nobody's, a call about a thing of this player's company goes out from here,
 * though `answerer`'s PC gives the answer: sent from there it is another company's thing and refused. */
static int uifac_owners_call(const uifac_claim *c, const uint64_t *frame, unsigned slot, unsigned answerer) {
    if (!answerer || !uirep_owners_word || c->subject < 0 || c->pred == UIFAC_PRED_TOKEN) {
        return 0;
    }
    const uintptr_t mine = (uintptr_t)uitrade_slot_faction(slot);
    if (!mine || mine == (uintptr_t)uitrade_slot_faction(answerer)) {
        return 0;
    }
    unsigned char *const thing = uirep_component(uiguard_arg(frame, (unsigned)c->subject));
    return thing && (uintptr_t)uitrade_owner(thing) == mine;
}
/* The claimed call in a local phase: 1 = handled (*ret the menu's answer); X4's function never runs here.
 * A refusal answers 0 and is a row of this client (UI_FACTION_REFUSED) with the info line. */
static int uifac_claim_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    const uifac_claim *c = index < UIGUARD_MAX ? uifac_claim_at[index] : NULL;
    if (!uifac_armed || !(uirep_families & UIREP_FAMILY_FACTION)) {
        return 0;
    }
    if (!c) {
        return uifac_read_decide(index, frame, ret);
    }
    unsigned slot = pstk_capture_slot;
    void *faction = NULL;
    const int record_of = c->spec[0] == 'H'; /* captured or refused: the page reads the struct */
    *ret = record_of ? uiguard_empty_record(index, frame) : 0;
    if (slot < 1 || slot > PILOT_SLOTS) {
        uifac_note(c->name, "slot");
        return 1;
    }
    /* X4's page asks for its pad every 4 s: the last word of this PC still holds it. */
    const int pad = !strcmp(c->spec, "Ih");
    if (pad && uiguard_arg(frame, 0) == uifac_pad && stats.issued < uifac_pad_again) {
        return 1;
    }
    if (c->entity) {
        int relation = uifac_slot_relation(slot, &faction);
        if (relation < 0 || (relation && !pss_slot_ready(slot))) {
            uifac_note(c->name, relation < 0 ? "no_faction" : "player_entity");
            return 1;
        }
    }
    static unsigned char record[UIFAC_RECORD_MAX];
    uifac_writer w = {record, 0, sizeof(record), NULL};
    uint32_t token = 0;
    const unsigned answerer = uirep_answerer(); /* another PC makes this one for all, or has made it */
    uifac_put8(&w, (unsigned)(c - uifac_claims));
    if (c->pred == UIFAC_PRED_TOKEN) {
        token = answerer ? uifac_token_theirs(answerer, uirep_take_made())
                         : uifac_token_of(slot, uifac_token_seq + 1u);
        uifac_put32(&w, token);
    }
    const char *why = NULL;
    if (!uifac_encode(c, frame, &w)) {
        uifac_note(c->name, w.why);
        return 1;
    }
    const int owners = uifac_owners_call(c, frame, slot, answerer);
    /* as this PC's own answer: counted, and waiting before its window opens */
    const int answerers = owners ? uirep_mute_slot(-1) : 0;
    const int sent = uifac_send(record, w.n, &why);
    if (owners) {
        (void)uirep_mute_slot(answerers);
        InterlockedIncrement64(&uifac_rules.owners);
    }
    if (!sent) {
        uifac_note(c->name, why);
        return 1;
    }
    if (token && !answerer) {
        ++uifac_token_seq;
    }
    if (pad) {
        uifac_pad = uiguard_arg(frame, 0);
        uifac_pad_again = stats.issued + UIFAC_PAD_AGAIN;
    } else if (!strcmp(c->name, "RemoveDockingBayReservation")) {
        uifac_pad = 0;
    }
    InterlockedIncrement64(&uifac_captured);
    if (!record_of) {
        *ret = c->pred == UIFAC_PRED_TOKEN ? token : c->pred == UIFAC_PRED_TRUE ? 1 : 0;
    }
    return 1;
}

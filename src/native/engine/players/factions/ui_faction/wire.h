/* UI faction, part: the wire: every client. */

/* ---- The wire: every client ---- */

/* The replay's check of a part event: this family's op, a sane part index and count. */
static int uifac_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n,
                          const char **why) {
    (void)slot;
    if (op != UIFAC_OP_PART || !(uirep_families & UIREP_FAMILY_FACTION) || n <= UIFAC_PART_HEAD || !data[2] ||
        data[2] > UIFAC_PARTS_MAX || data[1] >= data[2]) {
        *why = "ui_faction";
        return 0;
    }
    return 1;
}
static __attribute__((aligned(16))) unsigned char uifac_arena[4 * UIFAC_RECORD_MAX];
static unsigned uifac_arena_used;
static unsigned uifac_g8(uifac_reader *r) {
    if (r->why) {
        return 0;
    }
    if (r->at >= r->n) {
        r->why = "truncated";
        return 0;
    }
    return r->b[r->at++];
}
static uint32_t uifac_g32(uifac_reader *r) {
    uint32_t v = 0;
    for (unsigned i = 0; i < 4; i++) {
        v |= (uint32_t)uifac_g8(r) << (8 * i);
    }
    return v;
}
/* A byte that is 0 or 1; 0 and "bool" for another. */
static unsigned uifac_flag(uifac_reader *r) {
    unsigned v = uifac_g8(r);
    if (v > 1) {
        r->why = "bool";
        return 0;
    }
    return v;
}
static void *uifac_alloc(uifac_reader *r, size_t n) {
    size_t need = (n + 15) & ~(size_t)15;
    if (r->why || !r->run) {
        return NULL;
    }
    if (need > sizeof(uifac_arena) - uifac_arena_used) {
        r->why = "arena";
        return NULL;
    }
    void *p = uifac_arena + uifac_arena_used;
    uifac_arena_used += (unsigned)need;
    memset(p, 0, n);
    return p;
}
static const char *uifac_gstring(uifac_reader *r, int nullable, int faction) {
    unsigned length = uifac_g8(r);
    if (r->why) {
        return NULL;
    }
    if (length == UIFAC_STR_NULL) {
        if (!nullable) {
            r->why = "string";
        }
        return NULL;
    }
    if (length > r->n - r->at) {
        r->why = "truncated";
        return NULL;
    }
    const unsigned char *s = r->b + r->at;
    r->at += length;
    if (!r->run) {
        return NULL;
    }
    if (faction && r->self && length == 6 && !memcmp(s, "player", 6)) {
        return r->self;
    }
    char *out = uifac_alloc(r, length + 1);
    if (out) {
        memcpy(out, s, length);
        out[length] = 0;
    }
    return out;
}
static const char **uifac_gstrings(uifac_reader *r, uint32_t *count, int faction) {
    unsigned n = uifac_g8(r);
    *count = n;
    const char **list = n ? uifac_alloc(r, sizeof(char *) * n) : NULL;
    for (unsigned i = 0; i < n && !r->why; i++) {
        const char *s = uifac_gstring(r, 0, faction);
        if (list) {
            list[i] = s;
        }
    }
    return list;
}
/* The arguments of claim c (a[i] by spec; *subject_at: the subject's reference in the record, or -1). */
static int uifac_decode(const uifac_claim *c, uifac_reader *r, uint64_t a[UIFAC_ARGS], uint32_t *float_bits,
                        int *subject_at) {
    *subject_at = -1;
    for (unsigned i = 0; c->spec[i] && i < UIFAC_ARGS && !r->why; i++) {
        switch (c->spec[i]) {
            case 'C':
                if (!uifac_flag(r)) {
                    break;
                } /* else as a component */
                __attribute__((fallthrough));
            case 'I':
                if (c->subject == (signed char)i) {
                    *subject_at = (int)r->at;
                } else {
                    r->other_at = r->at;
                }
                if (UIREP_REF > r->n - r->at) {
                    r->why = "truncated";
                    break;
                }
                {
                    uint32_t check = 0;
                    a[i] = uirep_get_ref(r->b + r->at, &check);
                }
                r->at += UIREP_REF;
                break;
            case 'r':
            case 'i':
                a[i] = (uint64_t)(int64_t)(int32_t)uifac_g32(r);
                break;
            case 's':
            case 'X':
                a[i] = (uint64_t)(uintptr_t)uifac_gstring(r, 0, 0);
                break;
            case 'F':
                a[i] = (uint64_t)(uintptr_t)uifac_gstring(r, 0, 0);
                break; /* checked and rewritten by the run */
            case 'b':
                a[i] = uifac_flag(r);
                break;
            case 'f':
                *float_bits = uifac_g32(r);
                a[i] = *float_bits;
                break;
            case 'd':
            case 'U':
            case 'u': {
                const uint64_t low = uifac_g32(r);
                a[i] = low | ((uint64_t)uifac_g32(r) << 32);
                if (c->spec[i] == 'U' && !a[i] && !r->why) {
                    r->why = "unit";
                }
                break;
            }
            case 'n':
            case 'H':
            case 'w':
            case 'v':
                break;
            case 'h': {
                const double hold = UIFAC_PAD_HOLD;
                memcpy(&a[i], &hold, sizeof(hold));
                break;
            }
            case 'P': {
                uint32_t *const place = uifac_alloc(r, UIFAC_PLACE * sizeof(*place));
                for (unsigned e = 0; e < UIFAC_PLACE; e++) {
                    const uint32_t v = uifac_g32(r);
                    if (place) {
                        place[e] = v;
                    }
                }
                a[i] = (uint64_t)(uintptr_t)place;
                break;
            }
            case 'B': {
                uifac_blacklist *b = uifac_alloc(r, sizeof(*b)), t;
                memset(&t, 0, sizeof(t));
                t.id = uifac_g32(r);
                t.type = uifac_gstring(r, 0, 0);
                t.name = uifac_gstring(r, 0, 0);
                t.usemacrowhitelist = (unsigned char)uifac_g8(r);
                t.macros = uifac_gstrings(r, &t.nummacros, 0);
                t.usefactionwhitelist = (unsigned char)uifac_g8(r);
                t.factions = uifac_gstrings(r, &t.numfactions, 1);
                t.relation = uifac_gstring(r, 1, 0);
                t.hazardous = (unsigned char)uifac_g8(r);
                if (!r->why && (t.usemacrowhitelist > 1 || t.usefactionwhitelist > 1 || t.hazardous > 1)) {
                    r->why = "bool";
                }
                if (b) {
                    *b = t;
                }
                a[i] = (uint64_t)(uintptr_t)b;
                break;
            }
            case 'G': {
                uifac_fightrule *g = uifac_alloc(r, sizeof(*g)), t;
                memset(&t, 0, sizeof(t));
                t.id = (int32_t)uifac_g32(r);
                t.name = uifac_gstring(r, 0, 0);
                t.numfactions = uifac_g8(r);
                t.factions = t.numfactions ? uifac_alloc(r, sizeof(uifac_fsetting) * t.numfactions) : NULL;
                for (unsigned e = 0; e < t.numfactions && !r->why; e++) {
                    uifac_fsetting s;
                    s.faction = uifac_gstring(r, 0, 1);
                    s.civilian = uifac_gstring(r, 1, 0);
                    s.military = uifac_gstring(r, 1, 0);
                    if (t.factions) {
                        t.factions[e] = s;
                    }
                }
                if (g) {
                    *g = t;
                }
                a[i] = (uint64_t)(uintptr_t)g;
                break;
            }
            case 'T': {
                uifac_traderule *t = uifac_alloc(r, sizeof(*t)), v;
                memset(&v, 0, sizeof(v));
                v.id = uifac_g32(r);
                v.name = uifac_gstring(r, 0, 0);
                v.factions = uifac_gstrings(r, &v.numfactions, 1);
                v.iswhitelist = (unsigned char)uifac_g8(r);
                if (!r->why && v.iswhitelist > 1) {
                    r->why = "bool";
                }
                if (t) {
                    *t = v;
                }
                a[i] = (uint64_t)(uintptr_t)t;
                break;
            }
            case 'L': {
                uifac_logo *l = uifac_alloc(r, sizeof(*l)), v;
                memset(&v, 0, sizeof(v));
                v.file = uifac_gstring(r, 0, 0);
                v.icon = uifac_gstring(r, 1, 0);
                v.ispersonal = (unsigned char)uifac_g8(r);
                if (!r->why && v.ispersonal > 1) {
                    r->why = "bool";
                }
                if (l) {
                    *l = v;
                }
                a[i] = (uint64_t)(uintptr_t)l;
                break;
            }
            case 'q': {
                const uint32_t place = uifac_g32(r), seen = uifac_g32(r);
                a[i] = place | ((uint64_t)seen << 32); /* the run finds the order's place now */
                break;
            }
            case 'W': {
                const unsigned n = uifac_g8(r);
                uifac_weapon *const list = n ? uifac_alloc(r, sizeof(*list) * n) : NULL;
                for (unsigned e = 0; e < n && !r->why; e++) {
                    uifac_weapon v = {0};
                    v.id = uifac_gstring(r, 0, 0);
                    v.active = (unsigned char)uifac_flag(r);
                    if (list) {
                        list[e] = v;
                    }
                }
                a[i] = (uint64_t)(uintptr_t)list;
                if (c->spec[i + 1] == 'n' && i + 1 < UIFAC_ARGS) {
                    a[i + 1] = n;
                } else if (!r->why) {
                    r->why = "spec";
                }
                break;
            }
            case 'O': {
                unsigned n = uifac_g8(r);
                uifac_supply *s = n ? uifac_alloc(r, sizeof(*s) * n) : NULL;
                for (unsigned e = 0; e < n && !r->why; e++) {
                    uifac_supply v;
                    v.macro = uifac_gstring(r, 1, 0);
                    v.amount = (int32_t)uifac_g32(r);
                    if (s) {
                        s[e] = v;
                    }
                }
                a[i] = (uint64_t)(uintptr_t)s;
                if (c->spec[i + 1] == 'n' && i + 1 < UIFAC_ARGS) {
                    a[i + 1] = n;
                } else if (!r->why) {
                    r->why = "spec";
                }
                break;
            }
            default:
                r->why = "spec";
                break;
        }
    }
    return r->why ? -1 : 1;
}
static uifac_rx uifac_rx_slot[PILOT_SLOTS];
/* The record's head and whole walk: 1 well-formed (claim, token, subject), 0 malformed. */
static int uifac_record_ok(uifac_rx *x, unsigned slot) {
    if (!x->length || x->buf[0] >= UIFAC_CLAIMS) {
        return 0;
    }
    const uifac_claim *c = &uifac_claims[x->buf[0]];
    uifac_reader r = {x->buf, x->length, 1, NULL, 0, NULL, 0};
    x->claim = x->buf[0];
    x->token = 0;
    if (c->pred == UIFAC_PRED_TOKEN) {
        x->token = uifac_g32(&r);
        if (r.why || !uifac_is_token((int32_t)x->token) || ((x->token >> 16) & 0xffu) != slot ||
            !(x->token & 0xffffu)) {
            return 0;
        }
    }
    uint64_t a[UIFAC_ARGS] = {0};
    uint32_t bits = 0;
    if (uifac_decode(c, &r, a, &bits, &x->subject_at) < 0 || r.at != x->length) {
        return 0;
    }
    return 1;
}
/* One part at its apply: 1 the record is whole and well-formed, 0 more to come, -1 dropped as torn (the
 * same everywhere), -2 stop (malformed, a record the Lua half did not run). */
static int uifac_part(unsigned slot, const unsigned char *data, unsigned n, const char **why) {
    *why = NULL;
    if (slot < 1 || slot > PILOT_SLOTS || !uifac_armed ||
        !uifac_event_ok(slot, UIFAC_OP_PART, data, n, why)) {
        if (!*why) {
            *why = "ui_faction";
        }
        return -2;
    }
    uifac_rx *x = &uifac_rx_slot[slot - 1];
    unsigned seq = data[0], index = data[1], count = data[2], length = n - UIFAC_PART_HEAD;
    InterlockedIncrement64(&uifac_parts_in);
    if (x->state == UIFAC_RX_READY) {
        *why = "ui_faction_overlap";
        return -2;
    }
    if (index == 0) {
        if (x->state == UIFAC_RX_PARTS) {
            InterlockedIncrement64(&uifac_torn);
        }
        x->state = UIFAC_RX_PARTS;
        x->seq = (unsigned char)seq;
        x->count = (unsigned char)count;
        x->next = 0;
        x->length = 0;
    } else if (x->state != UIFAC_RX_PARTS || seq != x->seq || index != x->next || count != x->count) {
        if (x->state == UIFAC_RX_PARTS) {
            InterlockedIncrement64(&uifac_torn);
        }
        x->state = UIFAC_RX_IDLE;
        *why = "torn";
        return -1;
    }
    if (length > sizeof(x->buf) - x->length) {
        x->state = UIFAC_RX_IDLE;
        *why = "ui_faction_record";
        return -2;
    }
    memcpy(x->buf + x->length, data + UIFAC_PART_HEAD, length);
    x->length += length;
    ++x->next;
    if (x->next < x->count) {
        return 0;
    }
    if (!uifac_record_ok(x, slot)) {
        x->state = UIFAC_RX_IDLE;
        *why = "ui_faction_record";
        return -2;
    }
    x->state = UIFAC_RX_READY;
    InterlockedIncrement64(&uifac_records_in);
    return 1;
}
/* The ready record's claim and subject: 1 resolved (*runtime), 0 it names none, 2 gone (the same
 * everywhere), -1 the identities differ (stop). */
static int uifac_ready_subject(unsigned slot, const char **name, uint64_t *runtime) {
    uifac_rx *x = slot >= 1 && slot <= PILOT_SLOTS ? &uifac_rx_slot[slot - 1] : NULL;
    *runtime = 0;
    *name = "?";
    if (!x || x->state != UIFAC_RX_READY) {
        return -1;
    }
    *name = uifac_claims[x->claim].name;
    if (x->subject_at < 0) {
        return 0;
    }
    unsigned char *component = NULL;
    int r = uirep_resolve(x->buf + x->subject_at, runtime, &component);
    return r < 0 ? -1 : r ? 1 : 2;
}

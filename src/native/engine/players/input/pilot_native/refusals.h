/* Pilot native, part: inputs refused while live: the id bitmap, the log ring and its text, fire inputs kept
 * for the record, and failures found outside the pass. */

/* ---- The refused ids ---- */

static int pnat_blocked(unsigned kind, int id) {
    return kind < PNAT_KINDS && id >= 0 && id < 512 &&
           (pnat_block_bits[kind][(unsigned)id >> 5] >> ((unsigned)id & 31) & 1u);
}
static const char *pnat_name(unsigned kind, unsigned id) {
    for (unsigned i = 0; i < PNAT_BLOCKED_COUNT; i++) {
        if (pnat_blocked_ids[i].kind == kind && pnat_blocked_ids[i].id == id) {
            return pnat_blocked_ids[i].name;
        }
    }
    return "?";
}
static void pnat_tables(void) {
    memset(pnat_block_bits, 0, sizeof(pnat_block_bits));
    for (unsigned i = 0; i < PNAT_BLOCKED_COUNT; i++) {
        pnat_block_bits[pnat_blocked_ids[i].kind][pnat_blocked_ids[i].id >> 5] |=
                1u << (pnat_blocked_ids[i].id & 31);
    }
}

/* ---- The refusal log ---- */

/* Every refusal is counted; a press is logged, and a range only at its edge from rest to deflection. */
static void pnat_refuse(unsigned kind, int id, int value) {
    InterlockedIncrement64(&pnat_refused);
    if (kind == PNAT_STATE && !value) {
        return; /* releases are counted, presses logged */
    }
    if (kind == PNAT_RANGE) { /* log the edge from rest to deflection */
        unsigned slot = (unsigned)id & 63;
        int deflected = value != 0;
        if (pnat_range_active[slot] == deflected) {
            return;
        }
        pnat_range_active[slot] = (unsigned char)deflected;
        if (!deflected) {
            return;
        }
    }
    if (pnat_refusal_head - pnat_refusal_tail >= PNAT_REFUSAL_RING) {
        InterlockedIncrement64(&pnat_refusal_dropped);
        return;
    }
    pnat_refusal *r = &pnat_refusals[pnat_refusal_head % PNAT_REFUSAL_RING];
    r->tick = stats.issued;
    r->kind = kind;
    r->id = (unsigned)id;
    r->value = value;
    ++pnat_refusal_head;
}
/* Drains the log for gate.pilot_native_refusals: tick:kind:0xid:NAME:value, comma separated. */
static int pnat_refusals_text(char *out, size_t capacity) {
    int n = 0;
    out[0] = 0;
    while (pnat_refusal_tail != pnat_refusal_head) {
        pnat_refusal *r = &pnat_refusals[pnat_refusal_tail % PNAT_REFUSAL_RING];
        static const char *const kinds[PNAT_KINDS] = {"action", "state", "range"};
        int more = snprintf(out + n, capacity - (size_t)n, "%s%llu:%s:0x%x:%s:%d", n ? "," : "",
                            (unsigned long long)r->tick, kinds[r->kind], r->id, pnat_name(r->kind, r->id),
                            r->value);
        if (more < 0 || (size_t)(n + more) >= capacity) {
            break;
        }
        n += more;
        ++pnat_refusal_tail;
    }
    return n;
}

/* ---- Fire inputs kept for the record ---- */

/* X4's trigger handler restated for this PC's own fire source (it never runs for a refused state), by
 * the latch of a fire state (0 FIRE_PRIMARY, 1 its AT_CURSOR form, 4 FIRE_SECONDARY, 5 its AT_CURSOR
 * form): a primary state sets the primary trigger and, pressed, aims straight or at the cursor;
 * FIRE_SECONDARY aims straight unless the primary is held, its AT_CURSOR form pressed at the cursor
 * unless the primary is held; nothing while X4's fire lock of that trigger (primary, secondary) is set. */
static void pnat_fire_source_note(unsigned latch, int held) {
    const unsigned char was = pnat_fire.cursor, at_cursor = (unsigned char)(latch & 1u);
    const int primary = latch < 4u;
    if (!pnat_base || PNAT_U8(X4_RVA_MD_PLAYER_FIRE_LOCKS)[primary ? 0 : 1]) {
        return;
    }
    if (primary) {
        pnat_fire.primary = (unsigned char)(held != 0);
        if (held) {
            pnat_fire.cursor = at_cursor;
        }
    } else if (!pnat_fire.primary && (!at_cursor || held)) {
        pnat_fire.cursor = at_cursor;
    }
    if (pnat_fire.cursor != was) {
        InterlockedIncrement64(pnat_fire.cursor ? &pnat_fire.at_cursor : &pnat_fire.straight);
    }
}

static void pnat_fire_input(unsigned kind, int id, int held) {
    static const int states[8] = {0x18, 0x30, -1, -1, 0x19, 0x31, -1, -1},
                     ranges[8] = {-1, -1, 0x11, 0x13, -1, -1, 0x12, 0x14};
    for (unsigned i = 0; i < 8; i++) {
        if (id == (kind == PNAT_STATE ? states[i] : kind == PNAT_RANGE ? ranges[i] : -1)) {
            const unsigned char was = pnat_fire.held[i];
            const unsigned char next = (unsigned char)(held != 0);
            pnat_fire.held[i] = next;
            if (kind == PNAT_STATE) {
                pnat_fire_source_note(i, next);
            } else if (kind == PNAT_RANGE && next != was) {
                pnat_fire_source_note(i & ~2u, next);
            }
        }
    }
}
/* The record's trigger bits from the held fire inputs: bit 0 primary, bit 2 secondary. */
static unsigned char pnat_fire_buttons(void) {
    unsigned char b = 0;
    for (unsigned i = 0; i < 4; i++) {
        if (pnat_fire.held[i]) {
            b |= 1;
        }
    }
    for (unsigned i = 4; i < 8; i++) {
        if (pnat_fire.held[i]) {
            b |= 4;
        }
    }
    return b;
}

/* ---- Failures found outside the pass ---- */

/* A handler or a window found its precondition broken: the input never ran, and the next pass stops. */
static void pnat_async_fail(const char *why) {
    if (!pnat_fail_stage) {
        pnat_fail_stage = why;
    }
    pnat_failed = 1;
    InterlockedIncrement64(&pnat_async_failures);
    InterlockedIncrement64(&pilot_failures);
}

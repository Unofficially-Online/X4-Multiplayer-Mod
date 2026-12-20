/* UI build, part: a batch's parts reassembled; the whole batch checked by the kept walk. */

static int uibuild_finish_parts(unsigned slot, uibuild_rx *x, const char **why) {
    if (uibuild_stream.enabled &&
        (x->length != x->want_length || uibuild_check_hash(x->buf, x->length) != x->want_hash)) {
        x->state = UIBUILD_RX_IDLE;
        InterlockedIncrement64(&uibuild_stream.dropped);
        *why = "check";
        return -1;
    }
    if (!uibuild_batch_ok(x, why)) {
        x->state = UIBUILD_RX_IDLE;
        return -2;
    }
    x->state = UIBUILD_RX_READY;
    x->at = UIBUILD_HEAD;
    x->record = 0;
    x->records = x->buf[1];
    x->strings = 0;
    x->pool_length = 0;
    memset(x->results, 0, sizeof(x->results));
    memset(x->ran, 0, sizeof(x->ran));
    x->hash = pstk_fnv(x->buf, x->length, 0x5549425549444231ULL ^ slot);   /* "UIBUILD1" */
    InterlockedIncrement64(&uibuild_batches_in);
    return 1;
}
static void uibuild_read_check(uibuild_rx *x, const unsigned char *body) {
    for (unsigned i = 0; i < 4; i++) {
        x->want_length |= (unsigned)body[i] << (8 * i);
    }
    for (unsigned i = 0; i < 8; i++) {
        x->want_hash |= (uint64_t)body[4 + i] << (8 * i);
    }
}
/* A reference to a record of the bulk lane (UIBUILD_LANE_REF), at its apply: the whole batch at once, from
 * the bytes every client acknowledged before the reference was taken into an input. A client without them
 * stops (-2): the others hold and apply them, so going on here would part the worlds. */
static int uibuild_lane_part(unsigned slot, uibuild_rx *x, const unsigned char *data, unsigned n,
                             const char **why) {
    static unsigned char record[UIBUILD_LONG_CHECK + UIBUILD_BATCH_CAP];
    unsigned length = 0;
    for (unsigned i = 0; i < 4; i++) {
        length |= (unsigned)data[UIBUILD_LONG_HEAD + BLANE_ID + i] << (8 * i);
    }
    InterlockedIncrement64(&uibuild_parts_in);
    if (x->state == UIBUILD_RX_READY || x->state == UIBUILD_RX_LUA) {
        *why = "ui_build_overlap";
        return -2;
    }
    if (x->state == UIBUILD_RX_PARTS) {
        InterlockedIncrement64(&uibuild_torn);
    }
    x->state = UIBUILD_RX_IDLE;
    if (n != UIBUILD_LANE_REF || length <= UIBUILD_LONG_CHECK ||
        length - UIBUILD_LONG_CHECK > sizeof(x->buf) || length - UIBUILD_LONG_CHECK > uibuild_batch_limit()) {
        *why = "ui_build_batch";
        return -2;
    }
    if (blane_get(data + UIBUILD_LONG_HEAD, record, sizeof(record)) != length) {
        *why = "bulk_lane_missing";
        return -2;
    }
    x->state = UIBUILD_RX_PARTS;
    x->seq = data[0];
    x->count = 1;
    x->next = 1;
    x->want_length = 0;
    x->want_hash = 0;
    uibuild_read_check(x, record);
    memcpy(x->buf, record + UIBUILD_LONG_CHECK, length - UIBUILD_LONG_CHECK);
    x->length = length - UIBUILD_LONG_CHECK;
    x->last_tick = uibuild_stream.part_tick;
    ++blane.refs_in;
    return uibuild_finish_parts(slot, x, why);
}
/* One part, in the probe's frame on every client, in the slot's order: 1 = the batch is whole and checked,
 * 0 = more to come, -1 = dropped (a torn batch: the same parts on every client, so dropped everywhere),
 * -2 = stop (malformed). */
static int uibuild_part(unsigned slot, const unsigned char *data, unsigned n, const char **why) {
    if (slot < 1 || slot > PILOT_SLOTS || !uibuild_armed ||
        !uibuild_event_ok(slot, UIBUILD_OP_PART, data, n, why)) {
        if (!*why) {
            *why = "ui_build";
        }
        return -2;
    }
    uibuild_rx *x = &uibuild_rx_slot[slot - 1];
    const unsigned head = uibuild_stream.enabled ? UIBUILD_LONG_HEAD : UIBUILD_PART_HEAD, seq = data[0];
    const unsigned index = uibuild_stream.enabled ? (unsigned)(data[1] | data[2] << 8) : data[1],
                   count = uibuild_stream.enabled ? (unsigned)(data[3] | data[4] << 8) : data[2];
    if (uibuild_stream.enabled && !index && !count) {
        return uibuild_lane_part(slot, x, data, n, why);
    }
    const unsigned char *body = data + head;
    unsigned length = n - head;
    InterlockedIncrement64(&uibuild_parts_in);
    if (x->state == UIBUILD_RX_READY || x->state == UIBUILD_RX_LUA) {
        *why = "ui_build_overlap";
        return -2;
    }   /* the Lua core runs a batch at once */
    if (index == 0) {
        if (x->state == UIBUILD_RX_PARTS) {
            InterlockedIncrement64(&uibuild_torn);
        }
        x->state = UIBUILD_RX_PARTS;
        x->seq = (unsigned char)seq;
        x->count = count;
        x->next = 0;
        x->length = 0;
        x->want_length = 0;
        x->want_hash = 0;
        if (uibuild_stream.enabled) {   /* the check: length and hash of the whole batch */
            uibuild_read_check(x, body);
            body += UIBUILD_LONG_CHECK;
            length -= UIBUILD_LONG_CHECK;
        }
    } else if (x->state != UIBUILD_RX_PARTS || seq != x->seq || index != x->next || count != x->count) {
        if (x->state == UIBUILD_RX_PARTS) {
            InterlockedIncrement64(&uibuild_torn);
        }
        x->state = UIBUILD_RX_IDLE;
        *why = "torn";
        return -1;
    }
    x->last_tick = uibuild_stream.part_tick;
    if (length > sizeof(x->buf) - x->length || length > uibuild_batch_limit() - x->length) {
        *why = "ui_build_batch";
        x->state = UIBUILD_RX_IDLE;
        return -2;
    }
    memcpy(x->buf + x->length, body, length);
    x->length += length;
    ++x->next;
    if (x->next < x->count) {
        return 0;
    }
    return uibuild_finish_parts(slot, x, why);
}
/* Drop a stalled transfer at the same tick on all clients. Return the affected slot mask. */
static unsigned uibuild_sweep(uint64_t tick) {
    unsigned mask = 0;
    for (unsigned k = 0; k < PILOT_SLOTS; k++) {
        uibuild_rx *x = &uibuild_rx_slot[k];
        if (x->state != UIBUILD_RX_PARTS || tick < x->last_tick + UIBUILD_RX_STALL) {
            continue;
        }
        x->state = UIBUILD_RX_IDLE;
        InterlockedIncrement64(&uibuild_torn);
        InterlockedIncrement64(&uibuild_stream.dropped);
        mask |= 1u << k;
    }
    return mask;
}
/* The slot's transfer as its player's notice reads it: 1 partial (*next parts of *count arrived), 0 none. */
static int uibuild_transfer(unsigned slot, unsigned *next, unsigned *count) {
    const uibuild_rx *x = slot >= 1 && slot <= PILOT_SLOTS ? &uibuild_rx_slot[slot - 1] : NULL;
    if (!x || x->state != UIBUILD_RX_PARTS) {
        return 0;
    }
    *next = x->next;
    *count = x->count;
    return 1;
}

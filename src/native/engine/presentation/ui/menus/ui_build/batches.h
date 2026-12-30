/* UI build, part: the open batch out as parts; a received part's check. */

/* ---- Batches out ---- */

static uint64_t uibuild_check_hash(const unsigned char *b, unsigned n) {
    return pstk_fnv(b, n, 0x55494255494c4c47ULL);
}   /* "UIBUILLG" */
static unsigned uibuild_push_parts(const unsigned char *stream, unsigned head, unsigned size,
                                   unsigned parts) {
    const unsigned data = UIREP_EVENT_FIT - head;
    unsigned pushed = 0;
    for (unsigned p = 0; p < parts; p++) {
        unsigned char part[UIREP_EVENT_MAX];
        unsigned at = p * data, n = size - at < data ? size - at : data;
        part[0] = uibuild_seq;
        if (uibuild_stream.enabled) {
            part[1] = (unsigned char)p;
            part[2] = (unsigned char)(p >> 8);
            part[3] = (unsigned char)parts;
            part[4] = (unsigned char)(parts >> 8);
        } else {
            part[1] = (unsigned char)p;
            part[2] = (unsigned char)parts;
        }
        memcpy(part + head, stream + at, n);
        if (!uirep_push(UIBUILD_OP_PART, part, head + n)) {
            break;
        }
        ++pushed;
    }
    return pushed;
}
/* A long batch (its check and bytes: stream, n) into the bulk lane, its reference queued in its parts' place:
 * 1 done (the open batch closed), 0 the lane is off or refused it (the caller cuts parts as before). The
 * reference is taken into an input only once every present client holds the record (ui_replay section.h
 * uirep_take_as). */
static int uibuild_lane_out(const unsigned char *stream, unsigned n) {
    unsigned char ref[UIBUILD_LANE_REF], id[BLANE_ID];
    if (!blane_armed() || UIREP_QUEUE == uirep_queue_count || !blane_put(stream, n, id)) {
        return 0;
    }
    ref[0] = uibuild_seq;
    ref[1] = ref[2] = ref[3] = ref[4] = 0; /* index 0, count 0: a reference */
    memcpy(ref + UIBUILD_LONG_HEAD, id, BLANE_ID);
    for (unsigned i = 0; i < 4; i++) {
        ref[UIBUILD_LONG_HEAD + BLANE_ID + i] = (unsigned char)(n >> (8 * i));
    }
    uibuild_flushing = 1;
    const int pushed = uirep_push(UIBUILD_OP_PART, ref, (unsigned)sizeof(ref));
    uibuild_flushing = 0;
    if (!pushed) {
        uibuild_note("batch", "refused");
        InterlockedIncrement64(&uibuild_dropped);
    } else {
        InterlockedIncrement64(&uibuild_batches_out);
        InterlockedIncrement64(&uibuild_parts_out);
        ++blane.refs_out;
        uibuild_stream.sent_parts = 1;
        uibuild_stream.sent_bytes = n;
        uibuild_stream.sent_seq = uibuild_seq;
        uibuild_stream.sent_new = 1;
    }
    uibuild_reset_open();
    ++uibuild_seq;
    return 1;
}
static int uibuild_drop_open(const char *what, const char *why) {
    uibuild_note(what, why);
    InterlockedIncrement64(&uibuild_dropped);
    uibuild_reset_open();
    ++uibuild_seq;
    return 0;
}
/* Queue the complete batch, or drop it on every client. */
static int uibuild_flush(const char *reason) {
    (void)reason;
    if (!uibuild_open_records || uibuild_flushing) {
        return 0;
    }
    if (uibuild_stream.sale_records &&
        (!uibuild_stream.sale_ids[0] || uibuild_open_records != uibuild_stream.sale_records)) {
        return uibuild_drop_open("SellPlayerShip", "incomplete_sale");
    }
    const unsigned head = uibuild_stream.enabled ? UIBUILD_LONG_HEAD : UIBUILD_PART_HEAD,
                   data = UIREP_EVENT_FIT - head, check = uibuild_stream.enabled ? UIBUILD_LONG_CHECK : 0u;
    const unsigned total = UIBUILD_HEAD + uibuild_open_length, parts = (check + total + data - 1) / data;
    static unsigned char stream[UIBUILD_LONG_CHECK + UIBUILD_BATCH_CAP];
    unsigned char *batch = stream + check;
    batch[0] = UIBUILD_VERSION;
    batch[1] = (unsigned char)uibuild_open_records;
    memcpy(batch + UIBUILD_HEAD, uibuild_open, uibuild_open_length);
    if (check) {
        const uint64_t hash = uibuild_check_hash(batch, total);
        for (unsigned i = 0; i < 4; i++) {
            stream[i] = (unsigned char)(total >> (8 * i));
        }
        for (unsigned i = 0; i < 8; i++) {
            stream[4 + i] = (unsigned char)(hash >> (8 * i));
        }
    }
    const char *why = NULL;
    if (parts > (uibuild_stream.enabled ? UIBUILD_LONG_PARTS_MAX : UIBUILD_PARTS_MAX) ||
        total > uibuild_batch_limit()) {
        why = "too_long";
    } else if (uibuild_stream.enabled && parts >= UIBUILD_LANE_PARTS &&
               uibuild_lane_out(stream, check + total)) {
        return 1; /* the bulk lane carries it; its reference is queued */
    } else if (UIREP_QUEUE - uirep_queue_count < parts) {
        why = "queue_full";
    }
    if (why) {
        return uibuild_drop_open("batch", why);
    }
    uibuild_flushing = 1;
    unsigned pushed = uibuild_push_parts(stream, head, check + total, parts);
    uibuild_flushing = 0;
    if (pushed != parts) {
        uibuild_note("batch", pushed ? "torn" : "refused");
        InterlockedIncrement64(&uibuild_dropped);
    } else {
        InterlockedIncrement64(&uibuild_batches_out);
        InterlockedExchangeAdd64(&uibuild_parts_out, (LONG64)parts);
        uibuild_stream.sent_parts = parts;
        uibuild_stream.sent_bytes = check + total; /* the parts' data: what every client joins */
        uibuild_stream.sent_seq = uibuild_seq;
        uibuild_stream.sent_new = 1;
    }
    uibuild_reset_open();
    ++uibuild_seq;
    return pushed == parts;
}
/* The head of this module's parts: seq, index and count (3 bytes; 5 when transfers are long). The replay's
 * take grows a part into a section's room by it (ui/replay/ui_replay/section.h uirep_part_grow). */
static unsigned uibuild_part_head(void) {
    return uibuild_stream.enabled ? UIBUILD_LONG_HEAD : UIBUILD_PART_HEAD;
}
/* uirep_push: an event of another family closes the open batch first (call order across families). */
static void uibuild_before_push(unsigned op) {
    if (op != UIBUILD_OP_PART && uibuild_open_records && !uibuild_flushing) {
        uibuild_flush("event");
    }
}

/* ---- The wire (every client) ---- */

/* A received part: its slot may send this family's parts. */
static int uibuild_event_ok(unsigned slot, unsigned op, const unsigned char *data, unsigned n,
                            const char **why) {
    (void)slot;
    if (op != UIBUILD_OP_PART || !(uirep_families & UIBUILD_FAMILIES)) {
        *why = "ui_build";
        return 0;
    }
    if (uibuild_stream.enabled) {
        if (n <= UIBUILD_LONG_HEAD) {
            *why = "ui_build";
            return 0;
        }
        const unsigned index = data[1] | data[2] << 8, count = data[3] | data[4] << 8;
        if (!index && !count) { /* a reference to a record of the bulk lane */
            if (n != UIBUILD_LANE_REF) {
                *why = "ui_build";
                return 0;
            }
            return 1;
        }
        if (!count || count > UIBUILD_LONG_PARTS_MAX || index >= count ||
            (!index && n <= UIBUILD_LONG_HEAD + UIBUILD_LONG_CHECK)) {
            *why = "ui_build";
            return 0;
        }
        return 1;
    }
    if (n <= UIBUILD_PART_HEAD || !data[2] || data[2] > UIBUILD_PARTS_MAX || data[1] >= data[2]) {
        *why = "ui_build";
        return 0;
    }
    return 1;
}

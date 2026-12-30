/* UI build, part: a whole batch walked without running anything. */

/* ---- Apply: reassembly, then the records one by one ---- */

/* A whole batch, walked without running anything (version, count, every record whole): 0 = malformed
 * (stop). */
static int uibuild_batch_ok(uibuild_rx *x, const char **why) {
    const unsigned head = uibuild_record_head();
    if (x->length < UIBUILD_HEAD || x->buf[0] != UIBUILD_VERSION || !x->buf[1] ||
        x->buf[1] > uibuild_records_limit()) {
        *why = "ui_build_batch";
        return 0;
    }
    unsigned at = UIBUILD_HEAD;
    x->strings = 0;
    x->pool_length = 0;
    for (unsigned record = 0; record < x->buf[1]; record++) {
        if (x->length - at < head) {
            *why = "ui_build_batch";
            return 0;
        }
        unsigned kind = x->buf[at], id = x->buf[at + 1], flags = x->buf[at + 2], length = 0;
        for (unsigned i = 0; i + 3 < head; i++) {
            length |= (unsigned)x->buf[at + 3 + i] << (8 * i);
        }
        at += head;
        if (length > x->length - at || (kind == 'N' && flags & ~(UIBUILD_FLAG_AFTER | UIBUILD_FLAG_REACH)) ||
            (kind == 'L' && flags & ~UIBUILD_FLAG_SCOPED) || (kind == UIBUILD_KIND_PLOT && flags)) {
            *why = "ui_build_batch";
            return 0;
        }
        if (kind == 'L') {
            if (!id || id > UIBUILD_LUA_MAX || !(uirep_families & uibuild_lua_family[id])) {
                *why = "ui_build_lua";
                return 0;
            }
        } else if (kind == UIBUILD_KIND_PLOT) {
            if (id || !(uirep_families & UIREP_FAMILY_BUILD)) {
                *why = "ui_build_claim";
                return 0;
            }
            uibuild_reader r = {x->buf + at, length, 0, NULL, x, 0};
            uint64_t station_id = 0, sector_id = 0;
            int gone = 0;
            if (uibuild_gcomponent(&r, record, &station_id, &gone) < 0 ||
                uibuild_gcomponent(&r, record, &sector_id, &gone) < 0) {
                *why = "ui_build_record";
                return 0;
            }
            uibuild_gbytes(&r, NULL, UIBUILD_PLOT_BOX_BYTES);
            uibuild_gbytes(&r, NULL, UIBUILD_PLOT_XFORM_BYTES);
            if (r.why || r.at != length) {
                *why = "ui_build_record";
                return 0;
            }
        } else if (kind == 'N') {
            if (id >= UIBUILD_CLAIMS || !(uirep_families & uibuild_claims[id].family)) {
                *why = "ui_build_claim";
                return 0;
            }
            if ((flags & UIBUILD_FLAG_REACH) && !uibuild_is_resize(&uibuild_claims[id])) {
                *why = "ui_build_batch";
                return 0;
            }
            uibuild_reader r = {x->buf + at, length, 0, NULL, x, 0};
            uint64_t a[UIBUILD_ARGS] = {0};
            uint32_t bits = 0;
            int gone = 0;
            if (uibuild_decode(&uibuild_claims[id], &r, record, a, &bits, &gone) < 0 || r.at != length) {
                *why = "ui_build_record";
                return 0;
            }
        } else {
            *why = "ui_build_batch";
            return 0;
        }
        at += length;
    }
    if (at != x->length) {
        *why = "ui_build_batch";
        return 0;
    }
    x->strings = 0;
    x->pool_length = 0;
    return 1;
}

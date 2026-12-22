/* Body pose, part: the BODY_POSE_ROW text and the BODY_POSE status row. */

#include "diagnostics/row_hex.h"

static int bpose_row_text(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&bpose_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if (!bpose_ring || (LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)BPOSE_RING && index < (uint64_t)(count - (LONG64)BPOSE_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const bpose_row_t *r = &bpose_ring[index % BPOSE_RING];
    if (InterlockedCompareExchange64((volatile LONG64 *)&r->ready, 0, 0) != (LONG64)index + 1) {
        return 0;
    }
    static const char *const kinds[4] = {"sim", "observe", "other", "near"};
    char a[40], b[40], sim[129], native[129];
    uint64_t time;
    memcpy(&time, &r->time, 8);
    ptf_ref_text(a, r->a);
    ptf_ref_text(b, r->b);
    row_hex_bytes(sim, (const unsigned char *)r->sim, 64);
    row_hex_bytes(native, (const unsigned char *)r->native, 64);
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "kind", kinds[r->kind < 4 ? r->kind : 0]);
    status_text(&row, "a", a);
    status_text(&row, "b", b);
    status_hex_digits(&row, "ctrl", r->ctrl_vt, 8);
    status_hex64(&row, "time", time);
    status_text(&row, "sim", r->kind == BPOSE_ROW_OTHER ? "-" : sim);
    status_text(&row, "native", native);
    status_text(&row, "site", bpose_sites[r->site < BPOSE_SITES ? r->site : 0].name);
    return status_end(&row);
}
static int bpose_status(char *out, size_t cap) {
    uint64_t time;
    memcpy(&time, &bpose_last_time, 8);
    status_row row = status_begin(out, cap);
    status_text(&row, "mode",
                bpose_mode == BPOSE_SIM       ? "sim"
                : bpose_mode == BPOSE_OBSERVE ? "observe"
                                              : "off");
    status_int(&row, "installed", bpose_installed);
    status_int(&row, "restored", bpose_restored);
    status_text(&row, "stage", bpose_stage);
    status_i64(&row, "calls", bpose_calls);
    status_i64(&row, "outside", bpose_outside);
    status_i64(&row, "trivial", bpose_trivial);
    status_i64(&row, "other", bpose_other);
    status_i64(&row, "diverted", bpose_diverted);
    status_i64(&row, "differs", bpose_differs);
    status_i64(&row, "rows", bpose_rows);
    status_i64(&row, "dropped", bpose_dropped);
    status_i64(&row, "failures", bpose_failures);
    status_hex64(&row, "time", time);
    status_key(&row, "sites");
    for (unsigned i = 0; i < BPOSE_SITES; i++) {
        if (i) {
            status_append_text(&row, ",");
        }
        status_append_text(&row, bpose_sites[i].name);
        status_append_text(&row, ":");
        status_append_i64(&row, bpose_site_diverted[i]);
        status_append_text(&row, "/");
        status_append_i64(&row, bpose_site_differs[i]);
    }
    status_int(&row, "active", bpose_active_done);
    status_i64(&row, "active_differs", bpose_active_differs);
    status_key(&row, "undock");
    status_append_i64(&row, bpose_undocks);
    status_append_text(&row, "/");
    status_append_i64(&row, bpose_undock_changes);
    status_int(&row, "refs", bpose_refs_done);
    return status_end(&row);
}

/* Field scan, part: the FIELD_SCAN status row. */

/* fsc_status's fields calls= to grid= */
static void fsc_status_calls(status_row *row) {
    status_u64(row, "calls", FSC_SUM(calls));
    status_u64(row, "small", FSC_SUM(small));
    status_u64(row, "idle", FSC_SUM(idle));
    status_u64(row, "rejected", FSC_SUM(rejected));
    status_u64(row, "scans", FSC_SUM(scans));
    status_u64(row, "skipped", FSC_SUM(skipped));
    status_u64(row, "handed", FSC_SUM(handed));
    status_u64(row, "longest", FSC_MAX(longest));
    status_u64(row, "built", fsc_built);
    status_key(row, "none");
    status_append_text(row, "class:");
    status_append_u64(row, fsc_no_class);
    status_append_text(row, ",negative:");
    status_append_u64(row, fsc_no_negative);
    status_append_text(row, ",geometry:");
    status_append_u64(row, fsc_no_geometry);
    status_append_text(row, ",field:");
    status_append_u64(row, fsc_no_field);
    status_append_text(row, ",many:");
    status_append_u64(row, fsc_no_many);
    status_append_text(row, ",full:");
    status_append_u64(row, fsc_no_full);
    status_u64(row, "checked", FSC_SUM(checked));
    status_u64(row, "would_skip", FSC_SUM(would_skip));
    status_key(row, "grid");
    status_append_text(row, "fills:");
    status_append_u64(row, fsc_grids);
    status_append_text(row, ",checked:");
    status_append_u64(row, FSC_SUM(grid_checked));
    status_append_text(row, ",would_skip:");
    status_append_u64(row, FSC_SUM(grid_would_skip));
}
/* fsc_status's fields bad= to position_ppm= */
static void fsc_status_bad(status_row *row) {
    status_key(row, "bad");
    status_append_text(row, "verdict:");
    status_append_u64(row, fsc_bad_verdict);
    status_append_text(row, ",chain:");
    status_append_u64(row, fsc_bad_chain);
    status_append_text(row, ",counter:");
    status_append_u64(row, fsc_bad_counter);
    status_append_text(row, ",frame:");
    status_append_u64(row, fsc_bad_frame);
    status_append_text(row, ",position:");
    status_append_u64(row, fsc_bad_position);
    status_u64(row, "position_ppm", FSC_MAX(position_ppm));
}
/* fsc_status's fields contended= to full_by= */
static void fsc_status_contended(status_row *row) {
    status_u64(row, "contended", fsc_contended);
    status_key(row, "odd");
    status_append_text(row, "contains:");
    status_append_hex(row, fsc_odd[FSC_ODD_CONTAINS]);
    status_append_text(row, ",shape:");
    status_append_hex(row, fsc_odd[FSC_ODD_SHAPE]);
    status_append_text(row, ",group:");
    status_append_hex(row, fsc_odd[FSC_ODD_GROUP]);
    status_append_text(row, ",piece:");
    status_append_hex(row, fsc_odd[FSC_ODD_PIECE]);
    status_append_text(row, ",offset:");
    status_append_hex(row, fsc_odd[FSC_ODD_OFFSET]);
    status_append_text(row, ",near:");
    status_append_hex(row, fsc_odd[FSC_ODD_NEAR]);
    status_key(row, "idle_by");
    status_append_text(row, "field:");
    status_append_u64(row, FSC_SUM(idle_by[FSC_WHY_FIELD]));
    status_append_text(row, "/");
    status_append_u64(row, FSC_SUM(idle_out[FSC_WHY_FIELD]));
    status_append_text(row, ",full:");
    status_append_u64(row, FSC_SUM(idle_by[FSC_WHY_FULL]));
    status_append_text(row, "/");
    status_append_u64(row, FSC_SUM(idle_out[FSC_WHY_FULL]));
    status_append_text(row, ",other:");
    status_append_u64(row, FSC_SUM(idle_by[FSC_WHY_OTHER]));
    status_append_text(row, "/");
    status_append_u64(row, FSC_SUM(idle_out[FSC_WHY_OTHER]));
    status_key(row, "full_by");
    status_append_text(row, "whole:");
    status_append_u64(row, fsc_full_whole);
    status_append_text(row, ",numbers:");
    status_append_u64(row, fsc_full_numbers);
}
/* ---- Status row ---- */

static int fsc_status(char *out, size_t capacity) {
    const LONG fault = fsc_fault;
    unsigned threads = 0;
    for (unsigned i = 0; i < FSC_CTXS; i++) {
        threads += fsc_ctxs[i].owner != 0;
    }
    const unsigned long long failures =
            (unsigned long long)(fsc_bad_verdict + fsc_bad_chain + fsc_bad_counter + fsc_bad_frame +
                                 fsc_bad_position);
    status_row row = status_begin(out, capacity);
    status_text(&row, "mode", fsc_mode == FSC_SKIP ? "skip" : fsc_mode == FSC_CHECK ? "check" : "off");
    status_text(&row, "fault", fault >= 0 && fault < FSC_FAULTS ? fsc_fault_names[fault] : "?");
    status_key(&row, "fault_at");
    status_append_u64(&row, fsc_fault_index);
    status_append_text(&row, "/");
    status_append_u64(&row, fsc_fault_count);
    status_u64(&row, "failures", failures);
    fsc_status_calls(&row);
    fsc_status_bad(&row);
    status_uint(&row, "threads", threads);
    fsc_status_contended(&row);
    status_key(&row, "fine");
    status_append_text(&row, "fills:");
    status_append_u64(&row, fsc_fines);
    status_append_text(&row, ",boxed:");
    status_append_u64(&row, fsc_fine_boxed);
    status_append_text(&row, ",marked:");
    status_append_u64(&row, fsc_fines ? fsc_fine_marked / fsc_fines : 0);
    status_append_text(&row, ",checked:");
    status_append_u64(&row, FSC_SUM(fine_checked));
    status_append_text(&row, ",would_skip:");
    status_append_u64(&row, FSC_SUM(fine_would_skip));
    status_u64(&row, "flat", fsc_flats);
    return status_end(&row);
}

/* Hit native, part: the HIT_CLAIMS status row. */

static int hitn_status(char *out, size_t capacity) {
    static const char *policies[4] = {"none", "shooter", "victim", "first"};
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", hitn_armed);
    status_int(&row, "installed", hitn_installed);
    status_int(&row, "live", hitn_live);
    status_text(&row, "policy", policies[hitn_policy >= 0 && hitn_policy <= 3 ? hitn_policy : 0]);
    status_u64(&row, "casts", hitn_casts);
    status_u64(&row, "foreign", hitn_foreign);
    status_u64(&row, "keyed", hitn_keyed);
    status_u64(&row, "unkeyed", hitn_unkeyed);
    status_u64(&row, "casts_early", hitn_casts_early);
    status_u64(&row, "unkeyed_early", hitn_unkeyed_early);
    status_u64(&row, "full", hitn_full);
    status_u64(&row, "suppressed_in", hitn_suppressed_in);
    status_u64(&row, "native_out", hitn_native_out);
    status_u64(&row, "eval_in", hitn_eval_in);
    status_u64(&row, "eval_out", hitn_eval_out);
    status_u64(&row, "claims_in", hitn_claims_in);
    status_u64(&row, "claims_out", hitn_claims_out);
    status_u64(&row, "dropped", hitn_candidates_dropped);
    status_u64(&row, "proposals", hitn_proposals);
    status_u64(&row, "admitted", hitn_admitted);
    status_u64(&row, "admit_refused", hitn_admit_refused);
    status_u64(&row, "resolved", hitn_resolved);
    status_u64(&row, "applied", hitn_applied);
    status_u64(&row, "frames", hitn_frames);
    status_u64(&row, "last", hitn_last_tick);
    status_hex64(&row, "receipt", hitn_receipt);
    status_u64(&row, "overflow", hit_stage_overflow);
    status_uint(&row, "queued", hitn_queue_count);
    status_u64(&row, "expired", hitn_queue_expired);
    for (unsigned r = 0; status_fits(&row) && r < HIT_RESULTS; r++) {
        status_key(&row, hit_result_names[r]);
        status_append_u64(&row, hit_counts[r]);
    }
    status_int(&row, "restored", hitn_restored);
    status_text(&row, "stage", hitn_stage);
    status_i64(&row, "failures", hitn_failures);
    status_u64(&row, "apply_stock", hitn_apply_stock);
    status_uint(&row, "queued_max", hitn_queue_max);
    status_u64(&row, "at_once", hitn_place_hits); /* own_place.h */
    status_u64(&row, "not_ours", hitn_place_claims);
    status_u64(&row, "over_border", hitn_border[0].all + hitn_border[1].all);
    status_u64(&row, "over_border_by_player", hitn_border[0].by_player + hitn_border[1].by_player);
    status_u64(&row, "over_border_at_player", hitn_border[0].at_player + hitn_border[1].at_player);
    status_u64(&row, "over_border_near", hitn_border[1].all);
    status_u64(&row, "over_border_near_by_player", hitn_border[1].by_player);
    status_u64(&row, "over_border_near_at_player", hitn_border[1].at_player);
    status_u64(&row, "settled", hitn_settled.steps); /* resolve.h */
    if (hitn_kept_on) { /* kept.h: shots that touched a player's ship; their hits on something else, left out */
        status_u64(&row, "kept", hitn_kept);
        status_u64(&row, "kept_left_out", hitn_kept_left_out);
    }
    status_uint(&row, "names", (unsigned)hitn_names_on); /* names.h: touches in the lists, hits told and read by them */
    status_u64(&row, "names_kept", hitn_names_kept);
    status_u64(&row, "names_told", hitn_names_told);
    status_u64(&row, "names_read", hitn_names_read);
    status_u64(&row, "names_lost", hitn_names_lost); /* no touch here for a name; with one world on all PCs 0 */
    status_u64(&row, "names_full", hitn_names_full);
    status_u64(&row, "names_late", hitn_names_late);
    if (hitn_log_on()) { /* hit_log.h: every keyed ray so far */
        status_u64(&row, "rays", hitn_log_rays);
        status_hex64(&row, "rays_digest", hitn_log_rays_digest);
    }
    if (hitn_through_mode) { /* through.h: rays looked on, what they met there, hits left out; verify's answers */
        status_uint(&row, "through", hitn_through_mode);
        status_u64(&row, "through_looked", hitn_through_looked);
        status_u64(&row, "through_behind", hitn_through_behind);
        status_u64(&row, "through_left_out", hitn_through_left_out);
        status_u64(&row, "through_same", hitn_through_same);
        status_u64(&row, "through_differ", hitn_through_differ);
    }
    return status_end(&row);
}

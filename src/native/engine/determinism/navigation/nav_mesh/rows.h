/* Nav meshes, part: rows and status. */

/* ---- Rows and status ---- */

/* Names for the status. */
static const char *nmesh_mode_name(void) {
    return nmesh_mode == NMESH_ASYNC     ? "async"
           : nmesh_mode == NMESH_SYNC    ? "sync"
           : nmesh_mode == NMESH_OBSERVE ? "observe"
                                         : "off";
}
static const char *nmesh_gate_name(void) {
    return nmesh_gate == NMESH_GATE_ARRIVED ? "arrived" : nmesh_gate == NMESH_GATE_FORCED ? "forced" : "wait";
}
static const char *nmesh_tstate_name(void) {
    static const char *names[] = {"native",   "run",      "parked",     "take_wait",    "build_wait",
                                  "deferred", "snapshot", "background", "release_wait", "releasing"};
    return nmesh_tstate >= 0 && nmesh_tstate < (int)(sizeof(names) / sizeof(*names)) ? names[nmesh_tstate]
                                                                                     : "?";
}
/* On the MoveWorker: the object's portable key is resolved here. */
static int nmesh_row_text(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&nmesh_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)NMESH_RING && index < (uint64_t)(count - (LONG64)NMESH_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    nmesh_row r;
    if (nmesh_lock_ready) {
        EnterCriticalSection(&nmesh_lock);
    }
    r = nmesh_ring[index % NMESH_RING];
    if (nmesh_lock_ready) {
        LeaveCriticalSection(&nmesh_lock);
    }
    unsigned klass = WORLD_KEY_NONE;
    uint64_t key = world_identity_key(r.id, &klass);
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r.tick);
    status_text(&row, "kind", r.kind == NMESH_K_GENERATE ? "generate" : "regenerate");
    status_hex64(&row, "key", key);
    status_uint(&row, "klass", klass);
    status_uint(&row, "joined", r.joined);
    status_hex64(&row, "time", r.time);
    status_u64(&row, "us", r.us);
    status_u64(&row, "take", r.take);
    status_uint(&row, "async", r.async);
    status_u64(&row, "gather_us", r.gather_us);
    status_u64(&row, "prep_us", r.prep_us);
    status_u64(&row, "wait_us", r.wait_us);
    status_u64(&row, "stall_us", r.stall_us);
    status_u64(&row, "tiles", r.tiles);
    status_u64(&row, "kept", r.kept);
    status_u64(&row, "skipped", r.skipped);
    status_u64(&row, "geoms", r.geoms);
    status_u64(&row, "est_us", r.est_us);
    status_u64(&row, "k", r.k);
    status_u64(&row, "merged", r.merged);
    status_hex64(&row, "snap", r.snap);
    return status_end(&row);
}
/* The status (under the lock). */
static int nmesh_status(char *out, size_t cap) {
    if (nmesh_lock_ready) {
        EnterCriticalSection(&nmesh_lock);
    }
    status_row row = status_begin(out, cap);
    status_text(&row, "mode", nmesh_mode_name());
    status_int(&row, "installed", nmesh_installed);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "generated", nmesh_generated);
    status_u64(&row, "regenerated", nmesh_regenerated);
    status_u64(&row, "join_builds", nmesh_join_builds);
    status_u64(&row, "free_builds", nmesh_free_builds);
    status_u64(&row, "waited", nmesh_waited);
    status_text(&row, "gate", nmesh_gate_name());
    status_u64(&row, "gated", nmesh_gated);
    status_u64(&row, "pre_gate", nmesh_pre_gate);
    status_u64(&row, "deferrals", nmesh_deferrals);
    status_u64(&row, "held_deferred", nmesh_held_deferred);
    status_int(&row, "held", nmesh_held);
    status_int(&row, "closed", nmesh_closed);
    status_u64(&row, "joins", nmesh_joins);
    status_u64(&row, "join_passes", nmesh_join_passes);
    status_u64(&row, "join_us", nmesh_join_us);
    status_u64(&row, "max_join_us", nmesh_max_join_us);
    status_u64(&row, "build_us", nmesh_build_us);
    status_u64(&row, "max_build_us", nmesh_max_build_us);
    status_u64(&row, "last_pending", nmesh_last_pending);
    status_u64(&row, "max_pending", nmesh_max_pending);
    status_u64(&row, "tls_set", nmesh_tls_set);
    status_u64(&row, "tls_inits", nmesh_tls_inits);
    status_u64(&row, "tls_missing", nmesh_tls_missing);
    status_key(&row, "receipt");
    status_append_u64(&row, nmesh_receipt_builds);
    status_append_text(&row, "/");
    status_append_hex64(&row, nmesh_receipt);
    status_u64(&row, "unkeyed", nmesh_unkeyed);
    status_u64(&row, "gone", nmesh_gone);
    status_u64(&row, "ended", nmesh_ended);
    status_u64(&row, "slots_quiet", nmesh_slots_quiet);
    status_u64(&row, "released", nmesh_released);
    status_i64(&row, "rows", nmesh_rows);
    status_int(&row, "restored", nmesh_restored);
    status_text(&row, "thread", nmesh_tstate_name());
    status_key(&row, "async");
    status_append_u64(&row, nmesh_async_builds);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_async_inline);
    status_u64(&row, "release", nmesh_b.active ? nmesh_b.release : 0);
    status_key(&row, "stalls");
    status_append_u64(&row, nmesh_stalls);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_stall_us);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_max_stall_us);
    status_key(&row, "gather_us");
    status_append_u64(&row, nmesh_gather_total_us);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_max_gather_us);
    status_key(&row, "merged");
    status_append_u64(&row, nmesh_merges);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_merged);
    status_key(&row, "tiles");
    status_append_u64(&row, nmesh_tiles_swapped);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_tiles_dropped);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_tiles_failed);
    status_u64(&row, "max_k", nmesh_max_k);
    status_u64(&row, "wait_us", nmesh_wait_us);
    status_u64(&row, "flushed", nmesh_flushed);
    status_key(&row, "window");
    status_append_int(&row, nmesh_win_on);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_win_from);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_win_until);
    status_u64(&row, "resets", nmesh_resets);
    status_key(&row, "model");
    status_append_uint(&row, nmesh_model.base_us);
    status_append_text(&row, ":");
    status_append_uint(&row, nmesh_model.geom_us);
    status_append_text(&row, ":");
    status_append_uint(&row, nmesh_model.tile_us);
    status_append_text(&row, ":");
    status_append_uint(&row, nmesh_model.safety_pct);
    status_append_text(&row, ":");
    status_append_uint(&row, nmesh_model.kmin);
    status_append_text(&row, ":");
    status_append_uint(&row, nmesh_model.kmax);
    status_append_text(&row, ":");
    status_append_uint(&row, nmesh_model.sync_us);
    status_append_text(&row, ":");
    status_append_uint(&row, nmesh_model.coalesce);
    status_append_text(&row, ":");
    status_append_uint(&row, nmesh_model.pair_us);
    status_append_text(&row, "/");
    status_append_hex_digits(&row, nmesh_model_hash(), 8);
    status_key(&row, "pose");
    status_append_text(&row, nmesh_pose_sim ? "sim" : "stock");
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_gathers);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_gathers_native);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_pose_links);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_pose_parts);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_pose_failed);
    status_key(&row, "watch");
    status_append_int(&row, nmesh_watch_on);
    status_append_text(&row, ":");
    status_append_i64(&row, nmesh_req_rows);
    status_append_text(&row, ":");
    status_append_i64(&row, nmesh_geom_rows);
    status_text(&row, "release_mode",
                nmesh_agreed == NMESH_APART ? "apart"
                : nmesh_agreed              ? "agreed"
                                            : "model");
    status_key(&row, "agreed");
    status_append_u64(&row, nmesh_agreements);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_agree_wait);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_agree_max_wait);
    status_u64(&row, "waiting", nmesh_ag_take);
    status_u64(&row, "capped", nmesh_agree_capped);
    status_u64(&row, "flushed_agreed", nmesh_agree_flushed);
    status_u64(&row, "unheard", nmesh_agree_unheard);
    status_u64(&row, "admissions", nmesh_agree_admissions);
    status_u64(&row, "reports", nmesh_agree_reports);
    status_hex(&row, "silent", nmesh_agree_silent);
    status_key(&row, "owned");
    status_append_u64(&row, nmesh_owned_builds);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_owned_first);
    status_key(&row, "plans_shared");
    status_append_u64(&row, nmesh_shared_builds);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_shared_late);
    status_key(&row, "plans_hurried");
    status_append_u64(&row, nmesh_hurried_out);
    status_key(&row, "aside");
    status_append_u64(&row, nmesh_asides);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_set_asides);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_aside_skipped);
    status_key(&row, "aside_back");
    status_append_u64(&row, nmesh_asides_back);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_asides_dropped);
    status_u64(&row, "aside_lost", nmesh_asides_lost);
    status_u64(&row, "aside_opened", nmesh_asides_opened);
    status_i64(&row, "plans_ended", InterlockedCompareExchange64(&nmesh_plans_over, 0, 0));
    status_u64(&row, "aside_full", nmesh_aside_full);
    status_u64(&row, "plans_handed", nmesh_handed);
    status_u64(&row, "plans_left", nmesh_cuts);
    status_key(&row, "plans_took");
    status_append_u64(&row, nmesh_took);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_took_reopened);
    status_append_text(&row, ":");
    status_append_hex64(&row, nmesh_took_sum);
    status_key(&row, "turns");
    status_append_u64(&row, nmesh_shuts);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_shut_steps);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_shut_most);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_shut_capped);
    status_u64(&row, "turns_reopened", nmesh_shut_reopened);
    status_key(&row, "turn_by");
    status_append_u64(&row, nmesh_shut_by.step);
    status_append_text(&row, ":");
    status_append_hex_u64(&row, nmesh_shut_by.key);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_shut_by.klass);
    status_append_text(&row, ":");
    status_append_hex_u64(&row, nmesh_shut_by.sector);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_shut_by.set);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_shut_by.many);
    status_key(&row, "slow");
    status_append_int(&row, nmesh_slow_ms);
    status_append_text(&row, ":");
    status_append_u64(&row, nmesh_slowed);
    status_text(&row, "stage", nmesh_stage);
    status_i64(&row, "failures", nmesh_failures);
    if (nmesh_lock_ready) {
        LeaveCriticalSection(&nmesh_lock);
    }
    return status_end(&row);
}

/* Gravidar, part: the keyed apply, and X4's call of the active unit's slot 7. */

/* faction_present.h (static there, its C module or its Rust shell) comes after gravidar.h in core/gate.c. */
static void fpres_vision_stamp(uint64_t observer_id, const uint64_t *contact_ids, size_t count);
/* The unit's contacts after its apply (both primary CONTACTS and optional SECOND_CONTACTS), reported to
 * faction present as what `observer` (its object's runtime ID) sees: each vector in place under the unit's
 * lock; nothing for 0 or an empty set. Read-only. */
static void gravidar_vision_stamp(void *unit, uint64_t observer) {
    unsigned char *u = unit;
    const uint64_t *ids = NULL;
    size_t count = 0;
    void *secondary = NULL;
    if (!observer) {
        return;
    }
    EnterCriticalSection((CRITICAL_SECTION *)(u + X4_OFF_GRAVIDAR_UNIT_LOCK));
    __try {
        if (gravidar_contact_span(u + X4_OFF_ACTIVE_GRAVIDAR_UNIT_CONTACTS, &ids, &count)) {
            fpres_vision_stamp(observer, ids, count);
        }
        if (read_local(u + X4_OFF_ACTIVE_GRAVIDAR_UNIT_SECOND_CONTACTS, &secondary, 8) && secondary &&
            gravidar_contact_span(secondary, &ids, &count)) {
            fpres_vision_stamp(observer, ids, count);
        }
    } __finally {
        LeaveCriticalSection((CRITICAL_SECTION *)(u + X4_OFF_GRAVIDAR_UNIT_LOCK));
    }
}

static void gravidar_key_unit(gravidar_unit_fn original, void *unit, void *queue, void *result) {
    uint64_t runtime = 0, saved = 0;
    unsigned klass = WORLD_KEY_NONE;
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    if (!read_local((unsigned char *)unit + 8, &runtime, 8) ||
        !(saved = gravidar_unit_key(runtime, &klass)) || !tls || !tls[0]) {
        InterlockedIncrement64(&gravidar_unkeyed);
        original(unit, queue, result);
        gravidar_vision_stamp(unit, runtime); /* a company's radar sees on both paths (0: nothing) */
        return;
    }
    if (klass == WORLD_KEY_CREATED) {
        InterlockedIncrement64(&gravidar_key_created);
    }
    uint64_t *rng = (uint64_t *)((unsigned char *)tls[0] + 0x318), prior = *rng;
    if (!gravidar_thread_rng) {
        gravidar_thread_rng = rng;
    } else if (gravidar_thread_rng != rng) {
        InterlockedIncrement64(&gravidar_key_failures);
    }
    /* Watched saved unit: sets before the call (read-only, the unit's own lock). */
    int watch = klass == WORLD_KEY_SAVED && gravidar_watch_count && gravidar_watched(saved) &&
                !InterlockedExchange(&gravidar_watch_busy, 1);
    int watch_ok = watch && gravidar_snapshot_contacts(&gravidar_watch_scratch, unit, result, 0);
    __try {
        *rng = lockstep_seed(0x4752415649444152ULL, stats.issued, saved, 0, 0, 0);
        original(unit, queue, result);
        InterlockedIncrement64(&gravidar_keyed);
    } __finally {
        *rng = prior;
        if (AbnormalTermination()) {
            InterlockedIncrement64(&gravidar_key_failures);
        }
        if (watch && AbnormalTermination()) {
            InterlockedIncrement64(&gravidar_watch_failures);
            InterlockedExchange(&gravidar_watch_busy, 0);
        }
    }
    /* has_scanned contact changes for the post rows (gravidar_posts.h). */
    gpost_note(unit, result, saved, klass);
    gravidar_vision_stamp(unit, runtime);
    if (watch) {
        watch_ok = watch_ok && gravidar_snapshot_contacts(&gravidar_watch_scratch, unit, result, 1);
        gravidar_watch_record(saved, watch_ok);
        InterlockedExchange(&gravidar_watch_busy, 0);
    }
}
static int gravidar_key_arm(void) {
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return gravidar_key_all != 0;
    }
    InterlockedExchange(&gravidar_key_all, 1);
    return 1;
}
static int gravidar_time_arm(void) {
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return gravidar_time_sync != 0;
    }
    if (!hash_ok(X4P(0x14b8e20), 101, "e416f11fb3a8d1f3d6c4e40995a2f57582064bd6e68539f636f96c2f3b6c3020")) {
        return 0;
    }
    InterlockedExchange(&gravidar_time_sync, 1);
    return 1;
}
static int gravidar_key_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", gravidar_key_all);
    status_int(&row, "time_sync", gravidar_time_sync);
    status_int(&row, "installed", gravidar_unit_installed);
    status_u64(&row, "frames", gravidar_frames);
    status_i64(&row, "keyed", gravidar_keyed);
    status_i64(&row, "unkeyed", gravidar_unkeyed);
    status_u64(&row, "time_syncs", gravidar_time_syncs);
    status_u64(&row, "time_stale", gravidar_time_stale);
    status_i64(&row, "time_failures", gravidar_time_failures);
    status_u64(&row, "boot_skipped", gravidar_boot_skipped);
    status_u64(&row, "boot_resets", gravidar_boot_resets);
    status_u64(&row, "boot_drains", gravidar_boot_drains);
    status_i64(&row, "failures", gravidar_key_failures);
    status_i64(&row, "created", gravidar_key_created);
    status_u64(&row, "time_again", gravidar_time_again);
    status_int(&row, "again_armed", gravidar_again_armed);
    status_u64(&row, "again_zeroed", gravidar_again_zeroed);
    status_u64(&row, "again_busy", gravidar_again_busy);
    status_u64(&row, "again_clock_ms", gravidar_again_clock_ms);
    status_u64(&row, "early_clamped", gravidar_early_clamped);
    status_u64(&row, "threads_ahead", gravidar_threads_ahead);
    status_u64(&row, "threads_lead_ms", gravidar_threads_lead_ms);
    status_u64(&row, "again_queue_dropped", gravidar_again_queue_dropped);
    return status_end(&row);
}

/* ---- X4's call of slot 7 ---- */

static void gravidar_unit(void *unit, void *queue, void *result) {
    /* 'shadow': the unit's state copied before the pass writes it (gravidar_shadow.h). */
    gshadow_cow(unit);
    gravidar_unit_fn original = (gravidar_unit_fn)(X4P(GRAVIDAR_UNIT_APPLY));
    unsigned actor = gravidar_in_frame ? gravidar_actor(unit) : 0;
    if (!actor) {
        if (gravidar_key_all && gravidar_in_frame && stats.active && boot_phase == 3) {
            gravidar_key_unit(original, unit, queue, result);
        } else {
            original(unit, queue, result);
        }
        return;
    }
    if (gravidar_initial && gravidar_initialized[actor - 1] != unit) {
        InterlockedIncrement64(&gravidar_failures);
        original(unit, queue, result);
        return;
    }
    gravidar_sample *s = &gravidar_samples[actor - 1];
    if (s->tick != stats.issued) {
        s->tick = stats.issued;
        s->calls = 0;
    }
    ++s->calls;
    ++gravidar_calls;
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    if (!tls || !tls[0] || !read_local((unsigned char *)tls[0] + 0x300, &s->time, 8) ||
        !read_local((unsigned char *)tls[0] + 0x318, &s->rng_before, 8) ||
        !read_local((unsigned char *)unit + 0xa8, s->before, 24) ||
        !gravidar_snapshot_contacts(s, unit, result, 0)) {
        InterlockedIncrement64(&gravidar_failures);
        original(unit, queue, result);
        return;
    }
    gravidar_execute(original, s, actor, (uint64_t *)((unsigned char *)tls[0] + 0x318), unit, queue, result);
    if (!read_local((unsigned char *)unit + 0xa8, s->after, 24) ||
        !gravidar_snapshot_contacts(s, unit, result, 1)) {
        InterlockedIncrement64(&gravidar_failures);
    }
}

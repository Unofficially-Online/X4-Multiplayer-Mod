/* Join part: test seams, the saver's and the joiner's state, small helpers.
 * Included by session/join/join.h only. */

/* ---- Test seams: reads, identity and script lookups ---- */

typedef int (*join_reader)(const void *, void *, size_t);
static join_reader join_read = sample_read;
/* Portable key of a runtime ID (tests replace it). */
static uint64_t join_key_native(uint64_t runtime, unsigned *klass) {
    return world_identity_key(runtime, klass);
}
static uint64_t (*join_key)(uint64_t, unsigned *) = join_key_native;
static uint64_t join_script_native(uintptr_t ctx) {
    char name[96];
    return ai_script((void *)ctx, name);
}
static uint64_t (*join_script)(uintptr_t) = join_script_native;
/* The script's name text (diagnostic rows); 0 unreadable. */
static int join_script_name_native(uintptr_t ctx, char name[96]) {
    return ai_script((void *)ctx, name) != 0;
}
static int (*join_script_name)(uintptr_t, char[96]) = join_script_name_native;

/* ---- The saver's state: the UI thread arms it, the main thread fills it at the boundary ---- */

/* What the last portable digest was made of, for the saver's own log: "HEALTH=497081:ac0fa9c5,POSE=...". Two savers
 * whose digests differ are unlike in the kinds that differ here. */
static char join_kinds[1024];
static struct {
    int state, mode;
    unsigned why, slot_k, mask;
    uint64_t tick;
    char name[24];
    WCHAR folder[MAX_PATH];
    uintptr_t mw_tls;
    unsigned char package_sha[32], portable[16], save_sha[32];
    uint64_t save_bytes, package_bytes, save_us, capture_us;
    unsigned modified_cleared, possible;
    char detail[320];
    char *lua;
    size_t lua_len;
    uint32_t nlua;
    unsigned char fixture[12];
    uint32_t health, pose, shield, nav, attn, keys, path, region, flight, spline, agent, route, param, dock,
            steer, steerpt, solver, bullet, grav, gravc, gravs, splm, splme, splmseg, gravn, gravp, gravq,
            jobe, evqt, gravd, viewk, viewkc, viewf, viewp, shoot, attk, livef, spec, navc, jobs, gone, body,
            bupd, ldc, navt, nmesh, noct, agtt, agcb, pbnk, pend, gravb, viewl, ikv, rcnt, ecos, shpw, trdn,
            npca, jobg, code, engr, shgr, bnds, omgs, resv, pcsv, conn, warp, ares, lstn, undk, srcs, fobj,
            anis, anil, zref, sref, pmod, need, acct, kids, door, dron, refp, spwn, dkey, defr, bclk, hwcf,
            turt, smov, bayf; /* the world side table at the last capture */
    uint32_t solver_over, bullet_fault; /* dormant solvers past the cap, bullets not readable */
    uint32_t solver_mapped; /* version 12: solver qwords that were addresses of this process */
    uint32_t solver_unknown; /* solvers that name a place of X4 the map does not know */
    uint32_t gravq_global,
            gravq_busy; /* GRAVQ: entries in the event queue at T (not carried), worker not idle */
    uint32_t evq_sources, evq_events, evq_due, evq_fault;
    char evq_top[640]; /* census: sources with timed events at T, events, due by T+1, top classes */
    uint32_t grav_unmapped, grav_fault, grav_passive,
            grav_dead; /* GRAV capture: units without a portable owner, faults, passive units */
    uint32_t bullet_blocks;
    uint64_t bullet_live,
            bullet_unkeyed; /* BULLET's registry walk: blocks, live components, bullets keyed by runtime ID */
} join_cap;

/* ---- The joiner's state: the UI thread at the load, the main thread at the admission ---- */

#define JOIN_ROWS 40u /* unpaired samples kept at the admission (gate.join_unpaired; the probe reads 40) */
/* runtime IDs of imported objects the package names no portable ID for: 5,000 to 7,000 in a busy save */
#define JOIN_UNMAPPED_SET 65536u
#define JOIN_ROW_SIDE 4u /* per kind (md, ctx) and side (session, joiner) */
static struct {
    int loaded, admitted, based, mode, skip_dt;
    join_tables t;
    uint64_t handover;
    join_id_rec *idmap;
    uint32_t idmap_mask;
    volatile LONG64 imported, mapped_saved, mapped_created, unmapped, created_failures, record_failures;
    uint64_t ctx_missing, ctx_extra, ctx_ambiguous, wake_applied, wake_missing, wake_erased, vec_applied,
            vec_missing, mask_cleared, md_applied, md_missing, md_extra, md_dropped, md_ambiguous,
            md_activation_fixed, md_activation_far, md_diff[4], clock_fixed, ids_skipped;
    double clock_delta;
    unsigned why;
    char detail[320];
    uint64_t health_applied, health_hull_fixed, health_shield_fixed, health_missing, health_shape,
            health_conflict, pose_applied, pose_fixed, pose_missing, pose_shape;
    /* version 3 (session/join/join_world.h join_admit_world): */
    uint64_t shield_applied, shield_fixed, shield_mods, shield_missing, shield_shape, shield_conflict;
    uint64_t nav_applied, nav_fixed, nav_missing, nav_shape, nav_unmapped, nav_field[10];
    uint64_t attn_applied, attn_level_fixed, attn_due_fixed, attn_missing, attn_shape;
    uint64_t keys_applied[JOIN_KEYS_TABLES], keys_known, keys_unarmed, keys_actor, keys_full;
    uint64_t created_extra, created_extra_loaded;
    /* version 4 (session/join/join_world.h join_admit_path, join_admit_region): */
    uint64_t path_members, path_pending, path_missing, path_local, path_extra, path_shape, path_primed;
    uint64_t region_applied, region_fixed, region_missing, region_shape;
    /* version 5 (session/join/join_world.h join_admit_flight): */
    uint64_t flight_applied, flight_fixed, flight_spline, flight_missing, flight_kind, flight_other,
            flight_shape, flight_alloc, flight_word;
    /* version 6 (session/join/join_world.h join_admit_agent): per field, the records whose field differed
     * (JOIN_AGENT_FIELDS order) */
    uint64_t agent_applied, agent_fixed, agent_missing, agent_shape, agent_state, agent_field[43];
    /* version 7 (session/join/join_world.h join_admit_route): */
    uint64_t route_applied, route_rebuilt, route_fixed, route_missing, route_other, route_unmapped,
            route_shape;
    /* version 8 (join_admit_param, join_admit_dock): read, write, own: records whose slot of that role
     * differed; turn: records whose own copy's turn rates differed */
    uint64_t param_applied, param_fixed, param_missing, param_shape, param_unmapped, param_read, param_write,
            param_own, param_turn;
    uint64_t dock_applied, dock_fixed, dock_missing, dock_kind, dock_shape;
    /* version 9 (join_admit_steer): rebuilt: records whose path vector was refilled; job: the session had an
     * async path job */
    uint64_t steer_applied, steer_fixed, steer_missing, steer_kind, steer_shape, steer_unmapped, steer_other,
            steer_job, steer_rebuilt;
    /* version 10 (join_admit_solver): created: the Agent had no solver yet; kind: the model is another class
     * than the session's */
    uint64_t solver_applied, solver_fixed, solver_created, solver_missing, solver_shape, solver_kind,
            solver_heap, solver_unknown; /* unknown: refused, its tables of X4 are not those of the solver here */
    /* version 11 (join_admit_grav): units applied, written, not found, another kind, shape (a list that does
     * not fit, no worker), contacts written, contacts without a joiner object, lists rebuilt in a new buffer;
     * sources (lists written, entries missing), sectors; gravs_cursor 1 set, 2 no record or no ai_schedule, 3
     * refused */
    uint64_t grav_dead, grav_applied, grav_fixed, grav_missing, grav_kind, grav_shape, grav_contacts,
            grav_unmapped, grav_buffers, gravs_lists, gravs_missing, gravs_sectors, grav_created,
            gravs_cursor,
            /* version 12 (join_admit_splm): applied, fixed, missing, kind, shape (a joiner route not empty, a
             * list that does not fit), other (a record the saver could not carry or requests pending at T),
             * allocations failed, entries rebuilt */
            splm_applied, splm_fixed, splm_missing, splm_kind, splm_shape, splm_other, splm_alloc,
            splm_entries,
            /* GRAVN: groups whose neighbour list was rewritten, groups the session named that the joiner
             * lacks, neighbours not found */
            gravn_groups, gravn_fixed, gravn_missing, gravn_unfound,
            /* GRAVP: poses written, already equal, objects not found, the session published one the joiner
             * has not, the reverse */
            gravp_fixed, gravp_equal, gravp_missing, gravp_absent, gravp_extra,
            /* GRAVQ: posts rebuilt, records without a portable source or a joiner object, other records,
             * worker not idle, allocations failed, entries the joiner's list already held */
            gravq_posted, gravq_unmapped, gravq_other, gravq_busy, gravq_alloc, gravq_had,
            /* JOBE: the schedule written, no job engine; the joiner's own last run (bits) and cursor length
             * before it */
            jobe_applied, jobe_missing, jobe_prev_last, jobe_prev_len,
            jobe_held, /* held: imports that found the switch on */
            /* EVQT: the joiner's own events of the rebuilt classes removed (per source and type), the
             * session's posted, records of other classes left to the load, records without a portable source
             * or a joiner object, allocations failed */
            evqt_removed, evqt_posted, evqt_other, evqt_missing, evqt_alloc,
            /* GRAVD: cached parents written, already equal, ships or parents not found */
            gravd_fixed, gravd_equal, gravd_missing, gravd_unmapped,
            /* VIEWK: children lists and flags written, views already equal, components not found, unmapped or
             * unread, a session's child not among the joiner's */
            viewk_children, viewk_flags, viewk_equal, viewk_missing, viewk_unmapped, viewk_superset,
            /* VIEWF: flag words written, already equal, components not found, attention words written, in
             * flight (kept) */
            viewf_written, viewf_equal, viewf_missing, viewf_attention, viewf_inflight,
            /* VIEWP: poses written at the admission, already equal, components not found or without a pose */
            viewp_written, viewp_equal, viewp_missing,
            /* SHOOT: controllers written at the admission, already equal, weapons not found or without a
             * controller, controller of another class; last shot times written, beyond the save's rounding;
             * of the controllers missing at the admission, those present after T+1 and after T+2 (same
             * class) */
            shoot_written, shoot_equal, shoot_missing, shoot_class, shoot_time, shoot_far, shoot_late[2],
            /* ATTK: objects with a time written, all equal, not found (or no destructible), attacker or
             * method differ, a time beyond the save's rounding */
            attk_written, attk_equal, attk_missing, attk_conflict, attk_far,
            /* LIVEF: objects whose live flags were written, already equal, not found or of another class */
            livef_written, livef_equal, livef_missing,
            /* SPEC: entries written, already equal, of which flags, class or interval differed; entries the
             * joiner lacks (or its component), entries only the joiner holds */
            spec_written, spec_equal, spec_conflict, spec_missing, spec_extra, spec_added,
            /* NAVC: controllers whose cache was written, already equal, not found */
            navc_written, navc_equal, navc_missing,
            /* JOBS: jobs whose state word differs (compared only), equal, not found by ID or without a state
             * object */
            jobs_written, jobs_equal, jobs_missing, jobs_active_differ, jobs_waiting_differ, job_ships[3];
    uint32_t evq_sources, evq_events, evq_due, evq_fault;
    char evq_top[640];
    /* evq_*: the census at the admission, of the joiner's own load */
    volatile LONG64 unmapped_ids[JOIN_UNMAPPED_SET];
    volatile LONG64 unmapped_set_full;
    /* Of those, the sources the package names by the session's runtime ID (EVQT RUNTIME, due at T): the
     * joiner's runtime ID and, in the same slot, the session's (join_named_note). */
    volatile LONG64 named_ids[JOIN_UNMAPPED_SET];
    uint64_t named_saved[JOIN_UNMAPPED_SET];
    /* status bootev_named: the session's due events of such sources, sources found, events posted back */
    uint32_t named_due, named_back;
    volatile LONG64 named_found;
    char rows[JOIN_ROWS][400];
    unsigned nrows;
} join_rx;
static volatile LONG64 join_failures;

static int join_fail_cap(unsigned why, const char *detail) {
    join_cap.state = JOIN_FAILED;
    join_cap.why = why;
    snprintf(join_cap.detail, sizeof(join_cap.detail), "%s", detail ? detail : "-");
    InterlockedIncrement64(&join_failures);
    return 0;
}
static int join_fail_rx(unsigned why, const char *detail) {
    join_rx.why = why;
    snprintf(join_rx.detail, sizeof(join_rx.detail), "%s", detail ? detail : "-");
    InterlockedIncrement64(&join_failures);
    return 0;
}
#ifndef X4MP_RUST_JOIN /* admit_ai_md's (Rust: c_api row_add) */
/* An unpaired sample row of the admission (gate.join_unpaired). */
static void join_row(const char *format, ...) {
    if (join_rx.nrows >= JOIN_ROWS) {
        return;
    }
    va_list list;
    va_start(list, format);
    vsnprintf(join_rx.rows[join_rx.nrows], sizeof(join_rx.rows[0]), format, list);
    va_end(list);
    ++join_rx.nrows;
}
#endif /* X4MP_RUST_JOIN */

/* ---- A part of the world ----
 * An admission of one sector (session/own_snap: the identities are those under it) still meets references that lead
 * out of it: a ship on its way to a gate, a target elsewhere. Only references ask here, never the object a record is
 * for. NULL: the identities are the whole world's, what they do not hold is not there. */
static uint64_t (*join_ref_outside)(uint64_t portable);
static unsigned join_refs_outside; /* references found this way since the caller's 0 */
__attribute__((unused)) static uint64_t join_ref_find(uint64_t portable) {
    const uint64_t runtime = join_ref_outside ? join_ref_outside(portable) : 0;
    join_refs_outside += runtime != 0;
    return runtime;
}

/* ---- Small helpers ---- */

/* The first room is for few records: a capture of one ship (own_snap/sums.h) makes some twenty lists, most for one to thirty.
 * Room for 256 was 200 to 320 KB in each list of long records, which the heap may fetch from the system and give back each time
 * (INFERENCE). MEASURED in the rows about sectors: 0.3 to 0.5 ms for 7 objects, and 2 to 4 microseconds for each one more. */
#define JOIN_FIRST_ROOM 16u
static int join_grow(void **items, uint32_t *count, uint32_t *cap, size_t size) {
    if (*count < *cap) {
        return 1;
    }
    uint32_t next = *cap ? *cap * 2u : JOIN_FIRST_ROOM;
    if (next > JOIN_MAX_RECORDS) {
        return 0;
    }
    void *p = realloc(*items, (size_t)next * size);
    if (!p) {
        return 0;
    }
    *items = p;
    *cap = next;
    return 1;
}
#define JOIN_PUSH(arr, n, cap, value) \
    (join_grow((void **)&(arr), &(n), &(cap), sizeof(*(arr))) ? ((arr)[(n)++] = (value), 1) : 0)
static void join_tables_free(join_tables *t) {
    free(t->ctx);
    free(t->wake);
    free(t->vec);
    free(t->md);
    free(t->ids);
    free(t->modules);
    free(t->lua);
    free(t->health);
    free(t->pose);
    free(t->shield);
    free(t->nav);
    free(t->attn);
    free(t->keys);
    free(t->path);
    free(t->region);
    free(t->flight);
    free(t->spline);
    free(t->agent);
    free(t->route);
    free(t->param);
    free(t->dock);
    free(t->steer);
    free(t->steerpt);
    free(t->solver);
    free(t->bullet);
    free(t->grav);
    free(t->gravc);
    free(t->gravs);
    free(t->splm);
    free(t->splme);
    free(t->splmseg);
    free(t->gravn);
    free(t->gravp);
    free(t->gravq);
    free(t->jobe);
    free(t->evqt);
    free(t->gravd);
    free(t->viewk);
    free(t->viewkc);
    free(t->viewf);
    free(t->viewp);
    free(t->shoot);
    free(t->attk);
    free(t->livef);
    free(t->spec);
    free(t->navc);
    free(t->jobs);
    free(t->gone);
    free(t->body);
    free(t->bupd);
    free(t->ldc);
    free(t->navt);
    free(t->nmesh);
    free(t->noct);
    free(t->agtt);
    free(t->agcb);
    free(t->pbnk);
    free(t->pend);
    free(t->gravb);
    free(t->viewl);
    free(t->ikv);
    free(t->rcnt);
    free(t->ecos);
    free(t->shpw);
    free(t->trdn);
    free(t->npca);
    free(t->jobg);
    free(t->code);
    free(t->engr);
    free(t->shgr);
    free(t->bnds);
    free(t->omgs);
    free(t->resv);
    free(t->pcsv);
    free(t->conn);
    free(t->warp);
    free(t->ares);
    free(t->lstn);
    free(t->undk);
    free(t->srcs);
    free(t->fobj);
    free(t->cuei);
    free(t->anis);
    free(t->anil);
    free(t->zref);
    free(t->sref);
    free(t->pmod);
    free(t->need);
    free(t->acct);
    free(t->kids);
    free(t->door);
    free(t->dron);
    free(t->refp);
    free(t->spwn);
    free(t->dkey);
    free(t->defr);
    free(t->bclk);
    free(t->hwcf);
    free(t->turt);
    free(t->smov);
    free(t->bayf);
    free(t->rrcs);
    free(t->viewm);
    free(t->adapt);
    free(t->plans);
    free(t->spoken);
    free(t->speakers);
    free(t->pickups);
    free(t->turns);
    free(t->fuses);
    free(t->clips);
    free(t->rows);
    free(t->scenes);
    free(t->cells);
    memset(t, 0, sizeof(*t));
}
static uint64_t join_bits(double v) {
    uint64_t b;
    memcpy(&b, &v, 8);
    return b;
}
static double join_double(uint64_t b) {
    double v;
    memcpy(&v, &b, 8);
    return v;
}
#ifndef X4MP_RUST_JOIN /* admit_ai_md's and capture's (Rust in session/join/join) */
static int join_ctx_cmp(const void *a, const void *b) {
    const join_ctx_rec *x = a, *y = b;
    if (x->klass != y->klass) {
        return x->klass < y->klass ? -1 : 1;
    }
    if (x->owner != y->owner) {
        return x->owner < y->owner ? -1 : 1;
    }
    if (x->script != y->script) {
        return x->script < y->script ? -1 : 1;
    }
    return x->version < y->version ? -1 : x->version > y->version;
}
#endif /* X4MP_RUST_JOIN */
static int join_md_order(const void *a, const void *b) {
    const join_md_rec *x = a, *y = b;
    double s = join_double(x->time), t = join_double(y->time);
    if (s != t) {
        return s < t ? -1 : 1;
    }
    return x->seq < y->seq ? -1 : x->seq > y->seq;
}
#ifndef X4MP_RUST_JOIN /* admit_ai_md's (Rust: cues_admit.rs) */
static int join_md_keycmp(const join_md_rec *x, const join_md_rec *y) {
    if (x->name != y->name) {
        return x->name < y->name ? -1 : 1;
    }
    if (x->root != y->root) {
        return x->root < y->root ? -1 : 1;
    }
    if (x->ordinal != y->ordinal) {
        return x->ordinal < y->ordinal ? -1 : 1;
    }
    if (x->kind != y->kind) {
        return x->kind < y->kind ? -1 : 1;
    }
    if (x->state != y->state) {
        return x->state < y->state ? -1 : 1;
    }
    return 0; /* not the activation: the save rounds it, the admission restores it */
}
static int join_md_keysort(const void *a, const void *b) {
    int c = join_md_keycmp(a, b);
    if (c) {
        return c;
    }
    return join_md_order(a, b);
}
#endif /* X4MP_RUST_JOIN */

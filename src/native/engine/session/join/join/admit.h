/* Join part: clocks, counters, runtime IDs, absent slots, the admission itself.
 * Included by session/join/join.h only. */

/* ---- Clocks and counters: the construction ID counter, the unpaused clock ---- */

/* rid set mode: the joiner's next ID skips forward to the session's; the run up to it stays unused. */
/* X4's construction ID counter (presentation/ui/menus/ui_construct.h): the next ID a build item draws. A
 * joiner's load draws more than the session's had. The session's at T rides the GATE record and the admission
 * sets it (status cid=session:joiner_before). */
#define JOIN_CID_COUNTER 0x38f4dd0u
#define JOIN_CID_LOCK 0x3d6b940u
static uint64_t join_cid_before;
/* X4 initializes the lock at its start; a zeroed one, never initialized as in a mapped image of the tests, is
 * left alone. */
static int join_cid_ready(const CRITICAL_SECTION *l) {
    return l->LockCount != 0 || l->DebugInfo || l->SpinCount;
}
static uint64_t join_cid_get(void) {
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(X4P(JOIN_CID_LOCK));
    uint64_t v;
    if (!join_cid_ready(lock)) {
        return 0;
    }
    EnterCriticalSection(lock);
    v = *(volatile uint64_t *)(X4P(JOIN_CID_COUNTER));
    LeaveCriticalSection(lock);
    return v;
}
static void join_admit_cid(void) {
    if (join_rx.t.version < 13 || !join_rx.t.gate.cid) {
        return;
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(X4P(JOIN_CID_LOCK));
    if (!join_cid_ready(lock)) {
        return;
    }
    EnterCriticalSection(lock);
    join_cid_before = *(volatile uint64_t *)(X4P(JOIN_CID_COUNTER));
    *(volatile uint64_t *)(X4P(JOIN_CID_COUNTER)) = join_rx.t.gate.cid;
    LeaveCriticalSection(lock);
}
/* The unpaused clock (presentation/ui/speech_clock.h): NPC speech lines end on it. With
 * native_gate_speech_clock every session client holds the same double at T; a joiner's boot left another
 * value. The saver's value at T rides the GATE record; the admission writes it and marks the speech clock
 * set, so the joiner adds the same steps from T on. Status unpaused=session:joiner_before (0:0 when not
 * carried). */
static uint64_t join_unpaused_before;
static uint64_t join_unpaused_get(void) {
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(X4P(SCLOCK_LOCK));
    uint64_t v;
    if (!join_cid_ready(lock)) {
        return 0;
    }
    EnterCriticalSection(lock);
    v = *(volatile uint64_t *)(X4P(SCLOCK_CLOCK));
    LeaveCriticalSection(lock);
    return v;
}
static void join_admit_unpaused(void) {
    if (join_rx.t.version < 13 || !join_rx.t.gate.unpaused) {
        return;
    }
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(void *)(X4P(SCLOCK_LOCK));
    if (!join_cid_ready(lock)) {
        return;
    }
    EnterCriticalSection(lock);
    join_unpaused_before = *(volatile uint64_t *)(X4P(SCLOCK_CLOCK));
    *(volatile uint64_t *)(X4P(SCLOCK_CLOCK)) = join_rx.t.gate.unpaused;
    LeaveCriticalSection(lock);
    if (sclock_armed) {
        sclock_before_bits = join_unpaused_before;
        sclock_set = 1;
        sclock_set_tick = stats.issued;
        sclock_stage = "join";
    }
}

/* ---- The nav mesh and nav octree adopted ---- */

/* NMESH (determinism/navigation/nav_mesh.h): the saver's nav mesh receipt, its count and the terms it folded of the
 * helpers X4 holds. The joiner adopts them and leaves its catch-up builds of those helpers out of its fold up to T +
 * JOIN_NMESH_CATCHUP (status nmesh=adopted:skipped). */
#define JOIN_NMESH_CATCHUP 10u
static int join_nmesh_adopted;
static void join_capture_nmesh(join_tables *t) {
    uint64_t receipt = 0, builds = 0;
    const uint64_t *terms = NULL;
    uint32_t n = 0;
    if (!nmesh_join_state(&receipt, &builds, &terms, &n)) {
        return;
    }
    join_nmesh_rec *r = malloc((size_t)(n + 2u) * sizeof(*r));
    if (!r) {
        return;
    }
    r[0].v = receipt;
    r[1].v = builds;
    t->nmesh = r;
    t->nnmesh = 2u + join_mesh_held_terms(terms, n, r + 2);
}
static void join_admit_nmesh(void) {
    const join_tables *s = &join_rx.t;
    if (s->version < 13 || s->nnmesh < 2) {
        return;
    }
    join_nmesh_adopted = nmesh_join_adopt(s->nmesh[0].v, s->nmesh[1].v, &s->nmesh[2].v, s->nnmesh - 2u,
                                          s->gate.tick + JOIN_NMESH_CATCHUP);
    if (join_nmesh_adopted) {
        join_mesh_requests_forget(s->gate.tick);
        join_mesh_requests_ask(s->gate.tick, &s->nmesh[2].v, s->nnmesh - 2u);
    }
}
/* NOCT (determinism/navigation/nav_octree.h noct_join_export, noct_join_adopt). Status
 * noct=adopted:live:requested:hidden:unbuilt:unmapped noct_cap=. */
static int join_noct_adopted;
static uint64_t join_noct_counts[4], join_noct_unmapped;
static int join_noct_shape(const join_noct_rec *r, uint32_t n) {
    if (!n || r[0].kind != JOIN_NOCT_HEAD || r[0].b > r[0].a) {
        return 0;
    }
    uint32_t i = 1;
    uint64_t want = r[0].b;
    for (; i < n && r[i].kind == JOIN_NOCT_ENTRY; i++) {
        if (r[i].a != want || r[i].flag > 1u || r[i].d > 1u) {
            return 0;
        }
        ++want;
    }
    if (want != r[0].a) {
        return 0;
    }
    for (; i < n && r[i].kind == JOIN_NOCT_HIDDEN; i++) {
        if (r[i].flag > 1u) {
            return 0;
        }
    }
    for (; i < n; i++) {
        if (r[i].kind != JOIN_NOCT_SHOWN || r[i].flag > 1u || !r[i].b) {
            return 0;
        }
    }
    return 1;
}
static void join_capture_noct(join_tables *t) {
    uint64_t head[4];
    noct_join_entry *e = NULL;
    noct_join_hide *h = NULL, *s = NULL;
    uint32_t ne = 0, nh = 0, ns = 0;
    if (!noct_join_export(head, &e, &ne, &h, &nh)) {
        return;
    }
    if (!noct_join_export_shown(&s, &ns)) {
        s = NULL;
        ns = 0;
    }
    join_noct_rec *r = calloc((size_t)ne + nh + ns + 1u, sizeof(*r));
    if (!r) {
        free(e);
        free(h);
        free(s);
        return;
    }
    uint32_t n = 0;
    r[n++] = (join_noct_rec){head[0], head[1], head[2], head[3], 0, 0, JOIN_NOCT_HEAD, 0, 0};
    for (uint32_t i = 0; i < ne; i++) {
        unsigned klass = 0;
        uint64_t portable = e[i].id ? join_key(e[i].id, &klass) : 0;
        r[n++] = (join_noct_rec){e[i].index, portable,        e[i].assigned, e[i].live, klass,
                                 e[i].flag,  JOIN_NOCT_ENTRY, e[i].agreed,   e[i].shown};
    }
    for (uint32_t i = 0; i < nh; i++) {
        unsigned klass = 0;
        uint64_t portable = h[i].id ? join_key(h[i].id, &klass) : 0;
        if (portable) {
            r[n++] = (join_noct_rec){h[i].due, portable, 0, 0, klass, h[i].flag, JOIN_NOCT_HIDDEN, 0, 0};
        }
    }
    for (uint32_t i = 0; i < ns; i++) {
        unsigned klass = 0;
        uint64_t portable = s[i].id ? join_key(s[i].id, &klass) : 0;
        if (portable) {
            r[n++] = (join_noct_rec){0, portable, 0, 0, klass, s[i].flag, JOIN_NOCT_SHOWN, 0, 0};
        }
    }
    free(e);
    free(h);
    free(s);
    t->noct = r;
    t->nnoct = n;
}
/* The joiner, after the adoption: records of its own load the session has not (extra=, the first one's name). What they
 * asked for is taken out again behind the first join's wait (nav_octree/hot_join.h noct_join_extras): the session misses
 * it. */
static void join_noct_extra(uint64_t tick, const noct_join_entry *e, uint32_t ne, uint32_t nh,
                            const noct_join_hide *shown, uint32_t ns) {
    uint64_t *named = calloc((size_t)ne + ns + 1u, sizeof(*named)), first = 0;
    uint32_t n = 0;
    unsigned klass = 0;
    if (!named) {
        return;
    }
    for (uint32_t i = 0; i < ne; i++) {
        if (e[i].live && e[i].id) {
            named[n++] = e[i].id * 2u + (e[i].flag & 1u);
        }
    }
    for (uint32_t i = 0; i < ns; i++) {
        if (shown[i].id) {
            named[n++] = shown[i].id * 2u + (shown[i].flag & 1u);
        }
    }
    const unsigned records = noct_record_count, extra = noct_join_extras(named, n, &first);
    free(named);
    char row[240];
    const uint64_t name = first ? join_key(first >> 1, &klass) : 0;
    const int length =
            snprintf(row, sizeof(row),
                     "[X4LAN] NATIVE_GATE JOIN_MODELS tick=%llu joiner=1 shown=%u entries=%u hidden=%u "
                     "records=%u extra=%u first=%016llx klass=%u flag=%u\r\n",
                     (unsigned long long)tick, ns, ne, nh, records, extra, (unsigned long long)name, klass,
                     (unsigned)(first & 1u));
    if (length > 0) {
        crash_note_write(row, length < (int)sizeof(row) ? length : (int)sizeof(row) - 1);
    }
}
static void join_admit_noct(const join_tables *s, const join_tables *mine) {
    if (s->version < 13 || !s->nnoct) {
        return;
    }
    uint32_t ne = 0, nh = 0, ns = 0;
    for (uint32_t i = 1; i < s->nnoct; i++) {
        if (s->noct[i].kind == JOIN_NOCT_ENTRY) {
            ++ne;
        } else if (s->noct[i].kind == JOIN_NOCT_SHOWN) {
            ++ns;
        } else {
            ++nh;
        }
    }
    noct_join_entry *e = calloc(ne ? ne : 1u, sizeof(*e));
    noct_join_hide *h = calloc(nh ? nh : 1u, sizeof(*h));
    void **oe = calloc(ne ? ne : 1u, sizeof(void *)), **oh = calloc(nh ? nh : 1u, sizeof(void *));
    if (!e || !h || !oe || !oh) {
        free(e);
        free(h);
        free(oe);
        free(oh);
        return;
    }
    uint32_t je = 0, jh = 0;
    for (uint32_t i = 1; i < s->nnoct; i++) {
        const join_noct_rec *r = &s->noct[i];
        if (r->kind == JOIN_NOCT_SHOWN) {
            continue;
        }
        const uint64_t runtime = r->b ? join_runtime_of(mine, r->b) : 0;
        unsigned char *object = runtime ? join_object(runtime) : NULL;
        if (r->b && !object) {
            ++join_noct_unmapped;
        }
        if (r->kind == JOIN_NOCT_ENTRY) {
            e[je] = (noct_join_entry){.index = r->a,
                                      .id = runtime,
                                      .assigned = r->c,
                                      .flag = r->flag,
                                      .agreed = r->agreed,
                                      .shown = r->shown,
                                      .live = (uint8_t)r->d};
            oe[je++] = object;
        } else {
            h[jh] = (noct_join_hide){.id = runtime, .due = r->a, .flag = r->flag};
            oh[jh++] = object;
        }
    }
    const uint64_t head[4] = {s->noct[0].a, s->noct[0].b, s->noct[0].c, s->noct[0].d};
    join_noct_adopted = noct_join_adopt(head, e, ne, h, nh, oe, oh, join_noct_counts);
    free(oe);
    free(oh);
    if (!ns) {
        join_noct_extra(s->gate.tick, e, ne, nh, NULL, 0);
        free(e);
        free(h);
        return;
    }
    noct_join_hide *sh = calloc(ns, sizeof(*sh));
    void **os = calloc(ns, sizeof(void *));
    uint32_t js = 0;
    if (!sh || !os) {
        free(e);
        free(h);
        free(sh);
        free(os);
        return;
    }
    for (uint32_t i = 1; i < s->nnoct; i++) {
        const join_noct_rec *r = &s->noct[i];
        if (r->kind != JOIN_NOCT_SHOWN) {
            continue;
        }
        const uint64_t runtime = join_runtime_of(mine, r->b);
        unsigned char *object = runtime ? join_object(runtime) : NULL;
        if (!object) {
            ++join_noct_unmapped;
        }
        sh[js] = (noct_join_hide){.id = runtime, .due = 0, .flag = r->flag};
        os[js++] = object;
    }
    if (!noct_join_adopt_shown(sh, js, os)) {
        join_noct_adopted = 0;
    }
    join_noct_extra(s->gate.tick, e, ne, nh, sh, js);
    free(e);
    free(h);
    free(sh);
    free(os);
}

/* ---- Runtime IDs ---- */

static int join_admit_recycle(unsigned char *map, CRITICAL_SECTION *lock, int ids) {
    const char *why = NULL;
    size_t n = 0;
    const unsigned char *bytes = join_rrcs_bytes(&join_rx.t, &n);
    int ok = ids && bytes && rrc->on && rrc_join_import(rrc, map, bytes, n, rrc->own_slot);
    if (ok) {
        join_rx.ids_skipped = 0;
        rid_next_id = rid_next(map);
    } else {
        why = !ids ? "rid_recycle_ids" : rrc->stage ? rrc->stage : "rid_recycle";
    }
    LeaveCriticalSection(lock);
    return ok ? 1
              : join_fail_rx(JOIN_WHY_MISMATCH,
                             why);   /* in every mode: a joiner on another list parts at its first ID */
}
static int join_admit_rid(void) {
    if (rid_mode != RID_SET || !join_rx.t.gate.rid_next) {
        join_ids_restore();
        return 1;
    }
    unsigned char *map = rid_map();
    if (!map) {
        join_ids_restore();
        return join_fail_rx(JOIN_WHY_CAPTURE, "rid_map");
    }
    CRITICAL_SECTION *lock = rid_map_lock(map);
    EnterCriticalSection(lock);
    const int ids = InterlockedExchange(&join_ids_active, 0) !=
                    0; /* session/join/join_ids.h: the load is over, its list closed */
    rid_counts_t c = rid_counts(map);
    uint32_t want = (uint32_t)(join_rx.t.gate.rid_next & 0x1ffffffu);
    int ok = 1;
    const char *why = "rid";
    if (join_ids_recycle_blocks) {
        return join_admit_recycle(map, lock, ids);
    }
    if (join_rx.t.gate.rid_next >> 25) {
        ok = 0;
        why = "rid_generation";
    } else if (ids) { /* the saved objects hold their slots below the session's next one */
        ok = join_ids_skip(map, want, &why);
        if (ok) {
            join_rx.ids_skipped = (uint64_t)join_ids_skipped;
            rid_next_id = rid_next(map);
        }
    } else if (!c.head || c.head > want) {
        ok = 0;
        why = "rid_head_past";
    } else {
        for (uint32_t slot = c.head; slot < want && ok; slot++) {
            const volatile uint64_t *p = rid_slot(map, slot);
            if (!p || rid_slot_used(map, slot) || (uint32_t)(*p >> 32) != slot + 1u) {
                ok = 0;
                why = "rid_run";
            }
        }
        volatile uint64_t *first = rid_slot(map, want);
        if (ok && (!first || rid_slot_used(map, want) || c.free < want - c.head + 1u)) {
            ok = 0;
            why = "rid_target";
        }
        if (ok) {
            *first &= 0xffffffff00000000ULL;
            *(volatile uint32_t *)(map + RID_F_HEAD) = want;
            *(volatile uint32_t *)(map + RID_F_FREE) = c.free - (want - c.head);
            join_rx.ids_skipped = want - c.head;
            rid_next_id = rid_next(map);
        }
    }
    LeaveCriticalSection(lock);
    return ok || join_rx.mode != JOIN_STRICT ? 1 : join_fail_rx(JOIN_WHY_MISMATCH, why);
}

/* ---- Absent slots and the missions table ---- */

/* The session's absent-slot state at T (the package's Lua line pilot_absent=...,
 * players/input/pilot_inputs.h), restored natively at the admission: the probe restores its Lua lines only
 * after T+1 was issued, too late for the gate's replay of T+1's records. The probe's restore afterwards
 * writes the same values. 1: restored, or nothing to restore; 0: the session's state refused. */
static uint64_t join_pilot_absent_restored, join_mpp_restored, join_mpp_refused;
/* The package's Lua line of a provider ("name=text"): its text and length, NULL when there is none. */
static const char *join_lua_line(const char *name, size_t *length) {
    const char *lua = join_rx.t.lua;
    const size_t len = join_rx.t.lua_len, klen = strlen(name);
    for (size_t at = 0; lua && at < len;) {
        size_t end = at;
        while (end < len && lua[end] != '\n') {
            ++end;
        }
        if (end - at > klen && lua[at + klen] == '=' && !memcmp(lua + at, name, klen)) {
            *length = end - at - klen - 1u;
            return lua + at + klen + 1u;
        }
        at = end + 1u;
    }
    return NULL;
}
static int join_admit_pilot_absent(void) {
    size_t n = 0;
    const char *line = pilot_absent ? join_lua_line("pilot_absent", &n) : NULL;
    if (!line) {
        return 1;
    }
    char text[512];
    if (n >= sizeof(text)) {
        return 0;
    }
    memcpy(text, line, n);
    text[n] = 0;
    if (!strcmp(text, "-")) {
        return 1;
    }
    if (!pilot_absent_restore(text)) {
        return 0;
    }
    ++join_pilot_absent_restored;
    return 1;
}
/* The session's missions-per-player table at T (the package's Lua line missions_per_player,
 * players/missions/mission_owners.h), restored natively at the admission for the same reason: by the probe's
 * restore, step T+1's claims are counted and make it refuse. The probe's restore of the same text then
 * answers 1; a table the admission could not restore is left to it. */
static int join_mpp_admit_on = 1; /* gate.join_mpp_admit(0): left to the probe's restore, an A/B switch */
static void join_admit_mpp(void) {
    if (!join_mpp_admit_on) {
        return;
    }
    size_t n = 0;
    const char *line = mpp_armed ? join_lua_line("missions_per_player", &n) : NULL;
    if (!line) {
        return;
    }
    if (mpp_restore_table(line, n)) {
        mpp_admitted_hash = mpp_text_hash(line, n);
        ++join_mpp_restored;
    } else {
        ++join_mpp_refused;
    }
}

/* Where player 1 walks at T (the package's Lua line pilot_state, its entry b1), for the same reason. */
static void join_admit_walker(void) {
    size_t n = 0;
    const char *line = join_lua_line("pilot_state", &n);
    pjoin_walk_early(join_rx.t.gate.tick, line, n);
}

/* ---- The admission ---- */

/* At the admission (boot phase 3, main thread): clocks, AI, MD, allocator, tick base. 0 stops (strict). */
/* Set by a layer that rebuilds objects the join save holds in another form (the pilot layer's loaded
 * PlayerController): called right before the runtime ID skip, while the joiner's load list still takes every
 * shared allocation (session/join/join_ids.h). 0 stops the join (before_skip). */
static int (*join_admit_before_skip)(void);
/* Set by the pass layer (region camera, mass traffic, travel snapshot): a joiner's synced pass of T, run once
 * the tick base is T, so that T+1 starts from the passes of T as the session's does. 0 stops the join
 * (passes). */
static int (*join_admit_passes)(uint64_t tick);
static int join_admit(void) {
    join_crowd_restore(); /* a hold of the round before */
    if (!join_rx.loaded || join_rx.admitted) {
        return 1;
    }
    InterlockedExchange(&script_rng_mute_keyword,
                        0); /* native_gate_join_mute_load_npcs: MD hears NPC events again */
    script_rng_load.deaf = NULL; /* native_gate_join_mute_mod_load: the next load is everybody's */
    InterlockedExchange(&wfire_hold,
                        0); /* native_gate_join_hold_fire: the weapons shoot again, from T+1 on */
    InterlockedExchange(&bullet_hold,
                        0); /* native_gate_join_hold_bullets: the bullets fly again, from T+1 on */
    join_rx.admitted = 1;
    noct_join_replay_until = UINT64_MAX;
    join_jobinit_restore();
    join_bootev_restore(); /* Init and the boot event passes ran in the load (version 13) */
    InterlockedExchange(&world_record_full_next,
                        1); /* its first census (T+1) whole, as the saver's (world_record_write) */
    InterlockedExchange(&join_parse_on, 0);
    join_parse_restore(); /* the load is over: the parser native again */
    x4sown_filed_end();   /* and new numbers of orders and trades are X4's again */
    join_sref_load_end();
    if (join_rx.created_failures ||
        InterlockedCompareExchange64(&join_rx.mapped_saved, 0, 0) +
                        InterlockedCompareExchange64(&join_rx.mapped_created, 0, 0) <
                InterlockedCompareExchange64(&join_rx.imported, 0, 0) / 2) {
        if (join_rx.mode == JOIN_STRICT) {
            return join_fail_rx(JOIN_WHY_MISMATCH,
                                join_rx.created_failures ? "created_entries" : "ids_foreign");
        }
    }
    double game = *(double *)(X4P(GAME_RVA)), real = *(double *)(X4P(REAL_RVA)),
           want = join_double(join_rx.t.gate.game), want_real = join_double(join_rx.t.gate.real);
    join_rx.clock_delta = game - want;
    if (game != want || real != want_real) {
        if (fabs(game - want) > 1e-3 || !isfinite(real)) {
            return join_fail_rx(JOIN_WHY_MISMATCH, "clock");
        }
        *(double *)(X4P(GAME_RVA)) = want;
        *(double *)(X4P(REAL_RVA)) = want_real;
        join_rx.clock_fixed = 1;
        tow_tick(); /* noted before the correction: solver_init/tow_state.h */
    }
    /* The joiner has no SAVE_AT: its baseline is now, every patch being this boot's own modules', and the
     * file pins check the build. A failed baseline refuses. */
    if (!join_pins_pristine() || !join_pins_baseline()) {
        return join_fail_rx(JOIN_WHY_CAPTURE, "pins:baseline");
    }
    {
        char why[48];
        if (!join_pins_check(why, sizeof(why))) {
            return join_fail_rx(JOIN_WHY_CAPTURE, why);
        }
    }
    join_engine e = join_engine_get();
    if (!e.director || !e.scheduler) {
        return join_fail_rx(JOIN_WHY_CAPTURE, "engine");
    }
    if (!join_admit_ai(&e) || !join_admit_md(&e)) {
        return 0;
    }
    if (join_admit_before_skip && !join_admit_before_skip()) {
        return join_fail_rx(JOIN_WHY_CAPTURE, "before_skip");
    }
    join_admit_hwcf(&join_rx.t); /* the session's highway access points, before the ID skip */
    if (!join_admit_rid() || !join_admit_world()) {
        return 0;
    }
    join_load_admit(join_rx.t.gate.tick);      /* every level is the session's: signs, regions */
    join_contacts_forget(join_rx.t.gate.tick); /* the touching bodies, as the session after T */
    join_crowd_out(join_rx.t.gate.tick);       /* the rooms' crowds, as the session after T */
    join_admit_cid();
    join_admit_unpaused();
    join_admit_spoken(&join_rx.t); /* the lines that are spoken, by the session's clock */
    join_admit_nmesh();
    join_admit_flight_generations();
    join_bootev_repost(); /* the events of T the boot passes kept (native_gate_join_hold_boot_events) */
    join_sensors_forget(join_rx.t.gate.tick); /* after them: an area's hits, as the session after T */
    if (!join_admit_pilot_absent()) {
        return join_fail_rx(JOIN_WHY_CAPTURE, "pilot_absent");
    }
    join_admit_mpp(); /* the missions-per-player table, before step T+1's claims */
    join_admit_walker(); /* player 1 on foot, before step T+1's scripts */
#ifdef LOCKSTEP_ADAPTIVE
    if (wire_adaptive) {
        if (join_rx.t.nadapt != 1 ||
            !adapt_join_adopt(join_rx.t.gate.tick, join_rx.t.adapt[0].entry_start, join_rx.t.adapt[0].cursor,
                              join_rx.t.adapt[0].epoch, join_rx.t.adapt[0].lag,
                              join_rx.t.adapt[0].pilot_delay, join_rx.t.adapt[0].dropped_mask,
                              join_rx.t.adapt[0].follows)) {
            return join_fail_rx(JOIN_WHY_MISMATCH, "adaptive");
        }
    }
#endif
    seta_book = join_rx.t.flags >> JOIN_FLAG_SETA_SHIFT;
    stats.issued = stats.completed = stats.report_tick = join_rx.t.gate.tick;
    stats.game = want;
    stats.real = want_real;
    previous_game = want;
    if (join_admit_passes && !join_admit_passes(join_rx.t.gate.tick)) {
        return join_fail_rx(JOIN_WHY_CAPTURE, "passes");
    }
    join_scenes_clocks(&join_rx.t);          /* the other sectors' physics take step T+1 too */
    join_cells_ran(&join_rx.t);              /* the rocks around the players, read only */
    join_pilots_rows(join_rx.t.gate.tick); /* read only, for the log */
    join_avoidance_forget(join_rx.t.gate.tick); /* the players' ships, as the session after T */
    join_effects_forget(join_rx.t.gate.tick);   /* the effects that may come, as the session after T */
    join_money_forget(join_rx.t.gate.tick);     /* what the needs cost, as the session after T */
    join_parts_order(join_rx.t.gate.tick);      /* the parts of every shape, as the session after T */
    join_steer_in_rows(join_rx.t.gate.tick);    /* read only, for the log */
    {
        int64_t c = join_pord_walk(join_pord_on, join_pord_vt, join_pord_vtn);
        join_pord_count = c < 0 ? (uint64_t)-1 : (uint64_t)c;
    } /* PORD */
    /* The join's quiet traffic (determinism/physics/mass_traffic.h): the joiner's first frames T+1, T+2 as
     * the session's; its first frame's traffic kick is held here. */
    (void)mnode_hold(join_rx.t.gate.tick); /* and its asteroids', x4/physics/mining_nodes.h */
    if (mt_quiet_at(join_rx.t.gate.tick, join_rx.t.gate.tick) && mt_quiet(join_rx.t.gate.tick + 1) &&
        !mt_traffic.held) {
        mt_hold(&mt_traffic);
        ++mt_quiet_holds;
    }
    x4v3r_joined(join_rx.t.gate.tick); /* as the session after T */
    x4vis_join_even(join_rx.t.gate.tick);
    x4sown_join_admitted(join_rx.t.gate.flags); /* sectors have owners */
    x4own_join_end(join_rx.t.gate.tick);        /* they have none (own_numbers/evened.rs) */
    join_even_rows(join_rx.t.gate.tick, 1);
    join_rx.based = 1;
    join_rx.skip_dt = 1;
    join_t1_arm(join_rx.t.gate.tick);
    join_watch_arm(join_rx.t.gate.tick);
    return 1; /* FLIGHT listed what it wrote */
}

/* ---- After the admission ---- */

/* The first report after the admission is the loaded world at T: no dt to check against. */
static int join_skip_dt_once(void) {
    int skip = join_rx.skip_dt;
    join_rx.skip_dt = 0;
    return skip;
}
static uint64_t join_tick_base(void) {
    return join_rx.based ? join_rx.t.gate.tick : 0;
}
static unsigned snapshot_join_view(unsigned index) {
    return join_rx.loaded && index < 12 ? join_rx.t.gate.fixture[index] : 0;
}

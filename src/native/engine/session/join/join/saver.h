/* Join part: arm, the capture of every table, the busy test for Path orders, the boundary.
 * Included by session/join/join.h only. */

/* ---- Arming the saver ---- */

/* gate.join_arm(T, k, mask, save folder): on the UI thread (the MoveWorker), at least two ticks ahead. */
static int join_arm(uint64_t tick, unsigned slot_k, unsigned mask, const char *folder, int mode) {
    if (!stats.active || !accept_ui() || join_cap.state == JOIN_ARMED || join_cap.state == JOIN_WRITING ||
        (boot_mode && boot_phase < 3) || tick <= stats.issued + 1 || tick > 0xffffffffu || !slot_k ||
        slot_k > wire_clients || slot_k == stats.slot || !(mask >> (stats.slot - 1) & 1u) ||
        wire_version != 3 || peer_on() || wcg.armed) {
        return 0;
    }
#ifdef LOCKSTEP_ADAPTIVE
    if (wire_adaptive && !adapt_epoch) {
        return 0;
    }
#endif
    WCHAR wide[MAX_PATH];
    if (!folder || !join_wide(folder, wide, MAX_PATH - 32)) {
        return 0;
    }
    free(join_cap.lua);
    memset(&join_cap, 0, sizeof(join_cap));
    join_cap.tick = tick;
    join_cap.slot_k = slot_k;
    join_cap.mask = mask;
    join_cap.mode = mode;
    snprintf(join_cap.name, sizeof(join_cap.name), "j%llu", (unsigned long long)tick);
    wcscpy(join_cap.folder, wide);
    size_t n = wcslen(join_cap.folder);
    if (n && join_cap.folder[n - 1] != L'\\' && join_cap.folder[n - 1] != L'/') {
        wcscat(join_cap.folder, L"\\");
    }
    join_cap.mw_tls = (uintptr_t)join_tls_block();
    join_cap.state = JOIN_ARMED;
    (void)join_pins_pristine(); /* the file is read here, on the UI thread; the boundary answers from it */
    if (!join_pins_baseline()) {
        join_fail_cap(JOIN_WHY_CAPTURE, "memory");
        return 1;
    } /* refused at once, loudly (JOIN_RESULT) */
    return 1;
}

/* ---- The capture of every table at T ---- */

/* Which part of the table capture refused and how far it got, then the failing record (join_fault):
 * 'tables:<part>:<site>:<ctx>/<wake>/<vec>/<md>,<record and check>'. */
static char join_tables_why[320] = "tables";

/* The AI contexts, timed wakes, wake vectors and MD heap of the director and the scheduler; 0 with
 * join_tables_why set. */

static int join_capture_tables(const join_engine *e, join_tables *t) {
    join_keys_reset();
    join_cap_site = 0;
    snprintf(join_fault, sizeof(join_fault), "-");
    const char *part = !e->director               ? "director"
                       : !e->scheduler            ? "scheduler"
                       : !join_capture_ctx(e, t)  ? "ctx"
                       : !join_capture_wake(e, t) ? "wake"
                       : !join_capture_vec(e, t)  ? "vec"
                       : !join_capture_md(e, t)   ? "md"
                                                  : NULL;
    if (part) {
        snprintf(join_tables_why, sizeof(join_tables_why), "tables:%s:%u:%u/%u/%u/%u,%s", part, join_cap_site,
                 t->nctx, t->nwake, t->nvec, t->nmd, join_fault);
    }
    join_keys_reset();
    return !part;
}
/* The session's view of each snapshot fixture actor at T (session/snapshot_fixture.h), so that a joiner binds
 * what the session's gate bound. All 0 without a bound fixture. */
static void join_capture_fixture(join_tables *t, snapshot_find_fn find, void *map) {
    snapshot_session_views(t->gate.fixture, find, map);
    memcpy(join_cap.fixture, t->gate.fixture, 12);
    /* The gate's flight sample generations: the joiner registers the loaded model already seeded. A later
     * re-seed draws from actor_seed(.., generation + 1). */
    for (unsigned i = 0; i < 12; i++) {
        const uint64_t g = flight_samples[i].init_generation;
        t->gate.flight[i] = (unsigned char)(g > 255u ? 255u : g);
    }
}
/* The admission: the session's flight sample generations (the joiner's registration at T + 1 keeps them). */
static void join_admit_flight_generations(void) {
    if (join_rx.t.version < 13) {
        return;
    }
    for (unsigned i = 0; i < 12; i++) {
        flight_samples[i].init_generation = join_rx.t.gate.flight[i];
    }
}
static uint64_t join_cid_get(void); /* X4's construction ID counter, in admit.h */
static uint64_t join_unpaused_get(void); /* the unpaused clock, in admit.h */

/* The GATE record's fields at T: tick, clocks, wire, slot, the next runtime ID, the digest, the counters. */

static void join_gate_fields(join_tables *t, uint64_t tick) {
    t->gate.tick = tick;
    t->gate.game = join_bits(stats.game);
    t->gate.real = join_bits(stats.real);
    t->gate.wire_version = wire_version;
    t->gate.clients = wire_clients;
    t->gate.lookahead = wire_lookahead;
    t->gate.tick_hz = gate_tick_hz;
    t->gate.slot = stats.slot;
    t->gate.rid_next = rid_mode ? rid_next_id : 0;
    memcpy(t->gate.digest, digest, 64);
    t->gate.cid = join_cid_get();
    t->gate.unpaused = join_unpaused_get();
    t->gate.flags = x4sown_join_word(tick); /* 0 where no sector has an owner: */
    if (!t->gate.flags) {
        t->gate.flags = x4own_join_word(tick);
    }
}
/* The boundaries after T+1 .. T+10 that restore GRAVP: mended at T+1 and T+2, counted after. */
#define JOIN_GRAVP_RESTORE_TICKS 10u

/* ---- The step boundary ---- */

/* The busy test: Path orders that step T queued after the frame's dispatch run at T+1 and are in no save, so
 * a joiner would never run them. 1 when the list holds orders (why "path_orders:N"): the save is declined as
 * busy and the relay asks again a few ticks later. An unreadable list does not hold the save. */
static int join_orders_pending(char *why, size_t cap) {
    const int64_t pending = join_pord_walk(0, join_pord_svt, join_pord_svtn);
    if (pending <= 0) {
        return 0;
    }
    join_pord_saver = pending;
    snprintf(why, cap, "path_orders:%lld", (long long)pending);
    return 1;
}

/* The first player (1..) whose missile launchers shoot after this step, 0 none. */
static unsigned join_launchers_shooting(void) {
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        if (pfire_missiles[i].shooting) {
            return i + 1;
        }
    }
    return 0;
}

/* The first player (1..) of `who` (bit k-1) who is dead, without a ship or on the way into a suit after this
 * step, 0 none: what a joiner refuses (players/slots/pilot_join_modules.h, death_at_T). */
static unsigned join_player_dead(unsigned who) {
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        const pdeath_slot *d = &pdeath_slots[i];
        if (!(who >> i & 1u)) {
            continue;
        }
        if ((pdeath_dead >> i & 1u) || d->state != PDEATH_ALIVE || d->lost || d->in_suit || d->suit_tick) {
            return i + 1;
        }
    }
    return 0;
}

/* The first player of `who` whose legs no package carries after this step, 0 none: players 2..8 on foot or at
 * a post of another ship, player 1 between the seat and the floor. What a joiner refuses (foot_at_T). */
static unsigned join_player_on_foot(unsigned who) {
    if ((who & 1u) && pfoot_armed && pfoot_state == PFOOT_LEAVING) {
        return 1;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if ((who >> (k - 1) & 1u) && ((pfslot_armed && pfslots[k].walking) || pslots[k].aboard)) {
            return k;
        }
    }
    return 0;
}
/* Somebody a joiner would refuse: 1, and `why`. *gone: nobody plays them any more, so they stay as they are
 * and waiting is no use. */
static int join_player_away(uint64_t t, char *why, size_t cap, int *gone) {
    const unsigned played = pilot_slots_played(t);
    for (int left = 1; left >= 0; left--) {
        const unsigned who = left ? ~played : played, dead = join_player_dead(who);
        const unsigned foot = dead ? 0 : join_player_on_foot(who);
        if (dead || foot) {
            *gone = left;
            snprintf(why, cap, "%s%s:%u", left ? "gone_" : "", dead ? "player_dead" : "on_foot",
                     dead ? dead : foot);
            return 1;
        }
    }
    return 0;
}

/* After step T (main thread, the MoveWorker joined): save, capture, start the package's writer; later
 * boundaries take the writer's result, hold the shapes and restore what the load publishes late. Never stops
 * the session. */

static void join_pord_drain(uint64_t completed); /* PORD drain: session/join/join/path_orders.h */
static int join_collide_pending(uint64_t completed, char *why, size_t cap); /* CBUSY: path_orders.h */
/* A player joined after step `step`: on every PC that plays and on the joiner (admit.h) the far ships are all visited
 * from here to the round's end. */
#ifdef X4_RUST_BRIDGE
extern void x4v3r_joined(uint64_t step); /* perf/v3_register */
#else /* a C build has no register */
static void x4v3r_joined(uint64_t step) {
    (void)step;
}
#endif
/* Behind the first common step of a join, on every PC: all small traffic is made of the same groups. */
#ifdef X4_RUST_BRIDGE
extern void x4netg_begin(uint64_t completed, double now); /* determinism/attention/network_groups */
#else /* a C build leaves them as they are */
static void x4netg_begin(uint64_t completed, double now) {
    (void)completed;
    (void)now;
}
#endif
/* A session client after T: the models' octrees the joiner can not make alike are taken out on every PC
 * (determinism/navigation/nav_octree.h noct_join_models). */
static void join_models_row(uint64_t completed, unsigned joiner, int done, const uint64_t c[NOCT_LEAVE_COUNTS]) {
    char row[280];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_MODELS tick=%llu joiner=%u done=%d octrees=%llu lost=%llu "
                           "others=%llu forgotten=%llu records=%llu no_octree=%llu open=%llu\r\n",
                           (unsigned long long)completed, joiner, done, (unsigned long long)c[0],
                           (unsigned long long)c[1], (unsigned long long)c[2], (unsigned long long)c[3],
                           (unsigned long long)c[4], (unsigned long long)c[5], (unsigned long long)c[6]);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
/* What every PC makes the same behind a join's step, one row each: the list of orders' and trades' numbers
 * (x4/id_maps/load.h), who sees what (players/factions/faction_present.h). */
static void join_even_row(const char *name, int32_t (*text)(char *, uint32_t), uint64_t completed,
                          int joiner) {
    char row[640];
    int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE %s tick=%llu joiner=%d", name,
                     (unsigned long long)completed, joiner);
    const int32_t more = text(row + n, (uint32_t)(sizeof(row) - (size_t)n - 3u));
    if (more > 0) {
        n += more;
        memcpy(row + n, "\r\n", 3);
        crash_note_write(row, n + 2);
    }
}
static void join_even_rows(uint64_t completed, int joiner) {
    join_even_row("JOIN_NUMBERS", x4own_join_text, completed, joiner);
    join_even_row("JOIN_VISION", x4vis_join_text, completed, joiner);
}
/* Behind the first step after the save's, on every PC: who sees what once more (vision_even.rs); whether X4
 * made player 1's walking body in it (players/slots/pilot_join_modules/walk.h). */
static void join_vision_again(uint64_t completed, int joiner) {
    pjoin_walk_again(completed);
    x4vis_join_even(completed);
    join_even_row("JOIN_VISION", x4vis_join_text, completed, joiner);
}
static void join_models_forget(uint64_t completed) {
    uint64_t c[NOCT_LEAVE_COUNTS];
    const int done = noct_join_models(c);
    join_models_row(completed, 0, done, c);
}
static void join_boundary(uint64_t completed) {
    join_writer_poll();
    join_spare_run(completed); /* the steps before T: spare_ships.h */
    /* PORD drain: every session client applies the queued Path orders at the boundary after T, before the
     * save (below). */
    if (join_avdc_at && completed == join_avdc_at) {
        join_cues_run(completed); /* first: a cue may queue an order */
        pjoin_walk_over_at(completed); /* player 1 on foot (players/slots/pilot_join_modules/walk.h) */
        join_pord_drain(completed);
        /* X4MP_V3_REGISTER: every ship visited after T, as on the joiner. T from SAVE_AT, under no switch. */
        x4v3r_joined(completed);
        x4vis_join_even(completed);
        x4sown_join_even(completed); /* last, one of the two: what is above may still end an order */
        x4own_join_even(completed);
        join_even_rows(completed, 0);
    }
    if (join_rx.based && completed == join_rx.t.gate.tick) { /* the joiner's own first join has just been */
        join_models_row(completed, 2, 1, noct_join_swept);
    }
    /* Every client of a later SAVE_AT participates, including an earlier joiner now playing. */
    join_avdc_boundary(completed);
    join_avdc_t2_rows(completed);
    join_dq_step(completed); /* native_gate_join_dock_queues (join_world/dock_trace.h) */
    if (join_rx.based && join_rx.admitted &&
        (completed == join_rx.t.gate.tick + 1u || completed == join_rx.t.gate.tick + 2u)) {
        join_avdc_joiner_t1(completed, completed == join_rx.t.gate.tick + 1u ? "t1" : "t2");
    }
    join_crowd_back(completed, stats.game); /* crowd_hold.h: before a later join takes them out again */
    /* A session client: step T refreshes all shapes, step T+1 none. A joiner that plays is one too, for a
     * later join's T. */
    const int shape_session =
            !join_shape_joiner || (join_rx.based && join_shape_at > join_rx.t.gate.tick + 1u);
    if (join_shape_hold_on && shape_session && join_shape_at) {
        if (completed + 1u == join_shape_at) {
            const unsigned held = join_shape_forget();
            char row[160];
            const int n = snprintf(
                    row, sizeof(row),
                    "[X4LAN] NATIVE_GATE JOIN_SHAPE_RESET tick=%llu forgotten=%u resets=%u joiner=0 early=1\r\n",
                    (unsigned long long)completed, held, join_shape_resets);
            if (n > 0) {
                crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
            }
        } else if (completed == join_shape_at) {
            LARGE_INTEGER from, shapes, to, rate;
            char row[160];
            QueryPerformanceFrequency(&rate);
            QueryPerformanceCounter(&from);
            join_shape_hold(completed, stats.game, 1); /* every part, as the joiner's: shape_hold.h */
            QueryPerformanceCounter(&shapes);
            join_contacts_forget(completed);
            join_sensors_forget(completed);
            join_hits_forget(completed);
            join_crowd_out(completed);
            join_pilots_rows(completed);
            join_avoidance_forget(completed);
            join_models_forget(completed); /* before the package names the octrees */
            join_effects_forget(completed);
            join_money_forget(completed);
            join_parts_order(completed);
            join_steer_in_rows(completed);
            QueryPerformanceCounter(&to);
            /* how long this client stood still for it, of that the shapes: in microseconds */
            const int n = snprintf(row, sizeof(row),
                                   "[X4LAN] NATIVE_GATE JOIN_AT_T tick=%llu us=%lld shapes_us=%lld\r\n",
                                   (unsigned long long)completed,
                                   (long long)((to.QuadPart - from.QuadPart) * 1000000 / rate.QuadPart),
                                   (long long)((shapes.QuadPart - from.QuadPart) * 1000000 / rate.QuadPart));
            if (n > 0) {
                crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
            }
        }
    }
    if (join_shape_joiner && join_rx.based && completed == join_rx.t.gate.tick + 1) {
        join_contacts_show(completed);
        join_moved_rows(completed);
        join_pairs_rows(completed);
        join_steer_in_rows(completed);
        join_shape_reset(completed);
        x4netg_begin(completed, stats.game);
        join_vision_again(completed, 1);
        join_look_begin(completed);
        join_trade_begin(completed);
    } else if (join_shape_at && completed == join_shape_at + 1) {
        join_contacts_show(completed);
        join_moved_rows(completed);
        join_pairs_rows(completed);
        join_steer_in_rows(completed);
        join_shape_reset(completed);
        x4netg_begin(completed, stats.game);
        join_vision_again(completed, 0);
        join_look_begin(completed);
        join_trade_begin(completed);
        join_shape_at = 0;
    }
    join_look_rows(completed); /* X4MP_JOIN_LOOK: the steps after T+1 as well (look.h) */
    join_trade_rows(completed, stats.game); /* X4MP_JOIN_TRADE: offers and reservations (trade_look.h) */
    join_t1_probe(completed, stats.game); /* both sides: the linear models after step T+1 */
    if (join_rx.based && join_rx.admitted) {
        join_shgr_late(completed); /* the joiner: SHGR's groups made since the admission */
    }
    join_watch_probe(completed); /* both sides: the watched objects after T+1, T+2 (diagnostic) */
    /* Version 13: the low-attention published poses back after the load's publication; some land after
     * T+2. */
    if (join_rx.based && join_rx.t.version >= 13 && completed > join_rx.t.gate.tick &&
        completed <= join_rx.t.gate.tick + JOIN_GRAVP_RESTORE_TICKS) {
        join_gravp_step = (uint32_t)(completed - join_rx.t.gate.tick);
        if (join_gravp_step <= JOIN_GRAVP_LOAD_STEPS) {
            join_gravd_keep_apply(); /* the cached parents first: the poses' restore reads them */
        }
        join_gravp_restore();
        join_motion_back(&join_rx.t, completed, join_gravp_step, stats.game); /* the speeds of those poses */
        join_gravp_step = 0;
    }
    if (join_rx.based && join_rx.t.version >= 13 &&
        (completed == join_rx.t.gate.tick + 1 || completed == join_rx.t.gate.tick + 2)) {
        join_shoot_late_probe(completed == join_rx.t.gate.tick + 1
                                      ? 0u
                                      : 1u); /* version 13: SHOOT's controllers missing at the admission */
    }
    if (join_cap.state != JOIN_ARMED || completed != join_cap.tick) {
        if (join_cap.state == JOIN_ARMED && completed > join_cap.tick) {
            join_fail_cap(JOIN_WHY_NOT_ARMED, "tick_passed");
        }
        return;
    }
    join_questions_ask(completed); /* path_questions.h: before every test below */
    LARGE_INTEGER t0, t1, t2, f;
    QueryPerformanceFrequency(&f);
    QueryPerformanceCounter(&t0);
    join_tables t;
    memset(&t, 0, sizeof(t));
    join_gate_fields(&t, completed);
    unsigned unsupported = join_audit(&t);
    if (unsupported && join_cap.mode == JOIN_STRICT) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_UNSUPPORTED, "strict");
        return;
    }
    if (unsupported) {
        t.flags |= 1u;
    }
    if (join_fence_ticks_on) {
        t.flags |= JOIN_FLAG_FENCE_TICKS; /* native_gate_join_fence_ticks (join_world/admit/anit.h) */
    }
    if (join_storage_ticks_on) {
        t.flags |= JOIN_FLAG_STORAGE_TICKS; /* native_gate_join_storage_ticks (join_world/admit/anit.h) */
    }
    {
        char why[48];
        if (!join_pins_check(why, sizeof(why))) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_CAPTURE, why);
            return;
        }
    }
    if (*(volatile int *)(X4P(JOIN_SAVE_COUNTDOWN))) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_BUSY, "engine_save_pending");
        return;
    }
    /* SETA (session/seta.h) is no part of a package, but for the votes that wait: a joiner starts at rest, so the
     * session must be at rest too. */
    if (seta_armed && !seta_at_rest()) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_BUSY, "seta");
        return;
    }
    t.flags |= seta_book << JOIN_FLAG_SETA_SHIFT; /* the joiner cannot read them off its world */
    {
        char why[48];
        if (join_orders_pending(why, sizeof(why)) && join_busy_alike(completed, why)) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* A joiner would miss the first parts of a station plan still arriving at the save boundary. */
    {
        unsigned slot = uibuild_in_flight();
        if (slot) {
            char why[48];
            snprintf(why, sizeof(why), "build_parts:%u", slot);
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* A selection's order batch (presentation/ui/menus/ui_bulk.h) still arriving in parts: the same rule. */
    {
        unsigned slot = uibulk_in_flight();
        if (slot) {
            char why[48];
            snprintf(why, sizeof(why), "bulk_parts:%u", slot);
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* A player's missile launcher shoots (players/slots/pilot_fire/missiles.h): its controller is in no package and a
     * joiner refuses it (missiles_at_T), so the save waits for the trigger. */
    {
        unsigned slot = join_launchers_shooting();
        if (slot) {
            char why[48];
            snprintf(why, sizeof(why), "launchers:%u", slot);
            join_question_asks = 0; /* the reasons below keep all their asks */
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* Somebody is dead or on foot, which no package carries: the save waits for the new ship or the seat
     * instead of a joiner that loads it all and refuses. One who left like that never sits again. */
    {
        char why[48];
        int gone = 0;
        if (join_player_away(completed, why, sizeof(why), &gone)) {
            join_question_asks = 0; /* the reasons below keep all their asks */
            join_tables_free(&t);
            join_fail_cap(gone ? JOIN_WHY_UNSUPPORTED : JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* Player 1 on foot stands on a floor still, which the package can not say (pilot_join_modules/walk.h). */
    if (pjoin_walk_stands()) {
        join_question_asks = 0; /* the reasons below keep all their asks */
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_BUSY, "walker_floor");
        return;
    }
    /* CBUSY (native_gate_join_collide_busy, path_orders.h): a collision at T, asked again later */
    {
        char why[48];
        if (join_collide_pending(completed, why, sizeof(why)) && join_busy_alike(completed, why)) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* SJOB busy (session/join/join_world/avoidance.h): a steering path job pending at T would be consumed by
     * the session's step T+1 and by no joiner (the package holds none): asked again later. */
    if (join_sjob_on == 1) {
        const unsigned jobs = join_sjob_count();
        if (jobs) {
            char why[48];
            snprintf(why, sizeof(why), "steer_jobs:%u", jobs);
            if (join_busy_alike(completed, why)) {
                ++join_sjob_busy;
                join_tables_free(&t);
                join_fail_cap(JOIN_WHY_BUSY, why);
                return;
            }
        }
    }
    /* an asteroid that X4 put away since step T-1 (pool_hold.h): asked again later */
    {
        char why[48];
        if (join_pool_pending(why, sizeof(why))) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* a nav mesh the session has asked for and not built yet (mesh_requests.h): asked again later */
    {
        char why[48];
        if (join_mesh_pending(why, sizeof(why)) && join_busy_alike(completed, why)) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* another sector's physics cannot be named yet (x4/join/scenes.h): asked again later */
    {
        char why[48];
        if (join_scenes_pending(completed, why, sizeof(why))) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    /* a ship's open route question, or a walker (path_questions.h): asked again later */
    {
        char why[48];
        if (join_questions_pending(why, sizeof(why))) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_BUSY, why);
            return;
        }
    }
    join_cap.possible = join_save_possible();
    if (join_cap.possible != 1) {
        char why[32]; /* X4's own reason as a number, as a saved game's row says it (periodic_save) */
        snprintf(why, sizeof(why), "is_saving_possible_%u", join_cap.possible);
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_NOT_POSSIBLE, why);
        return;
    }
    WCHAR dir[MAX_PATH], path[MAX_PATH];
    if (join_cap.lua && join_cap.lua_len) {
        t.lua = malloc(join_cap.lua_len);
        if (!t.lua) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_CAPTURE, "memory");
            return;
        }
        memcpy(t.lua, join_cap.lua, join_cap.lua_len);
        t.lua_len = join_cap.lua_len;
        t.nlua = join_cap.nlua;
    }
    if (_snwprintf(dir, MAX_PATH, L"%lsmpjoin", join_cap.folder) < 0 ||
        (!CreateDirectoryW(dir, NULL) && GetLastError() != ERROR_ALREADY_EXISTS)) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_PACKAGE_WRITE, "mpjoin_folder");
        return;
    }
    if (*(volatile unsigned char *)(X4P(JOIN_SAVE_MODIFIED))) {
        *(volatile unsigned char *)(X4P(JOIN_SAVE_MODIFIED)) = 0;
        join_cap.modified_cleared = 1;
    }
    char file[48], title[48];
    snprintf(file, sizeof(file), "mpjoin\\%s", join_cap.name);
    snprintf(title, sizeof(title), "MP join %llu", (unsigned long long)completed);
    join_cuei_bp_arm();
    /* Two ways to write the save. 0, the default: X4 writes it raw and the writer thread gzips it
     * (join_save_gzip). native_gate_join_save_level > 0: X4 compresses at that deflate level
     * (join_save_leveled). */
    int saved;
    if (join_save_level > 0) {
        saved = join_save_leveled(file, title);
    } else {
        /* X4 writes the join save raw; the writer thread compresses it. The option byte is X4's again right
         * after the save. */
        volatile unsigned char *compress = (volatile unsigned char *)X4P(JOIN_SAVE_COMPRESS);
        const unsigned char compress_was = *compress;
        if (compress_was == 1) {
            *compress = 0;
        }
        saved = join_save_with_worker_tls(file, title);
        if (compress_was == 1) {
            *compress = 1;
        }
    }
    join_cuei_bp_disarm();
    QueryPerformanceCounter(&t1);
    join_cap.save_us = (uint64_t)((t1.QuadPart - t0.QuadPart) * 1000000 / f.QuadPart);
    memset(join_cap_phase_us, 0, sizeof(join_cap_phase_us));
    join_cap_phase_us[0] = join_cap.save_us;
    LARGE_INTEGER tp = t1;
#define JOIN_CAP_PHASE(i)                                                                        \
    do {                                                                                         \
        LARGE_INTEGER now_;                                                                      \
        QueryPerformanceCounter(&now_);                                                          \
        join_cap_phase_us[i] = (uint64_t)((now_.QuadPart - tp.QuadPart) * 1000000 / f.QuadPart); \
        tp = now_;                                                                               \
    } while (0)
    if (!saved) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_SAVE_FAILED, "engine_save");
        return;
    }
    join_cues_saved(completed);
    /* The plain .xml, the usual case: its SHA-256 is the .xml.gz's, which the writer thread makes. Else X4's
     * .xml.gz. */
    WCHAR raw[MAX_PATH], gz[MAX_PATH];
    int found = 0, has_raw = 0;
    if (_snwprintf(raw, MAX_PATH, L"%ls\\%hs.xml", dir, join_cap.name) < 0 ||
        _snwprintf(gz, MAX_PATH, L"%ls\\%hs.xml.gz", dir, join_cap.name) < 0) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_FILE_MISSING, "save_file");
        return;
    }
    if (GetFileAttributesW(raw) != INVALID_FILE_ATTRIBUTES) {
        found = has_raw = 1;
    } else {
        found = join_file_sha(gz, t.save_sha, &t.save_bytes);
    }
    if (!found) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_FILE_MISSING, "save_file");
        return;
    }
    memcpy(join_cap.save_sha, t.save_sha, 32);
    join_cap.save_bytes = t.save_bytes;
    {
        join_engine e = join_engine_get();
        if (!join_capture_tables(&e, &t)) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_CAPTURE, join_tables_why);
            return;
        }
    }
    JOIN_CAP_PHASE(1);
    if (!join_capture_ids(&t)) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_CAPTURE, "identities");
        return;
    }
    JOIN_CAP_PHASE(2);
    t.cuei = join_cuei_pending;
    t.ncuei = join_cuei_npending;
    join_cuei_pending = NULL;
    join_cuei_npending = 0; /* read inside the save (CUEI) */
    join_cuei_cap = t.ncuei;
    if (!join_capture_gone(&t, (world_hash_find_fn)(X4P(0xced70)), *(void **)(X4P(0x6cf1500)))) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_CAPTURE, "gone");
        return;
    }
    JOIN_CAP_PHASE(3);
    join_capture_fixture(&t, (snapshot_find_fn)(X4P(0xced70)), *(void **)(X4P(0x6cf1500)));
    JOIN_CAP_PHASE(4);
    /* The world side table: what the save rounds or omits (session/join/join_world.h). */
    snprintf(join_fault, sizeof(join_fault), "-");
    t.version = JOIN_PACKAGE_VERSION;
    if (!join_capture_world(&t, stats.game)) {
        char why[320];
        snprintf(why, sizeof(why), "world:%s", join_fault);
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_CAPTURE, why);
        return;
    }
    join_capture_spoken(&t);
    join_capture_speakers(&t);
    join_pickups_saved(&t);
    join_turns_saved(&t);
    join_fuses_saved(&t, stats.game);
    join_clips_saved(&t);
    join_rows_note("JOIN_ROWS_SAVED", 0);
    join_cells_saved(&t);
    if (!join_scenes_saved(&t)) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_CAPTURE, "scenes_anchor");
        return;
    }
    join_dq_start(completed, &t);
    /* Recycling (lockstep_runtime_ids.h rrc_*): the shared list, this client's pending pool and the
     * round at T, for the joiner. */
    if (rrc->on) {
        unsigned char *map = rid_map();
        rrc_buf state = {0};
        int packed = 0;
        if (map) {
            CRITICAL_SECTION *lock = rid_map_lock(map);
            EnterCriticalSection(lock);
            const int exported = rrc_join_export(rrc, map, &state);
            LeaveCriticalSection(lock);
            packed = exported && join_rrcs_pack(&t, state.b, state.n);
            free(state.b);
        }
        if (!packed) {
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_CAPTURE, "rrcs");
            return;
        }
    }
    /* Protocol-5 adaptive window + dynamic tick-rate snapshot at save tick T (JOIN_SEC_ADAPT). */
    {
        uint64_t a_start = 0, a_cursor = 0, tr_epoch = 0, tr_start = 0;
        unsigned a_kmax = 0, a_epoch = 0, a_lag = 0, a_pilot = 0, a_mask = 0, a_follows = 0, a_fwd = 0,
                 tr_hz = gate_tick_hz;
        int tr_armed = 0, tr_pending = 0;
        int has_adapt = 0;
#ifdef LOCKSTEP_ADAPTIVE
        has_adapt = adapt_join_snapshot(&a_start, &a_cursor, &a_kmax, &a_epoch, &a_lag, &a_pilot, &a_mask,
                                        &a_follows, &a_fwd);
#endif
        trate_join_snapshot(&tr_epoch, &tr_start, &tr_hz, &tr_armed, &tr_pending);
        if (has_adapt || tr_armed) {
            join_adapt_rec *ar = calloc(1, sizeof(*ar));
            if (!ar) {
                join_tables_free(&t);
                join_fail_cap(JOIN_WHY_CAPTURE, "adapt");
                return;
            }
            ar->entry_start = a_start;
            ar->cursor = a_cursor;
            ar->tick_rate_epoch = tr_epoch;
            ar->tick_rate_start = tr_start;
            ar->protocol_version = has_adapt ? 5u : 4u;
            ar->kmax = has_adapt ? a_kmax : wire_lookahead;
            ar->epoch = a_epoch;
            ar->k = has_adapt ? (a_lag - 1u) : wire_lookahead;
            ar->lag = has_adapt ? a_lag : (wire_lookahead + 1u);
            ar->pilot_delay = a_pilot;
            ar->dropped_mask = a_mask;
            ar->follows = a_follows;
            ar->tick_hz = tr_hz;
            ar->flags = (has_adapt ? JOIN_ADAPT_FLAG_ADAPTIVE : 0u) |
                        (tr_armed ? JOIN_ADAPT_FLAG_TRATE_ARMED : 0u) |
                        (tr_pending ? JOIN_ADAPT_FLAG_TRATE_PENDING : 0u) |
                        (a_fwd ? JOIN_ADAPT_FLAG_FORWARD : 0u);
            t.adapt = ar;
            t.nadapt = 1;
        }
    }
    join_cap.health = t.nhealth;
    join_cap.pose = t.npose;
    join_cap.shield = t.nshield;
    join_cap.nav = t.nnav;
    join_cap.attn = t.nattn;
    join_cap.keys = t.nkeys;
    join_cap.path = t.npath;
    join_cap.region = t.nregion;
    join_cap.flight = t.nflight;
    join_cap.spline = t.nspline;
    join_cap.agent = t.nagent;
    join_cap.route = t.nroute;
    join_cap.param = t.nparam;
    join_cap.dock = t.ndock;
    join_cap.steer = t.nsteer;
    join_cap.steerpt = t.nsteerpt;
    join_cap.solver = t.nsolver;
    join_cap.bullet = t.nbullet;
    join_cap.grav = t.ngrav;
    join_cap.gravc = t.ngravc;
    join_cap.gravs = t.ngravs;
    join_cap.splm = t.nsplm;
    join_cap.splme = t.nsplme;
    join_cap.splmseg = t.nsplmseg;
    join_cap.gravn = t.ngravn;
    join_cap.gravp = t.ngravp;
    join_cap.gravq = t.ngravq;
    join_cap.jobe = t.njobe;
    join_cap.evqt = t.nevqt;
    join_cap.gravd = t.ngravd;
    join_cap.viewk = t.nviewk;
    join_cap.viewkc = t.nviewkc;
    join_cap.viewf = t.nviewf;
    join_cap.viewp = t.nviewp;
    join_cap.shoot = t.nshoot;
    join_cap.attk = t.nattk;
    join_cap.livef = t.nlivef;
    join_cap.spec = t.nspec;
    join_cap.navc = t.nnavc;
    join_cap.jobs = t.njobs;
    join_cap.gone = t.ngone;
    join_cap.body = t.nbody;
    join_cap.bupd = t.nbupd;
    join_cap.ldc = t.nldc;
    join_cap.navt = t.nnavt;
    join_cap.nmesh = t.nnmesh;
    join_cap.noct = t.nnoct;
    join_cap.agtt = t.nagtt;
    join_cap.agcb = t.nagcb;
    join_cap.pbnk = t.npbnk;
    join_cap.pend = t.npend;
    join_cap.gravb = t.ngravb;
    join_cap.viewl = t.nviewl;
    join_cap.ikv = t.nikv;
    join_cap.rcnt = t.nrcnt;
    join_cap.ecos = t.necos;
    join_cap.shpw = t.nshpw;
    join_cap.trdn = t.ntrdn;
    join_cap.npca = t.nnpca;
    join_cap.jobg = t.njobg;
    join_cap.code = t.ncode;
    join_cap.engr = t.nengr;
    join_cap.shgr = t.nshgr;
    join_cap.bnds = t.nbnds;
    join_cap.omgs = t.nomgs;
    join_cap.resv = t.nresv;
    join_cap.pcsv = t.npcsv;
    join_cap.conn = t.nconn;
    join_cap.warp = t.nwarp;
    join_cap.ares = t.nares;
    join_cap.lstn = t.nlstn;
    join_cap.undk = t.nundk;
    join_cap.srcs = t.nsrcs;
    join_cap.fobj = t.nfobj;
    join_cap.anis = t.nanis;
    join_cap.anil = t.nanil;
    join_cap.zref = t.nzref;
    join_cap.sref = t.nsref;
    join_cap.pmod = t.npmod;
    join_cap.need = t.nneed;
    join_cap.acct = t.nacct;
    join_cap.kids = t.nkids;
    join_cap.door = t.ndoor;
    join_cap.dron = t.ndron;
    join_cap.refp = t.nrefp;
    join_cap.spwn = t.nspwn;
    join_cap.dkey = t.ndkey;
    join_cap.defr = t.ndefr;
    join_cap.bclk = t.nbclk;
    join_cap.hwcf = t.nhwcf;
    join_cap.turt = t.nturt;
    join_cap.smov = t.nsmov;
    join_cap.bayf = t.nbayf;
    join_plans_saved(&t);
    JOIN_CAP_PHASE(5);
    QueryPerformanceCounter(&t2);
    t.gate.save_us = join_cap.save_us;
    t.gate.capture_us = (uint64_t)((t2.QuadPart - t1.QuadPart) * 1000000 / f.QuadPart);
    /* The portable key of the SAVED record is the worker's: join_package_build computes it from the
     * tables. */
    if (t.version != JOIN_PACKAGE_VERSION) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_PACKAGE_WRITE, "build");
        return;
    }
    if (_snwprintf(path, MAX_PATH, L"%ls\\%hs.x4join", dir, join_cap.name) < 0) {
        join_tables_free(&t);
        join_fail_cap(JOIN_WHY_PACKAGE_WRITE, "write");
        return;
    }
    join_cap.capture_us = t.gate.capture_us;
    InterlockedExchange(&world_record_full_next,
                        1); /* the T+1 census whole (world_record_write), as the joiner's first */
    if (join_writer_start(path, &t, has_raw ? raw : NULL, gz)) {
        join_cap.state = JOIN_WRITING; /* the SAVED record follows once the files are complete */
    } else {
        if (has_raw) {
            if (!join_save_gzip(raw, gz, t.save_sha, &t.save_bytes)) {
                join_tables_free(&t);
                join_fail_cap(JOIN_WHY_PACKAGE_WRITE, "gzip");
                return;
            }
            memcpy(join_cap.save_sha, t.save_sha, 32);
            join_cap.save_bytes = t.save_bytes;
        }
        join_buf b = {0};
        if (!join_package_build(&t, &b)) {
            free(b.data);
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_PACKAGE_WRITE, "build");
            return;
        }
        if (!join_file_write(path, b.data, b.size)) {
            free(b.data);
            join_tables_free(&t);
            join_fail_cap(JOIN_WHY_PACKAGE_WRITE, "write");
            return;
        }
        lockstep_sha256(b.data, b.size, join_cap.package_sha);
        join_cap.package_bytes = b.size;
        memcpy(join_cap.portable, t.gate.portable, 16);
        join_cap.state = JOIN_DONE;
        free(b.data);
    }
    JOIN_CAP_PHASE(6);
#undef JOIN_CAP_PHASE
    join_tables_free(&t);
    join_t1_arm(completed);
    join_watch_arm(completed);
}

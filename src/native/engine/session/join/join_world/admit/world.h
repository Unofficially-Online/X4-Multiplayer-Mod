#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: join_admit_world: every section in a fixed order and the strict refusals. Included by
 * session/join/join_world.h only. */

/* ---- The admission of every section ---- */
#endif

/* The shared Rust imports also compile when this section is selected in C. */
#ifdef JOIN_OWN_PLATFORM
#define JOIN_WORLD_HAS_ANIT 0
#else
#define JOIN_WORLD_HAS_ANIT 1
#endif

#ifndef X4MP_RUST_JOIN_WORLD
/* 1 while own snap's narrow admission runs (session/own_snap/own_snap.h): the per-object sections only. Every other
 * step stays off: its section is empty in a narrow package, and a step such as EVQT treats an empty section as the
 * session's word (it removes all the joiner's events of the rebuilt classes and posts none). */
static int join_world_narrow;

/* Every world record into the joiner's objects, in a fixed order: boot phase 3, main thread, the MoveWorker
 * and the pathing thread idle. HEALTH, POSE, GRAVD, VIEWF, JOBE and BUPD are written here; every other
 * section by its own join_admit_<x>. 0: a strict refusal. */
static int join_admit_world(void) {
    const join_tables *s = &join_rx.t;
    int strict = join_rx.mode == JOIN_STRICT;
    unsigned hrows = 0, prows = 0;
    if (s->version < 2) {
#ifdef JW_PLANT_WOV1
        return 0;
#else
        return 1; /* a version 1 package carries no world table (a strict joiner refused it at the load) */
#endif
    }
    join_tables mine;
    memset(&mine, 0, sizeof(mine));
    if (!join_world_ids(&mine)) {
        join_tables_free(&mine);
#ifdef JW_PLANT_WOIDS
        return join_fail_rx(JOIN_WHY_CAPTURE, "memory");
#else
        return join_fail_rx(JOIN_WHY_CAPTURE, "world:ids");
#endif
    }
    if (mine.nids) {
        qsort(mine.ids, mine.nids, sizeof(*mine.ids), join_id_portable_cmp);
    }
    unsigned char *placed = s->nhealth ? calloc(s->nhealth, 1) : NULL;
    if (s->nhealth && !placed) {
        join_tables_free(&mine);
        return join_fail_rx(JOIN_WHY_CAPTURE, "memory");
    }
    for (uint32_t i = 0; i < s->nhealth; i++) {
        const join_health_rec *h = &s->health[i];
        uint64_t runtime = join_runtime_of(&mine, h->portable);
        unsigned char *object = join_object(runtime), *group = NULL;
        uintptr_t vtable = 0;
        uint64_t hull = 0, value = 0, changed = 0, maximum = 0;
        uint32_t count = 0;
        int full = 0;
        if (!object) {
            ++join_rx.health_missing;
            join_world_row(&hrows, "health side=session id=%016llx why=missing runtime=%llx",
                           (unsigned long long)h->portable, (unsigned long long)runtime);
            continue;
        }
        unsigned classes = join_read(object, &vtable, 8) ? world_class_flags(vtable) : 0x80000000u;
        if ((classes & 0x80000000u) || !(classes & 1u)) {
            ++join_rx.health_shape;
            join_world_row(&hrows, "health side=joiner id=%016llx why=class classes=%x vtable=%llx",
                           (unsigned long long)h->portable, classes,
                           (unsigned long long)(vtable ? X4R(vtable) : 0));
            continue;
        }
        if (!join_read(object + JOIN_HULL, &hull, 8) ||
            !join_shield_read(object, &group, &value, &changed, &maximum, &count, NULL, &full) ||
            !group != !(h->flags & JOIN_HEALTH_SHIELD) ||
            (group && (maximum != h->maximum || count != h->count))) {
            ++join_rx.health_shape;
            join_world_row(
                    &hrows,
                    "health side=joiner id=%016llx why=shape group=%d/%u max=%016llx/%016llx count=%u/%u",
                    (unsigned long long)h->portable, group != NULL, h->flags & JOIN_HEALTH_SHIELD,
                    (unsigned long long)maximum, (unsigned long long)h->maximum, count, h->count);
            continue;
        }
        if (hull != h->hull) {
#ifndef JW_PLANT_WOHULL
            memcpy(object + JOIN_HULL, &h->hull, 8);
#endif
            ++join_rx.health_hull_fixed;
        }
        if (group && (value != h->value || changed != h->changed)) {
            memcpy(group + JOIN_SHIELD_VALUE, &h->value, 8);
#ifndef JW_PLANT_WOSHIELD
            memcpy(group + JOIN_SHIELD_CHANGED, &h->changed, 8);
#endif
            ++join_rx.health_shield_fixed;
        }
        placed[i] = 1;
        ++join_rx.health_applied;
    }
    /* a group several records read (a ship and its weapons) is checked again after all writes */
    for (uint32_t i = 0; i < s->nhealth; i++) {
        if (!placed[i] || !(s->health[i].flags & JOIN_HEALTH_SHIELD)) {
            continue;
        }
        const join_health_rec *h = &s->health[i];
        unsigned char *object = join_object(join_runtime_of(&mine, h->portable)), *group = NULL;
        uint64_t value = 0, changed = 0, maximum = 0;
        uint32_t count = 0;
        int full = 0;
        if (!object || !join_shield_read(object, &group, &value, &changed, &maximum, &count, NULL, &full) ||
            !group || value != h->value || changed != h->changed) {
#ifndef JW_PLANT_WOCONFLICT
            ++join_rx.health_conflict;
#endif
            join_world_row(
                    &hrows,
                    "health side=joiner id=%016llx why=conflict value=%016llx/%016llx changed=%016llx/%016llx",
                    (unsigned long long)h->portable, (unsigned long long)value, (unsigned long long)h->value,
                    (unsigned long long)changed, (unsigned long long)h->changed);
        }
    }
    free(placed);
    for (uint32_t i = 0; i < s->npose; i++) {
        const join_pose_rec *p = &s->pose[i];
        uint64_t runtime = join_runtime_of(&mine, p->portable);
        unsigned char *object = join_object(runtime), *controller = NULL;
        uintptr_t vtable = 0;
        uint32_t kind = 0, xyz[12];
        if (!object) {
            ++join_rx.pose_missing;
            join_world_row(&prows, "pose side=session id=%016llx why=missing runtime=%llx",
                           (unsigned long long)p->portable, (unsigned long long)runtime);
            continue;
        }
        unsigned classes = join_read(object, &vtable, 8) ? world_class_flags(vtable) : 0x80000000u;
        const int is_moved = !(classes & 0x80000000u) && (classes & 2u) &&
                             join_read(object + JOIN_CONTROLLER, &controller, 8) && controller;
        if (is_moved && join_world_narrow) {
            controller = join_mover(controller);
        }
        int form = is_moved ? join_pose_form(controller, &kind) : -1;
        if (form != (int)p->form || kind != p->kind || !join_pose_lanes(controller, p->form, xyz)) {
            ++join_rx.pose_shape;
            join_world_row(&prows, "pose side=joiner id=%016llx why=shape classes=%x kind=%x/%x form=%d/%u",
                           (unsigned long long)p->portable, classes, kind, p->kind, form, p->form);
            continue;
        }
#ifdef JW_PLANT_WOFAR
        if (p->form == 2u && !join_pose_near(xyz, p->xyz)) {
#else
        if (p->form == 3u && !join_pose_near(xyz, p->xyz)) { /* started from another moment: its own */
#endif
            ++join_rx.pose_shape;
            join_world_row(&prows, "pose side=joiner id=%016llx why=far kind=%x form=3",
                           (unsigned long long)p->portable, kind);
            continue;
        }
        if (memcmp(xyz, p->xyz, sizeof(xyz))) {
            unsigned char *at = controller + (p->form == 1 ? 0x10u : 0x20u);
#ifdef JW_PLANT_WOPOSE
            for (unsigned v = 0; v < 3; v++) {
#else
            for (unsigned v = 0; v < 4; v++) {
#endif
                memcpy(at + 16 * v, p->xyz + 3 * v, 12);
            }
            ++join_rx.pose_fixed;
        }
        ++join_rx.pose_applied;
    }
    if (s->version >= 3) {
        join_admit_shield(s, &mine);
        join_admit_nav(s, &mine);
        join_admit_scenes(s, &mine); /* the other players' sectors have their physics when they wake */
        join_stay_begin(&mine); /* a ship that wakes stays where it is, as in a load */
        join_admit_attn(s, &mine);
        join_stay_end(s->gate.tick);
        if (!join_world_narrow) {
            join_admit_keys(s);
        }
    }
#ifdef JW_PLANT_WOFLIGHT
    if (s->version >= 6) {
#else
    if (s->version >= 5) {
#endif
        join_admit_flight(s, &mine); /* before PATH primes the pathing thread (no pass runs either way) */
    }
    if (s->version >= 6) {
        join_admit_agent(s, &mine);
    }
    if (s->version >= 7) {
        join_admit_route(s, &mine); /* after AGENT's flags, before PATH primes the pathing thread */
    }
    if (s->version >= 8) {
        join_admit_param(s, &mine);
        join_admit_dock(s, &mine);
    } /* PARAM after AGENT (its words are in the own copy) */
    /* the steering models FLIGHT holds the kind of; before PATH primes the thread */
    if (s->version >= 9) {
        join_admit_steer(s, &mine);
    }
    if (s->version >= 13 && (!join_world_narrow || s->nundk)) {
        join_admit_undk_in_line(s, &mine); /* the undocking behaviours, after STEER */
    }
    if (s->version >= 10) {
        join_admit_solver(s, &mine); /* the Agents' motion solvers */
    }
    if (join_world_narrow) { /* the per-object sections only: PCSV and SPLM last, nothing global */
        if (s->version >= 13) {
            join_admit_agtt(s, &mine);
            join_admit_pcsv(s, &mine);
            join_admit_pbnk(s, &mine); /* own_snap/solvers_of.h: where a player's ship is, for its autopilot */
        }
        if (s->version >= 12) {
            join_admit_splm(s, &mine); /* own_snap/bends_of.h: their models are empty */
        }
        join_tables_free(&mine);
        return 1;
    }
    if (s->version >= 11) {
        join_admit_grav(s, &mine); /* the radar */
    }
    if (s->version >= 13) {
        join_admit_gravb(s, &mine); /* the radar's mapped bounds */
        join_admit_plans(s, &mine); /* where the planned modules of the stations stand */
        join_admit_speakers(s, &mine); /* whose the spoken lines are */
    }
    if (s->version >= 13) {
        join_admit_viewl(s, &mine); /* the live and player view flags (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_ikv(s, &mine); /* the skeletons' IK joints (the weapons' gimbals) */
    }
    if (s->version >= 13) {
        /* the part animation sequences: start times, unit states, waiting listeners (written: opt-in) */
        join_admit_anis(s, &mine);
    }
    if (s->version >= 10) {
        join_admit_bullets(s); /* the bullets in flight: the damage clocks, and the joiner's against the census */
    }
    if (s->version >= 13) {
        join_admit_ecos(s, &mine); /* the economy schedules (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_shpw(s, &mine); /* the ships' words a load leaves at defaults (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_stnw(s, &mine); /* the containers' float +0xa14 a load leaves at -1 (STNW, default) */
    }
    if (s->version >= 13) {
        join_admit_trdn(s, &mine); /* the containers' next trade offer update (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_npca(s, &mine); /* the NPCs' activation (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_code(s); /* the object code counter (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_engr(s, &mine); /* the engines' boost ramps (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_turt(s, &mine); /* the weapons' next weapon-mode update times */
    }
    if (s->version >= 13) {
        join_admit_bayf(s, &mine); /* the docking bays' flags +0x36c (the undock queue) */
    }
    if (s->version >= 13) {
        join_admit_smov(s, &mine); /* the drifting wrecks' parts' static movement controllers */
    }
    if (s->version >= 13) {
        join_admit_shgr(s, &mine); /* the containers' shield recharge groups (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_bnds(s, &mine); /* the stations' bounding structs (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_resv(s, &mine); /* the zones' space reservations' boxes and expiries (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_cells(s, &mine); /* the rocks around the players; their cells hold zones */
        join_admit_zref(s, &mine); /* the zone reference table the kill checks ask (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_pcsv(s, &mine); /* the PlayerControllers' own motion solvers (opt-in) */
    }
    if (s->version >= 13) {
        /* the NPCs' connections' partners a waiting ship's load leaves null (opt-in) */
        join_admit_conn(s, &mine);
    }
    if (s->version >= 13) {
        join_admit_warp(s, &mine); /* the pending warps' destinations a load rebuilds from angles (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_omgs(s, &mine); /* the steering ships' OmegaSwitched controllers (opt-in) */
    }
    if (s->version >= 12) {
        join_admit_splm(s, &mine); /* the spline models' routes */
    }
    if (s->version >= 13) {
        join_admit_evqt(s, &mine); /* version 13: the pending events of the rebuilt classes, the session's */
    }
#ifndef JOIN_OWN_PLATFORM
    if (s->version >= 13) {
        join_admit_anit(s, &mine); /* the session's pending animation ticks and their listeners (opt-in) */
    }
    if (s->version >= 13) {
        join_evqt_diff_note(s); /* diagnostic: what still differs (crash note) */
    }
#endif
    /* version 13: every ship's cached parent in both views as the session's (the radar's docked filter) */
#ifdef JW_PLANT_WOPARENT
    if (s->version >= 13 && s->ngravd && !(join_view_skip & 2u)) {
#else
    if (s->version >= 13 && s->ngravd && !(join_view_skip & 8u)) {
#endif
        const uint32_t cur = join_view_index();
        for (uint32_t i = 0; i < s->ngravd; i++) {
            const join_gravd_rec *r = &s->gravd[i];
            unsigned char *object = join_object(join_runtime_of(&mine, r->portable)), *want = NULL,
                          *have = NULL;
            if (!object) {
                ++join_rx.gravd_missing;
                continue;
            }
            if (r->flags & JOIN_GRAVD_UNMAPPED) {
                ++join_rx.gravd_unmapped;
                continue;
            }
            if (!(r->flags & JOIN_GRAVD_NONE) && !(want = join_object(join_runtime_of(&mine, r->parent)))) {
                ++join_rx.gravd_missing;
                continue;
            }
            unsigned char *slot = object + JOIN_VIEW_SLOTS + (size_t)(cur ^ r->rel) * 0x80u;
            if (!join_read(slot, &have, 8)) {
                ++join_rx.gravd_missing;
                continue;
            }
            if (have == want) {
                ++join_rx.gravd_equal;
                continue;
            }
            if (join_view_parent_set(slot, want)) {
                ++join_rx.gravd_fixed; /* a counted reference (above) */
            }
        }
    }
    for (unsigned i = 0; i < join_watch.n; i++) {
        join_watch.runtime[i] = join_watch_runtime(s, &mine, join_watch.portable[i]); /* diagnostic */
    }
    join_watch_dump('k', s->gate.tick); /* the joiner's own views before VIEWK and VIEWF */
    if (s->version >= 13 && s->nviewk && !(join_view_skip & 2u)) {
#ifndef JW_PLANT_WOVIEWK
        join_admit_viewk(s, &mine); /* version 13: the views the session left unpublished, as its */
#endif
    }
    if (s->version >= 13 && s->nviewf) {
        join_viewf_hist_n = 0;
        join_viewf_keep_build(s, &mine);
    }
    /* diagnostic, off: every view's flags as the session's (a load leaves its current view pending), or only
     * join_viewf_bits of them */
    if (s->version >= 13 && s->nviewf && (join_viewf_write || join_viewf_bits) && !(join_view_skip & 1u)) {
        const uint32_t cur = join_view_index();
        for (uint32_t i = 0; i < s->nviewf; i++) {
            unsigned char *object = join_object(join_runtime_of(&mine, s->viewf[i].portable));
            if (!object) {
                ++join_rx.viewf_missing;
                continue;
            }
            if (join_viewf_kept(object)) {
                ++join_rx.viewf_inflight;
                continue;
            } /* in flight, or above one: the joiner's own publication */
            for (uint32_t rel = 0; rel < 2u; rel++) {
                unsigned char *at = object + JOIN_VIEW_SLOTS + (size_t)(cur ^ rel) * 0x80u + JOIN_VIEW_FLAGS;
                uint32_t have = 0;
                if (!join_read(at, &have, 4)) {
                    ++join_rx.viewf_missing;
                    continue;
                }
                uint32_t att = 0;
                unsigned char *aat =
                        object + JOIN_VIEW_SLOTS + (size_t)(cur ^ rel) * 0x80u + JOIN_VIEW_ATTENTION;
                if (join_viewf_write && join_read(aat, &att, 4) && att != s->viewf[i].attention[rel] &&
                    join_poke((uintptr_t)aat, &s->viewf[i].attention[rel], 4)) {
#ifndef JW_PLANT_WOATT
                    ++join_rx.viewf_attention;
#endif
                }
                const uint32_t want = join_viewf_write ? s->viewf[i].flags[rel]
                                                       : (have & ~join_viewf_bits) |
#ifdef JW_PLANT_WOMASK
                                                                 s->viewf[i].flags[rel];
#else
                                                                 (s->viewf[i].flags[rel] & join_viewf_bits);
#endif
                if (have == want) {
                    ++join_rx.viewf_equal;
                } else {
                    join_viewf_hist_add(rel, have, want);
                    if (join_poke((uintptr_t)at, &want, 4)) {
                        ++join_rx.viewf_written;
                    }
                }
            }
        }
    }
    {
        double now = 0;
        /* census: what this load scheduled, against the session's (JOIN_STATUS evq/evq_rx) */
        memcpy(&now, &s->gate.game, 8);
        join_evq_census(now, &join_rx.evq_sources, &join_rx.evq_events, &join_rx.evq_due, &join_rx.evq_fault,
                        join_rx.evq_top, sizeof(join_rx.evq_top));
    }
    if (s->version >= 13 && s->nviewf && (join_viewf_write || join_viewf_bits)) {
        join_viewf_hist_note(); /* diagnostic */
    }
    if (s->version >= 13) {
        join_gravp_settled_parents(); /* the restore's cached parents, after GRAVD, VIEWK and VIEWF */
        join_motion_keep(s, &mine);   /* motion_back.h: the published motion to put back with them */
    }
    if (s->version >= 13) {
        /* and the ships' cached parents to hold through the load's publications */
        join_gravd_keep_build(s, &mine);
    }
    for (unsigned i = 0; i < join_watch.n; i++) {
        join_watch.runtime[i] = join_watch_runtime(s, &mine, join_watch.portable[i]); /* diagnostic */
    }
    join_watch_dump('j', s->gate.tick);
    /* version 13: the job engine's schedule (main thread, phase 3: its update does not run) */
    if (s->version >= 13 && s->njobe) {
        unsigned char *e = join_jobe_engine();
        join_jobe_rec own;
        if (!e || !join_jobe_read(e, &own)) {
            ++join_rx.jobe_missing;
        } else {
            const join_jobe_rec *r = &s->jobe[0];
            join_rx.jobe_prev_last = own.last;
            join_rx.jobe_prev_len = own.len;
            memcpy(e + 0x10, &r->last, 8);
            e[8] = (r->flags & JOIN_JOBE_ENABLED) ? 1 : 0;
            e[9] = (r->flags & JOIN_JOBE_RUNNING) ? 1 : 0;
#ifdef JW_PLANT_WOJOB
            *join_jobe_switch() = (r->flags & JOIN_JOBE_RUNNING) ? 1 : 0;
#else
            *join_jobe_switch() = (r->flags & JOIN_JOBE_GATE) ? 1 : 0;
#endif
            if (join_jobe_assign(e + 0x18, r->cursor, r->len)) {
                ++join_rx.jobe_applied;
            } else {
                ++join_rx.jobe_missing;
            }
        }
    }
#ifdef JW_PLANT_WOPATH
    if (s->version >= 5) {
#else
    if (s->version >= 4) {
#endif
        join_admit_region(s, &mine);
        join_admit_path(s, strict);
    }
    if (!join_admit_created(s, &mine)) {
        join_tables_free(&mine);
        return 0;
    }
    if (s->version >= 13) {
        join_admit_noct(s, &mine); /* the nav octree's index table and hidden keys */
    }
    if (s->version >= 13) {
        join_admit_agtt(s, &mine); /* the Agents' times the load resets */
    }
    if (s->version >= 13) {
        join_admit_ares(s, &mine); /* the Agents' result banks (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_fobj(s, &mine); /* the region fields' spawned-object lists (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_pmod(s, &mine); /* the processing modules' due times, which no save holds */
    }
    if (s->version >= 13) {
        join_admit_need(s, &mine); /* the containers' resource needs, which a load leaves unset */
    }
    if (s->version >= 13) {
        join_admit_acct(s, &mine); /* the containers' accounts, which a load sets back to the default */
    }
    if (s->version >= 13) {
        /* the order of the children the session made, which a load lists as saved */
        join_admit_kids(s, &mine);
    }
    if (s->version >= 13) {
        join_admit_door(s, &mine); /* the dock doors a load set up and the session has not */
    }
    if (s->version >= 13) {
        join_admit_dkey(s, &mine); /* the door map entries a load put in and the session does not hold */
    }
    if (s->version >= 13) {
        join_admit_doors(s, &mine); /* what each dock door and each ship's cockpit is doing */
    }
    if (s->version >= 13) {
        /* the session's deferred posts at T: drone flights that landed in its last pass */
        join_admit_defr(s, &mine);
    }
    if (s->version >= 13) {
        join_admit_bclk(s); /* the session's body clock notes: running animations end at its ticks */
    }
    if (s->version >= 13) {
        /* the pending and user drone modes, which the save writes as the current ones */
        join_admit_dron(s, &mine);
    }
    if (s->version >= 13) {
        /* the price lists to the hundredth, which the save writes in whole credits */
        join_admit_refp(s, &mine);
    }
    if (s->version >= 13) {
        /* the field and resource area a spawned object came from, which the save leaves out */
        join_admit_spwn(s, &mine);
    }
    if (s->version >= 13) {
        join_admit_srcs(s, &mine); /* the listeners' sources (opt-in), before their order */
    }
    if (s->version >= 13) {
        join_admit_lstn(s, &mine); /* the script listeners' order (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_agcb(s, &mine); /* the pilot slot ships' command and probe blocks */
    }
    if (s->version >= 13) {
        join_admit_pbnk(s, &mine); /* the pilot slot ships' pathing state banks */
    }
    if (s->version >= 13) {
        join_admit_pend(s, &mine); /* the pending view cache flags (opt-in) */
    }
    if (s->version >= 13) {
        join_admit_keep_stamps(s, &mine); /* the stamps the first step's republication must not write */
    }
    if (s->version >= 13) {
        join_admit_scene_bodies(s, &mine); /* what the wake left without a body */
        join_body_place(s, &mine);         /* first: a refresh makes a body's box where the body stands */
        /* every compound from the poses of T (experiment), before BODY's motion properties */
        join_shape_hold_admit(s);
    }
    if (s->version >= 13) {
        join_admit_ldc(s, &mine); /* the drift controllers, before the bodies they set */
        join_admit_pickups(s, &mine); /* the things on their way to a ship */
        join_admit_rows(s, &mine);    /* the order of a ship's parts, before a place in it */
        join_admit_turns(s, &mine);   /* whose turn it is among a ship's turrets */
        join_admit_fuses(s, &mine);   /* when a missile asks again whether it explodes */
        join_admit_clips(s, &mine);   /* what a person does next */
    }
    if (s->version >= 13) {
        join_admit_body(s, &mine); /* last: the bodies of the objects as admitted */
    }
    if (s->version >= 13) {
        for (uint32_t i = 0; i < s->nbupd; i++) { /* BUPD: the session's last build updates */
            unsigned char *object = join_object(join_runtime_of(&mine, s->bupd[i].portable));
            uintptr_t vtable = 0;
            uint64_t own = 0;
            if (!object) {
#ifndef JW_PLANT_WOBUILD
                ++join_bupd_missing;
#endif
                continue;
            }
            if (!join_read(object, &vtable, 8) || !join_bupd_class(vtable) ||
                !join_read(object + JOIN_BUPD_FIELD, &own, 8)) {
                ++join_bupd_shape;
                continue;
            }
            if (own == s->bupd[i].last) {
                ++join_bupd_equal;
                continue;
            }
            memcpy(object + JOIN_BUPD_FIELD, &s->bupd[i].last, 8);
            ++join_bupd_written;
        }
    }
    if (s->version >= 13) {
        /* the created objects' reference counts, behind every part that takes or gives a reference: GRAVD's
         * parents and VIEWK's children, too, would take a count below the session's that is lowered before */
        join_admit_rcnt(s, &mine);
    }
    if (s->version >= 13) {
        join_dq_start(s->gate.tick, &mine); /* native_gate_join_dock_queues (dock_trace.h) */
    }
    if (s->version >= 9) {
        join_avdc_admit(s->gate.tick);
    }
    join_tables_free(&mine);
    if (strict && join_scenes_refused()) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_scenes_refused());
    }
#ifdef JW_PLANT_WOSTRICT
    if (strict && !join_rx.health_missing && (join_rx.health_shape || join_rx.health_conflict)) {
#else
    if (strict && (join_rx.health_missing || join_rx.health_shape || join_rx.health_conflict)) {
#endif
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.health_missing ? "world:health_missing"
                                               : join_rx.health_shape ? "world:health_shape"
                                                                      : "world:health_conflict");
    }
    if (strict && (join_rx.pose_missing || join_rx.pose_shape)) {
        return join_fail_rx(JOIN_WHY_MISMATCH,
                            join_rx.pose_missing ? "world:pose_missing" : "world:pose_shape");
    }
    if (strict &&
        (join_rx.shield_missing || join_rx.shield_shape || join_rx.shield_conflict || join_rx.shield_mods)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.shield_missing    ? "world:shield_missing"
                                               : join_rx.shield_shape    ? "world:shield_shape"
                                               : join_rx.shield_conflict ? "world:shield_conflict"
                                                                         : "world:shield_mods");
    }
    if (strict && (join_rx.nav_missing || join_rx.nav_shape || join_rx.nav_unmapped)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.nav_missing ? "world:nav_missing"
                                               : join_rx.nav_shape ? "world:nav_shape"
                                                                   : "world:nav_unmapped");
    }
    if (strict && (join_rx.attn_missing || join_rx.attn_shape)) {
        return join_fail_rx(JOIN_WHY_MISMATCH,
                            join_rx.attn_missing ? "world:attn_missing" : "world:attn_shape");
    }
    if (strict && (join_rx.keys_unarmed || join_rx.keys_actor || join_rx.keys_full)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.keys_unarmed ? "world:keys_unarmed"
                                               : join_rx.keys_actor ? "world:keys_actor"
                                                                    : "world:keys_full");
    }
    if (strict && join_rx.created_extra) {
        return join_fail_rx(JOIN_WHY_MISMATCH, "world:created_extra");
    }
    if (strict && (join_rx.region_missing || join_rx.region_shape)) {
        return join_fail_rx(JOIN_WHY_MISMATCH,
                            join_rx.region_missing ? "world:region_missing" : "world:region_shape");
    }
    if (strict && (join_rx.path_missing || join_rx.path_local || join_rx.path_extra || join_rx.path_shape)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.path_missing ? "world:path_missing"
                                               : join_rx.path_local ? "world:path_local"
                                               : join_rx.path_extra ? "world:path_extra"
                                                                    : "world:path_shape");
    }
    if (strict && (join_rx.flight_missing || join_rx.flight_kind || join_rx.flight_other ||
                   join_rx.flight_shape || join_rx.flight_alloc || join_rx.flight_word)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.flight_missing ? "world:flight_missing"
                                               : join_rx.flight_kind  ? "world:flight_kind"
                                               : join_rx.flight_other ? "world:flight_other"
                                               : join_rx.flight_shape ? "world:flight_shape"
                                               : join_rx.flight_alloc ? "world:flight_alloc"
                                                                      : "world:flight_word");
    }
    if (strict && (join_rx.agent_missing || join_rx.agent_shape || join_rx.agent_state)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.agent_missing ? "world:agent_missing"
                                               : join_rx.agent_shape ? "world:agent_shape"
                                                                     : "world:agent_state");
    }
    if (strict &&
        (join_rx.route_missing || join_rx.route_other || join_rx.route_unmapped || join_rx.route_shape)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.route_missing    ? "world:route_missing"
                                               : join_rx.route_other    ? "world:route_other"
                                               : join_rx.route_unmapped ? "world:route_unmapped"
                                                                        : "world:route_shape");
    }
    if (strict && (join_rx.param_missing || join_rx.param_shape || join_rx.param_unmapped)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.param_missing ? "world:param_missing"
                                               : join_rx.param_shape ? "world:param_shape"
                                                                     : "world:param_unmapped");
    }
    if (strict && (join_rx.dock_missing || join_rx.dock_kind || join_rx.dock_shape)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.dock_missing ? "world:dock_missing"
                                               : join_rx.dock_kind  ? "world:dock_kind"
                                                                    : "world:dock_shape");
    }
    if (strict && (join_rx.steer_missing || join_rx.steer_kind || join_rx.steer_shape ||
                   join_rx.steer_unmapped || join_rx.steer_other || join_rx.steer_job)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.steer_missing    ? "world:steer_missing"
                                               : join_rx.steer_kind     ? "world:steer_kind"
                                               : join_rx.steer_shape    ? "world:steer_shape"
                                               : join_rx.steer_unmapped ? "world:steer_unmapped"
                                               : join_rx.steer_other    ? "world:steer_other"
                                                                        : "world:steer_job");
    }
    if (strict && (join_rx.solver_missing || join_rx.solver_shape || join_rx.solver_kind)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.solver_missing ? "world:solver_missing"
                                               : join_rx.solver_shape ? "world:solver_shape"
                                                                      : "world:solver_kind");
    }
    if (strict &&
        (join_rx.grav_missing || join_rx.grav_kind || join_rx.grav_shape || join_rx.gravs_missing)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.grav_missing ? "world:grav_missing"
                                               : join_rx.grav_kind  ? "world:grav_kind"
                                               : join_rx.grav_shape ? "world:grav_shape"
                                                                    : "world:gravs_missing");
    }
    if (strict && (join_rx.splm_missing || join_rx.splm_kind || join_rx.splm_shape || join_rx.splm_alloc ||
                   join_rx.splm_other)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.splm_missing ? "world:splm_missing"
                                               : join_rx.splm_kind  ? "world:splm_kind"
                                               : join_rx.splm_shape ? "world:splm_shape"
                                               : join_rx.splm_alloc ? "world:splm_alloc"
                                                                    : "world:splm_other");
    }
    if (strict &&
        (join_rx.gravq_busy || join_rx.gravq_alloc || join_rx.gravq_unmapped || join_rx.gravq_other)) {
        return join_fail_rx(JOIN_WHY_MISMATCH, join_rx.gravq_busy       ? "world:gravq_busy"
                                               : join_rx.gravq_alloc    ? "world:gravq_alloc"
                                               : join_rx.gravq_unmapped ? "world:gravq_unmapped"
#ifdef JW_PLANT_WOLAST
                                                                        : "world:gravq_busy");
#else
                                                                        : "world:gravq_other");
#endif
    }
    return 1;
}
#endif /* X4MP_RUST_JOIN_WORLD */

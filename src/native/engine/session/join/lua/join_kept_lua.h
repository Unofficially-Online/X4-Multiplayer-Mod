/* Join Lua API: the hot join's calls and switches for the probe, as gate.join_* and gate.traffic_*.
 * The probe and its join core (tools/dev/native_gate_join_core.lua) drive every join through these calls.
 * Use it to arm a saver, load a joiner, hand over, and set the join's switches before the load.
 * Turn on: always registered; a join runs when the overlay tools write native_gate_join = {save, joiner, ...}
 * for a session with joinable slots. Each switch's setter takes effect only before gate.join_load.
 * History: docs/native/history/join_lua.md */

/* Entry points (all called by tools/dev/native_gate_probe.lua on the UI thread; registered in core/gate.c).
 *   join_arm(T, k, mask, folder[, mode])   a saver: save and capture after step T (session/join/join.h),
 *                                          2+ ticks ahead; mode 0 strict, 1 report
 *   join_result()                          the last arming: state|T|k|bytes|package_sha|portable|why|detail
 *                                          (done: join_kinds, what the portable digest was made of)
 *   join_load(package, sha[, mode])        a joiner, before the load request: verify and keep the package
 *   join_handover(H), join_base()          a joiner: its handover tick; its tick base T after the admission
 *   join_lua(T, text), join_lua_state()    the probe's state providers' text, saver in, joiner out
 *   join_status(), join_unpaired(i)        the JOIN status line; the admission's sample rows
 *   join_t1_row(i)                         the T+1 probe rows
 *   traffic_active_state(), traffic_active_restore(text), traffic_quiet_at(T, slot), traffic_pass_status()
 *                                          traffic around a join (determinism/attention/traffic_rows.h,
 *                                          determinism/physics/mass_traffic.h)
 *   join_<switch>(on), argument setters    one per switch below, before gate.join_load */

/* Switches (join defaults: tools/dev/native_gate_join_overlays.py; else tools/dev/native_gate_defaults.lua).
 *   On with joinable slots (JOIN_DEFAULT_ON, ids_sets, precise_sets): join_hold_boot_events, join_precise,
 *     join_ids, join_anis, join_anis_state, join_viewl, join_ecos, join_trdn, join_jobg, join_code,
 *     join_engr, join_resv, join_zref, join_sref, join_pmod, join_need, join_acct, join_kids, join_door,
 *     join_dron, join_refp, join_spwn, join_defr, join_bclk, join_hwcf, join_pcsv, join_conn, join_warp,
 *     join_srcs, join_fobj, join_lstn, join_gravp_settled, join_porders, join_undk, join_ares, join_attn_set,
 *     join_attn_leave, join_attn_arrive, join_shape_hold, join_hold_fire, join_hold_bullets,
 *     join_keep_stamps, join_body_make, join_grav_dead, join_mute_load_npcs, join_cue_ids,
 *     join_bootev_session, join_hold_all_events, join_anit, join_gravn_extra, join_shgr, join_bnds,
 *     join_omgs, join_rcnt, join_shape_refresh (gate.join_shape_at)
 *   On in play sessions (tools/build_play_overlay.py): join_shoot_far
 *   Default on in the gate, false turns it off: join_mpp_admit, join_pk_attn, join_dockp, join_avdc
 *   Tuning: join_save_level (1..9, unset raw), join_capture_threads (0..8)
 *   Diagnostic, off: join_viewf_write, join_viewf_bits, join_view_skip,
 *     join_shpw, join_shpw_words, join_npca, join_jobw, join_agcb_nav, join_forced_ref, join_dock_queues,
 *     join_fence_ticks, join_collide_busy, join_storage_ticks, join_probe_roles (0..3),
 *     join_attn_states, join_pend, join_watch, join_watch_span,
 *     join_refwatch, join_refwatch_peek, join_refwatch_at, join_refwatch_from, join_traffic_watch
 * Every key is native_gate_<name>; every Lua name is gate.<name>. */

/* ---- Saver and joiner ---- */

static int lua_join_arm(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), slot = p_lua_tonumber(L, 2), mask = p_lua_tonumber(L, 3),
           mode = p_lua_tonumber(L, 5);
    const char *folder = p_lua_tolstring(L, 4, NULL);
    int ok = 0;
    if (isfinite(tick) && floor(tick) == tick && tick > 0 && tick <= 4294967295.0 && isfinite(slot) &&
        floor(slot) == slot && slot >= 1 && slot <= 8 && isfinite(mask) && floor(mask) == mask && mask >= 1 &&
        mask <= 255 && (!isfinite(mode) || mode == 0 || mode == 1)) {
        ok = join_arm((uint64_t)tick, (unsigned)slot, (unsigned)mask, folder,
                      isfinite(mode) ? (int)mode : JOIN_STRICT);
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
static int lua_join_result(lua_State *L) {
    static const char *const states[] = {"idle", "armed", "done", "failed", "writing"};
    char out[640 + sizeof(join_kinds)], pkg[65], port[33];
    if (!accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    hex32(join_cap.package_sha, pkg);
    for (int i = 0; i < 16; i++) {
        snprintf(port + 2 * i, 3, "%02x", join_cap.portable[i]);
    }
    int n = snprintf(out, sizeof(out), "%s|%llu|%u|%llu|%s|%s|%u|%s", states[join_cap.state],
                     (unsigned long long)join_cap.tick, join_cap.slot_k,
                     (unsigned long long)join_cap.package_bytes, pkg, port, join_cap.why,
                     join_cap.detail[0]                                ? join_cap.detail
                     : join_cap.state == JOIN_DONE && join_kinds[0] ? join_kinds
                                                                    : "-");
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_join_load(lua_State *L) {
    const char *path = p_lua_tolstring(L, 1, NULL), *sha = p_lua_tolstring(L, 2, NULL);
    double mode = p_lua_tonumber(L, 3);
    int ok = (!isfinite(mode) || mode == 0 || mode == 1) &&
             join_load(path, sha, isfinite(mode) ? (int)mode : JOIN_STRICT);
    p_lua_pushnumber(L, ok);
    return 1;
}
static int lua_join_handover(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(tick) && floor(tick) == tick && tick > 0 &&
                                join_handover((uint64_t)tick));
    return 1;
}
static int lua_join_base(lua_State *L) {
    if (accept_ui() && join_rx.based) {
        p_lua_pushnumber(L, (double)join_rx.t.gate.tick);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_join_lua(lua_State *L) {
    double tick = p_lua_tonumber(L, 1);
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 2, &length);
    p_lua_pushnumber(L, isfinite(tick) && floor(tick) == tick && tick > 0 &&
                                join_lua_put((uint64_t)tick, text, length));
    return 1;
}

/* ---- Traffic around a join ---- */

/* gate.traffic_active_state(): every traffic network's objects on, by zone
 * (determinism/attention/traffic_rows.h tp_active_state; a saver's
 * probe state 'traffic' at its frame T). gate.traffic_active_restore(text): a joiner's copy, for its restart
 * at T+2. */
static int lua_traffic_active_state(lua_State *L) {
    static char out[65536];
    const int n = accept_ui() ? tp_active_state(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.traffic_quiet_at(T, slot): a present client's quiet traffic window for slot's join, saved after T
 * (determinism/physics/mass_traffic.h). */
static int lua_traffic_quiet_at(lua_State *L) {
    const double t = p_lua_tonumber(L, 1), slot = p_lua_tonumber(L, 2);
    const int asked = accept_ui() && isfinite(t) && floor(t) == t && t > 0 && isfinite(slot) &&
                      floor(slot) == slot && slot >= 1 && slot <= PILOT_SLOTS;
    if (asked) {
        rrc_join_signal(1, (unsigned)slot, (uint64_t)t);
    }
    if (asked) {
        /* The hot join's save holds no area job in flight (determinism/threads/area_jobs.h). */
        areaj_save_at((uint64_t)t, stats.issued);
    }
    const int ok = asked && mt_quiet_at((uint64_t)t, stats.issued);
    if (ok) {
        (void)mnode_hold((uint64_t)t); /* nor a mining node (x4/physics/mining_nodes.h) */
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
/* gate.traffic_pass_status(): the traffic pass status in full (diagnostic; the region status holds a cut
 * copy). */
static int lua_traffic_pass_status(lua_State *L) {
    static char out[4096];
    out[0] = 0;
    if (accept_ui()) {
        tp_status(out, sizeof(out));
    }
    p_lua_pushlstring(L, out, strlen(out));
    return 1;
}
static int lua_traffic_active_restore(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    p_lua_pushnumber(L, accept_ui() && text && strlen(text) == length && tp_active_restore(text));
    return 1;
}

/* ---- The probe's state, on a joiner ---- */

static int lua_join_lua_state(lua_State *L) {
    if (accept_ui() && join_rx.loaded) {
        p_lua_pushlstring(L, join_rx.t.lua ? join_rx.t.lua : "", join_rx.t.lua_len);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* ---- Switches and their arguments (set before gate.join_load; defaults in the Switches list) ---- */

/* gate.join_hold_boot_events(on): a version 13 joiner holds its boot event passes until its admission (before
 * join_load). */
static int lua_join_hold_boot_events(lua_State *L) {
    join_bootev_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_save_level(L): the hot-join save at X4's deflate level L (1-9; 0: X4's own); returns the level
 * kept
 * (save_level_begin in session/join/join.h; native_gate_join_save_level). */
static int lua_join_save_level(lua_State *L) {
    const double v = p_lua_tonumber(L, 1);
    join_save_level = isfinite(v) && floor(v) == v && v >= 1 && v <= 9 ? (int)v : 0;
    p_lua_pushnumber(L, join_save_level);
    return 1;
}
/* gate.join_precise(on): a saver writes its join save at full precision, a version 13 joiner reads it exactly
 * (session/join/join_precise.h). */
static int lua_join_precise(lua_State *L) {
    join_precise_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.save_ready(): the session has ended and X4 is about to save this world by itself: what our own saves do first.
 * Returns X4's calls guarded against a number that is none (session/join/join/engine_save.h); 0 while the stop is still
 * putting X4's code back on another thread, which may take the hook away again. */
static int lua_save_ready(lua_State *L) {
    const unsigned guarded = join_save_ready();
    const int restoring =
            portable_wire_finish_started && !InterlockedCompareExchange(&portable_wire_restore_complete, 0, 0);
    p_lua_pushnumber(L, restoring ? 0 : guarded);
    return 1;
}
/* gate.join_ids(on): a joiner's saved objects take the session's runtime IDs in its load
 * (session/join/join_ids.h). */
static int lua_join_ids(lua_State *L) {
    join_ids_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_viewf_write(on): the joiner writes the session's VIEWF words (session/join/join_world.h;
 * diagnostic). */
static int lua_join_viewf_write(lua_State *L) {
    join_viewf_write = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_anis_state(on): a joiner's animation units take the session's state, queue and waiting listeners
 * (ANIS, ANIL). */
static int lua_join_anis_state(lua_State *L) {
    join_anis_state_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_anis(on): a joiner's part animation sequences take the session's start times (ANIS; before
 * gate.join_load). */
static int lua_join_anis(lua_State *L) {
    join_anis_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_viewl(on): a joiner runs the view handlers where its live/player view flags differ (VIEWL). */
static int lua_join_viewl(lua_State *L) {
    join_viewl_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_ecos(on): a joiner takes the session's economy schedules (ECOS). */
static int lua_join_ecos(lua_State *L) {
    join_ecos_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_shpw(on): a joiner takes the session's ship words (SHPW). */
static int lua_join_shpw(lua_State *L) {
    join_shpw_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_stnw(mask): the containers whose float +0xa14 a joiner takes from the session (STNW; bit 1
 * stations, bit 2 ships; 0 off; default 3); returns the mask, -1 refused. */
static int lua_join_stnw(lua_State *L) {
    const double m = p_lua_tonumber(L, 1);
    if (m < 0.0 || m > 3.0 || m != (double)(int)m) {
        p_lua_pushnumber(L, -1);
        return 1;
    }
    join_stnw_mask = (unsigned)m;
    p_lua_pushnumber(L, m);
    return 1;
}
/* gate.join_shpw_words(mask): the SHPW words the admission writes, 1..63 (bit k = word k); returns the mask,
 * 0 refused. */
static int lua_join_shpw_words(lua_State *L) {
    const double m = p_lua_tonumber(L, 1);
    if (!(m >= 1.0 && m <= 63.0) || floor(m) != m) {
        p_lua_pushnumber(L, 0);
        return 1;
    }
    join_shpw_mask = (unsigned)m;
    p_lua_pushnumber(L, m);
    return 1;
}
/* gate.join_trdn(on): a joiner takes the session's next trade offer updates (TRDN). */
static int lua_join_trdn(lua_State *L) {
    join_trdn_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_npca(on): a joiner takes the session's NPC activations (NPCA). */
static int lua_join_npca(lua_State *L) {
    join_npca_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_jobg(on): a joiner takes the session's job generator words (JOBG). */
static int lua_join_jobg(lua_State *L) {
    join_jobg_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_jobw(on): a joiner writes the session's job state +0x48 (experiment). */
static int lua_join_jobw(lua_State *L) {
    join_jobw_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_code(on): a joiner takes the session's object code counter (CODE). */
static int lua_join_code(lua_State *L) {
    join_code_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_engr(on): a joiner takes the session's engine boost ramps (ENGR). */
static int lua_join_engr(lua_State *L) {
    join_engr_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_resv(on): a joiner takes the session's zones' space reservation boxes and expiries (RESV). */
static int lua_join_resv(lua_State *L) {
    join_resv_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_zref(on): a joiner's zone reference table is made the session's (ZREF). */
static int lua_join_zref(lua_State *L) {
    join_zref_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_capture_threads(n): a saver's world side table on at most n worker threads (0: all on the main
 * thread; unset:
 * half the processors, at most JCW_POOL_MAX; session/join/join_world.h). Before the first join save only (it
 * makes the pool). */
static int lua_join_capture_threads(lua_State *L) {
    const double n = p_lua_tonumber(L, 1);
    const int ok = n >= 0.0 && n <= (double)JCW_POOL_MAX && n == (double)(unsigned)n && !jcw_pool_n;
    if (ok) {
        jcw_pool_want = (unsigned)n;
    }
    p_lua_pushnumber(L, ok ? 1 : 0);
    return 1;
}
/* gate.join_sref(on): script positions and rotations keep the session's bits through a join (SREF,
 * session/join/join_sref.h). */
static int lua_join_sref(lua_State *L) {
    join_sref_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_pmod(on): a joiner's processing modules take the session's due times (PMOD,
 * session/join/join_world.h). */
static int lua_join_pmod(lua_State *L) {
    join_pmod_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_need(on): a joiner's containers take the session's resource needs (NEED,
 * session/join/join_world.h). */
static int lua_join_need(lua_State *L) {
    join_need_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_acct(on): a joiner's containers take the session's accounts (ACCT, session/join/join_world.h). */
static int lua_join_acct(lua_State *L) {
    join_acct_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_kids(on): a joiner's objects list their children in the session's order (KIDS,
 * session/join/join_world.h). */
static int lua_join_kids(lua_State *L) {
    join_kids_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_door(on): a joiner's containers have their dock doors set up where the session's have (DOOR,
 * session/join/join_world.h). */
static int lua_join_door(lua_State *L) {
    join_door_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_dron(on): a joiner's containers take the session's pending and user drone modes (DRON,
 * session/join/join_world.h). */
static int lua_join_dron(lua_State *L) {
    join_dron_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_refp(on): a joiner's containers take the session's price lists to the hundredth (REFP,
 * session/join/join_world.h). */
static int lua_join_refp(lua_State *L) {
    join_refp_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_spwn(on): a joiner's field-spawned objects take the field and resource area they came from (SPWN,
 * session/join/join_world.h). */
static int lua_join_spwn(lua_State *L) {
    join_spwn_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_defr(on): a joiner posts the session's deferred events of T again: drone flights that landed in
 * its last pass (DEFR). */
static int lua_join_defr(lua_State *L) {
    join_defr_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_bclk(on): a joiner takes the session's body clock notes, so the animations running at T end at
 * its ticks (BCLK). */
static int lua_join_bclk(lua_State *L) {
    join_bclk_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_hwcf(on): a joiner takes the session's highway access points, so its route planner picks the
 * session's (HWCF). */
static int lua_join_hwcf(lua_State *L) {
    join_hwcf_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_pcsv(on): a joiner takes the session's PlayerControllers' own motion solvers (PCSV). */
static int lua_join_pcsv(lua_State *L) {
    join_pcsv_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_conn(on): a joiner connects the NPC connections the session has connected and its load left
 * without a partner
 * (CONN). */
static int lua_join_conn(lua_State *L) {
    join_conn_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_warp(on): a joiner takes the session's pending warps' destinations (WARP). */
static int lua_join_warp(lua_State *L) {
    join_warp_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_probe_roles(mode): bit 0 carries AGCB's cached probes by role, bit 1 traces both banks
 * (JOIN_AVDC_FRAME and JOIN_AVDC_PROBE rows); 0..3, else nil (session/join/join_world/agent.h). */
static int lua_join_probe_roles(lua_State *L) {
    const double m = p_lua_tonumber(L, 1);
    if (m != 0 && m != 1 && m != 2 && m != 3) {
        p_lua_pushnil(L);
        return 1;
    }
    join_probe_roles_on = (int)m & 1;
    join_probe_trace = ((int)m >> 1) & 1;
    p_lua_pushnumber(L, m);
    return 1;
}
/* gate.join_agcb_nav(on): AGCB writes the nav ships' Agent blocks too (session/join/join_world.h). */
static int lua_join_agcb_nav(lua_State *L) {
    join_agcb_nav_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_forced_ref(on): the ROUTE heads carry the forced navigation reference apart from the active one
 * (session/join/join_world/flight_2.h). */
static int lua_join_forced_ref(lua_State *L) {
    join_forced_ref_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_dock_queues(on): JOIN_AVDC_REMOVED / _QUEUE / _BAY / _QSTAT rows, the pending path reference
 * removals, the waiting docking requests and their bays from the join's T (session/join/join_world/dock_trace.h). */
static int lua_join_dock_queues(lua_State *L) {
    join_dq_on = p_lua_tonumber(L, 1) != 0.0;
    join_dq.base = 0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_srcs(on): SRCS, the joiner gives each keyed listener the session's sources
 * (session/join/join_world.h). */
static int lua_join_srcs(lua_State *L) {
    join_srcs_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_fobj(on): FOBJ, the joiner fills its region fields' empty spawned-object lists as the session's.
 * */
static int lua_join_fobj(lua_State *L) {
    join_fobj_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_lstn(on): LSTN, the joiner orders the script listeners of each event source and type as the
 * session's. */
static int lua_join_lstn(lua_State *L) {
    join_lstn_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_gravp_settled(on): GRAVP settled, the restore after T+1 also takes settled objects below
 * attention 6. */
static int lua_join_gravp_settled(lua_State *L) {
    join_gravp_settled_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_porders(on): PORD, the joiner drops the pathing manager's queued Path orders at the admission's
 * end. */
static int lua_join_porders(lua_State *L) {
    join_pord_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_pord_drain(on): every session client applies the queued Path orders at the boundary after T (PORD
 * drain, default on). */
static int lua_join_pord_drain(lua_State *L) {
    join_pord_drain_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_undk(on): UNDK writes the session's undocking behaviours at the admission
 * (session/join/join_world.h). */
static int lua_join_undk(lua_State *L) {
    join_undk_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* DockPathBehaviour travels in an UNDK record independently of the undock switch. */
static int lua_join_dockp(lua_State *L) {
    join_dockp_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* AVDC defaults on. The session learns T from SAVE_AT even when this switch is off. */
static int lua_join_avdc(lua_State *L) {
    join_avdc_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_viewm(on): the published motion of the view blocks rides the package (VIEWM) and the joiner takes
 * it (default on). */
static int lua_join_viewm(lua_State *L) {
    join_viewm_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_spoken(on): the lines that are spoken at T ride the package (SPOKEN) and the joiner's go on by them
 * (default on). */
static int lua_join_spoken(lua_State *L) {
    join_spoken_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_speakers(on): which player each noted speaker's lines belong to rides the package (SPEAKERS) and the joiner
 * takes it (default on). */
static int lua_join_speakers(lua_State *L) {
    join_speakers_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_plans(on): the places of the stations' planned modules ride the package (PLANS) and the joiner takes them
 * (default on). */
static int lua_join_plans(lua_State *L) {
    join_plans_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_sjob(n): SJOB, the session's published steering path jobs at T
 * (session/join/join_world/avoidance.h): 0 off, 1 busy (a save at a T with a pending job declined), 2 release
 * after T (default); 1, -1 refused. */
static int lua_join_sjob(lua_State *L) {
    const double n = p_lua_tonumber(L, 1);
    if (n != 0.0 && n != 1.0 && n != 2.0) {
        p_lua_pushnumber(L, -1);
        return 1;
    }
    join_sjob_on = (int)n;
    p_lua_pushnumber(L, 1);
    return 1;
}
static int lua_join_avdc_at(lua_State *L) {
    const double n = p_lua_tonumber(L, 1);
    const int ok = isfinite(n) && floor(n) == n && n >= 1.0 && n <= 1e9;
    if (ok) {
        join_avdc_at = (uint64_t)n;
        join_cues_worker = (uintptr_t)join_tls_block(); /* join/cues.h: this is the MoveWorker, as in join_arm */
    }
    p_lua_pushnumber(L, ok ? n : -1.0);
    return 1;
}
/* gate.join_ares(on): ARES writes the session's Agent result banks at the admission
 * (session/join/join_world.h). */
static int lua_join_ares(lua_State *L) {
    join_ares_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_attn_set(on): ATTN runs SetAttention where its direct write leaves the per-level state of the
 * load's level, and drops
 * the attention events that posts (session/join/join_world.h join_attn_reconcile). */
static int lua_join_attn_set(lua_State *L) {
    join_attn_set_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_attn_states(on): with attn_set, the saver marks the records whose per-level state agrees on the
 * session and the joiner
 * runs the native change at the admission for each marked object whose state is apart, at any level
 * (attn_states=). */
static int lua_join_attn_states(lua_State *L) {
    join_attn_states_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_attn_leave(on): with attn_set, a level ATTN writes down from 9 or more to less than 9 is made by
 * SetAttention from
 * the load's level, so the class handler releases what level 9 holds (the interior nav helper; attn_leave=).
 * */
static int lua_join_attn_leave(lua_State *L) {
    join_attn_leave_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_attn_arrive(on): with attn_set, a level ATTN writes up from less than 9 to 9 or more is made by
 * SetAttention from
 * the load's level (the compound and the nav helper of level 9; attn_arrive=). */
static int lua_join_attn_arrive(lua_State *L) {
    join_attn_arrive_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_shape_hold(on): session and joiner: every compound refreshed from the poses of T (the session in
 * step T,
 * the joiner at its admission) and held through step T+1 (session/join/join.h). */
static int lua_join_shape_hold(lua_State *L) {
    join_shape_hold_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_shoot_far(on): SHOOT also writes the session's last shot time where the joiner's is far from it
 * (a load's reset). */
static int lua_join_shoot_far(lua_State *L) {
    join_shoot_far_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_hold_fire(on): a joiner's weapons make no shot between its load and its admission (before
 * gate.join_load). */
static int lua_join_hold_fire(lua_State *L) {
    join_hold_fire_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_hold_bullets(on): a joiner's bullets do not move between its load and its admission (before
 * gate.join_load). */
static int lua_join_hold_bullets(lua_State *L) {
    join_hold_bullets_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_keep_stamps(on): a joiner's first-step republication leaves the navigation stamps the session did
 * not write (before gate.join_load). */
static int lua_join_keep_stamps(lua_State *L) {
    join_ks_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_body_make(on): the IDs of the physics bodies a joiner lacks at its admission take its view list
 * when X4 makes them (before gate.join_load). */
static int lua_join_body_make(lua_State *L) {
    join_body_make_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_grav_dead(on): a joiner's radar lists keep the session's destroyed contacts until the next scan
 * (before gate.join_load). */
static int lua_join_grav_dead(lua_State *L) {
    join_grav_dead_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_mute_load_npcs(on): a joiner's MD does not hear event_npc_created between its load and its
 * admission. */
static int lua_join_mute_load_npcs(lua_State *L) {
    join_mute_load_npcs_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_mute_mod_load(on): the scripts of the session's mods do not hear that a game was loaded while a
 * joiner loads. */
static int lua_join_mute_mod_load(lua_State *L) {
    script_rng_load.on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_cue_ids(on): a joiner's loaded MD cue instances take the IDs their save names (before
 * gate.join_load). */
static int lua_join_cue_ids(lua_State *L) {
    join_cue_ids_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_bootev_session(on): the boot hold's kept events go back only where the session's EVQT names their
 * source and class. */
static int lua_join_bootev_session(lua_State *L) {
    join_bootev_session_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_hold_all_events(on): the boot hold keeps due events of every class (with the session filter:
 * session/join/join.h). */
static int lua_join_hold_all_events(lua_State *L) {
    join_bootev_all = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_collide_busy(on): the saver declines a save with a collision at T as busy (CBUSY,
 * session/join/join/path_orders.h). */
static int lua_join_collide_busy(lua_State *L) {
    join_collide_busy_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_storage_ticks(on): ANIT restores a mapped ship storage or retrieval tick on an empty bay
 * (session/join/join_world/admit/anit.h; needs join_anit and join_ids). */
static int lua_join_storage_ticks(lua_State *L) {
    join_storage_ticks_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_fence_ticks(on): ANIT restores a verified first fence tick before later ticks without listeners
 * on an empty bay (session/join/join_world/admit/anit.h; needs join_anit). */
static int lua_join_fence_ticks(lua_State *L) {
    join_fence_ticks_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_anit(on): the session's pending animation ticks and their listeners at the admission
 * (session/join/join_world.h ANIT). */
static int lua_join_anit(lua_State *L) {
    join_anit_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_mpp_admit(on): the admission restores the missions-per-player table (session/join/join.h
 * join_admit_mpp; default on). */
static int lua_join_mpp_admit(lua_State *L) {
    join_mpp_admit_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* The rebuilt player and computer take their session attention at T+1 by default. */
static int lua_join_pk_attn(lua_State *L) {
    pjoin_pk_attn_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_gravn_extra(on): GRAVN keeps the joiner's extra zone groups in the neighbour lists it writes. */
static int lua_join_gravn_extra(lua_State *L) {
    join_gravn_extra_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_shgr(on): a joiner takes the session's containers' shield recharge groups (SHGR). */
static int lua_join_shgr(lua_State *L) {
    join_shgr_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_bnds(on): a joiner takes the session's stations' bounding structs (BNDS). */
static int lua_join_bnds(lua_State *L) {
    join_bnds_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_omgs(on): a joiner takes the session's steering ships' OmegaSwitched controllers (OMGS). */
static int lua_join_omgs(lua_State *L) {
    join_omgs_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_rcnt(on): a joiner compares the created objects' reference counts with the session's (RCNT). */
static int lua_join_rcnt(lua_State *L) {
    join_rcnt_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_pend(on): a joiner takes the session's pending view cache flags (PEND;
 * session/join/join_world.h). */
static int lua_join_pend(lua_State *L) {
    join_pend_on = p_lua_tonumber(L, 1) != 0.0;
    p_lua_pushnumber(L, 1);
    return 1;
}
/* gate.join_viewf_bits(mask): the bits of the session's VIEWF flag words a joiner takes
 * (session/join/join_world.h; 0 off); 1 or 0 refused. */
static int lua_join_viewf_bits(lua_State *L) {
    const double m = p_lua_tonumber(L, 1);
    const int ok = isfinite(m) && m >= 0 && m <= 4294967295.0 && floor(m) == m;
    if (ok) {
        join_viewf_bits = (uint32_t)m;
    }
    p_lua_pushnumber(L, ok ? 1 : 0);
    return 1;
}
/* gate.join_view_skip(mask): view-bank writes a joiner's admission leaves out (session/join/join_world.h;
 * diagnostic). */
static int lua_join_view_skip(lua_State *L) {
    const double m = p_lua_tonumber(L, 1);
    const int ok = isfinite(m) && m >= 0 && m <= 15 && floor(m) == m;
    if (ok) {
        join_view_skip = (unsigned)m;
    }
    p_lua_pushnumber(L, ok ? 1 : 0);
    return 1;
}
/* gate.join_watch_span(n): the JOIN_WATCH rows after each step T+1 .. T+n (2 .. 600; default 2); n, 0
 * refused. */
static int lua_join_watch_span(lua_State *L) {
    const double n = p_lua_tonumber(L, 1);
    const int ok = isfinite(n) && floor(n) == n && n >= 2.0 && n <= (double)JOIN_WATCH_SPAN_MAX;
    if (ok) {
        join_watch_span = (uint32_t)n;
    }
    p_lua_pushnumber(L, ok ? n : 0.0);
    return 1;
}
/* gate.join_watch(id): one more watched object (16 hex digits, a portable ID) for the JOIN_WATCH rows; its
 * place, 0 refused. */
static int lua_join_watch(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    uint64_t id = 0;
    int ok = text && length == 16;
    for (size_t i = 0; ok && i < 16; i++) {
        const char c = text[i];
        unsigned v = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                     : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                            : 16u;
        if (v > 15u) {
            ok = 0;
        } else {
            id = id << 4 | v;
        }
    }
    p_lua_pushnumber(L, ok ? (double)join_watch_add(id) : 0.0);
    return 1;
}
/* gate.join_refwatch(spec): one JOIN_REFWATCH field, '<portable>:<deref>/<deref>:<offset>:<len>' (hex;
 * session/join/join_world.h); 1, 0 refused. */
static int lua_join_refwatch(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    p_lua_pushnumber(L, text && length < 96u && join_rw_add(text, length) ? 1.0 : 0.0);
    return 1;
}
/* gate.join_refwatch_peek(spec): '<slot>:<reg>:<offset>[*<offset2>]:<len>', the bytes an execution
 * breakpoint's rows copy (session/join/join_world.h); 1, 0 refused. */
static int lua_join_refwatch_peek(lua_State *L) {
    size_t length = 0;
    const char *text = p_lua_tolstring(L, 1, &length);
    p_lua_pushnumber(L, text && join_rw_peek_add(text, length) ? 1.0 : 0.0);
    return 1;
}
/* gate.join_shape_at(T): a session client forgets its fixture shape holders after step T+1 (the SAVE_AT's T);
 * 0: a joiner, after
 * its package's T+1 (native_gate_join_shape_refresh, session/join/join.h); T (0 for a joiner), -1 refused. */
static int lua_join_shape_at(lua_State *L) {
    const double n = p_lua_tonumber(L, 1);
    const int ok = isfinite(n) && floor(n) == n && n >= 0.0 && n <= 1e9;
    if (ok && n == 0.0) {
        join_shape_joiner = 1;
    } else if (ok) {
        join_shape_at = (uint64_t)n;
    }
    p_lua_pushnumber(L, ok ? n : -1.0);
    return 1;
}
/* gate.join_refwatch_at(n): with the watch, the JOIN_REFWATCH fields armed for the hits from step n on (1 ..
 * 100000); n, 0 refused. */
static int lua_join_refwatch_at(lua_State *L) {
    const double n = p_lua_tonumber(L, 1);
    const int ok = isfinite(n) && floor(n) == n && n >= 1.0 && n <= 100000.0;
    if (ok) {
        join_rw_at = (uint64_t)n;
    }
    p_lua_pushnumber(L, ok ? n : 0.0);
    return 1;
}
/* gate.join_refwatch_from(n): a saver arms the JOIN_REFWATCH fields from step n on (snapshot objects by
 * portable ID; 1 .. 100000); n, 0 refused. */
static int lua_join_refwatch_from(lua_State *L) {
    const double n = p_lua_tonumber(L, 1);
    const int ok = isfinite(n) && floor(n) == n && n >= 1.0 && n <= 100000.0;
    if (ok) {
        join_rw_from = (uint64_t)n;
    }
    p_lua_pushnumber(L, ok ? n : 0.0);
    return 1;
}

/* ---- Status and rows ---- */

static int lua_join_status(lua_State *L) {
    char out[8192];
    int n = accept_ui() ? join_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.join_t1_row(i): the steering and spline models after step T+1, both sides (session/join/join_world.h
 * join_t1x). */
static int lua_join_t1_row(lua_State *L) {
    double i = p_lua_tonumber(L, 1);
    const char *row = accept_ui() && isfinite(i) && floor(i) == i && i >= 1 && i <= JOIN_T1X
                              ? join_t1x_row((unsigned)i)
                              : NULL;
    if (row) {
        p_lua_pushlstring(L, row, strlen(row));
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_join_unpaired(lua_State *L) {
    double i = p_lua_tonumber(L, 1);
    const char *row = accept_ui() && isfinite(i) && floor(i) == i && i >= 1 && i <= JOIN_ROWS
                              ? join_unpaired_row((unsigned)i)
                              : NULL;
    if (row) {
        p_lua_pushlstring(L, row, strlen(row));
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

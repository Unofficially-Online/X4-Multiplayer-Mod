/* Join part: the package's load, the probe's Lua state, own and handover.
 * Included by session/join/join.h only. */

/* ---- The package's load ---- */

/* gate.join_load(package, sha, mode): verify and keep the package, before the load request. */
static int join_load(const char *path, const char *sha_hex, int mode) {
    if (!stats.active || !accept_ui() || !boot_mode || boot_phase || stats.issued || join_rx.loaded ||
        !world_identity_installed || wire_version != 3 || peer_on() || wcg.armed) {
        return join_fail_rx(JOIN_WHY_NOT_ARMED, "phase");
    }
    WCHAR wide[MAX_PATH];
    unsigned char *data = NULL;
    size_t size = 0;
    const char *why = "read";
    if (!path || !sha_hex || !valid_hex(sha_hex, 64) || !join_wide(path, wide, MAX_PATH) ||
        !join_file_read(wide, &data, &size)) {
        return join_fail_rx(JOIN_WHY_FILE_MISSING, "package_read");
    }
    unsigned char sha[32];
    char hex[65];
    lockstep_sha256(data, size, sha);
    hex32(sha, hex);
    if (strcmp(hex, sha_hex)) {
        free(data);
        return join_fail_rx(JOIN_WHY_MISMATCH, "package_sha_announced");
    }
    join_tables t;
    int ok = join_package_parse(data, size, &t, &why);
    free(data);
    if (!ok) {
        join_tables_free(&t);
        return join_fail_rx(JOIN_WHY_MISMATCH, why);
    }
    /* The dynamic step rate (core/tick_rate.h): the package holds the rate of step T, any rate of this
     * client's range. Protocol-5 adaptive packages carry JOIN_SEC_ADAPT and match adapt_kmax instead of fixed
     * wire_lookahead. */
    const int join_rate_ok =
            t.gate.tick_hz == gate_tick_hz || (trate_armed && gate_tick_hz_valid(t.gate.tick_hz) &&
                                               t.gate.tick_hz >= trate_min && t.gate.tick_hz <= trate_max);
    int join_window_ok = 0;
#ifdef LOCKSTEP_ADAPTIVE
    if (wire_adaptive) {
        join_window_ok = t.nadapt == 1 && t.adapt[0].protocol_version == 5u && t.adapt[0].kmax == adapt_kmax &&
                         t.adapt[0].lag >= 1u && t.adapt[0].lag <= adapt_kmax + 1u;
    } else {
        join_window_ok = !(t.nadapt == 1 && t.adapt[0].protocol_version == 5u) &&
                         t.gate.lookahead == wire_lookahead;
    }
#else
    join_window_ok = !(t.nadapt == 1 && t.adapt[0].protocol_version == 5u) &&
                     t.gate.lookahead == wire_lookahead;
#endif
    if (t.gate.clients != wire_clients || !join_window_ok || !join_rate_ok ||
        t.gate.wire_version != wire_version) {
        join_tables_free(&t);
        return join_fail_rx(JOIN_WHY_MISMATCH, "session_shape");
    }
    if ((t.flags & 1u) && mode == JOIN_STRICT) {
        join_tables_free(&t);
        return join_fail_rx(JOIN_WHY_UNSUPPORTED, "diagnostic_package");
    }
    if (join_version_refused(&t, mode)) {
        const char *old = join_version_name(t.version);
        join_tables_free(&t);
        return join_fail_rx(JOIN_WHY_MISMATCH, old);
    }
    if (!join_pins_pristine()) {
        join_tables_free(&t);
        char why[48];
        snprintf(why, sizeof(why), "pins:%s", join_pins_why);
        return join_fail_rx(JOIN_WHY_CAPTURE, why);
    }
    {
        char refused[64];
        if (join_config_refused(&t, refused, sizeof(refused))) {
            join_tables_free(&t);
            return join_fail_rx(JOIN_WHY_MISMATCH, refused);
        }
    }
    if (trate_armed) { /* the session's rate at T, then any entry the permits carry */
        if (t.gate.tick_hz != gate_tick_hz) {
            if (dt_installed && !trate_dt_write(t.gate.tick_hz)) {
                join_tables_free(&t);
                return join_fail_rx(JOIN_WHY_CAPTURE, "tick_rate");
            }
            gate_tick_hz = t.gate.tick_hz;
        }
        if (t.nadapt == 1 && (t.adapt[0].flags & JOIN_ADAPT_FLAG_TRATE_ARMED)) {
            if (!trate_join_adopt(t.adapt[0].tick_rate_epoch, t.adapt[0].tick_rate_start, t.gate.tick_hz,
                                  (t.adapt[0].flags & JOIN_ADAPT_FLAG_TRATE_PENDING) != 0)) {
                join_tables_free(&t);
                return join_fail_rx(JOIN_WHY_MISMATCH, "tick_rate_epoch");
            }
        } else {
            trate_fresh = 1;
        }
    }
    join_rx.t = t;
    join_rx.mode = mode;
    join_rx.handover = UINT64_MAX;
    if (!join_idmap_build()) {
        join_tables_free(&join_rx.t);
        return join_fail_rx(JOIN_WHY_MISMATCH, "idmap");
    }
    if (join_rx.t.version >= 13 && !join_jobinit_install()) {
        join_tables_free(&join_rx.t);
        return join_fail_rx(JOIN_WHY_CAPTURE, "jobinit_site");
    }
    if (join_rx.t.version >= 13 && join_bootev_on) {
        join_bootev_classes();
    }
    if (join_rx.t.version >= 13 && join_bootev_on && (join_bootev_nclasses || join_bootev_all) &&
        !join_bootev_install()) {
        join_jobinit_restore();
        join_tables_free(&join_rx.t);
        return join_fail_rx(JOIN_WHY_CAPTURE, "bootev_site");
    }
    if (join_rx.t.version >= 13 &&
        join_precise_on) { /* the join save's full-precision numbers, read exactly by the load */
        if (!join_parse_install()) {
            join_bootev_restore();
            join_jobinit_restore();
            join_tables_free(&join_rx.t);
            return join_fail_rx(JOIN_WHY_CAPTURE, "parse_site");
        }
        InterlockedExchange(&join_parse_on, 1);
    }
    /* Recycling: a package with RRCS needs this client's recycling armed and the saved objects at the
     * session's IDs; recycling armed needs RRCS. Its blocks are appended before the load
     * (join_ids_arm). */
    join_ids_recycle_blocks = 0;
    if (join_rx.t.nrrcs || rrc->on) {
        size_t n = 0;
        uint32_t blocks = 0, high = 0;
        const unsigned char *bytes = join_rx.t.nrrcs ? join_rrcs_bytes(&join_rx.t, &n) : NULL;
        if (!bytes || !rrc->on || !join_ids_on || !rrc_join_peek(bytes, n, &blocks, &high)) {
            InterlockedExchange(&join_parse_on, 0);
            join_parse_restore();
            join_bootev_restore();
            join_jobinit_restore();
            join_tables_free(&join_rx.t);
            return join_fail_rx(JOIN_WHY_MISMATCH, "ids:recycle");
        }
        join_ids_recycle_blocks = blocks;
    }
    if (join_ids_on && (join_rx.t.version < 13 || !join_rx.t.gate.rid_next ||
                        !join_ids_arm(join_rx.t.gate.rid_next))) { /* the session's IDs */
        char why[40];
        snprintf(why, sizeof(why), "ids:%s", join_ids_stage);
        InterlockedExchange(&join_parse_on, 0);
        join_parse_restore();
        join_bootev_restore();
        join_jobinit_restore();
        join_tables_free(&join_rx.t);
        return join_fail_rx(JOIN_WHY_CAPTURE, why);
    }
    if (join_watch.n) {
        join_rw_load_prepare(&join_rx.t); /* diagnostic: JOIN_REFWATCH in the load */
    }
    if (join_mute_load_npcs_on) {
        InterlockedExchange(&script_rng_mute_keyword, JOIN_NPC_CREATED_KEYWORD);
    }
    if (script_rng_load.on) {
        script_rng_load.deaf = mpp_mod_load_deaf;
    }
    if (join_hold_fire_on) {
        InterlockedExchange(&wfire_hold, 1);
    }
    if (join_hold_bullets_on) {
        InterlockedExchange(&bullet_hold, 1);
    }
    join_load_hold(); /* no region steps and no highway puts up signs in the load */
    join_sref_load_begin(
            &join_rx.t); /* the load's script positions and rotations take the session's bits (SREF) */
    /* What it loads keeps the save's numbers: the first where no sector has an owner, else orders, trades and build tasks. */
    x4own_join_arm(join_rx.t.gate.flags);
    x4sown_filed_arm();
    join_rx.loaded = 1;
    return 1;
}

#ifndef X4MP_RUST_JOIN /* the rest of the part's C; Rust: src/native/rust/engine (join_load: both builds) */
/* ---- The saver's Lua state, the permits' stand-in, the handover ---- */

/* gate.join_lua(T, text) in frame T on an armed saver: the probe's providers' state, written with the
 * package. */
static int join_lua_put(uint64_t tick, const char *text, size_t length) {
    if (!accept_ui() || join_cap.state != JOIN_ARMED || tick != join_cap.tick || stats.issued != tick ||
        !text || length > (1u << 20)) {
        return 0;
    }
    uint32_t lines = 0;
    for (size_t i = 0; i < length; i++) {
        if (text[i] == '\n') {
            ++lines;
        } else if (text[i] < 32 || text[i] > 126) {
            return 0;
        }
    }
    int close = length && text[length - 1] != '\n';
    char *copy = malloc(length + 2);
    if (!copy) {
        return 0;
    }
    memcpy(copy, text, length);
    if (close) {
        copy[length++] = '\n';
    }
    free(join_cap.lua);
    join_cap.lua = copy;
    join_cap.lua_len = length;
    join_cap.nlua = lines + (uint32_t)close;
    return 1;
}
/* The joiner's own proposal is not in permits sealed before its handover tick (the relay's stand-in is). */
static const char *join_own(uint64_t source, const char *proposal) {
    return join_rx.based && source < join_rx.handover ? gate_proposal_any : proposal;
}
static int join_unsealed_ok(uint64_t source) {
    return join_rx.based && source < join_rx.handover;
}
static int join_handover(uint64_t tick) {
    if (!join_rx.based || tick <= join_rx.t.gate.tick || join_rx.handover != UINT64_MAX) {
        return 0;
    }
    join_rx.handover = tick;
    noct_join_replay_until = tick;
    return 1;
}
#endif /* X4MP_RUST_JOIN */

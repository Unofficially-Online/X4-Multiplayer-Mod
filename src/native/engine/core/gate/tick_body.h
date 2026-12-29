/* Gate, part: the frame hook: gate_tick_body (the checks, the boot's phases, the completed step, the
 * report, the wait for the permit) and gate_tick. */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (frames_tick, checks_tick) */
/* The step's report, the wire text byte for byte: NGSTATE|5 (adaptive), |4 (lookahead), |3 (blobs) or |2;
 * snprintf's length (cut at capacity). */
static int gate_report_text(char *packet, size_t capacity) {
    uint64_t gamebits, realbits;
    memcpy(&gamebits, &stats.game, 8);
    memcpy(&realbits, &stats.real, 8);
    return wire_adaptive
                   ? snprintf(packet, capacity, "NGSTATE|5|%s|%u|%llu|%016llx|%016llx|%s|%u|%u|%s", secret,
                              stats.slot, (unsigned long long)stats.completed, (unsigned long long)gamebits,
                              (unsigned long long)realbits, digest, wire_clients, adapt_epoch, blob_proposal)
           : wire_lookahead ? snprintf(packet, capacity, "NGSTATE|4|%s|%u|%llu|%016llx|%016llx|%s|%u|%u|%s",
                                       secret, stats.slot, (unsigned long long)stats.completed,
                                       (unsigned long long)gamebits, (unsigned long long)realbits, digest,
                                       wire_clients, wire_lookahead, blob_proposal)
           : wire_version == 3
                   ? snprintf(packet, capacity, "NGSTATE|3|%s|%u|%llu|%016llx|%016llx|%s|%u|%s", secret,
                              stats.slot, (unsigned long long)stats.completed, (unsigned long long)gamebits,
                              (unsigned long long)realbits, digest, wire_clients, blob_proposal)
                   : snprintf(packet, capacity, "NGSTATE|2|%s|%u|%llu|%016llx|%016llx|%s|%s", secret,
                              stats.slot, (unsigned long long)stats.completed, (unsigned long long)gamebits,
                              (unsigned long long)realbits, digest, proposal);
}
/* The relay's answers to this report, the wire texts byte for byte: the permit of the next step
 * (NGGO) and the stop (NGSTOP); each buffer 128 bytes. */
static void gate_reply_texts(char *permit, char *stop) {
    snprintf(permit, 128, "NGGO|%u|%s|%u|%llu", wire_version, secret, stats.slot,
             (unsigned long long)(stats.completed + 1));
    snprintf(stop, 128, "NGSTOP|%u|%s|%u|%llu", wire_version, secret, stats.slot,
             (unsigned long long)stats.completed);
}
/* One main-thread frame: the checks, the boot's phases, the completed step's work, the report, the wait
 * for the permit, then the step. Any failure stops the gate, and X4's frame runs once without it. */
static void gate_tick_body(void *frame, unsigned char loading) {
    tick_fn original = (tick_fn)(X4P(TICK_RVA));
    if (!stats.active) {
        gate_original_once(original, frame, loading);
        return;
    }
    if (leave_due()) {
        finish(LEAVE_STOP_REASON);
        gate_original_once(original, frame, loading);
        return;
    } /* X4 ends the game: before anything touches its world */
    LARGE_INTEGER ft_entry, ft_mark;
    QueryPerformanceCounter(&ft_entry);
    chome_tick(); /* core/cpu_home.h */
    /* Measurement only (native_gate_overhead_off): the modules' per-tick checks on every Nth tick. */
    const int stride_due =
            gate_check_stride == 1 || (gate_check_stride && stats.issued % gate_check_stride == 0);
    /* Cut 4 (check_split.h, X4MP_CHECK_STRIDE): off its turn a step runs only the blocks' working rows. */
    const int split_full = !stride_due || check_split_open(stats.issued);
    const int checks_due = stride_due && split_full, checks_work = stride_due && !split_full;
    ++gate_check_calls;
    pin_stride_close(); /* a frame that left the checks early (a deferred stop) */
    if (checks_due) {
        pin_stride_open(); /* cut 3 (pins.h): the pins in turns, the failure flags every frame */
        if (radar_installed && radar_failures) {
            finish(60);
            gate_original_once(original, frame, loading);
            return;
        }
        if (gravidar_installed && gravidar_failures) {
            finish(62);
            gate_original_once(original, frame, loading);
            return;
        }
        if (gravidar_key_failures || gravidar_time_failures) {
            finish(83);
            gate_original_once(original, frame, loading);
            return;
        }
        if ((interrupt_installed || interrupt_event_installed) && interrupt_failures) {
            finish(68);
            gate_original_once(original, frame, loading);
            return;
        }
        if (script_rng_armed && script_rng_failures) {
            finish(82);
            gate_original_once(original, frame, loading);
            return;
        }
        if ((md_timed_armed && md_timed_failures) || (boot_hold_armed && boot_hold_failures)) {
            finish(86);
            gate_original_once(original, frame, loading);
            return;
        }
        if (md_resume_armed && md_resume_failures) {
            finish(87);
            gate_original_once(original, frame, loading);
            return;
        }
        if (find_order_armed && find_order_failures) {
            finish(92);
            gate_original_once(original, frame, loading);
            return;
        }
        if (region_rng_armed && region_rng_failures) {
            finish(93);
            gate_original_once(original, frame, loading);
            return;
        }
        if (gdl_armed && gdl_failures) {
            finish(GDL_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (spawn_rng_armed && spawn_rng_failures) {
            finish(SPAWN_RNG_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ai_wait_armed && ai_wait_failures) {
            finish(88);
            gate_original_once(original, frame, loading);
            return;
        }
        if (speech_time_armed && speech_time_failures) {
            finish(SPEECH_TIME_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ai_seeded && ai_failures) {
            finish(30);
            gate_original_once(original, frame, loading);
            return;
        }
        if (agent_seeded && agent_failures) {
            finish(32);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ship_seeded && ship_failures) {
            finish(34);
            gate_original_once(original, frame, loading);
            return;
        }
        if (weapon_seeded && weapon_failures) {
            finish(38);
            gate_original_once(original, frame, loading);
            return;
        }
        if (params_installed && params_trace_failures) {
            finish(40);
            gate_original_once(original, frame, loading);
            return;
        }
        if (nav_installed && nav_failures) {
            finish(42);
            gate_original_once(original, frame, loading);
            return;
        }
        if (velocity_installed && velocity_failures) {
            finish(44);
            gate_original_once(original, frame, loading);
            return;
        }
        if (shape_installed && shape_failures) {
            finish(46);
            gate_original_once(original, frame, loading);
            return;
        }
        if (bullet_installed && bullet_failures) {
            finish(48);
            gate_original_once(original, frame, loading);
            return;
        }
        if (death_installed && death_failures) {
            finish(50);
            gate_original_once(original, frame, loading);
            return;
        }
        if (attention_installed && attention_failures) {
            finish(54);
            gate_original_once(original, frame, loading);
            return;
        }
        if (flight_installed && flight_failures) {
            finish(55);
            gate_original_once(original, frame, loading);
            return;
        }
        if (spline_installed && spline_failures) {
            finish(58);
            gate_original_once(original, frame, loading);
            return;
        }
        if (path_det_mask && path_det_failures) {
            finish(79);
            gate_original_once(original, frame, loading);
            return;
        }
        if (travel_installed && travel_failures) {
            finish(85);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ppar_installed && !ppar_check()) {
            finish(PPAR_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (tsnap_installed && tsnap_failures) {
            finish(89);
            gate_original_once(original, frame, loading);
            return;
        }
        /* Found outside the pass, out of sync and a world-state mismatch: held, the tick runs. */
        if (pilot_armed && pilot_failures && !pilot_split_held()) {
            if (!pslot_stop_deferred()) {
                finish(pilot_stop_reason());
            }
            gate_original_once(original, frame, loading);
            return;
        }
        if (event_order_armed && event_order_failures) {
            finish(80);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ai_sched_armed && ai_sched_failures) {
            finish(84);
            gate_original_once(original, frame, loading);
            return;
        }
        if (render_rng_installed && !render_rng_check()) {
            finish(90);
            gate_original_once(original, frame, loading);
            return;
        }
        if (bullet_cadence_installed && !bullet_cadence_check()) {
            finish(94);
            gate_original_once(original, frame, loading);
            return;
        }
        if (speak_timer_installed && !speak_timer_check()) {
            finish(SPEAK_TIMER_STOP);
            gate_original_once(original, frame, loading);
            return;
        }
        if (sclock_armed && !sclock_tick()) {
            finish(SCLOCK_STOP);
            gate_original_once(original, frame, loading);
            return;
        }
        if (nav_cadence_installed && !nav_cadence_check()) {
            finish(95);
            gate_original_once(original, frame, loading);
            return;
        }
        if (nav_player_installed && !nav_player_check()) {
            finish(95);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ss_installed && !ss_check()) {
            finish(SS_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (pt_installed && !pt_check()) {
            finish(PT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (hzc_installed && !hzc_check()) {
            finish(HZC_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (seta_armed && !seta_check()) {
            finish(SETA_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (park_armed && !park_check()) {
            finish(PARK_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (wr_installed && !wr_check()) {
            finish(WR_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (iorder_installed && !iorder_check()) {
            finish(IORDER_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (uhf.installed && !uhf_check()) {
            finish(UHF_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (sinit_armed && !sinit_check()) {
            finish(SINIT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (mspec_installed && !mspec_intact()) {
            finish(MSPEC_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (laud_installed && !laud_check()) {
            finish(LAUD_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        laud_frame(); /* this client's own slot 2..N: its space music when it changed */
        if (fpcb_installed && !fpcb_intact()) {
            finish(FPCB_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (fpcs.installed && !fpcs_intact()) {
            finish(FPCS_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (fpcs.installed && GetCurrentThreadId() == ui_thread) {
            fpcx_cut_guard();
        }
        if (tlook_installed && !tlook_intact()) {
            finish(TLOOK_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (hown_installed && !hown_intact()) {
            finish(HOWN_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (hown_installed && GetCurrentThreadId() == ui_thread) {
            hown_judge_refresh();
            hown_sweep(); /* another slot's head off this client's camera (presentation/render/head_own.h) */
        }
        if (corient_installed && !corient_check()) {
            finish(CORIENT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (psnd_installed() && !psnd_check()) {
            finish(PSND_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (psctx_armed_any() && !psctx_check()) {
            finish(PSCTX_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ptran_installed && !ptran_check()) {
            finish(PTRAN_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (tz_installed && (check_turn(CHECK_TURN_TZ) || tz_failures) && !tz_check()) {
            finish(TZ_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (gwide_active && !gwide_check()) {
            finish(GWIDE_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (view_installed && (check_turn(CHECK_TURN_VIEW) || view_failures) && !view_check()) {
            finish(97);
            gate_original_once(original, frame, loading);
            return;
        }
        if (mt_installed && (check_turn(CHECK_TURN_MT) || mt_failures) && !mt_check()) {
            finish(MT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (rc_installed && (check_turn(CHECK_TURN_RC) || rc_failures) && !rc_check()) {
            finish(rc_stop_reason());
            gate_original_once(original, frame, loading);
            return;
        }
        if (wfire_installed && !wfire_check()) {
            finish(WFIRE_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        brk_tick(); /* determinism/random/breakup_rng.h: installs at the first admitted step */
        if (erng_installed && !erng_check()) {
            finish(ERNG_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (brng_installed && !brng_check()) {
            finish(BRNG_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (hwp_installed && !hwp_check()) {
            finish(HWP_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (dks_installed && !dks_check()) {
            finish(DKS_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ptrv_installed && !ptrv_check()) {
            finish(PTRV_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (sbody_installed && !sbody_check()) {
            finish(SBODY_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (gsw_installed && !gsw_check()) {
            finish(GSW_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (tast_installed && !tast_check()) {
            finish(TAST_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (tboot_installed && !tboot_check()) {
            finish(TBOOT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (hudw_installed && !hudw_check()) {
            finish(HUDW_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (pbomb_installed && !pbomb_check()) {
            finish(PBOMB_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (animc_installed && !animc_check()) {
            finish(ANIMC_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (pcov_installed && !pcov_check()) {
            finish(PCOV_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ul_installed && !ul_check()) {
            finish(UL_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ux_installed && !ux_check()) {
            finish(UX_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (udv_installed && !udv_check()) {
            finish(UDV_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
    } else if (checks_work) { /* cut 4: the block's working rows, in its order */
        if (sclock_armed && !sclock_tick()) {
            finish(SCLOCK_STOP);
            gate_original_once(original, frame, loading);
            return;
        }
        laud_frame();
        if (fpcs.installed && GetCurrentThreadId() == ui_thread) {
            fpcx_cut_guard();
        }
        if (hown_installed && GetCurrentThreadId() == ui_thread) {
            hown_judge_refresh();
            hown_sweep();
        }
        brk_tick();
    }
    if (checks_due) {
        if (pmath_installed && !pmath_check()) {
            finish(PMATH_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (nrw_installed && !nrw_check()) {
            finish(NRW_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (scw_installed && !scw_check()) {
            finish(SCW_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (navs_installed && !navs_check()) {
            finish(NAVS_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (xrcp_installed && (check_turn(CHECK_TURN_XRCP) || xrcp_failures) && !xrcp_check()) {
            finish(XRCP_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (fpenv_installed && !fpenv_tick(stats.issued)) {
            finish(FPENV_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (pdec_installed && !pdec_check()) {
            finish(PDEC_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (pbud_installed && !pbud_check()) {
            finish(PBUD_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        scf_check(); /* no stop: a changed entry only ends the flags' use (failures=) */
        phyc_check(); /* determinism/physics/physics_calls.h */
        dring_check(); /* A changed site ends the observations there. */
        tsig_check(); /* no stop either: nothing simulated depends on these calls */
        rwalk_check(); /* nor here: whoever walks, the radar finds the same */
        txf_check(); /* nor here: the picture alone */
        arng_check();
        if (cache_prefetch_stop_due()) {
            finish(CACHE_PREFETCH_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (holo_steponly_stop_due()) {
            finish(HOLO_STEPONLY_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (pose_local_stop_due()) {
            finish(POSE_LOCAL_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ptf_installed && !ptf_check()) {
            finish(PTF_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (bpose_installed && !bpose_check()) {
            finish(BPOSE_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ll_installed && !ll_check()) {
            finish(LL_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (oc_installed && (check_turn(CHECK_TURN_OC) || oc_failures) && !oc_check()) {
            finish(OC_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (po_installed && !po_check()) {
            finish(PO_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ma_installed && !ma_check()) {
            finish(MA_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (eco_installed && !eco_check()) {
            finish(ECO_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (fr_installed && !fr_check()) {
            finish(FR_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (lstr_installed && !lstr_check()) {
            finish(LSTR_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (lkey_installed && !lkey_check()) {
            finish(LKEY_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (slotw.installed && !slotw_check()) {
            finish(SLOTW_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (event_rng_armed &&
            !event_rng_check(event_order_installed && event_order_armed && !event_order_failures)) {
            finish(EVENT_RNG_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ptrace_installed && !ptrace_check()) {
            finish(PTRACE_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (sorder_installed && (check_turn(CHECK_TURN_SORDER) || sorder_failures || sorder_cur.pending) &&
            !sorder_check()) {
            finish(SORDER_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (cplay_installed && !cplay_check()) {
            finish(CPLAY_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (cplay_installed) {
            cplay_keep_frame(stats.issued); /* native_gate_character_keep: loaded assets kept resident */
        }
        /* native_gate_area_jobs_defer: the area jobs due now posted, in request order. */
        if ((areaj_defer_on || areaj_in_flight()) && !areaj_release(stats.issued, AREAJ_JOIN_MS)) {
            finish(AREAJ_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (animld_installed && !animld_check()) {
            finish(ANIMLD_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (prng_installed && !prng_check()) {
            finish(PRNG_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (noct_installed && (check_turn(CHECK_TURN_NOCT) || noct_failures) && !noct_check()) {
            finish(NOCT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (nmesh_installed && (check_turn(CHECK_TURN_NMESH) || nmesh_failures) && !nmesh_check()) {
            finish(NMESH_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!predict_check_live()) {
            finish(PREDICT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!rdisp_check()) {
            finish(RDISP_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!rradar_check()) {
            finish(RRADAR_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!rshot_check()) {
            finish(RSHOT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!rfoot_check()) {
            finish(RFOOT_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!rmid_tick_check()) {
            finish(RMID_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!opred_check_live()) {
            finish(OPRED_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!hitn_check()) {
            finish(HITN_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!pfire_check()) {
            finish(PFIRE_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!patk_check()) {
            finish(PATK_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        pin_stride_close();
    } else if (checks_work) { /* cut 4: the block's working rows, in its order */
        if (fpenv_installed && !fpenv_tick(stats.issued)) {
            finish(FPENV_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        scf_check();
        phyc_check();
        dring_check();
        tsig_check();
        rwalk_check();
        txf_check();
        arng_check();
        if (cplay_installed) {
            cplay_keep_frame(stats.issued);
        }
        if ((areaj_defer_on || areaj_in_flight()) && !areaj_release(stats.issued, AREAJ_JOIN_MS)) {
            finish(AREAJ_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
    }
    check_split_close();
    DWORD thread = GetCurrentThreadId();
    if (!main_thread) {
        main_thread = thread;
    }
    void *table = *(void **)(X4P(TABLE_RVA));
    if (world_identity_installed && world_identity_failures) {
        finish(72);
        gate_original_once(original, frame, loading);
        return;
    }
    if (created_armed && created_failures) {
        finish(CREATED_STOP_REASON);
        gate_original_once(original, frame, loading);
        return;
    }
    if (snapshot_configured &&
        (snapshot_failures || (stats.issued >= join_tick_base() + 4 && snapshot_enrolled != 12))) {
        finish(74);
        gate_original_once(original, frame, loading);
        return;
    }
    if (boot_mode && boot_phase < 3) {
        join_boot_frame(); /* hot join: the joiner's job engine stays off until its admission */
        ULONGLONG boot_timeout = boot_limit_ms();
        if (thread != main_thread || GetTickCount64() - boot_started > boot_timeout) {
            finish(26);
            gate_original_once(original, frame, loading);
            return;
        }
        boot_phase = boot_next(boot_phase, loading || (table && *(int *)((unsigned char *)table + 0x130)));
        if (boot_phase < 3) {
            /* Zero the idle Gravidar round-robin cursor before the load pass. */
            if (ai_sched_armed && !ai_sched_boot(boot_phase)) {
                InterlockedIncrement64(&ai_sched_failures);
                finish(84);
            }
            gate_original_once(original, frame, loading);
            return;
        }
        if (ai_sched_armed && !ai_sched_release()) {
            InterlockedIncrement64(&ai_sched_failures);
            finish(84);
            gate_original_once(original, frame, loading);
            return;
        }
        world_identity_seal(); /* Imports are over: lookups go lock-free. */
        /* Later creations get created identities; with native_gate_created_load the load's too, here. */
        if (!created_begin()) {
            finish(CREATED_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (!rid_seal()) {
            finish(RID_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        if (gravidar_time_sync && !gravidar_boot_drain()) {
            InterlockedIncrement64(&gravidar_time_failures);
            finish(83);
            gate_original_once(original, frame, loading);
            return;
        }
        if (ai_sched_armed && !ai_sched_admit()) {
            InterlockedIncrement64(&ai_sched_failures);
            finish(84);
            gate_original_once(original, frame, loading);
            return;
        }
        if (boot_hold_armed && !boot_hold_admit()) {
            InterlockedIncrement64(&boot_hold_failures);
            finish(86);
            gate_original_once(original, frame, loading);
            return;
        }
        /* Gravidar idle after the boot drain: active units back to their constructor times. */
        if (gdl_armed && !gdl_admit()) {
            InterlockedIncrement64(&gdl_failures);
            finish(GDL_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        join_jobs_once(); /* a job's ship that waits at its shipyard stands on one list on every PC */
        /* Hot join: a joiner's world gets the session's side table and gate state; ticks count on. */
        if (!join_admit_as_move_worker()) {
            finish(JOIN_STOP_REASON);
            gate_original_once(original, frame, loading);
            return;
        }
        (void)hitn_forget(); /* the load's last frames named shots, on each client others */
    }
    if (thread != main_thread || loading || !table || *(int *)((unsigned char *)table + 0x130)) {
        finish(2);
        gate_original_once(original, frame, loading);
        return;
    }
    /* Every step, or in turns (owned_turns.h); whole at a step whose end saves the world. */
    if (!gate_sites_step_owned(stats.issued,
                               (join_cap.state == JOIN_ARMED && stats.issued >= join_cap.tick) ||
                                       (psave.state == PSAVE_ARMED && stats.issued >= psave.tick))) {
        gate_unowned_detail = gate_sites_unowned();
        finish(3);
        gate_original_once(original, frame, loading);
        return;
    }
    if (snapshot_configured && !snapshot_bound &&
        !snapshot_bind((snapshot_find_fn)(X4P(0xced70)), *(void **)(X4P(0x6cf1500)))) {
        InterlockedIncrement64(&snapshot_failures);
        finish(74);
        gate_original_once(original, frame, loading);
        return;
    }
    {
        LARGE_INTEGER now;
        QueryPerformanceCounter(&now);
        ft_checks = ft_us(ft_entry, now);
        ft_sum_checks += ft_checks;
    }
    if (rf_gap) {
        /* The frame just run was render-only: the step's own work is done, only its admission is left. */
        unsigned reason = rf_after_frame() ? rf_admit(original, frame, loading, rf_reply, sizeof(rf_reply))
                                           : RF_STOP_REASON;
        if (reason == RF_STARTED) {
            return;
        }
        if (!reason && !rf_close_gap()) {
            reason = RF_STOP_REASON;
        }
        if (reason) {
            finish(reason);
            gate_original_once(original, frame, loading);
            return;
        }
        previous_game = stats.game;
        ++stats.issued;
        rf_step_counted();
        gate_step(original, frame, loading, rf_ft_begin);
        return;
    }
    stats.game = *(double *)(X4P(GAME_RVA));
    stats.real = *(double *)(X4P(REAL_RVA));
    if (stats.issued && !join_skip_dt_once()) {
        double error = fabs((stats.game - previous_game) -
                            gate_step_dt()); /* dt * the step's speed (SETA, session/seta.h) */
        if (error > stats.max_dt_error) {
            stats.max_dt_error = error;
        }
        if (error > 1e-8 || (!portable_wire_enabled && stats.report_tick != stats.issued)) {
            finish(4);
            gate_original_once(original, frame, loading);
            return;
        }
    }
    stats.completed = stats.issued;
    /* The frame just run is complete and its MoveWorker joined: resolve its creations. */
    QueryPerformanceCounter(&ft_mark);
    if (!created_frame(stats.completed)) {
        finish(CREATED_STOP_REASON);
        gate_original_once(original, frame, loading);
        return;
    }
    {
        LARGE_INTEGER now;
        QueryPerformanceCounter(&now);
        ft_created = ft_us(ft_mark, now);
        ft_mark = now;
    }
    actor_all_frame(stats.completed); /* fold the frame's all-ship actor RNG tallies */
    /* Mass traffic and region passes: the passes kicked at the end of the frame just run complete here. */
    if (mt_installed && !mt_join_frame(stats.completed, MT_TIMEOUT_MS, loading)) {
        finish(MT_STOP_REASON);
        gate_original_once(original, frame, loading);
        return;
    }
    /* Object nav octrees (native_gate_nav_octree): the frame's builds joined here. */
    if (noct_installed && !noct_join(stats.completed, NOCT_JOIN_MS)) {
        noct_open_builds();
        finish(NOCT_STOP_REASON);
        gate_original_once(original, frame, loading);
        return;
    }
    /* Interior nav helpers (native_gate_nav_mesh): the frame's builds joined here, before the runtime IDs. */
    if (nmesh_installed && !nmesh_join(stats.completed, NMESH_JOIN_MS)) {
        nmesh_open_builds();
        finish(NMESH_STOP_REASON);
        gate_original_once(original, frame, loading);
        return;
    }
    /* Runtime IDs: every thread that allocates in the frame has joined. */
    if (!rid_frame(stats.completed)) {
        finish(RID_STOP_REASON);
        gate_original_once(original, frame, loading);
        return;
    }
    /* The simulation camera's sites, at the first join after its stand-in is set. */
    if (rc_installed && !rc_join_point(stats.completed)) {
        finish(rc_stop_reason());
        gate_original_once(original, frame, loading);
        return;
    }
    areaj_settle(stats.completed); /* what a mining area asked for in this step is there before a save */
    /* Hot join: the join save, side table and package after step T, before its report. Never stops. */
    join_boundary(stats.completed);
    psave_boundary(stats.completed); /* periodic save (native_gate_save_every): never stops */
    {
        LARGE_INTEGER now;
        QueryPerformanceCounter(&now);
        ft_join = ft_us(ft_mark, now);
        ft_mark = now;
    }
    if (portable_needs_rotation() || !portable_native_capture(stats.completed, frame, loading)) {
        finish(74);
        gate_original_once(original, frame, loading);
        return;
    }
    /* Wire crypto covers the protocol 3/4 relay path only; the portable transport is refused. */
    if (wcg.armed && portable_wire_enabled) {
        finish(WCG_STOP_INVALID);
        gate_original_once(original, frame, loading);
        return;
    }
    if (portable_wire_enabled) {
        portable_transport_tick(original, frame, loading);
        return;
    }
    pfresh_seal(stats.completed, blob_proposal); /* the step is over, its report not written yet */
    static char packet[GATE_STATE_MAX], reply[GATE_PERMIT_MAX];
    int length = gate_report_text(packet, sizeof(packet));
    /* gate.wire_crypto: the first frame runs the handshake; every report then carries its signed inputs. */
    if (wcg.armed && length >= 0 && (size_t)length < sizeof(packet)) {
        unsigned reason = wcg_prepare(packet, &length, sizeof(packet));
        if (reason) {
            finish(reason);
            gate_original_once(original, frame, loading);
            return;
        }
    }
    ULONGLONG start = GetTickCount64(), last = 0;
    LARGE_INTEGER ft_begin;
    QueryPerformanceCounter(&ft_begin);
    if (ft_last_end) {
        LARGE_INTEGER prior;
        prior.QuadPart = (LONGLONG)ft_last_end;
        ft_outside = ft_us(prior, ft_begin);
        ft_sum_outside += ft_outside;
    }
    ft_pre = ft_us(ft_entry, ft_begin);
    ft_sum_pre += ft_pre;
    ft_capture = ft_us(ft_mark, ft_begin);
    ft_sum_capture += ft_capture;
    {
        uint64_t reads = read_local_calls;
        ft_reads = reads - ft_reads_last;
        ft_reads_last = reads;
    }
    if (length < 0 || (size_t)length >= sizeof(packet)) {
        finish(56);
    } else if (wire_lookahead || wire_adaptive) {
        /* Protocols 4 and 5: the next permit is often held already. With native_gate_render_fps the time
         * until the step is due fills with render-only frames. */
        unsigned reason = rf_fps ? rf_boundary(original, frame, loading, packet, (size_t)length, reply,
                                               sizeof(reply), ft_begin)
                          : wire_adaptive ? adapt_frame(packet, (size_t)length, reply, sizeof(reply))
                                          : lookahead_frame(packet, (size_t)length, reply, sizeof(reply));
        if (reason == RF_STARTED) {
            return;
        }
        if (!reason && portable_native_configured) {
            portable_native_stage = "nonzero_permit";
            InterlockedIncrement64(&portable_native_failures);
            reason = 56;
        }
        if (reason) {
            finish(reason);
        } else {
            previous_game = stats.game;
            ++stats.issued;
            rf_step_counted();
        }
    } else {
        for (;;) {
            ULONGLONG now = GetTickCount64();
            double drift = fabs(*(double *)(X4P(GAME_RVA)) - stats.game);
            if (drift > stats.wait_game_delta) {
                stats.wait_game_delta = drift;
            }
            if (drift > 0) {
                finish(5);
                break;
            }
            if (closed_window()) {
                finish(6);
                break;
            }
            if (now - start > timeout_ms) {
                finish(7);
                break;
            }
            if (!last || now - last >= 100) {
                gate_wire_send(packet, (size_t)length);
                last = now;
                ++stats.waits;
            }
            swatch_wait();
            int count = gate_wire_recv(reply, (int)sizeof(reply) - 1);
            int recv_error = count < 0 ? WSAGetLastError() : 0;
            swatch_waited();
            if (count < 0) {
                int transient = recv_error == WSAETIMEDOUT || recv_error == WSAEWOULDBLOCK ||
                                recv_error == WSAEINTR || recv_error == WSA_IO_PENDING ||
                                recv_error == WSAEMSGSIZE ||
                                recv_error == WSAENETDOWN || recv_error == WSAENETUNREACH ||
                                recv_error == WSAENETRESET || recv_error == WSAECONNABORTED ||
                                recv_error == WSAECONNRESET || recv_error == WSAENOBUFS ||
                                recv_error == WSAECONNREFUSED || recv_error == WSAEHOSTUNREACH;
                if (!transient) {
                    finish(8);
                    break;
                }
                continue;
            }
            if (wcg.stop) {
                finish(wcg.stop);
                break;
            }
            reply[count] = 0;
            if ((size_t)count != strlen(reply)) {
                continue;
            }
            char permit[128], stop[128];
            gate_reply_texts(permit, stop);
            if (!strcmp(reply, stop)) {
                finish(1);
                break;
            }
            int accepted =
                    wire_version == 3
                            ? gate_permit_blobs(reply, (size_t)count, permit, stats.slot, wire_clients,
                                                join_own(stats.completed, blob_proposal), blob_inputs)
                            : gate_permit_inputs(reply, permit, stats.slot, proposal, inputs[0], inputs[1]);
            if (accepted < 0) {
                finish(56);
                break;
            }
            if (!accepted) {
                continue;
            }
            if (portable_native_configured &&
                (!wire_pair() || strcmp(inputs[0], "00000000") || strcmp(inputs[1], "00000000"))) {
                portable_native_stage = "nonzero_permit";
                InterlockedIncrement64(&portable_native_failures);
                finish(56);
                break;
            }
            previous_game = stats.game;
            ++stats.issued;
            break;
        }
    }
    gate_step(original, frame, loading, ft_begin);
}
/* X4's frame call lands here (the thunk at offset 0); the step watch marks the gate's own time. */
static void gate_tick(void *frame, unsigned char loading) {
    swatch_mark(SWATCH_GATE, loading);
    gate_tick_body(frame, loading);
    swatch_mark(SWATCH_LOOP, loading);
}
#endif

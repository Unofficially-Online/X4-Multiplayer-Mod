/* Gate, part: the stop: finish(reason), X4's bytes back module by module in a fixed order. */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (stops_finish) */
static int psave_quit(int held, uint64_t completed); /* session/periodic_save.h */
static int closed_window(void);                      /* core/gate.c */
#ifdef X4_RUST_BRIDGE
extern void x4sown_world_ends(void); /* perf/sector_owner: what it holds of X4's world goes while that stands */
extern void x4sown_behind_the_end(void); /* perf/sector_owner: X4's scripts rest from the end on */
#else
static void x4sown_world_ends(void) {}
static void x4sown_behind_the_end(void) {}
#endif
/* The note says at once that X4's window was closed: the launcher counts from here on (launcher/closehang.py), for this stop takes
 * back our own limit on X4's last wait, and the watch in X4 is blind behind it. Not where X4's own menu ends the game, which is the
 * same stop (session/leave.h): such an X4 goes on to its start menu, and however long that takes, nobody has closed it. */
static void finish_says_closed(void) {
    char line[96];
    const int n = snprintf(line, sizeof(line), "[X4LAN] NATIVE_GATE EXIT_NOTE what=window_closed tick=%llu\r\n",
                           (unsigned long long)stats.issued);
    if (n > 0 && (size_t)n < sizeof(line)) {
        crash_note_write(line, n);
    }
    crash_note_write_out(); /* now: what comes next may halt every thread for good */
}
/* X4's bytes back, module by module in a fixed order; stats.restored is 0 when any did not come back.
 * With the portable wire or the GetUp transport a second stop returns at once: the first owns the restore. */
static void finish(unsigned reason) {
    ppar_pipe_stop(); /* X4MP_PIPE_PATH: a pass still running beside Move is joined before anything goes back */
    pin_stride_close(); /* a stop inside the frame's checks: every later pin call is full */
    check_split_stop(); /* cut 4's verify: a stop on a step whose checks N would have strided out */
    leave_tell(reason); /* first: the connection and the active flag are still there */
    if (reason == 6u && closed_window()) { /* its message is in the queue still: nobody took it out */
        finish_says_closed();
    }
    gate_split_reset(); /* the next session starts in sync (core/gate/split_hold.h) */
    if (reason == 6u && GetCurrentThreadId() == main_thread) {
        /* X4's window closed in a gate wait (the MoveWorker parked): an armed save is made now, its jobs
         * waited for */
        psave_quit(1, stats.completed);
    } else if (reason != 6u && reason != 2u) { /* 2: X4 loads another world already */
        x4sown_world_ends();
    }
    timer_resolution_restore();
    chome_restore();
    sprof_restore(); /* reads only: the sampler ends before anything is restored under it */
    world_record_join(); /* the census record being written (reads the gate's own capture tables only) */
    int transport_owned = portable_wire_enabled;
    AcquireSRWLockExclusive(&portable_wire_lock);
    if (transport_owned && portable_wire_finish_started) {
        ReleaseSRWLockExclusive(&portable_wire_lock);
        return;
    }
    if (!transport_owned || stats.active || !stats.reason) {
        stats.reason = reason;
    }
    if (transport_owned) {
        /* Before inactive is published: no suspended continuation passes before this stop owns restoring. */
        AcquireSRWLockExclusive(&portable_wire_restore_lock);
        portable_wire_finish_started = 1;
        ++portable_wire_epoch;
        InterlockedExchange(&portable_wire_restore_complete, 0);
    }
    created_stop(); /* No created identity is recorded once STOP has begun. */
    InterlockedExchange((volatile LONG *)&stats.active, 0);
    rf_restore(); /* render-only frames: the slot table, the pass holds and the dt word before all else */
    rmid_restore(); /* midstep frames: no new one; the main loop's wait site back */
    if (!park_restore()) {
        stats.restored = 0; /* a parked host draws again */
    }
    uif_restore(); /* the UI in the extra frames: nothing new; a pass in progress ends in its __finally */
    uhf_restore(); /* Restore the scene call and script manager slot. */
    rdisp_restore(); /* display transforms: nothing new; an open slot 10 call restores in its __finally */
    rradar_restore();
    rahead_restore();
    rshot_restore();
    rfoot_restore(); /* the radar camera, the bullets and the people on foot likewise */
    fpred_restore(); /* the own walk's prediction: nothing drawn any more */
    render_rng_restore();
    view_restore();
    mt_restore();
    rc_restore();
    wfire_restore();
    erng_restore();
    eev_restore();
    brng_restore();
    hwp_uninstall();
    dks_uninstall();
    ptrv_uninstall();
    sbody_uninstall();
    gsw_uninstall();
    tast_uninstall();
    tboot_uninstall();
    hudw_uninstall();
    pbomb_uninstall();
    animc_uninstall();
    pcov_uninstall();
    ul_restore();
    ux_restore();
    udv_restore();
    nrw_restore();
    scw_restore();
    navs_restore();
    pmath_restore();
    xrcp_restore();
    arng_restore();
    fpenv_restore();
    pdec_restore();
    pbud_restore();
    scf_restore();
    tsig_restore();
    phyc_restore();
    dring_restore();
    rwalk_restore();
    txf_restore();
    cache_prefetch_restore();
    holo_steponly_restore();
    pose_local_restore();
    wlay_restore();
    ptf_restore();
    bpose_restore();
    nsolv_restore();
    osolv_restore();
    ll_restore();
    oc_restore();
    po_restore();
    ma_restore();
    eco_restore();
    lstr_restore();
    lkey_restore();
    slotw_restore();
    nlh_step_restore(); /* the preview hold: X4's Linear step back in its vtable entry */
    fr_restore();
    ptrace_restore();
    sorder_restore();
    cplay_restore();
    animld_uninstall();
    prng_uninstall();
    noct_restore();
    nmesh_restore(); /* opens the builds first: a build waiting in a stub runs as natively */
    ReleaseSRWLockExclusive(&portable_wire_lock);
    hitn_restore(); /* the call site goes back before the claims' slot ships are released */
    pfire_restore(); /* triggers still ours are cleared */
    patk_restore(); /* the attacked-event decision back to X4's */
    fnot_restore(); /* the faction notices' questions and posts back to X4's */
    uipev_restore();
    pilot_restore();
    world_wait_restore();
    ai_wait_restore(); /* after world_wait_restore: the entry is shared */
    spawn_rng_restore(); /* the Generate entry word; the creation trace never owns it at the same time */
    world_identity_restore();
    script_rng_restore();
    md_timed_restore();
    boot_hold_restore();
    md_resume_restore();
    find_order_restore();
    region_rng_restore();
    gdl_restore(); /* the U::Sector slot */
    interrupt_restore();
    gravidar_restore();
    gpost_restore();
    gwide_restore();
    join_jobinit_restore();
    join_bootev_restore();
    join_pcf_restore();
    join_crowd_restore();
    if (!mnode_restore()) {
        stats.restored = 0; /* the asteroid's question about the pilot */
    }
    if (!libq_restore()) {
        stats.restored = 0; /* the calls of the two library adds */
    }
    join_load_release();
    if (!shs_restore()) {
        stats.restored = 0; /* the shield's and the boost energy's getters, the generators' four places */
    }
    if (!wback_restore()) {
        stats.restored = 0; /* the walk behind the physics step */
    }
    join_fmt_restore();
    join_parse_restore();
    join_sref_restore();
    join_ids_restore();
    attention_restore();
    death_restore();
    brk_restore();
    spl_restore();
    mfs_restore(); /* its sites first: its owner hook sits in md media's action */
    mdv_restore();
    mdp_restore();
    scl_stop();
    scm_stop();
    mdm_restore();
    speak_timer_restore();
    cr_restore();
    bullet_cadence_restore(); /* the code site first, then the Move wrapper that counts for it */
    bullet_restore();
    shape_restore();
    velocity_restore();
    ss_restore();
    sopen_restore();
    mrng_restore();
    uih_restore();
    vev_restore();
    mspec_restore();
    hown_restore();
    fpcb_restore();
    fpcs_restore();
    tlook_restore();
    ffig_restore();
    laud_restore();
    slang_restore();
    hzc_restore(); /* before the timer whose wrapper calls it */
    seta_restore(); /* its sites, and a speed it wrote back to normal */
    pt_restore();
    wr_restore();
    iorder_restore();
    sinit_restore();
    corient_restore();
    tzl_restore(); /* before the zone order: its entries hold no state */
    tz_restore();
    nav_player_restore(); /* the player controller entry first: it counts through the cadence */
    nav_cadence_restore(); /* the code sites first, then the Move wrapper that counts for them */
    nav_restore();
    params_restore();
    weapon_restore();
    ship_restore();
    spline_restore();
    agent_restore();
    radar_restore();
    ai_restore();
    flight_restore();
    if (path_installed) {
        path_restored = swap_path(path_patched, path_original);
        if (path_restored) {
            path_installed = 0;
        }
    }
    if (installed) {
        stats.restored = swap_word(patched_word, original_word);
        if (stats.restored) {
            installed = 0;
        }
    }
    if (!minimize_restore()) {
        stats.restored = 0;
    }
    if (!sl_setup_stop()) {
        stats.restored = 0;
    }
    sl_rebuild_after_stop();
    path_det_restore();
    if (path_det_budget_applied) {
        stats.restored = 0;
    }
    pstamp_restore();
    ppass_restore();
    if (ppass_installed) {
        stats.restored = 0;
    }
    ppar_restore();
    if (ppar_installed) {
        stats.restored = 0;
    }
    travel_restore();
    if (travel_installed) {
        stats.restored = 0;
    }
    tsnap_restore();
    if (tsnap_installed) {
        stats.restored = 0;
    }
    ai_sched_restore();
    event_rng_stop();
    event_order_restore();
    if (event_order_installed) {
        stats.restored = 0;
    }
    created_restore();
    if (created_installed) {
        stats.restored = 0;
    }
    rid_restore();
    if (rid_installed) {
        stats.restored = 0;
    }
    if (render_rng_installed) {
        stats.restored = 0;
    }
    if (bullet_cadence_installed) {
        stats.restored = 0;
    }
    if (speak_timer_installed) {
        stats.restored = 0;
    }
    if (cr_patched) {
        stats.restored = 0;
    }
    if (nav_cadence_installed) {
        stats.restored = 0;
    }
    if (nav_player_installed) {
        stats.restored = 0;
    }
    if (ss_installed) {
        stats.restored = 0;
    }
    if (pt_installed) {
        stats.restored = 0;
    }
    if (wr_installed) {
        stats.restored = 0;
    }
    if (tz_installed) {
        stats.restored = 0;
    }
    if (tzl_installed) {
        stats.restored = 0;
    }
    if (gwide_armed && !gwide_restored) {
        stats.restored = 0;
    }
    if (gshadow_installed) {
        stats.restored = 0;
    }
    if (view_installed) {
        stats.restored = 0;
    }
    if (nlh_step_installed) {
        stats.restored = 0;
    }
    if (ptf_installed) {
        stats.restored = 0;
    }
    if (bpose_installed || osolv_installed || nsolv_installed) {
        stats.restored = 0;
    }
    if (fr_installed) {
        stats.restored = 0;
    }
    if (rmid_installed) {
        stats.restored = 0;
    }
    if (mt_installed) {
        stats.restored = 0;
    }
    if (rc_installed) {
        stats.restored = 0;
    }
    if (wfire_installed) {
        stats.restored = 0;
    }
    if (erng_installed) {
        stats.restored = 0;
    }
    if (eev_installed) {
        stats.restored = 0;
    }
    if (patk_installed) {
        stats.restored = 0;
    }
    if (brng_installed) {
        stats.restored = 0;
    }
    if (hwp_installed) {
        stats.restored = 0;
    }
    if (dks_installed) {
        stats.restored = 0;
    }
    if (ptrv_installed) {
        stats.restored = 0;
    }
    if (sbody_installed) {
        stats.restored = 0;
    }
    if (gsw_installed) {
        stats.restored = 0;
    }
    if (tast_installed) {
        stats.restored = 0;
    }
    if (hudw_installed) {
        stats.restored = 0;
    }
    if (pbomb_installed) {
        stats.restored = 0;
    }
    if (animc_installed) {
        stats.restored = 0;
    }
    if (animld_installed) {
        stats.restored = 0;
    }
    if (prng_installed) {
        stats.restored = 0;
    }
    if (pcov_installed) {
        stats.restored = 0;
    }
    if (ul_installed) {
        stats.restored = 0;
    }
    if (pmath_installed) {
        stats.restored = 0;
    }
    if (xrcp_installed) {
        stats.restored = 0;
    }
    if (fpenv_installed) {
        stats.restored = 0;
    }
    if (pdec_installed) {
        stats.restored = 0;
    }
    if (ll_installed) {
        stats.restored = 0;
    }
    if (oc_installed) {
        stats.restored = 0;
    }
    if (po_installed) {
        stats.restored = 0;
    }
    if (ma_installed) {
        stats.restored = 0;
    }
    if (eco_installed) {
        stats.restored = 0;
    }
    if (slotw.installed) {
        stats.restored = 0;
    }
    if (ptrace_installed || sorder_installed || noct_installed || nmesh_installed || cplay_installed) {
        stats.restored = 0;
    }
    if (pilot_armed && !pilot_restored) {
        stats.restored = 0;
    }
    if (pres_armed && !pres_restored) {
        stats.restored = 0;
    }
    if (uirep_armed && !uirep_restored) {
        stats.restored = 0;
    }
    if (uiguard_armed && !uiguard_restored) {
        stats.restored = 0;
    }
    if (hitn_installed) {
        stats.restored = 0;
    }
    if (script_rng_armed && !script_rng_restored) {
        stats.restored = 0;
    }
    if ((md_timed_armed && !md_timed_restored) || (boot_hold_armed && !boot_hold_restored)) {
        stats.restored = 0;
    }
    if (md_resume_armed && !md_resume_restored) {
        stats.restored = 0;
    }
    if (find_order_armed && !find_order_restored) {
        stats.restored = 0;
    }
    if (region_rng_armed && !region_rng_restored) {
        stats.restored = 0;
    }
    if (gdl_armed && !gdl_restored) {
        stats.restored = 0;
    }
    if (spawn_rng_armed && !spawn_rng_restored) {
        stats.restored = 0;
    }
    if (ai_wait_armed && !ai_wait_restored) {
        stats.restored = 0;
    }
    if (speech_time_armed && npc_deadline_installed) {
        stats.restored = 0; /* interrupt_restore owns the shared deadline word */
    }
    restore_dt();
    if (reason != 2u) { /* a closed window, too: X4 steps the world once more before it takes the close */
        x4sown_behind_the_end(); /* last: all else of X4's is X4's again */
    }
    if (!portable_wire_draining) {
        close_connection();
    }
    if (transport_owned) {
        InterlockedExchange(&portable_wire_restore_complete, 1);
        ReleaseSRWLockExclusive(&portable_wire_restore_lock);
    }
}
#endif

/* Gate, part: the frame: X4's FrameTick once (gate_original_once) and the pathing pass's release
 * (path_release). */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (steps_run) */
static void dclk_main_restore(void); /* presentation/render/display_clock.h */
static void speak_order_frame(void); /* determinism/scripts/npc/speak_order.h */
/* X4's FrameTick, once: for an admitted step and for every frame the gate does not hold. */
static void gate_original_once(tick_fn original, void *frame, unsigned char loading) {
    framegen_frame(); /* a left window: no frame generation, before any picture of this frame is begun */
    rmid_draw_due(1); /* FrameTick flips the lists: a midstep picture still waiting is drawn first */
    sclock_frame(); /* speech_clock.h: the unpaused clock's start, right before tick 1's frame */
    speak_order_frame(); /* spoken lines due at one moment, by their speakers' shared IDs */
    int counted = portable_native_configured && boot_phase == 3, claimed = 0;
    if (counted && portable_wire_enabled) {
        /* Claimed against a stop without a lock held across FrameTick: its Lua callbacks may stop the gate.
         * A later stop may overlap a claimed FrameTick; an earlier one finishes its restore first. */
        AcquireSRWLockExclusive(&portable_wire_lock);
        if (stats.active && !portable_wire_finish_started) {
            InterlockedIncrement64(&portable_native_calls);
            claimed = 1;
        }
        ReleaseSRWLockExclusive(&portable_wire_lock);
        if (!claimed) {
            AcquireSRWLockShared(&portable_wire_restore_lock);
            if (!InterlockedCompareExchange(&portable_wire_restore_complete, 0, 0)) {
                portable_wire_stage = "restoration_not_published";
                InterlockedIncrement64(&portable_native_failures);
            }
            ReleaseSRWLockShared(&portable_wire_restore_lock);
        }
    }
    if (counted && !claimed) {
        InterlockedIncrement64(&portable_native_calls);
    }
    swatch_mark(SWATCH_FRAME, loading); /* diagnostics/watches/step_watch.h: X4's frame has the main thread */
    original(frame, loading);
    dclk_main_restore(); /* the display clock's main-thread time and render delta back after the draw */
    swatch_mark(SWATCH_GATE, loading);
    if (counted) {
        InterlockedIncrement64(&portable_native_returns);
    }
}
#endif
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (paths_release) */
/* path_release's join, in the parts that X4MP_PIPE_PATH (Rust perf/pipe_path) makes at two places. */
/* The pass's completion token, taken by a wait that answered `waited`, put back for X4's own join; 0: the gate
 * stopped (23 / 24). */
static int path_join_token(HANDLE done, DWORD waited) {
    if (waited != WAIT_OBJECT_0) {
        finish(23);
        return 0;
    }
    LONG prior = -1;
    if (!ReleaseSemaphore(done, 1, &prior) || prior != 0) {
        finish(24);
        return 0;
    }
    ++path_joins;
    InterlockedExchange(&path_pass_open, 0);
    return 1;
}
/* The overlapped Gravidar pass, before anything else of the frame: then its settles. 1: it was joined here. */
static int path_join_radar(LONG grav_mode) {
    if (!gravidar_pending && !(grav_mode == GRAVIDAR_OVERLAP_BEFORE && stats.active)) {
        return 0;
    }
    if (!gravidar_join(*(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000))) {
        InterlockedIncrement64(&gravidar_failures);
        finish(62);
    }
    if (stats.active && gwide_permuted && !gwide_settle()) {
        finish(GWIDE_STOP_REASON);
    }
    if (stats.active && ai_sched_armed && !ai_sched_settle()) {
        InterlockedIncrement64(&ai_sched_failures);
        finish(84);
    }
    return 1;
}
/* The work after a join; `stamps`: the stamps' walk is still to do. post_at[0] is the caller's. */
static void path_join_post(unsigned char *manager, int stamps, LARGE_INTEGER *post_at) {
    /* Before anything flushes events: wait for late batch command-list splices. */
    if (InterlockedCompareExchange(&tsnap_active, 0, 0) && stats.active && !tsnap_after_join(manager)) {
        InterlockedIncrement64(&tsnap_failures);
        finish(89);
    }
    QueryPerformanceCounter(&post_at[1]);
    QueryPerformanceCounter(&post_at[2]);
    /* Late splices drained: the parked slot back and at most one tempzone grant, before the stamping. */
    if (stats.active && !tz_after_join()) {
        InterlockedIncrement64(&tz_failures);
        finish(TZ_STOP_REASON);
    }
    QueryPerformanceCounter(&post_at[3]);
    /* The pass is joined; its batch lists stay unchanged until the next release. */
    if (stamps && (path_det_mask & PATH_DET_REFRESH_BIT) && stats.active && !pstamp_frame(manager)) {
        InterlockedIncrement64(&path_det_failures);
        finish(79);
    }
    QueryPerformanceCounter(&post_at[4]);
    QueryPerformanceCounter(&post_at[5]);
    /* SPLINE_PHASE: the routes the pass's spline updates requested, while nothing else moves the world. Point 1: with
     * X4MP_ROUTES_BESIDE they wait for the menus; 3: not in the step whose end is saved for a joiner. */
    if (stats.active && !scw_phase_drain(join_saves_after(stats.issued) ? 3 : 1)) {
        finish(SCW_STOP_REASON);
    }
    QueryPerformanceCounter(&post_at[TRAVEL_POST_PARTS]);
}
/* What the Rust station calls (path_parallel's imports). The token its wait for the layout took, put back. */
static __attribute__((unused)) int path_pipe_token(unsigned char *manager) {
    gravidar_hold_end();
    return path_join_token(*(HANDLE *)(manager + 0x10), WAIT_OBJECT_0);
}
/* The pass joined at the bank swap, or by a stop (`stopping`: no second stop, the stop's reason stays). */
static __attribute__((unused)) int path_pipe_join(unsigned char *manager, int stopping) {
    HANDLE done = *(HANDLE *)(manager + 0x10);
    DWORD waited = WaitForSingleObject(done, STEP_WAIT_MS(5000));
    gravidar_hold_end(); /* the radar's shadow window: the pass was its reader */
    if (!stopping) {
        return path_join_token(done, waited);
    }
    if (waited != WAIT_OBJECT_0) {
        return 0;
    }
    ReleaseSemaphore(done, 1, NULL);
    InterlockedExchange(&path_pass_open, 0);
    return 1;
}
/* The radar joined behind the AI scripts or by one of them (X4MP_V4_RADAR), as path_release joins it otherwise. */
#define PATH_PIPE_RADAR 1
static __attribute__((unused)) void path_pipe_radar(void) {
    path_join_radar(InterlockedCompareExchange(&gravidar_overlap, 0, 0));
}
/* The gate's work after that join; the stamps' walk was made at the release. */
static __attribute__((unused)) void path_pipe_post(unsigned char *manager) {
    LARGE_INTEGER post_at[TRAVEL_POST_PARTS + 1];
    path_join_post(manager, 0, post_at);
}
#include "core/gate/path_early.h"
/* X4's release of the pathing pass (native_gate_serial_pathing): the step's pre-pass work, the release, then
 * the pass waited for before the universe and AI updates can race its reads. The one completion token taken
 * is put back for X4's own join. */
static BOOL WINAPI path_release(HANDLE semaphore, LONG count, LPLONG previous) {
    /* Worker layout: while the pathing thread waits for this wake; a refusal stops the first step. */
    if (InterlockedCompareExchange(&wlay_pending, 0, 0)) {
        wlay_apply(*(unsigned char **)(X4P(0x6cf21c8)));
    }
    if (boot_mode && boot_phase < 3) {
        ++path_boot_passes[boot_phase >= 0 && boot_phase < 3 ? boot_phase : 0];
        return ReleaseSemaphore(semaphore, count, previous);
    }
    if (boot_mode) {
        accept_ui();
    }
    /* A render-only frame (presentation/render/render_frames.h): no pass and none of the step's work. */
    if (InterlockedCompareExchange(&rf_frame_open, 0, 0)) {
        return rf_path_release(semaphore, count, previous);
    }
    unsigned char *manager = *(unsigned char **)(X4P(0x6cf21c8));
    int valid = stats.active && GetCurrentThreadId() == ui_thread && manager && count == 1 &&
                previous == NULL && semaphore == *(HANDLE *)(manager + 0x18) &&
                *(int *)(manager + 0x84) == 2 && manager[0x88] == 0;
    /* X4MP_PATH_EARLY: this step's pass was made at the end of the last one (core/gate/path_early.h). */
    const int early = valid && ppar_early_taken(), pass = valid && !early;
    LARGE_INTEGER join_entered = {0}, join_released = {0}, join_joined = {0},
                  join_left = {0}; /* travel_join_timing (measurement) */
    LARGE_INTEGER pre_at[TRAVEL_PRE_PARTS + 1];
    memset(pre_at, 0, sizeof(pre_at)); /* travel_pre_timing: where the pre-release work goes */
    if (valid) {
        gate_sim_begin();
        join_entered = gate_sim_started;
        pre_at[0] = join_entered;
        rf_tls_step();
    }
    if (valid && wlay_armed && !wlay_check()) {
        finish(WLAY_STOP_REASON);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    if (valid && !snapshot_prepare()) {
        InterlockedIncrement64(&snapshot_failures);
        finish(74);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    QueryPerformanceCounter(&pre_at[1]);
    if (pass && ai_sched_armed && !ai_sched_frame()) {
        InterlockedIncrement64(&ai_sched_failures);
        finish(84);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    QueryPerformanceCounter(&pre_at[2]);
    gravidar_publish_fn publish = (ai_sched_mask & AI_SCHED_ORDER)
                                          ? ai_sched_publish
                                          : (gravidar_publish_fn)(X4P(GRAVIDAR_PUBLISH));
    if (gwide_mode == GWIDE_MODE_SORT) {
        gwide_inner = publish;
        publish = gwide_publish;
    } /* census-zone: zone groups in portable order for the pass */
    /* native_gate_gravidar_overlap: 'early' publishes here, 'pass' right before the release. */
    if (pass && gravidar_pending && !gravidar_join(*(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000))) {
        InterlockedIncrement64(&gravidar_failures);
        finish(62);
    }
    const LONG grav_mode = pass && gravidar_installed ? InterlockedCompareExchange(&gravidar_overlap, 0, 0)
                                                       : GRAVIDAR_OVERLAP_OFF;
    const int grav_overlap = grav_mode != GRAVIDAR_OVERLAP_OFF;
    if (pass && gravidar_installed && !GRAVIDAR_OVERLAP_AT_PASS(grav_mode) &&
        !(grav_overlap ? gravidar_kick(publish, *(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000))
                       : gravidar_frame(publish, *(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000)))) {
        InterlockedIncrement64(&gravidar_failures);
        finish(62);
    }
    QueryPerformanceCounter(&pre_at[3]);
    /* The pass is joined: put the Gravidar zone groups, then the sector list, back into address order. */
    if (!grav_overlap && pass && stats.active && gwide_permuted && !gwide_settle()) {
        finish(GWIDE_STOP_REASON);
    }
    if (!grav_overlap && pass && stats.active && ai_sched_armed && !ai_sched_settle()) {
        InterlockedIncrement64(&ai_sched_failures);
        finish(84);
    }
    QueryPerformanceCounter(&pre_at[4]);
    if (pass && (path_det_mask & PATH_DET_BUDGET_BIT) && !path_det_budget_frame(manager)) {
        InterlockedIncrement64(&path_det_failures);
        finish(79);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    if (pass && InterlockedCompareExchange(&tsnap_active, 0, 0) && !tsnap_before_release(manager)) {
        InterlockedIncrement64(&tsnap_failures);
        finish(89);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    /* Out of sync, a world-state mismatch is held (core/gate/split_hold.h): this tick's pass dropped here. */
    if (valid && stats.active && pilot_armed && !pilot_before_release() && !pilot_split_held()) {
        InterlockedIncrement64(&pilot_failures);
        finish(pilot_stop_reason());
        return ReleaseSemaphore(semaphore, count, previous);
    }
    /* Pilot firing: this tick's triggers, after the pilot frame table, before slot 3. */
    if (valid && stats.active && pfire_armed && !pilot_split_skip() && !pfire_before_release()) {
        InterlockedIncrement64(&pfire_failures);
        finish(PFIRE_STOP_REASON);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    /* Cutscene ready on the game clock (determinism/attention/cutscene_ready.h). */
    if (valid && stats.active && cr_armed && !cr_before_release()) {
        finish(CR_STOP_REASON);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    /* Virtual players: the canonical player block after the previous frame, before the pass. */
    if (valid && stats.active && vpl_armed && !vpl_pass(stats.issued)) {
        finish(VPS_STOP_REASON);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    QueryPerformanceCounter(&pre_at[5]);
    /* Tempzone order: RunPass's slot clear, then the slot parked for the pass. */
    if (pass && stats.active && !tz_before_release()) {
        InterlockedIncrement64(&tz_failures);
        finish(TZ_STOP_REASON);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    QueryPerformanceCounter(&pre_at[6]);
    /* SPLINE_PHASE (determinism/flight/spline_phase.h): the routes requested since the last join, before the
     * pass. */
    /* native_gate_gravidar_first: the publish of the next block, before this drain. */
    const int grav_first =
            InterlockedCompareExchange(&gravidar_first, 0, 0) && GRAVIDAR_OVERLAP_AT_PASS(grav_mode);
    if (pass && stats.active && grav_first &&
        !gravidar_pass_kick(grav_mode, publish, *(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000))) {
        InterlockedIncrement64(&gravidar_failures);
        finish(62);
    }
    if (pass && stats.active && !scw_phase_drain(0)) {
        gravidar_hold_end();
        finish(SCW_STOP_REASON);
        return ReleaseSemaphore(semaphore, count, previous);
    }
    /* 'pass': the Gravidar publish after every pre-release module: it runs beside the pathing pass alone. */
    if (pass && stats.active && !grav_first && GRAVIDAR_OVERLAP_AT_PASS(grav_mode) &&
        !gravidar_pass_kick(grav_mode, publish, *(void **)(X4P(0x6cf1650)), STEP_WAIT_MS(1000))) {
        InterlockedIncrement64(&gravidar_failures);
        finish(62);
    }
    if (!early) {
        pstamp_before_release(); /* determinism/navigation/path_stamp.h */
    }
    if (pass && (path_options & 1)) {
        InterlockedExchange(&path_pass_open, 1);
        if (stats.active) {
            ppar_pipe_before(); /* X4MP_PIPE_PATH: this pass's commands and posts are kept */
        }
    }
    QueryPerformanceCounter(&join_released);
    pre_at[TRAVEL_PRE_PARTS] = join_released;
    BOOL result = early ? TRUE : ReleaseSemaphore(semaphore, count, previous);
    if (!valid || !result) {
        gravidar_hold_end();
        InterlockedExchange(&path_pass_open, 0);
        finish(22);
        return result;
    }
    if (path_options & 2) {
        void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
        if (!slots || !slots[0]) {
            gravidar_hold_end();
            finish(25);
            return result;
        }
        /* Test only: the MoveWorker's thread RNG word per admitted frame, no other thread's. */
        uint64_t seed = lockstep_seed(0x4e41544956454741ULL, stats.issued, 0, 0, 0, 0);
        fw_step_word(); /* determinism/random/frame_word.h: the word the last step ended with */
        *(uint64_t *)((unsigned char *)slots[0] + 0x318) = seed;
        ++rng_seeds;
        fw_step_seeded(stats.issued);
    }
    if (!(path_options & 1)) {
        gravidar_hold_end();
        return result;
    }
    if (early) { /* its token waits for X4's own join, its work after the join is done */
        rmid_after_join();
        mt_late_finish(0);
        uif_step_note();
        return result;
    }
    HANDLE done = *(HANDLE *)(manager + 0x10);
    LARGE_INTEGER post_at[TRAVEL_POST_PARTS + 1]; /* travel_post_timing: where the post work goes */
    /* X4MP_PIPE_PATH=2: only the pass's batch layout is awaited here; the pass itself at the bank swap. No picture
     * job and no midstep frame beside the pass. X4MP_V3_SCRIPTS: X4's AI scripts run beside it right here, then it
     * is joined. */
    const int piped = ppar_pipe_begin(manager);
    int stamps = 1, joined = 0;
    if (piped) {
        if (grav_mode != GRAVIDAR_OVERLAP_SHADOW) {
            gravidar_hold_end();
        } /* the shadow window stays open to the pass's join: its refreshes read the units as at the publish */
        int made = ppar_pipe_plain(manager, done, STEP_WAIT_MS(5000));
        if (!made) {
            return result;
        }
        /* X4MP_V4_RADAR: not before the scripts, with the shadow window alone (it is open to the pass's join). */
        if (made != 1 || !stats.active || grav_mode != GRAVIDAR_OVERLAP_SHADOW || !ppar_pipe_radar()) {
            path_join_radar(grav_mode);
        }
        ppar_radar_joined(); /* its kept events, unless the scripts come first */
        if (made == 1) {
            const int went = stats.active ? ppar_pipe_rest(manager) : 1;
            if (!went) {
                return result;
            }
            joined = went == 2;
            QueryPerformanceCounter(&join_joined);
            for (int i = 0; i <= (int)TRAVEL_POST_PARTS; ++i) {
                post_at[i] = join_joined;
            }
            stamps = 0;
        } else {
            QueryPerformanceCounter(&join_joined); /* the pass was over: the ordinary work after a join */
        }
    } else {
        ppar_picture_wait(); /* X4MP_PICTURE=4: the picture's job on the background pool, inside this wait (as Rust's) */
        DWORD waited = pstamp_wait(manager, X4P(PATH_DET_NAV_VTABLE), done,
                                   STEP_WAIT_MS(5000)); /* the stamps' list is made in the wait */
        QueryPerformanceCounter(&join_joined);
        gravidar_hold_end(); /* 'after' (determinism/scripts/radar/gravidar.h): the Gravidar pass starts now */
        if (!path_join_token(done, waited)) {
            return result;
        }
        ppar_pipe_joined(); /* X4MP_PIPE_PATH=1: the kept posts and commands, where the pass's own went */
        if ((path_det_mask & PATH_DET_REFRESH_BIT) && stats.active) {
            pstamp_joined(manager, X4P(PATH_DET_NAV_VTABLE)); /* the plain stamps, beside the radar pass */
        }
        if (path_join_radar(grav_mode)) {
            QueryPerformanceCounter(&join_joined);
        }
        ppar_radar_joined();
    }
    if (stamps) {
        post_at[0] = join_joined;
        path_join_post(manager, 1, post_at);
    }
    join_left = post_at[TRAVEL_POST_PARTS];
    travel_post_timing(post_at);
    travel_join_timing((uint64_t)join_entered.QuadPart, (uint64_t)join_released.QuadPart,
                       (uint64_t)join_joined.QuadPart, (uint64_t)join_left.QuadPart);
    travel_pre_timing(pre_at);
    /* A midstep frame (render_midstep.h): after the join, before slot 3, nothing else running. */
    if (stamps || joined) {
        rmid_after_join();
    }
    mt_late_finish(0); /* X4MP_TRAFFIC_NOWAIT=1 (determinism/physics/mass_traffic.h): last tick's passes */
    uif_step_note(); /* presentation/ui/ui_frames.h: slot 3 (the step's own map update) starts now */
    return result;
}
#else /* the Rust gate has its own release: no pass is joined at the swap for it */
static __attribute__((unused)) int path_pipe_token(unsigned char *manager) {
    (void)manager;
    return 0;
}
static __attribute__((unused)) int path_pipe_join(unsigned char *manager, int stopping) {
    (void)manager;
    (void)stopping;
    return 0;
}
static __attribute__((unused)) void path_pipe_post(unsigned char *manager) {
    (void)manager;
}
#define PATH_PIPE_RADAR 0
static __attribute__((unused)) void path_pipe_radar(void) {
}
/* Nor is one made early for it (X4MP_PATH_EARLY). */
static __attribute__((unused)) int path_early_step(void) {
    return 0;
}
static __attribute__((unused)) int path_early_go(unsigned char *manager) {
    (void)manager;
    return 0;
}
static __attribute__((unused)) int path_early_radar(void) {
    return 1;
}
static __attribute__((unused)) int path_early_end(unsigned char *manager) {
    (void)manager;
    return 0;
}
#endif

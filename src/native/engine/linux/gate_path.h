/* Serial pathing and path determinism on the Linux X4 9.00 executable: the Linux twin of
 * the gate's path_release (core/gate.c) and of determinism/navigation/path_determinism.h, whose walk,
 * order, stamping and budget are shared. Included by gate_linux.c only.
 *
 * Boot option 1. MoveWorker::Run releases the pathing pass at 0x12125e3 (call 0x1a23be0
 * with manager+0x70; Windows ReleaseSemaphore on manager+0x18). The call is sent here: after
 * the release this thread waits for the pass on the completion semaphore manager+0x10,
 * puts that token back for the engine's own late join (WaitAndSwapBuffers 0x13e3560) and
 * goes on. So the universe and AI updates of the frame no longer race the pass.
 *
 * native_gate_path_determinism (mask, as on Windows): bit 1 stamps every batched agent's
 * NavigationController once per frame after the join, in saved-ID order, at the frame's game
 * time. Bit 2 lifts the 1 ms budget of UpdateBatch (manager+0x3a8, read at 0x13e3416), which
 * otherwise switches agents to cheap mode or rotates a batch cursor on wall-clock time.
 *
 * Linux layouts, from the pinned functions:
 *   manager  done semaphore +0x10, release semaphore +0x70, state +0x194, joined +0x198,
 *            batch vectors +0x2b0 and +0x2c8 of 0x20-byte batches (RunPass 0x13e3d9a..),
 *            budget +0x3a8. The semaphores are inline (mutex +0, condition +0x28, count
 *            +0x58, maximum +0x5c), not handles.
 *   agent    owner +0xf10, banks +0xaf0; nav controller owner +0x20, slots +0x28, agent +0x38.
 *   thread   CurTime fs:-0x2728, previous time fs:-0x2628 (SyncThreadGameTime 0x1a3b900).
 * Windows reads the walk under a fault guard. Here it reads directly: the same thread walks
 * the same lists UpdateBatch has just walked, the pass is joined and the lists stay unchanged
 * until the next release, and each link is checked before use (a null or a broken ring fails
 * the frame). A bad pointer would stop the process, which fails closed for a session. */
#define PATH_DET_OWN_PLATFORM
#define PATH_DET_MANAGER (LX_PATH_MANAGER_VA - LX_IMAGE_BASE)
#define PATH_DET_REFRESH (LX_PATH_REFRESH_VA - LX_IMAGE_BASE)
#define PATH_DET_SYNC (LX_PATH_SYNC_VA - LX_IMAGE_BASE)
#define PATH_DET_NAV_VTABLE (0x3b697e8u - LX_IMAGE_BASE) /* U::NavigationController (gate_world_classes.h) */
/* U::PlayerController (gate_world_classes.h): walked as on Windows */
#define PATH_DET_PLAYER_VTABLE (0x3b7c208u - LX_IMAGE_BASE)
#define PATH_DET_READ_BANK (LX_BANK_READ_VA - LX_IMAGE_BASE)
#define PATH_DET_BUDGET LX_PATH_BUDGET
#define PATH_DET_BATCH_BEGIN 0x2b0
#define PATH_DET_BATCH_END 0x2b8
#define PATH_DET_AGENT_OWNER LXW_AGENT_OWNER
#define PATH_DET_AGENT_SLOTS LXW_AGENT_SLOTS
#define PATH_DET_NAV_OWNER LXW_NAV_OWNER
#define PATH_DET_NAV_SLOTS LXW_NAV_SLOTS
#define PATH_DET_NAV_AGENT LXW_NAV_AGENT
#define PATH_DET_NAV_STATE 0x28u
#define PATH_DET_NAV_TRANSITIONS 0x48u
#define PATH_DET_STATE_STRIDE 0x1a0u
#define PATH_DET_STATE_EVENT 0x150u
#define PATH_DET_LINUX_PLAIN_STAMP 1
#define PATH_DET_LINUX_PRECOLLECT 1
#define PATH_DET_HASH_V 2
#define PATH_DET_TLS_TIME GATE_TLS_LINUX_TIME
#define PATH_DET_TLS_PREVIOUS GATE_TLS_LINUX_PREVIOUS_TIME
/* determinism/creation/world_identity.h's keys; created IDs only with native_gate_portable_created. */
enum {
    WORLD_KEY_SAVED = 0,
    WORLD_KEY_CREATED = 1,
    WORLD_KEY_NONE = 2
};
static uint64_t world_identity_key(uint64_t runtime, unsigned *klass) {
    uint64_t id = world_identity_loading(runtime); /* also before the seal: the event passes of the load */
    if (id) {
        *klass = WORLD_KEY_SAVED;
        return id;
    }
    if (runtime && world_key_portable() && (id = created_lookup(runtime))) {
        *klass = WORLD_KEY_CREATED;
        return id;
    }
    *klass = WORLD_KEY_NONE;
    return 0;
}
/* 0 while the portable keys are off (the saved table never changes after the seal). */
static uint64_t world_identity_generation(void) {
    return world_key_portable() ? (uint64_t)InterlockedCompareExchange64(&world_created_generation, 0, 0) : 0;
}
/* No structured exceptions here (see above); the shared code's blocks run plainly. */
#define __try if (1)
#define __except(filter) else
#define __finally
#define read_local gate_read_local
#define LONG long /* the status prints the armed word with %ld */
static int path_det_pins(void) {
    return 1;
} /* lx_sites, verified before anything is patched */
static int path_installed;
static unsigned path_options;
static int lxp_precollect_ok;
static unsigned lxp_precollect_count;
static uint64_t lxp_precollect_skipped;
static uint64_t lxp_precollect_us;
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-function"
#include "determinism/navigation/path_determinism.h"
#pragma GCC diagnostic pop
#undef __try
#undef __except
#undef __finally
#undef read_local
#undef LONG
static void lxp_precollect(unsigned char *manager) {
    lxp_precollect_ok = 0;
    lxp_precollect_count = 0;
    lxp_precollect_skipped = 0;
    lxp_precollect_us = 0;
    if (!(path_det_mask & PATH_DET_REFRESH_BIT) || !manager) {
        return;
    }
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    lxp_precollect_ok = path_det_collect(manager, X4P(PATH_DET_NAV_VTABLE), &lxp_precollect_count,
                                         &lxp_precollect_skipped);
    QueryPerformanceCounter(&t1);
    lxp_precollect_us = path_det_elapsed_us(t0, t1);
}
static int path_det_frame(unsigned char *manager) {
    void *refresh = lx_nrw_walk_refresh();
    return path_det_refresh_frame((path_det_refresh_fn)(refresh ? refresh : (void *)X4P(PATH_DET_REFRESH)),
                                  (path_det_sync_fn)(void *)X4P(PATH_DET_SYNC), manager, gate_tls_self(),
                                  X4P(PATH_DET_NAV_VTABLE),
                                  (const volatile uint32_t *)X4P(PATH_DET_READ_BANK));
}

/* ---- the release site ---- */
#define LXP_THUNK_HOOK 0x140u /* jmp [rip] -> lxp_path_release */
#define LXP_SEM_COUNT 0x58u
#define LXP_RELEASE_SEMAPHORE 0x70u
#define LXP_DONE_SEMAPHORE 0x10u
#define LXP_STATE 0x194u
#define LXP_JOINED 0x198u
#define LXP_JOIN_TIMEOUT_MS 5000u
typedef void (*lxp_release_fn)(void *, unsigned);
typedef int (*lxp_timed_wait_fn)(void *, unsigned);
static int path_restored;
static uint64_t path_joins, path_patched_word;
static volatile LONG path_pass_open;
static int lxg_before_release(void); /* the gated Gravidar pass (gate_gravidar.h) */
static int lxg_pass_kick(void);      /* shadow-overlap Gravidar kick right before path release */
static void lxg_hold_end(void);      /* close shadow window at pathing join */
static void lxg_after_join(void);    /* join overlapped Gravidar pass & settle */
/* The travel snapshot (gate_travel_snapshot.h). */
static volatile long tsnap_active;
static volatile int64_t tsnap_failures;
static int tsnap_before_release(unsigned char *manager);
static int tsnap_after_join(unsigned char *manager);
/* The tempzone order (gate_tempzone_order.h): 0 stops the gate with reason 144. */
static int lxtz_before_release(void);
static int lxtz_after_join(void);
/* The battle fixture's preparation at tick 1 (gate_battle.h): 0 stops the gate with reason 74, as Windows' path_release. */
static int lxb_prepare(void);
/* SPLINE_PHASE (gate_spline_phase.h): the route calculator's queues drained at the frame's two phase points; 0 stops the
 * gate with reason 199, as Windows' path_release. */
static int lxsp_drain(void);
/* Worker layout (gate_worker_layout.h): the batches laid out at the first pathing wake after the arm; every admitted
 * step checks it (0 stops the gate with reason 224, as Windows' path_release). */
static void lxwl_wake(void);
static int lxwl_check(void);
static int lxwl_armed;
/* Pilot flight inputs, stock replay, weapons & pilot_early pass before MoveWorker runs Steering. */
static int lx_pilot_play_pass(void);
static void lxp_path_release(void *semaphore, unsigned count) {
    const lxp_release_fn release = (lxp_release_fn)(void *)LX(LX_SEM_RELEASE_VA);
    lxwl_wake();
    if (boot_mode && boot_phase < 3) {
        release(semaphore, count);
        return;
    }
    if (boot_mode) {
        accept_ui();
    }
#ifdef X4_RUST_BRIDGE
    if (stats.active && !perf_sim_pinned && GetCurrentThreadId() == ui_thread) {
        (void)x4perf_affinity_pin_sim_thread();
        perf_sim_pinned = 1;
    }
#endif
    unsigned char *manager = *(unsigned char **)LX(LX_PATH_MANAGER_VA);
    int state = 0;
    if (manager) {
        memcpy(&state, manager + LXP_STATE, 4);
    }
    int valid = stats.active && GetCurrentThreadId() == ui_thread && manager && count == 1 &&
                semaphore == (void *)(manager + LXP_RELEASE_SEMAPHORE) && state == 2 &&
                manager[LXP_JOINED] == 0;
    if (valid && lxwl_armed && !lxwl_check()) {
        finish(224);
        release(semaphore, count);
        return;
    } /* LXWL_STOP_REASON */
    if (valid && !lxb_prepare()) {
        __atomic_add_fetch(&lxb_failures, 1, __ATOMIC_SEQ_CST);
        finish(74);
        release(semaphore, count);
        return;
    }
    if (valid && !lxg_before_release()) {
        release(semaphore, count);
        return;
    }
    if (valid && (path_det_mask & PATH_DET_BUDGET_BIT) && !path_det_budget_frame(manager)) {
        InterlockedIncrement64(&path_det_failures);
        finish(79);
        release(semaphore, count);
        return;
    }
    if (valid && InterlockedCompareExchange(&tsnap_active, 0, 0) && !tsnap_before_release(manager)) {
        InterlockedIncrement64(&tsnap_failures);
        finish(89);
        release(semaphore, count);
        return;
    }
    /* Tempzone order: RunPass's slot clear, then the slot parked for the pass. */
    if (valid && !lxtz_before_release()) {
        finish(144);
        release(semaphore, count);
        return;
    }
    /* SPLINE_PHASE: the routes and steering path jobs requested since the last join, before the pass. */
    if (valid && !lxsp_drain()) {
        finish(199);
        release(semaphore, count);
        return;
    }
    /* Pilot flight inputs, stock replay, weapons & pilot_early pass before MoveWorker runs Steering. */
    if (valid && !lx_pilot_play_pass()) {
        finish(lx_pstk_armed ? 155u : lx_pfire_armed ? 112u : 91u);
        release(semaphore, count);
        return;
    }
    /* In 'shadow' overlap mode, kick Gravidar right before releasing pathing so both passes run in parallel. */
    if (valid && stats.active && !lxg_pass_kick()) {
        release(semaphore, count);
        return;
    }
    if (valid) {
        InterlockedExchange(&path_pass_open, 1);
    }
    release(semaphore, count);
    if (!valid) {
        lxg_hold_end();
        InterlockedExchange(&path_pass_open, 0);
        finish(22);
        return;
    }
    if (path_options & 2) { /* The frame seed, after the release as on Windows: same domain and key. */
        unsigned char *base = gate_tls_self();
        if (!base || !gate_tls_worker(base)) {
            lxg_hold_end();
            lxg_after_join();
            finish(25);
            return;
        }
        *gate_tls_rng(base) = lockstep_seed(LX_SEED_DOMAIN, stats.issued, 0, 0, 0, 0);
        ++rng_seeds;
    }
    /* Overlap path_det_collect on MoveWorker while Pathing Manager + JobThreads execute the pathing pass. */
    lxp_precollect(manager);
    /* The pass is done when its token arrives; replace exactly that token for the engine's join. */
    unsigned char *done = manager + LXP_DONE_SEMAPHORE;
    int waited = ((lxp_timed_wait_fn)(void *)LX(LX_SEM_TIMED_WAIT_VA))(done, LXP_JOIN_TIMEOUT_MS);
    lxg_hold_end();
    if (!waited) {
        lxg_after_join();
        finish(23);
        return;
    }
    uint32_t prior;
    memcpy(&prior, done + LXP_SEM_COUNT, 4);
    if (prior) {
        lxg_after_join();
        finish(24);
        return;
    }
    release(done, 1);
    ++path_joins;
    InterlockedExchange(&path_pass_open, 0);
    lxg_after_join();
    /* Before anything flushes events: wait for late batch command-list splices. */
    if (InterlockedCompareExchange(&tsnap_active, 0, 0) && stats.active && !tsnap_after_join(manager)) {
        InterlockedIncrement64(&tsnap_failures);
        finish(89);
    }
    /* Late splices drained: the parked slot back and at most one tempzone grant, before the stamping. */
    if (!lxtz_after_join()) {
        finish(144);
    }
    if ((path_det_mask & PATH_DET_REFRESH_BIT) && stats.active && !path_det_frame(manager)) {
        InterlockedIncrement64(&path_det_failures);
        finish(79);
    }
    /* SPLINE_PHASE: what the pass's spline updates and steering steps requested, while nothing else moves the world. */
    if (stats.active && !lxsp_drain()) {
        finish(199);
    }
}
/* The word holding the call: one aligned compare-exchange, the first 3 bytes kept. */
static uint64_t lxp_patched_word(void) {
    const uintptr_t site = (uintptr_t)LX(LX_PATH_RELEASE_SITE);
    intptr_t distance = (intptr_t)(thunk + LXP_THUNK_HOOK) - (intptr_t)(site + 5);
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    uint64_t word = LX_PATH_RELEASE_ORIGINAL;
    int32_t rel = (int32_t)distance;
    memcpy((unsigned char *)&word + (site & 7) + 1, &rel, 4);
    return word;
}
static int path_install(unsigned options) {
    unsigned char *site = LX(LX_PATH_RELEASE_SITE),
                  *word = (unsigned char *)((uintptr_t)site & ~(uintptr_t)7);
    if (path_installed || !thunk || rd64(word) != LX_PATH_RELEASE_ORIGINAL ||
        !(path_patched_word = lxp_patched_word())) {
        return 0;
    }
    if (!gate_code_swap64(word, LX_PATH_RELEASE_ORIGINAL, path_patched_word)) {
        return 0;
    }
    path_options = options;
    path_installed = 1;
    return 1;
}
static void path_restore(void) {
    if (!path_installed) {
        return;
    }
    unsigned char *word = (unsigned char *)((uintptr_t)LX(LX_PATH_RELEASE_SITE) & ~(uintptr_t)7);
    path_restored = gate_code_swap64(word, path_patched_word, LX_PATH_RELEASE_ORIGINAL);
    if (path_restored) {
        path_installed = 0;
    }
}
static int path_owned(void) {
    return !path_installed ||
           __atomic_load_n((uint64_t *)((uintptr_t)LX(LX_PATH_RELEASE_SITE) & ~(uintptr_t)7),
                           __ATOMIC_SEQ_CST) == path_patched_word;
}
static void lxp_thunk_write(unsigned char *page) {
    lxw_jump_write(page + LXP_THUNK_HOOK, (void *)lxp_path_release);
}
static int lua_path_determinism(lua_State *L) {
    double mask = p_lua_tonumber(L, 1);
    int ok = isfinite(mask) && mask >= 1 && mask <= 3 && floor(mask) == mask && path_det_arm((unsigned)mask);
    if (ok && !path_det_fast) {
        (void)path_det_fast_arm(1);
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
static int lua_path_determinism_status(lua_State *L) {
    char out[640];
    int n = accept_ui() ? path_det_status(out, sizeof(out)) : 0;
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_path_determinism_restamp(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && path_det_restamp_arm() ? 1 : 0);
    return 1;
}

/* Mass traffic: X4's two background passes, mass traffic and regions, run between the same two steps.
 * X4 kicks both at the end of each frame and never waits for them, so their results landed in frames that
 * depended on thread timing. The gate tick waits for each pass to end and keys its thread's RNG word for the
 * next pass. It holds the passes on the ticks off the stride, starts the region pass itself, and gives held
 * passes back when X4 tears the world down. Stop 100 (MT_STOP_REASON).
 * On in every session: the four switches below. History: docs/native/history/mass_traffic.md */

#ifndef X4MP_RUST_MASS_TRAFFIC /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c unless named; X4 calls the hooks through the page's slots).
 *   mt_arm, mt_region_arm(mode)     Lua gate.mass_traffic / gate.region_pass, UI thread, before frame 1
 *   mt_stride_arm(n)                Lua gate.pass_stride(n); mt_region_own_arm(): gate.region_pass_start()
 *   mt_join(tick, timeout)          every gate tick (main thread, before FrameTick), else stop 100; also
 *                                   session/join/join_passes.h at a joiner's admission
 *   mt_join_frame(tick, timeout, loading)  the gate tick's own join (mt_join; X4MP_TRAFFIC_NOWAIT defers)
 *   mt_late_finish(stopping)        core/gate/frame.h path_release's end: a deferred join collected
 *   mt_check(), mt_owned()          the gate tick's check, else stop 100; mt_restore(): at the stop
 *   mt_try_enter, mt_wait           X4: Zone::Move's TryEnter of the traffic lock; the frame-start wait
 *   mt_pose_release                 X4: the MoveWorker's release at its frame's end, before the kicks
 *   mt_quit_wait                    X4: the shutdown's wait for the MoveWorker (main thread)
 *   mt_teardown_watch()             presentation/render/render_midstep.h's frame wait, and mt_quit_wait
 *   mt_hold, mt_unhold, mt_ready    presentation/render/render_frames.h, session/join/
 *   mt_quiet_at(T, now), mt_quiet   session/join/join.h, join_lua.h: the hot join's quiet traffic
 *   mt_region_synced_now()          determinism/navigation/tempzone_order.h, on the region thread
 *   mt_pass_idle, mt_world_going    determinism/attention/region_camera.h and others
 *   mt_status, mt_region_status     Lua gate.mass_traffic_status, gate.region_pass_status
 * The Lua methods are in determinism/physics/mass_traffic/mass_traffic_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_mass_traffic        'sync' (default) | 'observe': the traffic pass joined, or only counted
 *   native_gate_region_pass         'sync' (default) | 'observe': the same for the region pass
 *   native_gate_pass_stride         2 (default; 1 when absent, at most 16): the passes run every Nth frame
 *   native_gate_region_pass_start   default on: the join starts the region pass itself
 *   native_gate_region_pass_start_test   test only: one slot keeps X4's own start
 *   X4MP_TRAFFIC_NOWAIT             environment, test switch, default off: 1 = both passes every frame,
 *                                   the frame join collected at the next path release; 2 = every frame */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/physics/mass_traffic/sites.h         the two shared calls: pins, CAS, page, their hooks
 *   determinism/physics/mass_traffic/passes.h        one pass at the gate tick: ready, RNG point, stalls
 *   determinism/physics/mass_traffic/hold.h          held passes and their give-back at a world teardown
 *   determinism/physics/mass_traffic/record.h        the region thread's wait for the park (tempzone record)
 *   determinism/physics/mass_traffic/region_start.h  the region pass started by the join
 *   determinism/physics/mass_traffic/quit.h          the shutdown's wait, so a quit in a held frame ends
 *   determinism/physics/mass_traffic/join.h          the gate tick's join, the quiet window, the stride
 *   determinism/physics/mass_traffic/patches.h       install and removal of the shared calls, the quit site
 *   determinism/physics/mass_traffic/pose.h          the view points' poses latched for the pass threads
 *   determinism/physics/mass_traffic/early.h         after this file (core/gate.c): the traffic pass begun inside the step
 *   determinism/physics/mass_traffic/install.h       arming, the tick check, restore
 *   determinism/physics/mass_traffic/rows.h          the camera hash and the two status rows */

#include "determinism/physics/mass_traffic/types.h"
#include "determinism/physics/mass_traffic/c_shared.h"

/* ---- Shared helpers ---- */

static int mt_fail(const char *why) {
    mt_stage = why;
    InterlockedIncrement64(&mt_failures);
    return 0;
}
/* X4MP_TRAFFIC_NOWAIT, read once when the shared patches go in (mt_install): unset defaults to 0
 * (synchronous join before noct_join/rid_frame, matching Rust join_apply.rs), '1' or '2' opts in. */
static void mt_nowait_prepare(void) {
    char value[4];
    const DWORD got = GetEnvironmentVariableA("X4MP_TRAFFIC_NOWAIT", value, sizeof(value));
    if (got == 1 && (value[0] == '1' || value[0] == '2')) {
        mt_nowait = (unsigned)(value[0] - '0');
    } else {
        mt_nowait = 0u;
    }
}
/* The stride the holds and the region start use: keep the session's pass stride active under nowait. */
static unsigned mt_stride_now(void) {
    return mt_stride;
}
/* A deferred join (X4MP_TRAFFIC_NOWAIT=1) not yet collected. */
static int mt_late_pending(void) {
    return InterlockedCompareExchange(&mt_late_running, 0, 0) != 0;
}
static void mt_pass_reset(mt_pass *p) {
    p->mode = MT_OFF;
    p->seeded = p->sampled = p->held = 0;
    p->joins = p->busy = p->unknown = p->absent = p->wait_us = p->max_wait_us = p->total_wait_us = 0;
    p->seeds = p->draws = p->total_draws = p->draws_unknown = p->word = p->seed = 0;
    p->stalls = p->stall_ms = p->stall_tick = 0;
    p->stall_rip = 0;
    p->stall_depth = 0;
    memset(p->stall_stack, 0, sizeof(p->stall_stack));
}

#include "determinism/physics/mass_traffic/sites.h"
#include "determinism/physics/mass_traffic/passes.h"
#include "determinism/physics/mass_traffic/hold.h"
#include "determinism/physics/mass_traffic/record.h"
#include "determinism/physics/mass_traffic/region_start.h"
#include "determinism/physics/mass_traffic/quit.h"
#include "determinism/physics/mass_traffic/join.h"
#include "determinism/physics/mass_traffic/patches.h"
#include "determinism/physics/mass_traffic/pose.h"
#include "determinism/physics/mass_traffic/install.h"
#include "determinism/physics/mass_traffic/rows.h"
#else
#include "determinism/physics/mass_traffic/rust.h"
#endif

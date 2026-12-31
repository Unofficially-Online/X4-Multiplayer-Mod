/* Traffic rows: mass traffic for every player's view, from the simulation, and rows of who queues ships.
 * X4's render pass queues and places traffic ships for what one client draws; this pass does it per player.
 * At a join every client restarts the zones' traffic in the same tick, as the session had it on.
 * Turn on: native_gate_traffic_views = 'view' arms it; on in every session. native_gate_traffic_rows: rows.
 * Limits: a zone a client renders but no pass visits, below attention 8 in the simulation, is not covered.
 * History: docs/native/history/traffic_rows.md */

#ifndef X4MP_RUST_TRAFFIC_ROWS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Two groups of the region camera, whose call stubs lead here. The pass (tp_): at Zone::Move's ready check,
 * X4's render-pass traffic update runs once for every view point in the zone's sector, with a view the gate
 * builds; its relative transforms come from the simulation, its draws are skipped. The render pass's own
 * writes are skipped in 'view'. The join's restart marks every active traffic object at one tick, and a
 * joiner switches on what the session had on. The queue rows (tq_) are diagnostic. */

/* Entry points (called by X4 through the region camera's stubs unless named).
 *   tq_check(network, zone)      Zone::Move's ready check: restart, quiet window, X4's check, the pass
 *   tq_sim, tq_late, tq_tracked, tq_arrive        Zone::Move's and the render pass's queues (rows)
 *   tp_relative_a/b/c, tp_place_a/b, tp_filter_call, tp_draw   the render pass's calls, routed
 *   tq_early_stub_bytes, tp_hook_stub_bytes      region_camera.h's stub builder, at install
 *   tp_build_dump, tp_thread_word                region_camera.h's activation (rows)
 *   tq_reset(), tp_reset()       region_camera.h's arm
 *   tp_settle()                  path_stamp.h's place before every release of the pathing pass: kept targets
 *   tp_mode                      set by lua_region_camera (region_camera/region_camera_lua.h)
 *   tp_rebuild_tick              set by session/join/join.h at the join's boundary after T+1
 *   tp_active_state, tp_active_restore            session/join/join_lua.h: the saver's notes, the joiner's
 *   tp_status(out, size)         the region camera's row (traffic_pass=) and gate.traffic_pass_status */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_traffic_views          'view' (default): the pass writes; 'observe' | 'block'
 *   native_gate_traffic_rows           diagnostic: the queue rows
 *   X4MP_TRAFFIC_SUM                   0 leaves out the sums of members.h and lanes.h (default on)
 *   native_gate_viewpoint_policy_rows  diagnostic: where the rows go
 * No stop reason of its own (the region camera's). */

/* Parts, in determinism/attention/traffic_rows/, in include order (each needs only the ones above it):
 *   queue.h          queue rows (diagnostic) and the network walk
 *   members.h        the running sum over every network's members (traffic_members=)
 *   pass.h           the pass over every view point, with its join watch
 *   restart.h        a join's traffic restart and the ready check
 *   lanes.h          the running sum over the lanes of every object switched on (traffic_lanes=)
 *   render_queues.h  the render pass's queues
 *   switch_rows.h    what a switch-on built (rows, diagnostic)
 *   settle.h         a craft's new target, put right behind the step's orders
 *   routed.h         the render pass's calls, routed
 *   status.h         the traffic_pass= status value */

#include "determinism/attention/traffic_rows/types.h"
#include "determinism/attention/traffic_rows/c_shared.h"
static int tp_ours(void) {
    const DWORD t = tp_thread;
    return t && t == GetCurrentThreadId();
}
/* What a writing call skips: ours in 'observe', the render pass's in 'view'. */
static int tp_skip(int ours) {
    return ours ? tp_mode == TP_OBSERVE : tp_mode == TP_VIEW;
}
/* X4MP_PICTURE_STILL, read at the arm (c_shared.h): "0" holds the times, anything else writes nothing; 't' and a
 * number up to 255 behind it: the milliseconds of tp_stretch. */
static void tp_switch(void) {
    char text[8];
    const DWORD got = GetEnvironmentVariableA("X4MP_PICTURE_STILL", text, sizeof(text));
    const unsigned length = got < sizeof(text) ? (unsigned)got : 0;
    unsigned at = 0, ms = 0;
    text[length] = 0;
    while (at < length && text[at] != 't') {
        at++;
    }
    tp_still = at == 1 && text[0] == '0' ? 0 : 2;
    if (at < length) {
        at++;
    }
    while (text[at] >= '0' && text[at] <= '9') {
        ms = ms * 10 + (unsigned)(text[at++] - '0');
    }
    tp_stretch = (!text[at] || text[at] == 't') && ms <= 255 ? ms : 0;
}
static void tp_members_reset(void); /* members.h */
static void tp_lanes_reset(void);   /* lanes.h */
static void tp_reset(void) {
    tp_switch();
    tp_members_reset();
    tp_lanes_reset();
    tp_mode = TP_OFF;
    tp_thread = 0;
    tp_render_state.skip = tp_render_state.only = 0;
    tp_render_state.calls = tp_render_state.held = tp_render_state.full = 0;
    tp_render_state.kept = tp_render_state.own = tp_render_state.refused = tp_render_state.met = 0;
    tp_zones = tp_calls = tp_place_skipped = tp_filter_skipped = tp_draw_skipped = tp_relative = tp_grown = 0;
    tp_near = tp_near_apart = 0;
    tp_kept_count = 0;
    tp_turned_kept = tp_turned_righted = tp_turned_left = tp_turned_step = tp_turned_full = 0;
    tp_turned_metres = 0;
    for (unsigned k = 0; k < 2; k++) {
        tp_late[k] = tp_early[k] = tp_place[k] = tp_filter[k] = 0;
    }
}

#include "determinism/attention/traffic_rows/queue.h"
#include "determinism/attention/traffic_rows/members.h"
#include "determinism/attention/traffic_rows/pass.h"
#include "determinism/attention/traffic_rows/restart.h"
#include "determinism/attention/traffic_rows/lanes.h"
#include "determinism/attention/traffic_rows/render_queues.h"
#include "determinism/attention/traffic_rows/switch_rows.h"
#include "determinism/attention/traffic_rows/settle.h"
#include "determinism/attention/traffic_rows/routed.h"
#include "determinism/attention/traffic_rows/status.h"
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/attention/traffic_rows/rust_check.h"
#endif
#else
#include "determinism/attention/traffic_rows/rust.h"
#endif

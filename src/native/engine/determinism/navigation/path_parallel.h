/* Parallel pathing: X4's pathing pass on the pathing thread and helper JobThreads, with the inline result.
 * The inline mode runs every agent on one thread, and the MoveWorker waited about a third of a step for it.
 * Agents that read each other (a formation, a batch's unkeyed draws) run as one group, in the inline order.
 * Events are spliced in the inline order, so PCs with and without it compute the same world.
 * Keyed turns: a far ship's full update comes by its own key, not by its place among all ships.
 * On in every session: native_gate_path_parallel = 7 helpers, native_gate_path_keyed = 5 (alike on every PC).
 * Limits: Windows only, off on the host of a mixed Linux game. Stop reason 242.
 * History: docs/native/history/path_parallel.md */

#ifndef X4MP_RUST_PATH_PARALLEL /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * RunPass's queue calls are only recorded (the travel module's QueueJob hook), and its barrier wait goes
 * through a slot of a page near the image to ppar_wait. There, on the pathing thread: the walk (tasks,
 * cheap flags, cursors), the keys (shared with the helpers queued on X4's JobThreadManager), the groups by
 * union-find over formation links and unkeyed batches, the groups run largest first, then the splices, the
 * walk check, the cursors and the barrier. A pass the walk cannot lay out runs as the inline mode runs it. */

/* Entry points (callers in core/gate.c unless named).
 *   ppar_arm(helpers, order)          gate.path_parallel: UI thread before the first admitted frame, after
 *                                     the travel module and the budget
 *   ppar_keyed_arm(P, deal, ...)      gate.path_keyed: right after it
 *   ppar_on(), ppar_record(payload)   travel_determinism.h's QueueJob hook: pathing thread, RunPass's loop
 *   ppar_wait(handle, ms)             called by X4 through the re-pointed barrier wait: pathing thread
 *   ppar_pass(manager)                path_pass.h: its own pass, under the manager's write lock
 *   ppar_fail, ppar_tls_here, ppar_tables, ppar_map_get, ppar_jobs, ppar_tasks, ppar_ntasks   path_pass.h
 *   ppar_jobs, ppar_pass_batches      path_stamp.h
 *   ppar_readers_enter, ppar_readers_leave   determinism/attention/region_camera.h
 *   ppar_check()                      every gate tick: 0 (stop 242) on a failure or a changed site
 *   ppar_owned()                      the gate's checks of every patched site
 *   ppar_overlaps, ppar_unpatch_copy  fp_patch_view: other modules' pins see X4's bytes
 *   ppar_restore()                    at the stop
 *   ppar_picture_wait()               core/gate's C path release, before the join wait (X4MP_PICTURE=4; C: none)
 *   ppar_pipe_before, _begin, _plain, _rest, _joined   core/gate's C path_release; ppar_pipe_stop: its finish
 *                                     (X4MP_PIPE_PATH, Rust perf/pipe_path; C: none)
 *   ppar_picture_presented()          render_midstep's C present mark, after every present (C: none)
 *   ppar_ui_thread_*                  ui_replay's C install/uninstall/pass/ui_move bridge (X4MP_UI_THREAD/OWN_UI)
 *   ppar_status(out, capacity)        gate.path_parallel_status: the PATH_PARALLEL row
 *   ppar_installed                    the gate's restore check; path_pass.h, path_stamp.h, join/join.h
 * Defined here because this file comes first: path_budget's pbud_n and pbud_installed, path_pass's
 * ppass_manager and timing, path_stamp's ppar_lists_event. Writes the travel module's join timing.
 * Tests (tests/test_path_parallel.h): ppar_*_override, ppar_key_chunk.
 * The gate.* methods are in determinism/navigation/path_parallel/path_parallel_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_path_parallel         on: 7 helpers (0..31, true: 7); needs travel_determinism and
 *                                     path_budget, not travel_snapshot. Off on the host of a mixed Linux game
 *   native_gate_path_parallel_order   setting: 'size' (largest first); 'forward' and 'reverse' are tests
 *   native_gate_path_parallel_test    test: {slot, H[, order]}, that client's helpers and order
 *   native_gate_path_keyed            on: P = 5 (1..16), alike on every PC; off in a mixed Linux game
 *   native_gate_path_keyed_test       diagnostic: {N, P1, P2, ..} steps in turns of N with each P
 *   native_gate_path_deal             diagnostic, off: N, the pass as dealt every N steps into a file
 * Stop reason 242 (PPAR_STOP_REASON); stage= names the failure: batches, batch, tls, inline, keyed_inline,
 * batch_changed, site_changed, pass_site, pass_tail, or one of path_pass.h's.
 * Status PATH_PARALLEL: the last pass's agents, groups, members and timings, their sums and maximum, the
 * helpers, the members' order hash, inline=, lean, hints, the keyed part (keyed=, turns=, alt=), failures. */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/navigation/path_parallel/state.h     X4 facts, constants, types, shared and own state
 *   determinism/navigation/path_parallel/tables.h    tables, timing and the keyed turns
 *   determinism/navigation/path_parallel/deal.h      the deal file (diagnostic) and recording the batch jobs
 *   determinism/navigation/path_parallel/walk.h           the walk: every batch's agents
 *   determinism/navigation/path_parallel/groups.h         the groups run; UpdateBatch's bookkeeping
 *   determinism/navigation/path_parallel/pass.h           the pass
 *   determinism/navigation/path_parallel/install.h   the patch, original-byte view, pins, arm, check
 *   determinism/navigation/path_parallel/status.h    the status row */

#include "determinism/navigation/path_parallel/state.h"
#include "determinism/navigation/path_parallel/tables.h"
#include "determinism/navigation/path_parallel/deal.h"
#include "determinism/navigation/path_parallel/walk.h"
#include "determinism/navigation/path_parallel/groups.h"
#include "determinism/navigation/path_parallel/pass.h"
#include "determinism/navigation/path_parallel/install.h"
#include "determinism/navigation/path_parallel/status.h"
#else
#include "determinism/navigation/path_parallel/rust.h"
#endif

/* Nav meshes: X4's interior nav helpers of stations and ships, published on the same tick on every PC.
 * X4 builds them on its own thread, so a station's people appeared on a different tick on each PC.
 * Builds start and copy their input only inside the gate's join; the rest of the work runs off the tick.
 * The result is published at the first join every playing client has built it; a receipt joins the digest.
 * On in every session: native_gate_nav_mesh 'async', _pose 'sim', _release 'agreed'. Stop reason 186.
 * Diagnostic: native_gate_nav_mesh_watch (request and geometry rows). Limits: Windows gate only.
 * History: docs/native/history/nav_mesh.md */

#ifndef X4MP_RUST_NAV_MESH /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Eleven X4 call sites go through stubs to this module: the cache thread's two builds and its wait, the
 * gather, the publish, the tiles, the rebuild's event and the gather's two pose calls. The thread takes an ID
 * only inside a join T; a busy ID waits for a later join. With 'sim' poses the gather runs there, on the
 * join's thread, at the join's game time. The rest of the build runs in the background. Its publish, tile
 * swaps and event wait for the release join R: the first admission every playing client reported it done. */

/* Entry points (callers in core/gate.c unless named).
 *   nmesh_set_model, nmesh_set_pose,      gate.nav_mesh: UI thread, before the first admitted frame; the
 *   nmesh_set_release, nmesh_arm(mode)    probe arms again after a UI reload (the same values are accepted)
 *   nmesh_watch_arm()                     gate.nav_mesh_watch (diagnostic): after the arming
 *   nmesh_slow_ms                         gate.nav_mesh_slow writes it (test knob)
 *   nmesh_join(tick, NMESH_JOIN_MS)       main thread, every gate tick, after the nav octree join; on failure
 *                                         nmesh_open_builds and stop 186 (testable core: nmesh_join_with)
 *   nmesh_check(), nmesh_owned()          the tick check (its turn, or a failure); the gate's owned checks
 *   nmesh_restore()                       at the stop
 *   nmesh_report_text, nmesh_agree_text   gate.nav_mesh_report / _agree: the 'navmesh' input section and its
 *                                         admission (MoveWorker)
 *   nmesh_frame_text                      gate.nav_mesh_frame: the receipt for the declared state, every tick
 *   nmesh_window_at(T)                    gate.nav_mesh_window: every session client at a hot join's save
 *   nmesh_join_state, nmesh_join_adopt    session/join/join.h: the saver's package, the joiner's admission
 *   nmesh_status, nmesh_row_text,         gate.nav_mesh_status / _row / _req_row / _geom_row
 *   nmesh_req_row_text, nmesh_geom_row_text
 *   nmesh_installed, nmesh_failures       read by core/gate.c; nmesh_skipped by session/join/join.h
 * X4 calls through the sites: nmesh_generate, nmesh_regenerate, nmesh_wait (the cache's thread),
 * nmesh_gather, nmesh_hier, nmesh_part_pose, nmesh_publish, nmesh_tile_generate, nmesh_tile_rebuild,
 * nmesh_post. The watch: nmesh_req_entry (any thread asking for a rebuild) and nmesh_bounds_entry (the
 * gather's thread). Tests: nmesh_tls, the nmesh_*_call pointers, nmesh_exists, nmesh_wait_on, nmesh_run.
 * The gate.* methods are in determinism/navigation/nav_mesh/nav_mesh_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_nav_mesh            on: 'async'; 'sync' builds inside the join; 'observe' only writes rows
 *   native_gate_nav_mesh_pose       on: 'sim' (simulation poses in the gather); 'stock' X4's published poses
 *   native_gate_nav_mesh_release    on: 'agreed' (protocol 3 input wire), with sector loading 'apart' of it; 'model' releases
 *                                   at T + K
 *   native_gate_nav_mesh_model      'base:geom:tile:safety:kmin:kmax:sync:coalesce[:pair]'; unset: built in
 *   native_gate_nav_mesh_watch      diagnostic: NAV_MESH_REQ_ROW and NAV_MESH_GEOM_ROW
 *   native_gate_nav_mesh_slow_ms    test only, with _slow_slot: that slot's background builds wait longer
 * Stop reason 186 (NMESH_STOP_REASON), named by stage=: site_changed, block_changed (a pin), join_timeout,
 * build_busy (a build asleep on the busy sets inside a join), join_full, counts, cache, time, shutdown,
 * reset, tiles. A stop opens the builds before the sites go back.
 * Status: NAV_MESH (nmesh_status: builds, gate, joins, receipt, async, model, pose, watch, agreement, stage);
 * rows NAV_MESH_ROW per build, NAV_MESH_REQ_ROW and NAV_MESH_GEOM_ROW (the watch). */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/navigation/nav_mesh/facts.h         X4's functions, call sites and pinned blocks
 *   determinism/navigation/nav_mesh/state.h         modes, limits, the module's state and small helpers
 *   determinism/navigation/nav_mesh/model.h         the release model (pure; tested)
 *   determinism/navigation/nav_mesh/receipt.h       the receipt and the hot join's terms
 *   determinism/navigation/nav_mesh/thread_gate.h   the cache thread's gate
 *   determinism/navigation/nav_mesh/watch.h         gather hash; request and geometry rows (diagnostic)
 *   determinism/navigation/nav_mesh/gather.h        the gather and simulation poses
 *   determinism/navigation/nav_mesh/release.h       tiles, publish and event at the release
 *   determinism/navigation/nav_mesh/build.h         a build
 *   determinism/navigation/nav_mesh/agreed.h        the 'agreed' release
 *   determinism/navigation/nav_mesh/owned.h         the plans of a sector one PC works out for all
 *   determinism/navigation/nav_mesh/in_turn.h       and that everybody's have their turn before them
 *   determinism/navigation/nav_mesh/join.h          the join
 *   determinism/navigation/nav_mesh/install.h       sites, stubs, pins, arm, check, restore
 *   determinism/navigation/nav_mesh/rows.h          rows and status */

#include "determinism/navigation/nav_mesh/facts.h"
#include "determinism/navigation/nav_mesh/state.h"
#include "determinism/navigation/nav_mesh/types.h"
#include "determinism/navigation/nav_mesh/helpers.h"
#include "determinism/navigation/nav_mesh/model.h"
#include "determinism/navigation/nav_mesh/receipt.h"
#include "determinism/navigation/nav_mesh/thread_gate.h"
#include "determinism/navigation/nav_mesh/watch.h"
#include "determinism/navigation/nav_mesh/gather.h"
#include "determinism/navigation/nav_mesh/release.h"
#include "determinism/navigation/nav_mesh/build.h"
#include "determinism/navigation/nav_mesh/agreed.h"
#include "determinism/navigation/nav_mesh/owned.h"
#include "determinism/navigation/nav_mesh/in_turn.h"
#include "determinism/navigation/nav_mesh/join.h"
#include "determinism/navigation/nav_mesh/install.h"
#include "determinism/navigation/nav_mesh/rows.h"
#else
#include "determinism/navigation/nav_mesh/rust.h"
#endif

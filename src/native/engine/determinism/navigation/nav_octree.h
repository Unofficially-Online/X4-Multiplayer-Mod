/* Nav octrees: X4's navigation octrees of objects, shown on the same tick on every PC.
 * X4 builds them on a thread of its own, and users see one when its build ends: a time that differs per PC.
 * The gate hides a new octree until every playing client reports it built (the input wire), then shows it.
 * A build reads its object's parts from a snapshot taken at the next join: every PC builds the same octree.
 * On in every session: native_gate_nav_octree 'agreed' and _snapshot (other modes: observe, sync, deadline).
 * With sector loading on this ends when the players are in different sectors for the first time: the PCs then ask for
 * different octrees, and each shows its own as soon as it is built.
 * Limits: objects without a portable key show natively. Stop reason 137.
 * History: docs/native/history/nav_octree.md */

#ifndef X4MP_RUST_NAV_OCTREE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Stubs at 17 X4 call sites send the builder thread's pops, builds and new octrees, the requests, the
 * invalidations and four lookups through this module. A request opens a record; a finished build's octree is
 * hidden, and a lookup reads a hidden octree as absent. Each gate join (main thread, MoveWorker parked) gives
 * the frame's new records the next indices in (class, portable key, flag) order and captures their snapshots.
 * Each client reports every tick which indices it built; an index every playing slot covers is agreed at the
 * admission and shows at that tick's join. Builder slot 1, through its vtable entry, reads the snapshot. */

/* Entry points (callers in core/gate.c unless named).
 *   noct_arm(mode, delay, snapshot)      gate.nav_octree: UI thread (the MoveWorker), before the first
 *                                        admitted frame, from the probe; an identical rerun returns 1
 *   noct_join(tick, NOCT_JOIN_MS)        each gate tick, main thread, MoveWorker joined, after mt_join
 *   noct_open_builds()                   when that join fails, before stop 137
 *   noct_check()                         main thread, on its check turn or after a failure; else stop 137
 *   noct_owned()                         the gate's checks of every patched site
 *   noct_failures                        read by the gate's tick check
 *   noct_restore()                       at the stop: opens the builds and shows every hidden octree first
 *   noct_report_text(out, cap)           gate.nav_octree_report: the 'octree' input section, each tick
 *   noct_agree_text(tick, clients, ...)  gate.nav_octree_agree: each admission, MoveWorker; the OCT_1 receipt
 *   noct_status, noct_row_text,          gate.nav_octree_status, _row, _lookup_row: the probe's rows
 *     noct_look_text
 *   noct_join_export, _export_shown      session/join/join.h: the saver's capture
 *   noct_join_adopt, _adopt_shown        session/join/join.h: the joiner's admission, main thread
 *   noct_join_replay_until               set by session/join/join.h at the admission and at the handover
 *   noct_installed, noct_mode            join.h's audit
 *   noct_pop, noct_build                 called by X4 through the stubs: the builder thread's loop
 *   noct_octree, noct_existing           called by X4 through the stubs inside a build: the builder thread,
 *                                        or a join's inline build on the main thread
 *   noct_request, noct_invalidate,       called by X4 through the stubs on the requesting, invalidating and
 *     noct_get                           looking-up threads (requests: usually the MoveWorker)
 *   noct_slot1                           called by X4 through the swapped vtable entry, inside a build
 * Tests (tests/test_nav_octree.h) call the _with variants and set noct_view_override, noct_join_request_test
 * and noct_join_get_test.
 * The gate.* methods are in determinism/navigation/nav_octree/nav_octree_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_nav_octree           on: 'agreed', needs native_gate_world_identities and the protocol 3
 *                                    wire; other modes: 'observe', 'sync', 'deadline'
 *   native_gate_nav_octree_snapshot  on: true, each build from its object's join snapshot (alone: 'observe')
 *   native_gate_nav_octree_delay     'deadline' only: ticks from request to showing, 1..3600 (probe: 30)
 * Stop reason 137 (NOCT_STOP_REASON): a site, a pinned block or the slot 1 entry changed, a join timed
 * out, or a table filled up; stage= names it.
 * Status: noct_status, NAV_OCTREE each tick and NAV_OCTREE_STOP at the stop: builds, joins, records, hidden
 * octrees, agreement, lookups, snapshots, join_native=, view_ask=, models= and trees= (models.h), shapes= and now= (shapes.h), apart=1 once the players were in different
 * sectors, and replay_inline= on replay. Rows
 * NAV_OCTREE_ROW per shown octree (noct_row_text) and NAV_OCTREE_LOOKUP (noct_look_text); receipt
 * OCT_1|tick|shown|agreed|assigned|keys, OCT_1|apart from the first split on. The keys hash includes each
 * assignment tick. */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/navigation/nav_octree/facts.h      X4's functions, call sites and pinned blocks
 *   determinism/navigation/nav_octree/state.h      limits, modes, states and the module's state
 *   determinism/navigation/nav_octree/records.h    records and hidden octrees
 *   determinism/navigation/nav_octree/lookups.h    lookup and invalidation rows
 *   determinism/navigation/nav_octree/models.h     one object's parts for all objects of a model
 *   determinism/navigation/nav_octree/snapshot.h   the input snapshot
 *   determinism/navigation/nav_octree/shapes.h     the shapes of the stations, and what changed about them
 *   determinism/navigation/nav_octree/turns.h      which request the builder thread takes next
 *   determinism/navigation/nav_octree/hooks.h      X4's build, request, invalidation and lookup
 *   determinism/navigation/nav_octree/own.h        what is this PC's own while a sector has an owner
 *   determinism/navigation/nav_octree/agreed.h     agreement through the input wire
 *   determinism/navigation/nav_octree/hot_join.h   the hot join
 *   determinism/navigation/nav_octree/joins.h      the joins
 *   determinism/navigation/nav_octree/told.h       what an owner has in its sector, told to the others
 *   determinism/navigation/nav_octree/install.h    sites, pins, arm, check, restore
 *   determinism/navigation/nav_octree/rows.h       rows and status */

#include "determinism/navigation/nav_octree/types.h"
#include "determinism/navigation/nav_octree/records.h"
#include "determinism/navigation/nav_octree/lookups.h"
#include "determinism/navigation/nav_octree/models.h"
#include "determinism/navigation/nav_octree/snapshot.h"
#include "determinism/navigation/nav_octree/shapes.h"
#include "determinism/navigation/nav_octree/turns.h"
#include "determinism/navigation/nav_octree/hooks.h"
#include "determinism/navigation/nav_octree/own.h"
#include "determinism/navigation/nav_octree/agreed.h"
#include "determinism/navigation/nav_octree/hot_join.h"
#include "determinism/navigation/nav_octree/joins.h"
#include "determinism/navigation/nav_octree/told.h"
#include "determinism/navigation/nav_octree/install.h"
#include "determinism/navigation/nav_octree/rows.h"
#else
#include "determinism/navigation/nav_octree/rust.h"
#endif

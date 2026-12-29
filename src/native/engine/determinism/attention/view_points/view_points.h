/* View points: X4's attention level from every player's ship, the same on every PC.
 * X4 simulates an object in more detail (physics bodies, AI, bullet tests) the nearer it is to the local
 * player and camera, so two PCs would simulate two different worlds. Here an object's level is the highest it
 * would have near any player's ship, from a list of ships latched each step that is the same on every PC.
 * On in every session: native_gate_view_points = 'players'. 'observe' computes both and keeps X4's own level.
 * History: docs/native/history/view_points.md */

#ifndef X4MP_RUST_VIEW_POINTS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * X4 computes a level in one virtual function (vtable slot 703), called from SetAttention. Its
 * implementations read the player and the cameras from the global universe record. While we evaluate, those
 * reads see a stand-in record whose player is one view point and which has no cameras. We evaluate once per
 * view point and keep the highest. When a view point moves, the levels up its chain of parents are
 * recomputed, so far zones follow it too. */

/* Entry points, in the order a session uses them (callers in core/gate.c unless named).
 *   view_arm(mode)                 before the first step: check X4's code, install the patches
 *   view_frame(tick)               step slot 6 of every admitted step: latch the view points
 *   view_frame_latch(tick, 0)      session/join/join_passes.h: a joiner's latch, without a refresh
 *   view_check()                   every gate tick: patches and X4's code unchanged, else stop 97
 *   view_restore()                 at the stop: X4's bytes back
 *   view_attention(object)         called by X4: the rewritten slot-703 call in SetAttention
 *   view_active_answer(o, l, p)    called by X4: the rewritten slot-688 call in SetAttention
 *   view_connect_attention(o, l)   called by X4: the rewritten SetAttention call in ConnectTo
 *   view_ui_scope()                other modules: which client-local scope the frame thread is in
 *   view_as_original(...)          players/slots/pilot_room_attention.h: X4's code, our sites read as X4's
 *   view_status(out, size)         the VIEW_POINTS status row */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_view_points          'players' (default) | 'observe'
 *   native_gate_view_points_source   'ship' (default) | 'player': the view point without pilot slots
 *   native_gate_view_present         default on: a slot nobody is at is no view point
 *   native_gate_view_triggers        'block' (default) | 'observe': camera and cutscene triggers kept out
 *   native_gate_view_ui              'block' (default) | 'observe': one client's own evaluations kept out
 *   native_gate_view_rows            diagnostic: one row per changed level, and a table of callers
 *   native_gate_view_points_mask     measurement: leave pilot slots out (bit k-1 = slot k)
 *   native_gate_phantom_players      measurement: up to 16 more view points riding ships on routes */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/attention/view_points/types.h     the module's types and constants (no variable, no function)
 *   determinism/attention/view_points/sites.h     the X4 code we patch (x4/patch.h sites) and its writes
 *   determinism/attention/view_cameras.h          simulation cutscene cameras as viewers (own module)
 *   determinism/attention/view_points/rows.h      diagnostic rows and the callers table
 *   determinism/attention/view_points/filters.h   evaluations kept out: camera triggers and client-local scopes
 *   determinism/attention/view_points/kept_end.h  how a question that was kept out ends
 *   determinism/attention/view_points/neighbours.h  the zones beside the one a view point comes into
 *   determinism/attention/view_points/evaluate.h  one object's level over all view points
 *   determinism/attention/view_points/refresh.h   recompute levels up a chain of parents
 *   determinism/attention/view_points/connect.h   a view point's new parent is raised first
 *   determinism/attention/view_points/install.h   arm, per-tick check, restore
 *   determinism/attention/view_points/phantoms.h  phantom players
 *   determinism/attention/view_points/latch.h     which objects are view points this step
 *   determinism/attention/view_points/status.h    the status row */

/* ---- Shared by the parts ---- */

#include "determinism/attention/view_points/types.h"

/* Mode and lifecycle. Shared: other modules and the gate read these. */
static int view_mode, view_installed;
static volatile LONG view_active;
static volatile LONG64 view_failures;                     /* failed checks */
static view_set_attention_fn view_set_attention_override; /* tests only; NULL calls X4's SetAttention */
static struct view_points_arming view_points_arming = {.stage = "idle"};

/* One lock serializes evaluations and the latch: they share the stand-in record. */
static CRITICAL_SECTION view_lock;
static int view_lock_ready;

/* The latched view set: written by the latch, read by every evaluation. Shared: other modules read it. */
static x4_component view_points[VIEW_MAX];
static unsigned view_count, view_latched;
static uint64_t view_ids[VIEW_MAX];
static struct view_points_latched view_points_latched;

/* Phantom players' ships, latched with the view points (determinism/attention/view_points/phantoms.h). */
static struct view_points_phantom_set view_points_phantom_set;

/* Counters of the status row. Shared: view_tick (players/slots/pilot_join.h) and view_depth (tests). */
static uint64_t view_tick = UINT64_MAX; /* the step the frame counters are of */
static unsigned view_depth;            /* evaluations in progress on this thread */
static struct view_points_counts view_points_counts;

/* Our page near X4's image, and the state of the sites (sites.h). Shared: view_page (view cameras, tests). */
static unsigned char *view_page;
static struct view_points_sites view_points_sites = {.connect_on = 1};

#include "determinism/attention/view_points/slot_parent.h"
#include "determinism/attention/view_points/sites.h"
#else
#include "determinism/attention/view_points/rust.h"
#endif
#include "determinism/attention/view_cameras.h"
#ifndef X4MP_RUST_VIEW_POINTS
#include "determinism/attention/view_points/rows.h"
#include "determinism/attention/view_points/filters.h"
#include "determinism/attention/view_points/kept_end.h"
#include "determinism/attention/view_points/neighbours.h"
#include "determinism/attention/view_points/evaluate.h"
#include "determinism/attention/view_points/refresh.h"
#include "determinism/attention/view_points/connect.h"
#include "determinism/attention/view_points/install.h"
#include "determinism/attention/view_points/phantoms.h"
#include "determinism/attention/view_points/latch.h"
#include "determinism/attention/view_points/status.h"
#endif

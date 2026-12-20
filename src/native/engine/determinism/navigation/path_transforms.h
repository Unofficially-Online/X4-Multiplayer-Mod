/* Path transforms: the pathing jobs read the simulation's transforms, not one client's view caches.
 * Off the MoveWorker, X4's transform of one object in another's frame is composed from the render's published
 * caches, which differ per client. Five pathing calls, the route calculator's two and the steering step's
 * two dock calls go through stubs: on a pathing job inside a joined pass, the result is composed up the live
 * parent chain at the pass's game time ('sim'), or by X4's own pathing walk for the dock calls; a route call
 * so when the chain holds an object without an Agent (a drifting wreck or ice fragment). 'observe' compares.
 * On in every session: native_gate_path_transforms = 'sim' (needs serial pathing). Stop reason 180.
 * Diagnostics: PATH_TRANSFORMS rows, dock rows, the row window. Windows gate (Linux: linux/gate_path*.h).
 * History: docs/native/history/path_transforms.md */

#ifndef X4MP_RUST_PATH_TRANSFORMS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each site's call goes to a stub on a page near the image, which jumps to its hook. On a pathing job in a
 * joined pass (no view, admitted frame), with b a live ancestor of a, a chain holding an object without an
 * Agent is composed by GetTransformRelativeTo at the pass time. Spans of spaces only, a link with a
 * NavigationController and every call outside a pass keep X4's call. The dock sites run X4's pathing walk.
 * 'all' also composes spans of spaces, and calls where b is not above a through their common ancestor. */

/* Entry points (callers in core/gate.c unless named).
 *   ptf_arm(mode)                       gate.path_transforms: UI thread, before the first admitted frame,
 *                                       with the serial pathing join installed
 *   ptf_window(from, to)                gate.path_transforms(mode, from, to): the row window, before arming
 *   ptf_window_all_arm()                gate.path_transforms_rows_all: before arming
 *   ptf_dock_rows_arm()                 gate.path_transforms_dock_rows: before arming
 *   ptf_hook0 .. ptf_hook15             called by X4 through the page's stubs at the sixteen sites: pathing
 *                                       jobs and the Steering step, on any thread that runs them
 *   ptf_gate_note(model, time, cheap)   determinism/flight/flight.h: the start of every Steering update
 *   ptf_check()                         every gate tick: no failure and the sites ours, else stop 180
 *   ptf_owned()                         the gate's checks of every patched site
 *   ptf_overlaps, ptf_unpatch_copy      fp_patch_view: other modules' pins see X4's bytes
 *   ptf_restore()                       at the stop
 *   ptf_status, ptf_row_text, ptf_rows  gate.path_transforms_status, gate.path_transforms_row
 *   ptf_installed                       the gate's restore check; session/join/join.h
 *   ptf_ref, ptf_ref_text, ptf_hier_fn, ptf_gtr_fn, PTF_HIER, PTF_GTR   shared with
 *                                       determinism/physics/body_pose.h and presentation/ui/map_fresh.h
 * Reads agent_current (agent.h) and flight_current_model, flight_current_slot (flight.h): the stepping ship.
 * Tests (tests/test_path_transforms.h) replace X4's functions, the TLS block and the banks: ptf_*_native,
 * ptf_test_tls, ptf_test_bank, ptf_test_read_bank.
 * The gate.* methods are in determinism/navigation/path_transforms/path_transforms_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_path_transforms             on: 'all+outside' (the default since 0.27.0): as 'all', and
 *                                           the pathing sites' calls outside a pass composed at the thread's
 *                                           game time (outside_composed=); 'sim' pass jobs only (the default
 *                                           before); 'observe' compares; 'all' spaces and siblings too
 *   native_gate_path_transforms_rows        diagnostic: {from, to}, the row window (at most 600 ticks)
 *   native_gate_path_transforms_dock_rows   diagnostic: dock rows, dock gate rows, the ship in every row
 *   native_gate_path_transforms_rows_all    diagnostic: the window also rows every call left to X4's caches
 * Stop reason 180 (PTF_STOP_REASON): a failed call (pass time, compose, dock walk), a changed site or page.
 * Status: mode, installed, restored, stage, the outcome counts, rows, dropped, failures, dock_agents,
 * siblings, parents=calls/differing, time, sites=name:calls. Rows: PATH_TRANSFORMS (ptf_row_text). */

/* Parts, in include order (each needs only the ones above it):
 *   determinism/navigation/path_transforms/types.h       X4 facts, sites, modes, limits and records
 *   determinism/navigation/path_transforms/state.h       state
 *   determinism/navigation/path_transforms/chains.h      portable keys, live chains and the rows of a call
 *   determinism/navigation/path_transforms/compose.h     composition
 *   determinism/navigation/path_transforms/dock_rows.h   dock rows and dock gate rows (diagnostic)
 *   determinism/navigation/path_transforms/sites.h       row text and the call of a site
 *   determinism/navigation/path_transforms/install.h     the stubs' page, original bytes, arm, check
 *   determinism/navigation/path_transforms/status.h      the status row */

#include "determinism/navigation/path_transforms/types.h"
#include "determinism/navigation/path_transforms/state.h"
#include "determinism/navigation/path_transforms/chains.h"
#include "determinism/navigation/path_transforms/compose.h"
#include "determinism/navigation/path_transforms/dock_rows.h"
#include "determinism/navigation/path_transforms/sites.h"
#include "determinism/navigation/path_transforms/install.h"
#include "determinism/navigation/path_transforms/status.h"
#else
#include "determinism/navigation/path_transforms/rust.h"
#endif

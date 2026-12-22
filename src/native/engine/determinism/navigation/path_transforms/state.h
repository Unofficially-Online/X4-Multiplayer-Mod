/* Path transforms, part: state (the facts, sites, modes, limits and records: types.h). */

/* ---- State ---- */

/* Test hooks (NULL in the game). */
static ptf_walk_fn ptf_walk_native; /* tests only: replaces 0xe8a110 */
static ptf_hier_fn ptf_hier_native; /* tests only: replaces 0x3dde10 */
static ptf_gtr_fn ptf_gtr_native; /* tests only: replaces 0x3db8a0 */
static unsigned char *ptf_test_tls; /* tests only: the calling thread's TLS block */
static const uint32_t *ptf_test_bank; /* tests only: the bank index */
static const uint32_t *ptf_test_read_bank; /* tests only: the read bank */
/* Set on the UI thread at arm and restore; ptf_done: a bit per patched site; ptf_avoid_walks_done: a bit per
 * patched AvoidanceCacheRefresh live-parent walk hop. A failed call sets the stage. */
static int ptf_mode, ptf_installed, ptf_restored;
static unsigned ptf_done, ptf_avoid_walks_done;
static volatile LONG ptf_active;
static unsigned char *ptf_page;
static const char *ptf_stage = "idle";
/* Interlocked counters of the calls (pathing threads); ptf_tick_rows is reset every gate tick. */
static volatile LONG64 ptf_site_calls[PTF_SITES], ptf_outside, ptf_trivial, ptf_spaces, ptf_diverted,
        ptf_objects, ptf_nav, ptf_not_ancestor, ptf_differs, ptf_failures, ptf_rows, ptf_dropped,
        ptf_tick_rows;
static volatile LONG64 ptf_dock_agents, ptf_siblings, ptf_parent_calls, ptf_parent_differs;
/* 'all+outside': calls outside a pass that went on to the composition, without and with a view */
static volatile LONG64 ptf_outside_composed, ptf_outside_composed_view;
/* The pass time of the last composed call (pathing threads). */
static double ptf_last_time;
#include "determinism/navigation/path_transforms/c_shared.h"
static const char *const ptf_outcomes[8] = {"outside", "trivial", "nav",     "not_ancestor",
                                            "spaces",  "failure", "observe", "diverted"};
/* Set on the UI thread before arming. */
static uint64_t ptf_window_from, ptf_window_to; /* formation calls of these ticks are rows; 0/0 none */
/* native_gate_path_transforms_rows_all: the window also rows every call left to the published view caches. */
static int ptf_window_all;
/* PTF_RING rows, allocated at arm: written by the pathing threads, read by the UI thread. */
static ptf_row_t *ptf_ring;
/* native_gate_path_transforms_dock_rows: the dock rows, and every row names its ship (set before arming). */
static int ptf_dock_rows;

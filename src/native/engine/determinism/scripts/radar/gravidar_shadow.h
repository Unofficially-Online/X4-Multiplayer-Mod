/* Gravidar shadow: the radar pass runs beside the pathing pass, and pathing reads every radar unit as it was
 * at the radar pass's publish, so neither pass waits for the other and both PCs read the same units.
 * The avoidance refresh's lookup gets a copy of the unit, taken on first read, first write or replace.
 * Turn on: native_gate_gravidar_overlap = 'shadow' (on in every session; off in mixed Windows and Linux
 * sessions, tools/build_play_overlay.py). Limits: a copy that cannot be made stops the gate (stop 62).
 * History: docs/native/history/gravidar_shadow.md */

#ifndef X4MP_RUST_GRAVIDAR_SHADOW /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * From the publish to the pathing join a window is open. Before the radar pass writes a unit, or replaces an
 * active one, the unit's time and contacts are copied into a side table keyed by (ID, unit). The refresh's
 * lookup returns a stand-in unit that holds the copy, taken now when the pass has not touched the unit yet.
 * The table is emptied at the next window. A census of the lookup's other callers and a verify of the copies
 * check live what this rests on; they only count. */

/* Entry points (callers in gravidar.h unless named).
 *   gshadow_install()                         gravidar_overlap_arm('shadow'), UI thread before frame 1
 *   gshadow_window_open()                     the publish, MoveWorker, the worker lock held
 *   gshadow_window_close()                    the pathing join (gravidar_hold_end), MoveWorker
 *   gshadow_cow(unit)                         the unit apply hook, Gravidar thread, before X4 writes the unit
 *   gshadow_lookup(worker, id)                called by X4: the avoidance refresh's lookup, pathing jobs
 *   gshadow_replacing(old, worker, object)    called by X4: the passive-unit maker's create path
 *   gshadow_entry_hook(worker, id)            called by X4: the lookup's entry, any thread (the census)
 *   gshadow_verify(worker)                    after the Gravidar join, MoveWorker, every 4th window
 *   gshadow_status(out, capacity)             the tail of the GRAVIDAR_OVERLAP row
 *   gshadow_owned()                           core/gate.c every tick, else the stop text !gshadow_owned()
 *   gshadow_overlaps, gshadow_unpatch_copy    core/gate.c's copy helpers: other modules' pins read X4's bytes
 *   gshadow_restore()                         gravidar.h's restore, at the stop */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_gravidar_overlap   'shadow' (default) arms this module; see gravidar.h for the other modes
 * Stop: 62 (gravidar_failures), when a copy cannot be made. */

/* Parts, in include order (each needs only the ones above it; c_kept_* and c_shared.h stay C in both builds):
 *   determinism/scripts/radar/gravidar_shadow/types.h         sites, stub page layout, the table's records
 *   determinism/scripts/radar/gravidar_shadow/c_shared.h      the side table's state, the per-thread stand-in
 *   determinism/scripts/radar/gravidar_shadow/c_kept_table.h  the side table of copies, keyed by (ID, unit)
 *   determinism/scripts/radar/gravidar_shadow/window.h        a hook's way into the window
 *   determinism/scripts/radar/gravidar_shadow/c_kept_hooks.h  the lookup, the create path, the copy on write
 *   determinism/scripts/radar/gravidar_shadow/window_open.h   the window from the publish to the pathing join
 *   determinism/scripts/radar/gravidar_shadow/watch.h         the census (diagnostic, counted only)
 *   determinism/scripts/radar/gravidar_shadow/c_kept_watch.h  the lookup's entry and the verify
 *   determinism/scripts/radar/gravidar_shadow/sites.h         the stub page and X4's three sites
 *   determinism/scripts/radar/gravidar_shadow/install.h       install, restore, ownership, status */

#include "determinism/scripts/radar/gravidar_shadow/types.h"

/* ---- State ---- */

static gshadow_bucket *gshadow_table; /* the side table's buckets (Rust: the State's) */
#include "determinism/scripts/radar/gravidar_shadow/c_shared.h"
/* The window (Interlocked) and the install (UI thread). */
static volatile LONG gshadow_open, gshadow_active, gshadow_patched;
static volatile LONG gshadow_verify_on = 1; /* 0 in live production after install() unless X4MP_GRAVIDAR_SHADOW_VERIFY=1 */
static int gshadow_installed, gshadow_restored;
static unsigned char *gshadow_page;
/* The sites in the running image (set before the first patch). */
static unsigned char *gshadow_read_at, *gshadow_create_at, *gshadow_entry_at;
static const char *gshadow_stage = "off";
/* X4's lookup past the census: the trampoline (tests: a stand-in). */
static gshadow_lookup_fn gshadow_original;
/* What the census entry runs: the trampoline (tests: a stand-in). */
static gshadow_lookup_fn gshadow_entry_next;
static void *gshadow_gthread; /* the Gravidar thread's TLS slot 0 (gravidar_find_slot), NULL: not found */
/* The watch's counters: the census (any thread, Interlocked) and the verify (MoveWorker). */
static gshadow_census_t gshadow_census[GSHADOW_CENSUS];
static volatile LONG64 gshadow_entry_calls, gshadow_own, gshadow_foreign, gshadow_foreign_active,
        gshadow_census_full;
static uint64_t gshadow_verifies, gshadow_verified, gshadow_missed, gshadow_missed_id, gshadow_verify_us,
        gshadow_verify_gone;
static void *gshadow_active_vt; /* X4's active unit vtable (tests: a stand-in) */
/* Counters of the status row: windows and table sizes (MoveWorker, the lock held), copies (Interlocked). */
static uint64_t gshadow_windows, gshadow_entries, gshadow_ids, gshadow_max_entries, gshadow_max_ids,
        gshadow_chunk_count;
static volatile LONG64 gshadow_lookups, gshadow_shadowed, gshadow_cors, gshadow_cows, gshadow_replaced,
        gshadow_pins, gshadow_failures;

#include "determinism/scripts/radar/gravidar_shadow/c_kept_table.h"
#include "determinism/scripts/radar/gravidar_shadow/window.h"
#include "determinism/scripts/radar/gravidar_shadow/c_kept_hooks.h"
#include "determinism/scripts/radar/gravidar_shadow/window_open.h"
#include "determinism/scripts/radar/gravidar_shadow/watch.h"
#include "determinism/scripts/radar/gravidar_shadow/c_kept_watch.h"
#include "determinism/scripts/radar/gravidar_shadow/sites.h"
#include "determinism/scripts/radar/gravidar_shadow/install.h"
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/scripts/radar/gravidar_shadow/rust_check.h"
#endif
#else
#include "determinism/scripts/radar/gravidar_shadow/rust.h"
#endif

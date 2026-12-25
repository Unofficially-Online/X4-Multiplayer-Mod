/* Runtime IDs: X4 hands out the same runtime component IDs on every client, from the snapshot load
 * on. IDs seed, hash and order much of the simulation; allocations that differ per client shifted all
 * later IDs. Set before the load: the free list starts at an agreed slot, shared frees wait for
 * agreement, client-only stacks go local. Turn on: native_gate_runtime_ids = true (slot 524288;
 * 'observe' only reports), on in every session. Limits: a simulation allocation on one client only
 * still moves later IDs; the head reaching block 29 stops. History:
 * docs/native/history/runtime_ids.md */

#ifndef X4MP_RUST_RUNTIME_IDS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Every UniverseID comes from one free list of X4's AutoIDMap. Right before LoadGame the head moves to the
 * agreed slot and the list is cut after block 0; Remove's entry is wrapped so that shared frees come back
 * only by agreement. The head is the same on every client while the allocations are. Two more lists
 * in the map's own blocks (31 ui, 30 view) take what only this client's view asks for, chosen by the
 * allocation's stack. At each gate boundary the next shared ID is read and folded into a digest. */

/* Entry points (callers in core/gate.c unless named; the lua_* ones in runtime_ids/runtime_ids_lua.h).
 *   rid_arm(base)                 lua_runtime_ids, UI thread, right before LoadGame
 *   rid_local_arm, rid_ui_elements_arm, rid_rows_arm, rid_removes_arm   their Lua calls, after rid_arm
 *   rid_assign(object, caller)    created_assign (world_created.h): every allocation, any thread
 *   rid_remove(map, id)           called by X4 through thunk slot 192 at Remove's entry: every free
 *   rid_seal()                    the first live frame, main thread; a failure stops (130)
 *   rid_frame(tick)               every gate boundary, MoveWorker joined: the next ID and the digest
 *   rid_restore()                 the stop
 *   rid_scope(open)               the player camera and UI frame modules: a call for this client's own view
 *   rid_site_route, rid_body_add, rid_body_clear, rid_load_effect_depth, rid_assign_observer
 *                                 tempzone_local, join_body and present_rng
 *   rid_status, rid_map_row, rid_caller_row, rid_row, rid_remove_row   the RUNTIME_IDS* rows */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua; joinable sessions also
 * tools/dev/native_gate_join_overlays.py).
 *   native_gate_runtime_ids              true (default; slot 65536), a slot number, or 'observe'
 *   native_gate_runtime_ids_barrier      true (default): the next ID joins the declared state
 *   native_gate_runtime_ids_local        true (default): the ui and view lists
 *   native_gate_runtime_ids_recycle      true (protocol 3): reuse after agreement
 *   native_gate_runtime_ids_limit        absent (test only): slots past the sealed head
 *   native_gate_runtime_ids_ui_elements  true (default): a UI element's attention change takes local IDs
 *   native_gate_guidance_local           true (default): determinism/creation/guidance_local.h
 *   native_gate_join_ids, native_gate_join_body_make   on in joinable sessions: a joiner's lists
 *   native_gate_runtime_ids_rows, _removes, _callers, native_gate_join_attn_states   diagnostic
 * Stop reason RID_STOP_REASON; the stage names why (ids_exhausted, local_exhausted, guidance_*, ...). */

/* Parts, in determinism/creation/runtime_ids/, in include order (each needs only the ones above it):
 *   sites.h    the site table: the stacks of client-only allocations
 *   map.h      caller table storage, the map's layout, the agreed head, the local lists' swap
 *   removes.h  removal rows (diagnostic)
 *   remove.h   Remove's hook, pins, install, and the arm
 *   local.h    the local lists: pins and building
 *   routes.h   routes: which list an allocation takes; allocating from a local list
 *   callers.h  the caller table (RUNTIME_IDS_CALLER)
 *   rows.h     rows per tick (diagnostic)
 *   assign.h   the allocation hook
 *   seal.h     seal, gate boundary, restore
 *   status.h   the status rows */

#include "determinism/creation/runtime_ids/types.h"

/* ---- Records and state ---- */
static int rid_mode, rid_installed, rid_restored, rid_sealed;
static struct {
    uint32_t limit, after;
} rid_limits = {.limit = RID_LIMIT_MAX};
#define rid_limit rid_limits.limit
#define rid_limit_after rid_limits.after
static uint32_t rid_base, rid_head_before, rid_cut, rid_skipped, rid_below_base;
static rid_counts_t rid_before, rid_now;
static uint64_t rid_original_word, rid_patched_word, rid_digest, rid_frames_done, rid_next_id;
static uint64_t rid_map_sum, rid_map_min, rid_map_max, rid_load_sum;
static uint32_t rid_map_count, rid_map_generations, rid_load_count, rid_buckets[RID_BUCKETS];
static volatile LONG64 rid_failures, rid_dropped, rid_caller_overflow;
static volatile LONG rid_active;
static const char *rid_stage = "idle";
static rid_remove_fn rid_remove_native; /* tests only: replaces the thunk's original */
#ifndef RID_OWN_PLATFORM
static created_assign_fn rid_assign_native; /* tests only: the same for AssignNewID */
#endif
static void *(*rid_allocate_native)(size_t); /* tests only: replaces SMem::Allocate */
static void (*rid_free_native)(void *);        /* tests only: replaces X4's free */
#include "determinism/creation/runtime_ids/c_shared.h"
static volatile LONG rid_local_on, rid_probe_frame;
static volatile DWORD rid_scope_thread; /* the thread in a client-only view call, 0 none */
static int rid_local_built;
static rid_local_t rid_local[RID_ROUTES], rid_local_now[RID_ROUTES];

#include "determinism/creation/runtime_ids/sites.h"
#include "determinism/creation/runtime_ids/map.h"
#include "determinism/creation/runtime_ids/removes.h"
#include "determinism/creation/runtime_ids/usage.h"
#include "determinism/creation/runtime_ids/recycle.h"
#include "determinism/creation/runtime_ids/remove.h"
#include "determinism/creation/runtime_ids/local.h"
#include "determinism/creation/runtime_ids/routes.h"
#include "determinism/creation/runtime_ids/callers.h"
#include "determinism/creation/runtime_ids/rows.h"
#include "determinism/creation/runtime_ids/assign.h"
#include "determinism/creation/runtime_ids/seal.h"
#include "determinism/creation/runtime_ids/status.h"
#else
#include "determinism/creation/runtime_ids/rust.h"
#endif

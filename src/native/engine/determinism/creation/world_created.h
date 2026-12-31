/* World created: portable IDs for components X4 makes after the snapshot import, the same on every client.
 * Saved IDs cover only imported objects; new ships, pilots and modules need keys every client agrees on.
 * Each boundary names the last frame's new objects by parent, class, macro and rank; the seal, the load's.
 * Turn on: native_gate_created_identities, _portable_created and _created_load = true, on in every session.
 * Limits: only MoveWorker creations get IDs; a full live table, more than 2^24 notes or 2^18 new Components in one
 * frame, or salt exhaustion stops the gate (96). A frame's list of notes grows as far as the frame needs.
 * History: docs/native/history/world_created.md */
#ifndef X4MP_RUST_WORLD_CREATED /* the C module; Rust: src/native/rust/engine */

/* How it works.
 * A jump at AutoIDMap::AssignNewID leads to created_assign, which runs X4's original once and notes the new
 * runtime ID and the thread's class. At the next gate boundary each still-present Component made on the
 * MoveWorker gets key = (parent's portable ID, class, macro hash) and ordinal = its rank among the frame's
 * creations of that key, parents first. ID = bit 63 | tick << 40 | a 40-bit hash of tick, key, ordinal and a
 * salt. No runtime ID, pointer, thread ID or wall time enters an ID. At the seal the load's own creations
 * get IDs the same way, with tick 0. */

/* Entry points (callers in core/gate.c; the lua_* ones in world_created/world_created_lua.h).
 *   created_arm(rows)              lua_created_identities, before the load
 *   portable_created_arm()         lua_portable_created: world_identity_key answers created IDs
 *   created_load_arm()             lua_created_load, after created_arm
 *   created_load_stacks_arm(min)   lua_created_load with a runtime ID: the load stacks diagnostic
 *   created_assign(object)         called by X4 through the thunk, on any thread
 *   created_begin()                the seal (first live frame): the load's objects first; 0 stops (96)
 *   created_frame(tick)            every gate boundary, main thread, MoveWorker joined; 0 stops (96)
 *   created_lookup, created_runtime_of, world_identity_portable   lookups for captures, keys and Lua
 *   created_capture_rows, created_take_rows   session/world_hash.h: world capture rows
 *   created_stop(), created_restore()   the stop
 *   created_status, created_row_text    lua_created_identities_status and lua_created_row */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_created_identities   true (default; needs native_gate_world_identities)
 *   native_gate_portable_created     true (default): the ordering and keying modules use created IDs
 *   native_gate_created_load         true (default): the load's creations get IDs at the seal
 *   native_gate_created_rows         diagnostic: one row per assignment
 *   native_gate_created_load_stacks  diagnostic: = runtime ID; call stacks of the load's notes from it on
 * Stop reason CREATED_STOP_REASON. The Linux gate includes this file with CREATED_OWN_PLATFORM. */

/* Parts, in determinism/creation/world_created/, in include order (each needs only the ones above it):
 *   types.h        X4's code, the ID's layout, limits, the records' types (both builds)
 *   ids.h          guarded reads, the identity scheme and the live table
 *   hook.h         the hook's thread class and its notes of a creation
 *   load_stacks.h  the load stacks diagnostic
 *   notes.h        the load's notes
 *   c_kept.h       the hook itself (kept C: it reads its return address; both builds)
 *   resolve.h      the gate boundary: classify, retire, resolve, assign
 *   load.h         the load's creations, at the seal
 *   capture.h      world capture rows
 *   install.h      install, arm, stop
 *   rows.h         the CREATED status row and rows */

#include "determinism/creation/world_created/types.h"

static created_note_t *created_pending, *created_batch;
static unsigned created_pending_count;
static unsigned created_pending_room, created_batch_room; /* notes each list has memory for */
static unsigned created_grown;    /* times a list got more memory */
static unsigned created_most;     /* the most notes of one frame, and that frame */
static uint64_t created_most_tick;
static SRWLOCK created_pending_lock = SRWLOCK_INIT;
#include "determinism/creation/world_created/c_shared.h" /* created_live, created_failures: both builds */
static unsigned created_live_count;
static uint32_t *created_by_runtime, *created_by_id; /* live position + 1; 0 empty */
static SRWLOCK created_lock = SRWLOCK_INIT;
static created_candidate_t *created_candidates;
static created_slot_t *created_parents, *created_ordinals;
static uint32_t created_stamp;
static created_class_t created_classes[CREATED_CLASS_CACHE];
static created_row_t *created_ring;
static volatile LONG64 created_row_cursor;
static volatile LONG created_armed, created_recording, created_rows_armed;
static int created_installed, created_restored;
static uint64_t created_original_word, created_patched_word;
static volatile LONG64 created_calls, created_noted, created_unreadable, created_pending_overflow;
static uint64_t created_frames, created_assigned, created_retired, created_transient, created_other,
        created_excluded;
static uint64_t created_foreign_main, created_foreign_other, created_orphans, created_macro_unknown,
        created_connected, created_rehash;
static uint64_t created_imported, created_duplicate, created_last_tick,
        created_digest = 0xcbf29ce484222325ULL;
static unsigned created_last_assigned, created_peak;
static const char *created_stage = "idle";
/* native_gate_created_load: notes made during the load (thread = thread ID). */
static created_note_t *created_load;
static volatile LONG created_load_armed, created_load_recording;
static volatile LONG64 created_load_noted, created_load_overflow;
static uint64_t created_load_candidates, created_load_foreign, created_load_assigned, created_load_unkeyed;
static unsigned created_load_threads;
static uint32_t created_load_unkeyed_by[4][2]; /* the first four classes of created_load_unkeyed: class, objects */
static int created_load_done, created_load_skipped;

#include "determinism/creation/world_created/ids.h"
#include "determinism/creation/world_created/hook.h"
#include "determinism/creation/world_created/load_stacks.h"
#include "determinism/creation/world_created/notes.h"
#include "determinism/creation/world_created/c_kept.h" /* created_assign: both builds */
#include "determinism/creation/world_created/resolve.h"
#include "determinism/creation/world_created/load.h"
#include "determinism/creation/world_created/capture.h"
#include "determinism/creation/world_created/install.h"
#include "determinism/creation/world_created/rows.h"
#else
#include "determinism/creation/world_created/rust.h"
#endif

/* Join: hot join. The running clients write a join save and a package at a step T; a joiner loads both.
 * X4's loader does not rebuild the world that saved, so the package carries what the save drops or rounds.
 * Use it to let a player take an open slot while the session runs.
 * Turn on: native_gate_join, off in the session defaults; on in every play session with joinable slots.
 * Limits: the Linux gate has none of the boot hooks; modules listed unaudited in MODULES are not carried.
 * History: docs/native/history/join.md */

#ifndef X4MP_RUST_JOIN /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * After step T every present client calls X4's own save and captures the side tables at the same boundary:
 * AI timed wakes, the MD schedule, identities, gate state and the world table (session/join/join_world.h).
 * A worker thread compresses the save and writes the package; the relay announces both hashes.
 * The joiner arms the package before its load, holds its boot events and job spawns apart,
 * and at its admission writes the session's state back and counts session ticks from T. */

/* Entry points (callers in core/gate.c unless named).
 *   join_arm(T, k, mask, folder, mode)   join_lua.h gate.join_arm: a saver, on the UI thread, 2+ ticks ahead
 *   join_lua_put(T, text, length)        join_lua.h gate.join_lua: the probe's own state, in frame T
 *   join_boundary(completed)             every step boundary, after the frame's joins: the save at T,
 *                                        the writer's result, the shape hold, the restores after T+1
 *   join_load(package, sha, mode)        join_lua.h gate.join_load: a joiner, before its load request
 *   join_import(saved, runtime, &key)    determinism/creation/world_identity.h: each object the load imports
 *   join_boot_frame()                    every boot frame before the admission
 *   join_admit()                         boot phase 3 on a joiner: the session's state back, else stop 200
 *   join_own, join_unsealed_ok           permits sealed before the handover carry the relay's stand-in
 *   join_handover(tick)                  join_lua.h gate.join_handover: the joiner's handover tick
 *   join_skip_dt_once, join_tick_base    the first report after the admission; the session tick base
 *   join_row_keys, join_gone_keys        session/world_hash.h: the joiner's first census
 *   join_cuei_runtime(ordinal)           session/join/join_ids.h: a loaded cue's runtime ID on the session
 *   save_level_begin/end                 session/periodic_save.h: X4's save at a deflate level
 *   join_save_with_tls(file, name, tls)  session/periodic_save.h: X4's save with the worker's clock
 *   join_pcf_restore, join_bootev_restore  the restore list at the stop
 *   join_status(out, size)               the JOIN status row; join_unpaired_row(i): the admission's samples
 * session/join/join_world.h calls back into the parts (join_fail_rx, join_engine_get, join_pord_walk ...). */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua; join defaults: the JOIN_DEFAULT_ON list
 * of tools/dev/native_gate_join_overlays.py, on in every play session with joinable slots).
 *   native_gate_join                     off; {save, joiner, absent, rejoin} from the join tooling
 *   native_gate_join_save_level          tuning: 0 (default) raw save gzipped by the writer; 1..9 X4's level
 *   native_gate_join_shape_refresh       join default: every client refreshes the fixture shapes at T+2
 *   native_gate_join_shape_hold          join default: every compound from the poses of T through T+1
 *   native_gate_join_hold_boot_events    join default: the joiner's boot event passes held by class
 *   native_gate_join_bootev_session      join default: only the events the session had due go back
 *   native_gate_join_hold_all_events     join default: the hold keeps due events of every class
 *   native_gate_join_mute_load_npcs      join default: MD does not hear the load's NPC created events
 *   native_gate_join_mute_mod_load       join default: a mod's scripts do not hear the joiner's load
 *   native_gate_join_hold_fire           join default: no shots before the admission
 *   native_gate_join_hold_bullets        join default: no bullet moves before the admission
 *   native_gate_join_porders             join default: the joiner drops the Path orders its load queued
 *   native_gate_join_cue_ids             join default: the cue ordinals read inside the join save
 *   native_gate_join_jobg                join default: the jobs' generator words written at the admission
 *   native_gate_join_mpp_admit           unset: on; false leaves the missions table to the probe
 *   native_gate_join_jobw                experiment, off: the jobs' state words written
 *   native_gate_join_watch               diagnostic rows, off
 *   Stop reason: JOIN_STOP_REASON (200), a strict refusal at the admission.
 *   Status: join_status, the JOIN row (gate.join_status); join_unpaired_row (gate.join_unpaired). */

/* Parts, in include order (each needs only the ones above it); folder session/join/join/, included through
 * session/join/join_parts.h with the modules the join includes between them (a part in Rust: its C off).
 *   records.h          the stop reason, section kinds, package versions, the records of versions 1 to 13,
 *                      the GATE record
 *   types.h            the tables of one capture or one package, the engine's pointers, the key caches
 *                      (records.h first; the types part: rust.h includes it in the Rust build)
 *   state.h            test seams, the saver's and the joiner's state, small helpers
 *   keys.h             refusal notes, context and cue keys
 *   capture.h          the saver's AI, MD, identity and gone-row capture
 *   (session/join/join_world.h, the world side table, is included here)
 *   package_write.h    the portable digest and the package bytes
 *   package_read.h     the package's hashes, shapes and order checked
 *   files.h            file read, write and hash
 *   pins.h             X4's code as shipped and as it runs, the engine's globals
 *   (session/join/join_precise.h, join_ids.h and join_sref.h are included here)
 *   engine_save.h      X4's save call, the thread's clock block, the deflate level
 *   modules_cues.h     the MODULES section (which armed module the package carries); CUEI: the save's
 *                      cue ordinals, read at the table's clear
 *   shape_hold.h       shape refresh and hold around T
 *   contacts.h         what the solver remembers of bodies that touch, forgotten at T
 *   sensors.h          the hits of areas that hurt, waiting at T, dropped by every client
 *   moved.h            how every body moved in step T+1, for the log
 *   effects.h          the times until which an effect does not come again, over at T for every client
 *   cues.h             the mission scripts' work that X4's save would do, done at T by every client
 *   spare_ships.h      the small traffic ships X4 keeps for use again, ended before T by every client
 *   (session/join/deflate.h is included here)
 *   writer.h           the package build, write and hash on a worker thread, the raw save's gzip and delete
 *   walkers.h          the people who walk at T
 *   path_questions.h   a ship's route question still open at T, or a walker: the save asked for again
 *   pool_hold.h        the asteroids X4 keeps for later use, gone before the save
 *   mesh_requests.h    the nav meshes of rooms: which the joiner builds, which of its builds count
 *   saver.h            arm, the capture of every table, the busy test, the boundary
 *   joiner_import.h    the joiner's ID map, the import observer, its refusals
 *   jobs.h             JobEngine::Init without its spawns, JOBS and JOBG
 *   boot_events.h      the joiner's boot event passes held, and which kept events are due
 *   boot_repost.h      the kept events posted again, the hooks' install and restore, the PCF watch
 *   path_orders.h      PORD: the joiner's drop of queued Path orders
 *   joiner_load.h      the package's load, the probe's Lua state, own, handover
 *   admit_ai_md.h      wake tree, wake vectors and MD heap restored
 *   admit.h            clocks, counters, runtime IDs, absent slots, the admission itself
 *   status.h           the JOIN status row */
#else
#include "session/join/join/rust.h"
#endif
#include "session/join/move_worker.h" /* the admission with the MoveWorker's thread identity */
#include "session/join/join_parts.h"
#ifndef X4MP_RUST_JOIN

#ifdef X4MP_RUST_SHELL_CHECK
#include "session/join/join/rust_check.h"
#endif
#endif

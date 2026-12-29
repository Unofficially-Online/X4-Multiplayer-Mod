/* Join world: the hot join's world side table, the state X4's save rounds, resets or leaves out.
 * A joiner loads the session's save, and without this state it would part from the session at once.
 * The saver captures it at the join's step T, by portable ID; the joiner writes it into its loaded objects.
 * Turn on: native_gate_join (set by the join tooling); the opt-in sections are join defaults, on in every
 *   play session with joinable slots. Limits: a strict joiner takes package version 13 only.
 * History: docs/native/history/join_world.md */

#ifndef X4MP_RUST_JOIN_WORLD /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each section is one kind of lost state: a capture on the saver, a write on the joiner.
 * Records are sorted by portable ID and hold no pointer and no runtime ID.
 * Every section enters the portable digest, so all savers must write the same bytes.
 * The joiner finds each object through its own identity table and writes only what differs.
 * A record it cannot place: strict mode refuses the join, report mode counts it.
 * Threads: switches are set by the Lua setters at arming; a section's counters by the main thread at the
 * admission (the JOIN status row reads them); its capture state by the thread that captures it. */

/* Entry points: the saver and its sections (callers in session/join/join.h unless named).
 *   join_object(runtime)             everywhere, other modules too: an object by runtime ID (X4's registry)
 *   join_t1_arm(tick)                saver's capture, joiner's admission: arm the T+1 probe
 *   join_t1_probe(completed, now)    every step: stepped, new-leg and re-targeted models at T+1
 *   join_t1x_row(i)                  session/join/join_lua.h, gate.join_t1_row: steering rows
 *   join_gravd_keep_apply()          after steps T+1 and T+2: the session's cached parents back
 *   join_gravp_restore()             after steps T+1 and T+2: the settled published poses back
 *   join_motion_back(s, step, at, t) right after it: the published speed and turning of every object back
 *   join_shoot_late_probe(at)        after T+1 and T+2: weapons whose controller came late
 *   join_jobe_hold()                 during the joiner's load imports: X4's job engine kept idle
 *   join_code_hold(begin)            players/slots/pilot_join.h, around the in-window resume
 *   join_pcf_hook(object, view, f)   called by X4 at its PropagateCacheFlags call sites (x4/thunk_emit.h)
 *   join_watch_*, join_rw_*          the join watch and REFWATCH (diagnostic): session/join/join_watch.h
 * Inside the module: join_capture_* run in the saver's walk or worker pool, join_admit_* in the
 * joiner's admission (both in the second half). */

/* Switches (tools/dev/native_gate_defaults.lua; join defaults: tools/dev/native_gate_join_overlays.py).
 *   native_gate_join                 {save, joiner, absent}: the hot join, set by the join tooling
 *   native_gate_join_undk, _ares, _pcsv, _grav_dead, _gravp_settled, _gravn_extra, _viewl,
 *   _keep_stamps, _anis, _anis_state, _anit, _rcnt, _ecos, _trdn, _code, _engr, _omgs, _resv,
 *   _zref, _bnds                     join defaults: on in every play session with joinable slots
 *   native_gate_join_shoot_far       on with joinable slots (tools/build_play_overlay.py)
 *   native_gate_join_npca            join default: NPC activations (NPCA)
 *   native_gate_join_agcb_nav        off: navigation ships' Agent command blocks too (AGCB)
 *   native_gate_join_forced_ref      off: ROUTE carries the forced navigation reference (flight_2.h)
 *   native_gate_join_fence_ticks     off: ANIT restores a verified first fence tick alone (admit/anit.h)
 *   native_gate_join_storage_ticks   off: ANIT restores a mapped ship storage or retrieval tick (admit/anit.h)
 *   native_gate_join_dock_queues     diagnostic, off: waiting docking requests and their bays (dock_trace.h)
 *   native_gate_join_pend            off: pending view flags (tried and dropped)
 *   native_gate_join_attn_states     off: the native attention change for every settled state apart
 *   native_gate_join_viewf_write     diagnostic, off: the joiner writes the session's view flags
 *   native_gate_join_viewf_bits      diagnostic, 0: only these bits of them (tried and dropped)
 *   native_gate_join_view_skip       diagnostic, 0: view writes left out (1, 2, 4, 8)
 *   native_gate_join_watch, _refwatch  diagnostic: session/join/join_watch.h */

/* Entry points: the capture walk and the joiner (callers in session/join/join.h unless named).
 *   join_capture_world(t, now)       the saver, at the stop of step T: the object walk on the main thread,
 *                                    the other sections on a pool of worker threads beside it
 *   join_admit_hwcf(s)               the joiner's admission, before the runtime ID skip: highway points
 *   join_admit_world()               the joiner's admission, after the skip: every section in a fixed order;
 *                                    0 is a strict refusal
 *   join_shgr_late(completed)        every tick boundary on an admitted joiner: shield groups X4 made late
 *   join_runtime_of(mine, portable)  session/join/join_body.h too: the joiner's runtime ID of a portable ID
 *   join_poke(at, want, n)           X4 bytes written where they differ
 *   join_world_row(rows, fmt, ...)   session/join/join_body.h too: one sampled admission row
 *   join_flight_alloc(bytes)         determinism/scripts/engine_event.h too: X4's own allocator
 *   join_attn_post_on                join_boot_events: during ATTN set, swapped PostEvent sites drop events
 *   jcw_text, join_nav_fields_text,  the JOIN status row: cap_world=, nav_fields=, agent_fields=, attn_high=
 *   join_agent_fields_text, join_attn_high_text */

/* Switches of the walk and the joiner (native_gate_defaults.lua lists them as diagnostic; the join
 * defaults in tools/dev/native_gate_join_overlays.py turn most of them on).
 *   native_gate_join_conn, _warp, _lstn, _srcs, _fobj, _pmod, _need, _acct, _kids, _door (DOOR and DKEY),
 *   _dron, _refp, _spwn, _defr, _bclk, _hwcf, _shgr, _attn_set, _attn_leave, _attn_arrive
 *                                    join defaults: on in every play session with joinable slots
 *   native_gate_join_shpw            off: ship words a load leaves at defaults (no gain)
 *   native_gate_join_shpw_words      experiment, 0x3f: which SHPW words are written (bit k = word k)
 *   native_gate_join_capture_threads tuning: the saver's workers (half the processors, at most 8; 0 none)
 *   native_gate_body_clock           on in every session: the notes BCLK carries
 * Always on: BUPD, LDC and the version 3 to 12 sections. Diagnostic without a switch, at every admission:
 * the BULLET pairing, JOIN_EVQT_DIFF and the created-identity rows. */

/* Parts, in include order (each needs only the ones above it); folder session/join/join_world/, the
 * includes in session/join/join_world_parts.h.
 * The sections of versions 2 to 13:
 *   health.h             the object lookup, the offsets of versions 2 and 3, HEALTH, POSE, SHIELD
 *   navigation.h         NAV, NAVT, KEYS (version 3); PATH's offsets and shape check (version 4)
 *   flight_1.h           FLIGHT, SPLINE, AGENT (versions 5, 6)
 *   flight_2.h           ROUTE, PARAM, DOCK (versions 7, 8)
 *   steering.h           STEER, STEERPT, UNDK and the steering capture (version 9)
 *   agent.h              the T+1 probe; AGTT, AGCB, PBNK, PEND, ARES: the Agent's other state
 *   pathing.h            the PATH and REGION savers (version 4); the FLIGHT capture's scratch
 *   solver.h             SOLVER, PCSV and BULLET (version 10)
 *   approach.h           a docking ship's first waypoint, steering point and published poses (both builds;
 *                        included by avoidance.h for its JOIN_AVDC_FRAME rows)
 *   radar.h              GRAV, GRAVC, GRAVS and the GRAVP capture (versions 11, 12)
 *   poses.h              the settled pose restore and the cached parent keep after T+1, T+2; GRAVP's shape
 *   radar_units.h        the radar units, GRAVN, GRAVQ (version 12)
 *   events.h             JOBE and the job hold, EVQ, EVQT, ANIT's listeners (versions 12, 13)
 *   radar_views.h        GRAVD, GRAVB, VIEWL (version 13)
 *   keep_stamps_hook.h   the keep-stamps hold in X4's PropagateCacheFlags calls
 *   lookups.h            the NPC, bay, listener and region constants and the listener key of the captures
 *   (session/join/join_watch.h, the join watch and REFWATCH, a diagnostic tool kept in C, is included here)
 * The saver's capture (capture/):
 *   capture/views_weapons.h     VIEWK; SHOOT, ATTK, LIVEF, SPEC, NAVC (version 13)
 *   capture/animation.h         IKV, ANIS, ANIL: skeleton joints and part animations
 *   capture/objects_1.h         RCNT, ECOS, TRDN, NPCA, CODE, ENGR, TURT, BAYF: object state a load resets
 *   capture/objects_2.h         SMOV, OMGS: wreck parts' movement, omega-switched controllers
 *   capture/zone_tables.h       RESV, ZREF: zones' space reservations, the zone reference table
 *   capture/listeners_1.h       CONN, WARP, LSTN: NPC connections, pending warps, listener order
 *   capture/listeners_2.h       SRCS: the sources a script listener is registered on
 *   capture/economy.h           FOBJ, PMOD, NEED: spawned objects, processing modules, resource needs
 *   capture/containers_1.h      ACCT, KIDS, DOOR: accounts, the order of children, dock doors
 *   capture/deferred_events.h   BCLK, DEFR: the body clock's notes, events posted deferred at T
 *   capture/plans.h            PLANS: where the modules of the construction sequences stand
 *   capture/spoken.h           SPOKEN: the lines that are spoken at T, by the session's clock
 *   capture/speakers.h         SPEAKERS: which player each noted speaker's lines belong to
 *   capture/containers_2.h      DKEY, DRON, REFP, SPWN, BNDS: keys, drones, prices, spawns, bounds
 *   capture/ship_state.h        SHGR, SHPW and the RCNT admission
 *   capture/views_grav.h        VIEWP and VIEWF captures, VIEWK's shape, the EVQ census, GRAV's capture
 *   capture/flight_models.h     SPLM and the FLIGHT capture
 *   capture/bodies_agents.h     BODY (join_body.h), BUPD, LDC; the PBNK, AGCB, ARES, AGTT admissions
 *   capture/walk.h              the capture's timing and the object walk
 *   capture/pool.h              the capture worker pool and join_capture_world
 *   dock_trace.h                the waiting docks diagnostic (both builds)
 * The joiner's admission (admit/):
 *   admit/hwcf.h                the joiner's ID lookup, HWCF, the sampled admission rows
 *   admit/nav.h                 join_poke and NAV (version 3)
 *   admit/attention.h           ATTN: the direct write, set, states, leave and arrive
 *   admit/created.h             KEYS, SHIELD and the joiner's extra created identities
 *   admit/path.h                REGION and PATH
 *   admit/flight.h              FLIGHT and AGENT (version 5)
 *   admit/route.h               ROUTE, PARAM, DOCK (versions 7, 8)
 *   admit/steer.h               STEER, SOLVER, PCSV (versions 9, 10)
 *   admit/grav.h                GRAV, and the later radar, view, weapon and job sections
 *   admit/splm.h                SPLM (version 12) and EVQT
 *   admit/anit.h                ANIT and the JOIN_EVQT_DIFF rows
 *   admit/views.h               VIEWF's keep set, VIEWK, KEEP STAMPS, the BULLET rows
 *   motion_back.h               the views' published motion put back after T+1 and T+2 (both builds)
 *   lines.h                     UNDK, and the numbers its ships have in the lines of the docks (both builds)
 *   admit/world.h               join_admit_world: every section in a fixed order, strict refusals */
#else
#include "session/join/join_world/rust.h"
#endif
#include "session/join/join_world_parts.h"
#ifndef X4MP_RUST_JOIN_WORLD

#ifdef X4MP_RUST_SHELL_CHECK
#include "session/join/join_world/rust_check.h"
#endif
#endif

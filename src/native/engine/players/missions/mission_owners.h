/* Mission owners: each player's missions, notices and active mission run as that player on every PC.
 * X4's missions act on "the player", which is player 1 on every PC; here an accepted offer has an owner.
 * The MD and AI frames of a player's own cues run in that player's scope; each keeps its active mission.
 * Turn on: native_gate_missions_per_player (on), with its _ai_frames, notices_per_player, shared_groups.
 * Limits: one conversation at a time per process; join and periodic saves keep the saver's own course.
 * History: docs/native/history/mission_owners.md */

#ifndef X4MP_RUST_MISSION_OWNERS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * A table of claims, filled by replayed calls only, says which slot owns an MD cue: an accepted offer, a
 * start's story, root instances made in an owner's frames, a named script. Every MD frame of an owned cue
 * enters its slot's scope: X4's player is that slot's player and g_PlayerFaction its faction. Notices,
 * place events and AI frames of a player's own entities get the same owner by rules of their own. Each
 * slot keeps its own active mission; a client's plotted course is its presentation only. The live stream's
 * script shows for the player who started it. Hooks on X4's
 * root-instance constructor and on three MD scheduler calls make the frames X4 runs outside the frame rule
 * pass through it. */

/* Entry points (Lua methods in players/missions/mission_owners/mission_owners_lua.h; other callers named).
 *   mpp_arm()                       gate.missions_per_player(1): the probe, before step 1
 *   mpp_sched_arm()                 gate.mpp_sched(): the probe, after the MD modules armed
 *   mpp_ties_run()                  gate.mpp_ties(): the probe, at one step behind a load, a late join
 *   mpp_frame_enter(cue), _leave    determinism/scripts/md/script_rng.h: every MD frame's start and end
 *   mpp_ai_frame_enter(context)     determinism/scripts/md/script_rng.h: every AI frame
 *   mpp_active_enter(k, pres), _leave   players/slots: every slot and presentation scope
 *   mpp_call_enter(k), _leave       replayed calls: ui_missions, ui_replay, ui_build, conversation_owner
 *   mpp_claim, _claim_up, mpp_generate, mpp_story, mpp_first_add_slot_tree
 *                                   gate.mpp_*: the replay's Lua core at the apply, the probe at arming
 *   mpp_slot_of, mpp_place_*, mpp_script_denied   players/slots/pilot_death, offer_discovery, gate.mpp_owner
 *   mpp_show_slot()                 presentation/ui: whose screen a frame's output belongs to
 *   mpp_state, mpp_restore, mpp_active_set, _of, _repair, mpp_admitted_hash
 *                                   gate.mpp_* and session/join/join.h: join and continue
 *   mpp_restore_hook()              presentation/ui/replay/ui_replay.h: at the session's end
 *   mpp_status(out, cap)            gate.mpp_status(): the MPP status row */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_missions_per_player             on: the table, the frames, the calls, the active missions
 *   native_gate_missions_per_player_offers      on: generic offers around every player (mpp_generate)
 *   native_gate_missions_per_player_ai_frames   on: AI frames of a player's own entities (mpp_ai_on)
 *   native_gate_company_ai_frames               off until proven live: AI frames of a player 2+ company's
 *                                               ships and stations (mpp_ai_company_on)
 *   native_gate_notices_per_player              on: the notice scripts' frames, the live stream's too
 *                                               (mpp_notices_on)
 *   native_gate_shared_groups                   on: every unowned script, by the event's object
 *                                               (mpp_groups_on); set off for mixed Windows/Linux games
 *   native_gate_mod_events                      on: the scripts of the session's mods (native_gate_mod_scripts),
 *                                               by whose company's ship or station the event is about
 *                                               (mpp_mod_count)
 *   native_gate_story, native_gate_plot_first, native_gate_plot_owned   session-supplied names
 *   Stop reason: none of its own; a call scope that cannot be entered stops the UI replay.
 *   Status: mpp_status, the MPP row; rows MPP_NOTICE and MPP_SWITCH; tools parse their keys. */

/* Parts, in include order (each needs only the ones above it):
 *   players/missions/mission_owners/types.h    the module's types and constants (no variable, no function)
 *   players/missions/mission_owners/c_shared.h the variable neighbours read before this file (C, both builds)
 *   players/missions/mission_owners/table.h    the ownership table and the scripts owned by name
 *   players/missions/mission_owners/notices.h  a player's own notices and the shared groups
 *   players/missions/mission_owners/claims.h   claims of a cue for a slot
 *   players/missions/mission_owners/place.h    place events and place trees
 *   x4/mission_owners/hold.h                   behind a load a part waits until its player sits
 *   x4/mission_owners/leaks.h                  the mission behind a leak belongs to who opened it
 *   players/missions/mission_owners/hooks.h    root instances and the MD scheduler's calls
 *   players/missions/mission_owners/offers.h   the session's end, a slot's offers, the mission's faction
 *   players/missions/mission_owners/pay.h      a script's payment in a slot's name
 *   x4/mission_owners/mods.h                   a mod's background scripts hear an event as whom it concerns
 *   players/missions/mission_owners/frames.h   the frame rule
 *   x4/mission_owners/ties.h                   a waiting step hears its own player behind a load, a late join
 *   players/missions/mission_owners/ai.h       AI frames of a slot's own entities
 *   players/missions/mission_owners/active.h   replayed calls and the active mission per slot
 *   players/missions/mission_owners/active_order.h  the order in which missions were active
 *   players/missions/mission_owners/join.h     join and continue
 *   players/missions/mission_owners/arming.h   arming
 *   players/missions/mission_owners/status.h   the status row */

#include "players/missions/mission_owners/types.h"
#include "players/missions/mission_owners/c_shared.h"

#include "players/missions/mission_owners/table.h"
#include "players/missions/mission_owners/notices.h"
#include "players/missions/mission_owners/claims.h"
#include "players/missions/mission_owners/place.h"
#include "x4/mission_owners/hold.h"
#include "x4/mission_owners/leaks.h"
#include "players/missions/mission_owners/hooks.h"
#include "players/missions/mission_owners/offers.h"
#include "players/missions/mission_owners/pay.h"
#include "x4/mission_owners/mods.h"
#include "players/missions/mission_owners/frames.h"
#include "x4/mission_owners/ties.h"
#include "players/missions/mission_owners/ai.h"
#include "players/missions/mission_owners/active.h"
#include "players/missions/mission_owners/active_order.h"
#include "players/missions/mission_owners/join.h"
#include "players/missions/mission_owners/arming.h"
#include "players/missions/mission_owners/status.h"

/* ---- Modules armed with missions per player ---- */

/* player.activemissionwaypoint from each player's simulation active mission */
#else
#include "players/missions/mission_owners/rust.h"
#endif
#include "players/missions/mission_waypoint.h"
/* mission offers discovered in lockstep, by every player */
#include "players/missions/offer_discovery.h"
#ifndef X4MP_RUST_MISSION_OWNERS

#endif

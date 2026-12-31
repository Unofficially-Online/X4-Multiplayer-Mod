/* UI compslot: what a player clicks on foot (seats, airlocks, transporters, panels, bombs, people) works.
 * X4's interact menu and the crosshair's instant actions act on X4's one player on one client, so the UI
 * guard refused them. Here a click's action class is peeked without running it, checked per slot, and
 * replayed on every client at one tick as that player's; some only open a menu, which stays local.
 * Turn on: native_gate_ui_compslot (on in every session; part of native_gate_ui_replay).
 * Limits: classes without a verdict row stay refused; a joiner forgets which panels a player hacked.
 * History: docs/native/history/ui_compslot.md */

#ifndef X4MP_RUST_UI_COMPSLOT /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * This module claims five of the UI guard's entries: PerformCompSlotPlayerAction, the Lua PerformAction,
 * TransportPlayerToTarget, TeleportPlayerTo and StartControlPanelHack. At a click the export runs once as a
 * peek: two hooks on the action containers' perform note the action's class and run nothing. The class's
 * verdict row says which slots may use it; an allowed click becomes a UICS_OP event, and at the apply every
 * client runs X4's own perform for that class, slot 1 canonically, slot k in its scope. The switches (a device's on and
 * off, match speed) run with slot k's company as the player's: X4 switches only what the player's faction owns. */

/* Entry points (callers by path; the Lua surface is presentation/ui/replay/ui_guard/ui_guard_lua.h).
 *   uics_arm()                          gate.ui_compslot(), at arming after the replay and guard
 *   uics_claim_decide, uics_action_decide, uics_transport_decide, uics_teleport_decide, uics_hack_decide
 *                                       presentation/ui/replay/ui_guard.h's dispatch, in the local phase
 *   uics_perform_single, uics_perform_multi  called by X4: the containers' perform hooks of ui_replay.h
 *   uics_hooks_wanted()                 presentation/ui/replay/ui_replay.h and players/on_foot/pilot_foot.h
 *   uics_event_ok(slot, op, ...)        ui_replay.h, a received UICS_OP event
 *   uics_run(slot, data, why)           ui_replay.h, the apply on the frame thread, every client
 *   uics_status(out, capacity)          ui_replay.h, the compslot part of the UI_REPLAY row
 *   uics_talk_take()                    gate.ui_compslot_talk(), the Lua core's frame
 *   uics_under(component, ship)         players/slots/pilot_death.h, players/on_foot/pilot_foot_slots.h */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_ui_compslot   default on; needs native_gate_ui_guard and native_gate_pilot_foot_slots
 * A fault at the apply stops the replay: UIREP_STOP_REASON, why ui_compslot_fault. */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/ui/menus/ui_compslot/types.h     X4's code, the action classes, the types (C and Rust)
 *   presentation/ui/menus/ui_compslot/classes.h   the verdict rows; the state
 *   presentation/ui/menus/ui_compslot/seats.h     verdicts, and the seats and airlocks a slot may use
 *   presentation/ui/menus/ui_compslot/peek.h      the peek: the perform hooks and the export
 *   presentation/ui/menus/ui_compslot/c_kept_seat.h  the pilot's seat as the clicking player's PC had it
 *   presentation/ui/menus/ui_compslot/c_kept_comm.h  the comm key: the talk with the target's pilot
 *   presentation/ui/menus/ui_compslot/c_kept_teleport.h  the two teleport keys
 *   presentation/ui/menus/ui_compslot/c_kept_repeat.h  the keys that put out the last item again
 *   presentation/ui/menus/ui_compslot/c_kept_wing.h  the two wing keys
 *   presentation/ui/menus/ui_compslot/capture.h   the capture, and the clicks that stay on this client
 *   presentation/ui/menus/ui_compslot/decide.h    the five claimed entries' decisions
 *   presentation/ui/menus/ui_compslot/apply.h     a received event's check, and its apply per class
 *   presentation/ui/menus/ui_compslot/arming.h    arming and the status row */

#include "presentation/ui/menus/ui_compslot/types.h"
#include "presentation/ui/menus/ui_compslot/classes.h"
#include "presentation/ui/menus/ui_compslot/seats.h"
#include "presentation/ui/menus/ui_compslot/peek.h"
#include "presentation/ui/menus/ui_compslot/lift_decide.h"
#include "presentation/ui/menus/ui_compslot/c_kept_entries.h"
#include "presentation/ui/menus/ui_compslot/parts.h"
#include "presentation/ui/menus/ui_compslot/c_kept_menus.h"
#include "presentation/ui/menus/ui_compslot/c_kept_crate.h"
#include "presentation/ui/menus/ui_compslot/c_kept_seat.h"
#include "presentation/ui/menus/ui_compslot/c_kept_comm.h"
#include "presentation/ui/menus/ui_compslot/c_kept_teleport.h"
#include "presentation/ui/menus/ui_compslot/c_kept_repeat.h"
#include "presentation/ui/menus/ui_compslot/c_kept_wing.h"
#include "presentation/ui/menus/ui_compslot/capture.h"
#include "presentation/ui/menus/ui_compslot/decide.h"
#include "presentation/ui/menus/ui_compslot/apply.h"
#include "presentation/ui/menus/ui_compslot/chair_probe.h"
#include "presentation/ui/menus/ui_compslot/chair_hover.h"
#include "presentation/ui/menus/ui_compslot/arming.h"
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/menus/ui_compslot/rust_check.h"
#endif
#else
#include "presentation/ui/menus/ui_compslot/rust.h"
#endif

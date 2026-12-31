/* UI replay: a player's world-changing UI actions become events of that player's slot, run on every client.
 * A click runs on one client only; captured before it changes anything, it travels with the inputs and runs
 * at the same tick on every client, in that player's scope, through X4's own function.
 * Families: travel, target, orders, queue, autopilot, dock, weapons, flight, events, trade, build, more.
 * Turn on: native_gate_ui_replay = every family (on in every session; needs the stock slots). Stop 164.
 * Limits: the capturing player sees its own action after the input delay; uncaptured actions: ui_guard.
 * History: docs/native/history/ui_replay.md */

#ifndef X4MP_RUST_UI_REPLAY /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * A hook on each captured X4 function asks this module: in a client-local phase (the UI's move, a render or
 * presentation scope) the call becomes an event of this client's slot and does not run; other calls run.
 * The events travel in the input wire's 'ui' section. Every client stages each slot's section and applies it
 * at the same tick: natively after the stock records, or as Lua-run events in the probe's frame. A component
 * travels as its runtime ID and a check of its portable ID; a check that differs stops the session.
 * The receipt (PUIREP_1) joins the pilot receipt, so an event that took on one client only shows at once. */

/* Entry points (the Lua surface: ui_replay/ui_replay_kept_lua.h and ui_replay/ui_replay_scan_lua.h).
 *   uirep_pins(), uirep_arm(f)       gate.ui_replay_pins, gate.ui_replay: before tick 1
 *   uirep_pass(tick)                 players/input/pilot_native.h pnat_ui_hold, every tick before the stock
 *                                    records: install, check, uninstall past the window. Else stop 164.
 *   uirep_frame(tick, why)           pilot_native.h pnat_ui_hold, after the stock records: the native events
 *   uirep_target_sweep(player)       pilot_native.h for slot 1, players/slots/pilot_slots.h for slot k
 *   uirep_restore()                  pilot_native.h pnat_restore, at the stop
 *   uirep_take, _stage, _push, ...   the queue, the sections and the references
 *   uirep_local_phase, _capture_now  the other UI families and the guard: is this call the client's own UI?
 *   uirep_status, _frame_text, ...   UI_REPLAY_STATUS, the PUIREP_1 receipt, the refusals
 *   called by X4                     uirep_ui_move, uirep_activity_start and _stop, uirep_orders_clear
 *                                    and _clear2, the uirep_call_* and uirep_guard_* wrappers, the stubs */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_ui_replay   '@families': every family (default). Needs native_gate_pilot_stock_slots,
 *                           native_gate_pilot_present, native_gate_runtime_ids, native_gate_world_identities.
 *   native_gate_ui_replay_script, _console, _fleet, _min_hull: scripted test runs only.
 *   Stop 164 (UIREP_STOP_REASON): a section or reference that fails, a hook lost, a fault in a replay. */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/ui/replay/ui_replay/types.h    the module's types and constants (no variable, no function)
 *   presentation/ui/replay/ui_replay/state.h    other modules' functions declared ahead; the module's state
 *   presentation/ui/replay/ui_replay/hooks.h    the hooks' wrappers and the hook table (X4 code, pinned)
 *   presentation/ui/replay/ui_replay/sites.h    call specs; soft target sites, pins, X4's functions
 *   presentation/ui/replay/ui_replay/capture.h  the local phase, refusals, the event queue, references
 *   presentation/ui/replay/ui_replay/travel.h   activity starts and stops, the adapter for slots 2..N
 *   presentation/ui/replay/ui_replay/target.h   the soft target's two blocks: route walk, stubs, hint
 *   presentation/ui/replay/ui_replay/calls.h    the orders' clear; the generic calls; the UI's move
 *   presentation/ui/replay/ui_replay/section.h  the section: event and section rules, take, stage
 *   presentation/ui/replay/ui_replay/apply.h    the tick's native events (path_release)
 *   presentation/ui/replay/ui_replay/queue.h    the queue editor; the ship-slot rules of orders
 *   presentation/ui/replay/ui_replay/wait.h     the sections that wait for a shared sector's owner
 *   presentation/ui/replay/ui_replay/frame.h    the tick's frame, Lua-run events, results; the receipt
 *   presentation/ui/replay/ui_replay/install.h  install, check, uninstall; pass, restore, arming
 *   presentation/ui/replay/ui_replay/status.h   the refusal rows and the status row */
#else
#include "presentation/ui/replay/ui_replay/rust.h"
#endif
#include "presentation/ui/replay/ui_replay_parts.h" /* the parts, in the order above */

/* ---- The families that ride the replay ---- */

/* The UI guard: containment for what no armed family replays yet (native_gate_ui_guard). */
#include "presentation/ui/replay/ui_guard.h"
#include "presentation/ui/menus/ui_compslot.h" /* component slot player actions by class */
#include "presentation/ui/replay/pilot_foot_guard.h" /* the docked menu's GetUp claimed */
/* The build and assets families: claims on the guard's hooks. */
#include "presentation/ui/menus/ui_build.h"
#include "presentation/ui/menus/ui_build/c_shared_transfer.h"
#include "presentation/ui/menus/ui_construct.h" /* the station plans: parts of the build family */
/* Orders for a selection of ships as one batch, applied at one step (native_gate_ui_bulk_orders). */
#include "presentation/ui/menus/ui_bulk.h"
/* Missions and conversations of slot 1 (families missions, conversation; captured in the guard's hook). */
#include "players/missions/ui_missions.h"
#include "players/slots/pilot_room_attention.h" /* a slot's player's room is inroom, as X4's own player's */
#include "players/missions/mission_owners.h" /* personal missions per player */
#include "presentation/ui/menus/md_presentation.h" /* what an owned cue shows: its owner's client only */
#include "presentation/ui/menus/md_media.h" /* a mission's picture on the target monitor: its owner's */
#include "presentation/ui/menus/md_fullscreen.h" /* a mission's full-screen cutscene: its owner's screen */
#include "presentation/ui/replay/conversation_cancel.h" /* a menu cancels nobody else's conversation */
#include "presentation/ui/replay/conversation_owner.h" /* a conversation belongs to its starter's slot */
/* The trade family of the replay. */
#include "presentation/ui/menus/ui_trade.h"
/* The faction family: the player faction's settings for every slot. */
/* It claims on the guard's hooks and uses the trade scope. */
#include "players/factions/ui_faction.h"
/* Slot k's own player settings (native_gate_player_settings_per_slot): the faction family's scopes and view. */
#include "presentation/ui/menus/player_settings.h"
/* The inventory family's native part: the inventory menu's Drop (a claim on the guard's hook). */
#include "players/inventory/ui_inventory.h"
#include "presentation/ui/replay/ui_plan_events.h"
#ifndef X4MP_RUST_UI_REPLAY

#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/replay/ui_replay/rust_check.h"
#endif
#endif

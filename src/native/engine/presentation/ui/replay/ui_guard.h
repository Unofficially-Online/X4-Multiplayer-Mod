/* UI guard: refuses every world-changing stock UI call that no replay family captures yet.
 * A person's UI runs on one client only, so a call that changes the world there would split the clients.
 * Each guarded entry (FFI export or Lua C function, from ui_guard_table) jumps to a shared routine that
 * refuses it in a client-local phase, or hands it to the replay family that claims it.
 * Turn on: native_gate_ui_guard = 'all' (on in every session; needs native_gate_ui_replay). Stop 164.
 * Limits: simulation code calling the same functions passes; a query (check-only flag) passes.
 * History: docs/native/history/ui_guard.md */

#ifndef X4MP_RUST_UI_GUARD /* the C module; Rust: src/native/rust/engine */
/* Entry points (the Lua surface is presentation/ui/replay/ui_guard/ui_guard_lua.h).
 *   uiguard_pins()                 gate.ui_guard_pins: the pin check, before modules patch X4
 *   uiguard_arm(groups)            gate.ui_guard: after gate.ui_replay, before the first tick
 *   uiguard_claim(i, fn), _unclaim  the claiming families at their arming: players/factions/ui_faction.h,
 *                                  players/inventory/ui_inventory.h, players/missions/ui_missions.h,
 *                                  presentation/ui/menus/ui_build.h and ui_compslot.h, pilot_foot_guard.h
 *   uiguard_pass(tick)             ui_replay.h uirep_guard_pass, every pass: install, check, and uninstall
 *                                  behind the window. A failure stops the replay (UIREP_STOP_REASON, 164).
 *   uiguard_arm_wait(groups)       gate.ui_guard_wait: after gate.ui_guard, before the load
 *   uiguard_admit_wait()           gate.load_requested, before the load begins: the guard goes in there,
 *                                  not at the first pass, with every entry the replay hooks later itself
 *   uiguard_end_wait()             ui_replay.h uirep_pass, before its own install: those entries out again
 *   uiguard_restore()              ui_replay.h uirep_restore, at the stop
 *   uiguard_decide(index, frame)   our shared routine, on every guarded call
 *   uiguard_status, _refusals_text  the UI_GUARD_STATUS row; the UI_GUARD_REFUSED rows */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_ui_guard   'all' (default) | a list of groups; needs native_gate_ui_replay.
 *                          Stop 164 (UIREP_STOP_REASON) names ui_guard_install, ui_guard_hook_lost or
 *                          ui_guard_restore.
 *   native_gate_ui_guard_wait  true (default): in the wait before the first step the groups orders, fleet,
 *                          trade, assets, build and conflict are refused | 'count': all run, the row counts
 *                          them | a list of groups | false: no guard in the wait. */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/ui/replay/ui_guard/types.h    the module's types and constants (no variable, no function)
 *   presentation/ui/replay/ui_guard/entries.h  the group names, the generated table, the state, claims, pins
 *   presentation/ui/replay/ui_guard/decide.h   a call's arguments in the rows, the decision on every call
 *   presentation/ui/replay/ui_guard/c_kept.h   our code near X4's image (kept C): shared routine, stubs
 *   presentation/ui/replay/ui_guard/install.h  install, check, uninstall, restore; the arming
 *   presentation/ui/replay/ui_guard/status.h   the status row and the refusal rows */

#include "presentation/ui/replay/ui_guard/types.h"
#include "presentation/ui/replay/ui_guard/entries.h"
#include "presentation/ui/replay/ui_guard/caller.h"
#include "presentation/ui/replay/ui_guard/decide.h"
#include "presentation/ui/replay/ui_guard/c_kept.h"
#include "presentation/ui/replay/ui_guard/install.h"
#include "presentation/ui/replay/ui_guard/status.h"
#else
#include "presentation/ui/replay/ui_guard/rust.h"
#endif

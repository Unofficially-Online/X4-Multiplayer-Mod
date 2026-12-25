/* UI trade: the trade menus' world changes become events of the player's slot, run everywhere at one tick.
 * Each player's trades, trade rules, prices and money moves charge that player's own faction account.
 * The menu's call is captured on its own client and runs everywhere inside that slot's faction scope.
 * Turn on: the trade family of native_gate_ui_replay (on in every session; stops as the replay does).
 * Limits: one faction scope at a time, opened only inside an apply on the frame thread.
 * History: docs/native/history/ui_trade.md */

#ifndef X4MP_RUST_UI_TRADE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * X4 keeps the player's money on the player faction. So a slot's call runs with g_PlayerFaction set to the
 * owner of that slot's ship: the faction scope. Two kinds of events: Lua globals the Lua core wraps
 * (UITRADE_OP_LUA), and FFI exports hooked here at their entries (UITRADE_OP_FFI), with a spec per export.
 * Captured in the local phases, they run in the probe's frame at the apply, in call order, on every client.
 * The receipt row UITRADE_1 holds every slot faction's balance: a trade on one client only is a mismatch. */

/* Entry points (the Lua surface is presentation/ui/menus/ui_trade/ui_trade_lua.h; the replay is
 * presentation/ui/replay/ui_replay.h).
 *   uitrade_pins()                      gate.ui_trade_pins() at arming, and the first pass
 *   uitrade_pass(tick)                  the replay's pass on the frame thread: install, check, stop
 *   uitrade_restore()                   the replay's restore, at the stop
 *   uitrade_event_ok(slot, op, ...)     the replay, a received section's trade event
 *   uitrade_subject(), uitrade_length()  gate.ui_trade_subject(), before a run
 *   uitrade_run(slot, data, n, ...)     gate.ui_trade_run(), at the apply on every client
 *   uitrade_scope_enter(), _leave()     gate.ui_trade_scope*() around Lua-run calls, and uitrade_run
 *   uitrade_slot_faction(), uitrade_balance(), uitrade_account_ensure()  gate.ui_trade_money and _account
 *   uitrade_company_keep()              gate.ui_trade_company
 *   uitrade_ship_given()                gate.ui_trade_given, and every module that knows a player by their ship
 *   uitrade_frame_text(), uitrade_status()  the UI_TRADE_FRAME and UI_TRADE_STATUS rows
 *   uitrade_w_*                         called by X4: the 17 hooked exports' entries
 *   uitrade_scope_open, uitrade_scope_saved  read by the faction, research and player settings modules */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_ui_replay   the trade family (bit 1024), in every session's families
 * A failed pass stops the replay: UIREP_STOP_REASON, with uitrade_why_text. */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/ui/menus/ui_trade/types.h     X4's addresses, the hooks' indices, list sizes, the pin type
 *   presentation/ui/menus/ui_trade/sites.h     the exports, Lua names and pins; the state; the pin check
 *   presentation/ui/menus/ui_trade/factions.h  factions, balances and accounts; the faction scope
 *   presentation/ui/menus/ui_trade/capture.h   a hooked call becomes an event; the 17 wrappers
 *   presentation/ui/menus/ui_trade/apply.h     events on the wire, their check and the apply
 *   presentation/ui/menus/ui_trade/install.h   install, the pass, the restore; the two rows */

#include "presentation/ui/menus/ui_trade/types.h"
#include "presentation/ui/menus/ui_trade/sites.h"
#include "presentation/ui/menus/ui_trade/factions.h"
#include "presentation/ui/menus/ui_trade/capture.h"
#include "presentation/ui/menus/ui_trade/apply.h"
#include "presentation/ui/menus/ui_trade/install.h"
#else
#include "presentation/ui/menus/ui_trade/rust.h"
#endif

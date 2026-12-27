/* UI lazy: what one client's UI looks at never brings a station's state up to date in the simulation.
 * X4 updates cargo, trade offers, unit capacity, builds and map ship refreshes lazily, when something asks, and
 * notes since when a waiting build lacks a ware, which wares a container needs and what money for them, takes away the
 * order behind one whose trade is gone, and takes a reservation that is over off its list; each client's UI asks at its
 * own times. A query from the UI (Lua or the map's drawing) is skipped; the simulation's own calls run keyed per
 * container, so whoever asks first gets the same result.
 * Turn on: native_gate_ui_lazy = 'key' (on in every session; also 'observe', 'block'). Stop 170.
 * Unit capacity is computed without updating the cache. Other queries show the last simulation state.
 * History: docs/native/history/ui_lazy.md */

#ifndef X4MP_RUST_UI_LAZY /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c; the Lua surface is presentation/ui/replay/ui_lazy/ui_lazy_lua.h).
 *   ul_window(from, to), ul_arm(mode)   lua_ui_lazy (gate.ui_lazy, the probe): before the snapshot load
 *   ul_cargo, ul_trade, ul_units,       called by X4 through the detours, any thread
 *   ul_build, ul_map, ul_note, ul_need,
 *   ul_money, ul_orders, ul_reserved, ul_reserved_all, ul_cargo_after
 *   ul_check()                          gate_tick_body, every gate tick: else stop 170 (UL_STOP_REASON)
 *   ul_restore()                        finish, at the stop
 *   ul_status(out, cap)                 lua_ui_lazy_status: the ui_lazy_status row
 *   ul_row(index, out, cap)             lua_ui_lazy_row: the probe's UI_LAZY_ROW lines
 *   ul_callers_text(out, cap)           lua_ui_lazy_callers: UI_LAZY_CALLERS */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_ui_lazy        'key' (default) | 'block' | 'observe'; needs native_gate_world_identities.
 *                              'observe' counts UI queries and runs them; 'block' skips them; 'key' also
 *                              seeds the simulation's calls per container. Stop 170: a detour not ours.
 *   native_gate_ui_lazy_rows   diagnostic: {from, to}, at most 600 ticks; every call in it is a row */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/ui/replay/ui_lazy/types.h     the constants and types of every part
 *   presentation/ui/replay/ui_lazy/state.h     the lazy updates' table and the state every part shares
 *   presentation/ui/replay/ui_lazy/query.h     who asks: the stack, the rows, the callers table, the decision
 *   presentation/ui/replay/ui_lazy/detours.h   the detours: skip a UI query, or run the call keyed
 *   presentation/ui/replay/ui_lazy/install.h   install, the tick check, restore
 *   presentation/ui/replay/ui_lazy/status.h    the probe's row text and the status row */

#include "presentation/ui/replay/ui_lazy/types.h"
#include "presentation/ui/replay/ui_lazy/state.h"
#include "presentation/ui/replay/ui_lazy/query.h"
#include "presentation/ui/replay/ui_lazy/detours.h"
#include "presentation/ui/replay/ui_lazy/install.h"
#include "presentation/ui/replay/ui_lazy/status.h"
#else
#include "presentation/ui/replay/ui_lazy/rust.h"
#endif

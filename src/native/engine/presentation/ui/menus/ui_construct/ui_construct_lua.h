/* UI construct, Lua surface: gate.runtime_ids_probe(1|0), the edges of the probe's own frame.
 * The probe's frame runs in slot 6 and is not the view: the station editor's ID draws are put back around it.
 * Turn on: with the build family of native_gate_ui_replay (on in every session).
 * History: docs/native/history/ui_construct.md */

#ifndef X4MP_RUST_UI_CONSTRUCT /* the C Lua methods; Rust: rust_lua.h */
/* Entry points.
 *   lua_runtime_ids_probe(1|0)    tools/dev/native_gate_probe.lua, at the start and end of its frame */

/* ---- Lua bindings ---- */

static int lua_runtime_ids_probe(lua_State *L) {
    if (accept_ui()) {
        LONG on = p_lua_tonumber(L, 1) != 0;
        if (InterlockedExchange(&rid_probe_frame, on) != on) {
            uicons_cid_probe(on); /* the station editor's ID draws (presentation/ui/menus/ui_construct.h) */
            uicode_probe(on);
            ul_need_probe(on); /* the menus' copies of a container's needs (presentation/ui/replay/ui_lazy.h) */
        }
    }
    return 0;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/menus/ui_construct/rust_check.h"
#endif
#else
#include "presentation/ui/menus/ui_construct/rust_lua.h"
#endif

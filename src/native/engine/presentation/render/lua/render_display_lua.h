/* Render display, Lua surface: the probe's arming and status calls of the display-only render modules.
 * render_display (camera, motion, clock, wide, rows), render_radar, render_shots, render_ahead,
 * render_frames' pacing and render_smooth.
 * Turn on: through each module's switch; the probe calls these before the start and reads their rows.
 * History: docs/native/history/render_display.md */

#ifndef X4MP_RUST_RENDER_DISPLAY /* the C Lua methods; Rust: rust_lua.h */
/* Entry points: every function below, called by tools/dev/native_gate_probe.lua on the UI thread
 * (render_ahead's switch also by the chat's '/ahead on|off'). Each section names its module. */

/* ---- render_display: gate.render_camera, _motion, _display_rows, _display_status, _display_row ---- */

static int lua_render_mode(lua_State *L, int camera) {
    size_t length = 0;
    const char *mode = p_lua_tolstring(L, 1, &length);
    p_lua_pushnumber(L, rdisp_arm(camera, rdisp_mode_of(mode, length), used));
    return 1;
}
static int lua_render_camera(lua_State *L) {
    return lua_render_mode(L, 1);
}
static int lua_render_motion(lua_State *L) {
    return lua_render_mode(L, 0);
}
static int lua_render_display_rows(lua_State *L) {
    int ok = rdisp_armed && (!used || rdisp_rows_on);
    if (ok) {
        rdisp_rows_on = 1;
    }
    p_lua_pushnumber(L, ok);
    return 1;
}
static int lua_render_display_status(lua_State *L) {
    char out[2560]; /* its widest row is just over 2 KB */
    out[0] = 0;
    int n = srow_done("render_display_status", out, sizeof(out),
                      accept_ui() ? rdisp_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* The row at the cursor (or the oldest kept) and the next cursor; nil when there is none yet. */
static int lua_render_display_row(lua_State *L) {
    char out[256];
    double cursor = p_lua_tonumber(L, 1);
    uint64_t next = 0;
    int n = accept_ui() && isfinite(cursor) && cursor >= 0 && floor(cursor) == cursor
                    ? rdisp_row_text((uint64_t)cursor, out, sizeof(out), &next)
                    : 0;
    if (!n) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushlstring(L, out, (size_t)n);
    p_lua_pushnumber(L, (double)next);
    return 2;
}
/* gate.render_clock(mode) 'gap' | 'steady': render_display's display clock. */
static int lua_render_clock(lua_State *L) {
    size_t length = 0;
    const char *mode = p_lua_tolstring(L, 1, &length);
    p_lua_pushnumber(L, rdisp_clock_arm(rdisp_clock_of(mode, length), used));
    return 1;
}
/* gate.render_wide(on), gate.render_wide_status(): stage 3 beyond the camera's zone. */
static int lua_render_wide(lua_State *L) {
    const double on = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, (on == 0 || on == 1 || on == 2) && rdisp_wide_arm((int)on, used));
    return 1;
}
static int lua_render_wide_status(lua_State *L) {
    char out[512];
    out[0] = 0;
    int n = srow_done("render_wide_status", out, sizeof(out),
                      accept_ui() ? rdisp_wide_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#else
#include "presentation/render/render_display/rust_lua.h"
#endif
#include "presentation/render/lua/render_display_lua/shared.h"
#ifndef X4MP_RUST_RENDER_DISPLAY

#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/render/render_display/rust_check.h"
#endif
#endif

/* UI keys: the chat's keyboard, read by the gate because X4's UI Lua cannot call Windows.
 * gate.ui_key(vk) gives a key's state while this X4's window is in front; gate.ui_key_map maps scan codes;
 * gate.ui_char_key names the key (and Shift / AltGr) that types a character on this layout.
 * gate.ui_foreground() says whether the window is in front, and when it comes back to the front it runs
 * X4's own cursor-mode refresh, so the mouse steers again after Alt+Tab.
 * No switch of its own: always there for the chat (tools/dev/native_gate_chat.lua). Never the simulation.
 * History: docs/native/history/ui_keys.md */

#ifndef X4MP_RUST_UI_KEYS /* the C module; Rust: src/native/rust/engine */

#else
#include "presentation/ui/replay/ui_keys/rust.h"
#endif
#include "core/front_window.h"
#ifndef X4MP_RUST_UI_KEYS

/* Entry points: Lua methods registered in core/gate.c, called by tools/dev/native_gate_chat.lua on X4's UI
 * thread at every chat poll.
 *   lua_ui_key          gate.ui_key(vk): GetAsyncKeyState in front, 0 behind, nil outside 1..254
 *   lua_ui_key_map      gate.ui_key_map(code, map): MapVirtualKeyW, map 1 or 2, else nil
 *   lua_ui_char_key     gate.ui_char_key(code point): VkKeyScanW, vk + 256 * (Shift 1, Ctrl 2, Alt 4)
 *   lua_ui_foreground   gate.ui_foreground(): 1 while the window is in front, whose is, 1 in X4's text mode;
 *                       refreshes the cursor's mode */

/* ---- State ---- */

typedef SHORT(WINAPI *ui_key_fn)(int);
static ui_key_fn ui_key_override;      /* tests only: replaces GetAsyncKeyState */
static int ui_key_foreground_override; /* tests only: 1 ours, -1 another process's */
/* The window's place at the last poll (-1 unknown, 0 behind, 1 in front) and the refreshes run: UI thread. */
static int ui_focus_was = -1;
static volatile LONG64 ui_focus_refreshes;
static void (*ui_focus_reset_test)(void); /* tests: in place of X4's refresh */

/* ---- Key state ---- */

/* 1 while this process has the foreground window: with two X4 windows on one PC only one reacts. */
static int ui_key_foreground(void) {
    return ui_key_foreground_override ? ui_key_foreground_override > 0 : front_window() == FRONT_OURS;
}
/* The key's state for the UI, or -1 for a virtual key outside 1..254. */
static int ui_key_state(int vk) {
    if (vk < 1 || vk > 254) {
        return -1;
    }
    if (!ui_key_foreground()) {
        return 0;
    }
    return (int)(unsigned short)(ui_key_override ? ui_key_override : GetAsyncKeyState)(vk);
}
static int lua_ui_key(lua_State *L) {
    int state = ui_key_state((int)p_lua_tonumber(L, 1));
    if (state < 0) {
        p_lua_pushnil(L);
    } else {
        p_lua_pushnumber(L, (double)state);
    }
    return 1;
}

/* ---- Cursor mode after the window comes back ---- */

/* X4 sets its cursor mode at input context changes, not at its own activation. A change made while the
 * window was behind left the mouse dead in flight. The first poll in front again runs X4's own refresh. */
static void ui_focus_note(int front) {
    if (front && !ui_focus_was) {
        if (ui_focus_reset_test) {
            ui_focus_reset_test();
            InterlockedIncrement64(&ui_focus_refreshes);
        } else {
            unsigned char *input = NULL;
            if (pnat_base && pnat_fn.steer_reset &&
                read_local(X4B(pnat_base, PNAT_INPUT), (void *)&input, 8) && input) {
                pnat_fn.steer_reset((void *)input, 0);
                InterlockedIncrement64(&ui_focus_refreshes);
            }
        }
    }
    ui_focus_was = front ? 1 : 0;
}
/* gate.ui_foreground(): the chat's notice when the window is not in front, and whose is (enum front_owner). */
static int lua_ui_foreground(lua_State *L) {
    const int front = ui_key_foreground();
    ui_focus_note(front);
    p_lua_pushnumber(L, front ? 1.0 : 0.0);
    p_lua_pushnumber(L, (double)front_window());
    p_lua_pushnumber(L, (double)pstk_text_mode());
    return 3;
}

/* ---- Key map ---- */

static int lua_ui_key_map(lua_State *L) {
    double code = p_lua_tonumber(L, 1), map = p_lua_tonumber(L, 2);
    if (code < 0 || code > 0xffff || (map != 1 && map != 2)) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, (double)MapVirtualKeyW((UINT)code, (UINT)map));
    return 1;
}
/* gate.ui_char_key(code point): the key that types it on this thread's (the window's) layout, with the
 * modifiers it needs in the high byte; nil outside 1..65535 or when no key types it (a low byte of 255). */
static int lua_ui_char_key(lua_State *L) {
    double code = p_lua_tonumber(L, 1);
    if (!(code >= 1 && code <= 0xffff)) {
        p_lua_pushnil(L);
        return 1;
    }
    const unsigned short bits = (unsigned short)VkKeyScanW((WCHAR)(unsigned)code);
    if ((bits & 0xff) == 0xff) {
        p_lua_pushnil(L);
        return 1;
    }
    p_lua_pushnumber(L, (double)bits);
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/replay/ui_keys/rust_check.h"
#endif
#endif

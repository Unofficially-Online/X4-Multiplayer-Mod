/* Runtime IDs (Lua): gate.runtime_ids and its arming calls, status, rows and row rings; gate.saved_identity.
 * Module: determinism/creation/runtime_ids.h. core/gate.c includes this file where they stood.
 * History: docs/native/history/runtime_ids.md */

#ifndef X4MP_RUST_RUNTIME_IDS /* the C Lua methods; Rust: rust_lua.h */
/* ---- Saved IDs ---- */

/* saved_identity(runtime ID, decimal): the saved ID as 16 hex, zeros when none (world_identity_lookup). */
static int lua_saved_identity(lua_State *L) {
    size_t size = 0;
    const char *text = p_lua_tolstring(L, 1, &size);
    uint64_t runtime = 0;
    if (!text || !size || size > 20 || !accept_ui()) {
        p_lua_pushnil(L);
        return 1;
    }
    for (size_t i = 0; i < size; i++) {
        unsigned digit = (unsigned)(text[i] - '0');
        if (digit > 9 || runtime > (UINT64_MAX - digit) / 10) {
            p_lua_pushnil(L);
            return 1;
        }
        runtime = runtime * 10 + digit;
    }
    char out[17];
    snprintf(out, sizeof(out), "%016llx", (unsigned long long)world_identity_lookup(runtime));
    p_lua_pushlstring(L, out, 16);
    return 1;
}

/* ---- Arming ---- */

/* runtime_ids(base): right before LoadGame; base 0 observes. */
static int lua_runtime_ids(lua_State *L) {
    double base = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, isfinite(base) && base >= 0 && base <= RID_BASE_MAX && floor(base) == base &&
                                rid_arm((uint32_t)base));
    return 1;
}
/* runtime_ids_local(): right after runtime_ids with a base; the view's allocations on their own lists. */
static int lua_runtime_ids_limit(lua_State *L) {
    double slots = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, accept_ui() && isfinite(slots) && slots >= 1 && slots <= RID_LIMIT_MAX &&
                                floor(slots) == slots && rid_limit_set((uint32_t)slots));
    return 1;
}

static int lua_runtime_ids_local(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && rid_local_arm());
    return 1;
}
/* runtime_ids_ui_elements(): right after runtime_ids_local.
 * A UI element's attention change takes local IDs. */
static int lua_runtime_ids_ui_elements(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && rid_ui_elements_arm());
    return 1;
}

/* ---- Status and rows ---- */

static int lua_runtime_ids_ui_elements_status(lua_State *L) {
    char out[192];
    out[0] = 0;
    status_row row = status_begin(out, sizeof(out));
    status_int(&row, "on", rid_ui_elements_on);
    status_i64(&row, "allocs", InterlockedCompareExchange64(&rid_ui_element_allocs, 0, 0));
    status_i64(&row, "misses", InterlockedCompareExchange64(&rid_ui_element_misses, 0, 0));
    status_i64(&row, "load_calls", InterlockedCompareExchange64(&rid_load_ui_calls, 0, 0));
    status_i64(&row, "load_maps", InterlockedCompareExchange64(&rid_load_maps, 0, 0));
    const int n = srow_done("runtime_ids_ui_elements_status", out, sizeof(out), status_length(&row));
    if (n > 0 && (size_t)n < sizeof(out)) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_runtime_ids_status(lua_State *L) {
    char out[1200];
    out[0] = 0;
    int n = srow_done("runtime_ids_status", out, sizeof(out), accept_ui() ? rid_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* The next ID as 16 hex; nil while runtime IDs are off. */
static int lua_runtime_ids_word(lua_State *L) {
    char out[32];
    int n = accept_ui() && rid_mode ? snprintf(out, sizeof(out), "%016llx", (unsigned long long)rid_next_id)
                                    : 0;
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_runtime_ids_map_row(lua_State *L) {
    char out[640];
    int n = accept_ui() ? rid_map_row(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_runtime_ids_caller_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[512]; /* the widest row, with a cue name, as the Linux gate's */
    int n = accept_ui() && isfinite(index) && index >= 0 && index < RID_CALLERS && floor(index) == index
                    ? rid_caller_row((unsigned)index, out, sizeof(out))
                    : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* ---- Row rings (diagnostic) ---- */

/* runtime_ids_rows(): native_gate_runtime_ids_rows, with a base set, before the seal. */
static int lua_runtime_ids_rows(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && rid_rows_arm());
    return 1;
}
/* runtime_ids_row(i): RUNTIME_IDS_ROW i. */
static int lua_runtime_ids_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[1024];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && index < 9007199254740992.0 && floor(index) == index) {
        n = rid_row((uint64_t)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
static int lua_runtime_ids_removes(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && rid_removes_arm());
    return 1;
}
static int lua_runtime_ids_remove_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[512];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && index < 9007199254740992.0 && floor(index) == index) {
        n = rid_remove_row((uint64_t)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/creation/runtime_ids/rust_check.h"
#endif
#else
#include "determinism/creation/runtime_ids/rust_lua.h"
#endif

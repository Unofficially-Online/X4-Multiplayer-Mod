/* Nav meshes (Lua): the gate.nav_mesh methods (determinism/navigation/nav_mesh.h): arming, the 'navmesh'
 * input section and its agreement, the hot join's window, the watch, rows and status. The probe
 * (tools/dev/native_gate_probe.lua) calls them on the UI thread. core/gate.c includes this file where these
 * functions stood in the unit.
 * History: docs/native/history/nav_mesh.md */

#ifndef X4MP_RUST_NAV_MESH /* the C Lua methods; Rust: rust_lua.h */
/* ---- Arming ---- */

/* gate.nav_mesh(mode[, model[, pose[, release]]]): before the first admitted frame; 1 armed.
 *   mode     'observe', 'sync' or 'async'
 *   model     'async' only: the release model 'base:geom:tile:safety:kmin:kmax:sync:coalesce'; nil: built in
 *   pose      'sim': the gather reads simulation poses on the join's thread; 'stock'/nil: X4's view caches
 *   release   'agreed' ('async' on the protocol 3 wire: released when every client built it, see
 *             gate.nav_mesh_report and gate.nav_mesh_agree), 'apart' (the same where the clients may
 *             ask for different plans) or 'model'/nil (at T + K) */
static int lua_nav_mesh(lua_State *L) {
    size_t length = 0, model_length = 0, pose_length = 0, release_length = 0;
    const char *mode = p_lua_tolstring(L, 1, &length);
    const char *model = p_lua_tolstring(L, 2, &model_length);
    const char *pose = p_lua_tolstring(L, 3, &pose_length);
    const char *release = p_lua_tolstring(L, 4, &release_length);
    int m = mode && length == 7 && !memcmp(mode, "observe", 7) ? NMESH_OBSERVE
            : mode && length == 4 && !memcmp(mode, "sync", 4)  ? NMESH_SYNC
            : mode && length == 5 && !memcmp(mode, "async", 5) ? NMESH_ASYNC
                                                               : NMESH_OFF;
    const int sim = pose && pose_length == 3 && !memcmp(pose, "sim", 3);
    if (pose && !sim && !(pose_length == 5 && !memcmp(pose, "stock", 5))) {
        m = NMESH_OFF;
    }
    if (pose && m == NMESH_OBSERVE && sim) {
        m = NMESH_OFF;
    }
    if (model && (m != NMESH_ASYNC || !nmesh_set_model(model, model_length))) {
        m = NMESH_OFF;
    }
    if (m != NMESH_OFF && !nmesh_set_pose(sim)) {
        m = NMESH_OFF;
    }
    const int agreed = release && release_length == 6 && !memcmp(release, "agreed", 6)  ? 1
                       : release && release_length == 5 && !memcmp(release, "apart", 5) ? NMESH_APART
                                                                                        : 0;
    if (release && !agreed && !(release_length == 5 && !memcmp(release, "model", 5))) {
        m = NMESH_OFF;
    }
    if (agreed && m != NMESH_ASYNC) {
        m = NMESH_OFF;
    }
    if (m != NMESH_OFF && !nmesh_set_release(agreed)) {
        m = NMESH_OFF;
    }
    p_lua_pushnumber(L, m != NMESH_OFF && nmesh_arm(m));
    return 1;
}
/* gate.nav_mesh_slow(ms): test only, this client's background builds wait ms (0..600000) longer; 1 set. */
static int lua_nav_mesh_slow(lua_State *L) {
    double ms = p_lua_tonumber(L, 1);
    int ok = accept_ui() && isfinite(ms) && ms >= 0 && ms <= 600000 && floor(ms) == ms;
    if (ok) {
        InterlockedExchange(&nmesh_slow_ms, (LONG)ms);
    }
    p_lua_pushnumber(L, ok ? 1.0 : 0.0);
    return 1;
}

/* ---- Agreement through the input wire ---- */

/* gate.nav_mesh_report(): this client's 'navmesh' input section (8 hex digits); nil while no build waits for
 * agreement or this client's is not done. */
static int lua_nav_mesh_report(lua_State *L) {
    char out[2 * NMESH_AGREE_BYTES + 1];
    int n = accept_ui() ? nmesh_report_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.nav_mesh_agree(tick, clients, payloads): every slot's admitted 'navmesh' section, comma separated
 * ('' for none); the receipt (NMA_1), nil when refused. A slot that does not play at those blobs' proposal
 * tick is not waited for (noct_silent_slots). */
static int lua_nav_mesh_agree(lua_State *L) {
    double tick = p_lua_tonumber(L, 1), clients = p_lua_tonumber(L, 2);
    const char *payloads = p_lua_tolstring(L, 3, NULL);
    char out[32];
    int n = 0;
    if (accept_ui() && isfinite(tick) && tick >= 0 && floor(tick) == tick && isfinite(clients) &&
        floor(clients) == clients && clients >= 1 && clients <= GATE_CLIENTS_MAX && clients == wire_clients) {
        n = nmesh_agree_text((uint64_t)tick, (unsigned)clients, payloads,
                             noct_silent_slots((unsigned)clients, (uint64_t)tick), out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* ---- The watch (diagnostic) ---- */

/* gate.nav_mesh_watch(): NAV_MESH_REQ_ROW and NAV_MESH_GEOM_ROW rows, after gate.nav_mesh, before the first
 * admitted frame; 1 armed. */
static int lua_nav_mesh_watch(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && nmesh_watch_arm());
    return 1;
}
/* gate.nav_mesh_req_row(index): the NAV_MESH_REQ_ROW of that index, or nil. */
static int lua_nav_mesh_req_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[512];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && index < 9007199254740992.0 && floor(index) == index) {
        n = nmesh_req_row_text((uint64_t)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.nav_mesh_geom_row(index): the NAV_MESH_GEOM_ROW of that index, or nil. */
static int lua_nav_mesh_geom_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[512];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && index < 9007199254740992.0 && floor(index) == index) {
        n = nmesh_geom_row_text((uint64_t)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}

/* ---- The hot join ---- */

/* gate.nav_mesh_window(T): 'async', every session client at a hot join's save: nothing in flight at T, and
 * builds from T to T + 10 run inside their joins; 1, or 0 refused. */
static int lua_nav_mesh_window(lua_State *L) {
    const double n = p_lua_tonumber(L, 1);
    p_lua_pushnumber(L, isfinite(n) && floor(n) == n && n >= 1.0 && n <= 1e9 && nmesh_window_at((uint64_t)n)
                                ? 1.0
                                : 0.0);
    return 1;
}

/* ---- Status and rows ---- */

/* gate.nav_mesh_status(): the NAV_MESH row, or nil. */
static int lua_nav_mesh_status(lua_State *L) {
    char out[8192];
    out[0] = 0;
    int n = srow_done("nav_mesh_status", out, sizeof(out), accept_ui() ? nmesh_status(out, sizeof(out)) : 0);
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.nav_mesh_frame(): the receipt for the declared state ('sync'), nil otherwise. */
static int lua_nav_mesh_frame(lua_State *L) {
    char out[64];
    int n = accept_ui() ? nmesh_frame_text(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.nav_mesh_row(index): the NAV_MESH_ROW of that build, or nil. */
static int lua_nav_mesh_row(lua_State *L) {
    double index = p_lua_tonumber(L, 1);
    char out[512];
    int n = 0;
    if (accept_ui() && isfinite(index) && index >= 0 && index < 9007199254740992.0 && floor(index) == index) {
        n = nmesh_row_text((uint64_t)index, out, sizeof(out));
    }
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/navigation/nav_mesh/rust_check.h"
#endif
#else
#include "determinism/navigation/nav_mesh/rust_lua.h"
#endif

/* diagnostics/motion_digest.h's Lua side. gate.motion_digest(tick): the step's motion part
 * ("MOTION_1:<hash>:<near rows>:<slice rows>"), or nil and the stage; armed at the first call (its
 * pins); with a second argument 1 only hands it to the lane (motion_beside.h): 1 or 0. gate.motion_digest_status(): the MOTION_DIGEST status (us= the last step's cost).
 * gate.motion_digest_rows(from, to, all_from, all_to, raw_from, raw_to): the ring's rows of steps
 * [from, to] as lines (MOTION_STEP, MOTION_HASHES: every row in [all_from, all_to], the near rows
 * elsewhere; MOTION_SHIP: the raw words in [raw_from, raw_to]), nil when none is held. */
#include "diagnostics/lua/motion_beside.h"
static int mdg_lua_tick(lua_State *L, int at, uint64_t *tick) {
    const double value = p_lua_tonumber(L, at);
    if (!isfinite(value) || value < 0 || floor(value) != value || value >= 9007199254740992.0) {
        return 0;
    }
    *tick = (uint64_t)value;
    return 1;
}
static int lua_motion_digest(lua_State *L) {
    char out[96];
    int n = 0;
    uint64_t tick = 0;
    if (p_lua_tonumber(L, 2) == 1) {
        p_lua_pushnumber(L, accept_ui() && mdg_lua_tick(L, 1, &tick) && mdg_lane_start(tick));
        return 1;
    }
    if (accept_ui() && mdg_lua_tick(L, 1, &tick) && tick >= 1 && mdg_arm()) {
        n = mdg_lane_frame(tick, out, sizeof(out));
    }
    if (n > 0) {
        p_lua_pushlstring(L, out, (size_t)n);
        return 1;
    }
    p_lua_pushnil(L);
    p_lua_pushlstring(L, mdg_stage, strlen(mdg_stage));
    return 2;
}
static int lua_motion_digest_status(lua_State *L) {
    char out[768];
    out[0] = 0;
    int n = srow_done("motion_digest_status", out, sizeof(out), mdg_status(out, sizeof(out)));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
#define MDG_TEXT_BYTES (8u << 20)
#ifdef X4_RUST_BRIDGE
extern void x4sown_steered_wants(uint64_t from, uint64_t to); /* perf/sector_owner/steered.rs */
#else
static void x4sown_steered_wants(uint64_t from, uint64_t to) {
    (void)from;
    (void)to;
}
#endif
static int lua_motion_digest_rows(lua_State *L) {
    static char *mdg_text;
    uint64_t t[6];
    size_t n = 0;
    for (int i = 0; i < 6; i++) {
        if (!mdg_lua_tick(L, i + 1, &t[i])) {
            p_lua_pushnil(L);
            return 1;
        }
    }
    if (!mdg_text) {
        mdg_text = VirtualAlloc(NULL, MDG_TEXT_BYTES, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
#ifdef SESSION_BUFFER
        SESSION_BUFFER(mdg_text);
#endif
    }
    if (accept_ui() && mdg_text && t[0] <= t[1] && t[1] - t[0] < MDG_RING_STEPS) {
        x4sown_steered_wants(t[0], t[1]);
        n = mdg_rows_text(t[0], t[1], t[2], t[3], t[4], t[5], mdg_text, MDG_TEXT_BYTES);
    }
    if (n) {
        p_lua_pushlstring(L, mdg_text, n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
/* gate.motion_slice_watch(k): the slice watch (diagnostics/motion_digest.h MDG_FLAG_WATCH; diagnostic, never
 * hashed): k = 1..64 the ships of slice index k-1 every step in the ring's rows, 0 off; returns k, nil for any other
 * value. */
static int lua_motion_slice_watch(lua_State *L) {
    const double value = p_lua_tonumber(L, 1);
    if (!accept_ui() || !isfinite(value) || value < 0 || value > MDG_PERIOD || floor(value) != value) {
        p_lua_pushnil(L);
        return 1;
    }
    mdg.watch_slice = (unsigned)value;
    p_lua_pushnumber(L, value);
    return 1;
}

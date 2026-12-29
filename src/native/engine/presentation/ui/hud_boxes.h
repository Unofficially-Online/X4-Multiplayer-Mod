/* HUD boxes: the HUD's boxes and icons around ships move in every drawn frame, not once a step.
 * X4's target system places them in a script that runs once a step, so between steps they stood still
 * while the ships and the camera moved on in the picture.
 * In every drawn frame the gate runs a small Lua chunk in the target system's state, then updates its scene.
 * Turn on: native_gate_hud_boxes (on in every session; needs native_gate_player_colours). Display only.
 * Limits: a failed chunk or call turns it off for the session; a closed Lua state is never called.
 * History: docs/native/history/hud_boxes.md */

#ifndef X4MP_RUST_HUD_BOXES /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The getElapsedTime hook of player_colours passes the target system's onUpdate here: the chunk runs once in
 * its environment and leaves X4LAN_BOXES in the registry, with a sentinel whose __gc forgets the state when
 * it closes. In every slot 10 call X4LAN_BOXES moves each box to this frame's projection, and X4's scene
 * update is run once more so the positions reach the draw lists. The player camera's matrix cache is emptied
 * first in a step's frame. */

/* Entry points.
 *   hbox_arm(chunk, size, why)   lua_hud_boxes below (gate.hud_boxes): after gate.player_colours (UI thread)
 *   hbox_note(L)                 players/player_colours.h: the getElapsedTime hook (UI thread)
 *   hbox_frame()                 players/slots/pilot_present.h pres_render_call: each slot 10 call
 *   hbox_restore()               players/player_colours.h: at its restore (the stop)
 *   hbox_status(out, cap)        lua_hud_boxes_status below: the HUD_BOXES row */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_hud_boxes   default on; needs native_gate_player_colours */

#include "presentation/ui/hud_boxes/types.h" /* X4's numbers, the Lua constants, the function table's type */

/* ---- State (UI thread: the hook and slot 10 both run on it) ---- */

#include "presentation/ui/hud_boxes/c_shared.h" /* the Lua API table (C-owned) */
static int hbox_armed, hbox_off, hbox_ref = HBOX_NOREF;
static void *hbox_L; /* the target system's lua_State */
static uint64_t hbox_generation; /* the sentinel of the current state carries this */
static uint64_t hbox_closed, hbox_gone;
static uint64_t hbox_seen_tick, hbox_injected, hbox_notes, hbox_frames, hbox_calls, hbox_thread, hbox_stale,
        hbox_unheld, hbox_moved, hbox_moves_big;
static double hbox_sum, hbox_max, hbox_last_max, hbox_jitter_sq, hbox_jitter_max;
static uint64_t hbox_jitter_n;
static uint64_t hbox_links_up, hbox_links_down,
        hbox_links_back; /* the HUD's target elements by object: got, lost, back soon */
/* The scene's update and the camera's pre-pass (types.h). */
static hbox_functions hbox_fn;
static unsigned char *(*hbox_scene_override)(void *presentation);
static int hbox_pins_checked, hbox_step_valid;
static uint64_t hbox_commits, hbox_commit_us_sum, hbox_commit_us_max, hbox_no_scene, hbox_blocks_n,
        hbox_gap_n, hbox_gap_big, hbox_drawn_n;
static double hbox_gap_sum, hbox_gap_max, hbox_drawn_sum, hbox_drawn_max;
static void *hbox_step_element;
static float hbox_step_xy[2]; /* the biggest box and where the step's script put it */
static char hbox_chunk[HBOX_CHUNK_MAX];
static size_t hbox_chunk_size;
static const char *hbox_why = "-";
static char hbox_error[96];

/* ---- Lua API and the sentinel ---- */

#include "presentation/ui/hud_boxes/c_kept.h" /* the Lua API resolved by name */
/* The sentinel's __gc: the state it lives in is ending (lua_close) or it was replaced. Only the current one
 * forgets. */
static int hbox_sentinel_gc(lua_State *L) {
    const uint64_t *mark = (const uint64_t *)hbox_lua.touserdata(L, 1);
    if (mark && *mark == hbox_generation && hbox_L) {
        hbox_L = NULL;
        hbox_ref = HBOX_NOREF;
        ++hbox_closed;
    }
    return 0;
}
/* Under lua_cpcall (an allocation that fails is an error there, not a jump out of the hook): the userdata
 * with its generation, its metatable with __gc, kept in the registry under HBOX_SENTINEL (a former one there
 * becomes garbage). */
static int hbox_sentinel_make(lua_State *L) {
    const uint64_t *generation = (const uint64_t *)hbox_lua.touserdata(L, 1);
    uint64_t *mark = (uint64_t *)hbox_lua.newuserdata(L, sizeof(uint64_t)); /* 2 */
    *mark = generation ? *generation : 0;
    hbox_lua.createtable(L, 0, 1); /* 3: its metatable */
    hbox_lua.pushcclosure(L, hbox_sentinel_gc, 0);
    hbox_lua.setfield(L, 3, "__gc");
    hbox_lua.setmetatable(L, 2);
    hbox_lua.setfield(L, HBOX_REGISTRY, HBOX_SENTINEL); /* pops the userdata */
    return 0;
}

/* ---- Finding the target system's onUpdate ---- */

static void hbox_fail(const char *why, lua_State *L) {
    size_t n = 0;
    const char *text = pcol_lua.tolstring ? pcol_lua.tolstring(L, -1, &n) : NULL;
    snprintf(hbox_error, sizeof(hbox_error), "%.*s", (int)(n < 80 ? n : 80), text ? text : "?");
    hbox_off = 1;
    hbox_why = why;
}
/* The getElapsedTime hook's caller (UI thread). Every value it pushes is gone at its return. */
static void hbox_note(lua_State *L) {
    if (!hbox_armed || hbox_off || !L || !pcol_lua.gettop || !hbox_lua.getupvalue) {
        return;
    }
    ++hbox_notes;
    if (L == hbox_L && hbox_ref != HBOX_NOREF) {
        hbox_seen_tick = stats.issued;
        return;
    }
    pcol_debug ar;
    const int top = pcol_lua.gettop(L);
    memset(&ar, 0, sizeof(ar));
    if (!pcol_lua.getstack(L, 1, &ar) || !pcol_lua.getinfo(L, "f", &ar)) {
        pcol_lua.settop(L, top);
        return;
    } /* top+1: the caller */
    pcol_lua.getfenv(L, top + 1); /* top+2: its environment */
    int target = 0;
    if (pcol_lua.type(L, top + 2) == PCOL_LUA_TTABLE) {
        pcol_lua.getfield(L, top + 2, "config");
        if (pcol_lua.type(L, -1) == PCOL_LUA_TTABLE) {
            pcol_lua.getfield(L, -1, "relationColor");
            target = pcol_lua.type(L, -1) == PCOL_LUA_TTABLE;
        }
    }
    pcol_lua.settop(L, top + 2);
    if (!target) {
        pcol_lua.settop(L, top);
        return;
    }
    /* the caller's upvalue 'private' with its target element list (the onUpdate; other callers have none) */
    int found = 0;
    for (int i = 1; i <= 255 && !found; i++) {
        const char *name = hbox_lua.getupvalue(L, top + 1, i);
        if (!name) {
            break;
        }
        if (!strcmp(name, "private") && pcol_lua.type(L, -1) == PCOL_LUA_TTABLE) {
            pcol_lua.getfield(L, -1, "targetElements");
            found = pcol_lua.type(L, -1) == PCOL_LUA_TTABLE;
            pcol_lua.settop(L, top + 3); /* top+3: private */
        }
        if (!found) {
            pcol_lua.settop(L, top + 2);
        }
    }
    if (!found) {
        pcol_lua.settop(L, top);
        return;
    }
    hbox_lua.setfield(L, top + 2, "X4LAN_BOX_PRIVATE"); /* pops private */
    if (pcol_lua.loadbuffer(L, hbox_chunk, hbox_chunk_size, "=x4lan_hud_boxes")) {
        hbox_fail("chunk", L);
        pcol_lua.settop(L, top);
        return;
    }
    pcol_lua.pushvalue(L, top + 2);
    pcol_lua.setfenv(L, -2);
    if (pcol_lua.pcall(L, 0, 0, 0)) {
        hbox_fail("chunk", L);
        pcol_lua.settop(L, top);
        return;
    }
    pcol_lua.getfield(L, top + 2, HBOX_MARKER);
    const int marked = pcol_lua.type(L, -1) == PCOL_LUA_TNUMBER;
    pcol_lua.settop(L, top + 2);
    pcol_lua.getfield(L, top + 2, "X4LAN_BOXES");
    if (!marked || pcol_lua.type(L, -1) != HBOX_TFUNCTION) {
        hbox_off = 1;
        hbox_why = "marker";
        pcol_lua.settop(L, top);
        return;
    }
    hbox_ref = hbox_lua.ref(L, HBOX_REGISTRY); /* pops the function */
    pcol_lua.settop(L, top);
    if (hbox_ref < 0) {
        hbox_ref = HBOX_NOREF;
        hbox_off = 1;
        hbox_why = "ref";
        return;
    }
    /* the state's end forgets it (hbox_sentinel_gc); without the sentinel the state is never kept */
    uint64_t generation = hbox_generation + 1;
    if (hbox_lua.cpcall(L, hbox_sentinel_make, &generation)) {
        hbox_fail("sentinel", L);
        hbox_ref = HBOX_NOREF;
        pcol_lua.settop(L, top);
        return;
    }
    pcol_lua.settop(L, top);
    hbox_generation = generation;
    hbox_L = L;
    hbox_seen_tick = stats.issued;
    ++hbox_injected;
    hbox_why = "-";
}

/* ---- X4's scene ---- */

static int hbox_pins(void) {
    if (!hbox_pins_checked) {
        const int ok = image && hash_ok(X4P(HBOX_SCENE_UPDATE), HBOX_SCENE_PIN, HBOX_SCENE_SHA) &&
                       hash_ok(X4P(HBOX_BLOCKS), 0xde, HBOX_BLOCKS_SHA);
        if (ok) {
            hbox_fn.update = (hbox_obj_fn)(void *)(X4P(HBOX_SCENE_UPDATE));
            hbox_fn.blocks = (hbox_obj_fn)(void *)(X4P(HBOX_BLOCKS));
        }
        hbox_pins_checked = ok ? 1 : -1;
    }
    return hbox_pins_checked == 1;
}
/* The scene whose presentation this is, with X4's own update in its vtable; NULL: none (or the UI is not
 * active). */
static unsigned char *hbox_scene_of(void *presentation, CRITICAL_SECTION **lock) {
    unsigned char *ui, *controller = NULL, *gameface = NULL, *manager = NULL, **scenes = NULL, active = 0;
    uint64_t count = 0;
    *lock = NULL;
    if (!presentation) {
        return NULL;
    }
    if (hbox_scene_override) {
        return hbox_scene_override(presentation);
    }
    ui = (unsigned char *)uif_ui_object();
    if (!ui || !sample_read(ui + 0x10, &controller, 8) || !controller ||
        !sample_read(controller + 0x3f0, &active, 1) || !active ||
        !sample_read(controller + 0x10, &gameface, 8) || !gameface ||
        !sample_read(gameface + 0x5b8, &manager, 8) || !manager || !sample_read(manager + 0x28, &scenes, 8) ||
        !scenes || !sample_read(manager + 0x38, &count, 8) || count > HBOX_SCENES_MAX) {
        return NULL;
    }
    for (uint64_t i = 0; i < count; i++) {
        unsigned char *scene = NULL, *vtable = NULL;
        void *owner = NULL, *update = NULL;
        if (!sample_read(scenes + i, &scene, 8) || !scene || !sample_read(scene + 8, &owner, 8) ||
            owner != presentation) {
            continue;
        }
        if (!sample_read(scene, &vtable, 8) || !vtable || !sample_read(vtable + 5 * 8, &update, 8) ||
            update != (void *)hbox_fn.update) {
            return NULL;
        }
        *lock = (CRITICAL_SECTION *)(ui + HBOX_UI_LOCK);
        return scene;
    }
    return NULL;
}
/* In a step's own frame: the player camera's view matrices made before slot 10 are emptied, so the boxes take
 * the drawn camera. */
static void hbox_camera_blocks(void) {
    unsigned char *universe = NULL, *camera = NULL;
    uint64_t blocks = 0;
    if (InterlockedCompareExchange(&rf_frame_open, 0, 0) || !image ||
        !sample_read(X4P(RDISP_UNIVERSE), &universe, 8) || !universe ||
        !sample_read(universe + RDISP_CAMERA, &camera, 8) || !camera ||
        !sample_read(camera + RDISP_CAMERA_BLOCKS, &blocks, 8) || !blocks) {
        return;
    }
    hbox_fn.blocks(camera);
    ++hbox_blocks_n;
}
static int hbox_node_xy(const void *element, float xy[2]) {
    unsigned char *node = NULL;
    return element && sample_read((const unsigned char *)element + 8, &node, 8) && node &&
           sample_read(node + HBOX_NODE_XY, xy, 8) && isfinite(xy[0]) && isfinite(xy[1]);
}
/* X4's update of the target system's scene; 0: it faulted. */
static int hbox_commit(unsigned char *scene) {
    const int64_t t0 = rf_qpc();
    int fault = 0;
    __try {
        hbox_fn.update(scene);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    const uint64_t us = rf_us(rf_qpc() - t0);
    if (fault) {
        return 0;
    }
    ++hbox_commits;
    hbox_commit_us_sum += us;
    if (us > hbox_commit_us_max) {
        hbox_commit_us_max = us;
    }
    return 1;
}

/* ---- Measurement ---- */

/* The biggest box (or the first icon) and its projection in this frame: the step's placement and the drawn
 * node against it. */
static void hbox_measure(void *element, double x, double y, const float before[2], int before_ok) {
    float now[2];
    if (!element || !isfinite(x) || !isfinite(y)) {
        return;
    }
    if (!InterlockedCompareExchange(&rf_frame_open, 0, 0)) {
        hbox_step_valid = before_ok;
        hbox_step_element = element;
        if (before_ok) {
            memcpy(hbox_step_xy, before, sizeof(hbox_step_xy));
        }
    }
    if (hbox_step_valid && hbox_step_element == element) {
        const double gap = sqrt((x - hbox_step_xy[0]) * (x - hbox_step_xy[0]) +
                                (y - hbox_step_xy[1]) * (y - hbox_step_xy[1]));
        ++hbox_gap_n;
        hbox_gap_sum += gap;
        if (gap > hbox_gap_max) {
            hbox_gap_max = gap;
        }
        if (gap > 5.0) {
            ++hbox_gap_big;
        }
    }
    if (hbox_node_xy(element, now)) {
        const double off = sqrt((x - now[0]) * (x - now[0]) + (y - now[1]) * (y - now[1]));
        ++hbox_drawn_n;
        hbox_drawn_sum += off;
        if (off > hbox_drawn_max) {
            hbox_drawn_max = off;
        }
    }
}

/* ---- One frame ---- */

static int hbox_ui_held(void) {
    return uirh_patched && stats.issued;
} /* players/ui_reload_hold.h: no reload of the UI now, and the scripts have started for the last time */
static void hbox_call(lua_State *L, unsigned char *scene);
/* One slot 10 call (pres_render_call, before X4's own): every box to this frame's projection. */
static void hbox_frame(void) {
    if (!hbox_armed || hbox_off || hbox_ref == HBOX_NOREF || !hbox_L) {
        return;
    }
    ++hbox_frames;
    if (GetCurrentThreadId() != ui_thread) {
        ++hbox_thread;
        return;
    }
    if (!hbox_ui_held()) {
        ++hbox_unheld;
        return;
    }
    if (stats.issued > hbox_seen_tick + 1) {
        ++hbox_stale;
        return;
    }
    lua_State *L = hbox_L;
    unsigned char head[HBOX_STATE_HEAD];
    if (!read_local(L, head, sizeof(head))) {
        ++hbox_gone;
        hbox_L = NULL;
        hbox_ref = HBOX_NOREF;
        hbox_off = 1;
        hbox_why = "gone";
        return;
    }
    if (!hbox_pins()) {
        hbox_off = 1;
        hbox_why = "pins";
        return;
    }
    const int top = pcol_lua.gettop(L);
    CRITICAL_SECTION *lock;
    pcol_lua.rawgeti(L, HBOX_REGISTRY, 1); /* Anark's: the state's presentation */
    void *presentation = hbox_lua.touserdata(L, -1);
    pcol_lua.settop(L, top);
    unsigned char *scene = hbox_scene_of(presentation, &lock);
    if (!scene) {
        ++hbox_no_scene;
        return;
    }
    hbox_camera_blocks();
    if (lock) {
        EnterCriticalSection(lock);
    }
    __try {
        hbox_call(L, scene);
    } __finally {
        if (lock) {
            LeaveCriticalSection(lock);
        }
    }
}
static void hbox_call(lua_State *L, unsigned char *scene) {
    const int top = pcol_lua.gettop(L);
    int status = 0, fault = 0;
    pcol_lua.rawgeti(L, HBOX_REGISTRY, hbox_ref);
    __try {
        status = pcol_lua.pcall(L, 0, HBOX_RESULTS, 0);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        __try {
            pcol_lua.settop(L, top);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
        }
        hbox_off = 1;
        hbox_why = "call_fault";
        return;
    }
    if (status) {
        hbox_fail("call", L);
        pcol_lua.settop(L, top);
        return;
    }
    const double n = hbox_lua.tonumber(L, top + 1), sum = hbox_lua.tonumber(L, top + 2),
                 max = hbox_lua.tonumber(L, top + 3);
    const double jn = hbox_lua.tonumber(L, top + 4), jsq = hbox_lua.tonumber(L, top + 5),
                 jmax = hbox_lua.tonumber(L, top + 6);
    const double up = hbox_lua.tonumber(L, top + 7), down = hbox_lua.tonumber(L, top + 8),
                 back = hbox_lua.tonumber(L, top + 9);
    void *element = hbox_lua.touserdata(L, top + 10);
    const double x = hbox_lua.tonumber(L, top + 11), y = hbox_lua.tonumber(L, top + 12);
    if (isfinite(up) && up > 0) {
        hbox_links_up += (uint64_t)up;
    }
    if (isfinite(down) && down > 0) {
        hbox_links_down += (uint64_t)down;
    }
    if (isfinite(back) && back > 0) {
        hbox_links_back += (uint64_t)back;
    }
    pcol_lua.settop(L, top);
    ++hbox_calls;
    if (isfinite(n) && n > 0) {
        float before[2];
        const int before_ok = hbox_node_xy(element, before);
        if (!hbox_commit(scene)) {
            hbox_off = 1;
            hbox_why = "commit";
            return;
        }
        hbox_measure(element, x, y, before, before_ok);
    }
    if (isfinite(n) && n > 0) {
        hbox_moved += (uint64_t)n;
    }
    if (isfinite(sum) && sum > 0) {
        hbox_sum += sum;
    }
    if (isfinite(max)) {
        hbox_last_max = max;
        if (max > hbox_max) {
            hbox_max = max;
        }
        if (max > 10.0) {
            ++hbox_moves_big;
        }
    }
    if (isfinite(jn) && jn > 0 && isfinite(jsq)) {
        hbox_jitter_n += (uint64_t)jn;
        hbox_jitter_sq += jsq;
        if (isfinite(jmax) && jmax > hbox_jitter_max) {
            hbox_jitter_max = jmax;
        }
    }
}

/* ---- Arming, stop, status ---- */

/* gate.hud_boxes(1, chunk): after gate.player_colours (its getElapsedTime hook); 1, or 0 and why. */
static int hbox_arm(const char *chunk, size_t size, const char **why) {
    *why = "-";
    if (hbox_armed) {
        return 1;
    }
    if (!pcol_armed || !pcol_elapsed_installed) {
        *why = "needs_player_colours";
        return 0;
    }
    if (!chunk || !size || size >= HBOX_CHUNK_MAX || !strstr(chunk, HBOX_MARKER)) {
        *why = "chunk";
        return 0;
    }
    if (!pcol_lua_api() || !hbox_lua_api()) {
        *why = "lua_api";
        return 0;
    }
    memcpy(hbox_chunk, chunk, size);
    hbox_chunk[size] = 0;
    hbox_chunk_size = size;
    hbox_off = 0;
    hbox_ref = HBOX_NOREF;
    hbox_L = NULL;
    hbox_why = "-";
    hbox_armed = 1;
    return 1;
}
static void hbox_restore(void) {
    hbox_armed = 0;
    hbox_ref = HBOX_NOREF;
    hbox_L = NULL;
    hbox_step_valid = 0;
}
static int hbox_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", hbox_armed);
    status_int(&row, "off", hbox_off);
    status_text(&row, "why", hbox_why);
    status_text(&row, "error", hbox_error[0] ? hbox_error : "-");
    status_u64(&row, "injected", hbox_injected);
    status_u64(&row, "closed", hbox_closed);
    status_u64(&row, "gone", hbox_gone);
    status_u64(&row, "notes", hbox_notes);
    status_u64(&row, "seen", hbox_seen_tick);
    status_u64(&row, "frames", hbox_frames);
    status_u64(&row, "calls", hbox_calls);
    status_u64(&row, "thread", hbox_thread);
    status_u64(&row, "stale", hbox_stale);
    status_u64(&row, "unheld", hbox_unheld);
    status_u64(&row, "moved", hbox_moved);
    status_general(&row, "move_mean", hbox_moved ? hbox_sum / (double)hbox_moved : 0.0, 3);
    status_general(&row, "move_max", hbox_max, 3);
    status_general(&row, "move_last_max", hbox_last_max, 3);
    status_u64(&row, "big", hbox_moves_big);
    status_key(&row, "jitter");
    status_append_u64(&row, hbox_jitter_n);
    status_append_text(&row, "/");
    status_append_general(&row, hbox_jitter_n ? sqrt(hbox_jitter_sq / (double)hbox_jitter_n) : 0.0, 3);
    status_append_text(&row, "/");
    status_append_general(&row, hbox_jitter_max, 3);
    status_key(&row, "links");
    status_append_u64(&row, hbox_links_up);
    status_append_text(&row, "/");
    status_append_u64(&row, hbox_links_down);
    status_append_text(&row, "/");
    status_append_u64(&row, hbox_links_back);
    status_u64(&row, "commits", hbox_commits);
    status_key(&row, "commit_us");
    status_append_u64(&row, hbox_commits ? hbox_commit_us_sum / hbox_commits : 0);
    status_append_text(&row, "/");
    status_append_u64(&row, hbox_commit_us_max);
    status_u64(&row, "no_scene", hbox_no_scene);
    status_u64(&row, "blocks", hbox_blocks_n);
    status_key(&row, "gap");
    status_append_u64(&row, hbox_gap_n);
    status_append_text(&row, "/");
    status_append_general(&row, hbox_gap_n ? hbox_gap_sum / (double)hbox_gap_n : 0.0, 3);
    status_append_text(&row, "/");
    status_append_general(&row, hbox_gap_max, 3);
    status_append_text(&row, "/");
    status_append_u64(&row, hbox_gap_big);
    status_key(&row, "drawn");
    status_append_u64(&row, hbox_drawn_n);
    status_append_text(&row, "/");
    status_append_general(&row, hbox_drawn_n ? hbox_drawn_sum / (double)hbox_drawn_n : 0.0, 3);
    status_append_text(&row, "/");
    status_append_general(&row, hbox_drawn_max, 3);
    return status_length(&row);
}

/* ---- Lua bindings ---- */

static int lua_hud_boxes(lua_State *L) {
    size_t size = 0;
    const char *chunk = p_lua_tolstring(L, 2, &size), *why = "ui";
    const int ok = p_lua_tonumber(L, 1) == 1.0 && accept_ui() && hbox_arm(chunk, size, &why);
    p_lua_pushnumber(L, ok);
    if (ok) {
        return 1;
    }
    p_lua_pushlstring(L, why, strlen(why));
    return 2;
}
static int lua_hud_boxes_status(lua_State *L) {
    char out[2048];
    out[0] = 0;
    int n = srow_done("hud_boxes_status", out, sizeof(out), hbox_status(out, sizeof(out)));
    p_lua_pushlstring(L, out, (size_t)(n > 0 ? n : 0));
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/ui/hud_boxes/rust_check.h"
#endif
#else
#include "presentation/ui/hud_boxes/rust.h"
#endif

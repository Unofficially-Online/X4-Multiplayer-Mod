/* The HUD's boxes in every drawn frame (presentation/ui/hud_boxes.h): finding the target system's onUpdate and its private table
 * from the getElapsedTime caller, the chunk run once in its environment, the registry reference, the frame's call and its
 * conditions (thread, reload hold, staleness), the failures that turn it off; the state's end (the sentinel's __gc as
 * lua_close runs it, a replaced sentinel, a state gone without it). A stand-in Lua state; the chunk's own work is tested
 * under LuaJIT (tests/test_native_gate_ui_replay.py, test_the_boxes_chunk_...). */
enum {
    THB_NIL,
    THB_NUM,
    THB_TABLE,
    THB_FUNC,
    THB_STR,
    THB_UDATA,
    THB_LIGHT,
    THB_CFUNC
};
typedef struct thb_table thb_table;
typedef struct thb_udata thb_udata;
typedef struct {
    int kind;
    thb_table *table;
    double num;
    const char *text;
    int tag;
    void *ptr;
} thb_value;
struct thb_table {
    const char *keys[8];
    thb_value values[8];
    unsigned n;
};
struct thb_udata {
    uint64_t data;
    thb_table *meta;
};
static struct {
    thb_value stack[32];
    int top, base;
    thb_table *env;
    const char *upnames[4];
    thb_value upvalues[4];
    unsigned ups;
    int load_fails, chunk_fails, call_fails, call_faults, cpcall_fails, refs;
    double results[12];
    void *element, *presentation;
    unsigned loads, chunk_runs, calls, cpcalls;
    thb_table registry, tables[16];
    unsigned ntables;
    thb_udata udata[16];
    unsigned nudata;
    lua_State *states[2];
    unsigned gettops; /* the stand-in states a call may name; gettop calls */
} thb;
static thb_value *thb_at(int index) {
    int at = index < 0 ? thb.top + 1 + index : thb.base + index;
    assert(at > thb.base && at <= thb.top);
    return &thb.stack[at - 1];
}
static void thb_push(thb_value v) {
    assert(thb.top < 32);
    thb.stack[thb.top++] = v;
}
static thb_value thb_get(thb_table *t, const char *key) {
    for (unsigned i = 0; t && i < t->n; i++) {
        if (!strcmp(t->keys[i], key)) {
            return t->values[i];
        }
    }
    thb_value nil = {THB_NIL, NULL, 0, NULL, 0, NULL};
    return nil;
}
static void thb_put(thb_table *t, const char *key, thb_value v) {
    for (unsigned i = 0; i < t->n; i++) {
        if (!strcmp(t->keys[i], key)) {
            t->values[i] = v;
            return;
        }
    }
    assert(t->n < 8);
    t->keys[t->n] = key;
    t->values[t->n++] = v;
}
static void thb_state(lua_State *L) {
    assert(L && (L == thb.states[0] || L == thb.states[1]));
}
static int thb_gettop(lua_State *L) {
    thb_state(L);
    ++thb.gettops;
    return thb.top - thb.base;
}
static void thb_settop(lua_State *L, int top) {
    (void)L;
    assert(top >= 0 && thb.base + top <= thb.top);
    thb.top = thb.base + top;
}
static int thb_getstack(lua_State *L, int level, pcol_debug *ar) {
    (void)L;
    assert(level == 1 && ar);
    return 1;
}
static int thb_getinfo(lua_State *L, const char *what, pcol_debug *ar) {
    (void)L;
    (void)ar;
    assert(!strcmp(what, "f"));
    thb_value f = {THB_FUNC, NULL, 0, NULL, 1, NULL};
    thb_push(f);
    return 1;
}
static void thb_getfenv(lua_State *L, int index) {
    (void)L;
    assert(thb_at(index)->kind == THB_FUNC);
    thb_value e = {thb.env ? THB_TABLE : THB_NIL, thb.env, 0, NULL, 0, NULL};
    thb_push(e);
}
static int thb_setfenv(lua_State *L, int index) {
    (void)L;
    assert(index == -2 && thb_at(-1)->table == thb.env && thb_at(-2)->kind == THB_FUNC);
    thb.top--;
    return 1;
}
static void thb_getfield(lua_State *L, int index, const char *key) {
    (void)L;
    thb_value t = *thb_at(index);
    assert(t.kind == THB_TABLE);
    thb_push(thb_get(t.table, key));
}
static int thb_type(lua_State *L, int index) {
    (void)L;
    static const int types[] = {0, 3, 5, 6, 4, 7, 2, 6};
    return types[thb_at(index)->kind];
}
static void thb_pushvalue(lua_State *L, int index) {
    (void)L;
    thb_push(*thb_at(index));
}
static thb_value thb_boxes_fn = {THB_FUNC, NULL, 0, NULL, 2, NULL};
static void thb_rawgeti(lua_State *L, int index, int n) {
    (void)L;
    assert(index == HBOX_REGISTRY && (n == 7 || n == 1));
    thb_value presentation = {THB_LIGHT, NULL, 0, NULL, 0, thb.presentation};
    thb_push(n == 1 ? presentation : thb_boxes_fn);
}
static int thb_loadbuffer(lua_State *L, const char *chunk, size_t size, const char *name) {
    (void)L;
    assert(!strcmp(name, "=x4lan_hud_boxes") && size == strlen(chunk));
    ++thb.loads;
    thb_value v = {thb.load_fails ? THB_STR : THB_FUNC, NULL, 0, thb.load_fails ? "syntax" : NULL, 3, NULL};
    thb_push(v);
    return thb.load_fails ? 3 : 0;
}
static int thb_pcall(lua_State *L, int args, int results, int handler) {
    (void)L;
    assert(!args && !handler && thb_at(-1)->kind == THB_FUNC);
    const int tag = thb_at(-1)->tag;
    thb.top--;
    if (tag == 3) { /* the chunk: X4LAN_BOXES and the marker into its environment */
        assert(!results);
        ++thb.chunk_runs;
        if (thb.chunk_fails) {
            thb_value e = {THB_STR, NULL, 0, "x4lan_hud_boxes:2: attempt to index a nil value", 0, NULL};
            thb_push(e);
            return 2;
        }
        thb_put(thb.env, "X4LAN_BOXES", thb_boxes_fn);
        thb_value one = {THB_NUM, NULL, 1, NULL, 0, NULL};
        thb_put(thb.env, HBOX_MARKER, one);
        return 0;
    }
    assert(tag == 2 && results == HBOX_RESULTS);
    ++thb.calls;
    if (thb.call_faults) {
        RaiseException(EXCEPTION_ACCESS_VIOLATION, 0, 0, NULL);
    }
    if (thb.call_fails) {
        thb_value e = {THB_STR, NULL, 0, "x4lan_hud_boxes:9: bad argument", 0, NULL};
        thb_push(e);
        return 2;
    }
    for (unsigned i = 0; i < 12; i++) {
        thb_value v = {THB_NUM, NULL, thb.results[i], NULL, 0, NULL},
                  e = {THB_LIGHT, NULL, 0, NULL, 0, thb.element};
        thb_push(i == 9 ? e : v);
    }
    return 0;
}
static const char *thb_tolstring(lua_State *L, int index, size_t *n) {
    (void)L;
    const char *t = thb_at(index)->text;
    if (n) {
        *n = t ? strlen(t) : 0;
    }
    return t;
}
static const char *thb_getupvalue(lua_State *L, int index, int n) {
    (void)L;
    assert(thb_at(index)->kind == THB_FUNC && n >= 1);
    if ((unsigned)n > thb.ups) {
        return NULL;
    }
    thb_push(thb.upvalues[n - 1]);
    return thb.upnames[n - 1];
}
static void thb_setfield(lua_State *L, int index, const char *key) {
    (void)L;
    thb_table *t = index == HBOX_REGISTRY ? &thb.registry : thb_at(index)->table;
    assert(index == HBOX_REGISTRY || thb_at(index)->kind == THB_TABLE);
    thb_put(t, key, *thb_at(-1));
    thb.top--;
}
static int thb_ref(lua_State *L, int t) {
    (void)L;
    assert(t == HBOX_REGISTRY && thb_at(-1)->tag == 2);
    thb.top--;
    ++thb.refs;
    return 7;
}
static double thb_tonumber(lua_State *L, int index) {
    (void)L;
    return thb_at(index)->num;
}
static void *thb_newuserdata(lua_State *L, size_t size) {
    (void)L;
    assert(size == sizeof(uint64_t) && thb.nudata < 16);
    thb_udata *u = &thb.udata[thb.nudata++];
    u->data = 0;
    u->meta = NULL;
    thb_value v = {THB_UDATA, NULL, 0, NULL, 0, u};
    thb_push(v);
    return &u->data;
}
static void thb_createtable(lua_State *L, int narr, int nrec) {
    (void)L;
    (void)narr;
    (void)nrec;
    assert(thb.ntables < 16);
    thb_table *t = &thb.tables[thb.ntables++];
    memset(t, 0, sizeof(*t));
    thb_value v = {THB_TABLE, t, 0, NULL, 0, NULL};
    thb_push(v);
}
static void thb_pushcclosure(lua_State *L, int (*fn)(lua_State *), int n) {
    (void)L;
    assert(!n);
    thb_value v = {THB_CFUNC, NULL, 0, NULL, 0, (void *)fn};
    thb_push(v);
}
static int thb_setmetatable(lua_State *L, int index) {
    (void)L;
    thb_udata *u = (thb_udata *)thb_at(index)->ptr;
    assert(thb_at(index)->kind == THB_UDATA && thb_at(-1)->kind == THB_TABLE);
    u->meta = thb_at(-1)->table;
    thb.top--;
    return 1;
}
static void *thb_touserdata(lua_State *L, int index) {
    (void)L;
    thb_value *v = thb_at(index);
    return v->kind == THB_UDATA ? (void *)&((thb_udata *)v->ptr)->data : v->kind == THB_LIGHT ? v->ptr : NULL;
}
static int thb_cpcall(lua_State *L, int (*fn)(lua_State *), void *ud) {
    ++thb.cpcalls;
    if (thb.cpcall_fails) {
        thb_value e = {THB_STR, NULL, 0, "not enough memory", 0, NULL};
        thb_push(e);
        return 4;
    }
    const int base = thb.base, top = thb.top;
    thb.base = thb.top;
    thb_value light = {THB_LIGHT, NULL, 0, NULL, 0, ud};
    thb_push(light);
    const int r = fn(L);
    thb.base = base;
    thb.top = top;
    return r;
}
/* What lua_close does first with a userdata that has a __gc in its metatable (LuaJIT: every one, before any memory goes):
 * its finalizer, called with it as the only argument. */
static void thb_finalize(lua_State *L, thb_udata *u) {
    assert(u && u->meta);
    thb_value gc = thb_get(u->meta, "__gc");
    assert(gc.kind == THB_CFUNC);
    const int base = thb.base, top = thb.top;
    thb.base = thb.top;
    thb_value v = {THB_UDATA, NULL, 0, NULL, 0, u};
    thb_push(v);
    ((int (*)(lua_State *))gc.ptr)(L);
    thb.base = base;
    thb.top = top;
}
/* The target system's scene: its update brings the box's node to where the call put the element; a fault in it. */
static unsigned char thb_scene[16], thb_presentation[16], thb_element[16], thb_node[64];
static unsigned thb_updates, thb_update_faults;
static int thb_update_fault, thb_scene_gone;
static unsigned char *thb_scene_of(void *presentation) {
    return presentation == thb_presentation && !thb_scene_gone ? thb_scene : NULL;
}
static void thb_update(void *scene) {
    assert(scene == thb_scene && thb.calls);
    if (thb_update_fault) {
        ++thb_update_faults;
        RaiseException(EXCEPTION_ACCESS_VIOLATION, 0, 0, NULL);
    }
    const float xy[2] = {(float)thb.results[10], (float)thb.results[11]};
    memcpy(thb_node + HBOX_NODE_XY, xy, 8);
    ++thb_updates;
}
static void thb_blocks(void *camera) {
    (void)camera;
}
static thb_udata *thb_sentinel(void) {
    thb_value v = thb_get(&thb.registry, HBOX_SENTINEL);
    return v.kind == THB_UDATA ? (thb_udata *)v.ptr : NULL;
}
static void test_hud_boxes(void) {
    const __typeof__(pcol_lua) saved_pcol = pcol_lua;
    const int saved_armed = pcol_armed, saved_installed = pcol_elapsed_installed, saved_uirh = uirh_patched;
    const DWORD saved_ui = ui_thread;
    const uint64_t saved_issued = stats.issued;
    const int saved_fast = read_local_fast;
    pcol_lua.gettop = thb_gettop;
    pcol_lua.settop = thb_settop;
    pcol_lua.getstack = thb_getstack;
    pcol_lua.getinfo = thb_getinfo;
    pcol_lua.getfenv = thb_getfenv;
    pcol_lua.setfenv = thb_setfenv;
    pcol_lua.getfield = thb_getfield;
    pcol_lua.type = thb_type;
    pcol_lua.pushvalue = thb_pushvalue;
    pcol_lua.rawgeti = thb_rawgeti;
    pcol_lua.loadbuffer = thb_loadbuffer;
    pcol_lua.pcall = thb_pcall;
    pcol_lua.tolstring = thb_tolstring;
    hbox_lua.getupvalue = thb_getupvalue;
    hbox_lua.setfield = thb_setfield;
    hbox_lua.ref = thb_ref;
    hbox_lua.tonumber = thb_tonumber;
    hbox_lua.newuserdata = thb_newuserdata;
    hbox_lua.createtable = thb_createtable;
    hbox_lua.pushcclosure = thb_pushcclosure;
    hbox_lua.setmetatable = thb_setmetatable;
    hbox_lua.touserdata = thb_touserdata;
    hbox_lua.cpcall = thb_cpcall;
    const __typeof__(hbox_fn) saved_fn = hbox_fn;
    const int saved_pins = hbox_pins_checked;
    const LONG saved_open = rf_frame_open;
    unsigned char *const saved_image = image;
    image = NULL; /* no camera here: its cache stays */
    hbox_fn.update = thb_update;
    hbox_fn.blocks = thb_blocks;
    hbox_pins_checked = 1;
    hbox_scene_override = thb_scene_of;
    {
        void *node = thb_node;
        memcpy(thb_element + 8, &node, 8);
    }
    static const char chunk[] = "X4LAN_BOXES=function() return 0,0,0 end X4LAN_HBOX=1";
    const char *why;
    /* Refused without the colours' getElapsedTime hook, without the marker in the chunk. */
    pcol_armed = 0;
    pcol_elapsed_installed = 0;
    assert(!hbox_arm(chunk, strlen(chunk), &why) && !strcmp(why, "needs_player_colours"));
    pcol_armed = 1;
    pcol_elapsed_installed = 1;
    assert(!hbox_arm("return 1", 8, &why) && !strcmp(why, "chunk"));
    assert(hbox_arm(chunk, strlen(chunk), &why) && hbox_armed);
    /* The target system's environment (config.relationColor), its onUpdate's upvalues: config, private with its list. */
    static thb_table env, config, colours, priv, list, other_env;
    memset(&thb, 0, sizeof(thb));
    memset(&env, 0, sizeof(env));
    memset(&config, 0, sizeof(config));
    memset(&colours, 0, sizeof(colours));
    memset(&priv, 0, sizeof(priv));
    memset(&list, 0, sizeof(list));
    memset(&other_env, 0, sizeof(other_env));
    thb.presentation = thb_presentation;
    thb.element = thb_element;
    thb_value t = {THB_TABLE, NULL, 0, NULL, 0, NULL};
    t.table = &colours;
    thb_put(&config, "relationColor", t);
    t.table = &config;
    thb_put(&env, "config", t);
    t.table = &list;
    thb_put(&priv, "targetElements", t);
    static unsigned char state_a[64], state_b[64]; /* two target system states (memory a frame may read) */
    lua_State *L = (lua_State *)(void *)state_a, *L2 = (lua_State *)(void *)state_b;
    thb.states[0] = L;
    thb.states[1] = L2;
    ui_thread = GetCurrentThreadId();
    uirh_patched = 1;
    stats.issued = 100;
    /* Another script's call (no relationColor): nothing. */
    thb.env = &other_env;
    hbox_note(L);
    assert(!hbox_injected && !thb.loads && thb.top == 0);
    /* The target system, but a caller without 'private' (another of its functions): nothing. */
    thb.env = &env;
    thb.ups = 1;
    thb.upnames[0] = "config";
    thb.upvalues[0].kind = THB_TABLE;
    thb.upvalues[0].table = &config;
    hbox_note(L);
    assert(!hbox_injected && !thb.loads && thb.top == 0);
    /* Its onUpdate: private into the environment, the chunk run there once, X4LAN_BOXES in the registry, and the sentinel:
     * a userdata in the registry, its metatable's __gc this module's, the current generation in it. */
    thb.ups = 2;
    thb.upnames[1] = "private";
    thb.upvalues[1].kind = THB_TABLE;
    thb.upvalues[1].table = &priv;
    hbox_note(L);
    assert(hbox_injected == 1 && thb.loads == 1 && thb.chunk_runs == 1 && thb.refs == 1 && hbox_ref == 7 &&
           hbox_L == L && thb.top == 0);
    assert(thb_get(&env, "X4LAN_BOX_PRIVATE").table == &priv && hbox_seen_tick == 100);
    thb_udata *first = thb_sentinel();
    assert(thb.cpcalls == 1 && first && first->meta && first->data == hbox_generation && hbox_generation &&
           thb_get(first->meta, "__gc").ptr == (void *)hbox_sentinel_gc);
    stats.issued = 101;
    hbox_note(L);
    assert(hbox_injected == 1 && thb.loads == 1 && thb.cpcalls == 1 &&
           hbox_seen_tick == 101); /* later calls: seen */
    /* Frames: called with the drawn state in place; the stats noted. */
    thb.results[0] = 3;
    thb.results[1] = 45;
    thb.results[2] = 30;
    thb.results[3] = 1;
    thb.results[4] = 4;
    thb.results[5] = 2;
    thb.results[6] = 5;
    thb.results[7] = 2;
    thb.results[8] = 1;
    hbox_frame();
    assert(hbox_calls == 1 && thb.calls == 1 && hbox_moved == 3 && hbox_max == 30 && hbox_moves_big == 1 &&
           thb.top == 0);
    assert(thb_updates == 1 &&
           hbox_commits == 1); /* what the call set is drawn: X4's update of its scene, once */
    stats.issued = 102;
    hbox_frame();
    assert(hbox_calls == 2); /* seen in the last step: still live */
    stats.issued = 103;
    hbox_frame();
    assert(hbox_calls == 2 && hbox_stale == 1); /* not seen for two steps: not called */
    stats.issued = 101;
    uirh_patched = 0;
    hbox_frame();
    assert(hbox_calls == 2 && hbox_unheld == 1); /* reloads not held: never */
    uirh_patched = 1;
    ui_thread = GetCurrentThreadId() + 1;
    hbox_frame();
    assert(hbox_calls == 2 && hbox_thread == 1);
    ui_thread = GetCurrentThreadId();
    /* The measurement: the step's script puts the box at (100, 50); the step's frame draws it at its projection (110, 50), 10 units
     * from there, and the frame between at (130, 50), 30 units from there; the drawn node is on it both times. */
    {
        const float step[2] = {100.0f, 50.0f};
        float now[2];
        hbox_gap_n = hbox_gap_big = hbox_drawn_n = 0;
        hbox_gap_sum = hbox_gap_max = hbox_drawn_sum = hbox_drawn_max = 0;
        const unsigned calls = thb.calls;
        const uint64_t counted = hbox_calls, moved = hbox_moved, up = hbox_links_up, down = hbox_links_down,
                       back = hbox_links_back, jn = hbox_jitter_n;
        const double jsq = hbox_jitter_sq;
        memcpy(thb_node + HBOX_NODE_XY, step, 8);
        rf_frame_open = 0;
        thb.results[10] = 110;
        thb.results[11] = 50;
        hbox_frame();
        rf_frame_open = 1;
        thb.results[10] = 130;
        hbox_frame();
        memcpy(now, thb_node + HBOX_NODE_XY, 8);
        assert(hbox_gap_n == 2 && hbox_gap_sum == 40 && hbox_gap_max == 30 && hbox_gap_big == 2 &&
               hbox_drawn_n == 2 && hbox_drawn_max == 0 && now[0] == 130.0f);
        /* Another box in a frame between two steps: the step's place of that one is not known. */
        thb.element = thb_scene;
        hbox_frame();
        assert(hbox_gap_n == 2);
        thb.element = thb_element;
        /* Nothing on screen: no update. The scene not found: not even the call (X4's placement stays). */
        const unsigned updates = thb_updates;
        thb.results[0] = 0;
        hbox_frame();
        assert(thb_updates == updates);
        thb.results[0] = 3;
        const uint64_t missing = hbox_no_scene;
        const unsigned before = thb.calls;
        thb_scene_gone = 1;
        hbox_frame();
        assert(hbox_no_scene == missing + 1 && thb.calls == before && thb_updates == updates);
        thb_scene_gone = 0;
        rf_frame_open = 0;
        thb.calls = calls;
        hbox_calls = counted;
        hbox_moved = moved;
        hbox_links_up = up;
        hbox_links_down = down;
        hbox_links_back = back;
        hbox_jitter_n = jn;
        hbox_jitter_sq = jsq;
    }
    /* The state ends (X4 leaves the game: lua_close runs the sentinel's finalizer before its memory goes): forgotten at
     * once, and no later frame touches it (live 3 Dec: lua_gettop on the closed state's memory). */
    const unsigned gettops = thb.gettops, frames = (unsigned)hbox_frames;
    thb_finalize(L, first);
    assert(!hbox_L && hbox_ref == HBOX_NOREF && hbox_closed == 1 && !hbox_off && thb.top == 0);
    hbox_frame();
    hbox_frame();
    assert(hbox_calls == 2 && thb.calls == 2 && thb.gettops == gettops && hbox_frames == frames);
    /* A target system made again (a new state): found and injected anew, a sentinel of the next generation. */
    hbox_note(L2);
    thb_udata *second = thb_sentinel();
    assert(hbox_injected == 2 && hbox_L == L2 && hbox_ref == 7 && second && second != first &&
           second->data == hbox_generation && first->data < second->data);
    hbox_frame();
    assert(hbox_calls == 3);
    /* The first sentinel's finalizer once more (another generation): nothing changes. */
    thb_finalize(L, first);
    assert(hbox_L == L2 && hbox_ref == 7 && hbox_closed == 1);
    /* A new arm in the same state (a later session): the new sentinel replaces the old one in the registry; the old
     * one's finalizer, run as garbage, forgets nothing; the new one's at the close does. */
    hbox_restore();
    assert(hbox_arm(chunk, strlen(chunk), &why) && !hbox_L);
    hbox_note(L2);
    thb_udata *third = thb_sentinel();
    assert(hbox_injected == 3 && hbox_L == L2 && third && third != second && third->data == hbox_generation);
    thb_finalize(L2, second);
    assert(hbox_L == L2 && hbox_ref == 7 && hbox_closed == 1);
    thb_finalize(L2, third);
    assert(!hbox_L && hbox_ref == HBOX_NOREF && hbox_closed == 2);
    /* A state whose memory is gone without its finalizer (never seen; the guard only): the frame reads its head first, by
     * either read path, finds it unreadable and turns the module off without a Lua call. */
    for (int fast = 0; fast < 2; fast++) {
        hbox_restore();
        assert(hbox_arm(chunk, strlen(chunk), &why));
        hbox_off = 0;
        hbox_note(L2);
        assert(hbox_L == L2 && hbox_ref == 7);
        unsigned char *page = VirtualAlloc(NULL, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(page);
        assert(VirtualFree(page, 0, MEM_RELEASE));
        read_local_fast = fast;
        hbox_L = (lua_State *)(void *)page; /* as if this state's memory went with lua_close */
        const unsigned before = thb.gettops, calls = thb.calls;
        const uint64_t gone = hbox_gone;
        hbox_frame();
        assert(hbox_gone == gone + 1 && hbox_off && !strcmp(hbox_why, "gone") && !hbox_L &&
               hbox_ref == HBOX_NOREF && thb.gettops == before && thb.calls == calls);
        hbox_frame();
        assert(hbox_gone == gone + 1);
    }
    read_local_fast = saved_fast;
    /* No sentinel (its allocation fails under cpcall): the state is not kept, the module off for the session. */
    hbox_restore();
    assert(hbox_arm(chunk, strlen(chunk), &why));
    thb.cpcall_fails = 1;
    hbox_note(L2);
    assert(hbox_off && !strcmp(hbox_why, "sentinel") && strstr(hbox_error, "not enough memory") && !hbox_L &&
           hbox_ref == HBOX_NOREF && thb.top == 0);
    thb.cpcall_fails = 0;
    /* A failing call turns it off for the session (the step's placement stays X4's). */
    hbox_restore();
    assert(hbox_arm(chunk, strlen(chunk), &why));
    hbox_note(L2);
    assert(hbox_L == L2 && !hbox_off);
    const unsigned calls_before = thb.calls;
    thb.call_fails = 1;
    hbox_frame();
    assert(hbox_off && !strcmp(hbox_why, "call") && strstr(hbox_error, "bad argument") && thb.top == 0);
    thb.call_fails = 0;
    hbox_frame();
    assert(thb.calls == calls_before + 1);
    char out[1024];
    assert(hbox_status(out, sizeof(out)) > 0 && strstr(out, "off=1 why=call") &&
           strstr(out, " injected=6 closed=2 gone=2 ") && strstr(out, " moved=9 ") &&
           strstr(out, " jitter=3/2/2") && strstr(out, " links=15/6/3"));
    assert(strstr(out, " commits=") && strstr(out, " gap=") && strstr(out, " drawn="));
    /* A fault in X4's update turns it off for the session. */
    hbox_restore();
    assert(hbox_arm(chunk, strlen(chunk), &why));
    hbox_note(L2);
    assert(hbox_L == L2 && !hbox_off);
    thb_update_fault = 1;
    hbox_frame();
    assert(thb_update_faults == 1 && hbox_off && !strcmp(hbox_why, "commit"));
    thb_update_fault = 0;
    /* An access violation inside X4LAN_BOXES is caught, stack restored, and hud_boxes stops cleanly. */
    hbox_restore();
    assert(hbox_arm(chunk, strlen(chunk), &why));
    hbox_note(L2);
    assert(hbox_L == L2 && !hbox_off);
    thb.call_faults = 1;
    hbox_frame();
    assert(hbox_off && !strcmp(hbox_why, "call_fault") && thb.top == 0);
    thb.call_faults = 0;
    /* X4's code not as pinned: off, without a call. */
    hbox_restore();
    assert(hbox_arm(chunk, strlen(chunk), &why));
    hbox_note(L2);
    {
        const unsigned n = thb.calls;
        hbox_pins_checked = -1;
        hbox_frame();
        assert(hbox_off && !strcmp(hbox_why, "pins") && thb.calls == n);
        hbox_pins_checked = 1;
    }
    /* A chunk that fails: off at once, nothing kept. */
    hbox_restore();
    assert(hbox_arm(chunk, strlen(chunk), &why));
    memset(&env, 0, sizeof(env));
    t.table = &config;
    thb_put(&env, "config", t);
    thb.chunk_fails = 1;
    hbox_note(L);
    assert(hbox_off && !strcmp(hbox_why, "chunk") && hbox_ref == HBOX_NOREF && thb.top == 0);
    hbox_restore();
    assert(!hbox_armed && hbox_ref == HBOX_NOREF);
    memset(&hbox_lua, 0, sizeof(hbox_lua));
    pcol_lua = saved_pcol;
    pcol_armed = saved_armed;
    pcol_elapsed_installed = saved_installed;
    uirh_patched = saved_uirh;
    ui_thread = saved_ui;
    stats.issued = saved_issued;
    hbox_injected = hbox_notes = hbox_frames = hbox_calls = hbox_thread = hbox_stale = hbox_unheld =
            hbox_moved = hbox_moves_big = hbox_jitter_n = hbox_links_up = hbox_links_down = hbox_links_back =
                    0;
    hbox_sum = hbox_max = hbox_last_max = hbox_jitter_sq = hbox_jitter_max = 0;
    hbox_fn = saved_fn;
    hbox_pins_checked = saved_pins;
    hbox_scene_override = NULL;
    rf_frame_open = saved_open;
    image = saved_image;
    hbox_step_element = NULL;
    hbox_commits = hbox_commit_us_sum = hbox_commit_us_max = hbox_no_scene = hbox_blocks_n = hbox_gap_n =
            hbox_gap_big = hbox_drawn_n = 0;
    hbox_gap_sum = hbox_gap_max = hbox_drawn_sum = hbox_drawn_max = 0;
    hbox_closed = hbox_gone = hbox_generation = 0;
    hbox_off = 0;
    hbox_why = "-";
    hbox_error[0] = 0;
    puts("hud boxes target system find/inject once/registry/frame conditions/state end (sentinel, gone)/failures tests PASS");
}

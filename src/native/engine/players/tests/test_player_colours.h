/* Every other player in its own colour on this client (players/player_colours.h): the set, the relation answer, the
 * target system's entries put in by the chunk (a stand-in Lua state), the map's colour, the pins of this build. */

/* ---- a stand-in Lua state: the values the module pushes and the tables it reads ---- */
enum {
    TPC_NIL,
    TPC_NUM,
    TPC_TABLE,
    TPC_FUNC,
    TPC_STR
};
typedef struct tpc_table tpc_table;
typedef struct {
    int kind;
    tpc_table *table;
    const char *text;
} tpc_value;
struct tpc_table {
    const char *keys[6];
    tpc_value values[6];
    unsigned n;
    tpc_value index6;
};
static struct {
    tpc_value stack[32];
    int top;
    int has_caller;
    tpc_table *caller_env;
    int load_fails, pcall_fails, chunk_sets_marker;
    tpc_table *chunk_env;
    unsigned loads, pcalls;
    char chunk[256];
} tpc;
static tpc_value *tpc_at(int index) {
    int at = index < 0 ? tpc.top + 1 + index : index;
    assert(at >= 1 && at <= tpc.top);
    return &tpc.stack[at - 1];
}
static void tpc_push(tpc_value v) {
    assert(tpc.top < 32);
    tpc.stack[tpc.top++] = v;
}
static tpc_value tpc_get(tpc_table *t, const char *key) {
    for (unsigned i = 0; t && i < t->n; i++) {
        if (!strcmp(t->keys[i], key)) {
            return t->values[i];
        }
    }
    tpc_value nil = {TPC_NIL, NULL, NULL};
    return nil;
}
static void tpc_put(tpc_table *t, const char *key, tpc_value v) {
    for (unsigned i = 0; i < t->n; i++) {
        if (!strcmp(t->keys[i], key)) {
            t->values[i] = v;
            return;
        }
    }
    assert(t->n < 6);
    t->keys[t->n] = key;
    t->values[t->n++] = v;
}
static int tpc_gettop(lua_State *L) {
    (void)L;
    return tpc.top;
}
static void tpc_settop(lua_State *L, int top) {
    (void)L;
    assert(top >= 0 && top <= tpc.top);
    tpc.top = top;
}
static int tpc_getstack(lua_State *L, int level, pcol_debug *ar) {
    (void)L;
    assert(level == 1 && ar);
    return tpc.has_caller;
}
static int tpc_getinfo(lua_State *L, const char *what, pcol_debug *ar) {
    (void)L;
    (void)ar;
    assert(!strcmp(what, "f"));
    tpc_value f = {TPC_FUNC, NULL, NULL};
    tpc_push(f);
    return 1;
}
static void tpc_getfenv(lua_State *L, int index) {
    (void)L;
    assert(tpc_at(index)->kind == TPC_FUNC);
    tpc_value e = {tpc.caller_env ? TPC_TABLE : TPC_NIL, tpc.caller_env, NULL};
    tpc_push(e);
}
static int tpc_setfenv(lua_State *L, int index) {
    (void)L;
    tpc_value e = *tpc_at(-1);
    assert(index == -2 && e.kind == TPC_TABLE && tpc_at(-2)->kind == TPC_FUNC);
    tpc.chunk_env = e.table;
    tpc.top--;
    return 1;
}
static void tpc_getfield(lua_State *L, int index, const char *key) {
    (void)L;
    tpc_value t = *tpc_at(index);
    assert(t.kind == TPC_TABLE);
    tpc_push(tpc_get(t.table, key));
}
static int tpc_type(lua_State *L, int index) {
    (void)L;
    static const int types[] = {0, 3, 5, 6, 4};
    return types[tpc_at(index)->kind];
}
static void tpc_pushvalue(lua_State *L, int index) {
    (void)L;
    tpc_push(*tpc_at(index));
}
static void tpc_rawgeti(lua_State *L, int index, int n) {
    (void)L;
    tpc_value t = *tpc_at(index);
    assert(t.kind == TPC_TABLE && n == 6);
    tpc_push(t.table->index6);
}
static int tpc_loadbuffer(lua_State *L, const char *chunk, size_t size, const char *name) {
    (void)L;
    assert(!strcmp(name, "=x4lan_player_colours") && size == strlen(chunk));
    tpc.loads++;
    snprintf(tpc.chunk, sizeof(tpc.chunk), "%s", chunk);
    tpc_value v = {tpc.load_fails ? TPC_STR : TPC_FUNC, NULL,
                   tpc.load_fails ? "[string] syntax error" : NULL};
    tpc_push(v);
    return tpc.load_fails ? 3 : 0;
}
static int tpc_pcall(lua_State *L, int args, int results, int handler) {
    (void)L;
    assert(!args && !results && !handler && tpc_at(-1)->kind == TPC_FUNC);
    tpc.top--;
    tpc.pcalls++;
    if (tpc.pcall_fails) {
        tpc_value e = {TPC_STR, NULL, "x4lan_player_colours:1: attempt to index a nil value"};
        tpc_push(e);
        return 2;
    }
    if (tpc.chunk_sets_marker) {
        tpc_value one = {TPC_NUM, NULL, NULL};
        tpc_put(tpc.chunk_env, PCOL_MARKER, one);
    }
    return 0;
}
static const char *tpc_tolstring(lua_State *L, int index, size_t *n) {
    (void)L;
    const char *t = tpc_at(index)->text;
    if (n) {
        *n = t ? strlen(t) : 0;
    }
    return t;
}
static void tpc_install(void) {
    pcol_lua.gettop = tpc_gettop;
    pcol_lua.settop = tpc_settop;
    pcol_lua.getstack = tpc_getstack;
    pcol_lua.getinfo = tpc_getinfo;
    pcol_lua.getfenv = tpc_getfenv;
    pcol_lua.setfenv = tpc_setfenv;
    pcol_lua.getfield = tpc_getfield;
    pcol_lua.type = tpc_type;
    pcol_lua.pushvalue = tpc_pushvalue;
    pcol_lua.rawgeti = tpc_rawgeti;
    pcol_lua.loadbuffer = tpc_loadbuffer;
    pcol_lua.pcall = tpc_pcall;
    pcol_lua.tolstring = tpc_tolstring;
}

/* ---- X4's functions' stand-ins ---- */
static unsigned tpc_rel4_calls, tpc_elapsed_calls, tpc_map_calls;
static int tpc_rel4_status;
static pcol_relation *tpc_rel4_stock(pcol_relation *out, uint64_t component, const char *connection) {
    (void)component;
    (void)connection;
    tpc_rel4_calls++;
    out->status = tpc_rel4_status;
    out->value = 7;
    out->led = 2;
    out->boosted = 0;
    out->faction = "player";
    return out;
}
static int tpc_elapsed_stock(lua_State *L) {
    (void)L;
    tpc_elapsed_calls++;
    return 1;
}
static uint64_t tpc_map_answer;
static uint64_t tpc_map_stock(void *behavior, uint64_t *out, unsigned char *object,
                              const unsigned char *palette) {
    (void)behavior;
    (void)object;
    (void)palette;
    tpc_map_calls++;
    *out = tpc_map_answer;
    return 0x1234;
}
static uint64_t tpc_colour(uint32_t argb, float glow) {
    uint32_t g;
    memcpy(&g, &glow, 4);
    return (uint64_t)argb | ((uint64_t)g << 32);
}

/* 24 colours in code order: twelve and their tints */
#define TPC_COLOURS                                                       \
    "4dff4d,0095ff,ff99ff,ffff00,00f9ff,ffb966,99d5ff,ffe599,be6e28,8787b4,b9b982,eb6ed7," \
    "a6ffa6,80caff,ffccff,ffff80,80fcff,ffdcb3,cceaff,fff2cc,d49a69,abaacb,ced0a8,f199e3"

static void test_player_colours(void) {
    static const char colours[] = TPC_COLOURS;
    const char *chunk = "local rc=config.relationColor X4LAN_PCOLOUR=1";
    const DWORD prior_ui = ui_thread;
    ui_thread = GetCurrentThreadId();
    pcol_armed = 0;
    pcol_count = 0;
    pcol_chunk_size = 0;
    pcol_hud_ok = 0;
    pcol_hud_refused = 0;
    pcol_sets = pcol_checks = pcol_injected = pcol_inject_failed = pcol_rel_hits = pcol_rel_held =
            pcol_map_hits = pcol_map_kept = 0;
    /* the configuration: a chunk and exactly 24 colours (hex, in code order); refused otherwise, and once armed */
    assert(!pcol_configure(chunk, strlen(chunk), "4dff4d"));
    assert(!pcol_configure(chunk, strlen(chunk), TPC_COLOURS ",000000"));
    assert(!pcol_configure(chunk, strlen(chunk), "4dff4d,0095ff,ff99ff,ffff00,00f9ff,ffb966,99d5ff,ffe599"
                                                  ",a6ffa6,80caff,ffccff,ffff80,80fcff,ffdcb3,cceaff,fff2cc")); /* the 16 of before */
    assert(!pcol_configure("", 0, colours) && !pcol_chunk_size);
    assert(pcol_configure(chunk, strlen(chunk), colours) && pcol_chunk_size == strlen(chunk) &&
           pcol_rgb[1] == 0x4dff4du && pcol_rgb[2] == 0x0095ffu && pcol_rgb[12] == 0xeb6ed7u &&
           pcol_rgb[13] == 0xa6ffa6u && pcol_rgb[24] == 0xf199e3u);
    /* the set: "id:code,..." whole; a malformed text, a code out of 1..24, a trailing comma refuse and keep the old set */
    assert(pcol_set_text("1001:2,1002:2,1003:24") && pcol_count == 3 && pcol_sets == 1);
    assert(pcol_code_of(1001) == 2 && pcol_code_of(1003) == 24 && pcol_code_of(1004) == 0 &&
           pcol_code_of(0) == 0);
    assert(!pcol_set_text("1001:25") && !pcol_set_text("1001:0") && !pcol_set_text("1001") &&
           !pcol_set_text("1001:2,") && !pcol_set_text("x:2") && !pcol_set_text(NULL));
    assert(pcol_count == 3 && pcol_sets == 1 && pcol_code_of(1002) == 2);
    {
        char many[64 * 24] = "";
        for (unsigned i = 0; i <= PCOL_MAX; i++) {
            char one[24];
            snprintf(one, sizeof(one), "%s%u:1", i ? "," : "", i + 1);
            strcat(many, one);
        }
        assert(!pcol_set_text(many) && pcol_count == 3);
    }
    /* the relation answer: X4's for everything until the target system holds the entries; then 6 + code for the set,
     * without an owning faction; X4's own failure (-1) and every other object stay X4's */
    pcol_rel4_original = tpc_rel4_stock;
    pcol_elapsed_original = tpc_elapsed_stock;
    pcol_map_original = tpc_map_stock;
    pcol_relation r;
    tpc_rel4_status = 5;
    assert(pcol_rel4_hook(&r, 1001, "") == &r && r.status == 5 && !strcmp(r.faction, "player") &&
           pcol_rel_held == 1 && pcol_rel_hits == 0);
    pcol_hud_ok = 1;
    assert(pcol_rel4_hook(&r, 1001, "") == &r && r.status == 8 && r.faction == pcol_no_faction &&
           !r.faction[0] && r.value == 7 && r.led == 2 && pcol_rel_hits == 1);
    assert(pcol_rel4_hook(&r, 1003, "") == &r && r.status == 30);
    tpc_rel4_status = 3;
    assert(pcol_rel4_hook(&r, 1002, "") == &r &&
           r.status == 8); /* factions mode: a friend, the same colour */
    assert(pcol_rel4_hook(&r, 1004, "") == &r && r.status == 3 && !strcmp(r.faction, "player"));
    tpc_rel4_status = -1;
    assert(pcol_rel4_hook(&r, 1001, "") == &r && r.status == -1);
    ui_thread = GetCurrentThreadId() + 1;
    tpc_rel4_status = 5;
    assert(pcol_rel4_hook(&r, 1001, "") == &r && r.status == 5);
    ui_thread = GetCurrentThreadId();
    assert(tpc_rel4_calls == 7 && pcol_rel_hits == 3);
    /* the target system's own Lua (a stand-in state): its first getElapsedTime runs the chunk in the caller's environment once */
    tpc_install();
    memset(&tpc, 0, sizeof(tpc));
    tpc.has_caller = 1;
    tpc.chunk_sets_marker = 1;
    tpc_table env = {0}, cfg = {0}, rc = {0}, own = {0}, other_env = {0};
    {
        tpc_value t = {TPC_TABLE, &own, NULL};
        rc.index6 = t;
    }
    {
        tpc_value t = {TPC_TABLE, &rc, NULL};
        tpc_put(&cfg, "relationColor", t);
    }
    {
        tpc_value t = {TPC_TABLE, &cfg, NULL};
        tpc_put(&env, "config", t);
    }
    tpc.caller_env = &env;
    tpc.top = 2; /* two values of the caller on the stack: kept */
    pcol_armed = 1;
    pcol_hud_ok = 0;
    assert(pcol_elapsed_hook((lua_State *)&tpc) == 1 && tpc_elapsed_calls == 1 && pcol_hud_ok == 1 &&
           tpc.loads == 1 && tpc.pcalls == 1 && tpc.chunk_env == &env);
    assert(!strcmp(tpc.chunk, chunk) && tpc.top == 2 && pcol_injected == 1 && pcol_checks == 1);
    assert(pcol_elapsed_hook((lua_State *)&tpc) == 1 && pcol_hud_ok == 1 && tpc.loads == 1 &&
           tpc.top == 2); /* the marker: not again */
    /* another script's environment (no target system): nothing run, no new statuses while it was the last caller */
    tpc.caller_env = &other_env;
    assert(pcol_elapsed_hook((lua_State *)&tpc) == 1 && pcol_hud_ok == 0 && tpc.loads == 1 && tpc.top == 2);
    tpc_rel4_status = 5;
    assert(pcol_rel4_hook(&r, 1001, "")->status == 5);
    tpc.caller_env = &env;
    pcol_elapsed_hook((lua_State *)&tpc);
    assert(pcol_hud_ok == 1 && pcol_rel4_hook(&r, 1001, "")->status == 8);
    /* no caller (a C frame): no new statuses */
    tpc.has_caller = 0;
    pcol_elapsed_hook((lua_State *)&tpc);
    assert(pcol_hud_ok == 0 && tpc.top == 2);
    tpc.has_caller = 1;
    /* a reloaded target system (a new environment without the entries) gets them at its first call */
    tpc_table env2 = {0};
    {
        tpc_value t = {TPC_TABLE, &cfg, NULL};
        tpc_put(&env2, "config", t);
    }
    tpc.caller_env = &env2;
    pcol_elapsed_hook((lua_State *)&tpc);
    assert(pcol_hud_ok == 1 && tpc.loads == 2 && tpc.chunk_env == &env2 && pcol_injected == 2);
    /* a chunk that fails refuses the HUD part for the session: X4's statuses from then on, everywhere */
    tpc_table env3 = {0};
    {
        tpc_value t = {TPC_TABLE, &cfg, NULL};
        tpc_put(&env3, "config", t);
    }
    tpc.caller_env = &env3;
    tpc.pcall_fails = 1;
    pcol_elapsed_hook((lua_State *)&tpc);
    assert(pcol_hud_ok == 0 && pcol_hud_refused && pcol_inject_failed == 1 && !strcmp(pcol_why, "chunk") &&
           strstr(pcol_error, "attempt to index") && tpc.top == 2);
    tpc.caller_env = &env;
    pcol_elapsed_hook((lua_State *)&tpc);
    assert(pcol_hud_ok == 0 && pcol_rel4_hook(&r, 1001, "")->status == 5);
    {
        char status[320];
        assert(pcol_status(status, sizeof(status)) > 0 && strstr(status, "injected=2 failed=1 hud=0") &&
               strstr(status, "why=chunk error=x4lan_player_colours:1"));
    }
    /* a chunk that loads but leaves no marker refuses too */
    pcol_hud_refused = 0;
    pcol_why = "-";
    pcol_error[0] = 0;
    tpc.pcall_fails = 0;
    tpc.chunk_sets_marker = 0;
    tpc_table env4 = {0};
    {
        tpc_value t = {TPC_TABLE, &cfg, NULL};
        tpc_put(&env4, "config", t);
    }
    tpc.caller_env = &env4;
    pcol_elapsed_hook((lua_State *)&tpc);
    assert(pcol_hud_ok == 0 && pcol_hud_refused && !strcmp(pcol_why, "marker"));
    /* not armed: getElapsedTime is X4's alone */
    pcol_armed = 0;
    pcol_hud_refused = 0;
    tpc.caller_env = &env;
    {
        unsigned before = tpc_elapsed_calls;
        LONG64 checks = pcol_checks;
        assert(pcol_elapsed_hook((lua_State *)&tpc) == 1 && tpc_elapsed_calls == before + 1 &&
               pcol_checks == checks);
    }
    /* the map's and the radar's colour: an object of the set drawn in a relation colour of its palette takes its code's
     * colour with X4's alpha and glow; any other answer (a faction colour, a mission or wreck colour) and any other
     * object stay X4's */
    unsigned char palette[0x1b0], ship[32], npc[32];
    memset(palette, 0, sizeof(palette));
    memset(ship, 0, 32);
    memset(npc, 0, 32);
    const uint64_t player = tpc_colour(0x644dff4du, 0.05f), neutral = tpc_colour(0x644db5ffu, 0.05f),
                   here = tpc_colour(0x6480ff80u, 0.05f);
    memcpy(palette + 0x58, &player, 8);
    memcpy(palette + 0x50, &neutral, 8);
    memcpy(palette + 0x78, &here, 8);
    {
        uint64_t id = 1002;
        memcpy(ship + 8, &id, 8);
        id = 1004;
        memcpy(npc + 8, &id, 8);
    }
    uint64_t out = 0;
    tpc_map_answer = player;
    assert(pcol_map_hook(NULL, &out, ship, palette) == 0x1234 && out == tpc_colour(0x640095ffu, 0.05f) &&
           pcol_map_hits == 1);
    tpc_map_answer = neutral;
    assert(pcol_map_hook(NULL, &out, ship, palette) == 0x1234 && out == tpc_colour(0x640095ffu, 0.05f));
    tpc_map_answer = here;
    assert(pcol_map_hook(NULL, &out, ship, palette) == 0x1234 && out == tpc_colour(0x640095ffu, 0.05f) &&
           pcol_map_hits == 3);
    tpc_map_answer = tpc_colour(0x64123456u, 0.5f);
    assert(pcol_map_hook(NULL, &out, ship, palette) == 0x1234 && out == tpc_map_answer && pcol_map_kept == 1);
    tpc_map_answer = player;
    assert(pcol_map_hook(NULL, &out, npc, palette) == 0x1234 && out == player);
    {
        uint64_t id = 1003;
        memcpy(ship + 8, &id, 8);
    }
    assert(pcol_map_hook(NULL, &out, ship, palette) == 0x1234 &&
           out == tpc_colour(0x64f199e3u, 0.05f)); /* a fleet: the tint */
    assert(pcol_set_text("") && pcol_count == 0);
    {
        uint64_t id = 1002;
        memcpy(ship + 8, &id, 8);
    }
    assert(pcol_map_hook(NULL, &out, ship, palette) == 0x1234 && out == player && tpc_map_calls == 7);
    pcol_rel4_original = NULL;
    pcol_elapsed_original = NULL;
    pcol_map_original = NULL;
    memset(&pcol_lua, 0, sizeof(pcol_lua));
    pcol_hud_ok = 0;
    pcol_hud_refused = 0;
    pcol_why = "-";
    pcol_error[0] = 0;
    pcol_chunk_size = 0;
    pcol_count = 0;
    ui_thread = prior_ui;
    printf("player colours: the set, the relation answer once the target system holds its entries, the chunk once per environment, the map colour; tests PASS\n");
}
/* The pinned image: the three entries and their hashes, the relation part of the map colour, getElapsedTime's registration;
 * one changed byte refuses. Armed on the mapped image: the entries jump to the page, the other modules' pins read X4's
 * bytes through the view (escort present over the same map colour), restored at the end. */
static void test_player_colours_native_image(const char *path) {
    unsigned char *prior = image, *prior_base = pnat_base, *prior_page = pcol_page;
    image = test_pmath_map(path);
    pnat_base = image;
    pcol_page = NULL;
    assert(pcol_pins());
    const unsigned flips[] = {PCOL_REL4 + 1,
                              PCOL_REL4 + 0x60,
                              PCOL_ELAPSED + 2,
                              PCOL_ELAPSED + 0x30,
                              PCOL_MAP + 1,
                              PCOL_MAP_RELATIONS + 0x10,
                              PCOL_MAP_RELATIONS + 0xf0,
                              PCOL_ELAPSED_REG + 4,
                              PCOL_ELAPSED_NAME_REG + 4};
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    for(unsigned i=0;i<sizeof(flips)/sizeof(flips[0]);i++) {X4P(flips[i])[0]^=1;assert(!pcol_pins());X4P(flips[i])[0]^=1;}
    assert(pcol_pins());
    /* the answer's layout: status -1 at +0, value and LED zero at +4 (a qword), the boost flag at +0xc, the faction at +0x10 */
    {static const unsigned char fill[]={0x4c,0x89,0x71,0x04,0x48,0xc7,0xc7,0xff,0xff,0xff,0xff,0x89,0x39};assert(!memcmp(X4P(0xb06656u),fill,sizeof(fill)));
     static const unsigned char flag[]={0x44,0x88,0x71,0x0c};assert(!memcmp(X4P(0xb06666u),flag,4));
        // clang-format on
        static const unsigned char faction[] = {0x48, 0x89, 0x41, 0x10};
        assert(!memcmp(X4P(0xb0666du), faction, 4));
    }
    /* the map colour writes its answer through rdx (r14) as 8 bytes: one of the palette's relation entries (r9 = rdi) */
    {
        static const unsigned char store[] = {0x49, 0x89, 0x06};
        assert(!memcmp(X4P(0xdb69dbu), store, 3));
        static const unsigned char hostile[] = {0x48, 0x8b, 0x47, 0x40};
        assert(!memcmp(X4P(0xdb69c6u), hostile, 4));
        static const unsigned char player_here[] = {0x48, 0x8b, 0x47, 0x78};
        assert(!memcmp(X4P(0xdb6915u), player_here, 4));
        static const unsigned char visitor_here[] = {0x48, 0x8b, 0x87, 0x88, 0x00, 0x00, 0x00};
        assert(!memcmp(X4P(0xdb694du), visitor_here, 7));
    }
    /* the page */
    assert(PCOL_REL4_TRAMPOLINE >= PCOL_REL4_STUB + 14 &&
           PCOL_ELAPSED_STUB >= PCOL_REL4_TRAMPOLINE + PCOL_REL4_HEAD + 14 &&
           PCOL_ELAPSED_TRAMPOLINE >= PCOL_ELAPSED_STUB + 14 &&
           PCOL_MAP_STUB >= PCOL_ELAPSED_TRAMPOLINE + PCOL_ELAPSED_HEAD + 14 &&
           PCOL_MAP_TRAMPOLINE >= PCOL_MAP_STUB + 14 &&
           PCOL_PAGE_USED >= PCOL_MAP_TRAMPOLINE + PCOL_MAP_HEAD + 14 && PCOL_PAGE_USED <= PVIEW_PAGE);
    /* armed on the image (the Lua API's stand-ins in place: the test process has no lua51_64.dll) */
    tpc_install();
    const char *chunk = "X4LAN_PCOLOUR=1";
    assert(pcol_configure(chunk, strlen(chunk), TPC_COLOURS));
    assert(pcol_arm() && pcol_armed && pcol_rel4_installed && pcol_elapsed_installed && pcol_map_installed);
    const unsigned rvas[3] = {PCOL_REL4, PCOL_ELAPSED, PCOL_MAP},
                   stubs[3] = {PCOL_REL4_STUB, PCOL_ELAPSED_STUB, PCOL_MAP_STUB},
                   trampolines[3] = {PCOL_REL4_TRAMPOLINE, PCOL_ELAPSED_TRAMPOLINE, PCOL_MAP_TRAMPOLINE},
                   heads[3] = {PCOL_REL4_HEAD, PCOL_ELAPSED_HEAD, PCOL_MAP_HEAD};
    const unsigned char *bytes[3] = {pcol_rel4_head, pcol_elapsed_head, pcol_map_head};
    for (unsigned i = 0; i < 3; i++) {
        int32_t rel;
        memcpy(&rel, X4P(rvas[i]) + 1, 4);
        assert(X4P(rvas[i])[0] == 0xe9 && X4P(rvas[i]) + 5 + rel == pcol_page + stubs[i]);
        assert(!memcmp(pcol_page + trampolines[i], bytes[i], heads[i]) &&
               pcol_page[trampolines[i] + heads[i]] == 0xff &&
               pcol_page[trampolines[i] + heads[i] + 1] == 0x25);
        void *back;
        memcpy(&back, pcol_page + trampolines[i] + heads[i] + 6, 8);
        assert(back == X4P(rvas[i]) + heads[i]);
    }
    /* the other modules' pins see X4's bytes (escort present's over the same map colour); this module reads its own raw */
    assert(esc_pins() && !pcol_pins() && pcol_arm());
    {
        unsigned char copy[16];
        memcpy(copy, X4P(PCOL_MAP), 16);
        assert(copy[0] == 0xe9);
        pcol_unpatch_copy(X4P(PCOL_MAP), copy, 16);
        assert(!memcmp(copy, pcol_map_head, 5));
    }
    pcol_restore();
    assert(!pcol_armed && !pcol_rel4_installed && !pcol_elapsed_installed && !pcol_map_installed);
    for (unsigned i = 0; i < 3; i++) {
        assert(!memcmp(X4P(rvas[i]), bytes[i], heads[i]));
    }
    assert(pcol_pins() && !pcol_overlaps(X4P(PCOL_MAP), 16));
    memset(&pcol_lua, 0, sizeof(pcol_lua));
    pcol_chunk_size = 0;
    VirtualFree(pcol_page, 0, MEM_RELEASE);
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    pnat_base = prior_base;
    pcol_page = prior_page;
    printf("player colours: the pinned entries of this build, armed and restored on the image, the other pins unaffected; tests PASS\n");
}

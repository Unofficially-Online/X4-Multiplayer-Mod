/* Run in a fresh test_gate process. Only this translation unit can compare the static lua_NAME callbacks. */
#include "luaopen_stub.h"

static const struct {
    const char *name;
    lua_CFunction callback;
} luaopen_methods[] = {
#include "luaopen_methods.inc" /* build_native_gate.py recounts gate.c's METHOD rows */
};
/* What luaopen_x4lan_gate binds itself after the shared list, in its order; the last row only ends the table. */
#ifdef X4MP_RUST_GATE
extern int x4gate_lua_steam_rich_presence(lua_State *L);
extern int x4gate_lua_steam_rich_presence_clear(lua_State *L);
#endif
#ifdef X4_RUST_BRIDGE
extern int x4gate_lua_split_attention_state(lua_State *L);
extern int x4step_lua_step_driver(lua_State *L);
extern int x4station_lua_host_switch(lua_State *L);
#endif
static const struct {
    const char *name;
    lua_CFunction callback;
} luaopen_own[] = {
#ifdef X4MP_RUST_GATE
        {"steam_rich_presence", x4gate_lua_steam_rich_presence},
        {"steam_rich_presence_clear", x4gate_lua_steam_rich_presence_clear},
#endif
#ifdef X4_RUST_BRIDGE
        {"split_attention_state", x4gate_lua_split_attention_state},
        {"step_driver", x4step_lua_step_driver},
        {"host_switch", x4station_lua_host_switch},
#endif
        {NULL, NULL}};
enum {
    LUAOPEN_METHODS = sizeof(luaopen_methods) / sizeof(luaopen_methods[0]),
    LUAOPEN_OWN = sizeof(luaopen_own) / sizeof(luaopen_own[0]) - 1,
    LUAOPEN_CALLS = 1 + 2 * (LUAOPEN_METHODS + LUAOPEN_OWN)
};

static void test_luaopen_method(const lua_State *L, size_t i, const char *name, lua_CFunction callback) {
    const LuaOpenCall *push = &L->calls[1 + 2 * i];
    const LuaOpenCall *set = push + 1;
    assert(!strcmp(push->function, "lua_pushcclosure") && push->first == 0);
    assert(!strcmp(set->function, "lua_setfield") && set->first == -2 && set->field);
    if (push->callback != callback || strcmp(set->field, name)) {
        fprintf(stderr, "Lua method %zu expected %s, got %s (callback %s)\n", i, name, set->field,
                push->callback == callback ? "matched" : "mismatched");
        abort();
    }
}

static void test_luaopen_trace(const lua_State *L) {
    assert(L->count == LUAOPEN_CALLS);
    const LuaOpenCall *table = L->calls;
    assert(!strcmp(table->function, "lua_createtable") && table->first == 0 && table->second == 4);
    for (size_t i = 0; i < LUAOPEN_METHODS; ++i) {
        test_luaopen_method(L, i, luaopen_methods[i].name, luaopen_methods[i].callback);
    }
    for (size_t i = 0; i < LUAOPEN_OWN; ++i) {
        test_luaopen_method(L, LUAOPEN_METHODS + i, luaopen_own[i].name, luaopen_own[i].callback);
    }
}

/* The gate binds ten exports in this order; the first eight are required: the first missing one ends the
 * binding (its slot cleared, every later slot left as it was) and the table is not built. */
enum {
    LUAOPEN_EXPORTS = 10,
    LUAOPEN_REQUIRED = 8
};

/* One bit per missing export (bit i = exports[i] below), in build_native_gate.py's runtime order. */
static const unsigned luaopen_variants[] = {0,       1u << 0, 1u << 1, 1u << 2,
                                            1u << 3, 1u << 4, 1u << 5, 1u << 6,
                                            1u << 7, 1u << 8, 1u << 9, (1u << 8) | (1u << 9)};

static void test_luaopen_load(const char *path, unsigned missing) {
    const struct {
        const char *name;
        LPVOID slot;
    } exports[LUAOPEN_EXPORTS] = {
            {"lua_tonumber", &p_lua_tonumber},       {"lua_tolstring", &p_lua_tolstring},
            {"lua_pushnumber", &p_lua_pushnumber},   {"lua_pushnil", &p_lua_pushnil},
            {"lua_pushlstring", &p_lua_pushlstring}, {"lua_createtable", &p_lua_createtable},
            {"lua_setfield", &p_lua_setfield},       {"lua_pushcclosure", &p_lua_pushcclosure},
            {"lua_rawseti", &p_lua_rawseti},         {"lua_touserdata", &p_lua_touserdata},
    };
    /* A DLL can reload at the same address. Seed every slot with a non-Lua address. */
    FARPROC marker = GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetCurrentProcessId");
    assert(marker && !GetModuleHandleW(L"lua51_64.dll"));
    for (size_t i = 0; i < sizeof(exports) / sizeof(exports[0]); ++i) {
        memcpy(exports[i].slot, &marker, sizeof(marker));
    }
    HMODULE runtime = path ? LoadLibraryA(path) : NULL;
    assert(!path || (runtime && runtime == GetModuleHandleW(L"lua51_64.dll")));
    LuaOpenCall calls[LUAOPEN_CALLS];
    lua_State L = {calls, sizeof(calls) / sizeof(calls[0]), 0};
    int success = runtime && !(missing & ((1u << LUAOPEN_REQUIRED) - 1));
    assert(luaopen_x4lan_gate(&L) == success);
    int stopped = !runtime;
    for (size_t i = 0; i < sizeof(exports) / sizeof(exports[0]); ++i) {
        FARPROC actual, symbol = runtime ? GetProcAddress(runtime, exports[i].name) : NULL;
        assert(!!symbol == (runtime && !(missing & (1u << i))));
        memcpy(&actual, exports[i].slot, sizeof(actual));
        assert(actual == (stopped ? marker : symbol));
        if (i < LUAOPEN_REQUIRED && runtime && !symbol) {
            stopped = 1; /* the failed slot itself must have been cleared */
        }
    }
    if (success) {
        test_luaopen_trace(&L);
    } else {
        assert(!L.count);
    }
    if (runtime) {
        assert(FreeLibrary(runtime));
    }
}

static void test_gate_dll_main(void) {
    WCHAR dir[MAX_PATH];
    DWORD length = GetTempPathW(MAX_PATH, dir);
    assert(length && length < MAX_PATH - 14);
    assert(GetTempFileNameW(dir, L"x4g", 0, crash_note_path[0]));
    DWORD share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    HANDLE note = CreateFileW(crash_note_path[0], GENERIC_READ, share, NULL, OPEN_EXISTING,
                              FILE_FLAG_DELETE_ON_CLOSE, NULL);
    assert(note != INVALID_HANDLE_VALUE);
    crash_note_armed = 1;
    HINSTANCE instance = GetModuleHandleW(NULL);
    assert(DllMain(instance, DLL_PROCESS_ATTACH, NULL) == TRUE);
    assert(DllMain(instance, DLL_PROCESS_ATTACH, &length) == TRUE);
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PIPE_EVENTS", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_PIPE_EVENTS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PIPE_CHECKS", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_PIPE_CHECKS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_FIGHT_GUNS", value, sizeof(value)) && !strcmp(value, "70"));
        SetEnvironmentVariableA("X4MP_FIGHT_GUNS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PIPE_FAR", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_PIPE_FAR", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PIPE_FAR_PARTS", value, sizeof(value)) && !strcmp(value, "6"));
        SetEnvironmentVariableA("X4MP_PIPE_FAR_PARTS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_FIGHT_MOVE", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_FIGHT_MOVE", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PIPE_HUD", value, sizeof(value)) && !strcmp(value, "4"));
        SetEnvironmentVariableA("X4MP_PIPE_HUD", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_V4_MENU", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_V4_MENU", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PIPE_ANIM", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_PIPE_ANIM", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PIPE_SOUND", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_PIPE_SOUND", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_WAKE_SPOT", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_WAKE_SPOT", NULL);
        assert(GetEnvironmentVariableA("X4MP_NOISE_WORD", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_NOISE_WORD", NULL);
        assert(GetEnvironmentVariableA("X4MP_TUNNEL_WORD", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_TUNNEL_WORD", NULL);
        assert(GetEnvironmentVariableA("X4MP_MONEY_WORD", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_MONEY_WORD", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_LOOK_NUMBERS", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_LOOK_NUMBERS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_JOIN_NUMBERS", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_JOIN_NUMBERS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_JOIN_VISION", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_JOIN_VISION", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PLACE_BOXES", value, sizeof(value)) && !strcmp(value, "3"));
        SetEnvironmentVariableA("X4MP_PLACE_BOXES", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_SECTOR_SPEEDS", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_SECTOR_SPEEDS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_OBSERVE_SPEED", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_OBSERVE_SPEED", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_ROPE_LIVE", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_ROPE_LIVE", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_COPY_COUNTS", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_COPY_COUNTS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_LEFT_LEADER", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_LEFT_LEADER", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_COURSE_STAYS", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_COURSE_STAYS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PLOT_TRAFFIC", value, sizeof(value)) && !strcmp(value, "3"));
        SetEnvironmentVariableA("X4MP_PLOT_TRAFFIC", NULL);
        assert(GetEnvironmentVariableA("X4MP_TRAFFIC_TELLS", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_TRAFFIC_TELLS", NULL);
        assert(GetEnvironmentVariableA("X4MP_DOCK_PAUSE", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_DOCK_PAUSE", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_UNDOCK_LAST", value, sizeof(value)) && !strcmp(value, "3"));
        SetEnvironmentVariableA("X4MP_UNDOCK_LAST", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PICTURE_STILL", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_PICTURE_STILL", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_OFFER_ORDER", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_OFFER_ORDER", NULL);
        assert(GetEnvironmentVariableA("X4MP_SIGN_ORDER", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_SIGN_ORDER", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_PERSON_SIZE", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_PERSON_SIZE", NULL);
        assert(GetEnvironmentVariableA("X4MP_TALK_WAITS", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_TALK_WAITS", NULL);
        assert(GetEnvironmentVariableA("X4MP_TALK_MENUS", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_TALK_MENUS", NULL);
    }
    {
        char value[8];
        assert(GetEnvironmentVariableA("X4MP_DEAD_OBJECTS", value, sizeof(value)) && !strcmp(value, "2"));
        SetEnvironmentVariableA("X4MP_DEAD_OBJECTS", NULL);
        assert(GetEnvironmentVariableA("X4MP_RAY_TIES", value, sizeof(value)) && !strcmp(value, "1"));
        SetEnvironmentVariableA("X4MP_RAY_TIES", NULL);
    }
    assert(DllMain(instance, DLL_THREAD_ATTACH, NULL) == TRUE);
    assert(DllMain(instance, DLL_THREAD_DETACH, NULL) == TRUE);
    assert(DllMain(instance, DLL_PROCESS_DETACH, NULL) == TRUE);
    assert(GetFileSize(note, NULL) == 0);
    assert(DllMain(instance, DLL_PROCESS_DETACH, &length) == TRUE);
    crash_note_armed = 0;
    char text[4096];
    assert(ReadFile(note, text, sizeof(text) - 1, &length, NULL));
    assert(length >= 2 && length == GetFileSize(note, NULL));
    text[length] = 0;
    assert(strstr(text, "[X4LAN] NATIVE_GATE EXIT_NOTE what=process_exit ") == text);
    assert(strstr(text, "\r\n") == text + length - 2);
    assert(CloseHandle(note));
}

static void test_gate_luaopen(int argc, char **argv) {
    size_t variants = sizeof(luaopen_variants) / sizeof(luaopen_variants[0]);
    assert(argc == 2 + (int)variants);
    test_luaopen_load(NULL, 0);
    for (size_t i = 0; i < variants; ++i) {
        test_luaopen_load(argv[2 + i], luaopen_variants[i]);
    }
    test_luaopen_load(argv[2], 0); /* reload the complete runtime after failures and missing optionals */
    test_gate_dll_main();
    printf("gate luaopen: %u shared methods, reload and DllMain exit note PASS\n", (unsigned)LUAOPEN_METHODS);
}

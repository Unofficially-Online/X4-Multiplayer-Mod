/* Built-module equipment walk. Read the caller, module, macro, parent and output vector.
 * The walk's arguments: 1 the station (or the ship), 5 the parts made, 8 the module (0: the ship's own hull),
 * 9 the kind of group (1 shields, 2 turrets). */
#define SLOTW_STOP_REASON 266u
#define SLOTW_TARGET 0x4fae20u
#define SLOTW_SITE_A 0x4fe143u
#define SLOTW_SITE_B 0x4fe1e8u
#define SLOTW_WINDOW 0x20u
#define SLOTW_HEAD_SIZE 0x80u
#define SLOTW_DRAWS 0x4fb5e0u
#define SLOTW_DRAWS_SIZE 0x380u
#define SLOTW_DOMAIN 0x58344c534c4f5457ULL
#define SLOTW_UNKEYED 0x7f534c4f554e4b59ULL
#define SLOTW_PARENTED 0x58344c50415245ULL
#define SLOTW_STUB 0x20u
#define SLOTW_ROWS 4096u
#define SLOTW_ORDINALS 256u
#define SLOTW_SHA_A "4ffa6074ed6c7237356131fb3b978679af9efaa528734e96f37df7903a424e95"
#define SLOTW_SHA_B "b8a00331419fbdc304dc5230972bc30dff97e354a23a68489289a09f5de32a20"
#define SLOTW_SHA_HEAD "d425170b426448d475cd91b41cba979da16e1a1e894f8a49312eefd2a6cb5179"
#define SLOTW_SHA_DRAWS "ab17bc7bc4af0ff8c72194517324d1e4f5673e80a998dd28101089fe43d79e74"
enum {
    SLOTW_OWNER_SAVED = 0,
    SLOTW_OWNER_CREATED = 1,
    SLOTW_OWNER_PARENT = 2,
    SLOTW_OWNER_NONE = 3
};
typedef void (*slotw_fn)(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t,
                         uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
#define SLOTW_UI_MARK 0x100u
typedef struct {
    uint64_t tick, owner;
    uint32_t kind, klass, ordinal, draws, made, os_thread, ui;
    char macro[44];
} slotw_row;
typedef struct {
    slotw_row ring[SLOTW_ROWS];
    volatile LONG64 row_seq;
    int installed, restored, rows_on;
    unsigned char *page;
    volatile LONG64 calls, keyed, created, parent, unkeyed, threads, ui, failures;
    volatile LONG64 draws, keyset, drawset, made;
    volatile LONG64 named, moved, unnamed, numbers; /* x4/ui/slot_walk/names.h */
    volatile LONG64 keys_unlike, keys_unread; /* names of shield groups in a late join's package */
    int menu; /* the walk under way is a menu's */
    const char *stage;
    slotw_fn native;
    uint64_t *(*word_fn)(void);
    int (*lua_fn)(void);
    SRWLOCK lock;
    struct {
        uint64_t hash;
        uint32_t count;
    } ordinals[SLOTW_ORDINALS];
    uint64_t ordinal_tick;
} slotw_data;
static slotw_data *slotw_current(void) {
    static slotw_data state = {.stage = "idle", .lock = SRWLOCK_INIT, .ordinal_tick = UINT64_MAX};
    return &state;
}
#define slotw (*slotw_current())
static uint64_t *slotw_word(void) {
    if (slotw.word_fn) {
        return slotw.word_fn();
    }
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + 0x318) : NULL;
}
/* A UI query: the Lua runtime above us (presentation/ui/replay/ui_lazy.h's test; its module range is taken
 * at arm). */
static int slotw_from_lua(void) {
    if (slotw.lua_fn) {
        return slotw.lua_fn();
    }
    if (!ul_lua_base) {
        return 0;
    }
    void *frames[48];
    USHORT n = unwind_capture(1, 48, frames, NULL);
    return ul_lua_in(frames, n);
}
static uint64_t slotw_fnv(const char *s) {
    uint64_t h = 0xcbf29ce484222325ULL;
    for (; *s; ++s) {
        h = (h ^ (unsigned char)*s) * 0x100000001b3ULL;
    }
    return h;
}
static uint64_t slotw_key_of(const void *component, unsigned *klass) {
    uint64_t runtime = 0;
    *klass = WORLD_KEY_NONE;
    if (!component || !read_local((const unsigned char *)component + 8, &runtime, 8) || !runtime) {
        return 0;
    }
    return world_identity_key(runtime, klass);
}
/* The walk's owner: the module's key, else the first parent's key with the macro id, else the
 * macro id alone. */
static uint64_t slotw_owner(const void *module, const char *macro, unsigned *klass) {
    unsigned k;
    uint64_t key = slotw_key_of(module, &k);
    if (key) {
        *klass = k == WORLD_KEY_SAVED ? SLOTW_OWNER_SAVED : SLOTW_OWNER_CREATED;
        return key;
    }
    const unsigned char *at = module;
    for (int level = 0; level < 4; level++) {
        void *parent = NULL;
        if (!at || !read_local(at + 0x70, &parent, 8) || !parent) {
            break;
        }
        if ((key = slotw_key_of(parent, &k))) {
            *klass = SLOTW_OWNER_PARENT;
            return lockstep_mix(SLOTW_PARENTED ^ lockstep_mix(key ^ slotw_fnv(macro)));
        }
        at = parent;
    }
    *klass = SLOTW_OWNER_NONE;
    return lockstep_mix(SLOTW_UNKEYED ^ slotw_fnv(macro));
}
static uint32_t slotw_out_count(const void *vector) {
    uint64_t ends[2];
    if (!vector || !read_local(vector, ends, 16) || ends[1] < ends[0]) {
        return 0;
    }
    return (uint32_t)((ends[1] - ends[0]) / 8);
}

static slotw_fn slotw_function(void) {
    return slotw.native ? slotw.native : (slotw_fn)(void *)(X4P(SLOTW_TARGET));
}
static uint64_t slotw_owner_of(uint64_t arg, char *macro, size_t size, unsigned *klass) {
    void *m = NULL;
    macro[0] = 0;
    if (arg && read_local((const unsigned char *)(uintptr_t)arg + 0x60, &m, 8) && m) {
        ll_macro_name(m, macro, size);
    }
    return slotw_owner((const void *)(uintptr_t)arg, macro, klass);
}
static uint32_t slotw_count(uint64_t vector) {
    return slotw_out_count((const void *)(uintptr_t)vector);
}

/* Anim load: an animated part's animation file is loaded before the simulation reads it, on every client.
 * X4 loads these files on a loader thread, so when a part leaves its rest pose depends on each PC's timing.
 * 'sync' loads a missing file through X4's own synchronous load at the set's making, its first read and an
 * instance's init, on the simulation's thread; 'observe' only writes rows.
 * Of several threads that read one unloaded set, one loads it and the others wait (animld_reading; loads=, waited=).
 * Turn on: native_gate_anim_load = 'sync' (session default since 10 Dec) | 'observe' (Windows gate; stop 250).
 * Why the default: a continued save split at step 3 in 3 of 4 replays (a docked ship's bay platform one step ahead
 * on one PC); with 'sync' 5 of 5 were clean. Limits: the loads cost frame hitches (that save: 211 loads in the
 * first 20 steps, 0.65-1.0 s in all).
 * History: docs/native/history/anim_load.md */

/* Entry points (the Lua surface is presentation/render/lua/anim_load_lua.h).
 *   animld_arm(mode)                gate.anim_load(mode): UI thread, before the snapshot load
 *   animld_check()                  core/gate.c, every gate tick: else stop ANIMLD_STOP_REASON
 *   animld_uninstall()              core/gate.c, at the stop
 *   animld_status(out, capacity)    gate.anim_load_status(): the ANIM_LOAD row
 *   animld_row_text(i, out, cap)    gate.anim_load_row(i): one ANIM_LOAD_ROW
 *   animld_overlaps, _unpatch_copy  core/gate/view.h: the original-byte view's row (other modules' pins)
 *   animld_make, _read, _init       called by X4 through the stubs: the making's call, the reader's entry,
 *                                   the instance init's call; the frame thread, other threads pass through */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_anim_load   'sync' | 'observe': rows only. Session default 'sync'; the play overlay sets it false
 *                           for Linux players (no Linux twin).
 * Stop reason ANIMLD_STOP_REASON names why: entry_lost, site_lost, init_site_lost, sync_timeout, sync_queue,
 * asset_entry or loader. */

/* ---- X4 sites and pins ---- */

#define ANIMLD_STOP_REASON 250u
/* the reader's load: GetAssetIntern for the set's file, then its paths rebuilt */
#define ANIMLD_READER 0x1165340u
#define ANIMLD_READER_SIZE 0x9du
#define ANIMLD_READER_SHA "be772b2fe24f2dfaddf6db73807c15fa4a18f0b110369e0c3bf1e2180dc005fc"
#define ANIMLD_MAKE 0x1161fe0u /* the set's making */
#define ANIMLD_MAKE_SIZE 0x147u
#define ANIMLD_MAKE_SHA "6185fda756684ef41a3819c72a48b1cd91d4d58d4d92d5df7e9d7e9dca5b0fc7"
#define ANIMLD_MAKE_CALL 0x11620a7u /* call GetAssetIntern (mgr, key, 0, 1) */
#define ANIMLD_ASSET 0x14bab90u
#define ANIMLD_INIT_FN 0x755110u /* Positional::InitPartAnimations */
#define ANIMLD_INIT_SIZE 0x23bu
#define ANIMLD_INIT_SHA "04511ee2d8667dc314d034767c9ea5cb609a7ad28dcbaf3d0f385868aa9a9b8a"
#define ANIMLD_PART_SET 0x880d10u /* the template part's set (made at its first instance) */
#define ANIMLD_PART_SET_SIZE 0x85u
#define ANIMLD_PART_SET_SHA "d69492159238fcb5c51498e569b6af710cb3f651086d7b7da0339481cb999764"
#define ANIMLD_INIT_CALL 0x755145u /* InitPartAnimations: call 0x880d10 (rcx = the template part) */
#define ANIMLD_PAGE 0x1000u
#define ANIMLD_READER_STUB 0x20u
#define ANIMLD_TRAMPOLINE 0x40u
#define ANIMLD_MAKE_STUB 0x60u
#define ANIMLD_INIT_STUB 0x80u
#define ANIMLD_WAIT_MS 5000u
#define ANIMLD_SETS 16384u /* sets seen (first read rows), open addressing */
#define ANIMLD_RING 8192u
#define ANIMLD_FRAMES 32u
#define ANIMLD_NAME 48u
static const unsigned char animld_head[5] = {0x48, 0x89, 0x5c, 0x24, 0x10}; /* mov [rsp+0x10],rbx */
static const struct {
    unsigned rva, size;
    const char *sha;
} animld_pins_list[] = {
        {0x14bab90u, 0x246u,
         "252b92d6ae56a121c5f2ff3c64296a212541a4b8e647bbbd41450e557a4e4e7d"}, /* GetAssetIntern */
        {0x14bb1d0u, 0x158u,
         "3d8ea0dfd151fa903d557af2356a2483deb04dd2d075de83f51c067733d201c4"}, /* the load queue */
        {0x14dc750u, 0x1d0u,
         "c955b702b116e56312397c65147b13ed9420c56507e809875b0ff523a643b479"}}; /* XLib::AssetLoadThread's loop */
enum {
    ANIMLD_OFF,
    ANIMLD_OBSERVE,
    ANIMLD_SYNC
};
enum {
    ANIMLD_ABSENT = 0,
    ANIMLD_RESIDENT = 1,
    ANIMLD_INVALID = 2
};
typedef int (*animld_reader_fn)(void *timeline);
/* GetAssetIntern (mgr, key, 0, 1) */
typedef void *(*animld_asset_fn)(void *manager, uint64_t key, uint64_t a3, uint64_t a4);
typedef void *(*animld_part_fn)(void *part);
/* One ANIM_LOAD_ROW. */
typedef struct {
    uint64_t tick, owner, set;
    uint32_t scope, frames[8];
    uint8_t kind, thread, before, after, boot, loaded;
    char name[ANIMLD_NAME];
} animld_row;

/* ---- State ---- */

/* The mode and the patches: UI thread at arming, the stop. */
static int animld_mode, animld_installed, animld_reader_on, animld_make_on, animld_init_on;
static unsigned animld_wait_ms = ANIMLD_WAIT_MS; /* tests shorten it */
static const char *animld_why = "-", *animld_check_why = "-";
static unsigned char *animld_page;
static unsigned char animld_patched[5];
/* Failures, rows and calls off the frame thread: any thread, interlocked. */
static volatile LONG64 animld_failures, animld_rows, animld_foreign;
/* One load by a first reader at a time, and only that is done under it. X4 walks the view cache on one thread, so
 * its loaded byte (set +0x130) has no lock; the bank writer (perf/bank_writer) gives a zone's objects to several, and
 * the objects of one model share one set: two threads that rebuild its paths at once run over X4's heap.
 * The holder asks for no other lock of the gate and waits for no job thread; X4's load never comes back here. */
static SRWLOCK animld_reading;
/* Loads by a first reader, on any thread, and readers that found the set loaded once it was their turn: under
 * animld_reading. */
static uint64_t animld_loads, animld_waited;
/* Counters of the status row: the frame thread, or under animld_reading. */
static uint64_t animld_makes, animld_make_absent, animld_make_resident, animld_reads, animld_read_absent,
        animld_read_inits, animld_sync_loads, animld_sync_unloaded, animld_load_us, animld_load_max_us,
        animld_invalid, animld_native, animld_scopes[8], animld_seen_full, animld_inits, animld_init_unloaded,
        animld_init_loads;
/* The sets seen and the rows: the frame thread writes, the UI thread's drain reads the ring. */
static void *animld_seen[ANIMLD_SETS];
static animld_row animld_ring[ANIMLD_RING];
/* Tests replace these: the loader (shape_order's), the scope, the stack, X4's two functions. */
static sorder_loader (*animld_loader_test)(void);
static unsigned (*animld_scope_test)(void);
static USHORT (*animld_capture_test)(void **frames, unsigned capacity);
static animld_reader_fn animld_reader_test;
static animld_asset_fn animld_asset_test;
static animld_part_fn animld_part_test;

/* ---- Synchronous loads ---- */

/* A failure: the next gate tick stops with why. */
static int animld_fail(const char *why) {
    animld_check_why = why;
    InterlockedIncrement64(&animld_failures);
    return 0;
}
/* The loader: shape_order's, or the test's. */
static sorder_loader animld_loader(void) {
    return animld_loader_test ? animld_loader_test() : sorder_native_loader();
}
/* The simulation's thread in a frame where loads are synchronous: admitted frames, and the boot frames after
 * X4's own loading. */
static int animld_sync_frame(const sorder_loader *loader) {
    if (animld_mode != ANIMLD_SYNC || !animld_installed || !stats.active ||
        GetCurrentThreadId() != ui_thread || InterlockedCompareExchange64(&animld_failures, 0, 0)) {
        return 0;
    }
    if (boot_phase == 3) {
        return 1;
    }
    if (!boot_mode || boot_phase != 2) {
        return 0;
    }
    uint8_t loading = 0;
    if (!loader->manager || !created_read(loader->manager + SORDER_LOADING, &loading, 1)) {
        return 0;
    }
    return !loading;
}
/* Whether the key's file is resident (ANIMLD_*); -1 when its entry is unreadable. */
static int animld_residency(const sorder_loader *loader, uint64_t key) {
    unsigned char *entry = loader->manager ? sorder_entry(loader, key) : NULL;
    void *asset = NULL;
    if (!entry) {
        return ANIMLD_INVALID;
    }
    if (!created_read(entry, &asset, 8)) {
        return -1;
    }
    return asset ? ANIMLD_RESIDENT : ANIMLD_ABSENT;
}
/* The engine's synchronous load of key, bounded: 1 resident afterwards, 0 ended without it, -1 failed.
 * A failure stops the gate. */
static int animld_load(const sorder_loader *loader, uint64_t key, unsigned timeout_ms) {
    if (!loader->queue || !loader->lock || !loader->done) {
        return animld_fail("loader") - 1;
    }
    LARGE_INTEGER start, now, frequency;
    QueryPerformanceCounter(&start);
    QueryPerformanceFrequency(&frequency);
    EnterCriticalSection(loader->lock);
    uint64_t at = key;
    DWORD waited = WAIT_FAILED;
    if (loader->queue(loader->manager, &at, SORDER_SYNC_FLAGS) & 0xffu) {
        waited = WaitForSingleObject(loader->done, timeout_ms);
    }
    LeaveCriticalSection(loader->lock);
    QueryPerformanceCounter(&now);
    uint64_t us = frequency.QuadPart
                          ? (uint64_t)((now.QuadPart - start.QuadPart) * 1000000 / frequency.QuadPart)
                          : 0;
    animld_load_us += us;
    if (us > animld_load_max_us) {
        animld_load_max_us = us;
    }
    if (waited != WAIT_OBJECT_0) {
        return animld_fail(waited == WAIT_TIMEOUT ? "sync_timeout" : "sync_queue") - 1;
    }
    const int after = animld_residency(loader, key);
    if (after < 0) {
        return animld_fail("asset_entry") - 1;
    }
    if (after == ANIMLD_RESIDENT) {
        ++animld_sync_loads;
        return 1;
    }
    ++animld_sync_unloaded;
    return 0;
}
/* Before X4's GetAssetIntern of key: in a synchronous frame a file that is not resident is loaded first.
 * Returns the residency before (ANIMLD_*, -1 unreadable). */
static int animld_before(const sorder_loader *loader, uint64_t key, int *loaded) {
    *loaded = 0;
    if (!loader->manager) {
        return ANIMLD_INVALID;
    }
    const int state = animld_residency(loader, key);
    if (state < 0) {
        animld_fail("asset_entry");
        return -1;
    }
    if (state == ANIMLD_INVALID) {
        ++animld_invalid;
    }
    if (state == ANIMLD_ABSENT && animld_sync_frame(loader)) {
        *loaded = animld_load(loader, key, animld_wait_ms) > 0;
    }
    return state;
}

/* ---- Rows ---- */

/* Rows only in admitted frames on the simulation's thread (the boot's makings would fill the ring). */
static int animld_rows_live(void) {
    return animld_installed && stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread;
}
/* The set's name, portable: the template's. */
static void animld_name(const unsigned char *set, char out[ANIMLD_NAME]) {
    uint64_t size = 0, capacity = 0;
    const unsigned char *data = set + 8;
    out[0] = 0;
    if (!set || !created_read(set + 0x18, &size, 8) || !created_read(set + 0x20, &capacity, 8)) {
        return;
    }
    if (capacity > 15 && !created_read(set + 8, &data, 8)) {
        return;
    }
    if (size > ANIMLD_NAME - 1) {
        size = ANIMLD_NAME - 1;
    }
    if (!data || !created_read(data, out, (size_t)size)) {
        out[0] = 0;
        return;
    }
    out[size] = 0;
    for (uint64_t i = 0; i < size; i++) {
        if ((unsigned char)out[i] <= ' ' || (unsigned char)out[i] >= 0x7f) {
            out[i] = '_';
        }
    }
}
/* 1 the first time this set is seen (the table full: never). */
static int animld_first(void *set) {
    uint64_t h = (uint64_t)(uintptr_t)set * 0x9e3779b97f4a7c15ull;
    for (unsigned probe = 0; probe < ANIMLD_SETS; probe++) {
        const unsigned at = (unsigned)((h >> 40) + probe) % ANIMLD_SETS;
        if (animld_seen[at] == set) {
            return 0;
        }
        if (!animld_seen[at]) {
            animld_seen[at] = set;
            return 1;
        }
    }
    ++animld_seen_full;
    return 0;
}
/* One ANIM_LOAD_ROW into the ring. */
static void animld_note(char kind, unsigned char *set, uint64_t owner, int before, int after, int loaded) {
    animld_row r;
    memset(&r, 0, sizeof(r));
    r.tick = stats.issued;
    r.kind = (uint8_t)kind;
    r.owner = owner;
    r.set = (uint64_t)(uintptr_t)set;
    r.thread = GetCurrentThreadId() == ui_thread ? 'm' : 'o';
    r.before = (uint8_t)(before < 0 ? 3 : before);
    r.after = (uint8_t)(after != 0);
    r.loaded = (uint8_t)loaded;
    r.boot = (uint8_t)boot_phase;
    animld_name(set, r.name);
    void *frames[ANIMLD_FRAMES];
    const USHORT got = animld_capture_test ? animld_capture_test(frames, ANIMLD_FRAMES)
                                           : RtlCaptureStackBackTrace(0, ANIMLD_FRAMES, frames, NULL);
    const unsigned scope = animld_scope_test ? animld_scope_test() : view_ui_scope();
    r.scope = scope != VIEW_UI_NONE ? scope : animl_under_cache(frames, got) ? 7u : 0u;
    ++animld_scopes[r.scope & 7u];
    for (USHORT i = 0, k = 0; i < got && k < 8; i++) {
        const uintptr_t f = (uintptr_t)frames[i];
        if (f >= (uintptr_t)image && f < (uintptr_t)X4P(0x6fa9000u)) {
            r.frames[k++] = (uint32_t)(X4R(f));
        }
    }
    const LONG64 n = InterlockedIncrement64(&animld_rows) - 1;
    animld_ring[(uint64_t)n % ANIMLD_RING] = r;
}

/* Row `index` as an ANIM_LOAD_ROW; 0 when not there yet. */
static int animld_row_text(uint64_t index, char *out, size_t cap) {
    const LONG64 count = InterlockedCompareExchange64(&animld_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)ANIMLD_RING && index < (uint64_t)(count - (LONG64)ANIMLD_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const animld_row r = animld_ring[index % ANIMLD_RING];
    static const char state[4] = {'a', 'r', 'i', '?'};
    unsigned klass = WORLD_KEY_NONE;
    const uint64_t key = r.kind != 'c' && r.owner ? world_identity_key(r.owner, &klass) : 0;
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r.tick);
    status_char(&row, "kind", r.kind);
    status_char(&row, "thread", r.thread);
    status_uint(&row, "scope", r.scope);
    status_uint(&row, "boot", r.boot);
    status_char(&row, "before", state[r.before & 3u]);
    status_uint(&row, "loaded", r.loaded);
    status_uint(&row, "after", r.after);
    status_hex64(&row, "owner", key);
    status_text(&row, "name", r.name[0] ? r.name : "-");
    status_key(&row, "frames");
    status_append_hex(&row, r.frames[0]);
    status_append_text(&row, ",");
    status_append_hex(&row, r.frames[1]);
    status_append_text(&row, ",");
    status_append_hex(&row, r.frames[2]);
    status_append_text(&row, ",");
    status_append_hex(&row, r.frames[3]);
    status_append_text(&row, ",");
    status_append_hex(&row, r.frames[4]);
    status_append_text(&row, ",");
    status_append_hex(&row, r.frames[5]);
    status_append_text(&row, ",");
    status_append_hex(&row, r.frames[6]);
    status_append_text(&row, ",");
    status_append_hex(&row, r.frames[7]);
    return status_end(&row);
}

/* ---- The three hooks ---- */

/* The making's GetAssetIntern call: the key's file is loaded first in a synchronous frame.
 * X4 passes (manager, key, 0, 1). The stub hands the set being made as the last argument instead, and this
 * passes X4's 1 on. */
static void *animld_make_with(animld_asset_fn original, void *manager, uint64_t key, uint64_t a3,
                              unsigned char *set) {
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&animld_foreign);
        return original(manager, key, a3, 1);
    }
    const sorder_loader loader = animld_loader();
    int loaded = 0;
    const int before = animld_before(&loader, key, &loaded);
    void *asset = original(manager, key, a3, 1);
    ++animld_makes;
    if (asset) {
        ++animld_make_resident;
    } else {
        ++animld_make_absent;
    }
    if (animld_rows_live()) {
        if (set) {
            animld_first(set);
        }
        animld_note('c', set, 0, before, asset != NULL, loaded);
    }
    return asset;
}
/* The making's call, through its stub. */
static void *animld_make(void *manager, uint64_t key, uint64_t a3, void *set) {
    return animld_make_with(animld_asset_test ? animld_asset_test
                                              : (animld_asset_fn)(void *)(X4P(ANIMLD_ASSET)),
                            manager, key, a3, (unsigned char *)set);
}
/* The reader's load for one thread, under animld_reading. rows: 0 when the instance init asks. */
static int animld_read_alone(animld_reader_fn original, unsigned char *timeline, int rows) {
    unsigned char *set = NULL;
    uint64_t key = 0, owner = 0;
    uint8_t was = 0, now = 0;
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&animld_foreign);
        return original(timeline);
    }
    ++animld_reads;
    if (!timeline || !created_read(timeline + 0x48, &set, 8) || !set || !created_read(set + 0x134, &key, 8) ||
        !created_read(set + 0x130, &was, 1)) {
        ++animld_native;
        return original(timeline);
    }
    created_read(timeline + 0x58, &owner, 8);
    const sorder_loader loader = animld_loader();
    int loaded = 0;
    const int before = animld_before(&loader, key, &loaded);
    if (before == ANIMLD_ABSENT) {
        ++animld_read_absent;
    }
    const int result = original(timeline);
    created_read(set + 0x130, &now, 1);
    if (!was && now) {
        ++animld_read_inits;
    }
    if (rows && animld_rows_live()) {
        const int first = animld_first(set);
        if (first || (!was && now)) {
            animld_note(!was && now ? 'l' : 'e', set, owner, before, now, loaded);
        }
    }
    return result;
}
/* Another reader has loaded the timeline's set since the caller looked at its loaded byte. */
static int animld_is_loaded(const unsigned char *timeline) {
    const unsigned char *set = NULL;
    uint8_t loaded = 0;
    return timeline && created_read(timeline + 0x48, &set, 8) && set && created_read(set + 0x130, &loaded, 1) &&
           loaded;
}
/* The reader's load, entered for a timeline whose set was not loaded. All six callers of X4's look at the loaded
 * byte first and none uses the result: who had to wait and finds the set loaded is done. */
static int animld_read_core(animld_reader_fn original, unsigned char *timeline, int rows) {
    int result = 0;
    AcquireSRWLockExclusive(&animld_reading);
    if (animld_is_loaded(timeline)) {
        ++animld_waited;
    } else {
        ++animld_loads;
        result = animld_read_alone(original, timeline, rows);
    }
    ReleaseSRWLockExclusive(&animld_reading);
    return result;
}
static int animld_read_with(animld_reader_fn original, unsigned char *timeline) {
    return animld_read_core(original, timeline, 1);
}
/* InitPartAnimations' call of the template part's set: an instance initialised in play builds its animated
 * value from a loaded set, because its first state and random phase read the paths' lengths.
 * A set not loaded yet is loaded here first, through the reader and a stand-in timeline holding only the set.
 * Rows: kind=i for an instance initialised with a set not loaded. */
static void *animld_init_with(animld_part_fn original, animld_reader_fn reader, void *part) {
    unsigned char *set = original(part);
    uint8_t was = 1, now = 1;
    if (!set || GetCurrentThreadId() != ui_thread) {
        return set;
    }
    ++animld_inits;
    if (!created_read(set + 0x130, &was, 1) || was) {
        return set;
    }
    ++animld_init_unloaded;
    uint64_t key = 0;
    int before = -1;
    const sorder_loader loader = animld_loader();
    if (created_read(set + 0x134, &key, 8)) {
        before = loader.manager ? animld_residency(&loader, key) : ANIMLD_INVALID;
    }
    if (animld_sync_frame(&loader)) {
        __attribute__((aligned(16))) unsigned char stand_in[0x90];
        memset(stand_in, 0, sizeof(stand_in));
        memcpy(stand_in + 0x48, &set, 8);
        animld_read_core(reader, stand_in, 0);
    }
    created_read(set + 0x130, &now, 1);
    if (now) {
        ++animld_init_loads;
    }
    if (animld_rows_live()) {
        animld_first(set);
        animld_note('i', set, 0, before, now, now && !was);
    }
    return set;
}
/* The instance init's call, through its stub. */
static void *animld_init(void *part) {
    return animld_init_with(animld_part_test ? animld_part_test
                                             : (animld_part_fn)(void *)(X4P(ANIMLD_PART_SET)),
                            animld_reader_test ? animld_reader_test
                                               : (animld_reader_fn)(void *)(animld_page + ANIMLD_TRAMPOLINE),
                            part);
}
/* The reader's entry, through its stub. */
static int animld_read(void *timeline) {
    return animld_read_with(animld_reader_test ? animld_reader_test
                                               : (animld_reader_fn)(void *)(animld_page + ANIMLD_TRAMPOLINE),
                            (unsigned char *)timeline);
}

/* ---- Install, check, restore ---- */

/* 1 when X4's code is the pinned one; pin_failed_rva names the first that is not. */
static int animld_pins(void) {
    unsigned char reader[ANIMLD_READER_SIZE], make[ANIMLD_MAKE_SIZE];
    if (!read_local(X4P(ANIMLD_READER), reader, sizeof(reader)) ||
        memcmp(reader, animld_head, sizeof(animld_head)) ||
        !hash_ok(reader, sizeof(reader), ANIMLD_READER_SHA)) {
        pin_failed_rva = ANIMLD_READER;
        return 0;
    }
    if (!read_local(X4P(ANIMLD_MAKE), make, sizeof(make)) || !hash_ok(make, sizeof(make), ANIMLD_MAKE_SHA)) {
        pin_failed_rva = ANIMLD_MAKE;
        return 0;
    }
    if (!hash_ok(X4P(ANIMLD_INIT_FN), ANIMLD_INIT_SIZE, ANIMLD_INIT_SHA)) {
        pin_failed_rva = ANIMLD_INIT_FN;
        return 0;
    }
    if (!hash_ok(X4P(ANIMLD_PART_SET), ANIMLD_PART_SET_SIZE, ANIMLD_PART_SET_SHA)) {
        pin_failed_rva = ANIMLD_PART_SET;
        return 0;
    }
    for (unsigned i = 0; i < sizeof(animld_pins_list) / sizeof(*animld_pins_list); i++) {
        if (!hash_ok(X4P(animld_pins_list[i].rva), animld_pins_list[i].size, animld_pins_list[i].sha)) {
            pin_failed_rva = animld_pins_list[i].rva;
            return 0;
        }
    }
    /* the entry's five bytes and the call's displacement each lie in one 16-byte block */
    if (((ANIMLD_READER + 4u) & ~15u) != (ANIMLD_READER & ~15u) ||
        ((ANIMLD_MAKE_CALL + 4u) & ~15u) != ((ANIMLD_MAKE_CALL + 1u) & ~15u) ||
        ((ANIMLD_INIT_CALL + 4u) & ~15u) != ((ANIMLD_INIT_CALL + 1u) & ~15u)) {
        pin_failed_rva = ANIMLD_MAKE_CALL;
        return 0;
    }
    return 1;
}
/* A page within a rel32's reach of the reader's entry and both calls. */
static unsigned char *animld_alloc_page(void) {
    const uintptr_t at = (uintptr_t)(X4P(ANIMLD_READER)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), ANIMLD_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            const intptr_t d1 = (intptr_t)p - (intptr_t)(X4P(ANIMLD_READER) + 5),
                           d2 = (intptr_t)p - (intptr_t)(X4P(ANIMLD_MAKE_CALL) + 5),
                           d3 = (intptr_t)p - (intptr_t)(X4P(ANIMLD_INIT_CALL) + 5);
            if (d1 > INT32_MIN + 0x10000 && d1 < INT32_MAX - 0x10000 && d2 > INT32_MIN + 0x10000 &&
                d2 < INT32_MAX - 0x10000 && d3 > INT32_MIN + 0x10000 && d3 < INT32_MAX - 0x10000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* mov rax,imm64; jmp rax (12 bytes) */
static void animld_abs_jump(unsigned char *p, const void *target) {
    p[0] = 0x48;
    p[1] = 0xb8;
    memcpy(p + 2, &target, 8);
    p[10] = 0xff;
    p[11] = 0xe0;
}
/* mov r9,rdi (the set being made); mov rax,imm64; jmp rax (15 bytes) */
static void animld_make_stub(unsigned char *p, const void *target) {
    p[0] = 0x49;
    p[1] = 0x89;
    p[2] = 0xf9;
    animld_abs_jump(p + 3, target);
}
/* The rel32 of a 5-byte call or jump at from_rva to target. */
static int32_t animld_rel(unsigned from_rva, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(from_rva) + 5));
}
/* A re-pointed call: 0 original, 1 ours (its stub), -1 anything else. Read raw: read_local shows the
 * original-byte view, which puts X4's bytes back over our own sites (animld_unpatch_copy). */
static int animld_site_state(unsigned call, unsigned target, unsigned stub) {
    unsigned char now[5];
    int32_t d;
    memcpy(now, X4P(call), 5);
    if (now[0] != 0xe8) {
        return -1;
    }
    memcpy(&d, now + 1, 4);
    if (d == animld_rel(call, X4P(target))) {
        return 0;
    }
    return animld_page && d == animld_rel(call, animld_page + stub) ? 1 : -1;
}
static int animld_call_state(void) {
    return animld_site_state(ANIMLD_MAKE_CALL, ANIMLD_ASSET, ANIMLD_MAKE_STUB);
}
static int animld_init_state(void) {
    return animld_site_state(ANIMLD_INIT_CALL, ANIMLD_PART_SET, ANIMLD_INIT_STUB);
}
/* A call's displacement from X4's target to our stub (on) or back, by compare-and-swap. */
static int animld_repoint(unsigned call, unsigned target, unsigned stub, int on) {
    const int32_t from = animld_rel(call, X4P(target)), to = animld_rel(call, animld_page + stub);
    return on ? view_cas_bytes(call + 1u, (const unsigned char *)&from, (const unsigned char *)&to, 4)
              : view_cas_bytes(call + 1u, (const unsigned char *)&to, (const unsigned char *)&from, 4);
}
/* ---- The pin view: X4's own bytes for other modules (core/gate/view.h) ---- */

/* Site i of the three patched ranges: the reader's entry (5 bytes) and the two calls' displacements (4 each),
 * X4's bytes and ours. 0 when the site is not ours now. */
static int animld_view_site(unsigned i, const unsigned char **at, unsigned char original[5], unsigned char ours[5],
                            unsigned *n) {
    if (i == 0) {
        if (!animld_reader_on) {
            return 0;
        }
        *at = X4P(ANIMLD_READER);
        memcpy(original, animld_head, 5);
        memcpy(ours, animld_patched, 5);
        *n = 5;
        return 1;
    }
    const unsigned call = i == 1 ? ANIMLD_INIT_CALL : ANIMLD_MAKE_CALL;
    const unsigned target = i == 1 ? ANIMLD_PART_SET : ANIMLD_ASSET;
    const unsigned stub = i == 1 ? ANIMLD_INIT_STUB : ANIMLD_MAKE_STUB;
    if (!(i == 1 ? animld_init_on : animld_make_on) || !animld_page) {
        return 0;
    }
    const int32_t from = animld_rel(call, X4P(target)), to = animld_rel(call, animld_page + stub);
    *at = X4P(call) + 1;
    memcpy(original, &from, 4);
    memcpy(ours, &to, 4);
    *n = 4;
    return 1;
}
static int animld_overlaps(const void *source, size_t bytes) {
    if (!*(volatile int *)&animld_installed || !image || !source || !bytes) {
        return 0;
    }
    const unsigned char *p = source;
    for (unsigned i = 0; i < 3; i++) {
        const unsigned char *at;
        unsigned char original[5], ours[5];
        unsigned n;
        if (animld_view_site(i, &at, original, ours, &n) && p < at + n && p + bytes > at) {
            return 1;
        }
    }
    return 0;
}
/* copy holds bytes read at source: X4's bytes put back where a site's bytes are ours. */
static void animld_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!*(volatile int *)&animld_installed || !image || !source || !bytes) {
        return;
    }
    const unsigned char *p = source;
    for (unsigned i = 0; i < 3; i++) {
        const unsigned char *at;
        unsigned char original[5], ours[5];
        unsigned n;
        if (!animld_view_site(i, &at, original, ours, &n) || !(p < at + n && p + bytes > at)) {
            continue;
        }
        const size_t lo = at < p ? (size_t)(p - at) : 0, hi = at + n > p + bytes ? (size_t)(p + bytes - at) : n;
        unsigned char *c = (unsigned char *)copy + (at + lo - p);
        if (!memcmp(c, ours + lo, hi - lo)) {
            memcpy(c, original + lo, hi - lo);
        }
    }
}

/* The stubs and the trampoline on our page, then the reader's entry, the instance init's call and the
 * making's call. On a failure the ones made are put back. */
static int animld_install(void) {
    if (animld_installed) {
        return 1;
    }
    if (!animld_page) {
        animld_page = animld_alloc_page();
    }
    if (!animld_page) {
        animld_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(animld_page, ANIMLD_PAGE, PAGE_READWRITE, &old)) {
        animld_why = "page";
        return 0;
    }
    memset(animld_page, 0xcc, 0x100);
    animld_abs_jump(animld_page + ANIMLD_READER_STUB, (const void *)animld_read);
    memcpy(animld_page + ANIMLD_TRAMPOLINE, animld_head, sizeof(animld_head));
    { /* jmp [rip+0]; dq reader+5 */
        unsigned char *t = animld_page + ANIMLD_TRAMPOLINE + sizeof(animld_head);
        const void *back = X4P(ANIMLD_READER) + sizeof(animld_head);
        t[0] = 0xff;
        t[1] = 0x25;
        memset(t + 2, 0, 4);
        memcpy(t + 6, &back, 8);
    }
    animld_make_stub(animld_page + ANIMLD_MAKE_STUB, (const void *)animld_make);
    animld_abs_jump(animld_page + ANIMLD_INIT_STUB, (const void *)animld_init);
    if (!VirtualProtect(animld_page, ANIMLD_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        animld_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), animld_page, ANIMLD_PAGE);
    animld_installed = 1; /* before the sites: a call that reaches a stub already counts */
    const int32_t rel = animld_rel(ANIMLD_READER, animld_page + ANIMLD_READER_STUB);
    animld_patched[0] = 0xe9;
    memcpy(animld_patched + 1, &rel, 4);
    /* the reader first (its trampoline is ready), then the instance init and the making */
    if (view_cas_bytes(ANIMLD_READER, animld_head, animld_patched, 5)) {
        animld_reader_on = 1;
    }
    if (animld_reader_on && animld_repoint(ANIMLD_INIT_CALL, ANIMLD_PART_SET, ANIMLD_INIT_STUB, 1)) {
        animld_init_on = 1;
    }
    if (animld_init_on && animld_repoint(ANIMLD_MAKE_CALL, ANIMLD_ASSET, ANIMLD_MAKE_STUB, 1)) {
        animld_make_on = 1;
    }
    if (animld_reader_on && animld_init_on && animld_make_on) {
        return 1;
    }
    animld_why = !animld_reader_on ? "entry" : !animld_init_on ? "init_site" : "site";
    if (animld_init_on && animld_repoint(ANIMLD_INIT_CALL, ANIMLD_PART_SET, ANIMLD_INIT_STUB, 0)) {
        animld_init_on = 0;
    }
    if (animld_reader_on && view_cas_bytes(ANIMLD_READER, animld_patched, animld_head, 5)) {
        animld_reader_on = 0;
    }
    animld_installed = animld_reader_on || animld_init_on || animld_make_on;
    return 0;
}
/* At the stop: X4's bytes back, by compare-and-swap. */
static void animld_uninstall(void) {
    if (!animld_installed) {
        return;
    }
    if (animld_make_on && animld_repoint(ANIMLD_MAKE_CALL, ANIMLD_ASSET, ANIMLD_MAKE_STUB, 0)) {
        animld_make_on = 0;
    }
    if (animld_init_on && animld_repoint(ANIMLD_INIT_CALL, ANIMLD_PART_SET, ANIMLD_INIT_STUB, 0)) {
        animld_init_on = 0;
    }
    if (animld_reader_on && view_cas_bytes(ANIMLD_READER, animld_patched, animld_head, 5)) {
        animld_reader_on = 0;
    }
    if (!animld_reader_on && !animld_make_on && !animld_init_on) {
        animld_installed = 0; /* the stubs stay on their page: a thread inside one finishes there */
    } else {
        animld_why = "restore";
    }
}
/* Every gate tick: the entry and both calls still ours and no failure; 0 stops with ANIMLD_STOP_REASON. */
static int animld_check(void) {
    if (!animld_installed) {
        return 1;
    }
    if (InterlockedCompareExchange64(&animld_failures, 0, 0)) {
        return 0;
    }
    unsigned char now[5]; /* raw, as in animld_site_state: the view shows X4's bytes here */
    memcpy(now, X4P(ANIMLD_READER), 5);
    if (memcmp(now, animld_patched, 5)) {
        return animld_fail("entry_lost");
    }
    if (animld_call_state() != 1) {
        return animld_fail("site_lost");
    }
    if (animld_init_state() != 1) {
        return animld_fail("init_site_lost");
    }
    return 1;
}
/* gate.anim_load(mode): before the snapshot load and the first admitted frame, on the UI thread; 1 armed. */
static int animld_arm(int mode) {
    if (animld_installed) {
        return stats.active && animld_mode == mode;
    }
    if ((mode != ANIMLD_OBSERVE && mode != ANIMLD_SYNC) || !stats.active || !boot_mode || boot_phase ||
        stats.issued || GetCurrentThreadId() != ui_thread) {
        animld_why = "late";
        return 0;
    }
    if (!animld_pins()) {
        animld_why = "pins";
        return 0;
    }
    if (animld_call_state() != 0 || animld_init_state() != 0) {
        animld_why = "site";
        return 0;
    }
    animld_failures = animld_rows = animld_foreign = 0;
    animld_makes = animld_make_absent = animld_make_resident = animld_reads = animld_read_absent =
            animld_read_inits = animld_sync_loads = 0;
    animld_sync_unloaded = animld_load_us = animld_load_max_us = animld_invalid = animld_native =
            animld_seen_full = 0;
    animld_inits = animld_init_unloaded = animld_init_loads = animld_loads = animld_waited = 0;
    memset(animld_scopes, 0, sizeof(animld_scopes));
    memset(animld_seen, 0, sizeof(animld_seen));
    animld_mode = mode;
    animld_check_why = "-";
    if (!animld_install()) {
        animld_mode = ANIMLD_OFF;
        return 0;
    }
    return 1;
}

/* ---- Status ---- */

static const char *animld_mode_name(void) {
    return animld_mode == ANIMLD_SYNC ? "sync" : animld_mode == ANIMLD_OBSERVE ? "observe" : "off";
}
/* The ANIM_LOAD row. */
static int animld_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_text(&row, "mode", animld_mode_name());
    status_int(&row, "installed", animld_installed);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "makes", animld_makes);
    status_u64(&row, "make_absent", animld_make_absent);
    status_u64(&row, "make_resident", animld_make_resident);
    status_u64(&row, "reads", animld_reads);
    status_u64(&row, "read_absent", animld_read_absent);
    status_u64(&row, "read_inits", animld_read_inits);
    status_u64(&row, "sync_loads", animld_sync_loads);
    status_u64(&row, "sync_unloaded", animld_sync_unloaded);
    status_u64(&row, "load_us", animld_load_us);
    status_u64(&row, "max_load_us", animld_load_max_us);
    status_u64(&row, "invalid", animld_invalid);
    status_u64(&row, "native", animld_native);
    status_i64(&row, "foreign", animld_foreign);
    status_u64(&row, "loads", animld_loads);
    status_u64(&row, "waited", animld_waited);
    status_key(&row, "scopes");
    status_append_u64(&row, animld_scopes[0]);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_scopes[1]);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_scopes[2]);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_scopes[3]);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_scopes[4]);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_scopes[5]);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_scopes[6]);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_scopes[7]);
    status_i64(&row, "rows", animld_rows);
    status_u64(&row, "seen_full", animld_seen_full);
    status_i64(&row, "failures", animld_failures);
    status_text(&row, "why", animld_why);
    status_text(&row, "check", animld_check_why);
    status_key(&row, "inits");
    status_append_u64(&row, animld_inits);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_init_unloaded);
    status_append_text(&row, "/");
    status_append_u64(&row, animld_init_loads);
    return status_end(&row);
}

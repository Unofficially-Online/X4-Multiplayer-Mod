/* native_gate_anim_load (presentation/render/anim_load.h): an animation set's file on a mock of the engine's asset entry and its
 * synchronous load (queued with 0x21 under its lock, the loader's semaphore waited for). The reader (0x1165340's mock marks
 * the set loaded when the file is resident) and the making (GetAssetIntern's mock answers the entry): 'observe' leaves the
 * file to the loader thread and writes rows, 'sync' loads it first on the simulation's thread in admitted frames and in the
 * boot frames after X4's own loading, never on another thread, never while X4 loads itself. Rows (first read, the read that
 * loaded, makings) with the set's name and scope, status, the timeout and the unreadable entry fail closed, the stubs'
 * bytes. Native image: pins, the making's call and its arguments, the reader's head and its call, the set's offsets. */
#define TEST_AL_KEY 0x0000000700000321ULL
static __attribute__((aligned(16))) unsigned char test_al_entry[SORDER_ENTRY_SIZE];
static unsigned char *test_al_manager;
static uint64_t test_al_limits[16];
static CRITICAL_SECTION test_al_lock;
static HANDLE test_al_done, test_al_thread;
static unsigned test_al_queue_calls, test_al_delay, test_al_reads, test_al_asks;
static uint64_t test_al_queued;
static sorder_loader test_al_loader_value;
static sorder_loader test_al_loader(void) {
    return test_al_loader_value;
}
static unsigned test_al_scope_value;
static unsigned test_al_scope(void) {
    return test_al_scope_value;
}
static void *test_al_frames[4];
static USHORT test_al_capture(void **frames, unsigned capacity) {
    USHORT n = 0;
    for (; n < 4 && n < capacity; n++) {
        frames[n] = test_al_frames[n];
    }
    return n;
}
static DWORD WINAPI test_al_loader_thread(LPVOID unused) {
    (void)unused;
    Sleep(test_al_delay);
    void *asset = (void *)(uintptr_t)0x7a7a0;
    memcpy(test_al_entry, &asset, 8);
    ReleaseSemaphore(test_al_done, 1, NULL);
    return 0;
}
static uint8_t test_al_queue(void *manager, const uint64_t *key, uint32_t flags) {
    assert(manager == test_al_manager && flags == SORDER_SYNC_FLAGS);
    assert((DWORD)(uintptr_t)test_al_lock.OwningThread ==
           GetCurrentThreadId()); /* queued under the engine's lock */
    ++test_al_queue_calls;
    test_al_queued = *key;
    if (test_al_delay == UINT32_MAX) {
        return 1; /* never finishes */
    }
    test_al_thread = CreateThread(NULL, 0, test_al_loader_thread, NULL, 0, NULL);
    assert(test_al_thread);
    return 1;
}
static void test_al_join(void) {
    if (test_al_thread) {
        WaitForSingleObject(test_al_thread, 1000);
        CloseHandle(test_al_thread);
        test_al_thread = NULL;
    }
}
static void test_al_resident(int on) {
    void *a = on ? (void *)(uintptr_t)0x7000 : NULL;
    memcpy(test_al_entry, &a, 8);
}
/* 0x1165340 as X4 runs it: the set loaded once the file is resident (GetAssetIntern's answer), else nothing. */
static int test_al_reader(void *timeline) {
    unsigned char *set = NULL;
    memcpy(&set, (unsigned char *)timeline + 0x48, 8);
    void *asset = NULL;
    memcpy(&asset, test_al_entry, 8);
    ++test_al_reads;
    if (asset) {
        set[0x130] = 1;
    }
    return asset ? 1 : 0;
}
/* GetAssetIntern (mgr, key, 0, 1) during play: the resident asset or NULL (the file queued). */
static void *test_al_asset(void *manager, uint64_t key, uint64_t a3, uint64_t a4) {
    assert(manager == (void *)(uintptr_t)0x4d4d0 && key == TEST_AL_KEY && a3 == 0 && a4 == 1);
    ++test_al_asks;
    void *asset = NULL;
    memcpy(&asset, test_al_entry, 8);
    return asset;
}
static __attribute__((aligned(16))) unsigned char test_al_set[0x160], test_al_timeline[0x90];
static void test_al_make_set(const char *name) {
    memset(test_al_set, 0, sizeof(test_al_set));
    const uint64_t size = strlen(name), capacity = 15;
    assert(size <= 15);
    memcpy(test_al_set + 8, name, size);
    memcpy(test_al_set + 0x18, &size, 8);
    memcpy(test_al_set + 0x20, &capacity, 8);
    const uint64_t key = TEST_AL_KEY;
    memcpy(test_al_set + 0x134, &key, 8);
    memset(test_al_timeline, 0, sizeof(test_al_timeline));
    unsigned char *set = test_al_set;
    memcpy(test_al_timeline + 0x48, &set, 8);
}
static void test_al_reset(int mode) {
    animld_installed = 1;
    animld_mode = mode;
    animld_failures = animld_rows = animld_foreign = 0;
    animld_check_why = "-";
    animld_makes = animld_make_absent = animld_make_resident = animld_reads = animld_read_absent =
            animld_read_inits = animld_sync_loads = 0;
    animld_sync_unloaded = animld_load_us = animld_load_max_us = animld_invalid = animld_native =
            animld_seen_full = 0;
    animld_inits = animld_init_unloaded = animld_init_loads = animld_loads = animld_waited = 0;
    memset(animld_scopes, 0, sizeof(animld_scopes));
    memset(animld_seen, 0, sizeof(animld_seen));
    test_al_queue_calls = test_al_reads = test_al_asks = 0;
    test_al_delay = 0;
    test_al_resident(0);
}
/* 0x880d10: the template part's set. */
static void *test_al_part_arg;
static void *test_al_part(void *part) {
    test_al_part_arg = part;
    return test_al_set;
}
static DWORD WINAPI test_al_foreign_init(LPVOID unused) {
    (void)unused;
    animld_init_with(test_al_part, test_al_reader, (void *)(uintptr_t)0x9090);
    return 0;
}
static DWORD WINAPI test_al_foreign_read(LPVOID unused) {
    (void)unused;
    animld_read_with(test_al_reader, test_al_timeline);
    return 0;
}
/* The bank writer's threads: they have all seen one unloaded set and go in; X4's load holds each until another is in
 * with it, test_al_hold ms at most. */
static volatile LONG test_al_in, test_al_most, test_al_went, test_al_ready;
static int test_al_hold;
static HANDLE test_al_go;
static int test_al_slow_reader(void *timeline) {
    unsigned char *set = NULL;
    memcpy(&set, (unsigned char *)timeline + 0x48, 8);
    InterlockedIncrement(&test_al_in);
    InterlockedIncrement(&test_al_went);
    for (int ms = 0; ms < test_al_hold && test_al_in < 2 && test_al_most < 2; ms += 10) {
        Sleep(10);
    }
    if (test_al_in > test_al_most) {
        test_al_most = test_al_in;
    }
    set[0x130] = 1;
    InterlockedDecrement(&test_al_in);
    return 1;
}
static DWORD WINAPI test_al_walker(LPVOID bare) {
    InterlockedIncrement(&test_al_ready);
    WaitForSingleObject(test_al_go, 5000);
    if (bare) {
        test_al_slow_reader(test_al_timeline);
    } else {
        animld_read_with(test_al_slow_reader, test_al_timeline);
    }
    return 0;
}
/* Four walkers at one unloaded set. bare: X4's load as it is, without the gate. */
static void test_al_walkers(int bare) {
    HANDLE t[4];
    test_al_make_set("turret_anim");
    test_al_in = test_al_most = test_al_went = test_al_ready = 0;
    test_al_hold = bare ? 5000 : 50;
    test_al_go = CreateEventW(NULL, TRUE, FALSE, NULL);
    assert(test_al_go);
    for (int i = 0; i < 4; i++) {
        t[i] = CreateThread(NULL, 0, test_al_walker, bare ? test_al_go : NULL, 0, NULL);
        assert(t[i]);
    }
    while (test_al_ready < 4) {
        Sleep(1);
    }
    SetEvent(test_al_go);
    assert(WaitForMultipleObjects(4, t, TRUE, 10000) == WAIT_OBJECT_0);
    for (int i = 0; i < 4; i++) {
        CloseHandle(t[i]);
    }
    CloseHandle(test_al_go);
}
static void test_al_one_at_a_time(void) {
    char text[1024];
    test_al_reset(ANIMLD_SYNC);
    test_al_walkers(1);
    assert(test_al_most > 1 && test_al_went == 4); /* the fault: several rebuild one set at once */
    test_al_walkers(0);
    assert(test_al_most == 1 && test_al_went == 1 && animld_loads == 1 && animld_waited == 3 &&
           test_al_set[0x130] == 1);
    assert(animld_status(text, sizeof(text)) > 0 && strstr(text, " loads=1 waited=3 "));
}
static void test_anim_load(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    const int saved_installed = animld_installed, saved_mode = animld_mode;
    unsigned char *saved_image = image;
    static unsigned char fake_image[0x10];
    image = fake_image; /* frames outside the fake image are not written */
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    stats.issued = 1920;
    InitializeCriticalSection(&test_al_lock);
    test_al_done = CreateSemaphoreW(NULL, 0, 1, NULL);
    assert(test_al_done);
    test_al_manager = VirtualAlloc(NULL, 0x110000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(test_al_manager);
    memset(test_al_limits, 0, sizeof(test_al_limits));
    test_al_limits[7] = 0x100000;
    const uintptr_t table7 = (uintptr_t)test_al_entry - 0x321u * SORDER_ENTRY_SIZE;
    memcpy(test_al_manager + (SORDER_ENTRY_TABLE + 7u) * 24u, &table7, 8);
    test_al_loader_value = (sorder_loader){test_al_queue, test_al_manager, &test_al_lock, test_al_done,
                                           (const unsigned char *)test_al_limits, NULL};
    animld_loader_test = test_al_loader;
    animld_scope_test = test_al_scope;
    animld_capture_test = test_al_capture;
    test_al_scope_value = VIEW_UI_NONE;
    const unsigned saved_wait = animld_wait_ms;
    animld_wait_ms = 1000;
    char text[400];

    /* 'observe': the file not resident, the reader leaves the set unloaded (X4 queued the file); one row for the first read,
     * none for the next, one for the read that finds the file the loader thread finished, as on a client whose render asked
     * first. Nothing is queued by the gate. */
    test_al_reset(ANIMLD_OBSERVE);
    test_al_make_set("turret_anim");
    assert(animld_read_with(test_al_reader, test_al_timeline) == 0 && test_al_set[0x130] == 0 &&
           test_al_queue_calls == 0);
    assert(animld_rows == 1 && animld_row_text(0, text, sizeof(text)) > 0);
    assert(strstr(
            text,
            "tick=1920 kind=e thread=m scope=0 boot=3 before=a loaded=0 after=0 owner=0000000000000000 name=turret_anim"));
    assert(animld_read_with(test_al_reader, test_al_timeline) == 0 && animld_rows == 1 &&
           animld_read_absent == 2);
    test_al_resident(1);
    stats.issued = 1925;
    test_al_scope_value = VIEW_UI_RENDER;
    assert(animld_read_with(test_al_reader, test_al_timeline) == 1 && test_al_set[0x130] == 1 &&
           animld_rows == 2 && animld_read_inits == 1);
    assert(animld_row_text(1, text, sizeof(text)) > 0 &&
           strstr(text, "tick=1925 kind=l thread=m scope=4 boot=3 before=r loaded=0 after=1 "));
    assert(animld_scopes[0] == 1 && animld_scopes[VIEW_UI_RENDER] == 1);
    /* Under a cache build (a BuildCache frame on the stack) the scope reads 7. */
    test_al_scope_value = VIEW_UI_NONE;
    test_al_frames[0] = fake_image + 0x10;
    test_al_frames[1] = (void *)((uintptr_t)0x10000000u + ANIML_CACHE_LO + 0x10);
    {
        unsigned char *prior = pnat_base;
        pnat_base = (unsigned char *)(uintptr_t)0x10000000u;
        test_al_make_set("bay_door");
        test_al_resident(0);
        animld_seen[0] = NULL;
        memset(animld_seen, 0, sizeof(animld_seen));
        assert(animld_read_with(test_al_reader, test_al_timeline) == 0 && animld_rows == 3 &&
               animld_row_text(2, text, sizeof(text)) > 0);
        assert(strstr(text, "kind=e thread=m scope=7 ") && strstr(text, "name=bay_door"));
        pnat_base = prior;
    }
    test_al_frames[0] = test_al_frames[1] = NULL;

    /* 'sync': the file is loaded through the engine's synchronous load before the reader runs, so the first read loads the
     * set, whoever reads first; the loader's key is the set's. */
    test_al_reset(ANIMLD_SYNC);
    test_al_make_set("turret_anim");
    stats.issued = 1920;
    test_al_delay = 5;
    assert(animld_read_with(test_al_reader, test_al_timeline) == 1);
    test_al_join();
    assert(test_al_queue_calls == 1 && test_al_queued == TEST_AL_KEY && test_al_set[0x130] == 1 &&
           animld_sync_loads == 1 && animld_read_inits == 1);
    assert(animld_rows == 1 && animld_row_text(0, text, sizeof(text)) > 0 &&
           strstr(text, "kind=l thread=m scope=0 boot=3 before=a loaded=1 after=1 "));
    /* Resident already: nothing queued. */
    test_al_make_set("turret_anim");
    test_al_resident(1);
    assert(animld_read_with(test_al_reader, test_al_timeline) == 1 && test_al_queue_calls == 1);
    /* Another thread passes through (counted), never loads. */
    test_al_make_set("turret_anim");
    test_al_resident(0);
    {
        HANDLE t = CreateThread(NULL, 0, test_al_foreign_read, NULL, 0, NULL);
        assert(t);
        WaitForSingleObject(t, 2000);
        CloseHandle(t);
    }
    assert(animld_foreign == 1 && test_al_queue_calls == 1 && test_al_set[0x130] == 0);
    /* But at a late join's admission, on X4's main thread, it does; its row says so. */
    ui_thread = GetCurrentThreadId() + 1;
    join_ids_admit_load = 1;
    assert(animld_read_with(test_al_reader, test_al_timeline) == 1);
    test_al_join();
    join_ids_admit_load = 0;
    ui_thread = GetCurrentThreadId();
    assert(animld_foreign == 1 && test_al_queue_calls == 2);
    assert(animld_row_text((uint64_t)animld_rows - 1u, text, sizeof(text)) > 0 &&
           strstr(text, " thread=a ") && strstr(text, " loaded=1 after=1 "));
    test_al_queue_calls = 1;
    test_al_make_set("turret_anim");
    test_al_resident(0);
    /* Boot frames: while X4 loads itself (the manager's loading flag) the original runs alone; after it, the gate loads. */
    boot_phase = 2;
    test_al_manager[SORDER_LOADING] = 1;
    assert(animld_read_with(test_al_reader, test_al_timeline) == 0 && test_al_queue_calls == 1);
    test_al_manager[SORDER_LOADING] = 0;
    assert(animld_read_with(test_al_reader, test_al_timeline) == 1);
    test_al_join();
    assert(test_al_queue_calls == 2 && test_al_set[0x130] == 1);
    boot_phase = 1;
    test_al_make_set("turret_anim");
    test_al_resident(0);
    assert(animld_read_with(test_al_reader, test_al_timeline) == 0 && test_al_queue_calls == 2);
    boot_phase = 3;
    /* The making: the file loaded before X4's GetAssetIntern, which then finds it (the set made loaded); a row with the
     * set's name. The making's own fourth argument (1) is passed on, the set travels in the stub's r9. */
    test_al_reset(ANIMLD_SYNC);
    test_al_make_set("katana_bay");
    assert(animld_make_with(test_al_asset, (void *)(uintptr_t)0x4d4d0, TEST_AL_KEY, 0, test_al_set) != NULL);
    test_al_join();
    assert(test_al_asks == 1 && test_al_queue_calls == 1 && animld_makes == 1 && animld_make_resident == 1 &&
           animld_make_absent == 0);
    assert(animld_rows == 1 && animld_row_text(0, text, sizeof(text)) > 0 &&
           strstr(text,
                  "kind=c thread=m scope=0 boot=3 before=a loaded=1 after=1 owner=0000000000000000 name=katana_bay"));
    /* The made set's first read is not a first row again. */
    test_al_resident(1);
    test_al_set[0x130] = 1;
    animld_read_with(test_al_reader, test_al_timeline);
    assert(animld_rows == 1);
    /* 'observe' making: the file left to the loader thread, the set made without it. */
    test_al_reset(ANIMLD_OBSERVE);
    test_al_make_set("katana_bay");
    assert(animld_make_with(test_al_asset, (void *)(uintptr_t)0x4d4d0, TEST_AL_KEY, 0, test_al_set) == NULL &&
           test_al_queue_calls == 0 && animld_make_absent == 1);
    /* The instance init (InitPartAnimations' call of the part's set): 'sync' loads a set that is not loaded before X4 builds
     * the animated value from it, through the reader with a stand-in timeline; one row kind=i, the reader's own rows not. */
    test_al_reset(ANIMLD_SYNC);
    test_al_make_set("turret_anim");
    assert(animld_init_with(test_al_part, test_al_reader, (void *)(uintptr_t)0x9090) == test_al_set);
    test_al_join();
    assert(test_al_part_arg == (void *)(uintptr_t)0x9090 && test_al_queue_calls == 1 &&
           test_al_set[0x130] == 1 && test_al_reads == 1);
    assert(animld_inits == 1 && animld_init_unloaded == 1 && animld_init_loads == 1 && animld_rows == 1 &&
           animld_row_text(0, text, sizeof(text)) > 0);
    assert(strstr(
            text,
            "kind=i thread=m scope=0 boot=3 before=a loaded=1 after=1 owner=0000000000000000 name=turret_anim"));
    /* A loaded set: nothing to do, no row. */
    assert(animld_init_with(test_al_part, test_al_reader, (void *)(uintptr_t)0x9090) == test_al_set &&
           animld_inits == 2 && animld_init_unloaded == 1 && animld_rows == 1);
    /* 'observe': the row only, the set stays as X4 has it. */
    test_al_reset(ANIMLD_OBSERVE);
    test_al_make_set("turret_anim");
    assert(animld_init_with(test_al_part, test_al_reader, (void *)(uintptr_t)0x9090) == test_al_set &&
           test_al_queue_calls == 0 && test_al_reads == 0);
    assert(test_al_set[0x130] == 0 && animld_rows == 1 && animld_row_text(0, text, sizeof(text)) > 0 &&
           strstr(text, "kind=i thread=m scope=0 boot=3 before=a loaded=0 after=0 "));
    /* Another thread: passed through, not counted as an init. */
    test_al_reset(ANIMLD_SYNC);
    test_al_make_set("turret_anim");
    {
        HANDLE t = CreateThread(NULL, 0, test_al_foreign_init, NULL, 0, NULL);
        assert(t);
        WaitForSingleObject(t, 2000);
        CloseHandle(t);
    }
    assert(animld_inits == 0 && test_al_queue_calls == 0 && test_al_set[0x130] == 0);
    /* Fail closed: a load that never ends stops the gate at the tick check (sync_timeout); an unreadable entry too. */
    test_al_reset(ANIMLD_SYNC);
    test_al_make_set("turret_anim");
    test_al_delay = UINT32_MAX;
    animld_wait_ms = 20;
    animld_read_with(test_al_reader, test_al_timeline);
    assert(animld_failures == 1 && !strcmp(animld_check_why, "sync_timeout") && !animld_check());
    {
        DWORD w = WaitForSingleObject(test_al_done, 0);
        (void)w;
    }
    test_al_reset(ANIMLD_SYNC);
    test_al_make_set("turret_anim");
    animld_wait_ms = 1000;
    {
        uintptr_t bad = (uintptr_t)0x10;
        memcpy(test_al_manager + (SORDER_ENTRY_TABLE + 7u) * 24u, &bad, 8);
        animld_read_with(test_al_reader, test_al_timeline);
        assert(animld_failures == 1 && !strcmp(animld_check_why, "asset_entry"));
        memcpy(test_al_manager + (SORDER_ENTRY_TABLE + 7u) * 24u, &table7, 8);
    }
    /* A key the manager rejects passes as X4's own path (invalid). */
    test_al_reset(ANIMLD_SYNC);
    test_al_make_set("turret_anim");
    {
        uint64_t bad = 0x0000001000000001ULL;
        memcpy(test_al_set + 0x134, &bad, 8);
    }
    assert(animld_read_with(test_al_reader, test_al_timeline) == 0 && animld_invalid == 1 &&
           test_al_queue_calls == 0 && !animld_failures);
    /* A timeline without a set passes through. */
    test_al_reset(ANIMLD_SYNC);
    memset(test_al_timeline, 0, sizeof(test_al_timeline));
    assert(animld_read_with(test_al_reader, test_al_timeline) == 0 && animld_native == 1);
    /* Rows are written in admitted frames on the simulation's thread only. */
    test_al_reset(ANIMLD_OBSERVE);
    test_al_make_set("turret_anim");
    boot_phase = 2;
    animld_read_with(test_al_reader, test_al_timeline);
    assert(animld_rows == 0);
    boot_phase = 3;
    /* Status. */
    assert(animld_status(text, sizeof(text)) > 0 && strstr(text, "mode=observe installed=1 ") &&
           strstr(text, " reads=1 read_absent=1 "));

    /* The stubs: the reader's mov rax,handler; jmp rax; the making's mov r9,rdi first. */
    {
        unsigned char stub[32];
        void *handler = (void *)0x1122334455667788ull;
        animld_make_stub(stub, handler);
        assert(stub[0] == 0x49 && stub[1] == 0x89 && stub[2] == 0xf9 && stub[3] == 0x48 && stub[4] == 0xb8 &&
               !memcmp(stub + 5, &handler, 8) && stub[13] == 0xff && stub[14] == 0xe0);
        animld_abs_jump(stub, handler);
        assert(stub[0] == 0x48 && stub[1] == 0xb8 && !memcmp(stub + 2, &handler, 8) && stub[10] == 0xff &&
               stub[11] == 0xe0);
    }
    /* Refusals: late (after the first admitted frame), a mode that is neither. */
    test_al_reset(ANIMLD_OFF);
    animld_installed = 0;
    stats.issued = 5;
    boot_phase = 0;
    assert(!animld_arm(ANIMLD_SYNC) && !strcmp(animld_why, "late"));
    stats.issued = 0;
    assert(!animld_arm(ANIMLD_OFF) && !strcmp(animld_why, "late"));
    animld_why = "-";

    test_al_one_at_a_time();
    animld_loader_test = NULL;
    animld_scope_test = NULL;
    animld_capture_test = NULL;
    animld_wait_ms = saved_wait;
    VirtualFree(test_al_manager, 0, MEM_RELEASE);
    CloseHandle(test_al_done);
    DeleteCriticalSection(&test_al_lock);
    animld_installed = saved_installed;
    animld_mode = saved_mode;
    animld_failures = animld_rows = animld_foreign = 0;
    memset(animld_seen, 0, sizeof(animld_seen));
    image = saved_image;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("animation load: observe leaves the file to the loader, sync loads it first on the simulation's thread; one first reader at a time; rows, fail-closed PASS\n");
}
static void test_anim_load_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    assert(animld_pins() && animld_call_state() == 0 && animld_init_state() == 0);
    /* The instance init: mov rcx,r8 (the template part); call 0x880d10; the set kept in r15 and tested; 0x880d10 makes it at
     * the part's first instance (call 0x1161fe0 at 0x880d83) and caches it in the part's +0x1f0. */
    assert(!memcmp(X4P(0x75513d), "\x49\x8b\xc8", 3) && X4P(ANIMLD_INIT_CALL)[0] == 0xe8 &&
           !memcmp(X4P(0x75514a), "\x4c\x8b\xf8\x48\x85\xc0", 6));
    {
        int32_t d;
        memcpy(&d, X4P(0x880d84), 4);
        assert(X4REL(0x880d88u, d) == ANIMLD_MAKE);
    }
    /* The making: the key stored in the set (mov [rdi+0x134],rdx), then GetAssetIntern(*0x391bd78, key, 0, 1): mov ebp,1;
     * mov r9d,ebp; xor r8d,r8d; mov rcx,[manager]; call; the loaded flag from al (mov [rdi+0x130],al) after either build. */
    assert(!memcmp(X4P(0x116208e), "\x48\x89\x97\x34\x01\x00\x00", 7));
    assert(!memcmp(X4P(0x1162095), "\xbd\x01\x00\x00\x00\x44\x8b\xcd\x45\x33\xc0\x48\x8b\x0d", 14));
    {
        int32_t d;
        memcpy(&d, X4P(0x11620a3), 4);
        assert(X4REL(0x11620a7u, d) == SORDER_ASSET_MANAGER);
    }
    assert(X4P(ANIMLD_MAKE_CALL)[0] == 0xe8);
    assert(!memcmp(X4P(0x11620f0), "\x88\x87\x30\x01\x00\x00", 6));
    /* The reader: its first instruction (mov [rsp+0x10],rbx), the set from [rcx+0x48], GetAssetIntern for its +0x134 (call at
     * 0x116536c), the flag +0x130 set after ReconstructAnimationPaths 0x1163e40. */
    assert(!memcmp(X4P(ANIMLD_READER), animld_head, 5) && !memcmp(X4P(0x116534f), "\x48\x8b\x79\x48", 4));
    assert(!memcmp(X4P(0x116535e), "\x48\x8b\x97\x34\x01\x00\x00", 7));
    {
        int32_t d;
        memcpy(&d, X4P(0x116536d), 4);
        assert(X4REL(0x1165371u, d) == ANIMLD_ASSET);
    }
    {
        int32_t d;
        memcpy(&d, X4P(0x11653aa), 4);
        assert(X4REL(0x11653aeu, d) == 0x1163e40u);
    }
    assert(!memcmp(X4P(0x11653ae), "\xc6\x87\x30\x01\x00\x00\x01", 7));
    X4P(ANIMLD_READER)[0] ^= 1;
    assert(!animld_pins());
    X4P(ANIMLD_READER)[0] ^= 1;
    X4P(ANIMLD_MAKE + 0x40)[0] ^= 1;
    assert(!animld_pins());
    X4P(ANIMLD_MAKE + 0x40)[0] ^= 1;
    X4P(0x14bab90 + 0x10)[0] ^= 1;
    assert(!animld_pins());
    X4P(0x14bab90 + 0x10)[0] ^= 1;
    X4P(ANIMLD_INIT_FN + 0x80)[0] ^= 1;
    assert(!animld_pins());
    X4P(ANIMLD_INIT_FN + 0x80)[0] ^= 1;
    assert(animld_pins());
    /* Refused on the plain image when the making's call is not X4's. */
    {
        int32_t d;
        memcpy(&d, X4P(ANIMLD_MAKE_CALL) + 1, 4);
        int32_t other = d + 16;
        memcpy(X4P(ANIMLD_MAKE_CALL) + 1, &other, 4);
        assert(animld_call_state() == -1);
        memcpy(X4P(ANIMLD_MAKE_CALL) + 1, &d, 4);
        assert(animld_call_state() == 0);
    }
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("animation load native sites, pins, the making's call and the reader's head verified");
}

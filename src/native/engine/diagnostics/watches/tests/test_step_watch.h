/* diagnostics/watches/step_watch.h: synthetic. Two threads blocked in a wait stand for X4's main and UI
 * threads; the test polls the watch itself (swatch_poll) with the main thread's stretch set back in time,
 * then arms the real watch thread. */
static HANDLE test_swatch_release;
/* ready: the event it sets when it runs, or none. */
static DWORD WINAPI test_swatch_blocked(LPVOID ready) {
    if (ready) {
        SetEvent(ready);
    }
    WaitForSingleObject(test_swatch_release, INFINITE);
    return 0;
}
/* The stand-in asset loader: says it is about to wait (the event it is given), then waits like the others. */
static DWORD WINAPI test_swatch_loader(LPVOID ready) {
    SetEvent(ready);
    WaitForSingleObject(test_swatch_release, INFINITE);
    return 0;
}
/* A thread's kernel + user time (100 ns units, the units the watch reads). */
static void test_swatch_times(HANDLE thread, uint64_t *kernel, uint64_t *user) {
    FILETIME c, e, k, u;
    assert(GetThreadTimes(thread, &c, &e, &k, &u));
    *kernel = ((uint64_t)k.dwHighDateTime << 32) | k.dwLowDateTime;
    *user = ((uint64_t)u.dwHighDateTime << 32) | u.dwLowDateTime;
}
/* A thread that runs has come to its wait: its times stand still. */
static void test_swatch_settle(HANDLE thread) {
    for (unsigned settle = 0; settle < 200; settle++) {
        uint64_t k0, u0, k1, u1;
        test_swatch_times(thread, &k0, &u0);
        Sleep(50);
        test_swatch_times(thread, &k1, &u1);
        if (k1 == k0 && u1 == u0) {
            return;
        }
    }
    assert(!"a thread that waits has no end of work");
}
static volatile LONG test_swatch_spinning;
static DWORD WINAPI test_swatch_spin(LPVOID unused) {
    (void)unused;
    volatile uint64_t x = 0;
    while (InterlockedCompareExchange(&test_swatch_spinning, 0, 0)) {
        x += 1;
    }
    return (DWORD)x;
}
/* The step's thread while hooks go in: it halts every other thread and lets them go, again and again. */
static volatile LONG test_swatch_halts;
static DWORD WINAPI test_swatch_halting(LPVOID ready) {
    SetEvent(ready);
    while (InterlockedCompareExchange(&test_swatch_halts, 0, 0) < 400) {
        assert(pmath_freeze());
        pmath_thaw();
        for (volatile unsigned i = 0; i < 2000; i++) { /* a moment without the lock: the watch gets its look, too */
        }
        InterlockedIncrement(&test_swatch_halts);
    }
    return 0;
}
/* Another thread has the lock of the halting: until it is told, or for a minute. */
static DWORD WINAPI test_swatch_locked(LPVOID events) {
    HANDLE *e = events; /* has it, may go */
    cprot_enter();
    SetEvent(e[0]);
    WaitForSingleObject(e[1], 60000);
    cprot_leave();
    return 0;
}
typedef HRESULT(WINAPI *test_swatch_describe_fn)(HANDLE, PCWSTR);
static test_swatch_describe_fn test_swatch_describe(void) {
    return (test_swatch_describe_fn)(void *)GetProcAddress(GetModuleHandleW(L"kernel32.dll"),
                                                           "SetThreadDescription");
}
static int test_swatch_seen_since;
static LONG test_swatch_seen_where;
static void test_swatch_original(void *frame, unsigned char loading) {
    (void)frame;
    test_swatch_seen_since = InterlockedCompareExchange64(&swatch_since, 0, 0) != 0 && loading == 1;
    test_swatch_seen_where = InterlockedCompareExchange(&swatch_where, 0, 0);
}
static void test_swatch_read(const char *path, char *out, size_t capacity) {
    FILE *f = fopen(path, "rb");
    size_t got = f ? fread(out, 1, capacity - 1, f) : 0;
    if (f) {
        fclose(f);
    }
    out[got] = 0;
}
static unsigned test_swatch_count(const char *text, const char *what) {
    unsigned n = 0;
    for (const char *c = text; (c = strstr(c, what)); c++) {
        ++n;
    }
    return n;
}
/* The threshold here: far above any stall of a busy PC, so a poll that must not sample cannot be late enough
 * to. Twice the threshold is reached by halving it. */
#define TEST_SWATCH_MS 60000u
/* The stretch began ms ago. */
static void test_swatch_back(unsigned ms) {
    LARGE_INTEGER now, f;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&f);
    InterlockedExchange(&swatch_where, SWATCH_FRAME);
    InterlockedExchange(&swatch_loading, 0);
    InterlockedExchange64(&swatch_since, now.QuadPart - (LONGLONG)ms * f.QuadPart / 1000);
    swatch_stand_of = swatch_since; /* the stand's row has its own part below */
}
static void test_swatch_reset(void) {
    swatch_open = 0;
    swatch_open_samples = 0;
    swatch_have_base = 0;
    swatch_was_active = 0;
    swatch_hangs = swatch_logged = swatch_lines = swatch_longest_ms = swatch_samples = swatch_failed =
            swatch_faults = swatch_polls = 0;
    swatch_thread_lines = swatch_thread_takes = 0;
    swatch_tlast_set = 0;
    swatch_tbase_since = 0;
    memset(&swatch_relay_now, 0, sizeof(swatch_relay_now));
    InterlockedExchange64(&swatch_since, 0);
}
/* The watch's last poll was ms ago; a poll now. */
static void test_swatch_later(unsigned ms) {
    LARGE_INTEGER f;
    QueryPerformanceFrequency(&f);
    swatch_relay_now.last -= (LONGLONG)ms * f.QuadPart / 1000;
    swatch_poll();
}
/* The note's first STEP_HANG_RELAY row. */
static void test_swatch_relay_row(const char *text, unsigned long long *tick, unsigned long long *ms,
                                  unsigned long long *gap) {
    const char *row = strstr(text, "STEP_HANG_RELAY tick=");
    assert(row);
    assert(sscanf(row, "STEP_HANG_RELAY tick=%llu ms=%llu watch_gap_ms=%llu at=20", tick, ms, gap) == 3);
}
static void test_step_watch(void) {
    char dir[MAX_PATH], note[MAX_PATH];
    static char text[65536];
    DWORD got = GetTempPathA(MAX_PATH, dir);
    assert(got && got < MAX_PATH - 40);
    snprintf(note, sizeof(note), "%sx4lan-stepwatch-test-%lu.txt", dir, (unsigned long)GetCurrentProcessId());
    DeleteFileA(note);
    WCHAR saved_paths[2][MAX_PATH];
    memcpy(saved_paths, crash_note_path, sizeof(saved_paths));
    assert(MultiByteToWideChar(CP_UTF8, 0, note, -1, crash_note_path[0], MAX_PATH));
    crash_note_path[1][0] = 0;
    const uint64_t saved_issued = stats.issued;
    const uint32_t saved_active = stats.active;
    const DWORD saved_main = main_thread, saved_ui = ui_thread;
    const int saved_boot = boot_mode, saved_phase = boot_phase;
    test_swatch_release = CreateEventW(NULL, TRUE, FALSE, NULL);
    assert(test_swatch_release);
    DWORD main_id = 0, ui_id = 0;
    HANDLE main_h = CreateThread(NULL, 0, test_swatch_blocked, NULL, 0, &main_id),
           ui_h = CreateThread(NULL, 0, test_swatch_blocked, NULL, 0, &ui_id);
    assert(main_h && ui_h);
    Sleep(50);
    HMODULE kernel = GetModuleHandleW(L"kernel32.dll");
    swatch_memory = (swatch_memory_fn)(void *)GetProcAddress(kernel, "K32GetProcessMemoryInfo");
    swatch_query = (swatch_query_fn)(void *)GetProcAddress(GetModuleHandleW(L"ntdll.dll"),
                                                           "NtQueryInformationThread");
    swatch_system = (swatch_system_fn)(void *)GetProcAddress(GetModuleHandleW(L"ntdll.dll"),
                                                             "NtQuerySystemInformation");
    assert(swatch_memory && swatch_query && swatch_system);
    test_swatch_reset();
    swatch_threshold_ms = TEST_SWATCH_MS;
    main_thread = main_id;
    ui_thread = ui_id;
    boot_mode = 0;
    boot_phase = 3;
    stats.issued = 8161;
    /* The marks: X4's frame has the main thread while the original runs, the gate has it again after. */
    test_swatch_seen_since = 0;
    gate_original_once(test_swatch_original, NULL, 1);
    assert(test_swatch_seen_since && test_swatch_seen_where == SWATCH_FRAME &&
           InterlockedCompareExchange64(&swatch_since, 0, 0) &&
           InterlockedCompareExchange(&swatch_where, 0, 0) == SWATCH_GATE);
    swatch_wait();
    assert(!InterlockedCompareExchange64(&swatch_since, 0, 0));
    swatch_waited();
    assert(InterlockedCompareExchange64(&swatch_since, 0, 0) &&
           InterlockedCompareExchange(&swatch_where, 0, 0) == SWATCH_GATE && swatch_loading == 1);
    /* Gate not active (or before the first step, or a joiner's boot): nothing, however long X4 holds the
     * thread. */
    stats.active = 0;
    test_swatch_back(2 * TEST_SWATCH_MS);
    swatch_poll();
    assert(!swatch_open && !swatch_hangs);
    stats.active = 1;
    stats.issued = 0;
    swatch_poll();
    assert(!swatch_open && !swatch_hangs);
    stats.issued = 8161;
    boot_mode = 1;
    boot_phase = 1;
    swatch_poll();
    assert(!swatch_open && !swatch_hangs);
    boot_mode = 0;
    boot_phase = 3;
    /* The gate's own code (its relay wait) is never a hang; a young stretch is none either. Both take the
     * base. */
    InterlockedExchange64(&swatch_since, 0);
    swatch_poll();
    assert(!swatch_open && swatch_have_base && swatch_module_count > 2);
    test_swatch_back(10);
    swatch_poll();
    assert(!swatch_open && !swatch_hangs);
    /* The stand-in asset loader starts now and sits in its wait before sample 1, so sample 1's base holds
     * its start-up (a loaded PC can charge that a clock tick of CPU): from then on it has none (+0), and
     * sample 2 takes it as the loader, never as a busy thread. It is named and found after sample 1. */
    HANDLE asset_h = NULL;
    DWORD asset_id = 0;
    HANDLE loader_ready = CreateEventW(NULL, TRUE, FALSE, NULL);
    assert(loader_ready);
    asset_h = CreateThread(NULL, 0, test_swatch_loader, loader_ready, 0, &asset_id);
    assert(asset_h && WaitForSingleObject(loader_ready, 30000) == WAIT_OBJECT_0);
    /* So does the one that stands for X4's file thread, which the asset loader sleeps for. */
    DWORD file_id = 0;
    assert(ResetEvent(loader_ready));
    HANDLE file_h = CreateThread(NULL, 0, test_swatch_loader, loader_ready, 0, &file_id);
    assert(file_h && WaitForSingleObject(loader_ready, 30000) == WAIT_OBJECT_0);
    CloseHandle(loader_ready);
    test_swatch_settle(asset_h); /* their times stand still: they are in their waits */
    test_swatch_settle(file_h);
    /* A stretch of the threshold: STEP_HANG sample 1 with both stacks, the figures and the wall clock. */
    test_swatch_back(TEST_SWATCH_MS + 20);
    swatch_poll();
    assert(swatch_open && swatch_hangs == 1 && swatch_logged == 1 && swatch_lines == 1 &&
           swatch_open_samples == 1 && swatch_samples == 2);
    test_swatch_read(note, text, sizeof(text));
    assert(test_swatch_count(text, "[X4LAN] NATIVE_GATE STEP_HANG tick=8161 ms=") == 1 &&
           strstr(text, " sample=1 at=20") && strstr(text, "Z where=frame loading=0 teardown=0 held=0 "));
    /* Every thread after it: sample 1's base is its own poll here (no thread chosen), the shape order not
     * installed. */
    assert(test_swatch_count(text, "[X4LAN] NATIVE_GATE STEP_HANG_THREADS tick=8161 sample=1 interval_ms=") ==
                   1 &&
           swatch_thread_lines == 1 && strstr(text, " hard_faults=+") &&
           strstr(text, " queues=- sync_loads=+0 sync_load_ms=+0 waiting=- assets=-\r\n") &&
           !strstr(text, "STEP_HANG_THREAD tick="));
    assert(strstr(text, " ws_mb=") && strstr(text, " faults=+") && strstr(text, " avail_mb=") &&
           strstr(text, " io_read_kb=+") && strstr(text, " io_ops=+") && strstr(text, " cpu_ms=+") &&
           strstr(text, " main_cpu_ms=+") && strstr(text, " frame_cpu_ms=+") && strstr(text, " base_ms=") &&
           strstr(text, "\r\n"));
    { /* each stack: several frames, the wait inside ntdll */
        const char *m = strstr(text, " main="), *f = strstr(text, " frame=");
        assert(m && f && m < f);
        char main_part[2048];
        size_t len = (size_t)(f - m);
        assert(len < sizeof(main_part));
        memcpy(main_part, m, len);
        main_part[len] = 0;
        assert(strstr(main_part, "ntdll.dll+") && strchr(main_part, '>') && !strstr(main_part, "fault"));
        assert(strstr(f, "ntdll.dll+") && strchr(f, '>'));
    }
    /* No second sample before twice the threshold; at it, sample 2 (the same stretch: its start is
     * unchanged). */
    swatch_poll();
    assert(swatch_open_samples == 1 && swatch_lines == 1);
    /* Sample 2 chooses: a thread that spins (the most CPU) and a thread named like X4's asset loader (found
     * at a gate start, sampled though it waits); the shape order's view: queue depths of a stand-in manager,
     * its loads, the key it waits for and the asset counts by type, each since sample 1. */
    HANDLE spin_h = NULL;
    DWORD spin_id = 0;
    {
        const test_swatch_describe_fn describe = test_swatch_describe();
        assert(describe);
        InterlockedExchange(&test_swatch_spinning, 1);
        spin_h = CreateThread(NULL, 0, test_swatch_spin, NULL, 0, &spin_id);
        assert(spin_h && asset_h && describe(spin_h, L"swatch spinner") >= 0 &&
               describe(asset_h, L"Asset test loader") >= 0);
        /* the file saver's name differs in its last word alone, and no step waits for it */
        assert(describe(file_h, L"Async File Saver") >= 0);
        swatch_loaders_find();
        assert(swatch_loader_count == 1 && swatch_loader_ids[0] == asset_id);
        assert(describe(file_h, L"Async File Loader") >= 0);
        swatch_loaders_find();
        assert(swatch_loader_count == 2 && swatch_loader_ids[0] != swatch_loader_ids[1]);
        for (unsigned i = 0; i < 2; i++) {
            assert(swatch_loader_ids[i] == asset_id || swatch_loader_ids[i] == file_id);
        }
    }
    unsigned char *manager = VirtualAlloc(NULL, 0x110000, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(manager);
    for (unsigned i = 0; i < SORDER_QUEUES; i++) {
        *(uint64_t *)(manager + ((size_t)i * SORDER_QUEUE_STRIDE + SORDER_QUEUE_FIRST) * 0x28u +
                      SORDER_QUEUE_DEPTH) = i + 1;
    }
    unsigned char *saved_manager = *(unsigned char **)(X4P(SORDER_ASSET_MANAGER));
    *(unsigned char **)(X4P(SORDER_ASSET_MANAGER)) = manager;
    const int saved_installed = sorder_installed, saved_mode = sorder_mode;
    sorder_installed = 1;
    sorder_mode = SORDER_SYNC;
    uint32_t *counts = (uint32_t *)(X4P(SORDER_TYPE_COUNTS));
    const uint32_t saved_count = counts[15];
    const uint64_t saved_loads = sorder_loads, saved_us = sorder_load_us;
    counts[15] += 204;
    sorder_loads += 3;
    sorder_load_us += 5000000;
    InterlockedExchange64(&sorder_waiting, (LONG64)((15ull << 32) | 0x1234u));
    Sleep(400);
    for (unsigned i = 0; i < 200; i++) { /* on a crowded PC the spinner gets its processor late: nobody is busiest yet */
        uint64_t k, u;
        test_swatch_times(spin_h, &k, &u);
        if (k + u >= 1000000) { /* 100 ms */
            break;
        }
        Sleep(50);
    }
    swatch_threshold_ms = TEST_SWATCH_MS / 2;
    swatch_poll();
    assert(swatch_open_samples == 2 && swatch_lines == 2);
    swatch_threshold_ms = TEST_SWATCH_MS;
    InterlockedExchange(&test_swatch_spinning, 0);
    WaitForSingleObject(spin_h, 2000);
    CloseHandle(spin_h);
    InterlockedExchange64(&sorder_waiting, 0);
    counts[15] = saved_count;
    sorder_loads = saved_loads;
    sorder_load_us = saved_us;
    sorder_installed = saved_installed;
    sorder_mode = saved_mode;
    *(unsigned char **)(X4P(SORDER_ASSET_MANAGER)) = saved_manager;
    VirtualFree(manager, 0, MEM_RELEASE);
    test_swatch_read(note, text, sizeof(text));
    assert(strstr(text, " sample=2 at="));
    {
        const char *summary =
                strstr(text, "[X4LAN] NATIVE_GATE STEP_HANG_THREADS tick=8161 sample=2 interval_ms=");
        assert(summary &&
               strstr(summary,
                      " queues=1/2/3/4 sync_loads=+3 sync_load_ms=+5000 waiting=15:001234 assets=15:+204\r\n"));
        char want[128];
        snprintf(want, sizeof(want), "cpu=%lu:", (unsigned long)spin_id);
        assert(strstr(summary, want));
        snprintf(want, sizeof(want),
                 "STEP_HANG_THREAD tick=8161 sample=2 why=cpu id=%lu name=swatch_spinner start=",
                 (unsigned long)spin_id);
        const char *spin = strstr(text, want), *spin_end = spin ? strstr(spin, "\r\n") : NULL,
                   *spin_stack = spin ? strstr(spin, " stack=") : NULL;
        assert(spin && spin_end && spin[strlen(want)] != '-' && strstr(spin, ".exe+") &&
               strstr(spin, ".exe+") < spin_stack && spin_stack && spin_stack < spin_end);
        snprintf(want, sizeof(want),
                 "STEP_HANG_THREAD tick=8161 sample=2 why=loader id=%lu name=Asset_test_loader ",
                 (unsigned long)asset_id);
        const char *asset = strstr(text, want);
        assert(asset && strstr(asset, " user_ms=+0 ") && strstr(asset, "ntdll.dll+"));
        snprintf(want, sizeof(want),
                 "STEP_HANG_THREAD tick=8161 sample=2 why=loader id=%lu name=Async_File_Loader ",
                 (unsigned long)file_id);
        const char *file = strstr(text, want);
        assert(file && strstr(file, " user_ms=+0 ") && strstr(file, "ntdll.dll+"));
        snprintf(want, sizeof(want), " why=cpu id=%lu ", (unsigned long)ui_id);
        assert(!strstr(text, want)); /* the UI thread: on the STEP_HANG line only */
        assert(swatch_thread_lines == 5);
    }
    /* The gate has the thread again: STEP_HANG_END with the samples, the hang's length and how it ended. */
    swatch_wait();
    swatch_poll();
    assert(!swatch_open && swatch_lines == 3);
    test_swatch_read(note, text, sizeof(text));
    assert(test_swatch_count(text, "[X4LAN] NATIVE_GATE STEP_HANG_END tick=8161 ms=") == 1 &&
           strstr(text, " samples=2 at=20") && strstr(text, "Z ended=wait\r\n"));
    assert(swatch_longest_ms >= TEST_SWATCH_MS);
    /* X4's world teardown and held passes are named; a gate stop ends the hang. */
    *(uint32_t *)(X4P(MT_APP_FLAGS)) = MT_TEARDOWN;
    mt_region.held = 1;
    InterlockedExchange64(&swatch_since, 0);
    swatch_poll();
    test_swatch_back(TEST_SWATCH_MS + 20);
    InterlockedExchange(&swatch_where, SWATCH_LOOP);
    swatch_poll();
    assert(swatch_open && swatch_hangs == 2 && swatch_lines == 4);
    test_swatch_read(note, text, sizeof(text));
    assert(strstr(text, " where=loop loading=0 teardown=1 held=2 "));
    *(uint32_t *)(X4P(MT_APP_FLAGS)) = 0;
    mt_region.held = 0;
    /* One stretch for the whole wait for X4's pass. */
    swatch_wait();
    swatch_poll();
    assert(!swatch_open && swatch_lines == 5);
    swatch_mark(SWATCH_PASS, 0);
    swatch_poll();
    assert(!swatch_open);
    test_swatch_back(TEST_SWATCH_MS + 20);
    InterlockedExchange(&swatch_where, SWATCH_PASS);
    swatch_poll();
    assert(swatch_open && swatch_hangs == 3 && swatch_lines == 6);
    test_swatch_read(note, text, sizeof(text));
    assert(strstr(text, " where=pass loading=0 "));
#ifndef X4MP_RUST_STEP_WATCH
    assert(!strcmp(swatch_name(SWATCH_PASS), "pass"));
#endif
    stats.active = 0;
    swatch_poll();
    assert(!swatch_open && swatch_lines == 7);
    test_swatch_read(note, text, sizeof(text));
    assert(strstr(text, "ended=stopped\r\n"));
    stats.active = 1;
    /* A thread the watch cannot open is named, never sampled: frame=none. */
    ui_thread = 0;
    swatch_threads[1].id = 0;
    if (swatch_threads[1].handle) {
        CloseHandle(swatch_threads[1].handle);
    }
    swatch_threads[1].handle = NULL;
    InterlockedExchange64(&swatch_since, 0);
    swatch_poll();
    test_swatch_back(TEST_SWATCH_MS + 20);
    swatch_poll();
    test_swatch_read(note, text, sizeof(text));
    assert(strstr(text, " frame=none\r\n") && swatch_lines == 8);
    swatch_mark(SWATCH_GATE, 0);
    swatch_poll();
    assert(swatch_lines == 9); /* the next stretch (the frame came back to the gate) */
    test_swatch_read(note, text, sizeof(text));
    assert(test_swatch_count(text, "Z ended=gate\r\n") == 1);
    ui_thread = ui_id;
    /* Past SWATCH_HANGS hangs: counted, no lines. */
    swatch_hangs = SWATCH_HANGS;
    const LONG64 lines = swatch_lines;
    InterlockedExchange64(&swatch_since, 0);
    swatch_poll();
    test_swatch_back(TEST_SWATCH_MS + 20);
    swatch_poll();
    assert(swatch_open && swatch_hangs == SWATCH_HANGS + 1 && swatch_lines == lines);
    swatch_wait();
    swatch_poll();
    assert(!swatch_open && swatch_lines == lines);
    {
        char status[384], want[64];
        snprintf(want, sizeof(want), "armed=0 threshold_ms=60000 hangs=%u ", SWATCH_HANGS + 1);
        assert(swatch_status(status, sizeof(status)) && strstr(status, want) && strstr(status, " faults=0 "));
    }
    assert(!crash_note_quiet); /* quiet only while the watch reads */
    { /* While a thread halts all the others, the watch halts nobody: its look is left out. */
        HANDLE e[2] = {CreateEventW(NULL, TRUE, FALSE, NULL), CreateEventW(NULL, TRUE, FALSE, NULL)};
        HANDLE h = CreateThread(NULL, 0, test_swatch_locked, e, 0, NULL);
        assert(e[0] && e[1] && h && WaitForSingleObject(e[0], 30000) == WAIT_OBJECT_0);
        char stack[900];
        const LONG64 samples = swatch_samples, failed = swatch_failed;
        assert(swatch_threads[0].handle && swatch_stack(&swatch_threads[0], stack, sizeof(stack)) == 7);
        assert(!strcmp(stack, "halting") && swatch_samples == samples && swatch_failed == failed);
        SetEvent(e[1]);
        assert(WaitForSingleObject(h, 30000) == WAIT_OBJECT_0);
        CloseHandle(h);
        assert(swatch_stack(&swatch_threads[0], stack, sizeof(stack)) > 0 && strcmp(stack, "halting"));
        assert(swatch_samples == samples + 1 && !cprot_owner && !cprot_depth);
        /* Both at it at once: without the lock the two halt each other within a few rounds, and this test never ends. */
        ResetEvent(e[0]);
        InterlockedExchange(&test_swatch_halts, 0);
        swatch_thread step;
        memset(&step, 0, sizeof(step));
        DWORD id = 0;
        h = CreateThread(NULL, 0, test_swatch_halting, e[0], 0, &id);
        assert(h && WaitForSingleObject(e[0], 30000) == WAIT_OBJECT_0 && swatch_follow(&step, id));
        unsigned left_out = 0, looks = 0;
        while (WaitForSingleObject(h, 0) == WAIT_TIMEOUT) {
            swatch_stack(&step, stack, sizeof(stack));
            ++looks;
            left_out += !strcmp(stack, "halting");
        }
        assert(test_swatch_halts == 400 && looks && left_out && !cprot_owner && !cprot_depth);
        CloseHandle(step.handle);
        CloseHandle(h);
        CloseHandle(e[0]);
        CloseHandle(e[1]);
    }
    {
        /* A walk that faults (seen live: a stale frame of a thread that ran on) ends there, counted. Here the
         * return address is on a page that cannot be read: a non-leaf function at its first byte pops it from
         * there. */
        unsigned char *pages = VirtualAlloc(NULL, 8192, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        DWORD was = 0;
        assert(pages && VirtualProtect(pages + 4096, 4096, PAGE_NOACCESS, &was));
        CONTEXT c;
        memset(&c, 0, sizeof(c));
        uintptr_t pcs[4];
        int faulted = 0;
        const LONG64 faults = swatch_faults;
        c.Rip = (DWORD64)(uintptr_t)swatch_stack;
        c.Rsp = (DWORD64)(uintptr_t)(pages + 4096);
        const unsigned n = swatch_walk(&c, (uintptr_t)pages, (uintptr_t)(pages + 8192), pcs, 4, &faulted);
        assert(n == 1 && pcs[0] == (uintptr_t)swatch_stack && faulted && swatch_faults == faults + 1);
        VirtualFree(pages, 0, MEM_RELEASE);
    }
    { /* Alive though busy: from SWATCH_BUSY_AFTER_MS into a stretch the relay hears NGBUSY with the step and the
       * stretch's age, once a second at most, up to SWATCH_BUSY_MAX_MS; never while the gate waits for the relay. */
        WSADATA data;
        assert(!WSAStartup(MAKEWORD(2, 2), &data));
        SOCKET relay = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
        assert(relay != INVALID_SOCKET);
        struct sockaddr_in at = {0};
        at.sin_family = AF_INET;
        at.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        int length = sizeof(at);
        assert(!bind(relay, (struct sockaddr *)&at, sizeof(at)) &&
               !getsockname(relay, (struct sockaddr *)&at, &length));
        DWORD wait = 100;
        assert(!setsockopt(relay, SOL_SOCKET, SO_RCVTIMEO, (const char *)&wait, sizeof(wait)));
        const SOCKET kept_connection = connection;
        const unsigned kept_version = wire_version, kept_slot = stats.slot;
        char kept_secret[sizeof(secret)];
        memcpy(kept_secret, secret, sizeof(secret));
        memset(secret, 'a', 32);
        secret[32] = 0;
        wire_version = 3;
        stats.slot = 1;
        connection = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
        assert(connection != INVALID_SOCKET && !connect(connection, (struct sockaddr *)&at, sizeof(at)));
        char got[256];
        int n;
        unsigned long long tick = 0, ms = 0;
        LARGE_INTEGER f;
        QueryPerformanceFrequency(&f);
        const LONG64 sent = swatch_busy_sent;
        swatch_busy_at = 0;
        InterlockedExchange64(&swatch_since, 0);
        swatch_poll();
        test_swatch_back(SWATCH_BUSY_AFTER_MS - 500);
        swatch_poll();
        assert(!swatch_busy_at &&
               recv(relay, got, sizeof(got) - 1, 0) < 0); /* the relay's wait; a young stretch */
        test_swatch_back(SWATCH_BUSY_AFTER_MS + 500);
        swatch_poll();
        n = recv(relay, got, sizeof(got) - 1, 0);
        assert(n > 0);
        got[n] = 0;
        assert(sscanf(got, "NGBUSY|1|aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa|1|%llu|%llu", &tick, &ms) == 2 &&
               tick == 8161 && ms >= SWATCH_BUSY_AFTER_MS + 500 && ms < SWATCH_BUSY_AFTER_MS + 5000 &&
               swatch_busy_sent == sent + 1);
        swatch_poll();
        assert(recv(relay, got, sizeof(got) - 1, 0) < 0 &&
               swatch_busy_sent == sent + 1); /* not again within the second */
        swatch_busy_at -= f.QuadPart * 11 / 10;
        swatch_poll();
        assert(recv(relay, got, sizeof(got) - 1, 0) > 0 && swatch_busy_sent == sent + 2);
        swatch_busy_at -= f.QuadPart * 11 / 10;
        test_swatch_back(SWATCH_BUSY_MAX_MS + 10);
        swatch_poll();
        assert(recv(relay, got, sizeof(got) - 1, 0) < 0 &&
               swatch_busy_sent == sent + 2); /* past the cap: the relay drops it */
        {
            char status[384];
            assert(swatch_status(status, sizeof(status)) && strstr(status, " busy_sent="));
        }
        closesocket(connection);
        closesocket(relay);
        WSACleanup();
        connection = kept_connection;
        wire_version = kept_version;
        stats.slot = kept_slot;
        memcpy(secret, kept_secret, sizeof(secret));
        swatch_busy_at = 0;
        InterlockedExchange64(&swatch_since, 0);
    }
    { /* A stand: at SWATCH_STAND_MS one row, far below the samples' threshold, with every thread the step may wait for by name, and
       * the one that is waited for: two helpers sleep in the same place, the pass's thread in one of its own. */
        const test_swatch_describe_fn describe = test_swatch_describe();
        static const WCHAR *const names[] = {L"JobThread_#1", L"JobThread_#2", L"Pathing_Manager"};
        DWORD ids[3];
        HANDLE there = CreateEventW(NULL, FALSE, FALSE, NULL); /* set by each in its turn */
        assert(describe && there);
        for (unsigned i = 0; i < 3; i++) {
            HANDLE h = CreateThread(NULL, 0, i < 2 ? test_swatch_blocked : test_swatch_loader, there, 0, &ids[i]);
            assert(h && describe(h, names[i]) >= 0 && WaitForSingleObject(there, 30000) == WAIT_OBJECT_0);
            test_swatch_settle(h); /* one that had not begun yet would sleep in a place of its own */
            CloseHandle(h); /* it ends with the others, at the release below */
        }
        CloseHandle(there);
        DeleteFileA(note);
        swatch_poll();
        test_swatch_back(300);
        swatch_stand_of = 0;
        swatch_stand_rows = 0;
        swatch_poll(); /* the stretch's first look */
        assert(!swatch_stand_rows && swatch_tlast_set && swatch_tbase_since == swatch_since);
        Sleep(800);
        const LONG64 hangs = swatch_hangs;
        swatch_poll();
        swatch_poll();
        assert(swatch_stand_rows == 1 && swatch_hangs == hangs);
        test_swatch_read(note, text, sizeof(text));
        assert(test_swatch_count(text, "[X4LAN] NATIVE_GATE STEP_HANG_STAND tick=8161 ms=") == 1 &&
               strstr(text, " where=1 path_pass=0 radar=0 interval_ms=") && strstr(text, " ready=") && strstr(text, " main="));
        char want[128];
        for (unsigned i = 0; i < 3; i++) {
            snprintf(want, sizeof(want), "%ls:%lu:", names[i], (unsigned long)ids[i]);
            assert(strstr(text, want));
            snprintf(want, sizeof(want), "STEP_HANG_WAITED tick=8161 name=%ls id=%lu stack=", names[i], (unsigned long)ids[i]);
            assert(!strstr(text, want) == (i < 2));
        }
        /* More threads than the row has room for: they are counted, and the row and the one waited for still come. */
        assert(strstr(text, " left=0 "));
        DeleteFileA(note);
        swatch_stand_of = 0;
        swatch_stand_room = 1200;
        swatch_poll();
        swatch_stand_room = 8192;
        test_swatch_read(note, text, sizeof(text));
        assert(swatch_stand_rows == 2 && strstr(text, " threads=- ready=") && !strstr(text, " left=0 ") && strstr(text, " main="));
        assert(test_swatch_count(text, "STEP_HANG_WAITED tick=8161 name=Pathing_Manager ") == 1);
        assert(strstr(text, " from=1000 ") && !strstr(text, " step=")); /* a player's row has no stack of the step's thread */
        /* A test game asks for shorter ones; what is no such number leaves it at SWATCH_STAND_MS. */
        static const struct {
            const char *said;
            unsigned from;
        } asked[] = {{"249", 1000}, {"1000", 1000}, {"12345678", 1000}, {"soon", 1000}, {NULL, 1000}, {"250", 250}, {"300", 300}};
        for (unsigned i = 0; i < sizeof(asked) / sizeof(*asked); i++) {
            SetEnvironmentVariableA("X4LS_STAND_MS", asked[i].said);
            swatch_stand_ms = 0;
            assert(swatch_stand_from() == asked[i].from);
        }
        InterlockedExchange64(&swatch_since, 0);
        swatch_poll();
        DeleteFileA(note);
        swatch_stand_rows = 0;
        test_swatch_back(400);
        swatch_stand_of = 0; /* behind it: it takes the stretch for one that has its row */
        swatch_poll();
        test_swatch_read(note, text, sizeof(text));
        const char *const step = strstr(text, " step=");
        assert(swatch_stand_rows == 1 && strstr(text, " from=300 ") && step && step > strstr(text, " main="));
        assert(strncmp(step, " step=none", 10) && strncmp(step, " step=un", 8) && strchr(step, '>') && strchr(step, '>') < strchr(step, '\n'));
        SetEnvironmentVariableA("X4LS_STAND_MS", NULL);
        swatch_stand_ms = 0;
        InterlockedExchange64(&swatch_since, 0);
        swatch_poll();
        swatch_stand_rows = 0;
    }
    { /* The wait for the relay's next step: one row when it is over, that says whether this PC ran. */
        unsigned long long tick = 0, ms = 0, gap = 0;
        LARGE_INTEGER f;
        QueryPerformanceFrequency(&f);
        test_swatch_reset();
        DeleteFileA(note);
        stats.issued = 9000;
        swatch_wait();
        swatch_poll();
        for (unsigned i = 0; i < 11; i++) {
            test_swatch_later(200);
        }
        assert(!swatch_relay_now.rows); /* never in the wait */
        ++stats.issued;
        swatch_poll();
        assert(swatch_relay_now.rows == 1 && !swatch_hangs);
        test_swatch_read(note, text, sizeof(text));
        assert(!strncmp(text, "[X4LAN] NATIVE_GATE STEP_HANG_RELAY tick=9000 ms=", 49));
        test_swatch_relay_row(text, &tick, &ms, &gap);
        assert(tick == 9000 && ms >= 2200 && gap >= 200 && gap < 2000 &&
               strstr(text, "Z ended=step skipped=0\r\n"));
        /* Not a second one within ten seconds: the next row counts it. */
        for (unsigned i = 0; i < 11; i++) {
            test_swatch_later(200);
        }
        ++stats.issued;
        swatch_poll();
        assert(swatch_relay_now.rows == 1 && swatch_relay_now.skipped == 1);
        /* The whole PC stood in the wait: the watch did not poll either. */
        DeleteFileA(note);
        swatch_relay_now.wrote -= 11 * f.QuadPart;
        test_swatch_later(5000);
        ++stats.issued;
        swatch_poll();
        test_swatch_read(note, text, sizeof(text));
        test_swatch_relay_row(text, &tick, &ms, &gap);
        assert(swatch_relay_now.rows == 2 && tick == 9002 && ms >= 5000 && gap >= 5000 &&
               strstr(text, " skipped=1\r\n"));
        /* It stood, and the step went on before the next poll. */
        DeleteFileA(note);
        swatch_relay_now.wrote -= 11 * f.QuadPart;
        ++stats.issued;
        test_swatch_later(5000);
        test_swatch_read(note, text, sizeof(text));
        test_swatch_relay_row(text, &tick, &ms, &gap);
        assert(swatch_relay_now.rows == 3 && tick == 9003 && ms < 2000 && gap >= 5000 &&
               strstr(text, " skipped=0\r\n"));
        /* X4 or the gate at work is no wait, nor is a short one, nor steps that go on. */
        swatch_relay_now.wrote = 0;
        test_swatch_back(1000);
        for (unsigned i = 0; i < 15; i++) {
            test_swatch_later(200);
        }
        swatch_wait();
        for (unsigned i = 0; i < 3; i++) {
            test_swatch_later(200);
        }
        for (unsigned i = 0; i < 15; i++) {
            ++stats.issued;
            test_swatch_later(200);
        }
        assert(swatch_relay_now.rows == 3 && !swatch_relay_now.skipped);
        /* A session that ends in the wait still says so; past the cap nothing is written. */
        DeleteFileA(note);
        for (unsigned i = 0; i < 11; i++) {
            test_swatch_later(200);
        }
        stats.active = 0;
        swatch_poll();
        test_swatch_read(note, text, sizeof(text));
        assert(swatch_relay_now.rows == 4 && !swatch_relay_now.last &&
               strstr(text, "Z ended=stopped skipped=0\r\n"));
        stats.active = 1;
        swatch_relay_now.wrote = 0;
        swatch_relay_now.rows = SWATCH_RELAY_ROWS;
        swatch_poll();
        test_swatch_later(5000);
        ++stats.issued;
        swatch_poll();
        assert(swatch_relay_now.rows == SWATCH_RELAY_ROWS && swatch_relay_now.skipped == 1);
        stats.issued = 8161;
    }
    /* The thread: refused below the poll period, armed at it, polling; a second arm (a reloaded UI) takes the
     * new threshold. */
    test_swatch_reset();
    stats.active = 0;
    assert(!swatch_arm(SWATCH_PERIOD_MS - 1) && !swatch_armed);
    gate_module_pinned = 0;
    assert(swatch_arm(2000) && swatch_armed && swatch_threshold_ms == 2000 && gate_module_pinned == 1);
    for (unsigned i = 0; i < 40 && swatch_polls < 2; i++) {
        Sleep(50);
    }
    assert(swatch_polls >= 2 && swatch_arm(3000) && swatch_threshold_ms == 3000);
    {
        char status[384];
        assert(swatch_status(status, sizeof(status)) && strstr(status, "armed=1 threshold_ms=3000 ") &&
               strstr(status, " stage=watching"));
    }
    swatch_stop();
    assert(!swatch_armed && !swatch_handle);
    SetEvent(test_swatch_release);
    WaitForSingleObject(main_h, 2000);
    WaitForSingleObject(ui_h, 2000);
    WaitForSingleObject(asset_h, 2000);
    WaitForSingleObject(file_h, 2000);
    CloseHandle(main_h);
    CloseHandle(ui_h);
    CloseHandle(asset_h);
    CloseHandle(file_h);
    CloseHandle(test_swatch_release);
    swatch_loader_count = 0;
    test_swatch_reset();
    swatch_threshold_ms = 0;
    swatch_stage = "off";
    stats.issued = saved_issued;
    stats.active = saved_active;
    main_thread = saved_main;
    ui_thread = saved_ui;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    memcpy(crash_note_path, saved_paths, sizeof(saved_paths));
    DeleteFileA(note);
}

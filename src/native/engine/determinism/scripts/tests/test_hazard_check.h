/* native_gate_hazard_check: through the player timer's Move wrapper, the hazard check and its warning click come on
 * the tick grid whatever each client's real time is (two clients with other real-time bases, a hot joiner starting
 * mid-second: the same check and click ticks), once per object and tick, players 1, 3 and 8 of the timer's table; no
 * check outside an admitted tick; the music hold's tie; counting, the set, arming refusals, the tick check, restore,
 * status bounds; and on the X4 9.00 executable the pinned block and what it does. */
#define TEST_HZC_OBJECT 0x8a600u
static double test_hzc_real; /* the client's real time this frame */
static double test_hzc_interval =
        -1.0; /* what the test region query answers: the click interval, -1 outside */
static uint64_t test_hzc_tick_now;
static uint64_t test_hzc_checks_at[64], test_hzc_clicks_at[64];
static unsigned test_hzc_ncheck, test_hzc_nclick, test_hzc_held_true;
static double test_hzc_clock(void) {
    return test_hzc_real;
}
/* X4's block as it reads (0x711cbc..0x712101): check, interval, hold compare, re-arm, then the click. */
static void test_hzc_original(void *self) {
    unsigned char *p = (unsigned char *)self;
    double due, click, interval, hold;
    const double real = test_hzc_real;
    memcpy(&due, p + HZC_DUE, 8);
    if (real > due) {
        interval = test_hzc_interval;
        memcpy(p + HZC_INTERVAL, &interval, 8);
        memcpy(&hold, p + HZC_HOLD, 8);
        if (real <= hold) {
            ++test_hzc_held_true;
        }
        const double next = real + 1.0;
        memcpy(p + HZC_DUE, &next, 8);
        if (test_hzc_ncheck < 64) {
            test_hzc_checks_at[test_hzc_ncheck++] = test_hzc_tick_now;
        }
    }
    memcpy(&interval, p + HZC_INTERVAL, 8);
    memcpy(&click, p + HZC_CLICK_DUE, 8);
    if (-0.9999 < interval && real > click) {
        const double next = real + 0.25;
        memcpy(p + HZC_CLICK_DUE, &next, 8);
        if (test_hzc_nclick < 64) {
            test_hzc_clicks_at[test_hzc_nclick++] = test_hzc_tick_now;
        }
    }
}
static void test_hzc_frame(unsigned char *const *players, unsigned count, unsigned char *tls, uint64_t tick,
                           double real) {
    stats.issued = tick;
    test_hzc_tick_now = tick;
    test_hzc_real = real;
    double now = 7.0 + (double)tick / 30.0;
    memcpy(tls + 0x300, &now, 8);
    for (unsigned i = 0; i < count; i++) {
        pt_run(test_hzc_original, players[i], tls);
    }
}
/* One client's session: ticks from..to at its own real-time base; returns the set. */
static uint64_t test_hzc_session(unsigned char *const *players, unsigned count, unsigned char *tls,
                                 uint64_t from, uint64_t to, double base) {
    test_pt_reset();
    hzc_reset();
    test_hzc_ncheck = test_hzc_nclick = 0;
    for (unsigned i = 0; i < count; i++) {
        double v = -1.0;
        memset(players[i], 0, TEST_HZC_OBJECT);
        memcpy(players[i] + HZC_DUE, &v, 8);
        memcpy(players[i] + HZC_INTERVAL, &v, 8);
        memcpy(players[i] + HZC_HOLD, &v, 8);
    }
    /* the loading frames ran X4's own schedule at this client's phase: the deadline is somewhere in the next second */
    for (unsigned i = 0; i < count; i++) {
        double v = base + 0.37 * (double)(i + 1);
        memcpy(players[i] + HZC_DUE, &v, 8);
    }
    for (uint64_t t = from; t <= to; t++) {
        test_hzc_frame(players, count, tls, t, base + (double)t / 30.0);
    }
    return hzc_set;
}
static void test_hazard_check(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    unsigned saved_hz = gate_tick_hz;
    gate_tick_hz = 30;
    unsigned char tls[0x320];
    memset(tls, 0, sizeof(tls));
    tls[0x10] = 1;
    unsigned char *players[PT_OBJECTS];
    for (unsigned i = 0; i < PT_OBJECTS; i++) {
        players[i] = calloc(1, TEST_HZC_OBJECT);
        assert(players[i]);
    }
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    hzc_clock_override = test_hzc_clock;
    pt_hazard_before = hzc_before;
    pt_hazard_after = hzc_after;
    /* Without the module: X4's own schedule, at the client's phase (the bug: other ticks on another base). */
    pt_hazard_before = pt_hazard_after = NULL;
    test_pt_reset();
    test_hzc_ncheck = 0;
    {
        double v = 1000.25 + 50.0 / 30.0 + 1e-9;
        memcpy(players[0] + HZC_DUE, &v, 8);
    }
    for (uint64_t t = 40; t <= 200; t++) {
        test_hzc_frame(players, 1, tls, t, 1000.25 + (double)t / 30.0);
    }
    assert(test_hzc_ncheck >= 2 && test_hzc_checks_at[0] == 51);
    test_pt_reset();
    test_hzc_ncheck = 0;
    {
        double v = 37.7 + 65.0 / 30.0 + 1e-9;
        memcpy(players[0] + HZC_DUE, &v, 8);
    }
    for (uint64_t t = 40; t <= 200; t++) {
        test_hzc_frame(players, 1, tls, t, 37.7 + (double)t / 30.0);
    }
    assert(test_hzc_ncheck >= 2 &&
           test_hzc_checks_at[0] == 66); /* the native phase: each client's loading frames' */
    pt_hazard_before = hzc_before;
    pt_hazard_after = hzc_after;
    /* Two clients, real-time bases 1000.25 and 37.7, in a hazard: every check and click on the grid, the same ticks. */
    test_hzc_interval = 0.5;
    uint64_t set_a = test_hzc_session(players, PT_OBJECTS, tls, 40, 200, 1000.25);
    uint64_t checks_a[64], clicks_a[64];
    unsigned nca = test_hzc_ncheck, nka = test_hzc_nclick;
    memcpy(checks_a, test_hzc_checks_at, sizeof(checks_a));
    memcpy(clicks_a, test_hzc_clicks_at, sizeof(clicks_a));
    assert(nca == 5u * PT_OBJECTS && nka == 5u * PT_OBJECTS); /* 60, 90, 120, 150, 180 for every object */
    for (unsigned i = 0; i < nca; i++) {
        assert(checks_a[i] % 30 == 0 && checks_a[i] >= 60 && checks_a[i] <= 180 &&
               clicks_a[i] == checks_a[i]);
    }
    assert(hzc_checks == nca && hzc_clicks == nka && hzc_warnings == nca &&
           hzc_admitted == 161u * PT_OBJECTS && !hzc_blocked && hzc_last_check == 180);
    assert(hzc_index_checks[1] == 5 && hzc_index_checks[3] == 5 && hzc_index_checks[PT_OBJECTS] == 5 &&
           hzc_index_clicks[PT_OBJECTS] == 5 && !hzc_index_checks[0]);
    uint64_t set_b = test_hzc_session(players, PT_OBJECTS, tls, 40, 200, 37.7);
    assert(set_a == set_b && set_a && test_hzc_ncheck == nca &&
           !memcmp(checks_a, test_hzc_checks_at, sizeof(uint64_t) * nca));
    assert(!memcmp(clicks_a, test_hzc_clicks_at, sizeof(uint64_t) * nka));
    /* A hot joiner from tick 75 (mid-second, its own base): from 90 on the same checks as the others. */
    test_hzc_session(players, PT_OBJECTS, tls, 75, 200, 4321.0625);
    assert(test_hzc_ncheck == 4u * PT_OBJECTS &&
           !memcmp(checks_a + PT_OBJECTS, test_hzc_checks_at, sizeof(uint64_t) * test_hzc_ncheck));
    /* Outside the warning distance: checks, no warning, no click. */
    test_hzc_interval = -1.0;
    test_hzc_session(players, 3, tls, 40, 100, 500.0);
    assert(hzc_checks == 6 && !hzc_warnings && !hzc_clicks && !test_hzc_nclick);
    /* Once per object and tick: the same object again in the grid tick does not check twice. */
    test_hzc_interval = 0.5;
    test_hzc_session(players, 1, tls, 58, 60, 10.0);
    assert(test_hzc_ncheck == 1 && hzc_index_tick[1] == 60);
    test_hzc_frame(players, 1, tls, 60, 10.0 + 2.0);
    assert(test_hzc_ncheck == 1 && hzc_checks == 1);
    /* Not admitted (a boot phase, no tick yet, an unreadable TLS): blocked, no check, also when X4 wanted one. */
    {
        double v = -1.0;
        memcpy(players[0] + HZC_DUE, &v, 8);
        memcpy(players[0] + HZC_CLICK_DUE, &v, 8);
    }
    boot_phase = 2;
    test_hzc_frame(players, 1, tls, 90, 99.0);
    boot_phase = 3;
    {
        double v = -1.0;
        memcpy(players[0] + HZC_DUE, &v, 8);
    }
    test_hzc_frame(players, 1, tls, 0, 99.0);
    tls[0x10] = 0;
    {
        double v = -1.0;
        memcpy(players[0] + HZC_DUE, &v, 8);
    }
    test_hzc_frame(players, 1, tls, 90, 99.0);
    tls[0x10] = 1;
    assert(test_hzc_ncheck == 1 && hzc_blocked == 3 && hzc_checks == 1);
    {
        double v;
        memcpy(&v, players[0] + HZC_DUE, 8);
        assert(v == 99.0 + 1.0);
    } /* finite: X4 goes on after the gate */
    /* Another thread or no gate: X4's own call, untouched. */
    stats.active = 0;
    {
        double v = -1.0;
        memcpy(players[0] + HZC_DUE, &v, 8);
    }
    test_hzc_frame(players, 1, tls, 95, 99.0);
    stats.active = 1;
    assert(test_hzc_ncheck == 2 && hzc_calls == hzc_admitted + hzc_blocked);
    /* The music hold: within HZC_TIE of the real time on a check tick it holds (the same answer on every base). */
    test_hzc_session(players, 1, tls, 119, 119, 200.0);
    test_hzc_held_true = 0;
    {
        double v = 200.0 + 120.0 / 30.0 + 5e-7;
        memcpy(players[0] + HZC_HOLD, &v, 8);
    }
    test_hzc_frame(players, 1, tls, 120, 200.0 + 120.0 / 30.0);
    assert(hzc_held == 1 && test_hzc_held_true == 1);
    {
        double v = 200.0 + 150.0 / 30.0 - 5e-7;
        memcpy(players[0] + HZC_HOLD, &v, 8);
    }
    test_hzc_frame(players, 1, tls, 150, 200.0 + 150.0 / 30.0);
    assert(hzc_held == 2 && test_hzc_held_true == 2);
    {
        double v = 200.0 + 180.0 / 30.0 - 1e-3;
        memcpy(players[0] + HZC_HOLD, &v, 8);
    }
    test_hzc_frame(players, 1, tls, 180, 200.0 + 180.0 / 30.0);
    assert(hzc_held == 2 && test_hzc_held_true == 2); /* a real difference is X4's to answer */
    /* Another tick rate: the grid is a game second. */
    gate_tick_hz = 60;
    test_hzc_session(players, 1, tls, 1, 130, 50.0);
    assert(test_hzc_ncheck == 2 && test_hzc_checks_at[0] == 60 && test_hzc_checks_at[1] == 120);
    gate_tick_hz = 30;
    /* Status, bounds. */
    char status[1024];
    int n = hzc_status(status, sizeof(status));
    assert(n > 0 && strstr(status, "installed=0 ") && strstr(status, " checks=2 ") &&
           strstr(status, " period=30 ") && strstr(status, " by_index=0,2,0,"));
    hzc_calls = hzc_admitted = hzc_blocked = hzc_checks = hzc_warnings = hzc_clicks = hzc_held =
            hzc_unreadable = hzc_last_check = hzc_set = UINT64_MAX;
    for (unsigned i = 0; i < HZC_INDEXES; i++) {
        hzc_index_checks[i] = hzc_index_clicks[i] = UINT64_MAX;
    }
    hzc_installed = 1;
    hzc_failures = INT64_MAX;
    hzc_stage = "block_changed";
    n = hzc_status(status, sizeof(status));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE HAZARD_CHECK_STOP \n") < 1024);
    hzc_installed = 0;
    hzc_stage = "idle";
    hzc_reset();
    /* Arming: before the first admitted frame, on the UI thread, after the timer; the pins (no image here). */
    pt_hazard_before = pt_hazard_after = NULL;
    test_pt_reset();
    boot_phase = 0;
    stats.issued = 0;
    assert(!hzc_arm() && !strcmp(hzc_stage, "timer"));
    pt_installed = 1;
    stats.issued = 1;
    assert(!hzc_arm());
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!hzc_arm());
    ui_thread = GetCurrentThreadId();
    boot_phase = 1;
    assert(!hzc_arm());
    boot_phase = 0;
    assert(!hzc_arm() && !strcmp(hzc_stage, "pins") && !hzc_installed && !pt_hazard_before);
    /* The tick check and restore on hand-set hooks. */
    hzc_installed = 1;
    pt_hazard_before = hzc_before;
    pt_hazard_after = hzc_after;
    assert(hzc_arm()); /* rerun after a reload */
    pt_hazard_after = NULL;
    assert(!hzc_check() && !strcmp(hzc_stage, "timer_lost"));
    assert(!hzc_check());
    hzc_failures = 0;
    pt_hazard_after = hzc_after;
    pt_installed = 0;
    assert(!hzc_check() && !strcmp(hzc_stage, "timer_lost"));
    hzc_failures = 0;
    pt_installed = 1;
    hzc_restore();
    assert(!hzc_installed && hzc_restored && !pt_hazard_before && !pt_hazard_after);
    hzc_restore();
    assert(hzc_restored);
    /* finish() takes the hooks away. */
    hzc_installed = 1;
    hzc_restored = 0;
    pt_hazard_before = hzc_before;
    pt_hazard_after = hzc_after;
    uint32_t saved_reason = stats.reason;
    stats.active = 1;
    stats.restored = 1;
    finish(HZC_STOP_REASON);
    assert(stats.reason == HZC_STOP_REASON && !hzc_installed && hzc_restored && !pt_hazard_before);
    stats.reason = saved_reason;
    stats.restored = 0;
    hzc_clock_override = NULL;
    test_pt_reset();
    hzc_reset();
    hzc_restored = 0;
    hzc_stage = "idle";
    for (unsigned i = 0; i < PT_OBJECTS; i++) {
        free(players[i]);
    }
    gate_tick_hz = saved_hz;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("hazard check grid/bases/joiner/slots 1,3,8/once/blocked/hold tie/tick rate/status/arming/check/restore/finish tests PASS\n");
}
/* With the X4 9.00 executable: the block reads the real time and does what the module's header says, the pins and their
 * tampering, and an arm/check/restore on the copy after the player timer's. */
static void test_hazard_check_native_image(const char *path) {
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
        assert(section.VirtualAddress <= nt.OptionalHeader.SizeOfImage &&
               section.SizeOfRawData <= nt.OptionalHeader.SizeOfImage - section.VirtualAddress);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    assert(hzc_pins());
    /* The clock: TimerBase's real time 0x6b60e40 between EnterCriticalSection and LeaveCriticalSection of 0x6b60e10. */
    assert(!memcmp(X4P(0xe9f99), "\x48\x8d\x0d", 3) &&
           X4REL(0xe9fa0, *(int32_t *)(X4P(0xe9f9c))) == 0x6b60e10u);
    assert(!memcmp(X4P(0xe9fa6), "\xf2\x0f\x10\x35", 4) &&
           X4REL(0xe9fae, *(int32_t *)(X4P(0xe9faa))) == 0x6b60e40u);
    /* The check: call the clock, xmm6 = it, real > +0x8a4e0 or skip to the click (jbe 0x712061). */
    assert(X4P(HZC_BLOCK)[0] == 0xe8 && X4REL(HZC_BLOCK + 5, *(int32_t *)(X4P(HZC_BLOCK) + 1)) == HZC_CLOCK);
    assert(!memcmp(X4P(0x711cc1), "\x0f\x28\xf0", 3) &&
           !memcmp(X4P(0x711ccb), "\x66\x41\x0f\x2f\x87\xe0\xa4\x08\x00\x0f\x86", 11));
    assert(X4REL(0x711cda, *(int32_t *)(X4P(0x711cd6))) == 0x712061u);
    /* The signal: 'entering_hazardous_region' (25 characters) posted by EventSource::PostEvent 0x99a3f0 at 0x711e5e. */
    assert(!memcmp(X4P(0x711ded), "\x48\x8d\x05", 3) &&
           X4REL(0x711df4, *(int32_t *)(X4P(0x711df0))) == 0x2b4a9f0u);
    assert(!strcmp((const char *)X4P(0x2b4a9f0u), "entering_hazardous_region") &&
           X4P(0x711dfb + 7)[0] == 0x19);
    assert(X4P(0x711e5e)[0] == 0xe8 && X4REL(0x711e63, *(int32_t *)(X4P(0x711e5f))) == 0x99a3f0u);
    /* The interval +0x8a4f0, the music hold compares and store (real time, xmm6), the re-arm real + 1.0 (xmm7). */
    assert(!memcmp(X4P(0x711e97), "\xf2\x41\x0f\x11\x9f\xf0\xa4\x08\x00", 9));
    assert(!memcmp(X4P(0x711eba), "\x66\x41\x0f\x2f\xb7\xf8\xa4\x08\x00", 9) &&
           !memcmp(X4P(0x711fa0), "\x66\x41\x0f\x2f\xb7\xf8\xa4\x08\x00", 9));
    assert(!memcmp(X4P(0x711f55), "\xf2\x41\x0f\x11\x87\xf8\xa4\x08\x00", 9));
    assert(!memcmp(X4P(0x71201a), "\x0f\x28\xc6\xf2\x0f\x58\xc7\xf2\x41\x0f\x11\x87\xe0\xa4\x08\x00", 16));
    assert(!memcmp(X4P(0x711ca9), "\xf2\x41\x0f\x10\x04\x24\xf2\x0f\x58\xc7",
                   10)); /* xmm7 is the 1.0 of the game-time deadline */
    /* The click: -0.9999 (xmm15) < +0x8a4f0 and real > +0x8a4e8; FloatState(TLS+0x318, +0x8a4f0); +0x8a4e8 = real + it. */
    assert(!memcmp(X4P(0x711961), "\xf2\x44\x0f\x10\x3d", 5) &&
           X4REL(0x71196a, *(int32_t *)(X4P(0x711966))) == 0x2cbf088u &&
           *(double *)(X4P(0x2cbf088u)) == -0.9999);
    assert(!memcmp(X4P(0x712061), "\x66\x45\x0f\x2f\xbf\xf0\xa4\x08\x00\x0f\x83", 11) &&
           !memcmp(X4P(0x712070), "\x66\x41\x0f\x2f\xb7\xe8\xa4\x08\x00\x0f\x86", 11));
    assert(!memcmp(X4P(0x7120d7), "\xb9\x18\x03\x00\x00", 5) && X4P(0x7120e8)[0] == 0xe8 &&
           X4REL(0x7120ed, *(int32_t *)(X4P(0x7120e9))) == 0x14ddc90u);
    assert(!memcmp(X4P(0x7120f4), "\xf2\x0f\x58\xce\xf2\x41\x0f\x11\x8f\xe8\xa4\x08\x00", 13));
    /* The constructor: -1.0 into the game-time deadline +0x8a4d8, the check, the interval and the hold. */
    assert(!memcmp(
            X4P(HZC_INIT),
            "\x49\xbd\x00\x00\x00\x00\x00\x00\xf0\xbf\x4c\x89\xae\xd8\xa4\x08\x00\x4c\x89\xae\xe0\xa4\x08\x00",
            24));
    X4P(HZC_BLOCK + 0x100)[0] ^= 1;
    assert(!hzc_pins());
    X4P(HZC_BLOCK + 0x100)[0] ^= 1;
    X4P(HZC_INIT + 0x10)[0] ^= 1;
    assert(!hzc_pins());
    X4P(HZC_INIT + 0x10)[0] ^= 1;
    X4P(HZC_CLOCK + 0x10)[0] ^= 1;
    assert(!hzc_pins());
    X4P(HZC_CLOCK + 0x10)[0] ^= 1;
    assert(hzc_pins());
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    test_pt_reset();
    hzc_reset();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    *(void **)(X4P(PT_ENTRY)) = X4P(PT_MOVE);
    assert(!hzc_arm() && !strcmp(hzc_stage, "timer"));
    assert(pt_arm() && hzc_arm() && hzc_installed && pt_hazard_before == hzc_before &&
           pt_hazard_after == hzc_after && hzc_check() && hzc_arm());
    X4P(HZC_BLOCK + 0x40)[0] ^= 1;
    assert(!hzc_check() && !strcmp(hzc_stage, "block_changed"));
    X4P(HZC_BLOCK + 0x40)[0] ^= 1;
    hzc_failures = 0;
    assert(hzc_check());
    hzc_restore();
    pt_restore();
    assert(hzc_restored && !hzc_installed && !pt_hazard_before && pt_restored &&
           *(void **)(X4P(PT_ENTRY)) == X4P(PT_MOVE));
    test_pt_reset();
    hzc_reset();
    hzc_restored = 0;
    hzc_stage = "idle";
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("hazard check native block (real-time clock, check, signal, interval, hold, re-arm, click draw), constructor, pins, tamper refusals and arm/check/restore verified");
}

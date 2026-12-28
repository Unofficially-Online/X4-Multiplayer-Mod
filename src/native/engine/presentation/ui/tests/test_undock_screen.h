/* An undock's UI events on the undocking player's screen only (presentation/ui/undock_screen.h): which raises go to which
 * client's UI, the counters, the stubs' place, and the pins against X4's image. No native code runs; the open scope is
 * given by the test. */
static unsigned test_udscr_raised, test_udscr_scope;
static void *test_udscr_events, *test_udscr_name;
static uint64_t test_udscr_original(void *events, void *name) {
    ++test_udscr_raised;
    test_udscr_events = events;
    test_udscr_name = name;
    return 7;
}
static unsigned test_udscr_scope_of(void) {
    return test_udscr_scope;
}
static unsigned test_udscr_plans[3];
static void *test_udscr_controller;
static void test_udscr_plan0(void *c) {
    ++test_udscr_plans[0];
    test_udscr_controller = c;
}
static void test_udscr_plan1(void *c) {
    ++test_udscr_plans[1];
    test_udscr_controller = c;
}
static void test_udscr_plan2(void *c) {
    ++test_udscr_plans[2];
    test_udscr_controller = c;
}
static void test_undock_screen(void) {
    static unsigned char fake[0x40];
    char name[] = "playerUndock";
    void *const events = (void *)fake;
    unsigned char *const saved_base = pnat_base;
    const unsigned saved_slot = stats.slot;
    pnat_base = fake;
    udscr_scope_test = test_udscr_scope_of;
    test_udscr_raised = 0;
    memset((void *)udscr_shown, 0, sizeof(udscr_shown));
    memset((void *)udscr_held, 0, sizeof(udscr_held));
    const uintptr_t base = (uintptr_t)fake, undock = X4B(base, UDSCR_UNDOCK_RET),
                    undocked = X4B(base, UDSCR_UNDOCKED_RET), getup = X4B(base, UDSCR_GETUP_RET);
    assert(udscr_site(undock, base) == UDSCR_UNDOCK && udscr_site(undocked, base) == UDSCR_UNDOCKED &&
           udscr_site(base + 0x1234, base) == UDSCR_OTHER);
    assert(udscr_site(getup, base) == UDSCR_GETUP && udscr_site(getup + 1, base) == UDSCR_OTHER);
    /* Any other caller's event is X4's: on every client, whatever scope is open, not counted. */
    for (unsigned own = 1; own <= 3; own++) {
        for (unsigned scope = 0; scope <= 3; scope++) {
            stats.slot = own;
            test_udscr_scope = scope;
            assert(udscr_raise_impl(test_udscr_original, base + 0x1234, events, name) == 7 &&
                   test_udscr_events == events && test_udscr_name == name);
        }
    }
    assert(test_udscr_raised == 12 && !udscr_shown[UDSCR_UNDOCK] && !udscr_held[UDSCR_UNDOCK] &&
           !udscr_shown[UDSCR_OTHER] && !udscr_held[UDSCR_OTHER]);
    /* Slot 1's undock runs with no scope open: its client shows it, the others hold it (player 2's dock menu stays). */
    test_udscr_raised = 0;
    test_udscr_scope = 0;
    stats.slot = 1;
    assert(udscr_raise_impl(test_udscr_original, undock, events, name) == 7 && test_udscr_raised == 1);
    stats.slot = 2;
    assert(udscr_raise_impl(test_udscr_original, undock, events, name) == 0 && test_udscr_raised == 1);
    stats.slot = 3;
    assert(udscr_raise_impl(test_udscr_original, undock, events, name) == 0 && test_udscr_raised == 1);
    /* Slot 2's undock runs in slot 2's scope: only slot 2's client shows it. The undock's end alike. */
    test_udscr_scope = 2;
    stats.slot = 2;
    assert(udscr_raise_impl(test_udscr_original, undock, events, name) == 7 && test_udscr_raised == 2);
    stats.slot = 1;
    assert(udscr_raise_impl(test_udscr_original, undock, events, name) == 0 && test_udscr_raised == 2);
    stats.slot = 1;
    assert(udscr_raise_impl(test_udscr_original, undocked, events, name) == 0 && test_udscr_raised == 2);
    stats.slot = 2;
    assert(udscr_raise_impl(test_udscr_original, undocked, events, name) == 7 && test_udscr_raised == 3);
    test_udscr_scope = 0;
    stats.slot = 1;
    assert(udscr_raise_impl(test_udscr_original, undocked, events, name) == 7 && test_udscr_raised == 4);
    stats.slot = 2;
    assert(udscr_raise_impl(test_udscr_original, undocked, events, name) == 0 && test_udscr_raised == 4);
    assert(udscr_shown[UDSCR_UNDOCK] == 2 && udscr_held[UDSCR_UNDOCK] == 3 &&
           udscr_shown[UDSCR_UNDOCKED] == 2 && udscr_held[UDSCR_UNDOCKED] == 2);
    /* A stand-up alike, every player against every client (player 1's has no scope): shown on its own client alone. */
    {
        static const unsigned players[4] = {1, 2, 3, 8};
        for (unsigned i = 0; i < 4; i++) {
            for (unsigned j = 0; j < 4; j++) {
                const unsigned before = test_udscr_raised;
                test_udscr_scope = players[i] == 1 ? 0 : players[i];
                stats.slot = players[j];
                assert(udscr_raise_impl(test_udscr_original, getup, events, name) == (i == j ? 7u : 0u) &&
                       test_udscr_raised == before + (i == j));
            }
        }
        test_udscr_raised = 4;
        assert(udscr_shown[UDSCR_GETUP] == 4 && udscr_held[UDSCR_GETUP] == 12);
    }
    /* The game plan (sits, on foot, stands up) alike; a client of slot 2..N that presents nothing keeps X4's. */
    {
        static const unsigned players[4] = {1, 2, 3, 8};
        const int was_active = pres_active, was_hud = pres_walk_hud, was_state = pres_plan_state;
        const unsigned was_slot = pres_slot;
        udscr_plan_fn was[3];
        memcpy(was, udscr_plan_original, sizeof(was));
        udscr_plan_original[0] = test_udscr_plan0;
        udscr_plan_original[1] = test_udscr_plan1;
        udscr_plan_original[2] = test_udscr_plan2;
        udscr_plan_shown = udscr_plan_held = 0;
        memset(test_udscr_plans, 0, sizeof(test_udscr_plans));
        pres_active = 1;
        pres_walk_hud = 1;
        pres_plan_state = 1;
        for (unsigned i = 0; i < 4; i++) {
            for (unsigned j = 0; j < 4; j++) {
                test_udscr_scope = players[i] == 1 ? 0 : players[i];
                stats.slot = players[j];
                pres_slot = players[j] >= 2 ? players[j] : 0;
                for (unsigned w = 0; w < 3; w++) {
                    const unsigned before = test_udscr_plans[w];
                    udscr_plan_ours[w](fake);
                    assert(test_udscr_plans[w] == before + (i == j) && test_udscr_controller == (void *)fake);
                    test_udscr_controller = (void *)fake;
                }
            }
        }
        assert(udscr_plan_shown == 12 && udscr_plan_held == 36 && test_udscr_plans[0] == 4 &&
               test_udscr_plans[1] == 4 && test_udscr_plans[2] == 4);
        /* player 1's change on client 2: not presenting, presenting another way, the plan left to X4: X4's own, as before */
        test_udscr_scope = 0;
        stats.slot = 2;
        pres_slot = 2;
        pres_active = 0;
        udscr_plan_ours[2](fake);
        pres_active = 1;
        pres_walk_hud = 0;
        udscr_plan_ours[2](fake);
        pres_walk_hud = 1;
        pres_plan_state = -1;
        udscr_plan_ours[2](fake);
        assert(test_udscr_plans[2] == 7);
        pres_plan_state = 1;
        udscr_plan_ours[2](fake);
        assert(test_udscr_plans[2] == 7);
        /* ...and on client 1, whoever presents nothing there: another slot's change is held all the same (the reverse case) */
        pres_active = 0;
        pres_slot = 0;
        stats.slot = 1;
        test_udscr_scope = 2;
        udscr_plan_ours[0](fake);
        assert(test_udscr_plans[0] == 4);
        test_udscr_scope = 0;
        udscr_plan_ours[0](fake);
        assert(test_udscr_plans[0] == 5);
        /* the vtable's entries 1..3, all or none */
        {
            void *vtable[5] = {(void *)1, (void *)test_udscr_plan0, (void *)test_udscr_plan1,
                               (void *)test_udscr_plan2, (void *)2};
            assert(udscr_plan_swap(vtable, udscr_plan_original, udscr_plan_ours, 0) &&
                   vtable[0] == (void *)1 && vtable[4] == (void *)2);
            for (unsigned w = 0; w < 3; w++) {
                assert(vtable[1 + w] == (void *)udscr_plan_ours[w]);
            }
            assert(!udscr_plan_swap(vtable, udscr_plan_original, udscr_plan_ours, 0) &&
                   udscr_plan_swap(vtable, udscr_plan_ours, udscr_plan_original, 0));
            vtable[3] = (void *)3; /* another's function in the last one: the first two stay X4's */
            assert(!udscr_plan_swap(vtable, udscr_plan_original, udscr_plan_ours, 0) &&
                   vtable[1] == (void *)test_udscr_plan0 && vtable[2] == (void *)test_udscr_plan1 &&
                   vtable[3] == (void *)3);
        }
        pres_active = was_active;
        pres_walk_hud = was_hud;
        pres_plan_state = was_state;
        pres_slot = was_slot;
        memcpy(udscr_plan_original, was, sizeof(was));
    }
    char status[320];
    assert(udscr_status(status, sizeof(status)) > 0);
    {
        char want[320];
        snprintf(want, sizeof(want), "installed=0 why=- undock=2/3 undocked=2/2 getup=4/12 plan=0/%lld/%lld",
                 (long long)udscr_plan_shown, (long long)udscr_plan_held);
        assert(!strcmp(status, want));
    }
    udscr_plan_shown = udscr_plan_held = 0;
    /* The wrapper with the test's raise in X4's place: called from here, another caller's event. */
    udscr_original_test = test_udscr_original;
    stats.slot = 2;
    test_udscr_scope = 0;
    assert(udscr_raise(events, name) == 7 && test_udscr_raised == 5);
    /* The raise's entry lies in one 16-byte block (the atomic patch writes no more); stub and trampoline in their slots
     * of the near page; each site's call inside its pinned chunk. */
    assert(((UDSCR_RAISE + 4u) & ~15u) == (UDSCR_RAISE & ~15u) && sizeof(udscr_head) == 5);
    assert(UDSCR_TRAMPOLINE == UDSCR_STUB + 0x20 && UDSCR_TRAMPOLINE + 0x20 <= PVIEW_PAGE);
    assert(UDSCR_UNDOCK_RET - 5u >= UDSCR_UNDOCK_PIN &&
           UDSCR_UNDOCK_RET <= UDSCR_UNDOCK_PIN + UDSCR_UNDOCK_PIN_SIZE);
    assert(UDSCR_GETUP_RET - 5u >= UDSCR_GETUP_PIN &&
           UDSCR_GETUP_RET <= UDSCR_GETUP_PIN + UDSCR_GETUP_PIN_SIZE);
    assert(UDSCR_UNDOCKED_RET - 5u >= UDSCR_UNDOCKED_PIN &&
           UDSCR_UNDOCKED_RET <= UDSCR_UNDOCKED_PIN + UDSCR_UNDOCKED_PIN_SIZE);
    udscr_original_test = NULL;
    udscr_scope_test = NULL;
    pnat_base = saved_base;
    stats.slot = saved_slot;
    memset((void *)udscr_shown, 0, sizeof(udscr_shown));
    memset((void *)udscr_held, 0, sizeof(udscr_held));
    printf("undock screen: an undock's UI events on the undocking slot's client only; tests PASS\n");
}
/* The pins against X4's image: as shipped they hold; one byte changed in a chunk, a name, or the raise's head: refused. */
static void test_undock_screen_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *at =
            VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(at);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread(at + section.VirtualAddress, 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    assert(udscr_pins(at));
    static const uint32_t touched[9] = {
            UDSCR_UNDOCK_PIN + 7u,    UDSCR_UNDOCKED_PIN + 0x30u, UDSCR_UNDOCKED_NAME + 6u,
            UDSCR_RAISE + 2u,         UDSCR_GETUP_PIN + 0x20u,    UDSCR_GETUP_NAME + 6u,
            UDSCR_PLAN_STAND + 0x25u, PRES_PLAN_COCKPIT + 0x21u,  PRES_PLAN_FIRSTPERSON + 0x21u};
    for (unsigned i = 0; i < 9; i++) {
        X4B(at, touched[i])[0] ^= 0x20;
        assert(!udscr_pins(at));
        X4B(at, touched[i])[0] ^= 0x20;
    }
    assert(udscr_pins(at));
    /* the vtable's three entries are the three handlers (the file's pointers are for the image's preferred base) */
    for (unsigned i = 0; i < 3; i++) {
        uint64_t entry = 0;
        memcpy(&entry, X4B(at, UDSCR_PLAN_VTABLE) + 8u * (1u + i), 8);
        assert(entry - nt.OptionalHeader.ImageBase == x4_rva(udscr_plan_rva[i]));
    }
    VirtualFree(at, 0, MEM_RELEASE);
    printf("undock screen native image: the raise, the three sites and names, the game plan's handlers and entries pinned; tests PASS\n");
}

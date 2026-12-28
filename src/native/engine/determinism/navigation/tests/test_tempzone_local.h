/* A temporary zone is the simulation's (determinism/navigation/tempzone_local.h): which CreateTempZone calls
 * make a zone, what GetZoneAt and the other UI callers get instead, which use stamps are skipped, the
 * counters and the course mark, the stubs' place, and the pins against X4's image. No native code runs: X4's
 * two functions and the caller's kind are the test's. */
static unsigned test_tzl_created, test_tzl_stamped, test_tzl_is_local;
static void *test_tzl_sector_seen;
static int64_t test_tzl_made_zone;
static int64_t *test_tzl_create(void *sector, int64_t *zone, const void *pose) {
    (void)pose;
    ++test_tzl_created;
    test_tzl_sector_seen = sector;
    if (zone) {
        *zone = test_tzl_made_zone;
    }
    return zone;
}
static uint64_t test_tzl_stamp(void *zone) {
    (void)zone;
    ++test_tzl_stamped;
    return 5;
}
static int test_tzl_local_of(void) {
    return (int)test_tzl_is_local;
}
static void test_tempzone_local(void) {
    static unsigned char fake[0x10];
    unsigned char sector[0x20];
    int64_t zone = 0x1234;
    const unsigned char pose[0x40] = {0};
    unsigned char *const saved_image = image;
    image = fake;
    tzl_local_test = test_tzl_local_of;
    test_tzl_created = test_tzl_stamped = 0;
    test_tzl_made_zone = 0x7777;
    memset((void *)tzl_local_creates, 0, sizeof(tzl_local_creates));
    tzl_stamps_skipped = tzl_sim_creates = 0;
    tzl_course_sector = tzl_course_seq = 0;
    const uint64_t sector_id = 0x729;
    memset(sector, 0, sizeof(sector));
    memcpy(sector + 8, &sector_id, 8);
    const uintptr_t base = (uintptr_t)fake;
    assert(tzl_site(base + TZL_ZONE_AT_RET, base) == TZL_SITE_ZONE_AT &&
           tzl_site(base + TZL_MAP_RET, base) == TZL_SITE_MAP &&
           tzl_site(base + TZL_ROUTE_RET, base) == TZL_SITE_ROUTE &&
           tzl_site(base + TZL_PLOT_RET, base) == TZL_SITE_PLOT &&
           tzl_site(base + 0x1234, base) == TZL_SITE_OTHER);
    /* Off (not armed): every call is X4's, nothing counted. */
    InterlockedExchange(&tzl_on, 0);
    test_tzl_is_local = 1;
    assert(tzl_create_impl(test_tzl_create, base + TZL_ZONE_AT_RET, sector, &zone, pose) == &zone &&
           zone == 0x7777 && test_tzl_created == 1);
    assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, (void *)&zone, NULL) == 5 &&
           test_tzl_stamped == 1);
    assert(!tzl_local_creates[TZL_SITE_ZONE_AT] && !tzl_stamps_skipped && !tzl_sim_creates);
    InterlockedExchange(&tzl_on, 1);
    /* The simulation's calls: X4 makes the zone and stamps its use, whoever asks. */
    test_tzl_is_local = 0;
    zone = 0;
    static const uint32_t froms[6] = {TZL_ZONE_AT_RET, TZL_MAP_RET,      TZL_ROUTE_RET,
                                      TZL_PLOT_RET,    TZL_FINDMAKE_RET, 0x1234u};
    for (unsigned i = 0; i < 6; i++) {
        zone = 0;
        assert(tzl_create_impl(test_tzl_create, base + froms[i], sector, &zone, pose) == &zone &&
               zone == 0x7777 && test_tzl_sector_seen == sector);
    }
    assert(test_tzl_created == 7 && tzl_sim_creates == 6);
    assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, (void *)&zone, NULL) == 5 &&
           test_tzl_stamped == 2 && !tzl_stamps_skipped);
    /* ...but the objective route's (its call of the find-or-create on the stack): the sector
     * in the simulation's frame too, and FindZoneAt's stamp under it skipped; at another
     * site the flag changes nothing. */
    tzl_objective_test = 1;
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + TZL_FINDMAKE_RET, sector, &zone, pose) == &zone &&
           zone == (int64_t)(uintptr_t)sector);
    zone = 0;
    assert(tzl_create_impl(test_tzl_create, base + TZL_MAP_RET, sector, &zone, pose) == &zone &&
           zone == 0x7777);
    assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, (void *)&zone, NULL) == 0 &&
           test_tzl_stamped == 2 && tzl_stamps_skipped == 1);
    tzl_objective_test = 0;
    assert(test_tzl_created == 8 && tzl_sim_creates == 7 && tzl_local_creates[TZL_SITE_OBJECTIVE] == 1 &&
           !tzl_course_seq);
    /* This client's own calls. GetZoneAt is handed the sector itself (it answers the sector, the offset in
     * its frame), and the course mark names it; so is the objective route's find-or-create (no mark); the
     * order display and the route search get none; the build placement, another find-or-create and an unknown
     * caller X4's zone (counted); FindZoneAt's stamp is skipped; another stamp is X4's. */
    test_tzl_is_local = 1;
    stats.issued = 4321;
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + TZL_ZONE_AT_RET, sector, &zone, pose) == &zone &&
           zone == (int64_t)(uintptr_t)sector);
    assert(test_tzl_created == 8 && tzl_local_creates[TZL_SITE_ZONE_AT] == 1 && tzl_course_sector == 0x729 &&
           tzl_course_seq == 1);
    tzl_objective_test = 1;
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + TZL_FINDMAKE_RET, sector, &zone, pose) == &zone &&
           zone == (int64_t)(uintptr_t)sector);
    assert(test_tzl_created == 8 && tzl_local_creates[TZL_SITE_OBJECTIVE] == 2 && tzl_course_seq == 1);
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + TZL_MAP_RET, sector, &zone, pose) == &zone &&
           zone == 0); /* the objective flag only counts at the find-or-create */
    tzl_objective_test = 0;
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + TZL_FINDMAKE_RET, sector, &zone, pose) == &zone &&
           zone == 0x7777); /* another find-or-create: X4's */
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + TZL_ROUTE_RET, sector, &zone, pose) == &zone && zone == 0);
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + TZL_PLOT_RET, sector, &zone, pose) == &zone &&
           zone == 0); /* local build plot placement: refused (never mutates live simulation sector) */
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + 0x1234, sector, &zone, pose) == &zone &&
           zone == 0x7777); /* unknown: X4's */
    assert(test_tzl_created == 10 && tzl_course_seq == 1);
    /* Simulation-frame replay of build plot placement (not local) goes through sim_creates -> X4's. */
    test_tzl_is_local = 0;
    zone = 0x55;
    assert(tzl_create_impl(test_tzl_create, base + TZL_PLOT_RET, sector, &zone, pose) == &zone &&
           zone == 0x7777 && test_tzl_created == 11 && tzl_sim_creates == 8);
    test_tzl_is_local = 1;
    assert(tzl_local_creates[TZL_SITE_MAP] == 1 && tzl_local_creates[TZL_SITE_ROUTE] == 1 &&
           tzl_local_creates[TZL_SITE_PLOT] == 1 && tzl_local_creates[TZL_SITE_OTHER] == 1 &&
           tzl_local_creates[TZL_SITE_FINDMAKE] == 1);
    assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, (void *)&zone, NULL) == 0 &&
           test_tzl_stamped == 2 && tzl_stamps_skipped == 2);
    assert(tzl_stamp_impl(test_tzl_stamp, base + 0x4444, (void *)&zone, NULL) == 5 && test_tzl_stamped == 3 &&
           tzl_stamps_skipped == 2);
    /* No sector: X4's, the mark as it was; no zone pointer to write: X4's, not counted as local. */
    unsigned char *const unreadable = NULL;
    zone = 0;
    assert(tzl_create_impl(test_tzl_create, base + TZL_ZONE_AT_RET, unreadable, &zone, pose) == &zone &&
           zone == 0x7777 && tzl_course_seq == 1);
    assert(tzl_create_impl(test_tzl_create, base + TZL_ZONE_AT_RET, sector, NULL, pose) == NULL &&
           test_tzl_created == 13);
    char status[360];
    assert(tzl_status(status, sizeof(status)) > 0);
    assert(strstr(
            status,
            "installed=0 intact=1 on=1 why=- sector=zone_at:2,objective:2 refused=map:1,route:1,plot:1 x4=findmake:1,other:1 stamps=2 found=zone_at:0,objective:0 sim=9 course=729/1 last=zone_at@4321"));
    /* A temporary zone FindZoneAt found (its stamp; the slot is FindZoneAt's): for this client's
     * GetZoneAt answered as none, and GetZoneAt's CreateTempZone call next is handed the sector even
     * where the caller test would now say otherwise (the hand-over, once); for the objective route's
     * find-or-create, as none in any context (its create then gets the sector by the objective rule).
     * Another finder, another site, a slot that does not hold the zone, the simulation's own lookups and
     * a module that is off: the slot as found. */
    {
        int64_t found = 0x9999;
        void *const fzone = (void *)(uintptr_t)0x9999;
        const unsigned stamped = test_tzl_stamped;
        const LONG64 skipped = tzl_stamps_skipped;
        test_tzl_is_local = 1;
        tzl_finder_test = TZL_FINDER_ZONE_AT;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 0 && found == 0 &&
               tzl_found[TZL_FINDER_ZONE_AT] == 1);
        assert(tzl_handoff == (LONG)GetCurrentThreadId() && tzl_stamps_skipped == skipped + 1 &&
               test_tzl_stamped == stamped);
        test_tzl_is_local = 0;
        tzl_finder_test = TZL_FINDER_OTHER;
        zone = 0;
        assert(tzl_create_impl(test_tzl_create, base + TZL_ZONE_AT_RET, sector, &zone, pose) == &zone &&
               zone == (int64_t)(uintptr_t)sector);
        assert(!tzl_handoff && tzl_course_seq == 2 && tzl_local_creates[TZL_SITE_ZONE_AT] == 3);
        zone = 0;
        assert(tzl_create_impl(test_tzl_create, base + TZL_ZONE_AT_RET, sector, &zone, pose) == &zone &&
               zone == 0x7777); /* once only */
        test_tzl_is_local = 1;
        tzl_finder_test = TZL_FINDER_ZONE_AT;
        found = 0x9999;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 0 && !found &&
               tzl_handoff);
        zone = 0x55;
        assert(tzl_create_impl(test_tzl_create, base + TZL_MAP_RET, sector, &zone, pose) == &zone &&
               zone == 0 && tzl_handoff); /* not GetZoneAt's call */
        InterlockedExchange(&tzl_handoff, 0);
        test_tzl_is_local = 0;
        tzl_objective_test = 1;
        tzl_finder_test = TZL_FINDER_FINDMAKE;
        found = 0x9999;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 0 && found == 0 &&
               tzl_found[TZL_FINDER_FINDMAKE] == 1 && !tzl_handoff);
        tzl_finder_test = TZL_FINDER_ZONE_AT; /* the objective flag alone does not empty GetZoneAt's find */
        found = 0x9999;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 0 &&
               found == 0x9999);
        tzl_objective_test = 0;
        test_tzl_is_local = 1;
        tzl_finder_test =
                TZL_FINDER_FINDMAKE; /* another find-or-create of this client's: its zone as found, unstamped */
        found = 0x9999;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 0 &&
               found == 0x9999);
        tzl_finder_test = TZL_FINDER_OTHER;
        found = 0x9999;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 0 &&
               found == 0x9999);
        tzl_finder_test = TZL_FINDER_ZONE_AT;
        found = 0x8888;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 0 &&
               found == 0x8888); /* not the zone's slot */
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, NULL) == 0);
        found = 0x9999;
        assert(tzl_stamp_impl(test_tzl_stamp, base + 0x4444, fzone, &found) == 5 &&
               found == 0x9999); /* another stamp */
        test_tzl_is_local = 0;
        found = 0x9999;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 5 &&
               found == 0x9999); /* the simulation's */
        test_tzl_is_local = 1;
        InterlockedExchange(&tzl_on, 0);
        found = 0x9999;
        assert(tzl_stamp_impl(test_tzl_stamp, base + TZL_FIND_STAMP_RET, fzone, &found) == 5 &&
               found == 0x9999); /* off */
        InterlockedExchange(&tzl_on, 1);
        assert(tzl_found[TZL_FINDER_ZONE_AT] == 2 && tzl_found[TZL_FINDER_FINDMAKE] == 1 && !tzl_handoff);
        assert(tzl_status(status, sizeof(status)) > 0 &&
               strstr(status, " stamps=10 found=zone_at:2,objective:1 sim="));
        tzl_finder_test = TZL_FINDER_OTHER;
        test_tzl_is_local = 1;
    }
    /* The hooks with the test's functions in X4's place: called from here, an unknown caller's
     * (X4's zone, no stamp skipped). */
    tzl_create_test = test_tzl_create;
    tzl_stamp_test = test_tzl_stamp;
    zone = 0x55;
    assert(tzl_create_hook(sector, &zone, pose) == &zone && zone == 0x7777 &&
           tzl_local_creates[TZL_SITE_OTHER] == 2);
    assert(tzl_stamp_hook(&zone, NULL) == 5);
    test_tzl_is_local = 0;
    zone = 0;
    assert(tzl_create_hook(sector, &zone, pose) == &zone && zone == 0x7777);
    /* Both entries lie in one 16-byte block each (the atomic patch writes no more); stubs and trampolines on
     * the page; the GetZoneAt and FindZoneAt calls inside their pinned functions; CreateTempZone's pin ends
     * before the solver init's allocation site in it (its window begins at 0x7876d2). */
    assert(((TZL_CREATE + 4u) & ~15u) == (TZL_CREATE & ~15u) &&
           ((TZL_STAMP + 4u) & ~15u) == (TZL_STAMP & ~15u));
    assert(TZL_CREATE_TRAMPOLINE >= TZL_CREATE_STUB + 14u &&
           TZL_STAMP_STUB >= TZL_CREATE_TRAMPOLINE + sizeof(tzl_create_head) + 14u &&
           TZL_STAMP_TRAMPOLINE >= TZL_STAMP_STUB + sizeof(tzl_stamp_stub_head) + 14u &&
           TZL_STAMP_TRAMPOLINE + sizeof(tzl_stamp_head) + 14u <= 0x80u);
    assert(TZL_ZONE_AT_RET - 5u >= TZL_ZONE_AT && TZL_ZONE_AT_RET <= TZL_ZONE_AT + TZL_ZONE_AT_SIZE);
    assert(TZL_FIND_STAMP_RET - 5u >= TZL_FIND && TZL_FIND_STAMP_RET <= TZL_FIND + TZL_FIND_SIZE);
    assert(TZL_ZONE_AT_FIND_RET - 5u >= TZL_ZONE_AT && TZL_ZONE_AT_FIND_RET < TZL_ZONE_AT_RET &&
           TZL_FINDMAKE_FIND_RET - 5u >= TZL_FINDMAKE && TZL_FINDMAKE_FIND_RET < TZL_FINDMAKE_RET &&
           TZL_FIND_SLOT > TZL_FIND && TZL_FIND_STAMP_CALL + 8u == TZL_FIND_STAMP_RET);
    /* FindZoneAt's caller is the frame right above the stamp's return, nothing further up. */
    {
        const uint32_t f1[4] = {0x1111u, TZL_FIND_STAMP_RET, TZL_ZONE_AT_FIND_RET, 0x2222u},
                       f2[3] = {TZL_FIND_STAMP_RET, TZL_FINDMAKE_FIND_RET, TZL_OBJECTIVE_RET},
                       f3[4] = {TZL_FIND_STAMP_RET, 0x3333u, TZL_ZONE_AT_FIND_RET, TZL_FINDMAKE_FIND_RET},
                       f4[2] = {TZL_ZONE_AT_FIND_RET, TZL_FIND_STAMP_RET};
        assert(tzl_finder_of(f1, 4) == TZL_FINDER_ZONE_AT && tzl_finder_of(f2, 3) == TZL_FINDER_FINDMAKE &&
               tzl_finder_of(f3, 4) == TZL_FINDER_OTHER && tzl_finder_of(f4, 2) == TZL_FINDER_OTHER &&
               tzl_finder_of(f1, 0) == TZL_FINDER_OTHER);
    }
    assert(TZL_CREATE + TZL_CREATE_PIN <= 0x7876d2u && TZL_FIND == TZ_ZONE_AT &&
           TZL_FIND_SIZE == TZ_ZONE_AT_SIZE && !strcmp(TZL_FIND_SHA, TZ_ZONE_AT_SHA));
    /* The arming refuses without the local lists, off the UI thread and on an image it does not know; the intact check holds
     * while nothing is installed. */
    {
        const LONG was = rid_local_on;
        const DWORD ui = ui_thread;
        image = NULL;
        assert(!tzl_arm() && !strcmp(tzl_why, "no_image"));
        image = fake;
        ui_thread = GetCurrentThreadId() + 1u;
        assert(!tzl_arm() && !strcmp(tzl_why, "thread"));
        ui_thread = GetCurrentThreadId();
        InterlockedExchange(&rid_local_on, 0);
        assert(!tzl_arm() && !strcmp(tzl_why, "needs_runtime_ids_local") && !tzl_installed);
        InterlockedExchange(&rid_local_on, was);
        ui_thread = ui;
        assert(tzl_intact());
    }
    tzl_create_test = NULL;
    tzl_stamp_test = NULL;
    tzl_local_test = NULL;
    tzl_objective_test = 0;
    tzl_finder_test = 0;
    image = saved_image;
    stats.issued = 0;
    tzl_why = "-";
    memset((void *)tzl_found, 0, sizeof(tzl_found));
    InterlockedExchange(&tzl_handoff, 0);
    InterlockedExchange(&tzl_on, 0);
    InterlockedExchange(&tzl_last_site, -1);
    tzl_last_tick = 0;
    memset((void *)tzl_local_creates, 0, sizeof(tzl_local_creates));
    tzl_stamps_skipped = tzl_sim_creates = 0;
    tzl_course_sector = tzl_course_seq = 0;
    printf("tempzone local: no temporary zone made, found for a course or stamped for this client's display; GetZoneAt answers the sector; tests PASS\n");
}
/* The pins against X4's image: as shipped they hold; one byte changed in any pinned function
 * or at either call site: refused. */
static void test_tempzone_local_native_image(const char *path) {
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
    assert(tzl_pins(at));
    /* The callers this module counts apart call CreateTempZone right before their return address. */
    static const uint32_t rets[5] = {TZL_ZONE_AT_RET, TZL_MAP_RET, TZL_ROUTE_RET, TZL_PLOT_RET,
                                     TZL_FINDMAKE_RET};
    for (unsigned i = 0; i < 5; i++) {
        int32_t rel;
        memcpy(&rel, X4B(at, rets[i] - 4u), 4);
        assert(X4B(at, rets[i] - 5u)[0] == 0xe8 && X4REL(rets[i], rel) == TZL_CREATE);
    }
    {
        int32_t rel;
        memcpy(&rel, X4B(at, TZL_OBJECTIVE_RET - 4u), 4);
        assert(X4B(at, TZL_OBJECTIVE_RET - 5u)[0] == 0xe8 && X4REL(TZL_OBJECTIVE_RET, rel) == TZL_FINDMAKE);
    }
    assert(TZL_OBJECTIVE_RET > TZL_OBJECTIVE_PIN &&
           TZL_OBJECTIVE_RET <= TZL_OBJECTIVE_PIN + TZL_OBJECTIVE_PIN_SIZE);
    /* GetZoneAt's and the find-or-create's calls of FindZoneAt; FindZoneAt's slot in rdi from its entry to the stamp's call. */
    {
        int32_t rel;
        memcpy(&rel, X4B(at, TZL_ZONE_AT_FIND_RET - 4u), 4);
        assert(X4B(at, TZL_ZONE_AT_FIND_RET - 5u)[0] == 0xe8 && X4REL(TZL_ZONE_AT_FIND_RET, rel) == TZL_FIND);
    }
    {
        int32_t rel;
        memcpy(&rel, X4B(at, TZL_FINDMAKE_FIND_RET - 4u), 4);
        assert(X4B(at, TZL_FINDMAKE_FIND_RET - 5u)[0] == 0xe8 &&
               X4REL(TZL_FINDMAKE_FIND_RET, rel) == TZL_FIND);
    }
    assert(!memcmp(X4B(at, TZL_FIND_SLOT), tzl_find_slot, 3) &&
           !memcmp(X4B(at, TZL_FIND_STAMP_CALL), tzl_find_stamp_load, 3));
    static const uint32_t touched[11] = {
            TZL_CREATE + 0x30u,         TZL_CREATE + 1u,           TZL_ZONE_AT_RET - 3u,
            TZL_FIND + 0x40u,           TZL_FIND_STAMP_RET - 2u,   TZL_STAMP + 3u,
            TZL_FINDMAKE_RET - 2u,      TZL_OBJECTIVE_PIN + 0x13u, TZL_ZONE_AT_FIND_RET - 3u,
            TZL_FINDMAKE_FIND_RET - 2u, TZL_FIND_SLOT + 2u};
    for (unsigned i = 0; i < 11; i++) {
        X4B(at, touched[i])[0] ^= 0x20;
        assert(!tzl_pins(at));
        X4B(at, touched[i])[0] ^= 0x20;
    }
    assert(tzl_pins(at));
    VirtualFree(at, 0, MEM_RELEASE);
    printf("tempzone local native image: CreateTempZone, GetZoneAt, FindZoneAt and its slot, the stamp, the find-or-create, five callers, both finds and the objective route's call pinned; tests PASS\n");
}

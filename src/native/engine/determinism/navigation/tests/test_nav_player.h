/* native_gate_nav_player: the player's controller through the nav cadence
 * bracket (probe init, counts, its own rows), arming refusals, the entry CAS,
 * tick checks, restore, and the pinned PlayerController::vfunc33 sites. */
static double test_np_seen_due;
static unsigned test_np_original_calls;
static uint64_t *test_np_word;
/* Stands in for PlayerController::vfunc33: records the probe deadline it found,
 * then refreshes it to now + 1.5 and draws once from the word. */
static void test_np_original(void *self, double time) {
    unsigned char *probe = NULL;
    memcpy(&probe, (unsigned char *)self + 0x48, 8);
    ++test_np_original_calls;
    if (probe) {
        memcpy(&test_np_seen_due, probe + 0x3e0, 8);
        double next = time + 1.5;
        memcpy(probe + 0x3e0, &next, 8);
    }
    if (test_np_word) {
        *test_np_word = *test_np_word * 6364136223846793005ULL + 1442695040888963407ULL;
    }
}
/* Stands in for the controller's vfunc49 (assist): the answer and its calls. */
static unsigned char test_np_assist_answer;
static unsigned test_np_assist_calls;
static unsigned char test_np_assist(void *self, unsigned char argument) {
    (void)self;
    assert(!argument);
    ++test_np_assist_calls;
    return test_np_assist_answer;
}
static void test_np_reset(void) {
    nav_player_installed = nav_player_restored = nav_player_seen = 0;
    nav_player_calls = nav_player_failures = 0;
    nav_player_admitted = nav_player_manual = nav_player_parked = nav_player_scoped = nav_player_unscoped =
            nav_player_drawn = nav_player_rows = nav_player_unmapped = 0;
    nav_player_tick = UINT64_MAX;
    nav_player_frame_admitted = 0;
    nav_player_stage = "idle";
    nav_player_original_override = NULL;
    nav_player_assist_override = test_np_assist;
    test_np_assist_answer = 0;
    test_np_assist_calls = 0;
}
/* The flags the authority test reads (image) and the ship's +0xd1. */
static void test_np_flags(uint64_t autopilot, unsigned char flight, unsigned char highway,
                          unsigned char *ship, unsigned char own) {
    memcpy(X4P(NAV_PLAYER_AUTOPILOT), &autopilot, 8);
    X4P(NAV_PLAYER_FLIGHT)[0] = flight;
    X4P(NAV_PLAYER_HIGHWAY)[0] = highway;
    if (ship) {
        ship[NAV_PLAYER_OWN] = own;
    }
}
/* vfunc33's authority test, re-stated: each way into the Agent branch, the native
 * order (assist asked only with flight control clear, the highway only after assist),
 * and an unreadable ship. */
static void test_nav_player_branch(void) {
    static unsigned char ship[0x300], controller[0x100];
    unsigned char *s = ship;
    memset(ship, 0, sizeof(ship));
    memset(controller, 0, sizeof(controller));
    memcpy(controller + 0x28, &s, 8);
    test_np_reset();
    test_np_flags(1, 1, 1, ship, 1);
    assert(nav_player_branch_of(controller) == NAV_PLAYER_AUTOPILOTED && !test_np_assist_calls);
    /* Manual flight: flight control on, the ship's own transform (+0xd1 set); assist is not asked. */
    test_np_flags(0, 1, 0, ship, 1);
    assert(nav_player_branch_of(controller) == NAV_PLAYER_MANUAL && !test_np_assist_calls);
    /* Parked controls (L1): flight control 0, assist, no highway. */
    test_np_flags(0, 0, 0, ship, 1);
    test_np_assist_answer = 1;
    assert(nav_player_branch_of(controller) == NAV_PLAYER_PARKED && test_np_assist_calls == 1);
    /* On a highway, or without assist, the +0xd1 test decides. */
    test_np_flags(0, 0, 1, ship, 1);
    assert(nav_player_branch_of(controller) == NAV_PLAYER_MANUAL && test_np_assist_calls == 2);
    test_np_flags(0, 0, 1, ship, 0);
    assert(nav_player_branch_of(controller) == NAV_PLAYER_PARKED && test_np_assist_calls == 3);
    test_np_assist_answer = 0;
    test_np_flags(0, 0, 0, ship, 1);
    assert(nav_player_branch_of(controller) == NAV_PLAYER_MANUAL && test_np_assist_calls == 4);
    test_np_flags(0, 1, 0, ship, 0);
    assert(nav_player_branch_of(controller) == NAV_PLAYER_PARKED && test_np_assist_calls == 4);
    /* No ship where the native test would read +0xd1: unreadable (-1); the autopilot needs none. */
    memset(controller + 0x28, 0, 8);
    test_np_flags(0, 1, 0, NULL, 0);
    assert(nav_player_branch_of(controller) == -1);
    test_np_flags(1, 1, 0, NULL, 0);
    assert(nav_player_branch_of(controller) == NAV_PLAYER_AUTOPILOTED);
    /* Without the override the controller's own vtable slot 49 answers. */
    static void *vtable[64];
    vtable[NAV_PLAYER_ASSIST_SLOT] = (void *)test_np_assist;
    void **v = vtable;
    memcpy(controller, &v, 8);
    memcpy(controller + 0x28, &s, 8);
    nav_player_assist_override = NULL;
    test_np_assist_answer = 1;
    test_np_assist_calls = 0;
    test_np_flags(0, 0, 0, ship, 1);
    assert(nav_player_branch_of(controller) == NAV_PLAYER_PARKED && test_np_assist_calls == 1);
    memset(controller, 0, 8);
    assert(nav_player_branch_of(controller) == -1 && test_np_assist_calls == 1); /* no vtable */
    /* An unreadable flag or ship fails the module (stop reason 95) and the original still runs once. */
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    test_np_reset();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 3;
    stats.issued = 7;
    ui_thread = GetCurrentThreadId();
    memset(controller + 0x28, 0, 8);
    test_np_flags(0, 1, 0, NULL, 0);
    test_np_original_calls = 0;
    test_np_word = NULL;
    nav_player_run(test_np_original, controller, 1.0, NULL);
    assert(test_np_original_calls == 1 && nav_player_failures == 1 && !nav_player_manual &&
           !nav_player_parked && !strcmp(nav_player_stage, "unreadable"));
    assert(!nav_player_check() && !strcmp(nav_player_stage, "unreadable"));
    test_np_flags(0, 0, 0, ship, 0);
    test_np_reset();
    nav_player_assist_override = NULL;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("nav player authority test (autopilot, parked controls, highway, +0xd1, unreadable) tests PASS\n");
}
static void test_nav_player(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    world_identity_entry *prior = world_identities;
    unsigned prior_count = world_identity_count;
    LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0x6161, 0xae79c));
    static unsigned char ship[0x300];
    unsigned char *s = ship, *probe = test_nc_probe;
    memset(ship, 0, sizeof(ship));
    memset(test_nc_controller, 0, sizeof(test_nc_controller));
    memset(test_nc_probe, 0, sizeof(test_nc_probe));
    memcpy(test_nc_controller + 0x28, &s, 8);
    memcpy(test_nc_controller + 0x48, &probe, 8);
    *(uint64_t *)(ship + 8) = 0x6161;
    *(int *)(ship + 0x1ec) = 9;
    test_nc_controller[0xd8] = 1;
    test_np_reset();
    test_nc_reset();
    nav_probe_armed = 0;
    nav_cadence_rows = 0;
    nav_cadence_watch_count = 0;
    memset(nav_probe_table, 0, sizeof(nav_probe_table));
    nav_probe_count = 0;
    nav_probe_pins = nav_probe_inits = nav_probe_unmapped = nav_probe_first = 0;
    /* Outside an admitted MoveWorker frame: the original runs alone. */
    uint64_t word = 0x1234;
    test_np_word = &word;
    test_np_original_calls = 0;
    stats.active = 0;
    boot_mode = 1;
    boot_phase = 3;
    stats.issued = 40;
    ui_thread = GetCurrentThreadId();
    nav_player_run(test_np_original, test_nc_controller, 5.0, &word);
    assert(test_np_original_calls == 1 && nav_player_calls == 1 && !nav_player_admitted && !nav_player_rows &&
           !nav_cadence_rows);
    stats.active = 1;
    boot_phase = 2;
    nav_player_run(test_np_original, test_nc_controller, 5.0, &word);
    assert(!nav_player_admitted);
    boot_phase = 3;
    ui_thread = GetCurrentThreadId() + 1;
    nav_player_run(test_np_original, test_nc_controller, 5.0, &word);
    assert(!nav_player_admitted);
    ui_thread = GetCurrentThreadId();
    /* Manual flight (no autopilot, flight control on, the ship's +0xd1 set): counted,
     * passed through, nothing bracketed. */
    nav_cadence_active = 1;
    nav_probe_armed = 1;
    double v0 = 7.96;
    memcpy(test_nc_probe + 0x3e0, &v0, 8);
    test_np_flags(0, 1, 0, ship, 1);
    nav_player_run(test_np_original, test_nc_controller, 5.0, &word);
    assert(nav_player_admitted == 1 && nav_player_manual == 1 && !nav_player_parked && !nav_player_unscoped &&
           !nav_player_drawn && !nav_probe_pins && !nav_cadence_total[1].calls && test_np_seen_due == 7.96 &&
           !test_np_assist_calls);
    nav_cadence_active = 0;
    nav_probe_armed = 0;
    nav_player_admitted = nav_player_manual = 0;
    nav_player_tick = UINT64_MAX;
    --nav_player_calls;
    --test_np_original_calls;
    uint64_t autopilot = 1;
    memcpy(X4P(NAV_PLAYER_AUTOPILOT), &autopilot, 8);
    /* Admitted with the cadence inactive: counted, but nothing read and no row. */
    nav_player_run(test_np_original, test_nc_controller, 5.0, &word);
    assert(test_np_original_calls == 4 && nav_player_admitted == 1 && nav_player_unscoped == 1 &&
           nav_player_drawn == 1 && !nav_cadence_rows);
    /* Cadence active with the probe init armed: avoidance off pins the loading
     * deadline to "due now" before the original runs; the row carries the
     * deadline the original left (id=0, saved = the player ship's key). */
    nav_cadence_active = 1;
    nav_cadence_installed = 1;
    nav_probe_armed = 1;
    stats.issued = 41;
    double v = 7.96;
    memcpy(test_nc_probe + 0x3e0, &v, 8);
    test_nc_probe[0x3e8] = 0;
    nav_player_run(test_np_original, test_nc_controller, 6.0, &word);
    assert(test_np_seen_due == 6.0 - 1.0 / 60.0 && nav_probe_pins == 1 && nav_cadence_total[1].calls == 1 &&
           nav_cadence_total[0].calls == 0);
    assert(nav_player_rows == 1 && nav_cadence_rows == 1 && nav_player_frame_admitted == 1 &&
           nav_player_tick == 41);
    char row[256];
    assert(nav_cadence_row(0, row, sizeof(row)) > 0);
    assert(!strcmp(
            row,
            "index=0 tick=41 id=0 saved=00000000000ae79c attention=9 params_on=1 params_due=0000000000000000 probe=1 probe_on=0 probe_due=401e000000000000 body=0 zone_scene=3 behaviour=ffffffff avoid=255"));
    /* Avoidance on at the first call of the ID: reset once, then left to the original. */
    test_nc_probe[0x3e8] = 1;
    v = 9.25;
    memcpy(test_nc_probe + 0x3e0, &v, 8);
    nav_probe_count = 0;
    memset(nav_probe_table, 0, sizeof(nav_probe_table));
    nav_player_run(test_np_original, test_nc_controller, 6.5, &word);
    assert(test_np_seen_due == 6.5 - 1.0 / 60.0 && nav_probe_inits == 1 && nav_player_rows == 2);
    nav_player_run(test_np_original, test_nc_controller, 6.6, &word);
    assert(test_np_seen_due == 8.0 && nav_probe_inits == 1 && nav_player_rows == 3);
    /* An unchanged state gives no row: the stand-in leaves time + 1.5 again. */
    nav_player_run(test_np_original, test_nc_controller, 6.6, &word);
    assert(nav_player_rows == 3 && nav_cadence_rows == 3);
    /* Inside a ship's actor_all umbrella: counted as scoped; a call without a draw is not drawn. */
    ++actor_all_ship_depth;
    test_np_word = NULL;
    nav_player_run(test_np_original, test_nc_controller, 6.6, &word);
    --actor_all_ship_depth;
    assert(nav_player_scoped == 1 && nav_player_drawn == 5 && nav_player_admitted == 6);
    /* No readable word: a draw is not counted. */
    test_np_word = &word;
    nav_player_run(test_np_original, test_nc_controller, 6.6, NULL);
    assert(nav_player_drawn == 5 && nav_player_unscoped == 6);
    /* A watched ship gets the watch row only (one per change, not two). */
    assert(nav_cadence_watch_add(0xae79c));
    unsigned before = nav_cadence_rows;
    nav_player_run(test_np_original, test_nc_controller, 7.0, &word);
    assert(nav_cadence_rows == before + 1 && nav_player_rows == 3 &&
           nav_cadence_ring[before % NAV_CADENCE_RING].saved == 0xae79c);
    nav_cadence_watch_count = 0;
    memset(nav_cadence_watch_seen, 0, sizeof(nav_cadence_watch_seen));
    /* An unmapped ship: counted, no row. */
    *(uint64_t *)(ship + 8) = 0x9999;
    before = nav_cadence_rows;
    nav_player_run(test_np_original, test_nc_controller, 7.5, &word);
    assert(nav_player_unmapped == 1 && nav_cadence_rows == before);
    *(uint64_t *)(ship + 8) = 0x6161;
    char status[512];
    int n = nav_player_status(status, sizeof(status));
    assert(n > 0 &&
           strstr(status,
                  "installed=0 frame=41 frame_calls=8 calls=12 admitted=9 manual=0 parked=0 scoped=1 unscoped=8 drawn=7 rows=3 unmapped=1 restored=0 stage=idle failures=0"));
    /* Parked controls (flight control 0, assist, no highway; L1's script pilot): the Agent
     * branch without the autopilot, bracketed and counted parked=; the probe deadline was reset
     * at this ID's first call above. */
    test_np_flags(0, 0, 0, ship, 1);
    test_np_assist_answer = 1;
    test_np_assist_calls = 0;
    nav_player_run(test_np_original, test_nc_controller, 7.6, &word);
    assert(nav_player_parked == 1 && nav_player_manual == 0 && nav_player_unscoped == 9 &&
           test_np_assist_calls == 1 && nav_cadence_total[1].calls == 9);
    test_np_flags(0, 0, 0, ship, 0);
    test_np_assist_answer = 0;
    /* Arming: after the cadence, before the first admitted frame, on the MoveWorker; pins and the entry. */
    test_np_reset();
    nav_cadence_installed = 0;
    stats.issued = 0;
    boot_phase = 0;
    assert(!nav_player_arm());
    nav_cadence_installed = 1;
    stats.active = 0;
    assert(!nav_player_arm());
    stats.active = 1;
    stats.issued = 1;
    assert(!nav_player_arm());
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!nav_player_arm());
    ui_thread = GetCurrentThreadId();
    boot_phase = 1;
    assert(!nav_player_arm());
    boot_phase = 0;
    assert(!nav_player_arm() && !strcmp(nav_player_stage, "pins") &&
           !nav_player_installed); /* zero image: unpinned */
    /* Ownership, tick check and restore on a hand-set entry. */
    void *saved_entry;
    memcpy(&saved_entry, X4P(NAV_PLAYER_ENTRY), 8);
    *(void **)(X4P(NAV_PLAYER_ENTRY)) = (void *)nav_player_move;
    nav_player_installed = 1;
    assert(nav_player_owned());
    assert(!nav_player_check() && !strcmp(nav_player_stage, "block_changed") && nav_player_failures == 1);
    nav_player_failures = 0;
    *(void **)(X4P(NAV_PLAYER_ENTRY)) = (void *)test_np_original;
    assert(!nav_player_owned());
    assert(!nav_player_check() && !strcmp(nav_player_stage, "entry_changed"));
    nav_player_restore();
    assert(nav_player_installed && !nav_player_restored &&
           *(void **)(X4P(NAV_PLAYER_ENTRY)) == (void *)test_np_original);
    *(void **)(X4P(NAV_PLAYER_ENTRY)) = (void *)nav_player_move;
    nav_player_restore();
    assert(!nav_player_installed && nav_player_restored &&
           *(void **)(X4P(NAV_PLAYER_ENTRY)) == X4P(NAV_PLAYER_MOVE));
    /* finish() gives the entry back and counts it in stats.restored. */
    *(void **)(X4P(NAV_PLAYER_ENTRY)) = (void *)nav_player_move;
    nav_player_installed = 1;
    nav_player_restored = 0;
    nav_cadence_installed = 0;
    uint32_t saved_reason = stats.reason;
    stats.active = 1;
    stats.restored = 1;
    finish(95);
    assert(stats.reason == 95 && !nav_player_installed && nav_player_restored &&
           *(void **)(X4P(NAV_PLAYER_ENTRY)) == X4P(NAV_PLAYER_MOVE));
    *(void **)(X4P(NAV_PLAYER_ENTRY)) = (void *)test_np_original;
    nav_player_installed = 1;
    nav_player_restored = 0;
    stats.active = 1;
    stats.restored = 1;
    finish(95);
    assert(!stats.restored && nav_player_installed && !nav_player_restored);
    /* Status bounds at the widest values. */
    nav_player_calls = nav_player_failures = INT64_MAX;
    nav_player_tick = stats.issued = UINT64_MAX - 1;
    nav_player_admitted = nav_player_manual = nav_player_scoped = nav_player_unscoped = nav_player_drawn =
            nav_player_rows = nav_player_unmapped = nav_player_frame_admitted = UINT64_MAX;
    nav_player_stage = "foreign_module";
    n = nav_player_status(status, sizeof(status));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE NAV_PLAYER tick=18446744073709551615 \n") < 512);
    memcpy(X4P(NAV_PLAYER_ENTRY), &saved_entry, 8);
    memset(X4P(NAV_PLAYER_AUTOPILOT), 0, 8);
    test_np_reset();
    nav_player_assist_override = NULL;
    test_nc_reset();
    nav_probe_armed = 0;
    nav_cadence_rows = 0;
    memset(nav_probe_table, 0, sizeof(nav_probe_table));
    nav_probe_count = 0;
    nav_probe_pins = nav_probe_inits = nav_probe_unmapped = nav_probe_first = 0;
    memset(nav_cadence_seen, 0, sizeof(nav_cadence_seen));
    memset(test_nc_controller, 0, sizeof(test_nc_controller));
    memset(test_nc_probe, 0, sizeof(test_nc_probe));
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    stats.reason = saved_reason;
    stats.restored = 0;
    printf("nav player bracket/probe init/rows/watch/scoped/arming/check/restore/status tests PASS\n");
}
/* With the X4 9.00 executable: the relocated slot-33 entry, the pinned
 * prologue (time kept in xmm7), the autopilot branch and the direct call of
 * NavigationController::vfunc33, tamper refusals and a full arm/restore. */
static void test_nav_player_native_image(const char *path) {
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
    /* The file holds preferred-base pointers: slot 33 of both controller vtables. */
    assert(NAV_PLAYER_ENTRY == 0x2c39488u + 33u * 8u && NAV_ENTRY == 0x2c51158u + 33u * 8u);
    assert(*(uint64_t *)(X4P(NAV_PLAYER_ENTRY)) == nt.OptionalHeader.ImageBase + x4_rva(NAV_PLAYER_MOVE));
    assert(*(uint64_t *)(X4P(NAV_ENTRY)) == nt.OptionalHeader.ImageBase + x4_rva(NAV_MOVE));
    *(void **)(X4P(NAV_PLAYER_ENTRY)) = X4P(NAV_PLAYER_MOVE);
    assert(nav_player_pins());
    /* movaps xmm7,xmm1 ends the pinned prologue; the autopilot test reads 0x2f4b7d8
     * and jumps to the Agent branch, whose call passes xmm7 and this to 0xea77f0. */
    assert(!memcmp(X4P(NAV_PLAYER_MOVE) + NAV_PLAYER_HEAD - 3, "\x0f\x28\xf9", 3));
    int32_t rel;
    memcpy(&rel, X4P(NAV_PLAYER_BRANCH) + 3, 4);
    assert(X4REL(NAV_PLAYER_BRANCH + 7, rel) == NAV_PLAYER_AUTOPILOT);
    assert(!memcmp(X4P(0xd97f39), "\x45\x33\xff",
                   3)); /* xor r15d,r15d (no later write before 0xd981bb): the flag is compared with 0 */
    memcpy(&rel, X4P(NAV_PLAYER_BRANCH) + 9, 4);
    assert(X4REL(NAV_PLAYER_BRANCH + 13, rel) == NAV_PLAYER_CALL);
    memcpy(&rel, X4P(NAV_PLAYER_CALL) + 7, 4);
    assert(X4P(NAV_PLAYER_CALL + 6)[0] == 0xe8 && X4REL(NAV_PLAYER_CALL + 11, rel) == NAV_MOVE);
    /* The rest of the authority test follows the autopilot branch: flight control, the assist slot (edx 0), the
     * highway, the ship's +0xd1; both Agent exits are the direct call's block. */
    assert(NAV_PLAYER_TESTS == NAV_PLAYER_BRANCH + 13);
    memcpy(&rel, X4P(NAV_PLAYER_TESTS) + 3, 4);
    assert(X4REL(NAV_PLAYER_TESTS + 7, rel) == NAV_PLAYER_FLIGHT);
    assert(!memcmp(X4P(NAV_PLAYER_TESTS) + 12, "\x33\xd2", 2) &&
           !memcmp(X4P(NAV_PLAYER_TESTS) + 17, "\xff\x90", 2));
    uint32_t slot;
    memcpy(&slot, X4P(NAV_PLAYER_TESTS) + 19, 4);
    assert(slot == NAV_PLAYER_ASSIST_SLOT * 8u);
    assert(*(uint64_t *)(X4P(0x2c39488u) + NAV_PLAYER_ASSIST_SLOT * 8u) ==
           nt.OptionalHeader.ImageBase + x4_rva(0xd9bf70u));
    memcpy(&rel, X4P(NAV_PLAYER_TESTS) + 30, 4);
    assert(X4REL(NAV_PLAYER_TESTS + 34, rel) == NAV_PLAYER_HIGHWAY);
    memcpy(&rel, X4P(NAV_PLAYER_TESTS) + 36, 4);
    assert(X4REL(NAV_PLAYER_TESTS + 40, rel) == NAV_PLAYER_CALL);
    assert(!memcmp(X4P(NAV_PLAYER_TESTS) + 40, "\x48\x8b\x46\x28\x44\x38\xb8", 7));
    uint32_t own;
    memcpy(&own, X4P(NAV_PLAYER_TESTS) + 47, 4);
    assert(own == NAV_PLAYER_OWN);
    memcpy(&rel, X4P(NAV_PLAYER_TESTS) + 53, 4);
    assert(X4REL(NAV_PLAYER_TESTS + 57, rel) == NAV_PLAYER_CALL);
    /* PlayerController::GetTransform 0xd8a680 makes the same test before it reads the Agent banks (0xd8b3bc ->
     * 0xea5a90): autopilot 0xd8a69b, flight control 0xd8a6c0, assist 0xd8a6ce, highway 0xd8a6e1, +0xd1 0xd8a6f2. */
    memcpy(&rel, X4P(0xd8a69bu) + 3, 4);
    assert(X4REL(0xd8a69bu + 8, rel) == NAV_PLAYER_AUTOPILOT);
    memcpy(&rel, X4P(0xd8a6c0u) + 2, 4);
    assert(X4REL(0xd8a6c0u + 7, rel) == NAV_PLAYER_FLIGHT);
    memcpy(&slot, X4P(0xd8a6ceu) + 2, 4);
    assert(X4P(0xd8a6ceu)[0] == 0xff && X4P(0xd8a6ceu + 1)[0] == 0x90 && slot == NAV_PLAYER_ASSIST_SLOT * 8u);
    memcpy(&rel, X4P(0xd8a6e1u) + 2, 4);
    assert(X4REL(0xd8a6e1u + 7, rel) == NAV_PLAYER_HIGHWAY);
    memcpy(&own, X4P(0xd8a6f2u) + 2, 4);
    assert(own == NAV_PLAYER_OWN);
    memcpy(&rel, X4P(0xd8b3ceu) + 1, 4);
    assert(X4P(0xd8b3ceu)[0] == 0xe8 && X4REL(0xd8b3ceu + 5, rel) == 0xea5a90u);
    /* path_det's players (determinism/navigation/path_determinism.h path_det_admits, its pins): the PlayerController vtable the walk
     * admits is the one 0xd83ae0 stores after the transfer constructor 0xea4c00 (lea rip-relative), its slot 6 is the
     * transform reader 0xd8a680 above, GetTransformImpl refreshes first (0xea5af0 -> RefreshFromPathingState 0xea2a20),
     * the release 0x450380 builds the NavigationController with 0xea4c00, and 0xea4c00 copies the stamp +0xc0 and the
     * cursor +0xc8 from its source controller. */
    assert(path_det_pins());
    assert(*(uint64_t *)(X4P(PATH_DET_PLAYER_VTABLE) + 6u * 8u) ==
                   nt.OptionalHeader.ImageBase + x4_rva(0xd8a680u) &&
           *(uint64_t *)(X4P(PATH_DET_PLAYER_VTABLE) + 34u * 8u) ==
                   nt.OptionalHeader.ImageBase + x4_rva(0xd98e50u));
    /* ...and the walk admits that vtable in this image's build, the NavigationController's too (the hotfix moves the two by
     * -504 and -4568: nav_vtable plus the 9.00 distance, the rule until 4 Dec, was 4064 bytes off there). */
    assert(path_det_admits(X4P(PATH_DET_PLAYER_VTABLE), X4P(PATH_DET_NAV_VTABLE)) &&
           path_det_admits(X4P(PATH_DET_NAV_VTABLE), X4P(PATH_DET_NAV_VTABLE)) &&
           !path_det_admits(X4P(PATH_DET_PLAYER_VTABLE) + 8u, X4P(PATH_DET_NAV_VTABLE)));
    {
        int found = 0;
        for (unsigned at = 0xd83ae0u; at < 0xd83ae0u + 761u - 7u && !found; at++) {
            if (X4P(at)[0] == 0x48 && X4P(at + 1)[0] == 0x8d) {
                memcpy(&rel, X4P(at) + 3, 4);
                if (X4REL(at + 7u, rel) == PATH_DET_PLAYER_VTABLE) {
                    found = 1;
                }
            }
        }
        assert(found);
        memcpy(&rel, X4P(0xea5af0u) + 1, 4);
        assert(X4P(0xea5af0u)[0] == 0xe8 && X4REL(0xea5af0u + 5, rel) == PATH_DET_REFRESH);
        found = 0;
        for (unsigned at = 0x450380u; at < 0x450380u + 1110u - 5u; at++) {
            if (X4P(at)[0] == 0xe8) {
                memcpy(&rel, X4P(at) + 1, 4);
                if (X4REL(at + 5u, rel) == 0xea4c00u) {
                    ++found;
                }
            }
        }
        assert(found == 1);
        /* 0xea4d56: mov rax,[rdi+0xc0]; mov [rbx+0xc0],rax; mov eax,[rdi+0xc8]; mov [rbx+0xc8],eax (rdi the source, rbx the
         * new controller); 0xea4d0a writes the byte +0x58 only (mov byte [rbx+0x58],1): +0x59..+0x5f stay as the heap left them */
        assert(!memcmp(
                X4P(0xea4d56u),
                "\x48\x8b\x87\xc0\x00\x00\x00\x48\x89\x83\xc0\x00\x00\x00\x8b\x87\xc8\x00\x00\x00\x89\x83\xc8\x00\x00\x00",
                26));
        assert(!memcmp(X4P(0xea4d0au), "\xc6\x43\x58\x01", 4));
    }
    const unsigned tampers[] = {NAV_PLAYER_MOVE,       NAV_PLAYER_MOVE + NAV_PLAYER_HEAD - 1,
                                NAV_PLAYER_BRANCH,     NAV_PLAYER_BRANCH + 12,
                                NAV_PLAYER_TESTS,      NAV_PLAYER_TESTS + 19,
                                NAV_PLAYER_TESTS + 56, NAV_PLAYER_CALL,
                                NAV_PLAYER_CALL + 10};
    for (unsigned i = 0; i < sizeof(tampers) / sizeof(*tampers); i++) {
        X4P(tampers[i])[0] ^= 1;
        assert(!nav_player_pins());
        X4P(tampers[i])[0] ^= 1;
    }
    assert(nav_player_pins());
    /* Full arm and restore on the copy: only the entry changes; a foreign owner refuses. */
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    test_np_reset();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    nav_cadence_installed = 1;
    *(void **)(X4P(NAV_PLAYER_ENTRY)) = (void *)test_np_original;
    assert(!nav_player_arm() && !strcmp(nav_player_stage, "entry"));
    *(void **)(X4P(NAV_PLAYER_ENTRY)) = X4P(NAV_PLAYER_MOVE);
    assert(nav_player_arm() && nav_player_installed &&
           *(void **)(X4P(NAV_PLAYER_ENTRY)) == (void *)nav_player_move && nav_player_owned());
    assert(nav_player_arm() && nav_player_check());
    X4P(NAV_PLAYER_CALL + 7)[0] ^= 1;
    assert(!nav_player_check() && !strcmp(nav_player_stage, "block_changed"));
    X4P(NAV_PLAYER_CALL + 7)[0] ^= 1;
    nav_player_failures = 0;
    assert(nav_player_check());
    nav_player_restore();
    assert(nav_player_restored && !nav_player_installed &&
           *(void **)(X4P(NAV_PLAYER_ENTRY)) == X4P(NAV_PLAYER_MOVE));
    test_np_reset();
    nav_player_assist_override = NULL;
    nav_cadence_installed = 0;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("nav player native entry, pinned prologue/authority test (autopilot, flight control, assist slot, highway, +0xd1; as GetTransform)/direct call, tamper refusals and arm/restore verified");
}
/* native_gate_nav_params_init: the parameter refresh deadline (ctrl+0xd0),
 * pinned while the block is off and reset once per portable ID when on, for
 * every bracketed controller; the fly7a player case through the player bracket. */
static double test_np_seen_params;
static void test_np_params_original(void *self, double time) {
    memcpy(&test_np_seen_params, (unsigned char *)self + 0xd0, 8);
    if (((unsigned char *)self)[0xd8] && test_np_seen_params <= time) {
        double next = time + 1.25;
        memcpy((unsigned char *)self + 0xd0, &next, 8);
    }
}
static void test_nav_params_init(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    world_identity_entry *prior = world_identities;
    unsigned prior_count = world_identity_count;
    LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0x6161, 0xae79c) && world_identity_record(0x5151, 0x74d83));
    static unsigned char ship[0x300];
    unsigned char *s = ship;
    memset(ship, 0, sizeof(ship));
    memset(test_nc_controller, 0, sizeof(test_nc_controller));
    memset(test_nc_probe, 0, sizeof(test_nc_probe));
    memcpy(test_nc_controller + 0x28, &s, 8);
    *(uint64_t *)(ship + 8) = 0x5151;
    /* Arming: after the cadence, before the first admitted frame, on the MoveWorker. */
    nav_params_armed = 0;
    nav_cadence_installed = 0;
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    assert(!nav_params_arm());
    nav_cadence_installed = 1;
    stats.issued = 1;
    assert(!nav_params_arm());
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!nav_params_arm());
    ui_thread = GetCurrentThreadId();
    boot_phase = 1;
    assert(!nav_params_arm());
    boot_phase = 0;
    assert(nav_params_arm() && nav_params_armed && nav_params_arm() && !nav_probe_armed);
    double due, v;
    /* Parameters off: the loading deadline is pinned to "due now", once per value. */
    stats.issued = 32;
    v = 8.66;
    memcpy(test_nc_controller + 0xd0, &v, 8);
    test_nc_controller[0xd8] = 0;
    nav_params_apply(test_nc_controller, 5.5);
    memcpy(&due, test_nc_controller + 0xd0, 8);
    assert(due == 5.5 - 1.0 / 60.0 && nav_params_pins == 1 && nav_params_count == 1 && !nav_params_inits &&
           nav_params_frame_pins == 1);
    nav_params_apply(test_nc_controller, 5.5);
    assert(nav_params_pins == 1);
    /* On later: the known ID keeps the pinned value (vfunc33 builds at once). */
    test_nc_controller[0xd8] = 1;
    nav_params_apply(test_nc_controller, 5.6);
    memcpy(&due, test_nc_controller + 0xd0, 8);
    assert(due == 5.5 - 1.0 / 60.0 && !nav_params_inits);
    /* On at the first call of another ID: reset once, then left to vfunc33. */
    *(uint64_t *)(ship + 8) = 0x6161;
    v = 8.2762;
    memcpy(test_nc_controller + 0xd0, &v, 8);
    stats.issued = 33;
    nav_params_apply(test_nc_controller, 6.0);
    memcpy(&due, test_nc_controller + 0xd0, 8);
    assert(due == 6.0 - 1.0 / 60.0 && nav_params_inits == 1 && nav_params_first == 33 &&
           nav_params_frame_inits == 1 && !nav_params_frame_pins && nav_params_count == 2);
    v = 7.5;
    memcpy(test_nc_controller + 0xd0, &v, 8);
    nav_params_apply(test_nc_controller, 6.1);
    memcpy(&due, test_nc_controller + 0xd0, 8);
    assert(due == 7.5 && nav_params_inits == 1);
    /* The probe init keeps its own table: the same ID is new there. */
    assert(nav_probe_first_call(0xae79c) == 1 && nav_probe_first_call(0xae79c) == 0 && nav_params_count == 2);
    memset(nav_probe_table, 0, sizeof(nav_probe_table));
    nav_probe_count = 0;
    /* Unmapped ship: pinned while off, untouched while on. */
    *(uint64_t *)(ship + 8) = 0x9999;
    test_nc_controller[0xd8] = 0;
    nav_params_apply(test_nc_controller, 6.2);
    memcpy(&due, test_nc_controller + 0xd0, 8);
    assert(due == 6.2 - 1.0 / 60.0 && nav_params_unmapped == 1 && nav_params_count == 2);
    test_nc_controller[0xd8] = 1;
    v = 8.0;
    memcpy(test_nc_controller + 0xd0, &v, 8);
    nav_params_apply(test_nc_controller, 6.3);
    memcpy(&due, test_nc_controller + 0xd0, 8);
    assert(due == 8.0 && nav_params_unmapped == 2);
    nav_params_apply(test_nc_controller, NAN);
    memcpy(&due, test_nc_controller + 0xd0, 8);
    assert(due == 8.0);
    /* fly7a: the player's controller through native_gate_nav_player. Two clients
     * load 8.2762 and 8.6583; both build their parameters in the first admitted
     * frame and agree on every later deadline. */
    double after[2];
    for (unsigned client = 0; client < 2; client++) {
        memset(nav_params_table, 0, sizeof(nav_params_table));
        nav_params_count = 0;
        nav_params_inits = 0;
        test_np_reset();
        nav_cadence_active = 1;
        nav_cadence_rows = 0;
        *(uint64_t *)(ship + 8) = 0x6161;
        test_nc_controller[0xd8] = 1;
        v = client ? 8.6583 : 8.2762;
        memcpy(test_nc_controller + 0xd0, &v, 8);
        stats.active = 1;
        boot_phase = 3;
        stats.issued = 1;
        uint64_t autopilot = 1;
        memcpy(X4P(NAV_PLAYER_AUTOPILOT), &autopilot, 8);
        nav_player_run(test_np_params_original, test_nc_controller, 7.1, NULL);
        assert(test_np_seen_params == 7.1 - 1.0 / 60.0 && nav_params_inits == 1);
        stats.issued = 2;
        nav_player_run(test_np_params_original, test_nc_controller, 7.1 + 1.0 / 60.0, NULL);
        memcpy(&after[client], test_nc_controller + 0xd0, 8);
    }
    assert(after[0] == after[1] && after[0] == 7.1 + 1.25);
    memset(X4P(NAV_PLAYER_AUTOPILOT), 0, 8);
    /* L1 (fight start, script pilot): the parked controls take the Agent branch without the autopilot from tick 28.
     * Before 1 Nov those calls passed through: each client built its parameters at its own loading deadline. Now
     * both build in the first parked frame and agree on every later deadline; the manual calls before it leave the
     * loading value alone. */
    for (unsigned client = 0; client < 2; client++) {
        memset(nav_params_table, 0, sizeof(nav_params_table));
        nav_params_count = 0;
        nav_params_inits = 0;
        test_np_reset();
        nav_cadence_active = 1;
        nav_cadence_rows = 0;
        *(uint64_t *)(ship + 8) = 0x6161;
        test_nc_controller[0xd8] = 1;
        v = client ? 9.0500 : 8.3167;
        memcpy(test_nc_controller + 0xd0, &v, 8);
        stats.active = 1;
        boot_phase = 3;
        stats.issued = 27;
        test_np_flags(0, 1, 0, ship, 1);
        nav_player_run(test_np_params_original, test_nc_controller, 8.0, NULL);
        memcpy(&due, test_nc_controller + 0xd0, 8);
        assert(due == v && nav_player_manual == 1 && !nav_params_inits);
        test_np_flags(0, 0, 0, ship, 1);
        test_np_assist_answer = 1;
        stats.issued = 28;
        nav_player_run(test_np_params_original, test_nc_controller, 8.0 + 1.0 / 30.0, NULL);
        assert(test_np_seen_params == 8.0 + 1.0 / 30.0 - 1.0 / 60.0 && nav_params_inits == 1 &&
               nav_player_parked == 1);
        stats.issued = 29;
        nav_player_run(test_np_params_original, test_nc_controller, 8.0 + 2.0 / 30.0, NULL);
        memcpy(&after[client], test_nc_controller + 0xd0, 8);
    }
    assert(after[0] == after[1] && after[0] == 8.0 + 1.0 / 30.0 + 1.25);
    test_np_flags(0, 0, 0, ship, 0);
    test_np_reset();
    /* A fixture re-based by native_gate_nav_initial_refresh gets the same value. */
    {
        nav_sample sample;
        memset(&sample, 0, sizeof(sample));
        int saved_initial = nav_initial_refresh, saved_seeded = nav_seeded;
        unsigned saved_init = nav_initialized[0], saved_inits = nav_inits;
        nav_initial_refresh = 1;
        nav_seeded = 0;
        nav_initialized[0] = 0;
        memset(nav_params_table, 0, sizeof(nav_params_table));
        nav_params_count = 0;
        *(uint64_t *)(ship + 8) = 0x5151;
        v = 9.0;
        memcpy(test_nc_controller + 0xd0, &v, 8);
        nav_params_apply(test_nc_controller, 7.2);
        double ours;
        memcpy(&ours, test_nc_controller + 0xd0, 8);
        nav_execute(test_np_params_original, &sample, 1, NULL, test_nc_controller, 7.2);
        assert(sample.initialized == 1 && ours == 7.2 - 1.0 / 60.0 && test_np_seen_params == ours);
        nav_initial_refresh = saved_initial;
        nav_seeded = saved_seeded;
        nav_initialized[0] = saved_init;
        nav_inits = saved_inits;
    }
    /* A full table fails closed (stop reason 95). */
    nav_cadence_failures = 0;
    nav_params_count = NAV_PROBE_TABLE / 4 * 3;
    world_identity_record(0x5353, 0x74d85);
    *(uint64_t *)(ship + 8) = 0x5353;
    nav_params_apply(test_nc_controller, 7.3);
    assert(nav_cadence_failures == 1 && !strcmp(nav_cadence_stage, "params_table") && !nav_cadence_check());
    nav_cadence_failures = 0;
    nav_cadence_stage = "idle";
    /* Status carries the counters, also at the widest values within the Lua buffer. */
    char status[1536];
    int n = nav_cadence_status(status, sizeof(status));
    assert(n > 0 && strstr(status, " params_init=1 params_frame=") && strstr(status, " params_ids="));
    nav_probe_armed = nav_params_armed = INT_MAX;
    nav_probe_tick = nav_params_tick = stats.issued = UINT64_MAX - 1;
    nav_probe_count = nav_params_count = UINT32_MAX;
    nav_probe_pins = nav_probe_inits = nav_probe_unmapped = nav_probe_first = nav_probe_frame_pins =
            nav_probe_frame_inits = UINT64_MAX;
    nav_params_pins = nav_params_inits = nav_params_unmapped = nav_params_first = nav_params_frame_pins =
            nav_params_frame_inits = UINT64_MAX;
    for (unsigned k = 0; k < 2; k++) {
        nav_cadence_counts *w = &nav_cadence_frame[k];
        w->calls = UINT64_MAX;
        for (unsigned b = 0; b < 2; b++) {
            w->refresh[b] = w->now[b] = w->mid[b] = w->slow[b] = UINT64_MAX;
        }
        nav_cadence_total[k] = *w;
    }
    nav_cadence_tick = UINT64_MAX - 1;
    nav_cadence_first_now = nav_cadence_first_mid = nav_cadence_unreadable = UINT64_MAX;
    nav_cadence_failures = INT64_MAX;
    nav_cadence_stage = "foreign_module";
    nav_cadence_mode = NAV_CADENCE_OBSERVE;
    n = nav_cadence_status(status, sizeof(status));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE NAV_CADENCE tick=18446744073709551615 \n") < 2048);
    test_nc_reset();
    test_np_reset();
    nav_player_assist_override = NULL;
    nav_probe_armed = nav_params_armed = 0;
    nav_probe_tick = nav_params_tick = UINT64_MAX;
    memset(nav_probe_table, 0, sizeof(nav_probe_table));
    memset(nav_params_table, 0, sizeof(nav_params_table));
    nav_probe_count = nav_params_count = 0;
    nav_probe_pins = nav_probe_inits = nav_probe_unmapped = nav_probe_first = nav_probe_frame_pins =
            nav_probe_frame_inits = 0;
    nav_params_pins = nav_params_inits = nav_params_unmapped = nav_params_first = nav_params_frame_pins =
            nav_params_frame_inits = 0;
    memset(nav_cadence_frame, 0, sizeof(nav_cadence_frame));
    memset(nav_cadence_total, 0, sizeof(nav_cadence_total));
    nav_cadence_rows = 0;
    memset(nav_cadence_seen, 0, sizeof(nav_cadence_seen));
    memset(test_nc_controller, 0, sizeof(test_nc_controller));
    memset(test_nc_probe, 0, sizeof(test_nc_probe));
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("nav params init pin/reset/unmapped/table/player bracket/fixture refresh/status tests PASS\n");
}

/* gate_tick (core/gate/tick_body.h): the report's wire texts byte for byte (NGSTATE 5/4/3/2, cut at the
 * buffer, NGGO / NGSTOP); the frame hook on the stand-in image: an inactive gate runs X4's frame only;
 * every simple module check stops with its reason (C's table order: only the module's own pair set);
 * then the boot timeout (26), not the main loop's state (2) and a lost site (3, named). Each stop runs
 * X4's frame once. Each case puts back what it set. */
static unsigned *test_gate_tick_calls(void) {
    static unsigned calls;
    return &calls;
}
/* A stand-in FrameTick (X4's tick_fn; its frame is X4's opaque pointer: LPVOID). */
static void test_gate_tick_original(LPVOID frame, unsigned char loading) {
    (void)frame;
    (void)loading;
    ++*test_gate_tick_calls();
}
static void test_gate_tick_texts(void) {
    gate_stats kept = stats;
    char kept_secret[sizeof(secret)], kept_digest[sizeof(digest)], kept_blob[sizeof(blob_proposal)];
    char kept_proposal[sizeof(proposal)];
    memcpy(kept_secret, secret, sizeof(secret));
    memcpy(kept_digest, digest, sizeof(digest));
    memcpy(kept_blob, blob_proposal, sizeof(blob_proposal));
    memcpy(kept_proposal, proposal, sizeof(proposal));
    unsigned version = wire_version, clients = wire_clients, ahead = wire_lookahead, epoch = adapt_epoch;
    int adaptive = wire_adaptive;
    strcpy(secret, "s3cr3t");
    strcpy(digest, "d1g");
    strcpy(blob_proposal, "b10b");
    strcpy(proposal, "0000abcd");
    stats.slot = 2;
    stats.completed = 41;
    stats.game = 1.5;
    stats.real = 2.25;
    wire_clients = 3;
    adapt_epoch = 9;
    wire_lookahead = 4;
    wire_version = 3;
    char out[160];
    wire_adaptive = 1;
    assert(gate_report_text(out, sizeof(out)) == 68);
    assert(!strcmp(out, "NGSTATE|5|s3cr3t|2|41|3ff8000000000000|4002000000000000|d1g|3|9|b10b"));
    wire_adaptive = 0;
    gate_report_text(out, sizeof(out));
    assert(!strcmp(out, "NGSTATE|4|s3cr3t|2|41|3ff8000000000000|4002000000000000|d1g|3|4|b10b"));
    wire_lookahead = 0;
    gate_report_text(out, sizeof(out));
    assert(!strcmp(out, "NGSTATE|3|s3cr3t|2|41|3ff8000000000000|4002000000000000|d1g|3|b10b"));
    wire_version = 2;
    assert(gate_report_text(out, sizeof(out)) == 68);
    assert(!strcmp(out, "NGSTATE|2|s3cr3t|2|41|3ff8000000000000|4002000000000000|d1g|0000abcd"));
    assert(gate_report_text(out, 12) == 68 && !strcmp(out, "NGSTATE|2|s")); /* snprintf's cut */
    char permit[128], stop[128];
    wire_version = 3;
    gate_reply_texts(permit, stop);
    assert(!strcmp(permit, "NGGO|3|s3cr3t|2|42") && !strcmp(stop, "NGSTOP|3|s3cr3t|2|41"));
    stats = kept;
    memcpy(secret, kept_secret, sizeof(secret));
    memcpy(digest, kept_digest, sizeof(digest));
    memcpy(blob_proposal, kept_blob, sizeof(blob_proposal));
    memcpy(proposal, kept_proposal, sizeof(proposal));
    wire_version = version;
    wire_clients = clients;
    wire_lookahead = ahead;
    adapt_epoch = epoch;
    wire_adaptive = adaptive;
}
/* One frame of an active gate; the stop's reason (0 when it did not stop) and FrameTick ran once. */
static unsigned test_gate_tick_reason(unsigned char loading) {
    stats.active = 1;
    stats.reason = 0;
    unsigned before = *test_gate_tick_calls();
    gate_tick(NULL, loading);
    assert(*test_gate_tick_calls() == before + 1);
    return stats.active ? 0 : stats.reason;
}
/* The module checks whose condition is the module's own pair of flags, in the table's order. */
#define TEST_GATE_TICK_ROWS                                              \
    X(radar_installed, radar_failures, 60);                              \
    X(gravidar_installed, gravidar_failures, 62);                        \
    X(script_rng_armed, script_rng_failures, 82);                        \
    X(md_resume_armed, md_resume_failures, 87);                          \
    X(find_order_armed, find_order_failures, 92);                        \
    X(region_rng_armed, region_rng_failures, 93);                        \
    X(gdl_armed, gdl_failures, GDL_STOP_REASON);                         \
    X(spawn_rng_armed, spawn_rng_failures, SPAWN_RNG_STOP_REASON);       \
    X(ai_wait_armed, ai_wait_failures, 88);                              \
    X(speech_time_armed, speech_time_failures, SPEECH_TIME_STOP_REASON); \
    X(ai_seeded, ai_failures, 30);                                       \
    X(agent_seeded, agent_failures, 32);                                 \
    X(ship_seeded, ship_failures, 34);                                   \
    X(weapon_seeded, weapon_failures, 38);                               \
    X(params_installed, params_trace_failures, 40);                      \
    X(nav_installed, nav_failures, 42);                                  \
    X(velocity_installed, velocity_failures, 44);                        \
    X(shape_installed, shape_failures, 46);                              \
    X(bullet_installed, bullet_failures, 48);                            \
    X(death_installed, death_failures, 50);                              \
    X(attention_installed, attention_failures, 54);                      \
    X(flight_installed, flight_failures, 55);                            \
    X(spline_installed, spline_failures, 58);                            \
    X(path_det_mask, path_det_failures, 79);                             \
    X(travel_installed, travel_failures, 85);                            \
    X(tsnap_installed, tsnap_failures, 89);                              \
    X(event_order_armed, event_order_failures, 80);                      \
    X(ai_sched_armed, ai_sched_failures, 84);
static void test_gate_tick_checks(void) {
#define X(installed_, failures_, reason_)                                                     \
    do {                                                                                      \
        installed_ = 1;                                                                       \
        failures_ = 1;                                                                        \
        unsigned got_ = test_gate_tick_reason(0);                                             \
        installed_ = 0;                                                                       \
        failures_ = 0;                                                                        \
        if (got_ != (unsigned)(reason_)) {                                                    \
            printf("gate_tick: %s && %s stopped %u, not %u\n", #installed_, #failures_, got_, \
                   (unsigned)(reason_));                                                      \
            assert(0);                                                                        \
        }                                                                                     \
    } while (0)
    TEST_GATE_TICK_ROWS
#undef X
}
/* A loading frame reaches boot admission without needing a live game or a relay permit. */
static void test_gate_tick_stride(void) {
    gate_stats kept = stats;
    unsigned stride = gate_check_stride;
    uint64_t checks = gate_check_calls;
    int installed_before = radar_installed, restored_before = radar_restored;
    LONG64 failures = radar_failures;
    int mode = boot_mode, phase = boot_phase;
    ULONGLONG started = boot_started;

    gate_check_stride = 2;
    radar_installed = 1;
    radar_failures = 1;
    boot_mode = 1;
    boot_phase = 1;
    boot_started = GetTickCount64();
    stats.issued = 1;
    assert(test_gate_tick_reason(1) == 0 && stats.active && boot_phase == 2);
    /* Due in both turns: gate.check_stride's 2 and the frame checks' own 16 (X4MP_CHECK_STRIDE unset). */
    stats.issued = 16;
    assert(test_gate_tick_reason(1) == 60);

    boot_started = started;
    boot_phase = phase;
    boot_mode = mode;
    radar_failures = failures;
    radar_restored = restored_before;
    radar_installed = installed_before;
    gate_check_calls = checks;
    gate_check_stride = stride;
    stats = kept;
}
static void test_gate_tick_frames(void) {
    unsigned char kept_bytes[14], bytes[14] = {255, 37};
    tick_fn target = test_gate_tick_original;
    DWORD old;
    memcpy(kept_bytes, image + TICK_RVA, sizeof(bytes));
    memcpy(bytes + 6, &target, 8);
    memcpy(image + TICK_RVA, bytes, sizeof(bytes)); /* jmp [rip]: the frame call lands in the stand-in */
    assert(VirtualProtect(image + TICK_RVA, sizeof(bytes), PAGE_EXECUTE_READ, &old));
    assert(FlushInstructionCache(GetCurrentProcess(), image + TICK_RVA, sizeof(bytes)));
    gate_stats kept = stats;
    unsigned stride = gate_check_stride;
    int mode = boot_mode, phase = boot_phase;
    gate_check_stride = 1;
    boot_mode = 0;
    stats.active = 0;
    stats.reason = 77;
    unsigned before = *test_gate_tick_calls();
    gate_tick(NULL, 0);
    assert(*test_gate_tick_calls() == before + 1 && stats.reason == 77); /* inactive: X4's frame only */
    assert(test_gate_tick_reason(0) == 2); /* no X4 table on the stand-in */
    test_gate_tick_checks();
    test_gate_tick_stride();
    unsigned char *table_kept, *table = calloc(1, 512);
    memcpy(&table_kept, image + TABLE_RVA, sizeof(table));
    memcpy(image + TABLE_RVA, &table, sizeof(table));
    main_thread = GetCurrentThreadId();
    assert(test_gate_tick_reason(1) == 2); /* loading */
    table[304] = 1;
    assert(test_gate_tick_reason(0) == 2); /* X4's table says a game loads */
    table[304] = 0;
    gate_unowned_detail = NULL;
    assert(test_gate_tick_reason(0) == 3 && gate_unowned_detail); /* the stand-in owns no site */
    boot_mode = 1;
    boot_phase = 0;
    ULONGLONG started = boot_started;
    boot_started = GetTickCount64() - boot_limit_ms() - 1000;
    assert(test_gate_tick_reason(0) == 26); /* the boot's time is over */
    boot_started = started;
    boot_mode = mode;
    boot_phase = phase;
    memcpy(image + TABLE_RVA, &table_kept, sizeof(table));
    free(table);
    gate_check_stride = stride;
    stats = kept;
    assert(VirtualProtect(image + TICK_RVA, sizeof(bytes), PAGE_READWRITE, &old));
    memcpy(image + TICK_RVA, kept_bytes, sizeof(bytes));
}
static void test_gate_tick(void) {
    test_gate_tick_texts();
    test_gate_tick_frames();
}

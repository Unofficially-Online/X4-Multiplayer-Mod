/* The dynamic step rate (core/tick_rate.h): the permit field, the entries' rules, the switch at its step (rate, dt,
 * pace schedule, the presentation hook), the load report, the test load and a joiner's first entry; both permit wires for
 * slots 1, 3 and 8 of 8; with X4.exe: the dt word switched by compare-and-swap and restored. No live session here. */
#define TR_TOKEN "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
static void tr_arm(unsigned hz, unsigned lo, unsigned hi) {
    trate_reset();
    gate_tick_hz = gate_tick_base = hz;
    gate_tick_pace = 1;
    memset(&gate_pace, 0, sizeof(gate_pace));
    assert(trate_configure(lo, hi, 0) && trate_armed && trate_min == lo && trate_max == hi);
}
/* A friend joins at step T while a change of the rate is announced and its step lies ahead: the package names
 * step T's rate, the permits behind T bring the change, and both switch in its step. */
static void test_tick_rate_join(void) {
    const int64_t f = 10000000;
    uint64_t epoch = 0, start = 0;
    unsigned hz = 0;
    int armed = 0, pending = 0;
    const trate_entry past = {1, 100, 25}, coming = {2, 144, 35}, next = {3, 200, 28};
    const trate_entry unlike = {2, 144, 25};
    tr_arm(30, 20, 35);
    assert(!trate_note(&past, 60) && !trate_step(100, f) && !trate_note(&coming, 110) && trate_pending);
    trate_join_snapshot(&epoch, &start, &hz, &armed, &pending); /* T = 142 */
    assert(armed && pending && epoch == 2 && start == 144 && hz == 25);
    tr_arm(25, 20, 35);
    assert(trate_join_adopt(epoch, start, hz, pending) && !trate_pending);
    assert(gate_tick_dt_at(143) == 1.0 / 25.0);
    assert(!trate_note(&past, 142)); /* a permit from before the change was announced */
    assert(!trate_note(&coming, 142) && trate_pending && gate_tick_dt_at(144) == 1.0 / 35.0);
    assert(!trate_note(&coming, 143) && trate_copies == 1 && !trate_step(143, f) && gate_tick_hz == 25);
    assert(trate_note(&unlike, 143) == TRATE_STOP_REASON && !strcmp(trate_why, "entry_copy"));
    assert(!trate_step(144, f) && gate_tick_hz == 35 && !trate_note(&next, 150) && trate_epoch == 3);
    /* No change ahead: the entry in force is held, and a permit that carries it is a copy. */
    tr_arm(25, 20, 35);
    assert(trate_join_adopt(1, 100, 25, 0) && !trate_pending);
    assert(!trate_note(&past, 142) && trate_copies == 1);
    /* The session's first change of all. */
    tr_arm(30, 20, 35);
    assert(trate_join_adopt(1, 100, 30, 1) && !trate_epoch && !trate_note(&past, 90) && trate_pending &&
           !trate_step(100, f) && gate_tick_hz == 25);
}
static void test_tick_rate_core(void) {
    const unsigned saved_hz = gate_tick_hz, saved_base = gate_tick_base;
    const int saved_pace = gate_tick_pace;
    int (*saved_write)(unsigned) = trate_write_dt;
    trate_write_dt = NULL;
    /* The field: none, ~E.N.H, malformed. */
    trate_entry e;
    assert(trate_field("|01", 3, &e) == 0 && !e.epoch && trate_field("", 0, &e) == 0);
    assert(trate_field("~1.100.25|", 10, &e) == 9 && e.epoch == 1 && e.start == 100 && e.hz == 25);
    assert(trate_field("~12.345678.30", 13, &e) == 13 && e.epoch == 12 && e.start == 345678 && e.hz == 30);
    const char *bad[] = {"~",       "~1",          "~1.100", "~1.100.", "~01.100.25", "~0.100.25",
                         "~1.0.25", "~1.100.1001", "~1..25", "~a.1.1",  "~1.1.1.1x"};
    for (unsigned i = 0; i < sizeof(bad) / sizeof(*bad); i++) {
        const int n = trate_field(bad[i], strlen(bad[i]), &e);
        assert(n < 0 ||
               (size_t)n <
                       strlen(bad[i])); /* malformed, or a field that ends before the text (the caller wants '|') */
    }
    /* Configuration: valid rates, min <= max, the configured rate inside; once started only the same values. */
    gate_tick_hz = gate_tick_base = 30;
    trate_reset();
    assert(!trate_configure(35, 20, 0) && !trate_configure(31.5, 35, 0) && !trate_configure(20, 121, 0) &&
           !trate_configure(35, 40, 0) && !trate_configure(0, 35, 0) && !trate_configure(20, 1e9, 0) &&
           !trate_configure(NAN, 35, 0) && !trate_armed);
    assert(trate_configure(20, 35, 0) && trate_configure(20, 35, 1) && !trate_configure(20, 40, 1) &&
           !trate_configure(25, 35, 1));
    /* Without the dynamic rate an entry stops (not_armed); epoch 0 (no field) is nothing to check. */
    trate_reset();
    const trate_entry first = {1, 100, 25};
    trate_entry none = {0, 0, 0};
    assert(!trate_note(&none, 50) && trate_note(&first, 50) == TRATE_STOP_REASON &&
           !strcmp(trate_why, "not_armed"));
    /* Adoption, copies, refusals. */
    tr_arm(30, 20, 35);
    assert(!trate_note(&first, 50) && trate_pending && trate_epoch == 1);
    assert(!trate_note(&first, 51) && trate_copies == 1); /* the same copy in a later permit */
    const trate_entry other = {1, 100, 20};
    assert(trate_note(&other, 50) == TRATE_STOP_REASON && !strcmp(trate_why, "entry_copy"));
    const trate_entry next = {2, 140, 20};
    assert(trate_note(&next, 50) == TRATE_STOP_REASON && !strcmp(trate_why, "in_flight"));
    const trate_entry skip = {3, 140, 20};
    assert(trate_note(&skip, 50) == TRATE_STOP_REASON && !strcmp(trate_why, "epoch"));
    const trate_entry fast = {2, 140, 40};
    assert(trate_note(&fast, 50) == TRATE_STOP_REASON && !strcmp(trate_why, "entry_invalid")); /* above max */
    const trate_entry odd = {2, 140, 45};
    assert(trate_note(&odd, 50) == TRATE_STOP_REASON && !strcmp(trate_why, "entry_invalid"));
    /* The dt ahead: the pending rate from its step on. */
    assert(gate_tick_dt_at(99) == 1.0 / 30.0 && gate_tick_dt_at(100) == 1.0 / 25.0 &&
           gate_tick_dt_at(1000) == 1.0 / 25.0);
    /* The switch at step 100: the pace schedule goes on from the deadline held at 30 Hz, one 25 Hz step later. */
    const int64_t f = 10000000;
    assert(!gate_pace_deadline(&gate_pace, 5000, f, 30));
    for (unsigned i = 1; i <= 5; i++) {
        assert(gate_pace_deadline(&gate_pace, 5000, f, 30) == 5000 + (int64_t)i * f / 30);
    }
    const int64_t held = 5000 + 5 * f / 30;
    assert(!trate_step(99, f) && gate_tick_hz == 30 && trate_pending);
    assert(!trate_step(100, f) && gate_tick_hz == 25 && !trate_pending && trate_switches == 1 &&
           trate_last_tick == 100 && trate_last_from == 30 && trate_last_to == 25 &&
           gate_tick_dt() == 1.0 / 25.0 && gate_tick_dt_at(100) == 1.0 / 25.0 &&
           gate_tick_dt_at(99) == 1.0 / 30.0);
    assert(gate_pace.origin == held && !gate_pace.count &&
           gate_pace_peek(&gate_pace, held, f, 25) == held + f / 25);
    assert(gate_pace_deadline(&gate_pace, held, f, 25) == held + f / 25);
    assert(!trate_step(101, f) && gate_tick_hz == 25); /* nothing pending */
    /* The next entry: after every step this client ran (late otherwise). */
    const trate_entry late = {2, 120, 20};
    assert(trate_note(&late, 120) == TRATE_STOP_REASON && !strcmp(trate_why, "entry_late"));
    const trate_entry down = {2, 130, 20};
    assert(!trate_note(&down, 120) && trate_pending);
    assert(trate_note(&first, 121) == 0 && trate_copies == 2); /* an older permit's copy */
    assert(trate_step(131, f) == TRATE_STOP_REASON &&
           !strcmp(trate_why, "missed")); /* passed without applying */
    /* A rate of 1 Hz steps (any integer the configured gate accepts; tickrates makes 20..120 valid). */
    if (gate_tick_hz_valid(29)) {
        tr_arm(30, 20, 35);
        const trate_entry fine = {1, 10, 29};
        assert(!trate_note(&fine, 5) && !trate_step(10, f) && gate_tick_hz == 29 &&
               gate_tick_dt() == 1.0 / 29.0);
    }
    /* A joiner (trate_fresh): its package's rate (30) and the first entry in any epoch. */
    tr_arm(30, 20, 35);
    trate_fresh = 1;
    const trate_entry held_now = {7, 40, 30};
    assert(!trate_note(&held_now, 200) && trate_epoch == 7 && !trate_pending && !trate_fresh);
    const trate_entry before = {6, 20, 28};
    assert(!trate_note(&before, 200)); /* an older permit after it, out of order: never held, not a copy */
    const trate_entry after = {8, 260, 25};
    assert(!trate_note(&after, 250) && trate_pending && trate_epoch == 8);
    tr_arm(30, 20, 35);
    trate_fresh = 1;
    const trate_entry wrong = {7, 40, 25};
    assert(trate_note(&wrong, 200) == TRATE_STOP_REASON && !strcmp(trate_why, "join_rate"));
    tr_arm(30, 20, 35);
    trate_fresh = 1;
    const trate_entry ahead = {9, 260, 25};
    assert(!trate_note(&ahead, 250) && trate_pending && trate_epoch == 9 && !trate_step(260, f) &&
           gate_tick_hz == 25);
    test_tick_rate_join();
    /* The UI reloaded after a switch: gate.tick_rate and gate.tick_dynamic with the configured values still pass. */
    tr_arm(30, 20, 35);
    {
        const trate_entry e1 = {1, 10, 24};
        assert(!trate_note(&e1, 5) && !trate_step(10, f) && gate_tick_hz == 24);
    }
    assert(gate_tick_configure(30, 1, 1) && !gate_tick_configure(24, 1, 1) && trate_configure(20, 35, 1) &&
           gate_tick_hz == 24);
    /* The session clock: a start-rate step per step at the start rate, 30/24 of one at 24 Hz. */
    trate_units = 0;
    trate_count();
    assert(trate_units == 1250000u);
    gate_tick_hz = 30;
    trate_count();
    assert(trate_units == 2250000u);
    /* Load: a step's own work = period - idle; a stall is no period; a report twice a second. */
    tr_arm(30, 20, 35);
    char text[160];
    trate_load_note(f, f, 0);
    for (unsigned i = 1; i <= 30; i++) {
        trate_load_note(f + (int64_t)i * f / 30, f, 10000); /* 33.3 ms periods, 10 ms idle */
    }
    assert(trate_load_n == 30 && trate_load_max_us >= 23300 && trate_load_max_us <= 23400 &&
           !trate_load_stalls);
    trate_load_note(f + 30 * f / 30 + 2 * f, f, 0);
    assert(trate_load_stalls == 1 && trate_load_n == 30); /* a 2 s stall */
    assert(!trate_load_report(text, sizeof(text), f + f / 3, f, TR_TOKEN, 3, 40,
                              4000)); /* not yet half a second */
    int n = trate_load_report(text, sizeof(text), f + 3 * f, f, TR_TOKEN, 3, 90, 4000);
    assert(n > 0 &&
           !strncmp(text, "NGLOAD|1|" TR_TOKEN "|3|90|233", strlen("NGLOAD|1|" TR_TOKEN "|3|90|233")) &&
           strstr(text, "|30|") && !strcmp(text + n - 8, "|30|4000") && !trate_load_n &&
           trate_load_reports == 1);
    assert(!trate_load_report(text, sizeof(text), f + 10 * f, f, TR_TOKEN, 3, 91, 0)); /* no steps since */
    /* Test load: configured only while armed, before the start; due inside its window. */
    assert(!trate_test_configure(500, 10, 20, 0) && !trate_test_configure(5, 0, 20, 0) &&
           !trate_test_configure(5, 30, 20, 0) && !trate_test_configure(5, 10, 20, 1) &&
           trate_test_configure(5, 10, 20, 0) && trate_test_configure(5, 10, 20, 1));
    assert(!trate_test_due(9) && trate_test_due(10) && trate_test_due(19) && !trate_test_due(20));
    char status[512];
    assert(trate_status(status, sizeof(status)) &&
           strstr(status, "dynamic=1 min=20 max=35 hz=30 epoch=0 pending=-0:0"));
    trate_reset();
    gate_tick_hz = saved_hz;
    gate_tick_base = saved_base;
    gate_tick_pace = saved_pace;
    trate_write_dt = saved_write;
    memset(&gate_pace, 0, sizeof(gate_pace));
}
/* Both permit wires carry the entry for every slot: protocol 4 (k/mask~E.N.H) and protocol 5 (mm~E.N.H), 8 clients. */
static void tr_p5_text(char *out, size_t capacity, unsigned slot, uint64_t tick, const char *field) {
    int n = snprintf(out, capacity, "NGGO|5|%s|%u|%llu|-|1|0:3:4|00%s", TR_TOKEN, slot,
                     (unsigned long long)tick, field);
    for (unsigned s = 0; s < wire_clients; s++) {
        n += snprintf(out + n, capacity - (size_t)n, "|");
    }
    assert(n > 0 && (size_t)n < capacity);
}
static void tr_p4_text(char *out, size_t capacity, unsigned slot, uint64_t tick, const char *field) {
    int n = snprintf(out, capacity, "NGGO|4|%s|%u|%llu|%u%s", TR_TOKEN, slot, (unsigned long long)tick,
                     wire_lookahead, field);
    for (unsigned s = 0; s < wire_clients; s++) {
        n += snprintf(out + n, capacity - (size_t)n, "|");
    }
    assert(n > 0 && (size_t)n < capacity);
}
static void test_tick_rate_wire(void) {
    gate_stats saved = stats;
    char saved_secret[sizeof(secret)];
    memcpy(saved_secret, secret, sizeof(secret));
    const unsigned saved_hz = gate_tick_hz, saved_base = gate_tick_base;
    int (*saved_write)(unsigned) = trate_write_dt;
    trate_write_dt = NULL;
    static const unsigned slots[3] = {1, 3, 8};
    char text[GATE_PERMIT_MAX];
    for (unsigned i = 0; i < 3; i++) {
        const unsigned slot = slots[i];
        /* Protocol 4: permits 1..k carry no proposals; the entry rides them. */
        strcpy(secret, TR_TOKEN);
        stats.slot = slot;
        wire_version = 3;
        wire_clients = 8;
        wire_lookahead = 2;
        wire_adaptive = 0;
        stats.completed = 0;
        lookahead_reset();
        tr_arm(30, 20, 35);
        tr_p4_text(text, sizeof(text), slot, 1, "");
        assert(lookahead_permit_receive(text, strlen(text), 0) == 1); /* no field: epoch 0 */
        tr_p4_text(text, sizeof(text), slot, 2, "~1.20.25");
        assert(lookahead_permit_receive(text, strlen(text), 0) == 1 && trate_pending && trate_epoch == 1);
        assert(lookahead_permit_receive(text, strlen(text), 0) == 1 &&
               lookahead_duplicates == 1); /* an identical copy */
        tr_p4_text(text, sizeof(text), slot, 2, "~1.20.20");
        assert(lookahead_permit_receive(text, strlen(text), 0) == -6);
        tr_p4_text(text, sizeof(text), slot, 3, "~1.20");
        assert(lookahead_permit_receive(text, strlen(text), 0) == 0); /* malformed: ignored */
        tr_p4_text(text, sizeof(text), slot, 2, "~2.21.20");
        {
            char copy[GATE_PERMIT_MAX];
            strcpy(copy, text);
            assert(lookahead_datagram(copy, (int)strlen(copy)) == TRATE_STOP_REASON &&
                   !strcmp(trate_why, "in_flight"));
        }
        /* With a drop mask before the field (tick 3 carries tick 0's proposals; this client sealed an empty one). */
        {
            char packet[GATE_STATE_MAX];
            snprintf(packet, sizeof(packet), "NGSTATE|4|%s|%u|0|x", TR_TOKEN, slot);
            assert(lookahead_seal(0, packet, strlen(packet), ""));
            const unsigned other = slot == 8 ? 1u : 8u;
            char field[48];
            snprintf(field, sizeof(field), "/%02x~1.20.25", 1u << (other - 1));
            tr_p4_text(text, sizeof(text), slot, 3, field);
            assert(lookahead_permit_receive(text, strlen(text), 0) == 1 && trate_copies == 2);
        }
        assert(lookahead_take(1) && !trate_step(1, 10000000) && gate_tick_hz == 30);
        /* The switch at the entry's step for this slot. */
        tr_arm(30, 20, 35);
        lookahead_reset();
        stats.completed = 0;
        tr_p4_text(text, sizeof(text), slot, 1, "~1.2.25");
        assert(lookahead_permit_receive(text, strlen(text), 0) == 1);
        assert(lookahead_take(1) && !trate_step(1, 10000000) && gate_tick_hz == 30 &&
               !trate_step(2, 10000000) && gate_tick_hz == 25);
        /* Protocol 5: gap permits of the plan (lag 3) carry the entry after the mask. */
        strcpy(secret, TR_TOKEN);
        stats.slot = slot;
        wire_version = 3;
        wire_clients = 8;
        wire_adaptive = 1;
        adapt_kmax = 4;
        wire_lookahead = 4;
        stats.completed = 0;
        adapt_reset();
        lookahead_reset();
        tr_arm(30, 20, 35);
        tr_p5_text(text, sizeof(text), slot, 1, "");
        assert(!adapt_permit_receive(text, strlen(text), 0) && adapt_epoch == 1 && !trate_epoch);
        tr_p5_text(text, sizeof(text), slot, 2, "~1.20.35");
        assert(!adapt_permit_receive(text, strlen(text), 0) && trate_pending && trate_epoch == 1);
        assert(!adapt_permit_receive(text, strlen(text), 0) && adapt_duplicates == 1);
        tr_p5_text(text, sizeof(text), slot, 2, "~1.20.25");
        assert(adapt_permit_receive(text, strlen(text), 0) == TRATE_STOP_REASON &&
               !strcmp(adapt_why, "tick_rate"));
        tr_p5_text(text, sizeof(text), slot, 2, "~1.20.36");
        assert(adapt_permit_receive(text, strlen(text), 0) == TRATE_STOP_REASON); /* above max */
        tr_p5_text(text, sizeof(text), slot, 2, "~1.20");
        assert(!adapt_permit_receive(text, strlen(text), 0)); /* malformed: ignored */
        assert(adapt_take(1) == 1 && !trate_step(1, 10000000) && adapt_take(2) == 1 &&
               !trate_step(2, 10000000) && gate_tick_hz == 30);
        stats.completed = 19;
        assert(!trate_step(20, 10000000) && gate_tick_hz == 35 && trate_switches == 1);
        adapt_reset();
    }
    stats = saved;
    memcpy(secret, saved_secret, sizeof(secret));
    wire_version = 2;
    wire_clients = 2;
    wire_lookahead = 0;
    wire_adaptive = 0;
    adapt_kmax = 0;
    lookahead_reset();
    adapt_reset();
    trate_reset();
    gate_tick_hz = saved_hz;
    gate_tick_base = saved_base;
    gate_tick_pace = 0;
    trate_write_dt = saved_write;
    memset(&gate_pace, 0, sizeof(gate_pace));
}
static void test_tick_rate(void) {
    test_tick_rate_core();
    test_tick_rate_wire();
    puts("dynamic step rate: permit field, entries (copies, refusals, late, missed, a joiner's first), switch with the pace "
         "schedule rebased, load report, test load; protocol 4 and 5 permits for slots 1, 3 and 8 of 8 PASS");
}
/* With X4.exe: the dt word from 1/30 to 1/25, 1/20 and 1/35 by compare-and-swap (what gate_sites_owned then reads), a word
 * that is not ours refused, and restore_dt puts the game's own value back after any number of switches. */
static void test_tick_rate_native_image(const char *path) {
    unsigned char *prior = image;
    int saved_installed = dt_installed, saved_restored = dt_restored;
    uint64_t saved_fixed = fixed_dt_bits, saved_saved = saved_dt_bits;
    unsigned saved_hz = gate_tick_hz, saved_base = gate_tick_base;
    int (*saved_write)(unsigned) = trate_write_dt;
    image = test_pmath_map(path);
    double clamp = 0.5;
    memcpy(X4P(0x6adfc60), &clamp, 8);
    X4P(0x6adfc58)[0] = 0;
    dt_installed = 0;
    dt_restored = 0;
    assert(gate_tick_configure(30, 1, 0) && install_dt() && *(double *)(X4P(0x6adfc60)) == 1.0 / 30.0);
    tr_arm(30, 20, 35);
    trate_write_dt = trate_dt_write;
    static const unsigned rates[3] = {25, 20, 35};
    for (unsigned i = 0; i < 3; i++) {
        const trate_entry e = {i + 1, 100 + 10 * i, rates[i]};
        assert(!trate_note(&e, 99 + 10 * i) && !trate_step(100 + 10 * i, 10000000) &&
               gate_tick_hz == rates[i]);
        assert(*(double *)(X4P(0x6adfc60)) == 1.0 / (double)rates[i] &&
               *(double *)(X4P(0x6adfc60)) == gate_tick_dt());
        double fixed;
        memcpy(&fixed, &fixed_dt_bits, 8);
        assert(fixed == 1.0 / (double)rates[i]);
    }
    /* A foreign write: the switch refuses (dt_word) and leaves the word alone. */
    double foreign = 0.25;
    memcpy(X4P(0x6adfc60), &foreign, 8);
    const trate_entry e4 = {4, 200, 30};
    assert(!trate_note(&e4, 150) && trate_step(200, 10000000) == TRATE_STOP_REASON &&
           !strcmp(trate_why, "dt_word"));
    assert(*(double *)(X4P(0x6adfc60)) == 0.25 && gate_tick_hz == 35);
    double back = 1.0 / 35.0;
    memcpy(X4P(0x6adfc60), &back, 8);
    restore_dt();
    assert(dt_restored && !dt_installed && *(double *)(X4P(0x6adfc60)) == 0.5 &&
           *(unsigned short *)(X4P(0xfa3302)) == 0x0874);
    assert(!trate_dt_write(30)); /* not installed: never written */
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    trate_reset();
    trate_write_dt = saved_write;
    memset(&gate_pace, 0, sizeof(gate_pace));
    dt_installed = saved_installed;
    dt_restored = saved_restored;
    fixed_dt_bits = saved_fixed;
    saved_dt_bits = saved_saved;
    gate_tick_hz = saved_hz;
    gate_tick_base = saved_base;
    gate_tick_pace = 0;
    puts("dynamic step rate on X4.exe: dt word switched 30 -> 25 -> 20 -> 35 Hz by compare-and-swap, a foreign word refused, restored");
}

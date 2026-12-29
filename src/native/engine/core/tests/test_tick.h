/* native_gate_tick_hz: configuration, the pace schedule and a real hold; with X4.exe: the
 * patched dt word and the clock branch at another rate, restored. */
static void test_tick(void) {
    unsigned saved_hz = gate_tick_hz;
    int saved_pace = gate_tick_pace;
    assert(gate_tick_hz == GATE_TICK_HZ_DEFAULT && gate_tick_dt() == 1.0 / 60.0 && !gate_tick_pace);
    assert(!gate_tick_configure(121, 1, 0) && !gate_tick_configure(19, 1, 0) &&
           !gate_tick_configure(30.5, 1, 0) && !gate_tick_configure(30, 2, 0) &&
           !gate_tick_configure(NAN, 1, 0) && gate_tick_hz == 60);
    for (unsigned hz = 20; hz <= 60; hz++) {
        assert(gate_tick_configure(hz, 1, 0) && gate_tick_hz == hz && gate_tick_pace == 1 &&
               gate_tick_dt() == 1.0 / (double)hz);
    }
    assert(gate_tick_configure(30, 1, 0) && gate_tick_configure(30, 1, 1) && !gate_tick_configure(60, 1, 1) &&
           !gate_tick_configure(30, 0, 1) && gate_tick_hz == 30);
    /* The prediction step follows the rate. */
    assert(PREDICT_DT == 1.0 / 30.0);
    /* Schedule: origin, then n/hz; a late frame runs at once and the next one catches up; too late re-bases. */
    gate_pace_state p = {0};
    const int64_t f = 10000000;
    assert(!gate_pace_deadline(&p, 5000, f, 30) && p.origin == 5000);
    assert(gate_pace_deadline(&p, 6000, f, 30) == 5000 + f / 30);
    assert(!gate_pace_deadline(&p, 5000 + f * 3 / 30, f, 30) && p.count == 2); /* 33 ms late: no hold */
    assert(gate_pace_deadline(&p, 5000 + f * 3 / 30, f, 30) == 5000 + f * 3 / 30 || p.count == 3);
    assert(!gate_pace_deadline(&p, 5000 + f * 10, f, 30) && p.rebases == 1 && p.origin == 5000 + f * 10 &&
           !p.count);
    /* The inputs' phase: inputs first held 10 ms after the next deadline move the origin by 12 ms once (the 2 ms cushion);
     * held in time, or not known, nothing moves; further off than the catch-up limit the re-base is the deadline's. */
    {
        const int64_t o = p.origin, next = o + f / 30;
        assert(!gate_pace_slip(&p, next - f / 1000, f, 30) && !gate_pace_slip(&p, 0, f, 30) &&
               p.origin == o && !p.slips);
        assert(gate_pace_slip(&p, next + f / 100, f, 30) &&
               p.origin == o + f / 100 + f * GATE_PACE_SLIP_CUSHION_US / 1000000 && p.slips == 1);
        assert(gate_pace_deadline(&p, next + f / 100, f, 30) ==
                       next + f / 100 + f * GATE_PACE_SLIP_CUSHION_US / 1000000 &&
               p.count == 1);
        assert(!gate_pace_slip(&p, p.origin + 2 * f / 30 + f, f, 30) && p.slips == 1);
        gate_pace_state none = {0};
        assert(!gate_pace_slip(&none, 5000, f, 30) && !none.origin);
    }
    /* What a slip or a re-base takes from the clock is owed; steps pay 5 % of their length once no late inputs are among
     * the last ones, and only what the inputs leave over; two seconds at most are owed, a stop of the session is not. */
    {
        const int64_t ms = f / 1000, open = INT64_MAX / 4, g = 3000000; /* 100000 a step, 6000 the cushion */
        gate_pace_state d = {.debt_on = 1, .lead_low = open, .lead_before = open};
        assert(!gate_pace_deadline(&d, 5000, g, 30) && gate_pace_slip(&d, 135000, g, 30) && d.debt == 36000 &&
               d.origin == 41000 && !gate_pace_pay(&d, 135000, 135000, g, 30) &&
               gate_pace_deadline(&d, 135000, g, 30) == 141000);
        assert(gate_pace_slip(&d, 242000, g, 30) && d.debt == 43000 && d.debt_made == 2 && !d.debt_dropped &&
               !gate_pace_pay(&d, 242000, 242000, g, 30) && gate_pace_deadline(&d, 242000, g, 30) == 248000);
        for (int64_t step = 3; step < 16; ++step) {
            const int64_t due = 48000 + step * 100000;
            assert(!gate_pace_pay(&d, 0, due - 60000, g, 30) && gate_pace_deadline(&d, due - 60000, g, 30) == due);
        }
        assert(gate_pace_pay(&d, 0, 1600000, g, 30) == 5000 &&
               gate_pace_deadline(&d, 1600000, g, 30) == 1643000);
        assert(gate_pace_pay(&d, 1735000, 1735000, g, 30) == 2000 && /* there 8000 before */
               gate_pace_deadline(&d, 1735000, g, 30) == 1741000);
        assert(d.debt == 36000 && d.debt_paid == 7000 && d.debt_steps == 2 &&
               gate_pace_peek(&d, 1800000, g, 30) == 1836000 && gate_pace_peek(&d, 1839000, g, 30) == 1839000);
        /* A step 1.3 s long is owed, together no more than two seconds; a stop of five seconds clears it. */
        d = (gate_pace_state){.origin = 5000, .debt_on = 1};
        assert(!gate_pace_deadline(&d, 5000 + f / 30 + 1300 * ms, f, 30) && d.debt == 1300 * ms && d.rebases == 1);
        assert(!gate_pace_deadline(&d, d.origin + f / 30 + 1300 * ms, f, 30) &&
               d.debt == GATE_PACE_OWED_MS * ms && d.debt_dropped == 1);
        assert(!gate_pace_deadline(&d, d.origin + 5 * f, f, 30) && !d.debt && d.rebases == 3);
        /* Off: a slip books nothing. */
        gate_pace_state off = {0};
        assert(!gate_pace_deadline(&off, 5000, f, 30));
        assert(gate_pace_slip(&off, off.origin + f / 30 + 10 * ms, f, 30) && !off.debt && !off.debt_made);
        /* The window: on for from..to-1 only; leaving it drops what is open. */
        const uint64_t sf = gate_pace_debt_from, st = gate_pace_debt_to;
        const gate_pace_state saved = gate_pace;
        gate_pace_debt_from = 100;
        gate_pace_debt_to = 200;
        gate_pace_debt_note(100);
        assert(gate_pace.debt_on);
        gate_pace.debt = 3 * ms;
        gate_pace_debt_note(199);
        assert(gate_pace.debt_on && gate_pace.debt == 3 * ms);
        gate_pace_debt_note(200);
        assert(!gate_pace.debt_on && !gate_pace.debt);
        gate_pace_debt_note(99);
        assert(!gate_pace.debt_on);
        gate_pace_debt_from = sf;
        gate_pace_debt_to = st;
        gate_pace = saved;
    }
    /* A real hold: 7 frames at 60 Hz take at least 6/60 s, each frame cheap. */
    assert(gate_tick_configure(60, 1, 0));
    memset(&gate_pace, 0, sizeof(gate_pace));
    gate_pace_sum_us = 0;
    LARGE_INTEGER a, b, q;
    QueryPerformanceFrequency(&q);
    QueryPerformanceCounter(&a);
    for (unsigned i = 0; i < 7; i++) {
        gate_pace_wait();
    }
    QueryPerformanceCounter(&b);
    double seconds = (double)(b.QuadPart - a.QuadPart) / (double)q.QuadPart;
    assert(seconds >= 6.0 / 60.0 - 0.001 && seconds < 1.0 && gate_pace_sum_us > 50000);
    /* Off: nothing held. */
    gate_tick_pace = 0;
    gate_pace_wait();
    assert(!gate_pace_us);
    memset(&gate_pace, 0, sizeof(gate_pace));
    gate_pace_sum_us = 0;
    gate_tick_hz = saved_hz;
    gate_tick_pace = saved_pace;
    printf("tick rate configuration, pace schedule and hold PASS (%.1f ms for 6 frames at 60 Hz)\n",
           seconds * 1000.0);
}
static void test_tick_native_image(const char *path) {
    unsigned char *prior = image;
    int saved_installed = dt_installed, saved_restored = dt_restored;
    uint64_t saved_fixed = fixed_dt_bits, saved_saved = saved_dt_bits;
    unsigned saved_hz = gate_tick_hz;
    image = test_pmath_map(path);
    double clamp = 0.5;
    memcpy(X4P(0x6adfc60), &clamp, 8);
    X4P(0x6adfc58)[0] = 0;
    dt_installed = 0;
    dt_restored = 0;
    static const unsigned rates[8] = {30, 20, 40, 60, 35, 25, 27, 59};
    for (unsigned i = 0; i < 8; i++) {
        assert(gate_tick_configure(rates[i], 0, 0));
        assert(install_dt() && dt_installed && *(unsigned short *)(X4P(0xfa3302)) == 0x9066 &&
               *(double *)(X4P(0x6adfc60)) == 1.0 / (double)rates[i]);
        double fixed;
        memcpy(&fixed, &fixed_dt_bits, 8);
        assert(fixed == 1.0 / (double)rates[i]);
        restore_dt();
        assert(dt_restored && !dt_installed && *(unsigned short *)(X4P(0xfa3302)) == 0x0874 &&
               *(double *)(X4P(0x6adfc60)) == 0.5);
    }
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    dt_installed = saved_installed;
    dt_restored = saved_restored;
    fixed_dt_bits = saved_fixed;
    saved_dt_bits = saved_saved;
    gate_tick_hz = saved_hz;
    gate_tick_pace = 0;
    puts("tick rate on X4.exe: dt word and clock branch at 30, 20, 40, 60, 35, 25, 27 and 59 Hz, each restored");
}

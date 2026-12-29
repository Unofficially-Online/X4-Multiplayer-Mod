/* native_gate_speak_order: lines due at one moment get moments of their own by their speakers' shared
 * IDs, the same on two PCs whose memory has them the other way round. X4's set of lines and its timers
 * are test_join.h's (tspoken_*). */

/* The speakers in the order in which X4's timers would call them (its map from the first time on). */
static uint32_t test_speak_order_calls(void) {
    uint32_t order = 0;
    for (unsigned i = 0; i < tspoken_entries; i++) {
        uint64_t who;
        memcpy(&who, tspoken_entry[i].object + JOIN_SPOKEN_WHO, 8);
        order = order * 0x10u + (uint32_t)(who & 0xfu);
        assert(!i || tspoken_entry[i - 1].due <= tspoken_entry[i].due);
    }
    return order;
}
static void test_speak_order(void) {
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    const double now = 1000.0, due = now + 1.0 / 30, later = due + 0.05;
    const __typeof__(stats) kept = stats;
    unsigned char saved[0x28];
    char row[256];
    void *timers = tspoken_timers, *was;
    memcpy(saved, X4P(JOIN_SPOKEN_SET), sizeof(saved));
    memcpy(&was, X4P(JOIN_SPOKEN_TICKER), 8);
    memcpy(X4P(JOIN_SPOKEN_TICKER), &timers, 8);
    join_key = tspoken_key;
    join_spoken_insert = tspoken_insert;
    join_spoken_remove = tspoken_remove;
    join_spoken_now = &tspoken_time;
    tspoken_time = now;
    speak_order_ties = speak_order_moved = speak_order_local = speak_order_last = speak_order_full = 0;
    stats.active = 1;
    stats.issued = 78;
    stats.completed = 77;
    /* two PCs: the same four lines, one of them due later, one without a shared ID; the memory's order
     * is not the same */
    static const unsigned who[2][4] = {{3, 1, 5, 2}, {5, 2, 3, 1}};
    double at[2][3];
    for (unsigned pc = 0; pc < 2u; pc++) {
        tspoken_side = pc;
        for (unsigned i = 0; i < 4u; i++) {
            tspoken_line(i, who[pc][i], 0, 65732.0, 2.0, 4, "\0\0\0", who[pc][i] == 2 ? later : due);
        }
        tspoken_moves = 0;
        assert(test_speak_order_calls() == (pc ? 0x5312u : 0x3152u)); /* as X4 would call them: unlike */
        speak_order_frame();
        assert(tspoken_moves == 3 && tspoken_entries == 4 && test_speak_order_calls() == 0x1352u);
        for (unsigned i = 0; i < 3u; i++) {
            at[pc][i] = tspoken_entry[i].due;
            assert(at[pc][i] < due && at[pc][i] > due - 1e-6 && at[pc][i] > now);
            assert(!i || at[pc][i] > at[pc][i - 1]);
        }
        assert(tspoken_entry[3].due == later);
        speak_order_frame(); /* nothing shares a moment any more: another frame changes nothing */
        assert(tspoken_moves == 3);
    }
    assert(!memcmp(at[0], at[1], sizeof(at[0]))); /* to the last bit */
    assert(speak_order_ties == 2 && speak_order_moved == 6 && speak_order_last == 78 && !speak_order_local);
    /* a line of this PC's own (no shared ID) stays where it is; one shared line beside it, too */
    tspoken_line(0, 0x11, 0, 65732.0, 2.0, 4, "\0\0\0", due);
    tspoken_line(1, 4, 0, 65732.0, 2.0, 4, "\0\0\0", due);
    tspoken_moves = 0;
    speak_order_frame();
    assert(!tspoken_moves && speak_order_local == 1);
    /* a moment far ahead waits until it is near: its lines may yet be asked sooner */
    tspoken_line(0, 6, 0, 65732.0, 2.0, 4, "\0\0\0", now + 1);
    tspoken_line(1, 4, 0, 65732.0, 2.0, 4, "\0\0\0", now + 1);
    speak_order_frame();
    assert(!tspoken_moves && tspoken_entries == 2);
    /* two lines without a timer (X4 has taken them out): nothing is put in for them */
    tspoken_line(0, 6, 0, 65732.0, 2.0, 4, "\0\0\0", 0);
    tspoken_line(1, 4, 0, 65732.0, 2.0, 4, "\0\0\0", 0);
    speak_order_frame();
    assert(!tspoken_moves && !tspoken_entries);
    /* no step (boot, loading, a picture between two steps), no session, switched off: X4's order stays */
    for (unsigned off = 0; off < 3u; off++) {
        tspoken_line(0, 6, 0, 65732.0, 2.0, 4, "\0\0\0", due);
        tspoken_line(1, 4, 0, 65732.0, 2.0, 4, "\0\0\0", due);
        stats.issued = off == 0 ? 77 : 78;
        stats.active = off != 1;
        speak_order_on = off != 2;
        speak_order_frame();
        assert(!tspoken_moves && test_speak_order_calls() == 0x64u);
    }
    speak_order_on = 1;
    assert(speak_order_status(row, sizeof(row)) > 0 && strstr(row, "ties=2 moved=6 last=78"));
    stats = kept;
    join_key = key;
    join_spoken_insert = NULL;
    join_spoken_remove = NULL;
    join_spoken_now = NULL;
    memcpy(X4P(JOIN_SPOKEN_TICKER), &was, 8);
    memcpy(X4P(JOIN_SPOKEN_SET), saved, sizeof(saved));
    printf("speak order: lines due at one moment end by their speakers' shared IDs on every PC PASS\n");
}

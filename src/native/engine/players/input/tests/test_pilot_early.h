/* players/input/pilot_early.h: records staged and checked in the step their inputs arrive in (synthetic inputs, no engine). */
static void test_pearly_blob(unsigned slot, const unsigned char *record, unsigned n) {
    char *out = blob_inputs[slot - 1];
    int at = snprintf(out, GATE_BLOB_HEX_MAX + 1, "4d0153%02x", n);
    for (unsigned i = 0; i < n; i++) {
        at += snprintf(out + at, GATE_BLOB_HEX_MAX + 1 - (size_t)at, "%02x", record[i]);
    }
}
static void test_pearly_fresh(void) {
    memset(pstk_ring, 0, sizeof(pstk_ring));
    memset(blob_inputs, 0, sizeof(blob_inputs));
}
static void test_pilot_early(void) {
    static pstk_staged ring[PILOT_SLOTS][PSTK_RING];
    static pstk_local locals[PSTK_RING];
    static char blobs[GATE_CLIENTS_MAX][GATE_BLOB_HEX_MAX + 1];
    memcpy(ring, pstk_ring, sizeof(ring));
    memcpy(locals, pstk_locals, sizeof(locals));
    memcpy(blobs, blob_inputs, sizeof(blobs));
    const unsigned s_count = pilot_slot_count, s_source = pilot_source, s_delay = pilot_delay,
                   s_mask = pstk_slot_mask, s_clients = wire_clients, s_kmax = adapt_kmax,
                   s_epoch = adapt_epoch;
    const int s_wire = wire_adaptive, s_set = adapt_source_set, s_armed = pnat_armed, s_mode = pnat_mode,
              s_capturing = pstk_capturing, s_used = used;
    const uint64_t s_start = pstk_capture_start, s_src = adapt_source;
    used = 0;
    assert(pearly_configure(0) && !pilot_early);
    /* The plan: the pilot delay k+1 (= the lag) only with it on; never below the lag; only when every slot flies by stock records. */
    const adapt_entry one = {0, 4, 4}, two = {0, 4, 5}, low = {0, 4, 3};
    adapt_kmax = 8;
    adapt_epoch = 0;
    assert(!adapt_entry_valid(&one) && adapt_entry_valid(&two) &&
           !pilot_delay_covers(PILOT_SOURCE_WIRE, 4, 3) && pilot_delay_covers(PILOT_SOURCE_WIRE, 5, 3));
    assert(pearly_configure(1) && pilot_early && adapt_entry_valid(&one) && adapt_entry_valid(&two) &&
           !adapt_entry_valid(&low));
    assert(pilot_delay_covers(PILOT_SOURCE_WIRE, 4, 3) && !pilot_delay_covers(PILOT_SOURCE_WIRE, 3, 3));
    used = 1;
    assert(pearly_configure(1) && !pearly_configure(0) && pilot_early);
    used = 0;
    pilot_slot_count = 2;
    pilot_source = PILOT_SOURCE_WIRE;
    pnat_armed = 1;
    pnat_mode = PNAT_MODE_STOCK;
    pstk_slot_mask = 1;
    assert(!pearly_ready());
    pstk_slot_mask = 3;
    assert(pearly_ready());
    /* The record's ledger: there and back, refused without the key, left out where it does not fit. */
    pstk_record r, back;
    unsigned char rec[PSTK_BYTES_MAX], other[PSTK_BYTES_MAX];
    memset(&r, 0, sizeof(r));
    r.capture16 = 20;
    const unsigned plain = pstk_encode(&r, rec);
    assert(plain == PSTK_HEAD && !rec[42]);
    r.has_ledger = 1;
    r.ledger = 0x89abcdefu;
    unsigned n = pstk_encode(&r, rec);
    assert(n == PSTK_HEAD + 4 && rec[42] == 0x80 && pstk_decode(rec, n, &back) && back.has_ledger &&
           back.ledger == 0x89abcdefu && !back.count && back.capture16 == 20);
    pilot_early = 0;
    assert(!pstk_decode(rec, n, &back));
    pilot_early = 1;
    {
        pstk_record full;
        memset(&full, 0, sizeof(full));
        full.count = PSTK_EVENTS_MAX;
        full.has_ledger = 1;
        assert(pstk_encode(&full, other) == PSTK_BYTES_MAX && other[42] == PSTK_EVENTS_MAX);
    }
    /* Captured at 20, lag 4, delay 4: staged at the start of step 24, for step 24, for both slots. */
    wire_adaptive = 1;
    wire_clients = 2;
    pilot_delay = 4;
    pstk_capture_start = 10;
    pstk_capturing = 0;
    adapt_source = 20;
    adapt_source_set = 1;
    const char *why = "-";
    r.has_ledger = 0;
    n = pstk_encode(&r, rec);
    test_pearly_fresh();
    test_pearly_blob(1, rec, n);
    test_pearly_blob(2, rec, n);
    const uint64_t staged = pearly_staged, same = pearly_same_step;
    assert(pearly_stage(24, &why) && pearly_staged == staged + 2 && pearly_same_step == same + 2);
    for (unsigned k = 0; k < 2; k++) {
        assert(pstk_ring[k][24 % PSTK_RING].present && pstk_ring[k][24 % PSTK_RING].tick == 24 &&
               pstk_ring[k][24 % PSTK_RING].length == n);
    }
    /* The probe decodes the same inputs in slot 6, after the replay consumed them: the same bytes pass, others or none are refused. */
    pstk_ring[0][24 % PSTK_RING].present = 0;
    assert(pstk_stage(1, rec, n, 24));
    memcpy(other, rec, n);
    other[1] ^= PSTK_FLAG_ACTIVE;
    assert(!pstk_stage(1, other, n, 24));
    test_pearly_fresh();
    assert(!pstk_stage(1, rec, n, 24));
    /* A delay above the lag (the slack): staged ahead, nothing at this step. */
    pilot_delay = 5;
    test_pearly_blob(1, rec, n);
    assert(pearly_stage(24, &why) && pstk_ring[0][25 % PSTK_RING].present &&
           !pstk_ring[0][24 % PSTK_RING].present);
    assert(pstk_stage(1, rec, n, 24)); /* the probe's: staged already, the same */
    /* Never late: an apply tick already past ends the session. */
    pilot_delay = 3;
    test_pearly_fresh();
    test_pearly_blob(1, rec, n);
    assert(!pearly_stage(24, &why) && !strcmp(why, "early_refused"));
    pilot_delay = 4;
    /* Only what the taken inputs were sealed with: another capture tick, or inputs of a gap step, end it. */
    adapt_source = 21;
    test_pearly_fresh();
    test_pearly_blob(1, rec, n);
    assert(!pearly_stage(24, &why) && !strcmp(why, "early_source"));
    adapt_source = 20;
    adapt_source_set = 0;
    assert(!pearly_stage(24, &why) && !strcmp(why, "early_source"));
    adapt_source_set = 1;
    strcpy(blob_inputs[0], "4d0153");
    assert(!pearly_stage(24, &why) && !strcmp(why, "early_blob"));
    strcpy(blob_inputs[0], "4d015399aa");
    assert(!pearly_stage(24, &why) && !strcmp(why, "early_blob"));
    test_pearly_fresh();
    assert(pearly_stage(24, &why)); /* no inputs */
    /* The ledger: the sender's of the capture tick equals ours, else the session ends; unknown here: not checked. */
    pearly_rows[20 % PEARLY_ROWS].tick = 20;
    pearly_rows[20 % PEARLY_ROWS].hash = 0x1234u;
    r.has_ledger = 1;
    r.ledger = 0x1234u;
    n = pstk_encode(&r, rec);
    const uint64_t checked = pearly_checked, unchecked = pearly_unchecked;
    test_pearly_fresh();
    test_pearly_blob(2, rec, n);
    assert(pearly_stage(24, &why) && pearly_checked == checked + 1);
    r.ledger = 0x1235u;
    n = pstk_encode(&r, rec);
    test_pearly_fresh();
    test_pearly_blob(2, rec, n);
    assert(!pearly_stage(24, &why) && !strcmp(why, "early_ledger"));
    pearly_rows[20 % PEARLY_ROWS].tick = 19;
    test_pearly_fresh();
    test_pearly_blob(2, rec, n);
    assert(pearly_stage(24, &why) && pearly_unchecked == unchecked + 1);
    /* A joined slot whose player is gone: the relay's ABORT stands in the first row that is not the slot's own (here
     * 20), and step 24, which needs that row's record, asks none of it: the word counts from the step's start. */
    {
        const unsigned s_absent = pilot_absent, s_rejoin = pilot_rejoin, s_look = wire_lookahead;
        const uint64_t s_from = pilot_from[1], s_until = pilot_until[1], s_enroll = pilot_enroll[1],
                       gones = pearly_gones;
        wire_lookahead = 3;
        pilot_absent = 2;
        pilot_from[1] = pilot_enroll[1] = 15;
        pilot_until[1] = UINT64_MAX;
        test_pearly_fresh();
        assert(pearly_stage(24, &why) && !pilot_slot_silent(2, 24, 4)); /* its row, without a word: needed */
        strcpy(blob_inputs[1], "4d014a080105021400000010");
        assert(pearly_stage(24, &why) && pearly_gones == gones + 1 && pilot_until[1] == 20 &&
               pilot_slot_silent(2, 24, 4) && !pilot_slot_silent(2, 23, 4));
        assert(pilot_abort_apply(2, 24, 3) && pilot_until[1] == 20); /* the probe's, later in the step: done */
        pilot_until[1] = UINT64_MAX;
        strcpy(blob_inputs[1], "4d014a080105031400000010"); /* another slot's word, or another record: not its */
        assert(pearly_stage(24, &why) && pilot_until[1] == UINT64_MAX);
        strcpy(blob_inputs[1], "4d014a0701040214000000");
        assert(pearly_stage(24, &why) && pilot_until[1] == UINT64_MAX && pearly_gones == gones + 1);
        pilot_absent = 0; /* a player from the start leaves by the permit's mask, never by this */
        strcpy(blob_inputs[1], "4d014a080105021400000010");
        assert(pearly_stage(24, &why) && pilot_until[1] == UINT64_MAX && pearly_gones == gones + 1);
        pilot_absent = s_absent;
        pilot_rejoin = s_rejoin;
        wire_lookahead = s_look;
        pilot_from[1] = s_from;
        pilot_until[1] = s_until;
        pilot_enroll[1] = s_enroll;
        test_pearly_fresh();
    }
    /* The ledger of two clients: equal while the same is replayed at the same ticks; a record a step later, or none, parts them. */
    {
        static pstk_slot_frame frames[PILOT_SLOTS];
        memcpy(frames, pstk_slot_frames, sizeof(frames));
        const uint64_t hash = pstk_frame_hash;
        uint32_t a[3] = {0, 0, 0};
        for (unsigned client = 0; client < 3; client++) {
            pearly_state = 0;
            memset(pearly_rows, 0, sizeof(pearly_rows));
            for (uint64_t t = 30; t < 36; t++) {
                pstk_frame_hash = t == 32 + (client == 1) ? 0x77u : 0u;
                pstk_slot_frames[1].tick = t;
                pstk_slot_frames[1].hash = client == 2 && t == 33 ? 0 : 0x55u;
                pearly_note(t);
            }
            assert(pearly_ledger_at(35, &a[client]) && !pearly_ledger_at(36, &a[0]));
            if (client == 0) {
                uint32_t again = 0;
                assert(pearly_ledger_at(35, &again) && again == a[0]);
            }
        }
        assert(a[0] != a[1] && a[0] != a[2]);
        memcpy(pstk_slot_frames, frames, sizeof(frames));
        pstk_frame_hash = hash;
    }
    { /* The delay follows the step rate: 6 steps, 5 from proposal 60 on (59 quiet), 6 again from 90 (step 95 without a record). */
        static adapt_entry entries[ADAPT_ENTRIES];
        memcpy(entries, adapt_entries, sizeof(entries));
        const int s_pilot = pilot_armed;
        const uint64_t s_first = pstk_first_apply, s_helds = pearly_helds;
        static pstk_record lasts[PILOT_SLOTS];
        memcpy(lasts, pstk_last_record, sizeof(lasts));
        pilot_armed = 1;
        pilot_delay_of = NULL;
        pilot_quiet_of = NULL;
        adapt_follows = 0;
        adapt_entries[0] = (adapt_entry){0, 6, 6};
        adapt_epoch = 1;
        pstk_first_apply = 10;
        const adapt_entry down = {60, 5, 5}, up = {90, 6, 6}, slack = {120, 5, 7};
        pstk_slot_mask = 1;
        assert(!adapt_entry_valid(&down));
        pstk_slot_mask = 3; /* a slot that does not fly by stock records */
        assert(!adapt_adopt(&down, 40) && adapt_follows && pilot_delay_of == adapt_lag &&
               pilot_quiet_of == adapt_quiet && adapt_epoch == 2);
        assert(!adapt_quiet(58) && adapt_quiet(59) && !adapt_quiet(60) && pilot_delay_for(58) == 6 &&
               pilot_delay_for(60) == 5);
        assert(adapt_adopt(&up, 90) == ADAPT_STOP_PLAN && adapt_epoch == 2 &&
               adapt_lag(90) == 5); /* too late */
        assert(!adapt_adopt(&up, 70) && adapt_epoch == 3 && pilot_delay_for(89) == 5 &&
               pilot_delay_for(90) == 6 && !adapt_entry_valid(&slack));
        for (unsigned i = 0; i < 60; i++) { /* more than the ring keeps */
            const adapt_entry e = {150u + 20u * i, i % 2 ? 6u : 5u, i % 2 ? 6u : 5u};
            assert(!adapt_adopt(&e, 140u + 20u * i - 10u) && adapt_lag(149u + 20u * i) == (i % 2 ? 5u : 6u) &&
                   adapt_lag(150u + 20u * i) == (i % 2 ? 6u : 5u));
        }
        pilot_delay = 6;
        adapt_source = 58;
        adapt_source_set = 1;
        pearly_delay(64);
        assert(pilot_delay == 6 && !pilot_held);
        adapt_source = 60;
        pearly_delay(65);
        assert(pilot_delay == 5 && !pilot_held);
        adapt_source_set = 0;
        pearly_delay(95);
        assert(pilot_delay == 5 && pilot_held && pearly_helds == s_helds + 1);
        pearly_delay(9);
        assert(!pilot_held); /* before the first record */
        pstk_record kept;
        memset(&kept, 0, sizeof(kept));
        kept.count = 3;
        kept.flags = PSTK_FLAG_CURSOR | PSTK_FLAG_FIRE | PSTK_FLAG_HITCH;
        kept.cursor[1] = 0.5f;
        pstk_last_record[1] = kept;
        pstk_hold_record(2, &back);
        assert(!back.count && back.flags == (PSTK_FLAG_CURSOR | PSTK_FLAG_FIRE) && back.cursor[1] == 0.5f);
        pstk_record own;
        memset(&own, 0, sizeof(own));
        memset(pstk_locals, 0, sizeof(pstk_locals));
        for (unsigned i = 0; i < 2; i++) {
            const uint64_t c = i ? 60 : 58;
            pstk_local *l = &pstk_locals[c % PSTK_RING];
            own.capture16 = (uint16_t)c;
            l->capture = c;
            l->apply = i ? 65 : 64;
            l->used = 1;
            l->length = pstk_encode(&own, l->bytes);
        }
        assert(opred_record_pending(1, 1, 64, &back) && back.capture16 == 58 &&
               opred_record_pending(1, 1, 65, &back) && back.capture16 == 60 &&
               !opred_record_pending(1, 1, 66, &back) && !opred_record_pending(1, 1, 63, &back));
        pilot_delay_of = NULL;
        pilot_quiet_of = NULL;
        pilot_held = 0;
        adapt_follows = 0;
        pilot_armed = s_pilot;
        pstk_first_apply = s_first;
        adapt_source = 20;
        adapt_source_set = 1;
        pilot_delay = 4;
        memcpy(adapt_entries, entries, sizeof(entries));
        memcpy(pstk_last_record, lasts, sizeof(lasts));
        adapt_epoch = 0;
    }
    char text[320];
    assert(pearly_status(text, sizeof(text)) && strstr(text, "on=1 delay=4 ") && !pearly_status(text, 16));
    /* Off: nothing staged, the old rule (an apply tick reached is late). */
    used = 0;
    assert(pearly_configure(0));
    r.has_ledger = 0;
    n = pstk_encode(&r, rec);
    test_pearly_fresh();
    test_pearly_blob(1, rec, n);
    assert(pearly_stage(24, &why) && !pstk_ring[0][24 % PSTK_RING].present && !pstk_stage(1, rec, n, 24) &&
           pstk_stage(1, rec, n, 23));
    memcpy(pstk_ring, ring, sizeof(ring));
    memcpy(pstk_locals, locals, sizeof(locals));
    memcpy(blob_inputs, blobs, sizeof(blobs));
    pilot_slot_count = s_count;
    pilot_source = s_source;
    pilot_delay = s_delay;
    pstk_slot_mask = s_mask;
    wire_clients = s_clients;
    adapt_kmax = s_kmax;
    adapt_epoch = s_epoch;
    wire_adaptive = s_wire;
    adapt_source_set = s_set;
    pnat_armed = s_armed;
    pnat_mode = s_mode;
    pstk_capturing = s_capturing;
    used = s_used;
    pstk_capture_start = s_start;
    adapt_source = s_src;
    printf("pilot early: plan rule/record ledger/staged in the arriving step/probe's check/late, source and ledger stops/a slot that is gone/off tests PASS\n");
}

/* Bulk lane (core/net/bulk_lane.h) against a loopback UDP socket standing in for the relay: the hello until
 * NGBLON, an own record's chunks paced and sent again, NGBLOK, the same bytes again as an offer, NGBLNEED,
 * another client's record joined and checked by its name, refusals; bytes as they are, the burst that goes with
 * the line and its portions. No engine hooks or simulation here. */
#define TBL_TOKEN "cccccccccccccccccccccccccccccccc"
typedef union {
    struct sockaddr any;
    struct sockaddr_in in;
} tbl_address;
/* A step now, after short ones: these tests go by the times a step of BLANE_STEP_MS has. */
static void tbl_pump(ULONGLONG now) {
    blane.step_ms8 = 0;
    blane_pump(now);
}
/* The relay's next datagram into out (NUL-terminated): its length, 0 when none came within the timeout. What a lane
 * sends beside this thread is on its way first. */
static int tbl_read(SOCKET relay, char *out, int capacity) {
    (void)x4_ahead_join(X4_AHEAD_SENDS);
    int n = recv(relay, out, capacity - 1, 0);
    if (n <= 0) {
        return 0;
    }
    out[n] = 0;
    return n;
}
static void tbl_drain(SOCKET relay) {
    char d[BLANE_DATAGRAM_MAX + 64];
    while (tbl_read(relay, d, sizeof(d))) {
    }
}
static int tbl_say(const char *text) {
    return blane_receive(text, strlen(text));
}
/* The relay's chunks of one record read into record; how many datagrams came. */
static unsigned tbl_chunks(SOCKET relay, unsigned char *record, unsigned length, const char *id) {
    char d[BLANE_DATAGRAM_MAX + 64], head[160];
    unsigned count = 0;
    int n;
    snprintf(head, sizeof(head), "NGBL|1|%s|1|%s|%u|", TBL_TOKEN, id, length);
    while ((n = tbl_read(relay, d, sizeof(d))) > 0) {
        assert((unsigned)n <= BLANE_DATAGRAM_MAX && !strncmp(d, head, strlen(head)));
        const char *p = d + strlen(head), *bar = strchr(p, '|');
        assert(bar);
        unsigned index = (unsigned)atoi(p);
        const unsigned at = index * BLANE_CHUNK, size = length - at < BLANE_CHUNK ? length - at : BLANE_CHUNK;
        assert(blane_unhex(bar + 1, strlen(bar + 1), record + at, size));
        ++count;
    }
    return count;
}
/* NGBLF datagrams of a record of slot `from` to this client (slot 1), in order. */
static void tbl_feed(const unsigned char *record, unsigned length, const char *id, unsigned from) {
    static char d[BLANE_DATAGRAM_MAX + 64];
    for (unsigned i = 0; i * BLANE_CHUNK < length; i++) {
        const unsigned at = i * BLANE_CHUNK, size = length - at < BLANE_CHUNK ? length - at : BLANE_CHUNK;
        int n = snprintf(d, sizeof(d), "NGBLF|1|%s|1|%u|%s|%u|%u|", TBL_TOKEN, from, id, length, i);
        blane_hex(record + at, size, d + n);
        assert(blane_receive(d, strlen(d)) == 1);
    }
}
/* The relay's runs of one record (NGBR) read into record; how many datagrams came, and of them with a stamp. */
static unsigned tbl_runs(SOCKET relay, unsigned char *record, unsigned length, const char *id, unsigned *stamps) {
    char d[BLANE_DATAGRAM_MAX + 64], head[160];
    unsigned count = 0;
    int n;
    *stamps = 0;
    snprintf(head, sizeof(head), "NGBR|1|%s|1|%s|%u|", TBL_TOKEN, id, length);
    while ((n = tbl_read(relay, d, sizeof(d))) > 0) {
        assert((unsigned)n <= BLANE_DATAGRAM_MAX && !strncmp(d, head, strlen(head)));
        char *end;
        const unsigned index = (unsigned)strtoul(d + strlen(head), &end, 10);
        assert(*end == '|');
        *stamps += strtoul(end + 1, &end, 10) != 0;
        assert(*end == '|');
        const ptrdiff_t left = d + n - (end + 1); /* two chunks, or the one that was asked for alone */
        const unsigned size = blane_span(length, index, left > BLANE_CHUNK ? BLANE_RUN : 1u);
        assert(left == (ptrdiff_t)size);
        memcpy(record + index * BLANE_CHUNK, end + 1, size);
        ++count;
    }
    return count;
}
static uint64_t tbl_clock_us;
static uint64_t tbl_us(void) {
    return tbl_clock_us;
}
static void tbl_name(const unsigned char *bytes, size_t n, unsigned char name[BLANE_ID],
                     char id[2 * BLANE_ID + 1]) {
    unsigned char digest[32];
    lockstep_sha256(bytes, n, digest);
    memcpy(name, digest, BLANE_ID);
    blane_hex(name, BLANE_ID, id);
}
static void tbl_clear(void) {
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        blane_free(&blane.records[i]);
    }
    blane.bytes = 0;
    blane.on = 0;
    blane.token[0] = 0;
    blane.slot = 0;
}
/* Off: the hello once a second and beside it that this gate reads bytes; another session's or slot's NGBLON changes
 * nothing; then on. A relay that never says NGBLRW is asked BLANE_RAW_ASKS times more. */
static void tbl_hello(SOCKET relay) {
    char d[BLANE_DATAGRAM_MAX + 64];
    unsigned char name[BLANE_ID], eight[8] = {1, 2, 3, 4, 5, 6, 7, 8};
    assert(!blane_armed() && !blane_put(eight, sizeof(eight), name));
    tbl_pump(1000);
    assert(tbl_read(relay, d, sizeof(d)) && !strncmp(d, "NGBLHI|1|" TBL_TOKEN "|1|", 44) && strlen(d) == 60);
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, "NGBLRW|1|" TBL_TOKEN "|1"));
    tbl_pump(1500);
    assert(!tbl_read(relay, d, sizeof(d)));
    tbl_pump(2000);
    assert(tbl_read(relay, d, sizeof(d)) && tbl_read(relay, d, sizeof(d)));
    assert(tbl_say("NGBLON|1|" TBL_TOKEN "|2") == 1 && !blane_armed());
    assert(tbl_say("NGBLON|1|dddddddddddddddddddddddddddddddd|1") == 1 && !blane_armed());
    assert(tbl_say("NGGO|5|" TBL_TOKEN "|1|7|-|0|0:3:5|00||") == 0);
    assert(tbl_say("NGBLON|1|" TBL_TOKEN "|1") == 1 && blane_armed());
    tbl_pump(2999);
    assert(!tbl_read(relay, d, sizeof(d)));
    for (unsigned i = 0; i < BLANE_RAW_ASKS + 2u; i++) {
        tbl_pump(3000u + 1000u * i);
    }
    for (unsigned i = 0; i < BLANE_RAW_ASKS; i++) {
        assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, "NGBLRW|1|" TBL_TOKEN "|1"));
    }
    assert(!tbl_read(relay, d, sizeof(d)) && !blane.raw);
}
/* An own record: named by its SHA-256, 15 chunks paced 8 a pump, again after BLANE_RESEND_MS until NGBLOK
 * (not while the OK can still come: two round trips through the relay at 150 ms each way); the same
 * bytes again (a re-Confirm) held by everybody: nothing travels. */
static void tbl_own(SOCKET relay) {
    static unsigned char record[7427], got[7427];
    unsigned char name[BLANE_ID], put[BLANE_ID];
    char id[2 * BLANE_ID + 1], text[256];
    for (unsigned i = 0; i < sizeof(record); i++) {
        record[i] = (unsigned char)(i * 13u + 5u);
    }
    tbl_name(record, sizeof(record), name, id);
    assert(blane_put(record, sizeof(record), put) == 1 && !memcmp(put, name, BLANE_ID));
    assert(!strcmp(blane_held(name), "sending") && !blane_ok(name));
    tbl_pump(3000);
    assert(tbl_chunks(relay, got, sizeof(got), id) == BLANE_BURST);
    tbl_pump(3010);
    assert(tbl_chunks(relay, got, sizeof(got), id) == 15u - BLANE_BURST &&
           !memcmp(got, record, sizeof(record)));
    tbl_pump(3100);
    assert(tbl_chunks(relay, got, sizeof(got), id) == 0);
    tbl_pump(3010 + 4u * 150u);
    assert(tbl_chunks(relay, got, sizeof(got), id) == 0);
    tbl_pump(3010 + BLANE_RESEND_MS);
    assert(tbl_chunks(relay, got, sizeof(got), id) == BLANE_BURST);
    snprintf(text, sizeof(text), "NGBLOK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1 && blane_ok(name) && !strcmp(blane_held(name), "ok"));
    tbl_pump(5000);
    assert(tbl_chunks(relay, got, sizeof(got), id) == 0);
    assert(blane_put(record, sizeof(record), put) == 2);
    assert(blane_get(name, got, sizeof(got)) == sizeof(record) && !memcmp(got, record, sizeof(record)));
    assert(blane_get(name, got, 100) == 0);
}
/* The same length again with chunk 0 changed (a re-Confirm with a new base fingerprint): the offer names the
 * record every client holds and the chunks taken from it, and only chunk 0 travels; another client's change
 * of base is built from the base this client holds. */
static void tbl_rebase(SOCKET relay) {
    static unsigned char record[7427], got[7427];
    unsigned char name[BLANE_ID], base[BLANE_ID], put[BLANE_ID];
    char id[2 * BLANE_ID + 1], base_id[2 * BLANE_ID + 1], text[256], d[BLANE_DATAGRAM_MAX + 64];
    for (unsigned i = 0; i < sizeof(record); i++) {
        record[i] = (unsigned char)(i * 13u + 5u);
    }
    tbl_name(record, sizeof(record), base, base_id); /* tbl_own's record: OK'd */
    record[3] ^= 1u;
    tbl_name(record, sizeof(record), name, id);
    assert(blane_put(record, sizeof(record), put) == 1 && !memcmp(put, name, BLANE_ID));
    tbl_pump(7000);
    snprintf(text, sizeof(text), "NGBLO|1|%s|1|%s|%u|%s|fe7f", TBL_TOKEN, id, (unsigned)sizeof(record),
             base_id);
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text));
    memset(got, 0, sizeof(got));
    assert(tbl_chunks(relay, got, sizeof(got), id) == 1u && !memcmp(got, record, BLANE_CHUNK));
    snprintf(text, sizeof(text), "NGBLOK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1 && blane_ok(name));
    /* Another client's change of tbl_own's record: chunk 1 differs. */
    record[3] ^= 1u;
    record[600] ^= 1u;
    tbl_name(record, sizeof(record), name, id);
    snprintf(text, sizeof(text), "NGBLFO|1|%s|1|2|%s|%u|%s|fd7f", TBL_TOKEN, id, (unsigned)sizeof(record),
             base_id);
    assert(tbl_say(text) == 1 && !strcmp(blane_held(name), "partial") && !tbl_read(relay, d, sizeof(d)));
    static char chunk[BLANE_DATAGRAM_MAX + 64];
    int n = snprintf(chunk, sizeof(chunk), "NGBLF|1|%s|1|2|%s|%u|1|", TBL_TOKEN, id,
                     (unsigned)sizeof(record));
    blane_hex(record + BLANE_CHUNK, BLANE_CHUNK, chunk + n);
    assert(tbl_say(chunk) == 1 && !strcmp(blane_held(name), "whole"));
    assert(blane_get(name, got, sizeof(got)) == sizeof(record) && !memcmp(got, record, sizeof(record)));
    snprintf(text, sizeof(text), "NGBLACK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text));
}
/* Another client's record: joined, checked by its name, acknowledged (again for a repeat); this client
 * confirming
 * those bytes itself offers them; NGBLNEED: the chunks. */
static void tbl_other(SOCKET relay) {
    static unsigned char other[1500], got[1500];
    unsigned char name[BLANE_ID];
    char id[2 * BLANE_ID + 1], text[256], d[BLANE_DATAGRAM_MAX + 64];
    for (unsigned i = 0; i < sizeof(other); i++) {
        other[i] = (unsigned char)(i ^ 90u);
    }
    tbl_name(other, sizeof(other), name, id);
    assert(!blane_held(name));
    tbl_feed(other, sizeof(other), id, 2);
    assert(!strcmp(blane_held(name), "whole") && blane_get(name, got, sizeof(got)) == sizeof(other) &&
           !memcmp(got, other, sizeof(other)));
    snprintf(text, sizeof(text), "NGBLACK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text) && !tbl_read(relay, d, sizeof(d)));
    tbl_feed(other, sizeof(other), id, 2);
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text));
    tbl_drain(relay);
    assert(blane_put(other, sizeof(other), name) == 1 && !strcmp(blane_held(name), "sending"));
    tbl_pump(6000);
    snprintf(text, sizeof(text), "NGBLO|1|%s|1|%s|%u", TBL_TOKEN, id, (unsigned)sizeof(other));
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text) && !tbl_read(relay, d, sizeof(d)));
    snprintf(text, sizeof(text), "NGBLNEED|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1);
    memset(got, 0, sizeof(got));
    tbl_pump(6010);
    assert(tbl_chunks(relay, got, sizeof(got), id) == 3u && !memcmp(got, other, sizeof(other)));
}
/* Bytes that are not the named record: never whole; malformed chunks: refused. */
static void tbl_refusals(SOCKET relay) {
    static unsigned char wrong[1500], got[1500];
    unsigned char name[BLANE_ID];
    char id[2 * BLANE_ID + 1], text[256], d[BLANE_DATAGRAM_MAX + 64];
    for (unsigned i = 0; i < sizeof(wrong); i++) {
        wrong[i] = (unsigned char)(i ^ 90u);
    }
    wrong[700] ^= 1u;
    const unsigned char third[] = {116, 104, 105, 114, 100}; /* "third" */
    tbl_name(third, sizeof(third), name, id);
    const uint64_t bad = blane.bad;
    tbl_feed(wrong, sizeof(wrong), id, 2);
    assert(blane.bad == bad + 1 && !blane_get(name, got, sizeof(got)) && !tbl_read(relay, d, sizeof(d)));
    snprintf(text, sizeof(text), "NGBLF|1|%s|1|2|%s|1500|3|00", TBL_TOKEN, id); /* index past the end */
    assert(tbl_say(text) == 1 && blane.bad == bad + 2);
    snprintf(text, sizeof(text), "NGBLF|1|%s|1|2|%s|1500|0|0", TBL_TOKEN, id); /* odd hex */
    assert(tbl_say(text) == 1 && blane.bad == bad + 3);
    char status[960];
    assert(blane_status(status, sizeof(status)) && strstr(status, "on=1 ") && strstr(status, "wholes=2 ") &&
           strstr(status, "oks=2 ") && strstr(status, "needs=1 ") && strstr(status, " raw=0 burst=8 "));
}
/* `times` answers of the relay to a stamp, each the same. */
static void tbl_go(unsigned times, unsigned queue, unsigned late, unsigned most) {
    char text[128];
    snprintf(text, sizeof(text), "NGBLGO|1|%s|1|%u|%u|%u|300", TBL_TOKEN, queue, late, most);
    while (times--) {
        assert(tbl_say(text) == 1);
    }
}
/* How many go in a step: up while the line takes them, down when every one of the last answers says that it is full. */
/* An answer takes 300 ms and thirty steps begin in a second: nine are on their way, and only when all nine say that the line
 * takes the last one more there is another. */
static void tbl_grow(void) {
    const ULONGLONG now = blane.now_ms;
    memset(blane.took, 0, sizeof(blane.took));
    blane.now_ms = 2000000;
    assert(blane_steps_away() == 0);
    for (unsigned i = 0; i < 60; i++) {
        blane.now_ms = 2000000 + i * 100u / 3u;
        blane_may();
    }
    assert(blane_steps_away() == 9u);
    blane_fewer(BLANE_BURST_LEAST);
    blane.met = 0;
    tbl_go(8, 0, 0, 32);
    assert(blane.burst == BLANE_BURST_LEAST);
    tbl_go(1, 0, 0, 32);
    assert(blane.burst == BLANE_BURST_LEAST + 1u);
    tbl_go(18, 0, 0, 32);
    assert(blane.burst == BLANE_BURST_LEAST + 3u);
    blane.now_ms += 1000; /* no step for a second: every answer counts */
    assert(blane_steps_away() == 0);
    memset(blane.took, 0, sizeof(blane.took));
    blane.now_ms = now;
}
/* A step of 133 ms has room for four times as much as one of 33, and an input may stand four times as long in the line; a
 * shorter step changes nothing, and what is longer than BLANE_STALL_MS is no step. */
static void tbl_long_steps(void) {
    const unsigned before = blane.step_ms8;
    blane.step_ms8 = 0;
    for (unsigned i = 0; i < 80; i++) {
        blane_step_took(16);
    }
    assert(blane_by_step(32) == 32u && blane_by_step(1) == 1u);
    /* one stall is a few ms of the mean; a game of nothing but such steps has the longest waits */
    const unsigned mean = blane.step_ms8;
    blane_step_took((ULONGLONG)-5);
    assert(blane.step_ms8 == mean - mean / 8u + BLANE_STALL_MS);
    for (unsigned i = 0; i < 80; i++) {
        blane_step_took(4000);
    }
    assert(blane_by_step(32) == 128u);
    blane.step_ms8 = mean;
    for (unsigned i = 0; i < 80; i++) {
        blane_step_took(66);
    }
    assert(blane.step_ms8 / 8u >= 64u && blane.step_ms8 / 8u <= 66u && blane_by_step(32) >= 62u && blane_by_step(32) <= 64u);
    for (unsigned i = 0; i < 80; i++) {
        blane_step_took(200);
    }
    assert(blane_by_step(32) == 128u && blane_by_step(1) == 4u);
    /* what waits for a look at the socket waits longer, too */
    const unsigned answer = blane.answer;
    blane.answer = 280;
    assert(blane_longer(1) == 3u * BLANE_STEP_MS && blane_ok_ms() == BLANE_RESEND_MS + 9u * BLANE_STEP_MS);
    blane.step_ms8 = 0;
    assert(!blane_longer(3) && blane_ok_ms() == BLANE_RESEND_MS);
    blane.answer = 600;
    assert(blane_ok_ms() == 1000u);
    blane.answer = answer;
    for (unsigned i = 0; i < 80; i++) {
        blane_step_took(200);
    }
    blane.burst = 20;
    blane.full = 1;
    blane.met = 0;
    blane.good = blane.looks = 0;
    blane.low = UINT32_MAX;
    tbl_go(1, 4u * BLANE_QUEUE_MS, 0, 16);
    assert(blane.burst == 24u && blane.most == 64u);
    tbl_go(40, 0, 0, 16);
    assert(blane.burst == 64u && !blane.met);
    blane.looks = 0;
    blane.low = UINT32_MAX;
    tbl_go(BLANE_LOOK, 4u * BLANE_QUEUE_MS + 1u, 0, 16);
    assert(blane.burst == 48u && blane.met);
    blane.step_ms8 = before;
}
static void tbl_burst(void) {
    memset(blane.took, 0, sizeof(blane.took)); /* no step yet: every answer counts */
    blane.burst = BLANE_BURST;
    blane.full = 1;
    blane.met = 0; /* tbl_own's record went twice: that was a full line's sign */
    blane.good = blane.looks = 0;
    blane.low = UINT32_MAX;
    tbl_go(1, 0, 0, 32);
    assert(blane.burst == 9u && !blane.asked_us && !blane.met && blane.answer == 300u);
    tbl_go(1, BLANE_QUEUE_MS, 0, 32); /* as long as it may be */
    assert(blane.burst == 10u);
    blane.full = 0;
    tbl_go(3, 0, 0, 32); /* nothing more to send: no reason for more */
    assert(blane.burst == 10u);
    blane.full = 1;
    tbl_go(40, 0, 0, 32);
    assert(blane.burst == 32u);
    blane.looks = 0;
    blane.low = UINT32_MAX;
    for (unsigned i = 0; i < 40; i++) { /* a line that brings one of four in time is not full: jitter */
        tbl_go(1, i % 4u != 3 ? 60 : 3, 0, 32);
    }
    assert(blane.burst == 32u && !blane.met);
    tbl_go(BLANE_LOOK - 1u, BLANE_QUEUE_MS + 1u, 0, 32);
    assert(blane.burst == 32u);
    tbl_go(1, BLANE_QUEUE_MS + 1u, 0, 32); /* an input would wait: a quarter less, then look again */
    assert(blane.burst == 24u && blane.met);
    tbl_go(BLANE_LOOK - 1u, 60000, 0, 32);
    assert(blane.burst == 24u);
    tbl_go(1, BLANE_FULL_MS, 0, 32);
    assert(blane.burst == 18u);
    blane.burst = 25;
    tbl_go(BLANE_LOOK, BLANE_FULL_MS + 1u, 0, 32); /* well over full: half of it */
    assert(blane.burst == 13u);
    tbl_go(200, 60000, 0, 32);
    assert(blane.burst == BLANE_BURST_LEAST);
    tbl_go(BLANE_CALM - 1u, 0, 0, 32); /* the line's end is known now: up again, but slowly */
    assert(blane.burst == BLANE_BURST_LEAST);
    tbl_go(1, 0, 0, 32);
    assert(blane.burst == BLANE_BURST_LEAST + 1u);
    tbl_grow();
    tbl_long_steps();
    /* others send too: the share the relay names is the most */
    blane.burst = 30;
    tbl_go(1, 0, 0, 16);
    assert(blane.burst == 16u);
    tbl_go(1, 0, 0, 3);
    assert(blane.burst == BLANE_BURST);
    tbl_go(1, 0, 0, 1000);
    assert(blane.most == BLANE_BURST_MOST);
    /* an answer was late */
    blane.burst = 30;
    tbl_go(1, 0, 1, 32);
    assert(blane.burst == BLANE_BURST);
    blane.burst = 5;
    tbl_go(1, 0, 2, 32); /* never more for that */
    assert(blane.burst == 5u);
    tbl_go(1, 0, 0, 32);
    blane_fewer(0);
    assert(blane.burst == BLANE_BURST_LEAST);
}
/* Two send, so each has half of what a line takes. A player who waits for this one's sector gets the whole of it: half more at
 * once, all when the answers to that are good; then it is as before. A line that is full at more than a share says so once. */
static void tbl_hurry(void) {
    const uint64_t hurries = blane.hurries, rushed = blane.rushed;
    const int raw = blane.raw;
    memset(blane.took, 0, sizeof(blane.took)); /* no step yet: every answer counts */
    blane.raw = blane.full = 1;
    blane.met = 0;
    blane.burst = 15;
    tbl_go(1, 0, blane.late, 16);
    assert(blane.burst == 16u && blane_top() == 16u);
    tbl_go(20, 0, blane.late, 16);
    assert(blane.burst == 16u);
    blane_hurry(1);
    blane_hurry(1);
    assert(blane.burst == 24u && blane.hurries == hurries + 1 && blane_top() == 32u);
    tbl_go(1, 0, blane.late, 16);
    assert(blane.burst == 32u);
    tbl_go(9, 0, blane.late, 16);
    assert(blane.burst == 32u);
    blane_hurry(0);
    blane_hurry(0);
    assert(blane.burst == 16u && blane_top() == 16u && !blane.met && !blane.end);
    /* a line that takes 20 */
    blane_hurry(1);
    blane.looks = 0;
    blane.low = UINT32_MAX;
    tbl_go(BLANE_LOOK, 60, blane.late, 16);
    assert(blane.burst == 16u && blane.end == 18u && blane_top() == 18u && blane.met);
    tbl_go(BLANE_CALM, 0, blane.late, 16);
    assert(blane.burst == 18u);
    blane_hurry(0);
    assert(blane.burst == 16u);
    blane_hurry(1);
    assert(blane.burst == 18u);
    blane.looks = 0;
    blane.low = UINT32_MAX;
    tbl_go(BLANE_LOOK, BLANE_QUEUE_MS + 1u, blane.late, 16); /* not even that: from then on its share is all */
    assert(blane.burst == 16u && blane.end == 13u && blane_top() == 16u);
    tbl_go(BLANE_LOOK, BLANE_QUEUE_MS + 1u, blane.late, 16);
    assert(blane.burst == 12u);
    blane_hurry(0);
    /* one that takes less than a share grows as ever, and keeps that */
    blane_hurry(1);
    assert(blane.burst == 12u);
    tbl_go(BLANE_CALM, 0, blane.late, 16);
    assert(blane.burst == 13u);
    blane_hurry(0);
    assert(blane.burst == 13u && blane.hurries == hurries + 4 && blane.rushed == rushed);
    blane.end = 0;
    blane.met = 0;
    blane.raw = raw;
}
/* What fills the line: what it took, or what the steps' bursts had room for; both of the last second. */
static void tbl_fills(void) {
    const ULONGLONG now = blane.now_ms;
    const unsigned burst = blane.burst, answer = blane.answer;
    const int raw = blane.raw;
    blane_record whole = {0};
    memset(blane.took, 0, sizeof(blane.took));
    blane.now_ms = 1000000;
    blane.answer = 300;
    blane.raw = 1;
    assert(blane_fills() == 0);
    blane.burst = 16;
    for (unsigned i = 0; i < 40; i++, blane.now_ms += 50) {
        blane_may();
    }
    blane.now_ms -= 50;
    assert(blane_fills() == 20u * 16u * 1024u * 3u / 10u); /* twenty steps, not the forty */
    whole.length = 400000;
    whole.next = whole.chunks = (whole.length + BLANE_CHUNK - 1u) / BLANE_CHUNK;
    blane_took(&whole);
    assert(blane_fills() == 400000u * 3u / 10u * 5u / 4u); /* it took more than that */
    blane.now_ms += 1000;
    assert(blane_fills() == 0);
    blane.burst = BLANE_BURST; /* a slow line, or nobody knows yet: only what it took counts */
    blane_may();
    assert(blane_fills() == 0);
    blane.burst = 9;
    blane_may();
    assert(blane_fills() == 9u * 1024u * 3u / 10u);
    blane.raw = 0; /* nobody says what it takes */
    blane.now_ms += 1000;
    blane_may();
    assert(blane_fills() == 0);
    memset(blane.took, 0, sizeof(blane.took));
    blane.now_ms = now;
    blane.burst = burst;
    blane.answer = answer;
    blane.raw = raw;
}
/* The relay asks for what it misses of the record (79 chunks): those chunks again, not what did not go yet; of most of it the
 * rest as a round. */
static void tbl_missed(SOCKET relay, blane_record *r, const char *id) {
    static unsigned char got[40000];
    char text[192];
    unsigned stamps;
    static const struct {
        unsigned index, count, next, runs, after;
    } asks[] = {{3, 1, 79, 1, 79},   {3, 5, 79, 3, 79},  {78, 1, 79, 1, 79}, {70, 16, 79, 5, 79}, {40, 1, 40, 0, 40},
                {38, 9, 40, 1, 40},  {0, 30, 40, 8, 40}, {79, 1, 79, 0, 79}, {5, 0, 79, 0, 79},   {5, 9999, 79, 0, 79},
                {10, 17, 79, 0, 10}, {0, 79, 79, 0, 0}};
    for (unsigned i = 0; i < sizeof(asks) / sizeof(*asks); i++) {
        r->next = asks[i].next;
        memset(got, 0, sizeof(got));
        snprintf(text, sizeof(text), "NGBLGP|1|%s|1|%s|%u|%u", TBL_TOKEN, id, asks[i].index, asks[i].count);
        assert(tbl_say(text) == 1 && r->next == asks[i].after);
        assert(tbl_runs(relay, got, sizeof(got), id, &stamps) == asks[i].runs && !stamps);
        const unsigned at = asks[i].index * BLANE_CHUNK;
        assert(!asks[i].runs || !memcmp(got + at, r->bytes + at, blane_span(r->length, asks[i].index, 1u)));
    }
    r->next = r->chunks;
    blane.left = 5; /* this step's datagrams: those are of them */
    tbl_clock_us = blane.portion_us;
    snprintf(text, sizeof(text), "NGBLGP|1|%s|1|%s|0|5", TBL_TOKEN, id);
    assert(tbl_say(text) == 1 && blane.left == 2u && tbl_runs(relay, got, sizeof(got), id, &stamps) == 3u);
    blane.left = 0;
}
/* The relay reads bytes: an own record as it is, two chunks a datagram; as many a step as the line takes, in portions of
 * at least BLANE_BURST, BLANE_PORTION_US apart; the first of a step, right behind the player's input, has the stamp. */
static void tbl_raw_own(SOCKET relay) {
    static unsigned char record[40000], got[40000];
    unsigned char name[BLANE_ID], put[BLANE_ID];
    char id[2 * BLANE_ID + 1], text[256];
    unsigned stamps;
    for (unsigned i = 0; i < sizeof(record); i++) {
        record[i] = (unsigned char)(i * i >> 3); /* every byte, 0 and '|' too */
    }
    tbl_name(record, sizeof(record), name, id);
    blane_us_test = tbl_us;
    tbl_clock_us = 5000000u;
    assert(tbl_say("NGBLRW|1|" TBL_TOKEN "|2") == 1 && !blane.raw); /* another slot's */
    assert(tbl_say("NGBLRW|1|" TBL_TOKEN "|1") == 1 && blane.raw && blane.burst == BLANE_BURST);
    assert(blane_put(record, sizeof(record), put) == 1);
    tbl_pump(20000);
    assert(tbl_runs(relay, got, sizeof(got), id, &stamps) == 8u && stamps == 1u && blane.used && !blane.full);
    blane.burst = 9;
    tbl_pump(20033);
    assert(tbl_runs(relay, got, sizeof(got), id, &stamps) == 8u && stamps == 1u && blane.left == 1u);
    assert(blane.full && !blane.used);
    tbl_clock_us += BLANE_PORTION_US - 1u;
    assert(tbl_say("NGGO|5|" TBL_TOKEN "|1|7|-|0|0:3:5|00||") == 0); /* whatever comes: the socket is read between steps */
    assert(tbl_runs(relay, got, sizeof(got), id, &stamps) == 0);
    tbl_clock_us += 1u;
    assert(!blane_receive(NULL, 0));
    assert(tbl_runs(relay, got, sizeof(got), id, &stamps) == 1u && !stamps && !blane.left && blane.full && blane.used);
    assert(!blane_receive(NULL, 0) && tbl_runs(relay, got, sizeof(got), id, &stamps) == 0);
    /* 32 a step: 16 now, the rest (the record's last 7) in the second portion */
    blane.burst = 32;
    tbl_pump(20066);
    assert(tbl_runs(relay, got, sizeof(got), id, &stamps) == 16u && stamps == 1u && blane.left == 16u);
    tbl_clock_us += BLANE_PORTION_US;
    assert(!blane_receive(NULL, 0));
    assert(tbl_runs(relay, got, sizeof(got), id, &stamps) == 7u && !blane.left && blane.full && !blane.used);
    assert(!memcmp(got, record, sizeof(record)));
    tbl_burst();
    tbl_hurry();
    tbl_fills();
    /* the relay's OK is late: the record, the only one that waits, goes again after the same time; no word of the relay for a second: half as many */
    blane_record *const r = blane_find(name);
    assert(r && r->next == r->chunks && !r->tries);
    for (unsigned i = 0; i < 4; i++) {
        r->next = r->chunks;
        r->sent_ms = 30000;
        blane.burst = 30;
        tbl_pump(30000 + BLANE_RESEND_MS - 1);
        assert(blane.burst == 30u && tbl_runs(relay, got, sizeof(got), id, &stamps) == 0);
        tbl_pump(30000 + BLANE_RESEND_MS);
        assert(blane.burst == BLANE_BURST && !blane.left && r->tries == i + 1u && r->next == r->chunks &&
               tbl_runs(relay, got, sizeof(got), id, &stamps) == 1u && !stamps); /* its end alone: who misses more asks */
    }
    tbl_missed(relay, r, id);
    blane.answer = 1000; /* a line on which it takes that long: half more is waited, and 0.1 s */
    r->next = r->chunks;
    r->sent_ms = 30000;
    r->tries = 0;
    tbl_pump(31599);
    assert(!r->tries && tbl_runs(relay, got, sizeof(got), id, &stamps) == 0);
    tbl_pump(31600);
    assert(r->tries == 1u && tbl_runs(relay, got, sizeof(got), id, &stamps) == 1u);
    r->next = 0; /* a whole round's first datagram asks; a repeat's does not */
    blane.burst = 30;
    tbl_pump(31633);
    assert(tbl_runs(relay, got, sizeof(got), id, &stamps) == 15u && stamps == 1u && blane.asked_us == tbl_clock_us);
    blane.left = 0;
    tbl_clock_us += BLANE_GO_MS * 1000u + 1u;
    snprintf(text, sizeof(text), "NGBLOK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1 && blane_ok(name));
    tbl_pump(40000);
    assert(blane.burst == 15u && !blane.asked_us && tbl_runs(relay, got, sizeof(got), id, &stamps) == 0);
    /* malformed: nothing changes */
    const uint64_t bad = blane.bad;
    assert(tbl_say("NGBLGO|1|" TBL_TOKEN "|1|60001|0|32|0") == 1 &&
           tbl_say("NGBLGO|1|" TBL_TOKEN "|1|0|0|32") == 1 && tbl_say("NGBLGO|1|" TBL_TOKEN "|1|0|-1|32|0") == 1 &&
           blane.bad == bad + 3 && blane.burst == 15u);
}
/* One datagram of bytes of slot 2's record of `length` bytes, `size` of them from `bytes`: as chunks from `index` on. */
static void tbl_feed_raw(const unsigned char *bytes, unsigned size, unsigned length, const char *id, unsigned index) {
    static char d[BLANE_DATAGRAM_MAX + 64];
    const int n = snprintf(d, sizeof(d), "NGBRF|1|%s|1|2|%s|%u|%u|", TBL_TOKEN, id, length, index);
    memcpy(d + n, bytes, size);
    assert(blane_is_raw(d, (size_t)n + size) && blane_receive(d, (size_t)n + size) == 1);
}
/* Another client's record as bytes, whatever they are; a chunk alone or two; the wrong length or place: refused. */
static void tbl_raw_other(SOCKET relay) {
    static unsigned char other[2600], got[2600];
    unsigned char name[BLANE_ID];
    char id[2 * BLANE_ID + 1], text[256], d[BLANE_DATAGRAM_MAX + 64];
    for (unsigned i = 0; i < sizeof(other); i++) {
        other[i] = i % 3u ? 0 : '|';
    }
    other[1024] = 'N';
    tbl_name(other, sizeof(other), name, id);
    uint64_t bad = blane.bad;
    tbl_feed_raw(other, 1023, sizeof(other), id, 0);
    tbl_feed_raw(other, 1025, sizeof(other), id, 0);
    tbl_feed_raw(other, 0, sizeof(other), id, 0);
    tbl_feed_raw(other, 511, sizeof(other), id, 0);
    tbl_feed_raw(other, 512, sizeof(other), id, 5); /* 40 bytes are left there */
    tbl_feed_raw(other, 40, sizeof(other), id, 6);
    tbl_feed_raw(other, 40, sizeof(other), id, 4294967295u);
    assert(blane.bad == bad + 7 && !blane_get(name, got, sizeof(got)));
    tbl_feed_raw(other + 1024, 1024, sizeof(other), id, 2);
    tbl_feed_raw(other, 512, sizeof(other), id, 0);
    assert(!strcmp(blane_held(name), "partial") && !tbl_read(relay, d, sizeof(d)));
    /* nothing more comes: what is missing is asked for, chunk 1 and the end; later each time, and at once again after more */
    const ULONGLONG now = blane.now_ms;
    tbl_pump(now + BLANE_GAP_MS - 1);
    assert(!tbl_read(relay, d, sizeof(d)));
    for (unsigned i = 0; i < 2; i++) {
        tbl_pump(now + (i ? 3u * BLANE_GAP_MS : BLANE_GAP_MS));
        snprintf(text, sizeof(text), "NGBLGP|1|%s|1|%s|1|1", TBL_TOKEN, id);
        assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text));
        snprintf(text, sizeof(text), "NGBLGP|1|%s|1|%s|4|2", TBL_TOKEN, id);
        assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text) && !tbl_read(relay, d, sizeof(d)));
        tbl_pump(now + (i ? 7u * BLANE_GAP_MS - 1u : 3u * BLANE_GAP_MS - 1u));
        assert(!tbl_read(relay, d, sizeof(d)));
    }
    tbl_feed_raw(other, 1024, sizeof(other), id, 0);
    tbl_pump(now + 8u * BLANE_GAP_MS);
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text) && !tbl_read(relay, d, sizeof(d)));
    tbl_feed_raw(other + 2048, 552, sizeof(other), id, 4);
    assert(!strcmp(blane_held(name), "whole") && blane_get(name, got, sizeof(got)) == sizeof(other) &&
           !memcmp(got, other, sizeof(other)) && blane.bad == bad + 7);
    snprintf(text, sizeof(text), "NGBLACK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text) && !tbl_read(relay, d, sizeof(d)));
}
/* X4MP_V3_PROBE part 32: a portion is gathered and leaves as one job, the same datagrams in the same order (tbl_raw_own runs
 * so); a job of a gate whose socket is gone sends nothing; what has no room leaves from the step itself. */
static void tbl_beside(SOCKET relay) {
    char d[BLANE_DATAGRAM_MAX + 64], text[32], room[sizeof(int)];
    const SOCKET own = connection;
    const int bytes = 1 << 20; /* BLANE_OUT datagrams wait for the relay at once */
    memcpy(room, &bytes, sizeof(room));
    assert(!setsockopt(relay, SOL_SOCKET, SO_RCVBUF, room, sizeof(room)));
    assert(blane_out.size[0] && !blane_out.is_open); /* tbl_raw_own's were gathered; its last step had none to send */
    tbl_drain(relay);
    assert(blane_out_open());
    blane_send("one", 3);
    blane_send("two", 3);
    assert(blane_out.n == 2 && !tbl_read(relay, d, sizeof(d)));
    connection = INVALID_SOCKET;
    blane_out_close();
    (void)x4_ahead_join(X4_AHEAD_SENDS); /* the job has looked for the socket before it is back */
    connection = own;
    assert(!tbl_read(relay, d, sizeof(d)));
    assert(blane_out_open() && !blane_out.n);
    for (unsigned i = 0; i < BLANE_OUT + 2u; i++) {
        blane_send(text, snprintf(text, sizeof(text), "%u", i));
    }
    for (unsigned i = 0; i < 2; i++) { /* these two did not wait */
        assert(tbl_read(relay, d, sizeof(d)) && (unsigned)atoi(d) == BLANE_OUT + i);
    }
    blane_out_close();
    for (unsigned i = 0; i < BLANE_OUT; i++) {
        assert(tbl_read(relay, d, sizeof(d)) && (unsigned)atoi(d) == i);
    }
    assert(!tbl_read(relay, d, sizeof(d)));
}
/* A sector owners' piece (session/own_snap/piece_lane.h) of n bytes with a number, as an own record. */
static void tbl_piece(unsigned char *bytes, unsigned n, uint64_t number, unsigned char name[BLANE_ID]) {
    memset(bytes, (int)(number & 127u), n);
    memcpy(bytes, "X4PC", 4);
    memcpy(bytes + 8, &number, sizeof(number));
    assert(blane_put_behind(bytes, n, name) == 1);
}
/* The row names the own record that waits longest: its piece, bytes, how long and how often it went again. */
static void tbl_oldest(SOCKET relay) {
    unsigned char bytes[600], first[BLANE_ID], second[BLANE_ID];
    char status[960], text[160], id[2 * BLANE_ID + 1];
    tbl_clear();
    blane_session();
    blane.on = blane.raw = 1;
    tbl_pump(50000);
    tbl_piece(bytes, sizeof(bytes), 77, first);
    tbl_piece(bytes, sizeof(bytes), 78, second);
    tbl_pump(50033);
    tbl_pump(50033 + (unsigned)blane_ok_ms());
    assert(blane_status(status, sizeof(status)) && strstr(status, " oldest=77 oldest_bytes=600 oldest_ms=733 oldest_again=1"));
    blane_hex(first, BLANE_ID, id);
    snprintf(text, sizeof(text), "NGBLOK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1 && blane_status(status, sizeof(status)) && strstr(status, " oldest=78 "));
    blane_hex(second, BLANE_ID, id);
    snprintf(text, sizeof(text), "NGBLOK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1 && blane_status(status, sizeof(status)) && strstr(status, " oldest=0 oldest_bytes=0 oldest_ms=0 "));
    tbl_drain(relay);
}
/* The pieces' numbers the relay reads now, in the order they come, a digit each; `of`: their names, number 1 first. */
static const char *tbl_order(SOCKET relay, unsigned char of[][BLANE_ID], unsigned n) {
    static char order[64];
    char d[BLANE_DATAGRAM_MAX + 64], id[2 * BLANE_ID + 1];
    unsigned count = 0;
    while (tbl_read(relay, d, sizeof(d)) && count + 1u < sizeof(order)) {
        for (unsigned i = 0; i < n; i++) {
            blane_hex(of[i], BLANE_ID, id);
            if (strstr(d, id)) {
                order[count++] = (char)('1' + i);
            }
        }
    }
    order[count] = 0;
    return order;
}
/* The own piece everything waits for goes before what came later, a player's plan, too, once its OK is late, and again after
 * the same wait each time; the others later each time. */
static void tbl_first(SOCKET relay) {
    unsigned char bytes[600], name[3][BLANE_ID];
    tbl_clear();
    blane_session();
    blane.on = blane.raw = 1;
    tbl_pump(60000);
    tbl_drain(relay);
    for (unsigned i = 0; i < 2; i++) {
        tbl_piece(bytes, sizeof(bytes), i + 1u, name[i]);
    }
    memset(bytes, 9, sizeof(bytes));
    assert(blane_put(bytes, sizeof(bytes), name[2]) == 1);
    tbl_pump(60033);
    assert(!strcmp(tbl_order(relay, name, 3), "312")); /* a player's before the sector owners' */
    const ULONGLONG wait = blane_ok_ms();
    const uint64_t firsts = blane.firsts;
    tbl_pump(60033 + wait);
    assert(!strncmp(tbl_order(relay, name, 3), "13", 2) && blane.firsts == firsts + 1);
    for (unsigned i = 2; i < 6; i++) { /* the others: after two waits, four, and four again */
        tbl_pump(60033 + i * wait);
        const char *order = tbl_order(relay, name, 3);
        assert(order[0] == '1' && blane.firsts == firsts + i && (order[1] != 0) == (i == 3));
    }
    tbl_drain(relay);
}
/* A piece of player `from` comes whole, in one datagram; its name. */
static const unsigned char *tbl_came(unsigned from, uint64_t number) {
    static unsigned char name[BLANE_ID];
    unsigned char bytes[40] = {'X', '4', 'P', 'C'};
    char d[BLANE_DATAGRAM_MAX], id[2 * BLANE_ID + 1];
    memcpy(bytes + 4, &from, 4);
    memcpy(bytes + 8, &number, sizeof(number));
    tbl_name(bytes, sizeof(bytes), name, id);
    const int head = snprintf(d, sizeof(d), "NGBRF|1|%s|1|%u|%s|40|0|", TBL_TOKEN, from, id);
    memcpy(d + head, bytes, sizeof(bytes));
    assert(blane_receive(d, (size_t)head + sizeof(bytes)) == 1);
    return name;
}
/* A piece that came stays until it is read, however full the store, and so does an own one every PC has, for its own PC reads
 * it, too: then a new one waits outside. What was read goes first, then what so many later ones passed that no name can come. */
static void tbl_unread(SOCKET relay) {
    unsigned char first[BLANE_ID], second[BLANE_ID], third[BLANE_ID], own[BLANE_ID], bytes[600];
    char text[160], id[2 * BLANE_ID + 1];
    tbl_clear();
    blane_session();
    blane.on = blane.raw = 1;
    tbl_pump(70000);
    tbl_piece(bytes, sizeof(bytes), 5, own);
    memcpy(first, tbl_came(2, 1), BLANE_ID);
    memcpy(second, tbl_came(2, 2), BLANE_ID);
    memcpy(third, tbl_came(2, 3), BLANE_ID);
    for (unsigned n = 4; n < BLANE_RECORDS; n++) {
        assert(blane_find(tbl_came(2, n)));
    }
    const uint64_t refused = blane.refused, kept = blane.kept, evicted = blane.evicted;
    assert(!blane_find(tbl_came(2, BLANE_RECORDS)) && blane.refused == refused + 1 && blane.kept == kept + 1);
    assert(blane.evicted == evicted && blane_find(first));
    blane_hex(own, BLANE_ID, id);
    snprintf(text, sizeof(text), "NGBLOK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1 && blane_find(own)->order == blane.order); /* the newest: it is asked for once a step */
    assert(!blane_find(tbl_came(2, BLANE_RECORDS)) && blane_find(own) && blane_find(first));
    blane_find(own)->order = 0;
    blane_read_piece(1, 5);
    assert(blane_find(tbl_came(2, BLANE_RECORDS)) && !blane_find(own) && blane_find(first));
    blane_find(second)->order = 0; /* read, as own_snap_lane_find does it */
    blane_read_piece(2, 2);
    assert(blane_find(tbl_came(2, BLANE_RECORDS + 1u)) && !blane_find(second) && blane_find(first));
    blane_read_piece(2, 1u + BLANE_PASSES);
    blane_read_piece(2, BLANE_NAMED | 7u); /* of no account */
    assert(blane_find(tbl_came(2, BLANE_RECORDS + 2u)) && !blane_find(first) && blane_find(third));
    assert(!blane_find(tbl_came(2, BLANE_RECORDS + 3u)));
    tbl_drain(relay);
}
static void test_bulk_lane(void) {
    WSADATA w;
    assert(!WSAStartup(MAKEWORD(2, 2), &w));
    SOCKET saved_connection = connection, relay = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    char saved_secret[sizeof(secret)], timeout[sizeof(DWORD)];
    memcpy(saved_secret, secret, sizeof(secret));
    const unsigned saved_slot = stats.slot;
    const DWORD drain_ms = 60;
    memcpy(timeout, &drain_ms, sizeof(timeout));
    tbl_address at;
    memset(&at, 0, sizeof(at));
    at.in.sin_family = AF_INET;
    at.in.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int size = sizeof(at.in);
    assert(relay != INVALID_SOCKET && !bind(relay, &at.any, sizeof(at.in)) &&
           !getsockname(relay, &at.any, &size));
    assert(!setsockopt(relay, SOL_SOCKET, SO_RCVTIMEO, timeout, sizeof(timeout)));
    connection = socket(AF_INET, SOCK_DGRAM, IPPROTO_UDP);
    assert(connection != INVALID_SOCKET && !connect(connection, &at.any, sizeof(at.in)));
    strcpy(secret, TBL_TOKEN);
    stats.slot = 1;
    tbl_clear();
    tbl_hello(relay);
    tbl_own(relay);
    tbl_rebase(relay);
    tbl_other(relay);
    tbl_refusals(relay);
    tbl_drain(relay);
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        blane_free(&blane.records[i]);
    }
    blane_beside_test = 1;
    memset(blane_out.size, 0, sizeof(blane_out.size));
    tbl_raw_own(relay);
    tbl_beside(relay);
    blane_beside_test = 0;
    tbl_raw_other(relay);
    tbl_oldest(relay);
    tbl_first(relay);
    tbl_unread(relay);
    /* Another session (token): everything dropped, off again. */
    unsigned char name[BLANE_ID], got[16], eight[8] = {1, 2, 3, 4, 5, 6, 7, 8};
    char id[2 * BLANE_ID + 1];
    tbl_name(eight, sizeof(eight), name, id);
    strcpy(secret, "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee");
    tbl_pump(9000);
    assert(!blane_armed() && !blane.bytes && !blane_held(name) && !blane_get(name, got, sizeof(got)) && !blane.raw);
    blane_us_test = NULL;
    tbl_drain(relay);
    tbl_clear();
    closesocket(connection);
    closesocket(relay);
    connection = saved_connection;
    memcpy(secret, saved_secret, sizeof(secret));
    stats.slot = saved_slot;
    puts("bulk lane: hello until NGBLON, own records named by SHA-256 and paced, sent again until NGBLOK, "
         "a re-Confirm without bytes, offers and NGBLNEED, others' records joined and checked, "
         "refusals, bytes as they are, the burst up and down with the line PASS");
}

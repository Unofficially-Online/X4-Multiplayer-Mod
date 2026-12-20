/* Bulk lane (core/net/bulk_lane.h) against a loopback UDP socket standing in for the relay: the hello until
 * NGBLON, an own record's chunks paced and sent again, NGBLOK, the same bytes again as an offer, NGBLNEED,
 * another client's record joined and checked by its name, refusals. No engine hooks or simulation here. */
#define TBL_TOKEN "cccccccccccccccccccccccccccccccc"
typedef union {
    struct sockaddr any;
    struct sockaddr_in in;
} tbl_address;
/* The relay's next datagram into out (NUL-terminated): its length, 0 when none came within the timeout. */
static int tbl_read(SOCKET relay, char *out, int capacity) {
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
/* Off: the hello once a second; another session's or slot's NGBLON changes nothing; then on. */
static void tbl_hello(SOCKET relay) {
    char d[BLANE_DATAGRAM_MAX + 64];
    unsigned char name[BLANE_ID], eight[8] = {1, 2, 3, 4, 5, 6, 7, 8};
    assert(!blane_armed() && !blane_put(eight, sizeof(eight), name));
    blane_pump(1000);
    assert(tbl_read(relay, d, sizeof(d)) && !strncmp(d, "NGBLHI|1|" TBL_TOKEN "|1|", 44) && strlen(d) == 60);
    blane_pump(1500);
    assert(!tbl_read(relay, d, sizeof(d)));
    blane_pump(2000);
    assert(tbl_read(relay, d, sizeof(d)));
    assert(tbl_say("NGBLON|1|" TBL_TOKEN "|2") == 1 && !blane_armed());
    assert(tbl_say("NGBLON|1|dddddddddddddddddddddddddddddddd|1") == 1 && !blane_armed());
    assert(tbl_say("NGGO|5|" TBL_TOKEN "|1|7|-|0|0:3:5|00||") == 0);
    assert(tbl_say("NGBLON|1|" TBL_TOKEN "|1") == 1 && blane_armed());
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
    blane_pump(3000);
    assert(tbl_chunks(relay, got, sizeof(got), id) == BLANE_BURST);
    blane_pump(3010);
    assert(tbl_chunks(relay, got, sizeof(got), id) == 15u - BLANE_BURST &&
           !memcmp(got, record, sizeof(record)));
    blane_pump(3100);
    assert(tbl_chunks(relay, got, sizeof(got), id) == 0);
    blane_pump(3010 + 4u * 150u);
    assert(tbl_chunks(relay, got, sizeof(got), id) == 0);
    blane_pump(3010 + BLANE_RESEND_MS);
    assert(tbl_chunks(relay, got, sizeof(got), id) == BLANE_BURST);
    snprintf(text, sizeof(text), "NGBLOK|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1 && blane_ok(name) && !strcmp(blane_held(name), "ok"));
    blane_pump(5000);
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
    blane_pump(7000);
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
    blane_pump(6000);
    snprintf(text, sizeof(text), "NGBLO|1|%s|1|%s|%u", TBL_TOKEN, id, (unsigned)sizeof(other));
    assert(tbl_read(relay, d, sizeof(d)) && !strcmp(d, text) && !tbl_read(relay, d, sizeof(d)));
    snprintf(text, sizeof(text), "NGBLNEED|1|%s|1|%s", TBL_TOKEN, id);
    assert(tbl_say(text) == 1);
    memset(got, 0, sizeof(got));
    blane_pump(6010);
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
    char status[640];
    assert(blane_status(status, sizeof(status)) && strstr(status, "on=1 ") && strstr(status, "wholes=2 ") &&
           strstr(status, "oks=2 ") && strstr(status, "needs=1 "));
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
    /* Another session (token): everything dropped, off again. */
    unsigned char name[BLANE_ID], got[16], eight[8] = {1, 2, 3, 4, 5, 6, 7, 8};
    char id[2 * BLANE_ID + 1];
    tbl_name(eight, sizeof(eight), name, id);
    strcpy(secret, "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee");
    blane_pump(9000);
    assert(!blane_armed() && !blane.bytes && !blane_held(name) && !blane_get(name, got, sizeof(got)));
    tbl_drain(relay);
    tbl_clear();
    closesocket(connection);
    closesocket(relay);
    connection = saved_connection;
    memcpy(secret, saved_secret, sizeof(secret));
    stats.slot = saved_slot;
    puts("bulk lane: hello until NGBLON, own records named by SHA-256 and paced, sent again until NGBLOK, "
         "a re-Confirm without bytes, offers and NGBLNEED, others' records joined and checked, "
         "refusals PASS");
}

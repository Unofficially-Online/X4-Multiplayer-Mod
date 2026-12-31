/* Jobs of the simulation run at their request (determinism/threads/area_jobs.h): which jobs are taken, the job thread's TLS
 * context around them and its restoration, the per-tick keys, and what is forwarded. No native code runs. */
static unsigned char *test_aj_tls;
static uint64_t test_aj_seen_time, test_aj_seen_previous, test_aj_seen_rng;
static uint32_t test_aj_seen_view;
static void *test_aj_seen_payload;
static unsigned test_aj_jobs, test_aj_queued;
static void test_aj_job(void *payload, void *scratch) {
    assert(!scratch);
    ++test_aj_jobs;
    test_aj_seen_payload = payload;
    memcpy(&test_aj_seen_time, test_aj_tls + 0x300, 8);
    memcpy(&test_aj_seen_previous, test_aj_tls + 0x328, 8);
    memcpy(&test_aj_seen_view, test_aj_tls + 0x314, 4);
    memcpy(&test_aj_seen_rng, test_aj_tls + 0x318, 8);
}
static int test_aj_queue(void *mgr, void *cb, void *payload, unsigned cat, unsigned prio) {
    (void)mgr;
    (void)cb;
    (void)payload;
    assert(cat == 1 && prio == 0);
    ++test_aj_queued;
    return 7;
}
/* Deferred area jobs: a body that reads the job's stream, writes a result into its query and posts on its sector as the
 * native body does (a reference taken for the post and let go after it); the thunk's cleanup; PostEventDeferred. */
static unsigned test_aj_bodies, test_aj_cleanups, test_aj_inline, test_aj_posts, test_aj_sector_releases;
static void *test_aj_posted[4];
static double test_aj_post_time;
static __attribute__((aligned(16))) unsigned char test_aj_sector[0x60];
static unsigned char test_aj_event[4][0x28];
static LONG *test_aj_refs(void) {
    return (LONG *)(test_aj_sector + 0x40);
}
static void test_aj_sector_release(void *self) {
    assert(self == test_aj_sector + 0x38);
    ++test_aj_sector_releases;
}
static void *test_aj_sector_vtable[1] = {(void *)test_aj_sector_release};
static unsigned char *test_aj_body_tls;
static unsigned test_aj_next_event;
static void test_aj_body(void *query) {
    ++test_aj_bodies;
    uint64_t rng;
    memcpy(&rng, test_aj_body_tls + 0x318, 8);
    unsigned char *q = query;
    q[0x38] = 1;
    memcpy(q + 0x40, &rng, 8);
    InterlockedIncrement((volatile LONG *)(test_aj_sector + 0x40));
    areaj_post(test_aj_sector, test_aj_event[test_aj_next_event++ & 3], 0.0);
    areaj_sector_release(test_aj_sector);
}
static void test_aj_thunk(void *payload, void *scratch) {
    void *body = NULL;
    memcpy(&body, (unsigned char *)payload + 8, 8);
    (void)scratch;
    if (body == (void *)areaj_noop) {
        ++test_aj_cleanups;
    } else {
        ++test_aj_inline;
    }
}
static void test_aj_post(void *sector, void *event, double time) {
    assert(sector == test_aj_sector);
    if (test_aj_posts < 4) {
        test_aj_posted[test_aj_posts] = event;
    }
    test_aj_post_time = time;
    ++test_aj_posts;
}
static unsigned char test_aj_copy[4][AREAJ_PAYLOAD];
static unsigned test_aj_copies;
static int test_aj_defer_queue(void *mgr, void *cb, void *payload, unsigned cat, unsigned prio) {
    (void)mgr;
    assert(cb == (void *)areaj_bg && cat == 1 && !prio && test_aj_copies < 4);
    memcpy(test_aj_copy[test_aj_copies++], payload, AREAJ_PAYLOAD);
    return 3;
}
static areaj_job *test_aj_job_of(unsigned i) {
    areaj_job *j = NULL;
    memcpy(&j, test_aj_copy[i], 8);
    return j;
}
static void test_aj_finish(areaj_job *j, unsigned char *tls) {
    test_aj_body_tls = tls;
    const int ok = areaj_exec(j, tls);
    InterlockedExchange(&j->state, ok ? AREAJ_DONE : AREAJ_FAILED);
}
static unsigned char *test_aj_late_tls;
static areaj_job *test_aj_late;
static DWORD WINAPI test_aj_late_thread(LPVOID unused) {
    (void)unused;
    Sleep(30);
    test_aj_finish(test_aj_late, test_aj_late_tls);
    return 0;
}
#ifdef X4_RUST_BRIDGE
static int test_aj_refuse_queue(void *mgr, void *cb, void *payload, unsigned cat, unsigned prio) {
    (void)mgr, (void)cb, (void)payload, (void)cat, (void)prio;
    return -1;
}
/* A probe's scan goes the same way, its post due 10 steps after the request; the row has the event's word, not the
 * query's bytes (Rust alone: the C twin runs it at once). Beside it an area job of the step before, due later. */
static void test_area_jobs_probe(unsigned char *tls) {
    static unsigned char query[0xd0], area[0x80];
    void *payload[0x13];
    char row[512], out[512];
    memset(payload, 0, sizeof(payload));
#define AJ_ASK_AT(site, q)                                       \
    (payload[0] = (q), payload[1] = X4P(areaj_sites[site].body), \
     areaj_queue_impl(test_aj_defer_queue, tls, NULL, X4P(areaj_sites[site].thunk), payload, 1, 0))
    test_aj_copies = 0;
    const unsigned posts = test_aj_posts, at_once = test_aj_inline;
    const LONG64 inlined = areaj_sites[2].inlined;
    stats.issued = 499;
    assert(AJ_ASK_AT(0, area) == 0);
    stats.issued = 500;
    assert(AJ_ASK_AT(2, query) == 0 && test_aj_copies == 2 && areaj_sites[2].inlined == inlined &&
           areaj_in_flight() == 2);
    areaj_job *a = test_aj_job_of(0), *p = test_aj_job_of(1);
    assert(a->release == 499 + AREAJ_DEFER_TICKS && p->tick == 500 && p->ordinal == 1 && p->release == 510);
    const float part = 0.25f;
    memcpy(test_aj_event[test_aj_next_event & 3] + 0x20, &part, 4);
    test_aj_finish(p, tls);
    assert(p->posted && p->hash && !memcmp(p->result, &part, 4) && !p->result[4] && test_aj_posts == posts);
    assert(areaj_release(509, 50) && test_aj_posts == posts);
    assert(areaj_release(510, 50) && test_aj_posts == posts + 1 && areaj_in_flight() == 1);
    assert(areaj_row_next(row, sizeof(row)) &&
           !strncmp(row, "tick=500 ordinal=1 release=510 at=510 ", 38) && strstr(row, " of=probe q=0000803e") &&
           !strstr(row, "q=0000803e0"));
    test_aj_finish(a, tls);
    assert(areaj_release(499 + AREAJ_DEFER_TICKS, 50) && test_aj_posts == posts + 2 && !areaj_in_flight());
    assert(areaj_row_next(row, sizeof(row)) && !strstr(row, "of=probe"));
    /* One in flight at a save is answered behind the save's step, as the area job is. */
    areaj_save_at(1010, 1000);
    stats.issued = 1005;
    test_aj_copies = 0;
    assert(AJ_ASK_AT(2, query) == 0 && test_aj_copies == 1);
    test_aj_finish(test_aj_job_of(0), tls);
    areaj_settle(1009);
    assert(areaj_release(1010, 50) && test_aj_posts == posts + 2 && areaj_in_flight() == 1);
    areaj_settle(1010);
    assert(test_aj_posts == posts + 3 && !areaj_in_flight());
    assert(areaj_row_next(row, sizeof(row)) && !strncmp(row, "tick=1005 ", 10) &&
           strstr(row, " release=1010 at=1010 ") && strstr(row, " of=probe"));
    /* When X4's queue refuses it, it runs at once and has a row of its own. */
    stats.issued = 1020;
    assert(areaj_queue_impl(test_aj_refuse_queue, tls, NULL, X4P(areaj_sites[2].thunk), payload, 1, 0) == 0 &&
           test_aj_inline == at_once + 1 && areaj_sites[2].inlined == inlined + 1 && !areaj_in_flight());
    assert(areaj_row_next(row, sizeof(row)) && !strncmp(row, "tick=1020 ", 10) &&
           strstr(row, " release=1020 at=1020 ") && strstr(row, " of=probe"));
    assert(areaj_status(out, sizeof(out)) > 0 && strstr(out, " probes=1:2"));
#undef AJ_ASK_AT
}
#endif
static void test_area_jobs_defer(unsigned char *tls) {
    static unsigned char query[4][0x80], object[0x20];
    void *payload[0x13];
    memset(payload, 0, sizeof(payload));
    const DWORD saved_ui = ui_thread;
    const uint32_t saved_active = stats.active;
    const int saved_phase = boot_phase;
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    boot_phase = 3;
    memset(test_aj_sector, 0, sizeof(test_aj_sector));
    void *vt = test_aj_sector_vtable;
    memcpy(test_aj_sector + 0x38, &vt, 8);
    *test_aj_refs() = 1;
    *(LONG *)(test_aj_sector + 0x44) = 2;
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        areaj_sites[i].installed = 1;
        areaj_sites[i].inlined = 0;
    }
    areaj_defer_on = 1;
    areaj_post_installed = 1;
    areaj_tick = UINT64_MAX;
    memset(areaj_saves, 0, sizeof(areaj_saves));
    areaj_row_head = areaj_row_tail = 0;
    areaj_body_test = test_aj_body;
    areaj_job_test = test_aj_thunk;
    areaj_post_test = test_aj_post;
    test_aj_copies = 0;
    test_aj_next_event = 0;
    areaj_deferred = areaj_released = areaj_waits = areaj_at_save = 0;
    areaj_posts_kept = 0;
#define AJ_ASK(q)                                             \
    (payload[0] = (q), payload[1] = X4P(areaj_sites[0].body), \
     areaj_queue_impl(test_aj_defer_queue, tls, NULL, X4P(areaj_sites[0].thunk), payload, 1, 0))
    /* The request queues the job (nothing runs on the asking thread) and takes its place in the tick. */
    stats.issued = 100;
    assert(AJ_ASK(query[0]) == 0 && test_aj_copies == 1 && !test_aj_bodies && !areaj_sites[0].inlined &&
           areaj_in_flight() == 1);
    areaj_job *a = test_aj_job_of(0);
    assert(a->tick == 100 && a->ordinal == 1 && a->release == 100 + AREAJ_DEFER_TICKS &&
           a->key == lockstep_seed(AREAJ_DOMAIN, 100, 1, 0, 0, 0));
    assert(areaj_release(699, 50) && !test_aj_posts && areaj_in_flight() == 1); /* not due yet */
    /* On the job thread: the request's stream, the result in the query, the post kept (with a reference), X4's thunk for the
     * cleanup only, the thread's TLS back. */
    const uint64_t rng = 0x1234567890abcdefULL;
    memcpy(tls + 0x318, &rng, 8);
    test_aj_finish(a, tls);
    uint64_t seen;
    memcpy(&seen, query[0] + 0x40, 8);
    assert(seen == a->key && test_aj_bodies == 1 && test_aj_cleanups == 1 && !test_aj_inline);
    assert(!test_aj_posts && areaj_posts_kept == 1 && a->posted && *test_aj_refs() == 2 &&
           a->hash == areaj_result_hash(query[0]));
    assert(!memcmp(tls + 0x318, &rng, 8) && a->state == AREAJ_DONE);
    /* Due at the request + 600: posted on the gate's tick, the reference let go, one row. */
    assert(areaj_release(700, 50) && test_aj_posts == 1 && test_aj_posted[0] == test_aj_event[0] &&
           !test_aj_post_time);
    assert(*test_aj_refs() == 1 && !test_aj_sector_releases && !areaj_in_flight() &&
           areaj_released == 1);
    char row[512];
    assert(areaj_row_next(row, sizeof(row)) && !strncmp(row, "tick=100 ordinal=1 release=700 at=700 ", 38) &&
           strstr(row, " posted=1 failed=0 ") && strstr(row, " q=01"));
    assert(!areaj_row_next(row, sizeof(row)));
    /* Two jobs of one tick post in request order; a job still running is waited for. */
    stats.issued = 200;
    assert(AJ_ASK(query[1]) == 0 && AJ_ASK(query[2]) == 0 && test_aj_copies == 3);
    areaj_job *b = test_aj_job_of(1), *c = test_aj_job_of(2);
    assert(b->ordinal == 1 && c->ordinal == 2);
    test_aj_finish(c, tls);
    test_aj_late = b;
    test_aj_late_tls = tls;
    HANDLE late = CreateThread(NULL, 0, test_aj_late_thread, NULL, 0, NULL);
    assert(late);
    assert(areaj_release(800, 5000) && test_aj_posts == 3 && test_aj_posted[1] == test_aj_event[2] &&
           test_aj_posted[2] == test_aj_event[1]);
    WaitForSingleObject(late, 5000);
    CloseHandle(late);
    assert(areaj_waits == 1 && areaj_released == 3);
    while (areaj_row_next(row, sizeof(row))) {
    }
    /* A save at 310, whenever this client hears of it: nothing changes before its step. Behind it every job in
     * flight, one asked in that very step too, is answered in request order at the step's time, and waited for
     * when it still runs, so none is on its way in the save. */
    test_aj_copies = 0;
    stats.issued = 300;
    assert(AJ_ASK(query[0]) == 0);
    areaj_job *d = test_aj_job_of(0);
    areaj_save_at(310, 309);
    areaj_save_at(310, 309);
    assert(areaj_saves[0] == 310 && !areaj_saves[1] && !areaj_save_due(309) && areaj_save_due(310) &&
           d->release == 900);
    stats.issued = 310;
    assert(AJ_ASK(query[1]) == 0 && test_aj_copies == 2 && !test_aj_inline && !areaj_sites[0].inlined);
    const double saved_game = stats.game;
    stats.game = 15.25;
    test_aj_finish(test_aj_job_of(1), tls);
    areaj_settle(309);
    assert(test_aj_posts == 3 && areaj_in_flight() == 2 && !areaj_at_save);
    test_aj_late = d;
    late = CreateThread(NULL, 0, test_aj_late_thread, NULL, 0, NULL);
    assert(late);
    areaj_settle(310);
    assert(test_aj_posts == 5 && test_aj_post_time == 15.25 && test_aj_posted[3] == test_aj_event[0] &&
           !areaj_in_flight() && *test_aj_refs() == 1 && areaj_at_save == 2 && areaj_waits == 1);
    WaitForSingleObject(late, 5000);
    CloseHandle(late);
    assert(areaj_row_next(row, sizeof(row)) && !strncmp(row, "tick=300 ordinal=1 release=310 at=310 ", 38) &&
           strstr(row, " posted=1 failed=0 "));
    assert(areaj_row_next(row, sizeof(row)) && !strncmp(row, "tick=310 ordinal=1 release=310 at=310 ", 38));
    /* A job due at a save's own tick is answered behind the step as well, not into it. */
    test_aj_copies = 0;
    stats.issued = 320;
    assert(AJ_ASK(query[2]) == 0);
    test_aj_finish(test_aj_job_of(0), tls);
    areaj_save_at(920, 900);
    assert(areaj_saves[0] == 920); /* the save of 310 has passed: its place is free */
    assert(areaj_release(920, 50) && test_aj_posts == 5 && areaj_in_flight() == 1);
    areaj_settle(920);
    assert(test_aj_posts == 6 && test_aj_post_time == 15.25 && !areaj_in_flight() && areaj_at_save == 3);
    stats.game = saved_game;
    /* Several saves wait side by side; one that has passed is not kept, and a new session knows of none. */
    areaj_save_at(1000, 950);
    areaj_save_at(960, 950);
    areaj_save_at(940, 950);
    assert(areaj_save_due(1000) && areaj_save_due(960) && !areaj_save_due(940));
    assert(areaj_defer_set(0) && !areaj_save_due(1000) && !areaj_save_due(960));
    areaj_save_at(1000, 950);
    assert(!areaj_save_due(1000)); /* deferral off: nothing is ever in flight */
    areaj_defer_on = 1;
    /* A job that never ends stops the gate at its release; outside an admitted frame a request runs at once. */
    test_aj_copies = 0;
    stats.issued = 400;
    assert(AJ_ASK(query[3]) == 0);
    assert(!areaj_release(1000, 20) && !strcmp(areaj_defer_why, "join_timeout"));
    InterlockedExchange(&test_aj_job_of(0)->state, AREAJ_FREE);
    areaj_defer_why = "-";
    boot_phase = 2;
    assert(AJ_ASK(query[3]) == 0 && test_aj_copies == 1 && test_aj_inline == 1);
    boot_phase = 3;
    char out[512];
    assert(areaj_status(out, sizeof(out)) > 0 &&
           strstr(out, " defer=1:1:- deferred=7 released=6 in_flight=0 waits=1:") &&
           strstr(out, " at_save=3 full=0 "));
#undef AJ_ASK
    while (areaj_row_next(row, sizeof(row))) {
    }
#ifdef X4_RUST_BRIDGE
    test_area_jobs_probe(tls);
#endif
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        areaj_sites[i].installed = 0;
        areaj_sites[i].inlined = 0;
    }
    areaj_defer_on = areaj_post_installed = 0;
    areaj_body_test = NULL;
    areaj_job_test = NULL;
    areaj_post_test = NULL;
    areaj_tick = UINT64_MAX;
    memset(areaj_saves, 0, sizeof(areaj_saves));
    areaj_deferred = areaj_released = areaj_waits = areaj_wait_us = areaj_wait_max_us = areaj_at_save = 0;
    areaj_posts_kept = 0;
    areaj_forwarded = areaj_failed = 0;
    (void)object;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_phase = saved_phase;
}
static void test_area_jobs(void) {
    static unsigned char object[0x20], tls[0x400];
    void *payload[5];
    const uint64_t time = 0x401c772015d867c4ULL, previous = 0x401c660f04c756b3ULL,
                   rng = 0x1234567890abcdefULL;
    const uint32_t view = 1;
    const uint64_t saved_issued = stats.issued;
    test_aj_tls = tls;
    memset(tls, 0, sizeof(tls));
    memcpy(tls + 0x300, &time, 8);
    memcpy(tls + 0x328, &previous, 8);
    memcpy(tls + 0x314, &view, 4);
    memcpy(tls + 0x318, &rng, 8);
    assert(AREAJ_SITES == 3 && !areaj_installed_count());
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        areaj_sites[i].installed = 1;
        areaj_sites[i].inlined = 0;
    }
    areaj_job_test = test_aj_job;
    areaj_tick = UINT64_MAX;
    areaj_forwarded = areaj_failed = 0;
    test_aj_jobs = test_aj_queued = 0;
    stats.issued = 5;
#define AJ_CALL(cb) areaj_queue_impl(test_aj_queue, tls, NULL, (void *)(cb), payload, 1, 0)
    /* Each site's job (its thunk as the callback, its body in the payload) runs at once with a job thread's context:
     * no synced game time, the published view, a random stream keyed by the tick and the job's place in it. */
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        payload[0] = object;
        payload[1] = X4P(areaj_sites[i].body);
        payload[2] = payload[3] = payload[4] = NULL;
        assert(AJ_CALL(X4P(areaj_sites[i].thunk)) == 0 && test_aj_jobs == i + 1 && !test_aj_queued &&
               test_aj_seen_payload == payload);
        assert(!test_aj_seen_time && !test_aj_seen_previous && !test_aj_seen_view &&
               test_aj_seen_rng == lockstep_seed(AREAJ_DOMAIN, 5, i + 1, 0, 0, 0));
        assert(!memcmp(tls + 0x300, &time, 8) && !memcmp(tls + 0x328, &previous, 8) &&
               !memcmp(tls + 0x314, &view, 4) && !memcmp(tls + 0x318, &rng, 8));
        assert(areaj_sites[i].inlined == 1);
    }
    /* The next tick starts its keys again. */
    stats.issued = 6;
    assert(AJ_CALL(X4P(areaj_sites[2].thunk)) == 0 &&
           test_aj_seen_rng == lockstep_seed(AREAJ_DOMAIN, 6, 1, 0, 0, 0));
    assert(areaj_sites[2].inlined == 2 && test_aj_jobs == 4 && !areaj_forwarded && !areaj_failed);
    /* Everything else goes to X4's queue unchanged: another callback, one site's thunk with another site's body, no
     * object, a site that is not in, a thread without the game's context. */
    assert(AJ_CALL(test_aj_job) == 7 && test_aj_queued == 1);
    payload[1] = X4P(areaj_sites[0].body);
    assert(AJ_CALL(X4P(areaj_sites[2].thunk)) == 7 && test_aj_queued == 2);
    payload[1] = X4P(areaj_sites[2].body);
    payload[0] = NULL;
    assert(AJ_CALL(X4P(areaj_sites[2].thunk)) == 7 && test_aj_queued == 3);
    payload[0] = object;
    areaj_sites[2].installed = 0;
    assert(AJ_CALL(X4P(areaj_sites[2].thunk)) == 7 && test_aj_queued == 4);
    areaj_sites[2].installed = 1;
    assert(areaj_queue_impl(test_aj_queue, NULL, NULL, X4P(areaj_sites[2].thunk), payload, 1, 0) == 7 &&
           test_aj_queued == 5);
    assert(test_aj_jobs == 4 && areaj_forwarded == 5 && !areaj_failed);
    char out[512];
    assert(areaj_status(out, sizeof(out)) > 0 &&
           !strncmp(out, "installed=3/3 why=- inlined=1/1/2 forwarded=5 failed=0 defer=0:0:- ", 55));
#undef AJ_CALL
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        areaj_sites[i].installed = 0;
        areaj_sites[i].inlined = 0;
    }
    areaj_job_test = NULL;
    areaj_tick = UINT64_MAX;
    areaj_forwarded = areaj_failed = 0;
    test_area_jobs_defer(tls);
    stats.issued = saved_issued;
}

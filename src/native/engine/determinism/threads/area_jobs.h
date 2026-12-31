/* Area jobs: three background jobs of the simulation take effect at the tick of their request on every PC.
 * A resource area query, a construction sequence and a probe's scan ran on X4's job threads and posted their
 * result whenever they finished. Now the last two run at once on the asking thread; the area job runs on a
 * job thread and its one post is made 600 ticks after the request on every client, or behind a save's tick.
 * On in every session: native_gate_area_jobs and native_gate_area_jobs_defer (the defer is off in mixed
 * Windows/Linux sessions).
 * Limits: a job still running 30 s after its release stops the session (stop 259).
 * History: docs/native/history/area_jobs.md */

#ifndef X4MP_RUST_AREA_JOBS /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The three QueueJob calls go through stubs on the slots' near page to areaj_queue. A site's own job runs at
 * once on the asking thread with a job thread's context: game time 0, the published view, a stream keyed by
 * the tick. A deferred area job is queued on X4's job threads instead; its post is kept and made at the gate
 * tick T + AREAJ_DEFER_TICKS, in request order, after waiting for the job if needed. Behind the step of a
 * save every job in flight is waited for and answered there and then, whenever each client heard of the save:
 * no job is in flight and no answer on its way in it. X4 saves such an answer without the query it speaks of,
 * and ends when it loads it. Any other job, or a site whose pins differ, is queued as X4 queues it. */

/* Entry points (callers in core/gate.c unless named; the gate.* ones in lua/area_jobs_lua.h).
 *   areaj_arm()                        gate.area_jobs(1), once the pilot modules know the image
 *   areaj_defer_set(on)                gate.area_jobs_defer(on), after it: the post site of the deferred job
 *   areaj_queue(mgr, cb, payload, ..)  called by X4 at the three QueueJob sites, on the simulation thread
 *   areaj_bg(payload, scratch)         called by X4's job thread: one deferred area job
 *   areaj_post(sector, event, time)    called by X4 at the area body's post site, on that job thread
 *   areaj_release(tick, timeout_ms)    every gate tick (main thread): the due posts made; 0: stop 259
 *   areaj_settle(tick)                 behind every step, before a save: at a save's tick areaj_answer
 *   areaj_answer(tick, timeout_ms)     every job in flight answered behind step tick; also at X4's quit
 *   areaj_save_at(T, now)              at a save, and session/join/join_lua.h at a hot join
 *   areaj_restore()                    players/input/pilot_native.h at the stop
 *   areaj_status(out, size)            the AREA_JOBS status row
 *   areaj_row_next(out, size)          the next AREA_JOB_ROW */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua; mixed games: tools/build_play_overlay.py).
 *   native_gate_area_jobs             default on: the three jobs at their request
 *   native_gate_area_jobs_defer       default on, off in mixed Windows/Linux sessions: the area job deferred
 *   native_gate_area_jobs_slow_ms     test only: every deferred job sleeps this long first, on one slot
 *   native_gate_area_jobs_slow_slot   test only: the slot native_gate_area_jobs_slow_ms slows
 * Stop reason: AREAJ_STOP_REASON. */

/* ---- Sites and X4 facts ---- */

#include "determinism/threads/area_jobs/types.h"
#include "determinism/threads/area_jobs/c_shared.h"
#include "x4/scripts/post_now.h"

/* ---- State ---- */

/* Why a site is not in: its pins differ, or its call site is not X4's (UI thread at arm). */
static const char *const areaj_pin_why[AREAJ_SITES] = {"pin_area", "pin_construction", "pin_probe"};
static const char *const areaj_site_why[AREAJ_SITES] = {"site_area", "site_construction", "site_probe"};
static const char *areaj_why = "-";
/* Jobs passed on to X4 and jobs that broke off (any thread, Interlocked). */
static volatile LONG64 areaj_forwarded, areaj_failed;
/* The current tick and the requests' place in it (the simulation thread). */
static volatile LONG areaj_ordinal;
static uint64_t areaj_tick = UINT64_MAX;
/* tests: in place of the job's thunk */
static areaj_job_fn areaj_job_test;

/* ---- Running a job at its request ---- */

/* A site's job: its callback, and a payload {object, the body's address, ...}. */
static areaj_site *areaj_site_of(const void *cb, const void *payload) {
    void *object = NULL, *fn = NULL;
    if (!cb || !payload || !read_local(payload, &object, 8) ||
        !read_local((const unsigned char *)payload + 8, &fn, 8) || !object) {
        return NULL;
    }
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        if (areaj_sites[i].installed && cb == (const void *)(X4P(areaj_sites[i].thunk)) &&
            fn == (void *)(X4P(areaj_sites[i].body))) {
            return &areaj_sites[i];
        }
    }
    return NULL;
}
/* The job's key: the tick and the job's place in it (the request's, inline or deferred alike). */
static uint64_t areaj_next_key(uint32_t *ordinal) {
    if (stats.issued != areaj_tick) {
        areaj_tick = stats.issued;
        InterlockedExchange(&areaj_ordinal, 0);
    }
    const uint32_t n = (uint32_t)InterlockedIncrement(&areaj_ordinal);
    if (ordinal) {
        *ordinal = n;
    }
    return lockstep_seed(AREAJ_DOMAIN, stats.issued, (uint64_t)n, 0, 0, 0);
}
/* The job on the asking thread with a job thread's TLS context. 1: it ran. */
static int areaj_run_keyed(areaj_job_fn job, void *payload, unsigned char *tls, uint64_t key) {
    uint64_t saved_time, saved_previous, saved_rng, zero = 0;
    uint32_t saved_view, zero_view = 0;
    int ok = 1;
    if (!tls) {
        return 0;
    }
    memcpy(&saved_time, tls + 0x300, 8);
    memcpy(&saved_previous, tls + 0x328, 8);
    memcpy(&saved_rng, tls + 0x318, 8);
    memcpy(&saved_view, tls + 0x314, 4);
    __try {
        __try {
            /* A JobThread never syncs TLS game time and reads the published view. */
            memcpy(tls + 0x300, &zero, 8);
            memcpy(tls + 0x328, &zero, 8);
            memcpy(tls + 0x314, &zero_view, 4);
            memcpy(tls + 0x318, &key, 8);
            job(payload, NULL);
        } __finally {
            memcpy(tls + 0x300, &saved_time, 8);
            memcpy(tls + 0x328, &saved_previous, 8);
            memcpy(tls + 0x314, &saved_view, 4);
            memcpy(tls + 0x318, &saved_rng, 8);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        ok = 0;
    }
    return ok;
}
static int areaj_run(areaj_job_fn job, void *payload, unsigned char *tls) {
    if (!tls) {
        return 0;
    }
    return areaj_run_keyed(job, payload, tls, areaj_next_key(NULL));
}
static int areaj_defer(areaj_queue_fn queue, void *mgr, void *cb, void *payload, unsigned cat, unsigned prio,
                       uint64_t *key);
static int areaj_installed_count(void);
static int areaj_queue_impl(areaj_queue_fn queue, unsigned char *tls, void *mgr, void *cb, void *payload,
                            unsigned cat, unsigned prio) {
    areaj_site *s = tls ? areaj_site_of(cb, payload) : NULL;
    if (!s) {
        InterlockedIncrement64(&areaj_forwarded);
        return queue(mgr, cb, payload, cat, prio);
    }
    /* The area job off the simulation thread (areaj_defer); else at once. */
    uint64_t key = 0;
    if (s == &areaj_sites[0] && areaj_defer(queue, mgr, cb, payload, cat, prio, &key)) {
        return 0;
    }
    /* A job that broke off has run in part: it is not queued a second time, only counted. */
    if (key ? areaj_run_keyed(areaj_job_test ? areaj_job_test : (areaj_job_fn)cb, payload, tls, key)
            : areaj_run(areaj_job_test ? areaj_job_test : (areaj_job_fn)cb, payload, tls)) {
        InterlockedIncrement64(&s->inlined);
    } else {
        InterlockedIncrement64(&areaj_failed);
    }
    return 0;
}
static __attribute__((noinline)) int areaj_queue(void *mgr, void *cb, void *payload, unsigned cat,
                                                 unsigned prio) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return areaj_queue_impl((areaj_queue_fn)(void *)(X4P(AREAJ_QUEUE)),
                            slots ? (unsigned char *)slots[0] : NULL, mgr, cb, payload, cat, prio);
}

/* ---- Deferred area jobs ---- */

/* The area job runs on X4's job thread while the simulation goes on; only its one post is placed on the tick.
 * What its body reads is set at the request and never changed by a step, as when X4 runs it beside the
 * simulation. A job still running at its release tick is waited for, so no client posts early, late or in
 * part. A full table, a refused QueueJob or a request outside an admitted frame runs at once as before. */
static areaj_job areaj_jobs[AREAJ_DEFER_MAX];
/* Rows: written by the main thread at a release, read by the UI thread. */
static areaj_row areaj_rows[AREAJ_ROWS];
static volatile LONG64 areaj_row_head, areaj_row_tail;
static int areaj_defer_on, areaj_post_installed;
static __thread areaj_job *areaj_current; /* the deferred job this thread runs now */
static uint64_t areaj_saves[AREAJ_SAVES]; /* the ticks of saves asked for (0: none; UI and main thread) */
/* Counters of the status row (main and simulation thread; the last two Interlocked). */
static uint64_t areaj_deferred, areaj_released, areaj_waits, areaj_wait_us, areaj_wait_max_us, areaj_at_save,
        areaj_full;
static volatile LONG64 areaj_bg_failed, areaj_posts_kept;
static const char *areaj_defer_why = "-";
static unsigned char *areaj_page;
static unsigned char areaj_post_patched[5];
static areaj_post_fn areaj_post_test; /* tests: in place of PostEventDeferred */
static areaj_body_fn areaj_body_test; /* tests: in place of the payload's body */
static void areaj_noop(void *object) {
    (void)object;
}
/* Test only (native_gate_area_jobs_slow_ms on native_gate_area_jobs_slow_slot): every deferred job of this
 * client sleeps this long on its job thread before the body, as a slow PC's would; its release then waits
 * (waits=) and nothing else changes. */
static unsigned areaj_slow_ms;
/* The query's result for the rows: its two flags (+0x38, +0x39) and the transform the tries found
 * (+0x40..+0x80); not the six padding bytes between them, which hold whatever the heap left. */
static uint64_t areaj_result_hash(const void *query) {
    unsigned char bytes[0x48];
    uint64_t h = 0xcbf29ce484222325ULL;
    if (!query || !read_local((const unsigned char *)query + 0x38, bytes, sizeof(bytes))) {
        return 0;
    }
    for (unsigned i = 0; i < sizeof(bytes); i++) {
        if (i < 2 || i >= 8) {
            h ^= bytes[i];
            h *= 0x100000001b3ULL;
        }
    }
    return h;
}
/* On the job thread (tls: its X4 TLS block): the body with the request's context, its result hashed, then
 * X4's thunk with a no-op body for the cleanup (the payload's completion, the query's release). 1: it ran. */
static int areaj_exec(areaj_job *job, unsigned char *tls) {
    uint64_t saved_time, saved_previous, saved_rng, zero = 0;
    uint32_t saved_view, zero_view = 0;
    int ok = 1;
    if (!tls) {
        return 0;
    }
    void *query = NULL, *body = NULL;
    memcpy(&query, job->payload, 8);
    memcpy(&body, job->payload + 8, 8);
    memcpy(&saved_time, tls + 0x300, 8);
    memcpy(&saved_previous, tls + 0x328, 8);
    memcpy(&saved_rng, tls + 0x318, 8);
    memcpy(&saved_view, tls + 0x314, 4);
    __try {
        __try {
            memcpy(tls + 0x300, &zero, 8);
            memcpy(tls + 0x328, &zero, 8);
            memcpy(tls + 0x314, &zero_view, 4);
            memcpy(tls + 0x318, &job->key, 8);
            areaj_current = job;
            (areaj_body_test ? areaj_body_test : (areaj_body_fn)body)(query);
            job->hash = areaj_result_hash(query);
            if (!query ||
                !read_local((const unsigned char *)query + 0x38, job->result, sizeof(job->result))) {
                memset(job->result, 0, sizeof(job->result));
            }
            areaj_current = NULL;
            unsigned char cleanup[AREAJ_PAYLOAD];
            void *noop = (void *)areaj_noop;
            memcpy(cleanup, job->payload, AREAJ_PAYLOAD);
            memcpy(cleanup + 8, &noop, 8);
            (areaj_job_test ? areaj_job_test : (areaj_job_fn)job->cb)(cleanup, NULL);
        } __finally {
            areaj_current = NULL;
            memcpy(tls + 0x300, &saved_time, 8);
            memcpy(tls + 0x328, &saved_previous, 8);
            memcpy(tls + 0x314, &saved_view, 4);
            memcpy(tls + 0x318, &saved_rng, 8);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        ok = 0;
    }
    return ok;
}
/* QueueJob's callback (a job thread): payload copy +0 = the job. */
static void areaj_bg(void *payload, void *scratch) {
    (void)scratch;
    areaj_job *job = NULL;
    memcpy(&job, payload, 8);
    if (!job) {
        return;
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    LARGE_INTEGER a, b, f;
    QueryPerformanceCounter(&a);
    if (areaj_slow_ms) {
        Sleep(areaj_slow_ms);
    }
    const int ok = areaj_exec(job, slots ? (unsigned char *)slots[0] : NULL);
    QueryPerformanceCounter(&b);
    QueryPerformanceFrequency(&f);
    job->us = f.QuadPart ? (uint32_t)((b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart) : 0;
    if (!ok) {
        InterlockedIncrement64(&areaj_bg_failed);
    }
    InterlockedExchange(&job->state, ok ? AREAJ_DONE : AREAJ_FAILED);
}
/* The body's post (its call site goes through areaj_page): kept while a deferred job runs on this thread,
 * with a reference on the sector (the body lets its own go after the post), else X4's. */
static void areaj_post(void *sector, void *event, double time) {
    areaj_job *job = areaj_current;
    if (!job || job->posted || !sector) {
        (areaj_post_test ? areaj_post_test : (areaj_post_fn)(void *)(X4P(AREAJ_POST)))(sector, event, time);
        return;
    }
    InterlockedIncrement((volatile LONG *)((unsigned char *)sector + 0x40));
    job->sector = sector;
    job->event = event;
    job->time = time;
    job->posted = 1;
    InterlockedIncrement64(&areaj_posts_kept);
}
/* The sector's reference let go as the body does: the last one marks it and calls its release. */
static void areaj_sector_release(void *sector) {
    unsigned char *s = sector;
    if (InterlockedExchangeAdd((volatile LONG *)(s + 0x40), -1) != 1) {
        return;
    }
    if (InterlockedCompareExchange((volatile LONG *)(s + 0x44), 3, 2) != 2) {
        return;
    }
    void **vtable = *(void ***)(s + 0x38);
    ((void (*)(void *))vtable[0])(s + 0x38);
}
static int areaj_live_request(void) {
    return areaj_defer_on && areaj_post_installed && stats.active && boot_phase == 3 &&
           GetCurrentThreadId() == ui_thread;
}
/* The request (MoveWorker): 1: queued; 0: run at once with *key (the place in the tick is taken either way). */
static int areaj_defer(areaj_queue_fn queue, void *mgr, void *cb, void *payload, unsigned cat, unsigned prio,
                       uint64_t *key) {
    *key = 0;
    if (!areaj_live_request()) {
        return 0;
    }
    uint32_t ordinal = 0;
    *key = areaj_next_key(&ordinal);
    const uint64_t t = stats.issued;
    areaj_job *job = NULL;
    for (unsigned i = 0; i < AREAJ_DEFER_MAX && !job; i++) {
        if (InterlockedCompareExchange(&areaj_jobs[i].state, AREAJ_FREE, AREAJ_FREE) == AREAJ_FREE) {
            job = &areaj_jobs[i];
        }
    }
    if (!job) {
        ++areaj_full;
        return 0;
    }
    job->tick = t;
    job->ordinal = ordinal;
    job->key = *key;
    job->hash = 0;
    job->us = 0;
    job->cb = cb;
    job->release = t + AREAJ_DEFER_TICKS;
    memcpy(job->payload, payload, AREAJ_PAYLOAD);
    memset(job->jtm, 0, AREAJ_PAYLOAD);
    memcpy(job->jtm, &job, 8);
    job->sector = job->event = NULL;
    job->time = 0;
    job->posted = 0;
    InterlockedExchange(&job->state, AREAJ_QUEUED);
    if (queue(mgr, (void *)areaj_bg, job->jtm, cat, prio) < 0) {
        InterlockedExchange(&job->state, AREAJ_FREE);
        return 0;
    }
    ++areaj_deferred;
    return 1;
}
/* The due job of the earliest request (tick, place), NULL when none is due at tick (UINT64_MAX: any). */
static areaj_job *areaj_due(uint64_t tick) {
    areaj_job *best = NULL;
    for (unsigned i = 0; i < AREAJ_DEFER_MAX; i++) {
        areaj_job *j = &areaj_jobs[i];
        if (InterlockedCompareExchange(&j->state, 0, 0) == AREAJ_FREE || j->release > tick) {
            continue;
        }
        if (!best || j->tick < best->tick || (j->tick == best->tick && j->ordinal < best->ordinal)) {
            best = j;
        }
    }
    return best;
}
/* The end of a job that ran: its post (behind: behind the step, at its time, heard at once; else into the
 * step that begins), the sector's reference, its row. */
static void areaj_end(areaj_job *job, uint64_t tick, uint64_t us, int behind) {
    const int failed = InterlockedCompareExchange(&job->state, 0, 0) == AREAJ_FAILED;
    if (failed) {
        InterlockedIncrement64(&areaj_failed);
    }
    if (job->posted) {
        if (!failed && behind && !areaj_post_test) {
            x4_post_now(job->sector, job->event, stats.game, job->key);
        } else if (!failed) {
            (areaj_post_test ? areaj_post_test : (areaj_post_fn)(void *)(X4P(AREAJ_POST)))(
                    job->sector, job->event, behind ? stats.game : job->time);
        }
        areaj_sector_release(job->sector);
    }
    {
        areaj_row r;
        memset(&r, 0, sizeof(r));
        r.tick = job->tick;
        r.release = job->release;
        r.done_tick = tick;
        r.hash = job->hash;
        r.ordinal = job->ordinal;
        r.us = job->us;
        r.wait_us = us > UINT32_MAX ? UINT32_MAX : (uint32_t)us;
        r.posted = (uint8_t)job->posted;
        r.failed = (uint8_t)failed;
        memcpy(r.result, job->result, sizeof(r.result));
        const LONG64 at = areaj_row_head;
        if (at - areaj_row_tail < (LONG64)AREAJ_ROWS) {
            areaj_rows[at % AREAJ_ROWS] = r;
            InterlockedExchange64(&areaj_row_head, at + 1);
        }
    }
    ++areaj_released;
    job->posted = 0;
    job->sector = job->event = NULL;
    InterlockedExchange(&job->state, AREAJ_FREE);
}
/* Wait for a job, at most timeout_ms: 1 when it waited (*us so long), 0 when the job was done, -1 when it did
 * not end in time. */
static int areaj_wait(areaj_job *job, unsigned timeout_ms, uint64_t *us) {
    LARGE_INTEGER a, b, f;
    QueryPerformanceCounter(&a);
    QueryPerformanceFrequency(&f);
    const ULONGLONG started = GetTickCount64();
    int waited = 0;
    *us = 0;
    while (InterlockedCompareExchange(&job->state, 0, 0) == AREAJ_QUEUED) {
        if (GetTickCount64() - started > timeout_ms) {
            areaj_defer_why = "join_timeout";
            return -1;
        }
        waited = 1;
        Sleep(GetTickCount64() - started > 2 ? 1 : 0);
    }
    if (waited) {
        QueryPerformanceCounter(&b);
        *us = f.QuadPart ? (uint64_t)((b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart) : 0;
    }
    return waited;
}
/* A save at T, asked for at now (every client asks for the same T, each when it hears of it). */
static void areaj_save_at(uint64_t T, uint64_t now) {
    if (!areaj_defer_on || !T || T < now) {
        return;
    }
    unsigned at = AREAJ_SAVES;
    for (unsigned i = 0; i < AREAJ_SAVES; i++) {
        if (areaj_saves[i] == T) {
            return;
        }
        if (at == AREAJ_SAVES && (!areaj_saves[i] || areaj_saves[i] < now)) {
            at = i; /* free, or passed */
        }
    }
    if (at < AREAJ_SAVES) {
        areaj_saves[at] = T;
    }
}
static int areaj_save_due(uint64_t tick) {
    for (unsigned i = 0; i < AREAJ_SAVES; i++) {
        if (tick && areaj_saves[i] == tick) {
            return 1;
        }
    }
    return 0;
}
/* Main thread, behind step tick, nothing moving: every job in flight, in request order: waited for, then its
 * post made at the step's time. 0: a job did not end in time: the gate's next tick finds it due, and stops. */
static int areaj_answer(uint64_t tick, unsigned timeout_ms) {
    for (areaj_job *job; (job = areaj_due(UINT64_MAX)) != NULL;) {
        uint64_t us;
        const int waited = areaj_wait(job, timeout_ms, &us);
        job->release = tick;
        if (waited < 0) {
            return 0;
        }
        ++areaj_at_save;
        areaj_end(job, tick, us, 1);
    }
    return 1;
}
static void areaj_settle(uint64_t tick) {
    if (areaj_save_due(tick)) {
        (void)areaj_answer(tick, AREAJ_JOIN_MS);
    }
}
/* Main thread, every gate tick of an admitted session (the MoveWorker joined): the jobs due at tick, in
 * request order: waited for, then their post made. 0: a job did not end in time (the gate stops). At a
 * save's own tick areaj_settle answers them, so that no answer is on its way in the save. */
static int areaj_release(uint64_t tick, unsigned timeout_ms) {
    if (areaj_save_due(tick)) {
        return 1;
    }
    for (areaj_job *job; (job = areaj_due(tick)) != NULL;) {
        uint64_t us;
        const int waited = areaj_wait(job, timeout_ms, &us);
        if (waited < 0) {
            return 0;
        }
        if (waited) {
            ++areaj_waits;
            areaj_wait_us += us;
            if (us > areaj_wait_max_us) {
                areaj_wait_max_us = us;
            }
        }
        areaj_end(job, tick, us, 0);
    }
    return 1;
}
static unsigned areaj_in_flight(void) {
    unsigned n = 0;
    for (unsigned i = 0; i < AREAJ_DEFER_MAX; i++) {
        n += InterlockedCompareExchange(&areaj_jobs[i].state, 0, 0) != AREAJ_FREE;
    }
    return n;
}

/* ---- Rows of the deferred jobs ---- */

/* The next AREA_JOB_ROW (UI thread), 0 when none waits. */
static int areaj_row_next(char *out, size_t capacity) {
    const LONG64 tail = areaj_row_tail;
    if (tail >= InterlockedCompareExchange64(&areaj_row_head, 0, 0)) {
        return 0;
    }
    const areaj_row *r = &areaj_rows[tail % AREAJ_ROWS];
    status_row row = status_begin(out, capacity);
    status_u64(&row, "tick", r->tick);
    status_uint(&row, "ordinal", r->ordinal);
    status_u64(&row, "release", r->release);
    status_u64(&row, "at", r->done_tick);
    status_uint(&row, "us", r->us);
    status_uint(&row, "wait_us", r->wait_us);
    status_uint(&row, "posted", r->posted);
    status_uint(&row, "failed", r->failed);
    status_hex64(&row, "hash", r->hash);
    status_key(&row, "q");
    for (unsigned i = 0; i < sizeof(r->result) && status_has_room(&row, 2); i++) {
        status_append_hex_digits(&row, r->result[i], 2);
    }
    InterlockedExchange64(&areaj_row_tail, tail + 1);
    return status_end(&row);
}

/* ---- Install ---- */

#include "determinism/threads/area_jobs/c_kept_post.h"
/* gate.area_jobs_defer(on), after gate.area_jobs(1): 1 when the post site is ours (on) or deferral is off. */
static int areaj_defer_set(int on) {
    memset(areaj_saves, 0, sizeof(areaj_saves)); /* a session before this one asked for them */
    if (!on) {
        areaj_defer_on = 0;
        return 1;
    }
    if (areaj_installed_count() != (int)AREAJ_SITES || !areaj_post_install()) {
        return 0;
    }
    areaj_defer_on = 1;
    return 1;
}
static int areaj_installed_count(void) {
    int n = 0;
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        n += areaj_sites[i].installed != 0;
    }
    return n;
}
/* gate.area_jobs(1), once the pilot modules know the game's image. 1: every site is in (or was). */
static int areaj_arm(void) {
    if (areaj_installed_count() == (int)AREAJ_SITES) {
        return 1;
    }
    if (!pnat_base) {
        areaj_why = "no_image";
        return 0;
    }
    /* The slots' near page is made by whichever module needs it first. */
    if (!pslot_page && !(pslot_page = pslot_alloc_page())) {
        areaj_why = "page";
        return 0;
    }
    areaj_why = "-";
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        areaj_site *s = &areaj_sites[i];
        if (s->installed) {
            continue;
        }
        if (!hash_ok(X4P(s->ask), s->ask_size, s->ask_sha) ||
            !hash_ok(X4P(s->thunk), s->thunk_size, s->thunk_sha) ||
            !hash_ok(X4P(s->body), s->body_size, s->body_sha)) {
            areaj_why = areaj_pin_why[i];
            continue;
        }
        if (pres_site_install(s->site, AREAJ_QUEUE, s->stub, (void *)areaj_queue, s->patched)) {
            s->installed = 1;
        } else {
            areaj_why = areaj_site_why[i];
        }
    }
    return areaj_installed_count() == (int)AREAJ_SITES;
}
static void areaj_restore(void) {
    areaj_defer_on = 0;
    if (areaj_in_flight()) {
        (void)areaj_release(UINT64_MAX, AREAJ_JOIN_MS); /* what is in flight posts now, in request order */
    }
    areaj_post_uninstall();
    for (unsigned i = 0; i < AREAJ_SITES; i++) {
        if (areaj_sites[i].installed &&
            pres_site_uninstall(areaj_sites[i].site, AREAJ_QUEUE, areaj_sites[i].patched)) {
            areaj_sites[i].installed = 0;
        }
    }
}

/* ---- Status ---- */

static int areaj_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_key(&row, "installed");
    status_append_int(&row, areaj_installed_count());
    status_append_text(&row, "/");
    status_append_uint(&row, AREAJ_SITES);
    status_text(&row, "why", areaj_why);
    status_key(&row, "inlined");
    status_append_i64(&row, areaj_sites[0].inlined);
    status_append_text(&row, "/");
    status_append_i64(&row, areaj_sites[1].inlined);
    status_append_text(&row, "/");
    status_append_i64(&row, areaj_sites[2].inlined);
    status_i64(&row, "forwarded", areaj_forwarded);
    status_i64(&row, "failed", areaj_failed);
    status_key(&row, "defer");
    status_append_int(&row, areaj_defer_on);
    status_append_text(&row, ":");
    status_append_int(&row, areaj_post_installed);
    status_append_text(&row, ":");
    status_append_text(&row, areaj_defer_why);
    status_u64(&row, "deferred", areaj_deferred);
    status_u64(&row, "released", areaj_released);
    status_uint(&row, "in_flight", areaj_in_flight());
    status_key(&row, "waits");
    status_append_u64(&row, areaj_waits);
    status_append_text(&row, ":");
    status_append_u64(&row, areaj_wait_us);
    status_append_text(&row, ":");
    status_append_u64(&row, areaj_wait_max_us);
    status_u64(&row, "at_save", areaj_at_save);
    status_u64(&row, "full", areaj_full);
    status_i64(&row, "kept", areaj_posts_kept);
    status_i64(&row, "bg_failed", areaj_bg_failed);
    return status_length(&row);
}
#else
#include "determinism/threads/area_jobs/rust.h"
#endif

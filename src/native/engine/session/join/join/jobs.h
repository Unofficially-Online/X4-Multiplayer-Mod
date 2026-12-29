/* Join part: JobEngine::Init without its spawns, JOBS and JOBG. Included by session/join/join.h only. */

/* ---- JobEngine::Init without its initial spawns ---- */

/* A joiner's job ships come from JobEngine::Init, which the module update calls after the load with a job
 * filter. Init runs its job pass with the initial flag on for every job of the filter, and the job update
 * then spawns what is missing now. With the flag off Init still adopts the loaded ships into their jobs and
 * leaves the spawns to the regular passes, as on the session. On a version 13 joiner, from its package load
 * to its admission, the call goes through join_job_init (shared thunk slot 64, a rel32 CAS), which passes
 * Init an empty filter. */
#define JOIN_JOBINIT_SITE 0x9eb8cbu
#define JOIN_JOBINIT_FN 0xf0b340u
#define JOIN_JOBINIT_THUNK 64u
#ifndef X4MP_RUST_JOIN /* in Rust: patches_install.rs */
static int32_t join_jobinit_original_rel, join_jobinit_patched_rel;
static int join_jobinit_installed;
#endif /* X4MP_RUST_JOIN */
static volatile LONG64 join_jobinit_calls, join_jobinit_empty;
static uint32_t join_jobinit_cleared, join_jobinit_jobs;
#define JOIN_JOBENDS 8192u
typedef struct {
    uint64_t ship;
    double time;
} join_jobend_rec;
static join_jobend_rec join_jobend[JOIN_JOBENDS];
static uint32_t join_jobends_n, join_jobends_back, join_jobends_left;
static void join_jobends(int on); /* the waiting ships' times, put off for Init and set back */
/* The job DB: a tree with each job inside its node. The job update runs a job's spawn branch with the initial
 * flag off when the job's own flag is set. */
#define JOIN_JOBDB 0x6cf2170u
#define JOIN_JOBDB_MAX 8192u
static unsigned char *join_jobdb_test; /* tests: a synthetic DB */
static unsigned char *join_jobdb_node[JOIN_JOBDB_MAX];
static unsigned char join_jobdb_flag[JOIN_JOBDB_MAX];
static struct {
    int *begin, *end;
} join_jobinit_none; /* a filter of no job */
static uint64_t join_jobinit_native(void *engine, void *filter) {
    return ((uint64_t (*)(void *, void *))(void *)(X4P(JOIN_JOBINIT_FN)))(engine, filter);
}
static uint64_t (*join_jobinit_fn)(void *, void *) = join_jobinit_native; /* tests replace it */
static __attribute__((noinline)) uint64_t join_job_init(void *engine, void *filter) {
    InterlockedIncrement64(&join_jobinit_calls);
    /* On a load the filter is not null either: every job of the load's start would spawn now. */
    if (!(join_rx.loaded && !join_rx.admitted && join_rx.t.version >= 13)) {
        return join_jobinit_fn(engine, filter);
    }
    filter = &join_jobinit_none;
    InterlockedIncrement64(&join_jobinit_empty);
    /* The empty filter did not stop the jobs with their own flag set: they spawn in Init's loop anyway. Their
     * flag is off for Init, the adoption runs before the spawn branch, and back after it. */
    unsigned char *db = join_jobdb_test;
    uint64_t count = 0;
    uint32_t n = 0;
    if (!db) {
        read_local(X4P(JOIN_JOBDB), &db, 8);
    }
    if (db && read_local(db + 0x38, &count, 8) && count && count < JOIN_JOBDB_MAX) {
        unsigned char *end = db + 0x10, *node = NULL;
        read_local(db + 0x30, &node, 8);
        for (uint64_t i = 0; i < count && node && node != end && n < JOIN_JOBDB_MAX; i++) {
            join_jobdb_node[n] = node;
            join_jobdb_flag[n] = node[0x4b1];
            if (node[0x4b1]) {
                node[0x4b1] = 0;
                ++join_jobinit_cleared;
            }
            ++n;
            unsigned char *r = *(unsigned char **)(node + 0x10);
            if (r) {
                while (*(unsigned char **)(r + 8)) {
                    r = *(unsigned char **)(r + 8);
                }
                node = r;
                continue;
            }
            unsigned char *p = *(unsigned char **)node;
            while (p && p != end && *(unsigned char **)(p + 0x10) == node) {
                node = p;
                p = *(unsigned char **)p;
            }
            node = p;
        }
    }
    join_jobinit_jobs = n;
    join_jobends(1);
    uint64_t result = join_jobinit_fn(engine, filter);
    join_jobends(0);
    for (uint32_t i = 0; i < n; i++) {
        join_jobdb_node[i][0x4b1] = join_jobdb_flag[i];
    }
    return result;
}
#ifndef JOIN_OWN_PLATFORM
#ifndef X4MP_RUST_JOIN /* in Rust: patches_install.rs */
/* The rel32 at site+1 inside one 64-byte line: one locked CAS. */
static int join_jobinit_swap(int32_t expected, int32_t value) {
    unsigned char *rel = X4P(JOIN_JOBINIT_SITE) + 1;
    DWORD old, ignored;
    if (((uintptr_t)rel & 63) > 60 || !VirtualProtect(rel, 4, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    int32_t actual = (int32_t)InterlockedCompareExchange((volatile LONG *)rel, (LONG)value, (LONG)expected);
    VirtualProtect(rel, 4, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(JOIN_JOBINIT_SITE), 5);
    return actual == expected;
}
static int join_jobinit_install(void) {
    unsigned char call[5];
    int32_t rel;
    if (join_jobinit_installed) {
        return 1;
    }
    if (!thunk || !thunk_slot_ready(JOIN_JOBINIT_THUNK) || !read_local(X4P(JOIN_JOBINIT_SITE), call, 5) ||
        call[0] != 0xe8) {
        return 0;
    }
    memcpy(&rel, call + 1, 4);
    if ((uintptr_t)(X4P(JOIN_JOBINIT_SITE) + 5) + (intptr_t)rel != (uintptr_t)(X4P(JOIN_JOBINIT_FN))) {
        return 0;
    }
    intptr_t distance = (intptr_t)(thunk + JOIN_JOBINIT_THUNK) - (intptr_t)(X4P(JOIN_JOBINIT_SITE) + 5);
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    join_jobinit_original_rel = rel;
    join_jobinit_patched_rel = (int32_t)distance;
    if (!join_jobinit_swap(join_jobinit_original_rel, join_jobinit_patched_rel)) {
        return 0;
    }
    join_jobinit_installed = 1;
    return 1;
}
static void join_jobinit_restore(void) {
    if (join_jobinit_installed && join_jobinit_swap(join_jobinit_patched_rel, join_jobinit_original_rel)) {
        join_jobinit_installed = 0;
    }
}
#endif /* X4MP_RUST_JOIN */
#else
static int join_jobinit_install(void) {
    return 1;
} /* the Linux gate: its own site, not yet */
static void join_jobinit_restore(void) {
}
#endif

/* ---- The job DB walk, JOBS ---- */

/* The next node of X4's red-black tree in order: parent at +0, left +8, right +0x10; end: its header. */
static unsigned char *join_jobs_next(unsigned char *node, const unsigned char *end) {
    unsigned char *r = *(unsigned char **)(node + 0x10);
    if (r) {
        while (*(unsigned char **)(r + 8)) {
            r = *(unsigned char **)(r + 8);
        }
        return r;
    }
    unsigned char *p = *(unsigned char **)node;
    while (p && p != end && *(unsigned char **)(p + 0x10) == node) {
        node = p;
        p = *(unsigned char **)p;
    }
    return p;
}
/* JOBS: walk the job DB in its tree's order; each job's ID hash and its state object. The record's hash is
 * FNV-1a of the ID's bytes. */
#define JOIN_JOBS_STATE 0x528u
#define JOIN_JOBS_FIELD 0x48u
typedef void (*join_jobs_visit)(void *ctx, uint32_t index, uint64_t hash, unsigned char *state);
static unsigned char *join_jobs_node; /* the DB node of the job being visited */
static void join_jobs_walk(join_jobs_visit visit, void *ctx) {
    unsigned char *db = join_jobdb_test;
    uint64_t count = 0;
    if (!db) {
        read_local(X4P(JOIN_JOBDB), &db, 8);
    }
    if (!db || !read_local(db + 0x38, &count, 8) || !count || count >= JOIN_JOBDB_MAX) {
        return;
    }
    unsigned char *end = db + 0x10, *node = NULL;
    read_local(db + 0x30, &node, 8);
    for (uint64_t i = 0; i < count && node && node != end; i++) {
        uint64_t size = 0, capacity = 0;
        unsigned char *text = node + 0x28, *state = NULL;
        char key[256];
        if (join_read(node + 0x38, &size, 8) && join_read(node + 0x40, &capacity, 8) && size &&
            size < sizeof(key)) {
            if (capacity >= 16u) {
                (void)join_read(node + 0x28, &text, 8);
            }
            if (text && join_read(text, key, (size_t)size)) {
                uint64_t h = 1469598103934665603ull;
                for (uint64_t k = 0; k < size; k++) {
                    h ^= (unsigned char)key[k];
                    h *= 1099511628211ull;
                }
                if (join_read(node + 0x48 + JOIN_JOBS_STATE, &state, 8) && state) {
                    join_jobs_node = node;
                    visit(ctx, (uint32_t)i, h, state);
                    join_jobs_node = NULL;
                }
            }
        }
        unsigned char *r = *(unsigned char **)(node + 0x10);
        if (r) {
            while (*(unsigned char **)(r + 8)) {
                r = *(unsigned char **)(r + 8);
            }
            node = r;
            continue;
        }
        unsigned char *p = *(unsigned char **)node;
        while (p && p != end && *(unsigned char **)(p + 0x10) == node) {
            node = p;
            p = *(unsigned char **)p;
        }
        node = p;
    }
}
/* A job's state keeps, for each ship it ordered at a shipyard, when it stops waiting for it: a map by the ship's
 * runtime ID (header state +0x90, first +0xb0, count +0xb8; a node's ID +0x20, time +0x38). A job's update removes
 * the ships whose time is past. The session's engine updates one of its 1,200 and more jobs every few seconds, so
 * ships past their time wait there for their job's turn; Init updates every job at once and removed them on the
 * joiner alone (p1-3-01, 24 Dec: eight ships of five jobs). So for the joiner's Init no time is past: every time
 * is put off (on 1), and set back after it (on 0) by the ship's ID, for an entry may go in between.
 * Status: jobends=put off:set back:not put off. */
#define JOIN_JOBS_ENDS 0x90u
#define JOIN_JOBS_ENDS_FIRST 0xb0u
#define JOIN_JOBS_ENDS_COUNT 0xb8u
#define JOIN_JOBS_END_SHIP 0x20u
#define JOIN_JOBS_END_TIME 0x38u
static void join_jobends_one(void *c, uint32_t index, uint64_t hash, unsigned char *state) {
    const int on = *(const int *)c;
    unsigned char *end = state + JOIN_JOBS_ENDS, *node = NULL;
    uint64_t count = 0;
    (void)index;
    (void)hash;
    if (!join_read(state + JOIN_JOBS_ENDS_COUNT, &count, 8) ||
        !join_read(state + JOIN_JOBS_ENDS_FIRST, &node, 8)) {
        return;
    }
    for (uint64_t i = 0; i < count && node && node != end; i++) {
        join_jobend_rec e;
        if (!join_read(node + JOIN_JOBS_END_SHIP, &e.ship, 8) ||
            !join_read(node + JOIN_JOBS_END_TIME, &e.time, 8)) {
            return;
        }
        if (on && join_jobends_n == JOIN_JOBENDS) {
            ++join_jobends_left;
        } else if (on) {
            const double never = INFINITY;
            join_jobend[join_jobends_n++] = e;
            memcpy(node + JOIN_JOBS_END_TIME, &never, 8);
        } else if (e.time == INFINITY) {
            for (uint32_t k = 0; k < join_jobends_n; k++) {
                if (join_jobend[k].ship == e.ship) {
                    memcpy(node + JOIN_JOBS_END_TIME, &join_jobend[k].time, 8);
                    ++join_jobends_back;
                    break;
                }
            }
        }
        node = join_jobs_next(node, end);
    }
}
static void join_jobends(int on) {
    if (on) {
        join_jobends_n = join_jobends_back = join_jobends_left = 0;
    }
    join_jobs_walk(join_jobends_one, &on);
}
/* SPAWN_RNG_ROW's job=: the job whose state it is. */
typedef struct {
    uintptr_t state;
    uint64_t hash;
} join_jobs_find_ctx;
static void join_jobs_find_one(void *c, uint32_t index, uint64_t hash, unsigned char *state) {
    (void)index;
    join_jobs_find_ctx *x = c;
    if ((uintptr_t)state == x->state) {
        x->hash = hash;
    }
}
static uint64_t join_jobs_find(uintptr_t state) {
    join_jobs_find_ctx x = {state, 0};
    join_jobs_walk(join_jobs_find_one, &x);
    return x.hash;
}
/* A state's ship vector, active or waiting: its length, 65535 at most. X4's waiting check is membership in
 * the waiting one. */
#define JOIN_JOBS_ACTIVE 0x18u
#define JOIN_JOBS_WAITING 0x30u
static int join_jobs_list(unsigned char *state, unsigned field, uintptr_t v[2]) {
    return join_read(state + field, v, 16) && v[1] >= v[0] && !((v[1] - v[0]) % 8u);
}
static uint32_t join_jobs_ships(unsigned char *state, unsigned field) {
    uintptr_t v[2] = {0, 0};
    if (!join_jobs_list(state, field, v)) {
        return 0xffffu;
    }
    const uintptr_t n = (v[1] - v[0]) / 8u;
    return n > 0xffffu ? 0xffffu : (uint32_t)n;
}
typedef struct {
    join_tables *t;
    uint32_t cap;
} join_jobs_capture_ctx;
static void join_jobs_capture_one(void *c, uint32_t index, uint64_t hash, unsigned char *state) {
    join_jobs_capture_ctx *x = c;
    join_jobs_rec r = {hash, 0, index, 0, 0};
    if (!join_read(state + JOIN_JOBS_FIELD, &r.value, 8)) {
        return;
    }
    r.active = (uint16_t)join_jobs_ships(state, JOIN_JOBS_ACTIVE);
    r.waiting = (uint16_t)join_jobs_ships(state, JOIN_JOBS_WAITING);
    (void)JOIN_PUSH(x->t->jobs, x->t->njobs, x->cap, r);
}
static void join_capture_jobs(join_tables *t) {
    join_jobs_capture_ctx x = {t, 0};
    join_jobs_walk(join_jobs_capture_one, &x);
}

/* ---- JOBG: the jobs' generator words ---- */

/* JOBG (native_gate_join_jobg): the job spawn hands the job's word to the ship generator, whose macro choice
 * draws from it, and the spawn's loadout key is that word (determinism/random/spawn_rng.h). The job DB seeds
 * the word at import and the save does not hold it, so a joiner's job starts from its seed where the
 * session's has advanced by every spawn. The capture writes every job's word by its ID hash; the admission
 * writes the session's where it differs. Status jobg=on:written:equal:missing. */
static int join_jobg_on;
static uint64_t join_jobg_written, join_jobg_equal, join_jobg_missing;
typedef struct {
    join_tables *t;
    uint32_t cap;
} join_jobg_capture_ctx;
static void join_jobg_capture_one(void *c, uint32_t index, uint64_t hash, unsigned char *state) {
    (void)index;
    join_jobg_capture_ctx *x = c;
    join_jobg_rec r = {hash, 0};
    if (!join_read(state, &r.word, 8)) {
        return;
    }
    (void)JOIN_PUSH(x->t->jobg, x->t->njobg, x->cap, r);
}
static int join_jobg_cmp(const void *a, const void *b) {
    uint64_t x = ((const join_jobg_rec *)a)->hash, y = ((const join_jobg_rec *)b)->hash;
    return x < y ? -1 : x > y;
}
static void join_capture_jobg(join_tables *t) {
    join_jobg_capture_ctx x = {t, 0};
    join_jobs_walk(join_jobg_capture_one, &x);
    if (t->njobg > 1) {
        qsort(t->jobg, t->njobg, sizeof(*t->jobg), join_jobg_cmp);
    }
    {
        uint32_t k = 0;
        for (uint32_t i = 0; i < t->njobg; i++) {
            if (!t->jobg[i].hash || (k && t->jobg[k - 1].hash == t->jobg[i].hash)) {
                continue;
            }
            t->jobg[k++] = t->jobg[i];
        }
        t->njobg = k;
    }
}
typedef struct {
    uint64_t hash;
    unsigned char *state;
} join_jobs_mine;
typedef struct {
    join_jobs_mine *v;
    uint32_t n, cap;
} join_jobs_admit_ctx;
static void join_jobs_admit_one(void *c, uint32_t index, uint64_t hash, unsigned char *state) {
    (void)index;
    join_jobs_admit_ctx *x = c;
    join_jobs_mine e = {hash, state};
    (void)JOIN_PUSH(x->v, x->n, x->cap, e);
}
static void join_admit_jobg(const join_tables *s) {
    join_jobg_written = join_jobg_equal = join_jobg_missing = 0;
    if (!join_jobg_on) {
        return;
    }
    join_jobs_admit_ctx x = {NULL, 0, 0};
    join_jobs_walk(join_jobs_admit_one, &x);
    for (uint32_t i = 0; i < s->njobg; i++) {
        unsigned char *state = NULL;
        for (uint32_t k = 0; k < x.n; k++) {
            if (x.v[k].hash == s->jobg[i].hash) {
                state = x.v[k].state;
                break;
            }
        }
        if (!state) {
            ++join_jobg_missing;
            continue;
        }
        if (join_poke((uintptr_t)state, &s->jobg[i].word, 8)) {
            ++join_jobg_written;
        } else {
            ++join_jobg_equal;
        }
    }
    free(x.v);
}

/* ---- JOBS compared at the admission; JOBW ---- */

/* native_gate_join_jobw (experiment, off): the admission writes the session's state word where it differs.
 * The first 16 differences show as rows jobs side=joiner ... own= session=. */
static int join_jobw_on;
static uint64_t join_jobw_written;
/* The runtime ID of the ship behind an entry of a job's waiting list (it holds ships, the active one IDs). */
static uint64_t join_jobs_waiting_id(uintptr_t at) {
    unsigned char *ship = NULL;
    uint64_t runtime = 0;
    return join_read((void *)at, &ship, 8) && ship && join_read(ship + 8, &runtime, 8) ? runtime : 0;
}
/* A job's ship is on one of its two lists: waiting until its shipyard is done with it, then active. A load
 * puts every finished ship on the active one, and one that is finished and still waiting stands on both: its
 * job has a ship more and is full one ship too early (step 8,497: seven ships ordered by the host alone).
 * When it leaves, X4 puts it on the active one again without looking, for good. So what waits comes off the
 * active list behind every load, on every PC; the others keep their order. */
static uint32_t join_jobs_once_one(unsigned char *state) {
    uintptr_t wait[2] = {0, 0}, act[2] = {0, 0};
    uint64_t *ids = NULL;
    uint32_t taken = 0;
    if (!join_jobs_list(state, JOIN_JOBS_WAITING, wait) || !join_jobs_list(state, JOIN_JOBS_ACTIVE, act) ||
        !join_read(state + JOIN_JOBS_ACTIVE, &ids, 8)) {
        return 0;
    }
    size_t n = (act[1] - act[0]) / 8u;
    for (uintptr_t at = wait[0]; at < wait[1]; at += 8) {
        const uint64_t runtime = join_jobs_waiting_id(at);
        size_t k = 0;
        while (runtime && k < n && ids[k] != runtime) {
            ++k;
        }
        if (runtime && k < n) {
            --n;
            memmove(ids + k, ids + k + 1, (n - k) * 8u);
            ++taken;
        }
    }
    if (taken) {
        act[1] = act[0] + n * 8u;
        memcpy(state + JOIN_JOBS_ACTIVE + 8u, &act[1], 8);
    }
    return taken;
}
/* Every PC, when its load is over, before its first step or its admission. Status job_ships=jobs:ships that
 * stood twice:in so many jobs. */
static void join_jobs_once(void) {
    join_jobs_admit_ctx x = {NULL, 0, 0};
    join_jobs_walk(join_jobs_admit_one, &x);
    memset(join_rx.job_ships, 0, sizeof(join_rx.job_ships));
    join_rx.job_ships[0] = x.n;
    for (uint32_t k = 0; k < x.n; k++) {
        const uint32_t taken = join_jobs_once_one(x.v[k].state);
        join_rx.job_ships[1] += taken;
        join_rx.job_ships[2] += taken != 0;
    }
    free(x.v);
}
static void join_admit_jobs(const join_tables *s) {
    join_jobs_admit_ctx x = {NULL, 0, 0};
    unsigned rows = 0, ship_rows = 0, shown = 0;
    join_jobs_walk(join_jobs_admit_one, &x);
    join_jobw_written = 0;
    for (uint32_t i = 0; i < s->njobs; i++) {
        unsigned char *state = NULL;
        for (uint32_t k = 0; k < x.n; k++) {
            if (x.v[k].hash == s->jobs[i].hash) {
                state = x.v[k].state;
                break;
            }
        }
        if (!state) {
            ++join_rx.jobs_missing;
            continue;
        }
        /* compared only: writing it changed nothing; its meaning is not known and it does not decide the
         * pick */
        uint64_t own = 0;
        if (join_read(state + JOIN_JOBS_FIELD, &own, 8) && own == s->jobs[i].value) {
            ++join_rx.jobs_equal;
        } else {
            ++join_rx.jobs_written;
            if (shown < 16u) {
                ++shown;
                join_world_row(&rows, "jobs side=joiner hash=%016llx index=%u own=%llx session=%llx",
                               (unsigned long long)s->jobs[i].hash, s->jobs[i].index, (unsigned long long)own,
                               (unsigned long long)s->jobs[i].value);
            }
            if (join_jobw_on && join_poke((uintptr_t)(state + JOIN_JOBS_FIELD), &s->jobs[i].value, 8)) {
                ++join_jobw_written;
            }
        }
        const uint32_t active = join_jobs_ships(state, JOIN_JOBS_ACTIVE),
                       waiting = join_jobs_ships(state, JOIN_JOBS_WAITING);
        if (active != s->jobs[i].active) {
            ++join_rx.jobs_active_differ;
        }
        if (waiting != s->jobs[i].waiting) {
            ++join_rx.jobs_waiting_differ;
        }
        if (active != s->jobs[i].active ||
            waiting != s->jobs[i].waiting) { /* the joiner's waiting ships by portable ID, 8 at most */
            char ships[160];
            int n = 0;
            uintptr_t v[2] = {0, 0};
            ships[0] = 0;
            if (join_read(state + JOIN_JOBS_WAITING, v, 16)) {
                for (uintptr_t at = v[0];
                     at < v[1] && at < v[0] + 64u && n >= 0 && n < (int)sizeof(ships) - 20; at += 8) {
                    const uint64_t runtime = join_jobs_waiting_id(at);
                    unsigned klass = 0;
                    if (runtime) {
                        n += snprintf(ships + n, sizeof(ships) - (size_t)n, "%s%llx", n ? "," : "",
                                      (unsigned long long)world_identity_key(runtime, &klass));
                    }
                }
            }
            join_world_row(&ship_rows,
                           "jobs side=joiner hash=%016llx index=%u active=%u/%u waiting=%u/%u ships=%s",
                           (unsigned long long)s->jobs[i].hash, s->jobs[i].index, active, s->jobs[i].active,
                           waiting, s->jobs[i].waiting, ships[0] ? ships : "-");
        }
    }
    free(x.v);
}

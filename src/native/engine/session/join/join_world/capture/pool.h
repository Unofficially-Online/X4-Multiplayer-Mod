#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the capture worker pool and join_capture_world. Included by
 * session/join/join_world.h only. */

/* ---- The sections beside the walk: the worker pool ---- */

/* The sections after the walk read only t->ids and write their own arrays and counters; none reads another's.
 * So a pool of worker threads runs them while the main thread walks the objects. On the main thread stay: the
 * walk and its sorts, GRAV (X4's own critical sections) with JOBE after it, VIEWK (GRAV's ID buffer), ZREF
 * (X4's lock), and after the workers the sorts of PCSV, OMGS, SPLM and BULLET, the diagnostic watch, KEYS and
 * PATH. Chained on one worker: the EVQ census then EVQT, LSTN then SRCS, JOBS then JOBG. Every result is the
 * sequential capture's, whichever thread made it. The threads are made once and kept, each with its own slab
 * of the world identity caches (determinism/creation/world_identity.h); a batch wakes each once and ends when
 * all are back. */
#define JCW_POOL_MAX 8u
#define JCW_CHAIN 2u
/* in Rust: session/join/join_world/capture/pool.rs (TASKS) */
typedef struct {
    const char *name;
    void (*f[JCW_CHAIN])(join_tables *);
} jcw_task;
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/state.rs */
static double jcw_now;
static uint32_t jcw_bullet_cap;
#endif /* X4MP_RUST_JOIN_WORLD */
#ifndef X4MP_RUST_JOIN_WORLD /* in Rust: session/join/join_world/capture/pool.rs and c_api.rs */
static void jcw_bullets(join_tables *t) {
    jcw_bullet_cap = 0;
    join_capture_bullets(t, &jcw_bullet_cap);
}
static void jcw_evq_census(join_tables *t) {
    (void)t;
    join_capture_evq_census(jcw_now);
}
#endif
static const jcw_task jcw_tasks[] = {
        {"lstn", {join_capture_lstn, join_capture_srcs}},
        {"attk", {join_capture_attk}},
        {"livef", {join_capture_livef}},
        {"kids", {join_capture_kids}},
        {"viewf", {join_capture_viewf}},
        {"jobs", {join_capture_jobs, join_capture_jobg}},
        {"bullets", {jcw_bullets}},
        {"evq", {jcw_evq_census, join_capture_evqt}},
        {"gravd", {join_capture_gravd}},
        {"gravb", {join_capture_gravb}},
        {"viewl", {join_capture_viewl}},
        {"ikv", {join_capture_ikv}},
        {"anis", {join_capture_anis}},
        {"rcnt", {join_capture_rcnt}},
        {"ecos", {join_capture_ecos}},
        {"shpw", {join_capture_shpw}},
        {"trdn", {join_capture_trdn}},
        {"npca", {join_capture_npca}},
        {"code", {join_capture_code}},
        {"engr", {join_capture_engr}},
        {"shgr", {join_capture_shgr}},
        {"bnds", {join_capture_bnds}},
        {"resv", {join_capture_resv}},
        {"sref", {join_capture_sref}},
        {"conn", {join_capture_conn}},
        {"warp", {join_capture_warp}},
        {"fobj", {join_capture_fobj}},
        {"pmod", {join_capture_pmod}},
        {"need", {join_capture_need}},
        {"acct", {join_capture_acct}},
        {"door", {join_capture_door}},
        {"dkey", {join_capture_dkey}},
        {"defr", {join_capture_defr}},
        {"bclk", {join_capture_bclk}},
        {"hwcf", {join_capture_hwcf}},
        {"dron", {join_capture_dron}},
        {"refp", {join_capture_refp}},
        {"spwn", {join_capture_spwn}},
        {"pend", {join_capture_pend}},
        {"viewp", {join_capture_viewp}},
        {"viewm", {join_capture_viewm}},
        {"shoot", {join_capture_shoot}},
        {"spec", {join_capture_spec}},
        {"navc", {join_capture_navc}},
        {"ldc", {join_capture_ldc}},
        {"nmesh", {join_capture_nmesh}},
        {"noct", {join_capture_noct}},
        {"turt", {join_capture_turt}},
        {"smov", {join_capture_smov}},
        {"bayf", {join_capture_bayf, join_capture_plans}},
};
#define JCW_TASKS (sizeof(jcw_tasks) / sizeof(jcw_tasks[0]))
/* in Rust: session/join/join_world/state.rs */
/* native_gate_join_capture_threads: the most worker threads, at most half the processors; 0: all on the main
 * thread */
static unsigned jcw_pool_want = JCW_POOL_MAX;
static unsigned jcw_pool_n;
static HANDLE jcw_go[JCW_POOL_MAX], jcw_done;
static volatile LONG jcw_next, jcw_out;
static join_tables *jcw_t;
static uint64_t jcw_task_us[JCW_TASKS];
/* in Rust: session/join/join_world/capture/pool.rs */
static void jcw_drain(void) {
    LARGE_INTEGER f;
    QueryPerformanceFrequency(&f);
    for (;;) {
        const LONG k = InterlockedIncrement(&jcw_next) - 1;
        if (k < 0 || (size_t)k >= JCW_TASKS) {
            return;
        }
        LARGE_INTEGER a, b;
        QueryPerformanceCounter(&a);
        for (unsigned i = 0; i < JCW_CHAIN && jcw_tasks[k].f[i]; i++) {
            jcw_tasks[k].f[i](jcw_t);
        }
        QueryPerformanceCounter(&b);
        jcw_task_us[k] = f.QuadPart ? (uint64_t)((b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart) : 0;
    }
}
static DWORD WINAPI jcw_thread(void *arg) {
    HANDLE go = arg;
    for (;;) {
        if (WaitForSingleObject(go, INFINITE) != WAIT_OBJECT_0) {
            return 0;
        }
        jcw_drain();
        if (!InterlockedDecrement(&jcw_out)) {
            SetEvent(jcw_done);
        }
    }
}
static void jcw_pool_make(void) {
    if (jcw_pool_n || !jcw_pool_want) {
        return;
    }
    SYSTEM_INFO si;
    GetSystemInfo(&si);
    unsigned n = si.dwNumberOfProcessors / 2u;
    if (n > jcw_pool_want) {
        n = jcw_pool_want;
    }
    if (n > JCW_POOL_MAX) {
        n = JCW_POOL_MAX;
    }
    if (!jcw_done) {
        jcw_done = CreateEventW(NULL, FALSE, FALSE, NULL);
    }
    if (!jcw_done) {
        return;
    }
    for (unsigned i = 0; i < n; i++) {
        HANDLE go = CreateEventW(NULL, FALSE, FALSE, NULL);
        HANDLE h = go ? CreateThread(NULL, 4u << 20, jcw_thread, go, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL)
                      : NULL;
        if (!h) {
            if (go) {
#ifndef JW_PLANT_R2CLOSE
                CloseHandle(go);
#endif
            }
            break;
        }
        CloseHandle(h);
        jcw_go[jcw_pool_n++] = go;
#ifdef JW_PLANT_R2PUBLISH
        jcw_go[jcw_pool_n - 1u] = NULL;
#endif
    }
}
/* Wake the pool on the sections; the caller walks the objects meanwhile and then calls jcw_finish. */
static void jcw_start(join_tables *t) {
    jcw_t = t;
    memset(jcw_task_us, 0, sizeof(jcw_task_us));
#ifdef JW_PLANT_WKTASK
    InterlockedExchange(&jcw_next, 1);
#else
    InterlockedExchange(&jcw_next, 0);
#endif
    jcw_pool_make();
    InterlockedExchange(&jcw_out, (LONG)jcw_pool_n);
    if (jcw_pool_n) {
        ResetEvent(jcw_done);
    }
    for (unsigned i = 0; i < jcw_pool_n; i++) {
        SetEvent(jcw_go[i]);
    }
}
/* The main thread takes what is left, then waits until every worker is back. */
static void jcw_finish(void) {
    jcw_drain();
    if (jcw_pool_n) {
        WaitForSingleObject(jcw_done, INFINITE);
    }
    JCW_MARK(workers); /* the main thread's own share and its wait */
    for (size_t k = 0; k < JCW_TASKS && jcw_n < JCW_MAX; k++) {
#ifdef JW_PLANT_WKMARK
        jcw_name[jcw_n] = jcw_tasks[0].name;
#else
        jcw_name[jcw_n] = jcw_tasks[k].name;
#endif
        jcw_us[jcw_n++] = jcw_task_us[k];
    }
}

/* ---- join_capture_world: the saver's capture ---- */

/* Own snap's scoped capture (session/own_snap/own_snap.h): the walk, its sorts and PATH only. The 16 per-object
 * sections it hashes and cuts all come from the walk; the pool's sections, the main thread's GRAV / JOBE / ZREF /
 * VIEWK and KEYS stay empty. Set and cleared around one capture by own snap only. */
static int join_world_walk_only;
/* As above, no PATH either: a client's index hashes the 16 per-object sections only. */
static int join_world_skip_path;

/* The world side table at the stop of step T: the walk and the main thread's sections, the other sections on
 * the pool beside them, then the sorts that wait for the workers. 0: a fault (join_note). */
static int join_capture_world(join_tables *t, double now) {
    jcw_begin();
    jcw_now = now;
    join_cap.bullet_fault = 0;
    join_cap.bullet_blocks = 0;
    join_cap.bullet_live = 0;
    join_cap.bullet_unkeyed = 0;
    const int walk_only = join_world_walk_only;
    if (!walk_only) {
        jcw_start(t);
    }
    const int walked = join_capture_objects(t, now);
    if (walked && !walk_only) { /* the main thread's sections */
        join_capture_grav(t);
        JCW_MARK(grav); /* version 11 */
        join_capture_jobe(t);
        JCW_MARK(jobe); /* version 12 */
        join_capture_zref(t);
        JCW_MARK(zref); /* version 13: the zone reference table */
        join_capture_viewk(t);
        JCW_MARK(viewk); /* version 13 */
    }
#ifdef JW_PLANT_WKFINISH
    if (walked && !walk_only) {
        jcw_finish();
    }
#else
    if (!walk_only) {
        jcw_finish(); /* always when started: the workers write into t */
    }
#endif
    if (!walked) {
        return 0;
    }
    if (t->npcsv > 1) {
        /* version 13: the PlayerControllers' solvers */
        qsort(t->pcsv, t->npcsv, sizeof(*t->pcsv), join_solver_cmp);
    }
    for (uint32_t i = 1; i < t->npcsv; i++) {
        if (t->pcsv[i].portable == t->pcsv[i - 1].portable) {
            return join_note("pcsv_duplicate,id=%llx", (unsigned long long)t->pcsv[i].portable);
        }
    }
    join_sort_omgs(t); /* version 13: OMGS, taken in the FLIGHT walk */
    join_watch_session(t, t->gate.tick); /* diagnostic (native_gate_join_watch) */
    if (t->nsplm) {
        qsort(t->splm, t->nsplm, sizeof(*t->splm), join_splm_cmp); /* version 12 */
    }
    if (t->nsplme) {
        qsort(t->splme, t->nsplme, sizeof(*t->splme), join_splme_cmp);
    }
    if (t->nsplmseg) {
        qsort(t->splmseg, t->nsplmseg, sizeof(*t->splmseg), join_splmseg_cmp);
    }
    if (t->nbullet) {
        qsort(t->bullet, t->nbullet, sizeof(*t->bullet), join_bullet_cmp);
    }
    for (uint32_t i = 0; i < t->nbullet; i++) {
        t->bullet[i].index =
                i && t->bullet[i].zone == t->bullet[i - 1].zone ? t->bullet[i - 1].index + 1u : 0u;
#ifdef JW_PLANT_WKBULLET
        t->bullet[i].index = i;
#endif
    }
    {
        int ok = walk_only || join_capture_keys(t);
        JCW_MARK(keys);
        ok = ok && (join_world_skip_path || join_capture_path(t));
        JCW_MARK(path);
        return ok;
    }
}
#endif

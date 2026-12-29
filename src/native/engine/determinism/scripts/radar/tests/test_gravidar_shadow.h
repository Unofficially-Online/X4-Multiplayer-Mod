/* Gravidar 'shadow' (determinism/scripts/radar/gravidar_shadow.h). Synthetic: stand-in units and lookup; a window's readers see every unit as
 * at the window's opening whether the writer copied it first or not; a replaced unit stays the ID's unit through its pin;
 * the two stubs run (the read stub's jump, the create stub's call and displaced store, from a caller with the maker's
 * registers); many readers beside a writer, every window. No X4 code runs. Native image: the refresh, the contacts copy
 * and the maker's create path as the module reads them, its pins, and the two patches and their restore on a mapped copy. */
typedef struct {
    _Alignas(16) unsigned char b[0xc0];
    uint64_t ids[8];
} test_gsh_unit_t;
static void *test_gsh_tree[16];
static volatile LONG test_gsh_original_calls;
static void *test_gsh_lookup(void *worker, uint64_t id) {
    (void)worker;
    InterlockedIncrement(&test_gsh_original_calls);
    return id < 16 ? test_gsh_tree[id] : NULL;
}
static void test_gsh_unit(test_gsh_unit_t *u, void *vt, uint64_t id, double time, unsigned count,
                          uint64_t first) {
    memset(u, 0, sizeof(*u));
    memcpy(u->b, &vt, 8);
    memcpy(u->b + 8, &id, 8);
    InitializeCriticalSection((CRITICAL_SECTION *)(u->b + 0x18));
    for (unsigned i = 0; i < count; i++) {
        u->ids[i] = first + i;
    }
    const uint64_t *begin = u->ids, *end = u->ids + count;
    memcpy(u->b + 0x68, &begin, 8);
    memcpy(u->b + 0x70, &end, 8);
    memcpy(u->b + 0x78, &end, 8);
    const double times[3] = {time, time, time};
    memcpy(u->b + 0xa8, times, 24);
}
/* What slot 7 does to a unit (under its lock), after the copy on write. */
static void test_gsh_write(test_gsh_unit_t *u, double time, unsigned count, uint64_t first) {
    gshadow_cow(u);
    EnterCriticalSection((CRITICAL_SECTION *)(u->b + 0x18));
    for (unsigned i = 0; i < count; i++) {
        u->ids[i] = first + i;
    }
    const uint64_t *end = u->ids + count;
    memcpy(u->b + 0x70, &end, 8);
    memcpy(u->b + 0xa8, &time, 8);
    LeaveCriticalSection((CRITICAL_SECTION *)(u->b + 0x18));
}
/* The refresh's view of a lookup's result: NULL, the unit itself (passive), or a stand-in with (time, count, first). */
static int test_gsh_sees(const unsigned char *got, void *vt, uint64_t id, double time, unsigned count,
                         uint64_t first) {
    void *v;
    uint64_t i;
    double t;
    const uint64_t *begin, *end;
    memcpy(&v, got, 8);
    memcpy(&i, got + 8, 8);
    memcpy(&t, got + 0xa8, 8);
    memcpy(&begin, got + 0x68, 8);
    memcpy(&end, got + 0x70, 8);
    if (v != vt || i != id || t != time || (size_t)(end - begin) != count) {
        return 0;
    }
    for (unsigned k = 0; k < count; k++) {
        if (begin[k] != first + k) {
            return 0;
        }
    }
    /* the refresh takes the stand-in's lock */
    EnterCriticalSection((CRITICAL_SECTION *)(got + 0x18));
    LeaveCriticalSection((CRITICAL_SECTION *)(got + 0x18));
    return 1;
}
#define TEST_GSH_STRESS_UNITS 12u
static struct {
    test_gsh_unit_t stress[TEST_GSH_STRESS_UNITS];
    double expect_time[TEST_GSH_STRESS_UNITS];
    uint64_t expect_first[TEST_GSH_STRESS_UNITS];
    volatile LONG stop, bad, reads;
    void *stress_vt;
} test_gsh_fixture;
static DWORD WINAPI test_gsh_reader(void *arg) {
    unsigned k = (unsigned)(uintptr_t)arg;
    while (!InterlockedCompareExchange(&test_gsh_fixture.stop, 0, 0)) {
        k = (k * 1103515245u + 12345u);
        const unsigned u = (k >> 8) % TEST_GSH_STRESS_UNITS;
        const unsigned char *got = gshadow_lookup(NULL, u + 1);
        if (!got || !test_gsh_sees(got, test_gsh_fixture.stress_vt, u + 1, test_gsh_fixture.expect_time[u], 3,
                                   test_gsh_fixture.expect_first[u])) {
            InterlockedIncrement(&test_gsh_fixture.bad);
        }
        InterlockedIncrement(&test_gsh_fixture.reads);
    }
    return 0;
}
static DWORD WINAPI test_gsh_writer(void *arg) {
    const unsigned window = (unsigned)(uintptr_t)arg;
    for (unsigned pass = 0; pass < 4; pass++) {
        for (unsigned u = 0; u < TEST_GSH_STRESS_UNITS; u++) {
            const double time = test_gsh_fixture.expect_time[u] + 1.0 + pass;
            test_gsh_write(&test_gsh_fixture.stress[u], time, 3,
                           1000u * (window + 1) + 100u * pass + 10u * u);
            SwitchToThread();
            if (u == TEST_GSH_STRESS_UNITS - 1) {
                Sleep(1);
            }
        }
    }
    return 0;
}
typedef unsigned (*test_gsh_caller_fn)(void *node, void *worker, void *object);
/* X4MP_V4_RADAR: whoever waits for the radar's pass at the lookup may hold the ID's bucket lock, which that pass takes.
 * After the wait it is held as often as before, by the same thread, and one that was free stays free. */
static DWORD WINAPI test_gsh_takes(void *lock) {
    if (!TryEnterCriticalSection((CRITICAL_SECTION *)lock)) {
        return 0;
    }
    LeaveCriticalSection((CRITICAL_SECTION *)lock);
    return 1;
}
static int test_gsh_free_for_others(CRITICAL_SECTION *lock) {
    DWORD taken = 0;
    HANDLE other = CreateThread(NULL, 0, test_gsh_takes, lock, 0, NULL);
    assert(other && WaitForSingleObject(other, 5000) == WAIT_OBJECT_0 && GetExitCodeThread(other, &taken));
    CloseHandle(other);
    return taken == 1;
}
static void test_gsh_beside_wait(void) {
    static _Alignas(16) unsigned char worker[0x88 + 0x100 * 0x28];
    const uint64_t id = 0x1234f7; /* bucket 0xf7 */
    CRITICAL_SECTION *bucket = (CRITICAL_SECTION *)(worker + 0x88 + 0xf7 * 0x28);
    InitializeCriticalSection(bucket);
    for (LONG held = 0; held < 4; held++) {
        for (LONG i = 0; i < held; i++) {
            EnterCriticalSection(bucket);
        }
        gshadow_beside_wait(worker, id);
        assert(test_gsh_free_for_others(bucket) == (held == 0));
        assert(bucket->RecursionCount == held);
        for (LONG i = 0; i < held; i++) {
            LeaveCriticalSection(bucket);
        }
        assert(test_gsh_free_for_others(bucket));
    }
    DeleteCriticalSection(bucket);
    puts("Gravidar shadow: the bucket lock of a lookup that waits for the radar verified");
}
/* X4MP_V4_RADAR: what a script gets for an ID in an open window (the table is the caller's): an active unit's copy, a
 * passive one's stand-in, never the unit itself, both with the unit's own factor; none as none. X4's registry is asked
 * under the ID's bucket lock only, and the lock is free behind it. */
static CRITICAL_SECTION *test_gsh_id_lock;
static void *test_gsh_lookup_locked(void *worker, uint64_t id) {
    assert(test_gsh_id_lock->OwningThread == (HANDLE)(uintptr_t)GetCurrentThreadId());
    return test_gsh_lookup(worker, id);
}
static const unsigned char *test_gsh_beside_answer(void *worker, uint64_t id) {
    test_gsh_id_lock = gshadow_id_lock(worker, id);
    InitializeCriticalSection(test_gsh_id_lock);
    const unsigned char *got = gshadow_beside_copy(worker, id);
    assert(test_gsh_free_for_others(test_gsh_id_lock));
    DeleteCriticalSection(test_gsh_id_lock);
    return got;
}
static float test_gsh_factor(const unsigned char *unit) {
    float factor;
    memcpy(&factor, unit + 0x44, 4);
    return factor;
}
static void test_gsh_beside_copy(test_gsh_unit_t *active, test_gsh_unit_t *passive) {
    static _Alignas(16) unsigned char worker[0x88 + 0x100 * 0x28];
    test_gsh_unit_t *const units[2] = {active, passive};
    const float factors[2] = {0.5f, 0.25f};
    gshadow_original = gshadow_entry_next = test_gsh_lookup_locked;
    gshadow_window_open();
    for (unsigned i = 0; i < 2; i++) {
        const uint32_t retired = 1, whole = 0;
        uint64_t id, got_id;
        memcpy(&id, units[i]->b + 8, 8);
        memcpy(units[i]->b + 0x44, &factors[i], 4);
        const unsigned char *got = test_gsh_beside_answer(worker, id);
        memcpy(&got_id, got + 8, 8);
        assert(got != units[i]->b && !memcmp(got, units[i]->b, 8) && got_id == id);
        assert(test_gsh_factor(got) == gshadow_beside_factor(units[i]->b));
        const size_t vectors = 0x18; /* as many contacts as the unit */
        uint64_t mine[3], its[3];
        memcpy(mine, got + 0x68, vectors);
        memcpy(its, units[i]->b + 0x68, vectors);
        assert(mine[1] - mine[0] == its[1] - its[0]);
        /* one the radar's pass will replace answers as the new one does, before that too */
        memcpy(units[i]->b + 0x5c, &retired, 4);
        assert(test_gsh_factor(test_gsh_beside_answer(worker, id)) == 1.0f);
        memcpy(units[i]->b + 0x5c, &whole, 4);
    }
    assert(!test_gsh_beside_answer(worker, 5));
    gshadow_window_close();
    gshadow_original = gshadow_entry_next = test_gsh_lookup;
    puts("Gravidar shadow: a script's copy under the ID's lock verified");
}

static void test_gravidar_shadow(void) {
    test_gsh_beside_wait();
    const LONG64 saved_failures = gravidar_failures;
    void *const vt = X4P(GSHADOW_ACTIVE_VT), *const passive_vt = X4P(0x2c67660);
    gshadow_table = VirtualAlloc(NULL, GSHADOW_BUCKETS * sizeof(gshadow_bucket), MEM_RESERVE | MEM_COMMIT,
                                 PAGE_READWRITE);
    assert(gshadow_table);
    gshadow_original = test_gsh_lookup;
    gshadow_active_vt = vt;
    gshadow_installed = 1; /* the table only: no site is patched here */
    static test_gsh_unit_t a, b, c, d, e;
    test_gsh_unit(&a, vt, 1, 10.0, 2, 100);
    test_gsh_unit(&b, vt, 2, 20.0, 1, 200);
    test_gsh_unit(&c, passive_vt, 3, 0.0, 0, 0);
    test_gsh_unit(&d, vt, 4, 40.0, 3, 400);
    test_gsh_unit(&e, passive_vt, 4, 0.0, 0, 0);
    memset(test_gsh_tree, 0, sizeof(test_gsh_tree));
    test_gsh_tree[1] = &a;
    test_gsh_tree[2] = &b;
    test_gsh_tree[3] = &c;
    test_gsh_tree[4] = &d;
    /* Outside a window: X4's lookup, nothing copied. */
    assert(gshadow_lookup(NULL, 1) == &a && test_gsh_original_calls == 1);
    gshadow_cow(&a);
    assert(!gshadow_cows && !gshadow_cors);
    gshadow_window_open();
    assert(gshadow_open && gshadow_windows == 1);
    /* Copy on read, then the pass writes the unit: the refresh still sees the copy. */
    const unsigned char *s = gshadow_lookup(NULL, 1);
    assert(s && s != (void *)&a && test_gsh_sees(s, vt, 1, 10.0, 2, 100) && gshadow_cors == 1);
    test_gsh_write(&a, 11.0, 1, 102);
    assert(!gshadow_cows); /* already copied */
    assert(gshadow_lookup(NULL, 1) == s && test_gsh_sees(s, vt, 1, 10.0, 2, 100) && gshadow_cors == 1);
    /* Copy on write first, then the read. */
    test_gsh_write(&b, 21.0, 2, 201);
    assert(gshadow_cows == 1);
    s = gshadow_lookup(NULL, 2);
    assert(test_gsh_sees(s, vt, 2, 20.0, 1, 200) && gshadow_cors == 1);
    /* A passive unit is returned as it is; a missing one is NULL. */
    assert(gshadow_lookup(NULL, 3) == &c && !gshadow_lookup(NULL, 5));
    /* Copy on replace: the node's active unit pinned before the gather puts a passive one there, then retired. */
    {
        uint64_t object[2] = {0, 4};
        gshadow_replacing(&d, NULL, object);
        gshadow_replacing(&c, NULL, object);
        gshadow_replacing(NULL, NULL, object);
    }
    assert(gshadow_replaced == 1 && gshadow_pins == 1);
    test_gsh_tree[4] = &e;
    {
        EnterCriticalSection((CRITICAL_SECTION *)(d.b + 0x18));
        const double retired = -1.0;
        memcpy(d.b + 0xa8, &retired, 8);
        memcpy(d.b + 0x70, d.b + 0x68, 8);
        LeaveCriticalSection((CRITICAL_SECTION *)(d.b + 0x18));
    }
    const LONG calls = test_gsh_original_calls;
    /* The pinned unit is not read again (X4 may free it): its vtable spoiled for the lookup. */
    void *dvt;
    memcpy(&dvt, d.b, 8);
    memset(d.b, 0xdd, 8);
    s = gshadow_lookup(NULL, 4);
    assert(test_gsh_sees(s, vt, 4, 40.0, 3, 400) &&
           test_gsh_original_calls == calls); /* the pin, not the node */
    memcpy(d.b, &dvt, 8);
    char status[2048];
    assert(gshadow_status(status, sizeof(status)) && strstr(status, " shadow=1 windows=1 ") &&
           strstr(status, "cors=1 cows=1 replaced=1 pins=1 "));
    assert(strstr(status, "max_entries=4 max_ids=6 "));
    /* Closed: X4's lookup again; the next window copies what the units hold then. */
    gshadow_window_close();
    assert(!gshadow_open && !gshadow_active);
    assert(gshadow_lookup(NULL, 1) == &a && gshadow_lookup(NULL, 4) == &e);
    gshadow_window_open();
    s = gshadow_lookup(NULL, 1);
    assert(test_gsh_sees(s, vt, 1, 11.0, 1, 102));
    assert(gshadow_lookup(NULL, 4) == &e); /* last window's pin is gone */
    s = gshadow_lookup(NULL, 2);
    assert(test_gsh_sees(s, vt, 2, 21.0, 2, 201));
    /* A damaged contacts vector: no copy, the gate stops (gravidar_failures), the lookup gives X4's unit. */
    {
        const uint64_t *bad = a.ids + 1, *good = a.ids;
        test_gsh_write(&b, 22.0, 2, 203);
        static test_gsh_unit_t f;
        test_gsh_unit(&f, vt, 6, 60.0, 2, 600);
        memcpy(f.b + 0x70, &good, 8);
        memcpy(f.b + 0x68, &bad, 8);
        test_gsh_tree[6] = &f;
        assert(gshadow_lookup(NULL, 6) == &f && gshadow_failures == 1 &&
               gravidar_failures == saved_failures + 1);
        test_gsh_tree[6] = NULL;
        DeleteCriticalSection((CRITICAL_SECTION *)(f.b + 0x18));
    }
    gshadow_window_close();
    /* The census: inside a window a lookup through the entry by another caller counts (foreign; active when it found an
     * active unit), the Gravidar thread's own (its TLS slot 0) does not; outside a window nothing. */
    gshadow_entry_next = test_gsh_lookup;
    test_gsh_tree[1] = &a;
    assert(gshadow_entry_hook(NULL, 1) == &a && !gshadow_entry_calls);
    gshadow_window_open();
    assert(gshadow_entry_hook(NULL, 1) == &a && gshadow_entry_calls == 1 && gshadow_foreign == 1 &&
           gshadow_foreign_active == 1);
    assert(gshadow_entry_hook(NULL, 3) == &c && gshadow_foreign == 2 &&
           gshadow_foreign_active == 1); /* passive */
    {
        void **slots = (void **)__readgsqword(0x58);
        if (slots && slots[0]) {
            gshadow_gthread = slots[0];
            assert(gshadow_entry_hook(NULL, 1) == &a && gshadow_own == 1 && gshadow_foreign == 2);
            gshadow_gthread = NULL;
        }
    }
    gshadow_window_close();
    {
        LONG64 calls = 0, active = 0;
        for (unsigned i = 0; i < GSHADOW_CENSUS; i++) {
            calls += gshadow_census[i].calls;
            active += gshadow_census[i].active;
        }
        assert(calls == 2 && active == 1);
    } /* by caller and thread class: the two calls sites may or may not share a key */
    assert(gshadow_status(status, sizeof(status)) &&
           strstr(status, " foreign=2 foreign_active=1 census_full=0 ") && strstr(status, " callers=") &&
           !strstr(status, " callers=-"));
    test_gsh_beside_copy(&a, &c);
    /* The verify (after the Gravidar join): a copy on read only whose unit is unchanged is verified; one written after the
     * window's close (marked) is left out; one changed by a writer the hooks miss is counted, with its ID. */
    {
        gshadow_window_open();
        static test_gsh_unit_t v, w;
        test_gsh_unit(&v, vt, 8, 80.0, 2, 800);
        test_gsh_unit(&w, vt, 9, 90.0, 1, 900);
        test_gsh_tree[8] = &v;
        test_gsh_tree[9] = &w;
        s = gshadow_lookup(NULL, 8);
        assert(test_gsh_sees(s, vt, 8, 80.0, 2, 800));
        s = gshadow_lookup(NULL, 9);
        assert(test_gsh_sees(s, vt, 9, 90.0, 1, 900));
        gshadow_window_close();
        test_gsh_write(&w, 91.0, 1, 901); /* the pass after the close */
        const uint64_t windows = gshadow_windows;
        gshadow_windows = GSHADOW_VERIFY_EVERY;
        gshadow_verify((void *)1);
        assert(gshadow_verifies == 1 && gshadow_verified == 1 && !gshadow_missed && !gshadow_verify_gone);
        {
            const double t = 81.0;
            EnterCriticalSection((CRITICAL_SECTION *)(v.b + 0x18));
            memcpy(v.b + 0xa8, &t, 8);
            LeaveCriticalSection((CRITICAL_SECTION *)(v.b + 0x18));
        }
        gshadow_verify((void *)1);
        assert(gshadow_verifies == 2 && gshadow_verified == 2 && gshadow_missed == 1 &&
               gshadow_missed_id == 8);
        test_gsh_tree[8] = NULL;
        gshadow_verify((void *)1);
        assert(gshadow_verify_gone == 1 && gshadow_missed == 1); /* no longer the ID's unit */
        gshadow_windows = windows + 1;
        gshadow_verify((void *)1);
        assert(gshadow_verifies == 3); /* not every window */
        gshadow_windows = windows;
        test_gsh_tree[9] = NULL;
        DeleteCriticalSection((CRITICAL_SECTION *)(v.b + 0x18));
        DeleteCriticalSection((CRITICAL_SECTION *)(w.b + 0x18));
    }
    /* The stubs: the lookup's jump and the create path's call, with the maker's registers (rsi node, r13 worker, r14 object). */
    {
        unsigned char *page = VirtualAlloc(NULL, GSHADOW_PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        assert(page);
        memset(page, 0xcc, GSHADOW_PAGE);
        gshadow_code(page);
        static const unsigned char caller[] = {
                0x56, 0x41, 0x55, 0x41, 0x56, 0x48, 0x83, 0xec, 0x30, 0x48, 0x89, 0xce, 0x49,
                0x89, 0xd5, 0x4d, 0x89, 0xc6, 0xc7, 0x44, 0x24, 0x20, 0,    0,    0,    0,
                0x48, 0xb8, 0,    0,    0,    0,    0,    0,    0,    0,    0xff, 0xd0, 0x8b,
                0x44, 0x24, 0x20, 0x48, 0x83, 0xc4, 0x30, 0x41, 0x5e, 0x41, 0x5d, 0x5e, 0xc3};
        memcpy(page + 0x200, caller, sizeof(caller));
        const void *stub = page + GSHADOW_CREATE_STUB;
        memcpy(page + 0x200 + 28, &stub, 8);
        DWORD old;
        assert(VirtualProtect(page, GSHADOW_PAGE, PAGE_EXECUTE_READ, &old));
        FlushInstructionCache(GetCurrentProcess(), page, GSHADOW_PAGE);
        static test_gsh_unit_t g, h;
        test_gsh_unit(&g, vt, 7, 70.0, 2, 700);
        test_gsh_unit(&h, passive_vt, 7, 0.0, 0, 0);
        test_gsh_tree[7] = &g;
        unsigned char node[0x30];
        memset(node, 0, sizeof(node));
        void *held = &g;
        memcpy(node + 0x28, &held, 8);
        uint64_t object[2] = {0, 7};
        gshadow_window_open();
        /* the entry's jump (the census) and the trampoline's bytes (X4's first instruction, then on at +5) */
        const LONG64 entries = gshadow_entry_calls;
        assert(((gshadow_lookup_fn)(void *)(page + GSHADOW_ENTRY_STUB))(NULL, 7) == &g &&
               gshadow_entry_calls == entries + 1);
        assert(!memcmp(page + GSHADOW_TRAMPOLINE, gshadow_entry_head, 5) &&
               !memcmp(page + GSHADOW_TRAMPOLINE + 5, "\xff\x25\0\0\0\0", 6));
        const LONG64 replaced = gshadow_replaced;
        assert(((test_gsh_caller_fn)(void *)(page + 0x200))(node, (void *)0x1234, object) == 0x10 &&
               gshadow_replaced == replaced + 1);
        test_gsh_tree[7] = &h;
        s = ((gshadow_lookup_fn)(void *)(page + GSHADOW_READ_STUB))(NULL, 7);
        assert(test_gsh_sees(s, vt, 7, 70.0, 2, 700));
        gshadow_window_close();
        assert(((gshadow_lookup_fn)(void *)(page + GSHADOW_READ_STUB))(NULL, 7) == &h);
        assert(((test_gsh_caller_fn)(void *)(page + 0x200))(node, (void *)0x1234, object) == 0x10 &&
               gshadow_replaced == replaced + 1); /* closed: no copy */
        test_gsh_tree[7] = NULL;
        VirtualFree(page, 0, MEM_RELEASE);
    }
    /* Readers beside a writer, window after window: every read is the unit as at the window's opening. */
    test_gsh_fixture.stress_vt = vt;
    memset(test_gsh_tree, 0, sizeof(test_gsh_tree));
    for (unsigned u = 0; u < TEST_GSH_STRESS_UNITS; u++) {
        test_gsh_unit(&test_gsh_fixture.stress[u], vt, u + 1, 1.0 + u, 3, 10u * u);
        test_gsh_tree[u + 1] = &test_gsh_fixture.stress[u];
        test_gsh_fixture.expect_time[u] = 1.0 + u;
        test_gsh_fixture.expect_first[u] = 10u * u;
    }
    for (unsigned window = 0; window < 40; window++) {
        gshadow_window_open();
        test_gsh_fixture.stop = 0;
        HANDLE readers[4], writer;
        for (unsigned r = 0; r < 4; r++) {
            readers[r] =
                    CreateThread(NULL, 0, test_gsh_reader, (void *)(uintptr_t)(r * 7919u + window), 0, NULL);
            assert(readers[r]);
        }
        writer = CreateThread(NULL, 0, test_gsh_writer, (void *)(uintptr_t)window, 0, NULL);
        assert(writer);
        assert(WaitForSingleObject(writer, 120000) == WAIT_OBJECT_0);
        CloseHandle(writer);
        InterlockedExchange(&test_gsh_fixture.stop, 1);
        for (unsigned r = 0; r < 4; r++) {
            assert(WaitForSingleObject(readers[r], 120000) == WAIT_OBJECT_0);
            CloseHandle(readers[r]);
        }
        gshadow_window_close();
        for (unsigned u = 0; u < TEST_GSH_STRESS_UNITS; u++) {
            double t;
            memcpy(&t, test_gsh_fixture.stress[u].b + 0xa8, 8);
            test_gsh_fixture.expect_time[u] = t;
            test_gsh_fixture.expect_first[u] = test_gsh_fixture.stress[u].ids[0];
        }
    }
    assert(!test_gsh_fixture.bad && test_gsh_fixture.reads > 1000);
    for (unsigned u = 0; u < TEST_GSH_STRESS_UNITS; u++) {
        DeleteCriticalSection((CRITICAL_SECTION *)(test_gsh_fixture.stress[u].b + 0x18));
    }
    test_gsh_unit_t *const units[] = {&a, &b, &c, &d, &e};
    for (unsigned i = 0; i < sizeof(units) / sizeof(*units); i++) {
        DeleteCriticalSection((CRITICAL_SECTION *)(units[i]->b + 0x18));
    }
    gravidar_failures = saved_failures;
    gshadow_installed = 0;
    gshadow_original = gshadow_entry_next = NULL;
    gshadow_active_vt = NULL;
    gshadow_windows = gshadow_max_entries = gshadow_max_ids = 0;
    gshadow_lookups = gshadow_shadowed = gshadow_cors = gshadow_cows = gshadow_replaced = gshadow_pins =
            gshadow_failures = 0;
    gshadow_entry_calls = gshadow_own = gshadow_foreign = gshadow_foreign_active = gshadow_census_full = 0;
    memset((void *)gshadow_census, 0, sizeof(gshadow_census));
    gshadow_verifies = gshadow_verified = gshadow_missed = gshadow_missed_id = gshadow_verify_us =
            gshadow_verify_gone = 0;
    gshadow_marking = 0;
    printf("gravidar shadow copies/pins/stubs/stress tests PASS (%ld reads)\n", (long)test_gsh_fixture.reads);
}
/* The image: what the copies stand on, the pins, the patches and their restore. */
static void test_gravidar_shadow_native_image(const char *path) {
    unsigned char *const m = test_pmath_map(path), *const saved_image = image;
    image = m;
    /* The refresh: the bucket lock (rbx), the lookup (rcx worker, rdx id), slot 2 on the result, the unit's lock, its time, the
     * contacts copy; a missing and a passive unit both go to 0xeb03c6, which leaves the bucket lock. */
    assert(!memcmp(X4P(0xeaf84b), "\x48\x8b\xcb\xff\x15", 5) &&
           !memcmp(X4P(0xeaf855), "\x48\x8b\xd6\x48\x8b\xcf\xe8", 7));
    int32_t rel;
    memcpy(&rel, X4P(GSHADOW_READ_SITE) + 1, 4);
    assert(X4REL(GSHADOW_READ_SITE + 5, rel) == GSHADOW_LOOKUP);
    assert(!memcmp(X4P(0xeaf860), "\x48\x8b\xf0\x48\x85\xc0\x0f\x84", 8) &&
           !memcmp(X4P(0xeaf86c), "\x48\x8b\x10\x48\x8b\xc8\xff\x52\x10\x84\xc0\x0f\x84", 13));
    memcpy(&rel, X4P(0xeaf868), 4);
    assert(X4REL(0xeaf86c, rel) == 0xeb03c6);
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    memcpy(&rel,X4P(0xeaf879),4);assert(X4REL(0xeaf87d,rel)==0xeb03c6);
    assert(!memcmp(X4P(0xeaf87d),"\x48\x8d\x7e\x18",4) && !memcmp(X4P(0xeaf892),"\xf2\x0f\x10\x8e\xa8\x00\x00\x00",8));
    assert(!memcmp(X4P(0xeaf8c4),"\x48\x8b\xce\xe8",4));memcpy(&rel,X4P(0xeaf8c8),4);assert(X4REL(0xeaf8cc,rel)==0x10ac970);
    assert(!memcmp(X4P(0xeb03c6),"\x48\x8b\xcb\xff\x15",5));
    /* The contacts copy: the unit's +0x70 and +0x68. */
    // clang-format on
    assert(!memcmp(X4P(0x10ac993), "\x48\x8b\x71\x70\x48\x8b\xd6\x48\x2b", 9));
    /* The maker: the node's unit (rsi+0x28), none or retired (+0x5c) -> the create path, which stores the new unit in the node. */
    assert(!memcmp(X4P(GSHADOW_CREATE_SITE), gshadow_create_original, 8));
    assert(!memcmp(X4P(0x10b2b71), "\x48\x8b\x46\x28\x48\x85\xc0\x74", 8) &&
           X4P(0x10b2b79)[0] == 0x19); /* je create */
    assert(!memcmp(X4P(0x10b2b7a), "\x8b\x40\x5c", 3) &&
           !memcmp(X4P(0x10b2b88), "\x75\x09", 2)); /* jne create */
    assert(!memcmp(X4P(0x10b2bc3), "\x49\x8b\x46\x08", 4) &&
           !memcmp(X4P(0x10b2c75), "\x49\x8d\x8d\xb0\x69\x00\x00", 7));
    assert(!memcmp(X4P(0x10b2c99), "\x4c\x89\x7e\x28", 4));
    /* Pins and the active unit's slot 2. */
    assert(gshadow_sites_state() == 0 && gshadow_pinned() && gshadow_vtable_ok());
    const unsigned tampers[] = {0xeaf660, 0xeaf660 + 3670, 0x10ac970, 0x10b2dc0, 0x10b2aa0, 0x10abc70};
    for (unsigned i = 0; i < sizeof(tampers) / sizeof(*tampers); i++) {
        X4P(tampers[i])[0] ^= 1;
        assert(!gshadow_pinned());
        X4P(tampers[i])[0] ^= 1;
    }
    assert(gshadow_pinned());
    /* Install on the mapped copy: both sites ours, the pins still read X4's bytes through the view, then put back. */
    const int saved_active = stats.active, saved_unit = gravidar_unit_installed;
    const uint64_t saved_issued = stats.issued;
    const DWORD saved_ui = ui_thread;
    stats.active = 1;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    gravidar_unit_installed = 1;
    assert(gshadow_install() && gshadow_installed && gshadow_sites_state() == 1 && gshadow_owned() &&
           gshadow_pinned());
    memcpy(&rel, X4P(GSHADOW_READ_SITE) + 1, 4);
    assert(X4P(GSHADOW_READ_SITE) + 5 + rel == gshadow_page + GSHADOW_READ_STUB);
    assert(X4P(GSHADOW_CREATE_SITE)[0] == 0xe8 && !memcmp(X4P(GSHADOW_CREATE_SITE) + 5, "\x0f\x1f\x00", 3));
    /* the lookup's entry: jmp to the census stub; the refresh and the census run X4's lookup through the trampoline */
    assert(X4P(GSHADOW_LOOKUP)[0] == 0xe9);
    memcpy(&rel, X4P(GSHADOW_LOOKUP) + 1, 4);
    assert(X4P(GSHADOW_LOOKUP) + 5 + rel == gshadow_page + GSHADOW_ENTRY_STUB);
    assert((void *)gshadow_original == (void *)(gshadow_page + GSHADOW_TRAMPOLINE) &&
           (void *)gshadow_entry_next == (void *)(gshadow_page + GSHADOW_TRAMPOLINE));
    {
        unsigned char *back = NULL;
        memcpy(&back, gshadow_page + GSHADOW_TRAMPOLINE + 11, 8);
        assert(back == X4P(GSHADOW_LOOKUP) + 5 &&
               !memcmp(gshadow_page + GSHADOW_TRAMPOLINE, gshadow_entry_head, 5));
    }
    {
        unsigned char view[8];
        assert(read_local(X4P(GSHADOW_LOOKUP), view, 8) && !memcmp(view, gshadow_entry_head, 5));
    }
    memcpy(&rel, X4P(GSHADOW_CREATE_SITE) + 1, 4);
    assert(X4P(GSHADOW_CREATE_SITE) + 5 + rel == gshadow_page + GSHADOW_CREATE_STUB);
    {
        unsigned char view[16];
        assert(read_local(X4P(GSHADOW_CREATE_SITE) - 4, view, 16) &&
               !memcmp(view + 4, gshadow_create_original, 8));
    }
    assert(gshadow_install()); /* the identical re-arm after a loading-UI reload */
    gshadow_restore();
    assert(!gshadow_installed && gshadow_restored && gshadow_sites_state() == 0 && gshadow_pinned());
    unwind_page_free(gshadow_page, GSHADOW_PAGE);
    VirtualFree(gshadow_page, 0, MEM_RELEASE);
    gshadow_page = NULL;
    gshadow_unwind_added = 0;
    gshadow_restored = 0;
    gshadow_stage = "off";
    gshadow_original = gshadow_entry_next = NULL;
    gshadow_active_vt = NULL;
    gshadow_gthread = NULL;
    stats.active = saved_active;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    gravidar_unit_installed = saved_unit;
    image = saved_image;
    VirtualFree(m, 0, MEM_RELEASE);
    puts("Gravidar shadow refresh reads, contacts copy, maker create path, pins, patches and restore verified");
}

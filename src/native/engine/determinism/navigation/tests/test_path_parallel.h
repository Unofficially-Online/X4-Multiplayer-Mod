/* Pathing agents in parallel (determinism/navigation/path_parallel.h): the recording through the travel
 * module's QueueJob hook, the pass run from RunPass's barrier wait by the pathing thread and helper threads
 * (real threads), against the inline mode computed here one agent after another: an agent stand-in that reads
 * its formation leader's flag and writes its own (an order dependence inside a formation), draws on the
 * thread's word when it has no portable key, and appends an event. Every helper count and schedule must give
 * the inline mode's flags, words, cheap flags, cursors and command queue. Also the actor keys off, the inline
 * fallback, a batch changed during the pass, late helpers and tokens; the native image part checks the pins,
 * the wait site and the patch view on X4.exe's bytes (read-only copy). No X4 code runs. */
#define TEST_PPAR_BATCHES 6u
#define TEST_PPAR_AGENTS 9u
typedef struct {
    unsigned char sentinel[0x18], batch[0x20];
    test_pd_ship ships[TEST_PPAR_AGENTS];
    unsigned members;
} test_ppar_batch;
static test_ppar_batch *test_ppar_b;
static unsigned char test_ppar_formations[3][0x80];
static unsigned char *test_ppar_fmembers[3][8];
static int test_ppar_unmapped[TEST_PPAR_BATCHES][TEST_PPAR_AGENTS];
static volatile LONG test_ppar_concurrent, test_ppar_peak, test_ppar_calls;
static _Thread_local unsigned char test_ppar_tls_block[0x400];
static unsigned char *test_ppar_tls(void) {
    return test_ppar_tls_block;
}
static uint64_t test_ppar_entry_word[TEST_PPAR_BATCHES][TEST_PPAR_AGENTS];
static unsigned char test_ppar_seen_cheap[TEST_PPAR_BATCHES][TEST_PPAR_AGENTS];
static int test_ppar_plain; /* the actor keys off: every agent carries the batch word */
static uint64_t test_ppar_step(uint64_t w) {
    w = w * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    return (w >> 30) | (w << 34);
}
static void test_ppar_where(const unsigned char *agent, unsigned *b, unsigned *i) {
    for (unsigned x = 0; x < TEST_PPAR_BATCHES; x++) {
        for (unsigned y = 0; y < test_ppar_b[x].members; y++) {
            if (test_ppar_b[x].ships[y].agent == agent) {
                *b = x;
                *i = y;
                return;
            }
        }
    }
    assert(!"unknown agent");
}
static int test_ppar_carries(unsigned b, unsigned i) {
    return test_ppar_plain || test_ppar_unmapped[b][i];
}
static uint64_t test_ppar_identity(const unsigned char *agent) {
    unsigned b, i;
    test_ppar_where(agent, &b, &i);
    return test_ppar_unmapped[b][i] ? 0 : 0x70000 + b * 16 + i;
}
/* The agent stand-in. Its flag (+0xf7b) becomes a function of its own and its leader's flag (the
 * leader's own update rewrites the leader's: the inline order decides what a wingman sees); an agent
 * carrying the word draws twice on it. */
static void test_ppar_update(unsigned char *agent, void *list_raw, unsigned char cheap, uint64_t *word) {
    unsigned b, i;
    test_ppar_where(agent, &b, &i);
    unsigned char *f = *(unsigned char **)(agent + PPAR_FORMATION), leader_flag = 0;
    if (f) {
        unsigned char **begin = *(unsigned char ***)(f + PPAR_F_MEMBERS);
        if (begin[0] != agent) {
            leader_flag = begin[0][0xf7b];
        }
    }
    agent[0xf7b] = (unsigned char)(agent[0xf7b] * 7u + leader_flag * 3u + 1u + cheap);
    if (test_ppar_carries(b, i)) {
        *word = test_ppar_step(test_ppar_step(*word));
        agent[0xf7b] ^= (unsigned char)*word;
    }
    ppar_list *l = (ppar_list *)list_raw;
    ppar_node *n = calloc(1, sizeof(*n));
    assert(n);
    uint64_t v = ((uint64_t)(b + 1) << 16) | i;
    memcpy(n->value, &v, 8);
    ppar_node *end = l->head;
    n->next = end;
    n->prev = end->prev;
    end->prev->next = n;
    end->prev = n;
    ++l->size;
}
static void test_ppar_agent(void *agent, void *list, float dt, double time, unsigned char cheap) {
    assert(dt == 1.0f / 30.0f && time == 123.5);
    LONG now = InterlockedIncrement(&test_ppar_concurrent);
    InterlockedIncrement(&test_ppar_calls);
    for (LONG peak = test_ppar_peak;
         now > peak && InterlockedCompareExchange(&test_ppar_peak, now, peak) != peak;
         peak = test_ppar_peak) {
    }
    unsigned char *tls = test_ppar_tls_block;
    uint64_t time0, previous, word;
    uint32_t view;
    memcpy(&time0, tls + 0x300, 8);
    memcpy(&previous, tls + 0x328, 8);
    memcpy(&view, tls + 0x314, 4);
    memcpy(&word, tls + 0x318, 8);
    assert(!time0 && !previous && !view);
    unsigned b, i;
    test_ppar_where(agent, &b, &i);
    test_ppar_entry_word[b][i] = word;
    test_ppar_seen_cheap[b][i] = cheap;
    test_ppar_update(agent, list, cheap, &word);
    memcpy(tls + 0x318, &word, 8);
    for (volatile unsigned spin = 0; spin < 3000u * (i % 3 + 1); spin++) {
    }
    if (!(i & 3)) {
        Sleep(0);
    }
    InterlockedDecrement(&test_ppar_concurrent);
}
/* An agent update that takes a member out of batch 4's count (a batch changed during the pass). */
static void test_ppar_agent_changing(void *agent, void *list, float dt, double time, unsigned char cheap) {
    test_ppar_agent(agent, list, dt, time, cheap);
    if (agent == test_ppar_b[4].ships[2].agent) {
        *(uint64_t *)(test_ppar_b[4].batch + 8) = test_ppar_b[4].members - 1;
    }
}
/* The inline fallback's UpdateBatch stand-in: one event per batch, its tail's barrier count. */
static void test_ppar_update_batch(void *m, void *list, void *inner, unsigned char kind) {
    (void)kind;
    unsigned b = 0;
    while (test_ppar_b[b].batch + 8 != inner) {
        ++b;
    }
    ppar_list *l = list;
    ppar_node *n = calloc(1, sizeof(*n));
    assert(n);
    uint64_t v = b;
    memcpy(n->value, &v, 8);
    ppar_node *end = l->head;
    n->next = end;
    n->prev = end->prev;
    end->prev->next = n;
    end->prev = n;
    ++l->size;
    LONG *jobs = (LONG *)((unsigned char *)m + PPAR_M_JOBS);
    if (*jobs && !--*jobs) {
        ReleaseSemaphore(*(HANDLE *)((unsigned char *)m + PPAR_M_BARRIER), 1, NULL);
    }
}
/* QueueJob's stand-in: copies the payload as X4 does and runs X4's thunk's part (fn(arg))
 * on a new thread, now or later. */
typedef struct {
    unsigned char payload[PPAR_PAYLOAD];
} test_ppar_job;
static HANDLE test_ppar_threads[64];
static unsigned test_ppar_thread_count;
static test_ppar_job *test_ppar_held[64];
static unsigned test_ppar_held_count;
static int test_ppar_hold, test_ppar_refuse;
static DWORD WINAPI test_ppar_thread(void *arg) {
    test_ppar_job *j = arg;
    void *fn_arg = *(void **)j->payload;
    void (*fn)(void *) = *(void (**)(void *))(j->payload + 8);
    uint64_t cleanup;
    memcpy(&cleanup, j->payload + 0x20, 8);
    assert(!cleanup);
    fn(fn_arg);
    free(j);
    return 0;
}
static int test_ppar_queue(void *mgr, void *cb, void *payload, unsigned cat, unsigned prio) {
    (void)mgr;
    assert(cb == X4P(TRAVEL_JOB_THUNK) && cat == 1 && !prio);
    if (test_ppar_refuse) {
        return -1;
    }
    test_ppar_job *j = malloc(sizeof(*j));
    assert(j);
    memcpy(j->payload, payload, PPAR_PAYLOAD);
    if (test_ppar_hold) {
        test_ppar_held[test_ppar_held_count++] = j;
        return 0;
    }
    assert(test_ppar_thread_count < 64);
    HANDLE h = CreateThread(NULL, 0, test_ppar_thread, j, 0, NULL);
    assert(h);
    test_ppar_threads[test_ppar_thread_count++] = h;
    return 0;
}
static void test_ppar_join_threads(void) {
    for (unsigned i = 0; i < test_ppar_thread_count; i++) {
        assert(WaitForSingleObject(test_ppar_threads[i], 10000) == WAIT_OBJECT_0);
        CloseHandle(test_ppar_threads[i]);
    }
    test_ppar_thread_count = 0;
}
static int test_ppar_noop_queue(void *mgr, void *cb, void *payload, unsigned cat, unsigned prio) {
    (void)mgr;
    (void)cb;
    (void)payload;
    (void)cat;
    (void)prio;
    assert(!"forwarded");
    return 7;
}
/* The world as a pass leaves it: flags, cursors, the words and cheap flags the agents
 * saw, the queue's values (freed). */
typedef struct {
    unsigned char flags[TEST_PPAR_BATCHES][TEST_PPAR_AGENTS];
    unsigned char *cursor[TEST_PPAR_BATCHES];
    uint64_t words[TEST_PPAR_BATCHES][TEST_PPAR_AGENTS];
    unsigned char cheap[TEST_PPAR_BATCHES][TEST_PPAR_AGENTS];
    uint64_t queue[64];
    unsigned queued;
} test_ppar_world;
static void test_ppar_reset(void) {
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        for (unsigned i = 0; i < test_ppar_b[b].members; i++) {
            test_ppar_b[b].ships[i].agent[0xf7b] = (unsigned char)(b * 5 + i);
        }
        *(unsigned char **)(test_ppar_b[b].batch + 0x18) =
                test_ppar_b[b].ships[1 % test_ppar_b[b].members].node; /* the cursor past the first */
    }
    memset(test_ppar_entry_word, 0, sizeof(test_ppar_entry_word));
    memset(test_ppar_seen_cheap, 0xff, sizeof(test_ppar_seen_cheap));
}
static void test_ppar_take(test_ppar_world *w) {
    memset(w, 0, sizeof(*w));
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        for (unsigned i = 0; i < test_ppar_b[b].members; i++) {
            w->flags[b][i] = test_ppar_b[b].ships[i].agent[0xf7b];
        }
        w->cursor[b] = *(unsigned char **)(test_ppar_b[b].batch + 0x18);
    }
    memcpy(w->words, test_ppar_entry_word, sizeof(w->words));
    memcpy(w->cheap, test_ppar_seen_cheap, sizeof(w->cheap));
    ppar_list *queue = (ppar_list *)(X4P(PPAR_CMDQ));
    for (ppar_node *p = queue->head->next; p != queue->head;) {
        assert(p->next->prev == p);
        ppar_node *next = p->next;
        assert(w->queued < 64);
        memcpy(&w->queue[w->queued++], p->value, 8);
        free(p);
        p = next;
    }
    assert(w->queued == queue->size);
    queue->head->next = queue->head->prev = queue->head;
    queue->size = 0;
}
static int test_ppar_same(const test_ppar_world *a, const test_ppar_world *b) {
    if (memcmp(a->flags, b->flags, sizeof(a->flags)) || memcmp(a->cursor, b->cursor, sizeof(a->cursor)) ||
        memcmp(a->cheap, b->cheap, sizeof(a->cheap)) || a->queued != b->queued ||
        memcmp(a->queue, b->queue, sizeof(uint64_t) * a->queued)) {
        return 0;
    }
    for (unsigned x = 0; x < TEST_PPAR_BATCHES; x++) {
        for (unsigned y = 0; y < test_ppar_b[x].members; y++) {
            if (test_ppar_carries(x, y) && a->words[x][y] != b->words[x][y]) {
                return 0; /* the batch word, carried */
            }
        }
    }
    return 1;
}
/* The inline mode, here: batches in order, each from its cursor, the count rule, the batch word carried by unkeyed agents. */
static void test_ppar_inline(uint64_t tick, unsigned n_full) {
    ppar_list *queue = (ppar_list *)(X4P(PPAR_CMDQ));
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        test_ppar_batch *t = &test_ppar_b[b];
        unsigned char kind = t->batch[0], *sentinel = t->sentinel,
                      *node = *(unsigned char **)(t->batch + 0x18);
        uint64_t word = lockstep_seed(TRAVEL_DOMAIN, tick, b + 1, 0, 0, 0);
        unsigned char cheap = 0, *cursor = NULL;
        static ppar_node head;
        head.next = head.prev = &head;
        ppar_list list = {&head, 0};
        for (unsigned i = 0; i < t->members; i++) {
            if (node == sentinel) {
                node = *(unsigned char **)(sentinel + 8);
            }
            unsigned char *agent = *(unsigned char **)(node + 0x10);
            unsigned x, y;
            test_ppar_where(agent, &x, &y);
            test_ppar_entry_word[x][y] = word;
            test_ppar_seen_cheap[x][y] = cheap;
            uint64_t scratch = word;
            test_ppar_update(agent, &list, cheap, test_ppar_carries(x, y) ? &word : &scratch);
            unsigned char *next = *(unsigned char **)(node + 8);
            if (next == sentinel) {
                next = *(unsigned char **)(sentinel + 8);
            }
            if (!cheap && (kind == 0 || i > PPAR_KIND1_KEPT) && i >= n_full - 1u) {
                cheap = 1;
                cursor = next;
            }
            node = next;
        }
        if (cursor) {
            *(unsigned char **)(t->batch + 0x18) = cursor;
        }
        if (list.size) {
            ppar_node *f = head.next, *l = head.prev, *end = queue->head, *tail = end->prev;
            tail->next = f;
            f->prev = tail;
            l->next = end;
            end->prev = l;
            queue->size += list.size;
        }
    }
}
static void test_ppar_pass(uint64_t tick, unsigned helpers, int order) {
    static unsigned char payload[0x98];
    stats.issued = tick;
    ppar_helpers = helpers;
    ppar_order = order;
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        memset(payload, 0, sizeof(payload));
        *(unsigned char **)payload = test_ppar_b[b].batch;
        unsigned char *const thunk = X4P(TRAVEL_JOB_THUNK);
        unsigned char *const body = X4P(TRAVEL_BATCH_JOB);
        memcpy(payload + 8, &body, sizeof(body));
        assert(travel_queue_impl(test_ppar_noop_queue, thunk, body, test_ppar_tls_block, NULL, thunk, payload,
                                 1, 0) == 0);
    }
    assert(ppar_pass_open && ppar_count == TEST_PPAR_BATCHES &&
           !test_ppar_calls); /* recorded only: nothing ran */
    unsigned char *manager = *(unsigned char **)(X4P(PPAR_MANAGER));
    *(LONG *)(manager + PPAR_M_JOBS) = (LONG)TEST_PPAR_BATCHES;
    HANDLE barrier = CreateSemaphoreW(NULL, 0, 1, NULL);
    assert(barrier);
    *(HANDLE *)(manager + PPAR_M_BARRIER) = barrier;
    unsigned char *tls = test_ppar_tls_block;
    const uint64_t time = 0x4010000000000000ULL, rng = 0x55aa55aa12345678ULL;
    const uint32_t view = 1;
    memcpy(tls + 0x300, &time, 8);
    memcpy(tls + 0x328, &time, 8);
    memcpy(tls + 0x314, &view, 4);
    memcpy(tls + 0x318, &rng, 8);
    assert(ppar_wait(barrier, 1000) == WAIT_OBJECT_0); /* released by the pass's tails */
    CloseHandle(barrier);
    assert(!*(LONG *)(manager + PPAR_M_JOBS));
    assert(!memcmp(tls + 0x300, &time, 8) && !memcmp(tls + 0x328, &time, 8) &&
           !memcmp(tls + 0x314, &view, 4) && !memcmp(tls + 0x318, &rng, 8));
    assert(!ppar_pass_open && !ppar_count && !*(LONG *)(X4P(PPAR_READERS)));
}
/* determinism/navigation/path_pass.h on the same world: RunPass's walks in the pass's stages. The stand-in for X4's 0xe8f020 counts its agent
 * (+0xf58, once a pass, before any update), checks the thread's game time and posts an event for every fifth agent; the
 * agents' updates must find every agent visited, and lengthen a path vector of their formation's leader, which the counts
 * of the last stage must see. The world must be the inline mode's, the events ahead of it in ascending runtime ID, the
 * counts every agent's, the lock free; a step the module cannot take goes to RunPass (a stand-in) with nothing updated. */
static volatile LONG tpass_synced;
static unsigned tpass_runpass, tpass_assigned, tpass_cleared;
static int tpass_kind_three(void *model) {
    (void)model;
    return 3;
}
static int tpass_kind_one(void *model) {
    (void)model;
    return 1;
}
static void tpass_sync(void *agent, void *list_raw) {
    unsigned b, i;
    test_ppar_where(agent, &b, &i);
    double time;
    memcpy(&time, test_ppar_tls_block + 0x300, 8);
    assert(time == 123.5);
    ++((unsigned char *)agent)[0xf58];
    InterlockedIncrement(&tpass_synced);
    if ((b * 16 + i) % 5) {
        return;
    }
    ppar_list *l = list_raw;
    ppar_node *n = calloc(1, sizeof(*n));
    assert(n);
    const uint64_t v = 0xe000000ull | (b << 4) | i;
    memcpy(n->value, &v, 8);
    ppar_node *end = l->head;
    n->next = end;
    n->prev = end->prev;
    end->prev->next = n;
    end->prev = n;
    ++l->size;
}
static void tpass_agent(void *agent, void *list, float dt, double time, unsigned char cheap) {
    assert(tpass_synced == 34 &&
           ((unsigned char *)agent)[0xf58] == 1); /* every agent visited before the first update */
    test_ppar_agent(agent, list, dt, time, cheap);
    unsigned char *f = *(unsigned char **)((unsigned char *)agent + PPAR_FORMATION);
    if (f) {
        unsigned char *leader = (*(unsigned char ***)(f + PPAR_F_MEMBERS))[0];
        *(int64_t *)(leader + 0x6b0) += 0x90;
    } /* one thread per formation */
}
static void tpass_runpass_stub(void *manager) {
    unsigned char *l = (unsigned char *)manager + PPASS_M_LOCK;
    assert(!*(LONG *)l && !((CRITICAL_SECTION *)(l + 8))->RecursionCount); /* nothing held */
    ++tpass_runpass;
}
static void tpass_assign(void *manager, void *agent) {
    (void)manager;
    assert(agent == (void *)0x1234);
    ++tpass_assigned;
}
static void tpass_clear(void *list) {
    unsigned char *s = *(unsigned char **)((unsigned char *)list + 8);
    *(unsigned char **)(s + 8) = s;
    *(uint64_t *)list = 0;
    ++tpass_cleared;
}
static void test_path_pass(unsigned char *manager, const test_ppar_world *reference) {
    static unsigned char contiguous[TEST_PPAR_BATCHES][0x20], sentinel[0x18], node[0x18], models[2][8];
    static void *vt[2][16];
    vt[0][15] = (void *)tpass_kind_three;
    vt[1][15] = (void *)tpass_kind_one;
    void *v = vt[0];
    memcpy(models[0], &v, 8);
    v = vt[1];
    memcpy(models[1], &v, 8);
    unsigned char *lock = manager + PPASS_M_LOCK;
    static uint32_t bank = 1;
    HANDLE event = CreateEventW(NULL, TRUE, FALSE, NULL), lists = CreateEventW(NULL, FALSE, FALSE, NULL),
           prior_lists = ppar_lists_event;
    assert(event && lists);
    *(LONG *)lock = 0;
    InitializeCriticalSection((CRITICAL_SECTION *)(lock + 8));
    *(HANDLE *)(lock + 0x30) = event;
    ppar_lists_event = lists;
    *(uint64_t *)(manager + PPASS_M_MAP + 0x28) = 34;
    *(unsigned char **)(manager + PPASS_M_NEW + 8) = sentinel;
    *(unsigned char **)(sentinel + 8) = sentinel;
    *(unsigned char **)(manager + 0x180) = contiguous[0];
    *(unsigned char **)(manager + 0x188) = contiguous[3];
    *(unsigned char **)(manager + 0x198) = contiguous[3];
    *(unsigned char **)(manager + 0x1a0) = contiguous[0] + sizeof(contiguous);
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        for (unsigned i = 0; i < test_ppar_b[b].members; i++) {
            *(unsigned char **)(test_ppar_b[b].ships[i].agent + PPASS_MODEL) = b >= 3  ? models[0]
                                                                               : i & 1 ? models[1]
                                                                                       : NULL;
        }
    }
    ppass_agent_override = tpass_sync;
    ppass_runpass_override = tpass_runpass_stub;
    ppass_assign_override = tpass_assign;
    ppass_clear_override = tpass_clear;
    ppass_bank_override = &bank;
    ppar_agent_override = tpass_agent;
    ppass_mode = 1;
    ppar_order = PPAR_ORDER_SIZE;
    const int prior_boot = boot_mode;
    boot_mode = 1;
    static const unsigned helpers[] = {0, 3, 7, 15};
    for (unsigned r = 0; r < sizeof(helpers) / sizeof(*helpers) + 4; r++) {
        const unsigned how =
                r < 4 ? 0
                      : r - 3; /* 1: an agent in the wrong sort of batch; 2: a map of another size; 3: the tempzone slot; 4: late helpers */
        ppar_key_chunk = r & 1 ? 3u : PPAR_KEY_CHUNK;
        test_ppar_reset();
        ppar_helpers = r < 4 ? helpers[r] : 4;
        stats.issued = 40;
        tpass_synced = 0;
        test_ppar_calls = 0;
        tpass_runpass = tpass_assigned = tpass_cleared = 0;
        ResetEvent(lists);
        for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
            memcpy(contiguous[b], test_ppar_b[b].batch, 0x20);
            for (unsigned i = 0; i < test_ppar_b[b].members; i++) {
                unsigned char *agent = test_ppar_b[b].ships[i].agent;
                agent[0xf58] = 0;
                memset(agent + 0x6a8, 0, 0x28);
                *(int64_t *)(agent + 0x6b0) = 0x90 * (b + 1);
                *(int64_t *)(agent + 0x6c8) = 0x90 * i;
                memset(agent + 0xb90, 0xee, 8);
                memset(agent + 0xb90 + 0x1a0, 0xee, 8);
            }
        }
        if (r == 1) {
            void *new_agent = (void *)0x1234;
            *(uint64_t *)(manager + PPASS_M_NEW) = 1;
            memcpy(node + 0x10, &new_agent, 8);
            *(unsigned char **)(node + 8) = sentinel;
            *(unsigned char **)(sentinel + 8) = node;
        }
        if (how == 1) {
            *(unsigned char **)(test_ppar_b[4].ships[2].agent + PPASS_MODEL) = models[1];
        }
        if (how == 2) {
            *(uint64_t *)(manager + PPASS_M_MAP + 0x28) = 35;
        }
        *(LONG *)(X4P(PPASS_SLOT)) = 1;
        *(int64_t *)(X4P(PPASS_SLOT_ZONE)) =
                how == 3
                        ? 0x77
                        : 0; /* parked (determinism/navigation/tempzone_order.h: every pass), or a zone waits */
        if (how == 4) {
            test_ppar_hold = 1;
            test_ppar_held_count = 0;
        }
        const uint64_t own = ppass_own, moved = ppass_moved, sizes = ppass_sizes, slot = ppass_slot,
                       walk = ppass_walk;
        const uint64_t time = 0x4010000000000000ULL;
        memcpy(test_ppar_tls_block + 0x300, &time, 8);
        ppass_run(manager);
        if (how == 4) {
            test_ppar_hold = 0;
            for (unsigned i = 0; i < test_ppar_held_count; i++) {
                HANDLE h = CreateThread(NULL, 0, test_ppar_thread, test_ppar_held[i], 0, NULL);
                assert(h);
                test_ppar_threads[test_ppar_thread_count++] = h;
            }
            assert(test_ppar_held_count == 4);
            test_ppar_held_count = 0;
        }
        test_ppar_join_threads();
        assert(!memcmp(test_ppar_tls_block + 0x300, &time, 8) && !ppass_manager && !ppar_failures &&
               !*(LONG *)lock);
        assert(!((CRITICAL_SECTION *)(lock + 8))->RecursionCount);
        for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
            memcpy(test_ppar_b[b].batch, contiguous[b], 0x20);
        }
        test_ppar_world w;
        test_ppar_take(&w);
        unsigned posted = 0;
        uint64_t last = 0;
        while (posted < w.queued && w.queue[posted] >= 0xe000000ull) {
            assert(w.queue[posted] > last);
            last = w.queue[posted++];
        } /* ascending runtime ID = b, i */
        const int ran = how == 0 || how == 4;
        assert(posted == (how == 2 || how == 3 ? 0u : 5u));
        if (ran) {
            memmove(w.queue, w.queue + posted, sizeof(uint64_t) * (w.queued - posted));
            w.queued -= posted;
            assert(test_ppar_same(&w, &reference[0]) && test_ppar_calls == 34 && !tpass_runpass &&
                   ppass_own == own + 1);
            assert(WaitForSingleObject(lists, 0) == WAIT_OBJECT_0 && tpass_assigned == (r == 1) &&
                   tpass_cleared == (r == 1));
            for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
                for (unsigned i = 0; i < test_ppar_b[b].members; i++) {
                    const unsigned char *agent = test_ppar_b[b].ships[i].agent;
                    uint64_t count, other;
                    memcpy(&count, agent + 0xb90 + 0x1a0, 8);
                    memcpy(&other, agent + 0xb90, 8);
                    assert(count == ppass_count_of(agent) && count >= b + 1 + i &&
                           other == 0xeeeeeeeeeeeeeeeeULL); /* the write bank's alone */
                }
            }
            uint64_t led;
            memcpy(&led, test_ppar_fmembers[0][0] + 0xb90 + 0x1a0, 8);
            assert(led == (3 + 1) + 2 + 4); /* four members each lengthened it */
        } else {
            assert(tpass_runpass == 1 && !test_ppar_calls && w.queued == posted && ppass_own == own &&
                   WaitForSingleObject(lists, 0) != WAIT_OBJECT_0);
            assert(ppass_moved == moved + (how == 1) && ppass_sizes == sizes + (how == 2) &&
                   ppass_slot == slot + (how == 3) && ppass_walk == walk);
        }
        *(unsigned char **)(test_ppar_b[4].ships[2].agent + PPASS_MODEL) = models[0];
        *(uint64_t *)(manager + PPASS_M_MAP + 0x28) = 34;
        *(LONG *)(X4P(PPASS_SLOT)) = 0;
        *(int64_t *)(X4P(PPASS_SLOT_ZONE)) = 0;
        for (unsigned i = 0; i <= PPAR_TOKENS; i++) {
            assert(!ppar_tokens[i].refs);
        }
    }
    stats.active = 0;
    const uint64_t outside = ppass_outside;
    tpass_runpass = 0;
    ppass_run(manager);
    assert(tpass_runpass == 1 && ppass_outside == outside + 1);
    stats.active = 1;
    char status[1024];
    assert(ppass_status(status, sizeof(status)) && strstr(status, "mode=own ") &&
           strstr(status, " moved=1 ") && strstr(status, " failures=0"));
    assert(!ppass_arm(3) && !ppass_arm(1) && !ppass_installed);
    ppar_key_chunk = PPAR_KEY_CHUNK;
    ppar_agent_override = test_ppar_agent;
    ppass_mode = 0;
    boot_mode = prior_boot;
    ppass_agent_override = NULL;
    ppass_runpass_override = NULL;
    ppass_assign_override = NULL;
    ppass_clear_override = NULL;
    ppass_bank_override = NULL;
    ppass_own = ppass_moved = ppass_sizes = ppass_slot = ppass_walk = ppass_outside = ppass_events_sum =
            ppass_new = 0;
    ppass_stage = "idle";
    DeleteCriticalSection((CRITICAL_SECTION *)(lock + 8));
    CloseHandle(event);
    CloseHandle(lists);
    ppar_lists_event = prior_lists;
    test_ppar_reset();
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        for (unsigned i = 0; i < test_ppar_b[b].members; i++) {
            *(unsigned char **)(test_ppar_b[b].ships[i].agent + PPASS_MODEL) = NULL;
        }
    }
    printf("path pass: RunPass's walks in the stages, events, counts, lock, the steps left to RunPass, late helpers PASS\n");
}
/* Two agents compete for the same slot. Only task order may decide which one takes it.
 * The agent's position byte stands in for the move made by the winning follower. */
enum {
    TDOCK_MOVED = 0xf60
};
/* The synthetic agents contain unaligned pointers in the same fields as the live model. */
static void tdock_set_pointer(unsigned char *object, unsigned at, unsigned char *value) {
    memcpy(object + at, &value, sizeof(value));
}
static void tdock_set_class(unsigned char *object, uint32_t table) {
    tdock_set_pointer(object, 0, X4P(table));
}
static struct {
    volatile LONG slot;
    unsigned char *ship[2], *model[2], *beh[2], *outside /* it lies in no dock */;
} tdock;
extern uint32_t x4leavers_set(uint32_t mode); /* X4MP_UNDOCK_LAST: path_parallel/leavers.rs */
static void tdock_agent(void *agent, void *list, float dt, double time, unsigned char cheap) {
    test_ppar_agent(agent, list, dt, time, cheap);
    if (agent == tdock.ship[0] || agent == tdock.ship[1]) {
        ((unsigned char *)agent)[TDOCK_MOVED] = InterlockedCompareExchange(&tdock.slot, 1, 0) == 0;
    }
}
/* The first pass: the update makes the behaviour (the follower, from the waypoint) and its step takes the
 * slot. */
static void tdock_fresh_agent(void *agent, void *list, float dt, double time, unsigned char cheap) {
    test_ppar_agent(agent, list, dt, time, cheap);
    for (unsigned s = 0; s < 2; s++) {
        if (agent == tdock.ship[s]) {
            assert(!*(unsigned char **)(tdock.model[s] + PDOCK_ACTIVE));
            tdock_set_pointer(tdock.model[s], PDOCK_ACTIVE, tdock.beh[s]);
            ((unsigned char *)agent)[TDOCK_MOVED] = InterlockedCompareExchange(&tdock.slot, 1, 0) == 0;
        }
    }
}
static void tdock_fresh_reset(void) {
    for (unsigned s = 0; s < 2; s++) {
        tdock_set_pointer(tdock.model[s], PDOCK_ACTIVE, NULL);
    }
}
static void tdock_run(test_ppar_batch *batches, unsigned cursor, unsigned helpers, int order,
                      const test_ppar_world *reference) {
    test_ppar_reset();
    *(unsigned char **)(batches[4].batch + 0x18) = batches[4].ships[cursor].node;
    tdock.ship[0][TDOCK_MOVED] = tdock.ship[1][TDOCK_MOVED] = UINT8_MAX;
    if (tdock.outside) {
        tdock.outside[TDOCK_MOVED] = 0;
    }
    InterlockedExchange(&tdock.slot, 0);
    test_ppar_calls = 0;
    test_ppar_pass(40, helpers, order);
    test_ppar_join_threads();
    test_ppar_world w;
    test_ppar_take(&w);
    assert(!ppar_failures && !ppar_inline_passes && test_ppar_calls == 34);
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        if (b != 4) {
            assert(!memcmp(w.flags[b], reference->flags[b], sizeof(w.flags[b])));
        }
    }
}
static const struct {
    unsigned helpers;
    int order;
} tdock_runs[] = {
        {0, PPAR_ORDER_REVERSE}, {0, PPAR_ORDER_FORWARD}, {8, PPAR_ORDER_SIZE}, {3, PPAR_ORDER_REVERSE}};

static void test_dock_active(test_ppar_batch *batches, const test_ppar_world *reference) {
    /* Off: nothing flagged. */
    assert(pdock_arm(PDOCK_OFF, 1, 0));
    tdock_run(batches, 1, 0, PPAR_ORDER_REVERSE, reference);
    assert(!pdock_passes && !pdock_flagged);
    assert(!pdock_arm(3, 1, 0));
    /* On: (4,2) first in task order (the cursor at ship 1: 1,2,3,4,5,0), then (4,4) first (the cursor at
     * ship 3: 3,4,5,0,1,2). */
    assert(pdock_arm(PDOCK_ON, 1, 0));
    for (unsigned r = 0; r < sizeof(tdock_runs) / sizeof(*tdock_runs); r++) {
        tdock_run(batches, 1, tdock_runs[r].helpers, tdock_runs[r].order, reference);
        assert(tdock.ship[0][TDOCK_MOVED] == 1 && tdock.ship[1][TDOCK_MOVED] == 0);
        tdock_run(batches, 3, tdock_runs[r].helpers, tdock_runs[r].order, reference);
        assert(tdock.ship[0][TDOCK_MOVED] == 0 && tdock.ship[1][TDOCK_MOVED] == 1);
    }
    assert(pdock_passes == 8 && pdock_flagged == 16 && pdock_merged == 8 && pdock_at_risk == 8 &&
           !pdock_order_differs);
    {
        char row[2048];
        assert(ppar_status(row, sizeof(row)) && strstr(row, " dock=on:8:16:8:8:0:0:0:0:0:0:0 "));
    }
    /* Observe: no merge; the reversed schedule runs (4,4)'s group first: it takes the slot, the pass is
     * counted. Forward: the inline order, nothing counted. */
    assert(pdock_arm(PDOCK_OBSERVE, 40, 40));
    tdock_run(batches, 1, 0, PPAR_ORDER_REVERSE, reference);
    assert(tdock.ship[0][TDOCK_MOVED] == 0 && tdock.ship[1][TDOCK_MOVED] == 1 && pdock_order_differs == 1 &&
           pdock_last_differs == 40 && pdock_merged == 8);
    tdock_run(batches, 1, 0, PPAR_ORDER_FORWARD, reference);
    assert(tdock.ship[0][TDOCK_MOVED] == 1 && tdock.ship[1][TDOCK_MOVED] == 0 && pdock_order_differs == 1 &&
           pdock_at_risk == 10);
    /* The rows of step 40: one per ship and pass, the behaviour's class and fields before and after. */
    {
        char row[400];
        unsigned rows = 0;
        while (pdock_row_next(row, sizeof(row))) {
            assert(strstr(row, "tick=40 ") && strstr(row, " flagged=1 ") &&
                   strstr(row, " before=1:2c4e0b0:") && strstr(row, " after=1:2c4e0b0:"));
            ++rows;
        }
        assert(rows == 4 && pdock_rows == 4 && !pdock_dropped);
    }
    pdock_passes = pdock_flagged = pdock_merged = pdock_at_risk = pdock_order_differs = pdock_last_differs =
            pdock_rows = 0;
}

static void test_dock_requested(test_ppar_batch *batches, const test_ppar_world *reference) {
    /* The first pass. Each ship asks for a behaviour and takes a slot in the same update, before the next
     * pass. The first request is pending. The second follows a waypoint of another type. */
    static unsigned char waypoints[2][2 * PDOCK_WP_SIZE];
    memset(waypoints, 0, sizeof(waypoints));
    *(int32_t *)(waypoints[0] + PDOCK_WP_TYPE) = 0x33; /* UndockPathBehaviour's type */
    *(int32_t *)(waypoints[1] + PDOCK_WP_TYPE) = 0x1;
    *(int32_t *)(waypoints[1] + PDOCK_WP_SIZE + PDOCK_WP_TYPE) = 0xd; /* DockPathBehaviour's, second */
    for (unsigned s = 0; s < 2; s++) {
        const unsigned field = s ? PDOCK_WAYPOINTS : PDOCK_PENDING;
        tdock_set_pointer(tdock.ship[s], field, waypoints[s]);
        tdock_set_pointer(tdock.ship[s], field + 8, waypoints[s] + 2 * PDOCK_WP_SIZE);
        tdock_set_pointer(tdock.model[s], PDOCK_ACTIVE, NULL);
    }
    assert(!pdock_behaviour(tdock.ship[0]) && pdock_asked(tdock.ship[0]) && pdock_asked(tdock.ship[1]) &&
           !pdock_asked(batches[4].ships[0].agent));
    tdock_set_pointer(tdock.ship[1], PDOCK_WAYPOINTS + 8, waypoints[1] + PDOCK_WP_SIZE);
    assert(!pdock_asked(tdock.ship[1])); /* only the first */
    tdock_set_pointer(tdock.ship[1], PDOCK_WAYPOINTS + 8, waypoints[1] + 2 * PDOCK_WP_SIZE);
    ppar_agent_override = tdock_fresh_agent;
    assert(pdock_arm(PDOCK_ON, 1, 0));
    for (unsigned r = 0; r < sizeof(tdock_runs) / sizeof(*tdock_runs); r++) {
        tdock_fresh_reset();
        tdock_run(batches, 1, tdock_runs[r].helpers, tdock_runs[r].order, reference);
        assert(tdock.ship[0][TDOCK_MOVED] == 1 && tdock.ship[1][TDOCK_MOVED] == 0);
        tdock_fresh_reset();
        tdock_run(batches, 3, tdock_runs[r].helpers, tdock_runs[r].order, reference);
        assert(tdock.ship[0][TDOCK_MOVED] == 0 && tdock.ship[1][TDOCK_MOVED] == 1);
    }
    assert(pdock_passes == 8 && pdock_flagged == 16 && pdock_asked_sum == 16 && pdock_merged == 8 &&
           !pdock_order_differs && !pdock_late);
    {
        char row[2048];
        assert(ppar_status(row, sizeof(row)) && strstr(row, " dock=on:8:16:8:8:0:0:0:0:16:0:0 "));
    }
    /* X4MP_UNDOCK_LAST: the first ship lies in a dock and leaves, so it goes behind the group: the slot is the
     * second's in every run, and the group's order check leaves the first out. */
    const uint32_t undock_last = x4leavers_set(2);
    tdock.outside = tdock.ship[1];
    for (unsigned r = 0; r < sizeof(tdock_runs) / sizeof(*tdock_runs); r++) {
        tdock_fresh_reset();
        tdock_run(batches, 1, tdock_runs[r].helpers, tdock_runs[r].order, reference);
        assert(tdock.ship[0][TDOCK_MOVED] == 0 && tdock.ship[1][TDOCK_MOVED] == 1 && !pdock_order_differs);
    }
    tdock.outside = NULL;
    x4leavers_set(undock_last);
    /* Observe: the reversed schedule gives the slot to the second ship, counted. The rule's own check: a
     * waypoint of another type (not asked, not flagged) whose update still makes a dock behaviour is
     * late. */
    assert(pdock_arm(PDOCK_OBSERVE, 1, 0));
    tdock_fresh_reset();
    tdock_run(batches, 1, 0, PPAR_ORDER_REVERSE, reference);
    assert(tdock.ship[0][TDOCK_MOVED] == 0 && tdock.ship[1][TDOCK_MOVED] == 1 && pdock_order_differs == 1 &&
           pdock_last_differs == 40 && !pdock_late);
    *(int32_t *)(waypoints[0] + PDOCK_WP_TYPE) = 0x2;
    tdock_fresh_reset();
    tdock_run(batches, 1, 0, PPAR_ORDER_FORWARD, reference);
    assert(pdock_late == 1 && pdock_late_tick == 40 && pdock_order_differs == 1);
}

static void test_dock_path_group(test_ppar_batch *batches, const test_ppar_world *reference) {
    static unsigned char model[2][0x80], beh[2][0x100];
    tdock.ship[0] = batches[4].ships[2].agent;
    tdock.ship[1] = batches[4].ships[4].agent;
    for (unsigned s = 0; s < 2; s++) {
        memset(model[s], 0, sizeof(model[s]));
        memset(beh[s], 0, sizeof(beh[s]));
        tdock_set_class(model[s], PDOCK_STEER);
        tdock_set_pointer(model[s], PDOCK_ACTIVE, beh[s]);
        tdock_set_class(beh[s], pdock_classes[0]);
        tdock_set_pointer(tdock.ship[s], PDOCK_MODEL, model[s]);
    }
    assert(pdock_behaviour(tdock.ship[0]) == beh[0] && !pdock_behaviour(batches[4].ships[0].agent));
    tdock_set_class(beh[1], 0x2c4e0b8u);
    assert(!pdock_behaviour(tdock.ship[1])); /* another class: not a dock path */
    tdock_set_pointer(model[1], PDOCK_DEFAULT, beh[0]);
    assert(pdock_behaviour(tdock.ship[1]) == beh[0]); /* the default behaviour */
    tdock_set_pointer(model[1], PDOCK_DEFAULT, NULL);
    tdock_set_class(beh[1], pdock_classes[0]);
    ppar_agent_override = tdock_agent;
    for (unsigned s = 0; s < 2; ++s) {
        tdock.model[s] = model[s];
        tdock.beh[s] = beh[s];
    }
    test_dock_active(batches, reference);
    test_dock_requested(batches, reference);
    assert(pdock_arm(PDOCK_OFF, 1, 0));
    for (unsigned s = 0; s < 2; s++) {
        tdock_set_pointer(tdock.ship[s], PDOCK_MODEL, NULL);
        memset(tdock.ship[s] + PDOCK_WAYPOINTS, 0, 16);
        memset(tdock.ship[s] + PDOCK_PENDING, 0, 16);
    }
    tdock.ship[0][TDOCK_MOVED] = tdock.ship[1][TDOCK_MOVED] = 0;
    pdock_passes = pdock_flagged = pdock_merged = pdock_at_risk = pdock_order_differs = pdock_last_differs =
            pdock_rows = pdock_asked_sum = 0;
    pdock_late = pdock_late_tick = 0;
    ppar_agent_override = test_ppar_agent;
}
/* X4MP_PATH_SLEEP: whoever waits long for the others in a pass sleeps meanwhile. The pass is the same, and its
 * waiting threads leave the processors to others; without the switch they turn all the while (the fault itself:
 * a helper that lost its processor got none of theirs). */
#define TSLEEP_MS 400u
#define TSLEEP_HELPERS 4u
extern uint32_t x4psleep_set(uint32_t value); /* path_parallel/sleep.rs */
static struct {
    DWORD pathing;
    volatile LONG taken; /* a helper has its ship */
} tsleep;
static unsigned tsleep_cpu_ms(void) {
    FILETIME made, ended, kernel, user;
    assert(GetProcessTimes(GetCurrentProcess(), &made, &ended, &kernel, &user));
    const uint64_t k = (uint64_t)kernel.dwHighDateTime << 32 | kernel.dwLowDateTime;
    return (unsigned)((k + ((uint64_t)user.dwHighDateTime << 32 | user.dwLowDateTime)) / 10000u);
}
/* The sleeps so far, of the status row. */
static unsigned long long tsleep_slept(void) {
    char row[4096];
    assert(ppar_status(row, sizeof(row)));
    const char *at = strstr(row, " sl_slept=");
    assert(at);
    return strtoull(at + 10, NULL, 10);
}
/* The first ship a helper gets takes long; the pathing thread goes on when a helper has one. */
static void tsleep_agent(void *agent, void *list, float dt, double time, unsigned char cheap) {
    test_ppar_agent(agent, list, dt, time, cheap);
    if (GetCurrentThreadId() == tsleep.pathing) {
        for (unsigned ms = 0; !tsleep.taken && ms < 5000; ms++) {
            Sleep(1);
        }
    } else if (!InterlockedExchange(&tsleep.taken, 1)) {
        Sleep(TSLEEP_MS);
    }
}
/* The processor time of a pass whose pathing thread waits TSLEEP_MS for one helper. */
static unsigned tsleep_pass(const test_ppar_world *reference) {
    test_ppar_world w;
    test_ppar_reset();
    test_ppar_calls = 0;
    tsleep.taken = 0;
    const unsigned before = tsleep_cpu_ms();
    test_ppar_pass(40, TSLEEP_HELPERS, PPAR_ORDER_SIZE);
    const unsigned spent = tsleep_cpu_ms() - before;
    test_ppar_join_threads();
    test_ppar_take(&w);
    assert(tsleep.taken && !ppar_failures && test_ppar_same(&w, reference));
    return spent;
}
static DWORD WINAPI tsleep_helper(void *token) {
    ppar_helper(token);
    return 0;
}
/* The processor time of helpers that wait TSLEEP_MS for a pass's groups. Nobody wakes them: they look themselves. */
static unsigned tsleep_stage(void) {
    ppar_token *t = &ppar_tokens[0];
    HANDLE threads[TSLEEP_HELPERS];
    assert(!t->refs);
    t->refs = (LONG)TSLEEP_HELPERS;
    t->next = t->done = t->total = t->own = t->key_next = t->key_done = t->key_chunks = 0;
    t->phase = PPAR_PHASE_KEYS;
    const unsigned before = tsleep_cpu_ms();
    for (unsigned i = 0; i < TSLEEP_HELPERS; i++) {
        threads[i] = CreateThread(NULL, 0, tsleep_helper, t, 0, NULL);
        assert(threads[i]);
    }
    Sleep(TSLEEP_MS);
    const unsigned spent = tsleep_cpu_ms() - before;
    InterlockedExchange(&t->phase, PPAR_PHASE_GROUPS);
    for (unsigned i = 0; i < TSLEEP_HELPERS; i++) {
        assert(WaitForSingleObject(threads[i], 10000) == WAIT_OBJECT_0);
        CloseHandle(threads[i]);
    }
    assert(!t->refs);
    return spent;
}
static void test_ppar_sleep(const test_ppar_world *reference) {
    const uint32_t before = x4psleep_set(0);
    unsigned pass[2], stage[2];
    tsleep.pathing = GetCurrentThreadId();
    ppar_agent_override = tsleep_agent;
    for (uint32_t on = 0; on < 2; on++) {
        const unsigned long long none = tsleep_slept();
        x4psleep_set(on);
        pass[on] = tsleep_pass(reference);
        const unsigned long long one = tsleep_slept();
        stage[on] = tsleep_stage();
        assert(on ? one > none && tsleep_slept() > one : tsleep_slept() == none);
    }
    printf("path sleep: processor ms of a wait of %u ms, turning | sleeping: the pathing thread %u | %u, %u helpers "
           "%u | %u\n",
           TSLEEP_MS, pass[0], pass[1], TSLEEP_HELPERS, stage[0], stage[1]);
    /* How much the turning ones get depends on what else runs; the sleeping ones need nearly none. */
    assert(pass[1] < TSLEEP_MS / 4 && stage[1] < TSLEEP_MS / 4 && stage[0] > stage[1]);
    x4psleep_set(before);
    ppar_agent_override = test_ppar_agent;
}
/* X4MP_UNDOCK_LAST: a ship that leaves a dock turns the place it shows to all others round in its own update. Who
 * asks for it in the same pass gets the old form, whatever the order and the helpers; without the switch it depends
 * on them. 3 is 2 for a pass without scripts beside it. The three ships of the test: two alone, the third
 * leads a formation. */
#define TUNDOCK 3
static struct {
    unsigned char *ship[TUNDOCK];
    volatile LONG shown, seen, turn;
    LONG at[TUNDOCK];
} tundock;
static void tundock_agent(void *agent, void *list, float dt, double time, unsigned char cheap) {
    for (unsigned s = 0; s < TUNDOCK; s++) {
        if (agent == tundock.ship[s]) {
            tundock.at[s] = InterlockedIncrement(&tundock.turn);
            InterlockedIncrement(&tundock.shown);
        }
    }
    if (tundock.shown && agent != tundock.ship[0] && agent != tundock.ship[1] && agent != tundock.ship[2]) {
        InterlockedIncrement(&tundock.seen);
    }
    test_ppar_agent(agent, list, dt, time, cheap);
}
static void tundock_run(unsigned helpers, int order, test_ppar_world *w) {
    test_ppar_reset();
    tundock.shown = tundock.seen = tundock.turn = 0;
    test_ppar_calls = 0;
    test_ppar_pass(40, helpers, order);
    test_ppar_join_threads();
    test_ppar_take(w);
    assert(!ppar_failures && !ppar_inline_passes && test_ppar_calls == 34 && tundock.turn == TUNDOCK);
}
static void test_undock_last(test_ppar_batch *batches) {
    static const uint64_t lies_in = 0x51;
    const uint32_t before = x4leavers_set(2), keyed = ppar_keyed;
    tundock.ship[0] = batches[5].ships[2].agent;
    tundock.ship[1] = batches[4].ships[2].agent;
    tundock.ship[2] = batches[4].ships[1].agent;
    for (unsigned s = 0; s < TUNDOCK; s++) {
        /* A way that waits, or one it has: nothing here looks into it. */
        const unsigned field = s == 1 ? PDOCK_WAYPOINTS : PDOCK_PENDING;
        memcpy(tundock.ship[s] + TDOCK_MOVED, &lies_in, sizeof(lies_in));
        tdock_set_pointer(tundock.ship[s], field, tundock.ship[s]);
        tdock_set_pointer(tundock.ship[s], field + 8, tundock.ship[s] + PDOCK_WP_SIZE);
    }
    ppar_agent_override = tundock_agent;
    for (unsigned k = 0; k < 4; k++) {
        test_ppar_world first, w;
        ppar_keyed = k & 1u ? 3u : 0u;
        x4leavers_set(k < 2 ? 2 : 3);
        for (unsigned r = 0; r < sizeof(tdock_runs) / sizeof(*tdock_runs); r++) {
            tundock_run(tdock_runs[r].helpers, tdock_runs[r].order, r ? &w : &first);
            assert(!tundock.seen && (!r || test_ppar_same(&w, &first)));
            assert(tundock.at[2] == 1 && tundock.at[1] == 2 && tundock.at[0] == 3); /* by key, or by place */
        }
    }
    {
        char row[4096];
        assert(ppar_status(row, sizeof(row)) && strstr(row, " ul_mode=3 ul_ships=") &&
               strstr(row, " ul_most=3 ") &&
               strstr(row, " ul_full=0 ul_alone=0 ul_beside=0 ul_late=0 "));
    }
    /* Off, on one thread: by the order of the groups the others see it (the fault itself). */
    x4leavers_set(0);
    LONG seen = 0;
    for (unsigned r = 0; r < 2; r++) {
        test_ppar_world w;
        tundock_run(0, r ? PPAR_ORDER_FORWARD : PPAR_ORDER_REVERSE, &w);
        assert(!r || seen != tundock.seen);
        seen = tundock.seen;
    }
    for (unsigned s = 0; s < TUNDOCK; s++) {
        memset(tundock.ship[s] + TDOCK_MOVED, 0, sizeof(lies_in));
        memset(tundock.ship[s] + PDOCK_WAYPOINTS, 0, 16);
        memset(tundock.ship[s] + PDOCK_PENDING, 0, 16);
    }
    ppar_keyed = keyed;
    ppar_agent_override = test_ppar_agent;
    x4leavers_set(before);
}
static void test_path_parallel(void) {
    static test_ppar_batch batches[TEST_PPAR_BATCHES];
    static ppar_node queue_sentinel;
    test_ppar_b = batches;
    /* Six batches of 3..9 agents (kind 1 from the fourth); three formations whose members sit in
     * other batches than their leaders (the leader in a later batch for one of them); unkeyed
     * agents in batches 0, 1 and 3, two of them formation members (so one formation and batch 1's
     * unkeyed agents are one group). */
    static const unsigned sizes[TEST_PPAR_BATCHES] = {5, 9, 3, 7, 6, 4};
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        test_ppar_batch *t = &batches[b];
        memset(t->sentinel, 0, sizeof(t->sentinel));
        memset(t->batch, 0, sizeof(t->batch));
        t->members = sizes[b];
        for (unsigned i = 0; i < t->members; i++) {
            test_pd_link(&t->ships[i], 0xa000 + b * 16 + i, t->sentinel,
                         i + 1 < t->members ? t->ships[i + 1].node : t->sentinel);
        }
        t->batch[0] = (unsigned char)(b >= 3);
        *(uint64_t *)(t->batch + 8) = t->members;
        *(unsigned char **)(t->batch + 0x10) = t->sentinel;
        *(unsigned char **)(t->sentinel + 8) = t->ships[0].node;
    }
    static const struct {
        unsigned b, i;
    } f[3][4] = {{{3, 2}, {0, 1}, {1, 4}, {5, 0}},
                 {{1, 7}, {2, 0}, {4, 5}, {0, 3}},
                 {{4, 1}, {4, 3}, {1, 2}, {3, 6}}};
    for (unsigned k = 0; k < 3; k++) {
        memset(test_ppar_formations[k], 0, 0x80);
        for (unsigned m = 0; m < 4; m++) {
            unsigned char *agent = batches[f[k][m].b].ships[f[k][m].i].agent;
            test_ppar_fmembers[k][m] = agent;
            *(unsigned char **)(agent + PPAR_FORMATION) = test_ppar_formations[k];
        }
        *(unsigned char ***)(test_ppar_formations[k] + PPAR_F_MEMBERS) = &test_ppar_fmembers[k][0];
        *(unsigned char ***)(test_ppar_formations[k] + PPAR_F_MEMBERS + 8) = &test_ppar_fmembers[k][4];
    }
    memset(test_ppar_unmapped, 0, sizeof(test_ppar_unmapped));
    test_ppar_unmapped[1][2] = test_ppar_unmapped[1][6] = test_ppar_unmapped[1][8] =
            test_ppar_unmapped[3][0] = test_ppar_unmapped[3][4] = 1;
    test_ppar_unmapped[0][1] = 1;
    /* The command queue, its lock, the manager (dt, time, the barrier's lock) and the view readers in the test image. */
    queue_sentinel.next = queue_sentinel.prev = &queue_sentinel;
    ppar_list *queue = (ppar_list *)(X4P(PPAR_CMDQ));
    queue->head = &queue_sentinel;
    queue->size = 0;
    InitializeCriticalSection((CRITICAL_SECTION *)(X4P(PPAR_CMDQ_LOCK)));
    InitializeCriticalSection((CRITICAL_SECTION *)(X4P(PPAR_READERS_LOCK)));
    HANDLE readers_event = CreateEventW(NULL, FALSE, FALSE, NULL);
    assert(readers_event);
    *(HANDLE *)(X4P(PPAR_READERS_EVENT)) = readers_event;
    static unsigned char manager[0x400], jtm[0x600];
    memset(manager, 0, sizeof(manager));
    const float dt = 1.0f / 30.0f;
    const double game = 123.5;
    memcpy(manager + PPAR_M_DT, &dt, 4);
    memcpy(manager + PPAR_M_TIME, &game, 8);
    InitializeCriticalSection((CRITICAL_SECTION *)(manager + PPAR_M_LOCK));
    void *p = manager;
    memcpy(X4P(PPAR_MANAGER), &p, 8);
    p = jtm;
    memcpy(X4P(PPAR_JTM), &p, 8);
    int saved_active = stats.active, saved_phase = boot_phase;
    uint64_t saved_issued = stats.issued;
    unsigned saved_n = pbud_n;
    stats.active = 1;
    boot_phase = 3;
    InterlockedExchange(&travel_active, 1);
    pbud_n = 4;
    const LONG saved_all = actor_all_armed;
    InterlockedExchange(&actor_all_armed, 1);
    ppar_agent_override = test_ppar_agent;
    ppar_tls_override = test_ppar_tls;
    ppar_queue_override = test_ppar_queue;
    ppar_identity_override = test_ppar_identity;
    assert(ppar_tables());
    ppar_installed = 1;
    ppar_pass_open = 0;
    ppar_count = 0;
    ppar_failures = 0;
    InterlockedExchange(&ppar_active, 1);
    /* The inline mode's world, twice over (a second pass from the first's flags and cursors). */
    test_ppar_world reference[2];
    test_ppar_reset();
    test_ppar_inline(40, 4);
    test_ppar_take(&reference[0]);
    test_ppar_inline(41, 4);
    test_ppar_take(&reference[1]);
    /* The rule as it turned: a kind 0 batch cheap from its fifth visited agent (after index N-1 = 3), a kind
     * 1 batch never below index 0x65 (all full here); the cursor at the first cheap agent. */
    assert(!reference[0].cheap[1][(1 + 3) % 9] && reference[0].cheap[1][(1 + 4) % 9] == 1 &&
           !reference[0].cheap[3][(1 + 6) % 7]);
    assert(reference[0].cursor[1] == batches[1].ships[(1 + 4) % 9].node &&
           reference[0].cursor[3] == batches[3].ships[1].node);
    /* Every helper count and schedule: the inline world exactly. */
    static const struct {
        unsigned helpers;
        int order;
    } runs[] = {{0, PPAR_ORDER_FORWARD}, {0, PPAR_ORDER_REVERSE}, {0, PPAR_ORDER_SIZE},
                {3, PPAR_ORDER_SIZE},    {8, PPAR_ORDER_REVERSE}, {31, PPAR_ORDER_FORWARD}};
    uint64_t first_hash = 0;
    for (unsigned r = 0; r < sizeof(runs) / sizeof(*runs); r++) {
        ppar_key_chunk =
                r & 1 ? 3u
                      : PPAR_KEY_CHUNK; /* the key stage in pieces of 3 tasks, shared with the helpers, every other run */
        test_ppar_reset();
        for (unsigned k = 0; k < 2; k++) {
            test_ppar_calls = 0;
            test_ppar_pass(40 + k, runs[r].helpers, runs[r].order);
            test_ppar_join_threads();
            test_ppar_world w;
            test_ppar_take(&w);
            assert(!ppar_failures && !ppar_inline_passes && test_ppar_calls == 34);
            assert(test_ppar_same(&w, &reference[k]));
        }
        if (!r) {
            first_hash = ppar_last_hash;
        } else {
            assert(ppar_last_hash == first_hash);
        }
        assert(ppar_ntasks == 34 && ppar_last_members == 12 && ppar_last_unmapped == 6 &&
               ppar_last_groups < 34 && ppar_last_largest >= 5);
        assert(ppar_last_helpers ==
               (runs[r].helpers < 33u ? runs[r].helpers : 33u)); /* at most one per other task */
    }
    ppar_key_chunk = PPAR_KEY_CHUNK;
    test_path_pass(manager, reference); /* determinism/navigation/path_pass.h on this world */
    assert(test_ppar_peak >= 2); /* the helpers really ran groups at the same time */
    /* The largest-first schedule (a counting sort): every group once, by size, then by index; the Rust one may
     * weigh a full agent as four (own path): then by that work, then by index. */
    {
        ppar_make_schedule(PPAR_ORDER_SIZE);
        static unsigned char seen[PPAR_MAX_TASKS];
        int by_size = 1, by_work = 1;
        memset(seen, 0, ppar_ngroups);
        for (uint32_t i = 0; i < ppar_ngroups; i++) {
            assert(ppar_schedule[i] < ppar_ngroups && !seen[ppar_schedule[i]]);
            seen[ppar_schedule[i]] = 1;
            if (i) {
                const ppar_group *a = &ppar_groups[ppar_schedule[i - 1]], *b = &ppar_groups[ppar_schedule[i]];
                const uint32_t wa = a->count + 3u * (a->pad < a->count ? a->pad : a->count);
                const uint32_t wb = b->count + 3u * (b->pad < b->count ? b->pad : b->count);
                const int later = ppar_schedule[i - 1] < ppar_schedule[i];
                by_size &= a->count > b->count || (a->count == b->count && later);
                by_work &= wa > wb || (wa == wb && later);
            }
        }
        assert(by_size || by_work);
        assert(!by_size || ppar_groups[ppar_schedule[0]].count == ppar_last_largest);
    }
    /* Without the actor keys every agent carries its batch's word: every batch one
     * group (some joined by formations). */
    InterlockedExchange(&actor_all_armed, 0);
    test_ppar_plain = 1;
    test_ppar_world plain;
    test_ppar_reset();
    test_ppar_inline(40, 4);
    test_ppar_take(&plain);
    test_ppar_reset();
    test_ppar_calls = 0;
    test_ppar_pass(40, 8, PPAR_ORDER_SIZE);
    test_ppar_join_threads();
    {
        test_ppar_world w;
        test_ppar_take(&w);
        assert(test_ppar_same(&w, &plain) && ppar_last_unmapped == 34 &&
               ppar_last_groups <= TEST_PPAR_BATCHES);
    }
    InterlockedExchange(&actor_all_armed, 1);
    test_ppar_plain = 0;
    /* Keyed turns (native_gate_path_keyed): a ship's turn is its key's, whatever the cursors, the helpers
     * and the order; nothing moves a cursor; the commands go by key; a ship taken out of its batch
     * changes nothing for the others. */
    {
        ppar_keyed = 3;
        test_ppar_world k0, k1, k2;
        unsigned char *cursors[TEST_PPAR_BATCHES];
        test_ppar_reset();
        for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
            cursors[b] = *(unsigned char **)(batches[b].batch + 0x18);
        }
        test_ppar_calls = 0;
        test_ppar_pass(40, 0, PPAR_ORDER_FORWARD);
        test_ppar_take(&k0);
        for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
            assert(k0.cursor[b] == cursors[b]);
            for (unsigned i = 0; i < batches[b].members; i++) {
                const uint64_t id = test_ppar_identity(batches[b].ships[i].agent);
                uint64_t turn = id; /* a formation's members on their leader's turn */
                for (unsigned k = 0; k < 3; k++) {
                    for (unsigned m = 0; m < 4; m++) {
                        if (f[k][m].b == b && f[k][m].i == i) {
                            const uint64_t leader =
                                    test_ppar_identity(batches[f[k][0].b].ships[f[k][0].i].agent);
                            if (leader) {
                                turn = leader;
                            }
                        }
                    }
                }
                assert(k0.cheap[b][i] == (b >= 3 && turn && lockstep_mix(turn) % 3u != 40u % 3u));
            }
        }
        test_ppar_reset(); /* other cursors, helpers and order: the same world (its cursors aside) */
        for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
            *(unsigned char **)(batches[b].batch + 0x18) = batches[b].ships[2 % batches[b].members].node;
        }
        test_ppar_calls = 0;
        test_ppar_pass(40, 8, PPAR_ORDER_REVERSE);
        test_ppar_join_threads();
        test_ppar_take(&k1);
        assert(!memcmp(k0.cheap, k1.cheap, sizeof(k0.cheap)) && k0.queued == k1.queued && k0.queued == 34);
        for (unsigned i = 0; i < 28u; i++) {
            assert(k0.queue[i] == k1.queue[i]); /* the six without a key come last, in their batches' order */
        }
        for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
            for (unsigned i = 0; i < batches[b].members; i++) {
                if (!test_ppar_unmapped[b][i]) {
                    assert(k0.flags[b][i] == k1.flags[b][i]);
                }
            }
        }
        /* Batch 2's last ship (in no formation) gone: every other ship as before. */
        test_ppar_reset();
        const unsigned last = batches[2].members - 1;
        unsigned char *before = batches[2].ships[last - 1].node;
        *(unsigned char **)(before + 8) = batches[2].sentinel;
        *(uint64_t *)(batches[2].batch + 8) = last;
        test_ppar_calls = 0;
        test_ppar_pass(40, 3, PPAR_ORDER_SIZE);
        test_ppar_join_threads();
        test_ppar_take(&k2);
        *(unsigned char **)(before + 8) = batches[2].ships[last].node;
        *(uint64_t *)(batches[2].batch + 8) = batches[2].members;
        for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
            for (unsigned i = 0; i < batches[b].members; i++) {
                if ((b != 2 || i != last) && !test_ppar_unmapped[b][i]) {
                    assert(k2.cheap[b][i] == k0.cheap[b][i] && k2.flags[b][i] == k0.flags[b][i]);
                }
            }
        }
        assert(!ppar_failures && !ppar_inline_passes);
        /* The test's alternatives take their turns, 0 X4's own deal (the inline world). */
        memset(ppar_alt_passes, 0, sizeof(ppar_alt_passes));
        ppar_alts = 2;
        ppar_alt_every = 20;
        ppar_alt[0] = 0;
        ppar_alt[1] = 3;
        stats.issued = 59;
        assert(!ppar_period());
        stats.issued = 60;
        assert(ppar_period() == 3u);
        test_ppar_reset();
        test_ppar_calls = 0;
        test_ppar_pass(40, 8, PPAR_ORDER_SIZE);
        test_ppar_join_threads();
        {
            test_ppar_world w;
            test_ppar_take(&w);
            assert(!ppar_now && test_ppar_same(&w, &reference[0]));
        }
        char row[1536];
        assert(ppar_status(row, sizeof(row)) && strstr(row, " alt=0:1:") && strstr(row, ",3:0:0:0:0 "));
        ppar_alts = 0;
        ppar_alt_every = 0;
        ppar_keyed = 0;
        /* A group's order: by key, the keyless last as they came. */
        {
            static const uint64_t ids[7] = {5, 0, 9, 2, 0, 7, 2};
            static const uint32_t want[7] = {3, 6, 0, 5, 2, 1, 4};
            uint64_t kept[7];
            memcpy(kept, ppar_ids, sizeof(kept));
            memcpy(ppar_ids, ids, sizeof(ids));
            for (uint32_t count = 1; count <= 7u; count++) {
                for (uint32_t i = 0; i < count; i++) {
                    ppar_tasks[i].next = i + 1u < count ? i + 1u : UINT32_MAX;
                }
                uint32_t at = ppar_by_key(0);
                for (unsigned i = 0; i < 7u; i++) {
                    if (want[i] < count) {
                        assert(at == want[i]);
                        at = ppar_tasks[at].next;
                    }
                }
                assert(at == UINT32_MAX);
            }
            memcpy(ppar_ids, kept, sizeof(kept));
        }
    }
    test_dock_path_group(batches, reference);
    test_undock_last(batches);
    test_ppar_sleep(&reference[0]);
    /* Late helpers: their jobs start after the pass; they find the token
     * spent, run nothing and give it back. */
    test_ppar_reset();
    test_ppar_hold = 1;
    test_ppar_held_count = 0;
    test_ppar_calls = 0;
    test_ppar_pass(40, 4, PPAR_ORDER_SIZE);
    {
        test_ppar_world w;
        test_ppar_take(&w);
        assert(test_ppar_same(&w, &reference[0]));
    }
    assert(ppar_last_helpers == 4 && !ppar_last_joined && test_ppar_held_count == 4);
    ppar_token *held = (ppar_token *)*(void **)test_ppar_held[0]->payload;
    assert(held->refs == 4);
    test_ppar_hold = 0;
    test_ppar_calls = 0;
    test_ppar_pass(41, 2, PPAR_ORDER_SIZE);
    test_ppar_join_threads(); /* another token meanwhile */
    {
        test_ppar_world w;
        test_ppar_take(&w);
        assert(test_ppar_same(&w, &reference[1]));
    }
    LONG64 late = ppar_helper_late;
    for (unsigned i = 0; i < test_ppar_held_count; i++) {
        HANDLE h = CreateThread(NULL, 0, test_ppar_thread, test_ppar_held[i], 0, NULL);
        assert(h);
        test_ppar_threads[test_ppar_thread_count++] = h;
    }
    test_ppar_join_threads();
    test_ppar_held_count = 0;
    assert(ppar_helper_late == late + 4 && !held->refs);
    /* Every token held (helpers that never started): the pathing thread runs
     * the pass alone on its own token. */
    for (unsigned i = 0; i < PPAR_TOKENS; i++) {
        ppar_tokens[i].refs = 1;
    }
    unsigned no_token = ppar_no_token;
    test_ppar_reset();
    test_ppar_calls = 0;
    test_ppar_pass(40, 5, PPAR_ORDER_SIZE);
    {
        test_ppar_world w;
        test_ppar_take(&w);
        assert(test_ppar_same(&w, &reference[0]));
    }
    assert(!ppar_last_helpers && ppar_no_token == no_token + 1 && !ppar_tokens[PPAR_TOKENS].refs);
    for (unsigned i = 0; i < PPAR_TOKENS; i++) {
        ppar_tokens[i].refs = 0;
    }
    /* QueueJob refuses: counted, and the pathing thread still runs every group. */
    test_ppar_refuse = 1;
    LONG64 refused = ppar_queue_refused;
    test_ppar_reset();
    test_ppar_calls = 0;
    test_ppar_pass(40, 5, PPAR_ORDER_SIZE);
    {
        test_ppar_world w;
        test_ppar_take(&w);
        assert(test_ppar_same(&w, &reference[0]));
    }
    assert(ppar_queue_refused == refused + 1 && !ppar_last_helpers);
    test_ppar_refuse = 0;
    /* A list the walk cannot read: the pass runs as the inline mode does (X4's UpdateBatch per batch, here a
     * stand-in), in batch order, every list spliced, no stop. */
    {
        unsigned char *keep = *(unsigned char **)(batches[2].batch + 0x10);
        *(unsigned char **)(batches[2].batch + 0x10) = NULL;
        uint64_t inline_passes = ppar_inline_passes;
        ppar_update_override = test_ppar_update_batch;
        test_ppar_reset();
        test_ppar_calls = 0;
        test_ppar_pass(40, 5, PPAR_ORDER_SIZE);
        assert(ppar_inline_passes == inline_passes + 1 && !ppar_failures && !test_ppar_calls);
        *(unsigned char **)(batches[2].batch + 0x10) = keep;
        ppar_update_override = NULL;
        test_ppar_world w;
        test_ppar_take(&w);
        assert(w.queued == TEST_PPAR_BATCHES);
        for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
            assert(w.queue[b] == b);
        }
    }
    /* A batch changed during the pass: refused at the walk check (stop 242 at the next tick). */
    {
        test_ppar_reset();
        ppar_agent_override = test_ppar_agent_changing;
        test_ppar_calls = 0;
        test_ppar_pass(40, 0, PPAR_ORDER_FORWARD);
        ppar_agent_override = test_ppar_agent;
        assert(ppar_failures == 1 && !strcmp(ppar_stage, "batch_changed") && !ppar_check());
        test_ppar_world w;
        test_ppar_take(&w);
        ppar_failures = 0;
        *(uint64_t *)(batches[4].batch + 8) = batches[4].members;
    }
    /* The status line. */
    char status[1536];
    assert(ppar_status(status, sizeof(status)) && strstr(status, " helpers=0 ") &&
           strstr(status, " groups=") && strstr(status, " sum_job_us=") && strstr(status, " inline=1 "));
    /* A batch over the table: refused, counted; the caller queues it natively
     * (the gate stops at the next tick). */
    unsigned char *over[1] = {batches[0].batch};
    ppar_pass_open = 1;
    ppar_count = PPAR_MAX_BATCHES;
    assert(!ppar_record(over) && ppar_failures == 1 && !strcmp(ppar_stage, "batches"));
    ppar_pass_open = 0;
    ppar_count = 0;
    assert(!ppar_check());
    ppar_failures = 0;
    /* Off: the travel module runs its batches inline again (nothing recorded). */
    InterlockedExchange(&ppar_active, 0);
    assert(!ppar_on());
    ppar_agent_override = NULL;
    ppar_tls_override = NULL;
    ppar_queue_override = NULL;
    ppar_identity_override = NULL;
    ppar_installed = 0;
    InterlockedExchange(&travel_active, 0);
    InterlockedExchange(&actor_all_armed, saved_all);
    pbud_n = saved_n;
    DeleteCriticalSection((CRITICAL_SECTION *)(X4P(PPAR_CMDQ_LOCK)));
    memset(X4P(PPAR_CMDQ_LOCK), 0, sizeof(CRITICAL_SECTION));
    DeleteCriticalSection((CRITICAL_SECTION *)(X4P(PPAR_READERS_LOCK)));
    memset(X4P(PPAR_READERS_LOCK), 0, sizeof(CRITICAL_SECTION));
    CloseHandle(readers_event);
    memset(X4P(PPAR_READERS_EVENT), 0, 8);
    DeleteCriticalSection((CRITICAL_SECTION *)(manager + PPAR_M_LOCK));
    memset(X4P(PPAR_CMDQ), 0, 16);
    memset(X4P(PPAR_MANAGER), 0, 8);
    memset(X4P(PPAR_JTM), 0, 8);
    for (unsigned b = 0; b < TEST_PPAR_BATCHES; b++) {
        for (unsigned i = 0; i < batches[b].members; i++) {
            *(unsigned char **)(batches[b].ships[i].agent + PPAR_FORMATION) = NULL;
        }
    }
    stats.active = saved_active;
    boot_phase = saved_phase;
    stats.issued = saved_issued;
    printf("path parallel groups/inline order/words/cheap/cursors/queue/helpers/tokens/fallback tests PASS\n");
}
/* X4.exe's bytes (a read-only copy mapped by test_pmath_map): the pins, the wait site and its patched word; installed on the
 * copy, other modules' pins over RunPass still see the original bytes. */
static void test_path_parallel_image(const char *path) {
    unsigned char *prior = image;
    image = test_pmath_map(path);
    assert(ppar_pins());
    assert(pdock_pins());
    unsigned char *page = ppar_page_near();
    assert(page);
    assert(ppar_prepare(page));
    const unsigned char *w = (const unsigned char *)&ppar_wait_patched;
    int32_t d;
    memcpy(&d, w + 2, 4);
    assert(w[0] == 0xff && w[1] == 0x15 && X4P(PPAR_WAIT_SITE) + 6 + d == page &&
           *(void **)page == (void *)ppar_wait);
    ppar_page = page;
    ppar_installed = 1;
    assert(ppar_swap8(PPAR_WAIT_WORD, ppar_wait_original, ppar_wait_patched));
    ppar_wait_installed = 1;
    assert(memcmp(X4P(PPAR_WAIT_WORD), &ppar_wait_original, 8) && ppar_owned());
    assert(ppar_pins() && travel_pins()); /* RunPass's pins through the patch view */
    unsigned char copy[8];
    assert(read_local(X4P(PPAR_WAIT_WORD), copy, 8) && !memcmp(copy, &ppar_wait_original, 8));
    X4P(PPAR_WAIT_WORD + 7)[0] ^= 1;
    assert(!ppar_owned());
    X4P(PPAR_WAIT_WORD + 7)[0] ^= 1;
    assert(ppar_owned());
    ppar_restore();
    assert(!ppar_installed && ppar_restored && !memcmp(X4P(PPAR_WAIT_WORD), &ppar_wait_original, 8));
    ppar_page = NULL;
    ppar_restored = 0;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("path parallel native image tests PASS\n");
    /* determinism/navigation/path_pass.h: its pins and call site; patched on the copy, Run's and RunPass's pins still see X4's bytes. */
    image = test_pmath_map(path);
    assert(ppass_pins());
    { /* determinism/navigation/travel_determinism.h's two words in RunPass are armed before this module: its pin sees X4's (rs1, 6 Dec: refused) */
        const int travel = travel_installed;
        uint64_t original[2] = {travel_original[0], travel_original[1]},
                 patched[2] = {travel_patched[0], travel_patched[1]};
        DWORD old;
        assert(VirtualProtect(X4P(TRAVEL_SITE_A), 0x80, PAGE_EXECUTE_READWRITE, &old));
        memcpy(&travel_original[0], X4P(TRAVEL_SITE_A), 8);
        memcpy(&travel_original[1], X4P(TRAVEL_SITE_B), 8);
        for (unsigned i = 0; i < 2; i++) {
            travel_patched[i] = travel_original[i] ^ 0x0000001200000000ULL;
            memcpy(i ? X4P(TRAVEL_SITE_B) : X4P(TRAVEL_SITE_A), &travel_patched[i], 8);
        }
        travel_installed = 0;
        assert(!ppass_pins());
        travel_installed = 1;
        assert(ppass_pins());
        for (unsigned i = 0; i < 2; i++) {
            memcpy(i ? X4P(TRAVEL_SITE_B) : X4P(TRAVEL_SITE_A), &travel_original[i], 8);
        }
        travel_installed = travel;
        memcpy(travel_original, original, 16);
        memcpy(travel_patched, patched, 16);
        assert(ppass_pins());
    }
    unsigned char *pass_page = ppass_page_near();
    assert(pass_page);
    ppass_page = pass_page;
    assert(ppass_prepare());
    DWORD old;
    assert(VirtualProtect(X4P(PPASS_CALL), 5, PAGE_EXECUTE_READWRITE, &old));
    memcpy(X4P(PPASS_CALL), ppass_patched, 5);
    ppass_installed = 1;
    InterlockedExchange(&ppass_any, 1);
    int32_t call;
    memcpy(&call, X4P(PPASS_CALL) + 1, 4);
    assert(X4P(PPASS_CALL) + 5 + call == pass_page && ppass_owned() && ppass_pins());
    X4P(PPASS_CALL)[4] ^= 1;
    assert(!ppass_owned());
    X4P(PPASS_CALL)[4] ^= 1;
    InterlockedExchange(&ppass_any, 0);
    ppass_installed = 0;
    memcpy(X4P(PPASS_CALL), ppass_original, 5);
    ppass_page = NULL;
    VirtualFree(pass_page, 0, MEM_RELEASE);
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("path pass native image tests PASS\n");
}

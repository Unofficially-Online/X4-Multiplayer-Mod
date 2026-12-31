/* Mass traffic, part: one pass at the gate tick. Its thread found by its X4 name, its ready byte, the RNG
 * point (the pass's draws, the next pass's seed), a sample of a slow pass's thread, and the join itself. */

/* A pass thread's TLS slot 0, found once by its X4 thread name. */
typedef struct {
    LONG status;
    void *teb;
    uintptr_t process, thread, affinity;
    LONG priority, base;
} mt_thread_basic;
_Static_assert(sizeof(mt_thread_basic) == 48, "THREAD_BASIC_INFORMATION layout");
static unsigned char *mt_find_slot(const wchar_t *wanted, DWORD *id) {
    typedef LONG(WINAPI * query_fn)(HANDLE, int, void *, ULONG, ULONG *);
    typedef LONG(WINAPI * name_fn)(HANDLE, PWSTR *);
    query_fn query =
            (query_fn)(void *)GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "NtQueryInformationThread");
    name_fn describe =
            (name_fn)(void *)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetThreadDescription");
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    if (!query || !describe || snap == INVALID_HANDLE_VALUE) {
        return NULL;
    }
    unsigned char *found = NULL;
    unsigned matches = 0;
    THREADENTRY32 entry;
    entry.dwSize = sizeof(entry);
    for (BOOL ok = Thread32First(snap, &entry); ok; ok = Thread32Next(snap, &entry)) {
        if (entry.th32OwnerProcessID != GetCurrentProcessId()) {
            continue;
        }
        HANDLE thread = OpenThread(THREAD_QUERY_INFORMATION, FALSE, entry.th32ThreadID);
        if (!thread) {
            continue;
        }
        PWSTR name = NULL;
        mt_thread_basic basic;
        if (describe(thread, &name) >= 0 && name && !wcscmp(name, wanted) &&
            query(thread, 0, &basic, sizeof(basic), NULL) >= 0) {
            void **slots = NULL, *slot = NULL;
            if (read_local((unsigned char *)basic.teb + 0x58, &slots, 8) && slots &&
                read_local(slots, &slot, 8) && slot) {
                found = slot;
                ++matches;
                if (id) {
                    *id = entry.th32ThreadID;
                }
            }
        }
        if (name) {
            LocalFree(name);
        }
        CloseHandle(thread);
    }
    CloseHandle(snap);
    return matches == 1 ? found : NULL;
}
/* A pass is done once its task's ready byte is set; read it under the task lock. */
static int mt_ready(const mt_pass *p, unsigned char *task) {
    CRITICAL_SECTION *lock = (CRITICAL_SECTION *)(task + p->lock);
    EnterCriticalSection(lock);
    unsigned char ready = task[p->ready];
    LeaveCriticalSection(lock);
    return ready != 0;
}
static int mt_worker_parked(void) {
    return InterlockedCompareExchange64(&mt_worker_waits, 0, 0) >
           InterlockedCompareExchange64(&mt_worker_wakes, 0, 0);
}
/* perf/sector_owner/pictures.rs: with sector owners each zone of the traffic pass draws from a word of its
 * own, made of the step's seed (0: none). How often they drew; UINT64_MAX: they had none. */
#ifdef X4_RUST_BRIDGE
extern uint64_t x4sown_pictures_next(uint64_t seed, uint64_t word);
#else
static uint64_t x4sown_pictures_next(uint64_t seed, uint64_t word) {
    (void)seed;
    (void)word;
    return UINT64_MAX;
}
#endif
/* The pass thread is idle: the pass's draws and, in sync, the next pass's seed. */
static int mt_rng_point(mt_pass *p, uint64_t tick) {
    int sync = p->mode == MT_SYNC;
    if (!p->slot) {
        p->slot = mt_find_slot(p->thread, &p->thread_id);
    }
    if (!p->slot) {
        return sync ? mt_fail(p == &mt_region ? "region_thread" : "thread") : 1;
    }
    uint64_t word;
    if (!read_local(p->slot + X4_OFF_THREAD_STATE_RNG_STATE, &word, 8)) {
        return sync ? mt_fail(p == &mt_region ? "region_thread_word" : "thread_word") : 1;
    }
    const uint64_t from = sync ? p->seed : p->word;
    const uint64_t seed = sync ? lockstep_seed(p->domain, tick, 0, 0, 0, 0) : 0;
    const uint64_t zones = p == &mt_region ? UINT64_MAX : x4sown_pictures_next(seed, word);
    if (sync ? p->seeded : p->sampled) {
        uint64_t d = zones == UINT64_MAX ? render_rng_distance(from, word) : zones;
        if (d == UINT64_MAX) {
            ++p->draws_unknown;
        } else {
            p->draws = d;
            p->total_draws += d;
        }
    }
    p->word = word;
    p->sampled = 1;
    if (sync) {
        p->seed = seed;
        memcpy(p->slot + 0x318, &p->seed, 8);
        p->seeded = 1;
        ++p->seeds;
    }
    return 1;
}
static unsigned char *mt_task(const mt_pass *p) {
    return *(unsigned char *volatile *)(X4P(p->global));
}
static uint32_t mt_rva(uint64_t address) {
    uintptr_t base = (uintptr_t)image;
    return address >= base && X4RB(base, address) < 0x6fa9000 ? (uint32_t)(X4RB(base, address)) : 0xffffffffu;
}
/* Where a slow pass thread is: RIP and the first image code addresses on its stack.
 * Between suspend and resume only GetThreadContext and ReadProcessMemory run. */
static void mt_sample(mt_pass *p, uint64_t elapsed_ms) {
    if (!p->thread_id && !p->slot) {
        p->slot = mt_find_slot(p->thread, &p->thread_id);
    }
    if (!p->thread_id) {
        return;
    }
    HANDLE t = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, FALSE,
                          p->thread_id);
    if (!t) {
        return;
    }
    if (!cprot_try_enter()) { /* another thread halts them all: no look (code_protect.h) */
        CloseHandle(t);
        return;
    }
    if (SuspendThread(t) == (DWORD)-1) {
        cprot_leave();
        CloseHandle(t);
        return;
    }
    CONTEXT c;
    memset(&c, 0, sizeof(c));
    c.ContextFlags = CONTEXT_CONTROL | CONTEXT_INTEGER;
    uint32_t stack[MT_STALL_FRAMES];
    unsigned depth = 0;
    uint32_t rip = 0xffffffffu;
    if (GetThreadContext(t, &c)) {
        rip = mt_rva(c.Rip);
        uint64_t words[64];
        for (unsigned chunk = 0; chunk < 8 && depth < MT_STALL_FRAMES; chunk++) {
            if (!read_local((const void *)(uintptr_t)(c.Rsp + chunk * sizeof(words)), words, sizeof(words))) {
                break;
            }
            for (unsigned i = 0; i < 64 && depth < MT_STALL_FRAMES; i++) {
                uint32_t r = mt_rva(words[i]);
                if (r >= 0x1000u && r < 0x1bc0000u) {
                    stack[depth++] = r; /* .text only */
                }
            }
        }
    }
    ResumeThread(t);
    cprot_leave();
    CloseHandle(t);
    ++p->stalls;
    if (elapsed_ms >= p->stall_ms) {
        p->stall_ms = elapsed_ms;
        p->stall_tick = stats.issued;
        p->stall_rip = rip;
        p->stall_depth = depth;
        memcpy(p->stall_stack, stack, sizeof(stack));
    }
}
/* One pass at the gate tick; the MoveWorker is parked when parked != 0. */
static int mt_join_pass(mt_pass *p, uint64_t tick, unsigned timeout_ms, int parked) {
    if (p->mode == MT_OFF) {
        return 1;
    }
    unsigned char *task = mt_task(p);
    if (!task) {
        ++p->absent;
        return 1;
    }
    if (p->mode == MT_OBSERVE) {
        if (!parked) {
            ++p->unknown;
            return 1;
        }
        if (!mt_ready(p, task)) {
            ++p->busy;
            return 1;
        }
        return mt_rng_point(p, tick);
    }
    LARGE_INTEGER t0, t1, frequency;
    QueryPerformanceCounter(&t0);
    QueryPerformanceFrequency(&frequency);
    ULONGLONG started = GetTickCount64();
    int busy = 0, sampled = 0;
    if (timeout_ms > p->timeout_ms) {
        timeout_ms = p->timeout_ms;
    }
    /* Between two locked reads of the ready byte, a look without the lock and a brief pause: the join
     * follows the pass's end within microseconds. */
    while (!mt_ready(p, task)) {
        do {
            ULONGLONG elapsed = GetTickCount64() - started;
            busy = 1;
            if (elapsed >= timeout_ms) {
                mt_sample(p, elapsed);
                return mt_fail(p == &mt_region ? "region_pass" : "pass");
            }
            if (!sampled && elapsed >= MT_STALL_MS) {
                mt_sample(p, elapsed);
                sampled = 1;
            }
            gate_wait_pause(&t0);
            /* the join's wait is where a long step's midstep picture falls due (render_midstep.h); not in a
             * nowait collection, which runs inside the next step's path release */
            if (!mt_late_pending()) {
                rmid_draw_due(0);
            }
        } while (!*(volatile unsigned char *)(task + p->ready));
    }
    QueryPerformanceCounter(&t1);
    p->wait_us =
            frequency.QuadPart ? (uint64_t)((t1.QuadPart - t0.QuadPart) * 1000000 / frequency.QuadPart) : 0;
    p->total_wait_us += p->wait_us;
    if (p->wait_us > p->max_wait_us) {
        p->max_wait_us = p->wait_us;
    }
    p->busy += busy;
    ++p->joins;
    return mt_rng_point(p, tick);
}

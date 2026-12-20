/* Gravidar, kept C part (included by frame.h in the C build and by rust.h at its end in the Rust build): the
 * worker's wait (GetTickCount64 is not in x4::os yet) and the radar thread's TLS block found by its X4 thread
 * name (thread enumeration and descriptions are not in x4::os yet). RESHAPE CORE-REQUESTS: gravidar. */

/* The ready byte is read under the worker's lock, as the worker writes it. When the pass is still running
 * and X4's ready event (+0x6990 waiter flag, +0x6998 HANDLE) is valid, wait directly on that kernel event
 * (exact protocol of X4's WaitEvent 0x14b9090) so MoveWorker wakes in ~5 us with 0% spin instead of
 * oversleeping on a Windows waitable timer; synthetic test workers (event == NULL) fall back cleanly. */
static int gravidar_wait(void *worker, unsigned timeout) {
    unsigned char *w = worker;
    void *vtable;
    uint32_t running, enabled;
    ULONGLONG started = 0;
    int waited = 0;
    LARGE_INTEGER since = {0};
    for (unsigned iter = 0;; iter++) {
        const unsigned char ready_hint = iter == 0 ? 1u : *(volatile unsigned char *)(w + 0x6988);
        if (iter == 0 || ready_hint || (iter & 15u) == 0 || *(volatile uint32_t *)(w + 0x40) != 2) {
            if (!read_local(w, &vtable, 8) || vtable != X4P(X4_RVA_GRAVIDAR_VTABLE) ||
                !read_local(w + 0x40, &running, 4) || running != 2 ||
                !x4_gravidar_read_enabled_at(w, &enabled, 4) || enabled != 1) {
                return 0;
            }
        }
        int used_event = 0;
        if (iter == 0 || ready_hint) {
            CRITICAL_SECTION *cs = (CRITICAL_SECTION *)(w + 0x6960);
            EnterCriticalSection(cs);
            unsigned char ready = *(unsigned char *)(w + 0x6988);
            if (ready == 1) {
                LeaveCriticalSection(cs);
                return 1;
            }
            if (ready != 0) {
                LeaveCriticalSection(cs);
                return 0;
            }
            if (!waited) {
                ++gravidar_waits;
                waited = 1;
                started = GetTickCount64();
                QueryPerformanceCounter(&since);
            }
            ULONGLONG elapsed = GetTickCount64() - started;
            if (elapsed >= timeout) {
                LeaveCriticalSection(cs);
                ++gravidar_timeouts;
                return 0;
            }
            HANDLE ev = NULL;
            if (read_local(w + 0x6998, &ev, 8) && ev && ev != INVALID_HANDLE_VALUE && ResetEvent(ev)) {
                DWORD slice = (timeout - elapsed) > 50u ? 50u : (DWORD)(timeout - elapsed);
                InterlockedExchange((volatile LONG *)(w + 0x6990), 1);
                LeaveCriticalSection(cs);
                WaitForSingleObject(ev, slice);
                InterlockedExchange((volatile LONG *)(w + 0x6990), 0);
                used_event = 1;
            } else {
                LeaveCriticalSection(cs);
            }
        }
        if (used_event) {
            continue;
        }
        if (!waited) {
            ++gravidar_waits;
            waited = 1;
            started = GetTickCount64();
            QueryPerformanceCounter(&since);
        }
        if (GetTickCount64() - started >= timeout) {
            ++gravidar_timeouts;
            return 0;
        }
        gate_wait_pause(&since);
    }
}

/* The Gravidar thread's TLS block, found once by its X4 thread name; its game time is refreshed as X4 does.
 */
typedef struct {
    LONG status;
    void *teb;
    uintptr_t process, thread, affinity;
    LONG priority, base;
} thread_basic_info;
_Static_assert(sizeof(thread_basic_info) == 48, "THREAD_BASIC_INFORMATION layout");
static unsigned char *gravidar_find_slot(void) {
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
        thread_basic_info basic; /* THREAD_BASIC_INFORMATION: exactly 48 bytes */
        if (describe(thread, &name) >= 0 && name && !wcscmp(name, L"Gravidar") &&
            query(thread, 0, &basic, sizeof(basic), NULL) >= 0) {
            void **slots = NULL, *slot = NULL;
            if (read_local((unsigned char *)basic.teb + 0x58, &slots, 8) && slots &&
                read_local(slots, &slot, 8) && slot) {
                found = slot;
                ++matches;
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

/* The radar worker idle enough to write its thread's clock: no worker, a worker that is not Gravidar's or
 * not running (no pass runs), or one ready within `timeout` ms; 0 only when a pass still runs then. */
static int gravidar_worker_idle(unsigned timeout) {
    void *worker = NULL;
    if (!read_local(X4P(X4_RVA_GRAVIDAR_INSTANCE), &worker, 8) || !worker) {
        return 1;
    }
    const uint64_t timeouts = gravidar_timeouts;
    return gravidar_wait(worker, timeout) || gravidar_timeouts == timeouts;
}

/* Diagnostic (GRAVIDAR_KEY threads_ahead / threads_lead_ms), read only: X4's named threads whose TLS game
 * time is ahead of the world's `now` (a clock kept through an in-place reload); *lead_ms the largest lead. */
static unsigned gravidar_threads_ahead_scan(double now, uint64_t *lead_ms) {
    typedef LONG(WINAPI * query_fn)(HANDLE, int, void *, ULONG, ULONG *);
    typedef LONG(WINAPI * name_fn)(HANDLE, PWSTR *);
    query_fn query =
            (query_fn)(void *)GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "NtQueryInformationThread");
    name_fn describe =
            (name_fn)(void *)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetThreadDescription");
    *lead_ms = 0;
    if (!isfinite(now) || !query || !describe) {
        return 0;
    }
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    if (snap == INVALID_HANDLE_VALUE) {
        return 0;
    }
    unsigned ahead = 0;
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
        thread_basic_info basic;
        void **slots = NULL;
        unsigned char *slot = NULL;
        double clock;
        if (describe(thread, &name) >= 0 && name && name[0] &&
            query(thread, 0, &basic, sizeof(basic), NULL) >= 0 &&
            read_local((unsigned char *)basic.teb + 0x58, &slots, 8) && slots &&
            read_local(slots, &slot, 8) && slot && read_local(slot + 0x300, &clock, 8) && isfinite(clock) &&
            clock > now) {
            const double lead = (clock - now) * 1000.0;
            ++ahead;
            if (lead > (double)*lead_ms) {
                *lead_ms = lead < 1e15 ? (uint64_t)lead : (uint64_t)1e15;
            }
        }
        if (name) {
            LocalFree(name);
        }
        CloseHandle(thread);
    }
    CloseHandle(snap);
    return ahead;
}

/* Gravidar, kept C part (included by c_kept.h): how long a step waits for X4's radar pass.
 *
 * A step's wait (STEP_PASS_WAIT_MS) ends a game whose thread never comes back. X4 works out the resource map
 * of every sector in one pass when a whole map is uncovered at once, and again in the first pass behind each
 * load: 11 to 25 s on our test machines, over 30 s on a full one, which ended the game for everybody (reason
 * 62). So a step's wait goes on while the thread still works. The others wait 120 s for a PC whose step runs
 * (the relay's --stall-busy-ms): GRAVIDAR_WORK_MS counts from the step's start and stays below that. */
#define GRAVIDAR_WORK_MS 90000u
/* The thread's processor time is asked this often, and only once the step's own limit is over. */
#define GRAVIDAR_WORK_ASK_MS 1000u
/* It works when it had a processor for this part of the time gone by (one that waits for a lock had none). */
#define GRAVIDAR_WORK_PART 10u
/* Given up after so many askings in a row without that: a full PC may leave a thread that works without a
 * processor for one of them. */
#define GRAVIDAR_WORK_IDLE_ASKS 3u
/* Where the system does not tell another thread's time (it reads 0, as in a Mac's Wine), nobody can say
 * whether it works: such a wait goes on for a shorter time, also counted from the step's start. */
#define GRAVIDAR_WORK_UNTOLD_MS 60000u
#define GRAVIDAR_TICKS_PER_MS 10000u /* thread times count 100 ns */

/* One wait gone on: the thread and what it had at the first and at the last asking. */
typedef struct {
    HANDLE thread;
    uint64_t first_cpu, cpu;
    ULONGLONG first_ms, asked_ms;
    unsigned idle; /* askings in a row without work */
} gravidar_work;
/* The processor time the thread had since its start, 100 ns; 0 when it cannot be read. */
static uint64_t gravidar_work_cpu(HANDLE thread) {
    FILETIME made, ended, kernel, user;
    if (!thread || !GetThreadTimes(thread, &made, &ended, &kernel, &user)) {
        return 0;
    }
    return (((uint64_t)kernel.dwHighDateTime << 32) | kernel.dwLowDateTime) +
           (((uint64_t)user.dwHighDateTime << 32) | user.dwLowDateTime);
}
/* The limits and the reader of a thread's time (a test takes others), and what was used: waits gone on and
 * ended well, the last one's length and the processor time the thread had behind the step's own limit. */
static struct {
    unsigned from_ms, most_ms, ask_ms, untold_ms;
    uint64_t (*cpu_of)(HANDLE thread);
    int untold; /* the last one's processor time was not told */
    uint64_t uses, ms, cpu_ms;
} gravidar_work_state = {.from_ms = STEP_PASS_WAIT_MS,
                         .most_ms = GRAVIDAR_WORK_MS,
                         .ask_ms = GRAVIDAR_WORK_ASK_MS,
                         .untold_ms = GRAVIDAR_WORK_UNTOLD_MS,
                         .cpu_of = gravidar_work_cpu};

/* X4's radar thread, found by its X4 thread name and opened for reading; NULL when it is not the only one. */
static HANDLE gravidar_open_thread(void) {
    typedef LONG(WINAPI * name_fn)(HANDLE, PWSTR *);
    name_fn describe =
            (name_fn)(void *)GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "GetThreadDescription");
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    if (!describe || snap == INVALID_HANDLE_VALUE) {
        return NULL;
    }
    HANDLE found = NULL;
    unsigned matches = 0;
    THREADENTRY32 entry;
    entry.dwSize = sizeof(entry);
    for (BOOL ok = Thread32First(snap, &entry); ok; ok = Thread32Next(snap, &entry)) {
        if (entry.th32OwnerProcessID != GetCurrentProcessId()) {
            continue;
        }
        HANDLE thread = OpenThread(THREAD_QUERY_INFORMATION, FALSE, entry.th32ThreadID);
        PWSTR name = NULL;
        const int radar = thread && describe(thread, &name) >= 0 && name && !wcscmp(name, L"Gravidar");
        if (name) {
            LocalFree(name);
        }
        if (radar && !matches++) {
            found = thread;
        } else if (thread) {
            CloseHandle(thread);
        }
    }
    CloseHandle(snap);
    if (matches > 1) {
        CloseHandle(found);
        found = NULL;
    }
    return found;
}
/* Milliseconds since the running step began; the wait's own length outside of one. */
static ULONGLONG gravidar_step_ms(ULONGLONG elapsed) {
    LARGE_INTEGER now, f;
    if (!gate_sim_started.QuadPart || !QueryPerformanceFrequency(&f) || !f.QuadPart) {
        return elapsed;
    }
    QueryPerformanceCounter(&now);
    const ULONGLONG since = (ULONGLONG)((now.QuadPart - gate_sim_started.QuadPart) * 1000 / f.QuadPart);
    return since > elapsed ? since : elapsed;
}
/* 1: wait on. `elapsed`: this wait's length so far, `timeout`: what the caller gave it. */
static int gravidar_waits_on(gravidar_work *work, ULONGLONG elapsed, unsigned timeout) {
    if (elapsed < timeout) {
        return 1;
    }
    if (timeout < gravidar_work_state.from_ms || gravidar_step_ms(elapsed) >= gravidar_work_state.most_ms) {
        return 0;
    }
    if (!work->thread) {
        work->thread = gravidar_open_thread();
        work->first_cpu = work->cpu = work->thread ? gravidar_work_state.cpu_of(work->thread) : 0;
        work->first_ms = work->asked_ms = elapsed;
        return work->thread != NULL;
    }
    if (!work->first_cpu) {
        return gravidar_step_ms(elapsed) < gravidar_work_state.untold_ms;
    }
    const ULONGLONG gone = elapsed - work->asked_ms;
    if (gone < gravidar_work_state.ask_ms) {
        return 1;
    }
    const uint64_t cpu = gravidar_work_state.cpu_of(work->thread);
    const int works = cpu > work->cpu &&
                      (cpu - work->cpu) * GRAVIDAR_WORK_PART >= (uint64_t)gone * GRAVIDAR_TICKS_PER_MS;
    work->cpu = cpu;
    work->asked_ms = elapsed;
    work->idle = works ? 0 : work->idle + 1;
    return work->idle < GRAVIDAR_WORK_IDLE_ASKS;
}
/* The wait is over (`ok`: the pass is done): one that went on is counted, the thread's handle given back. */
static int gravidar_wait_over(gravidar_work *work, ULONGLONG elapsed, int ok) {
    if (work->thread) {
        const uint64_t cpu = gravidar_work_state.cpu_of(work->thread);
        if (ok) {
            ++gravidar_work_state.uses;
            gravidar_work_state.ms = elapsed;
            gravidar_work_state.untold = !work->first_cpu;
            gravidar_work_state.cpu_ms =
                    cpu > work->first_cpu ? (cpu - work->first_cpu) / GRAVIDAR_TICKS_PER_MS : 0;
        }
        CloseHandle(work->thread);
        work->thread = NULL;
    }
    return ok;
}
/* The tail of the GRAVIDAR_OVERLAP row, only once a wait went on: worked=waits/length ms/processor ms (or
 * 'untold'). */
static int gravidar_work_status(char *out, size_t capacity) {
    if (!gravidar_work_state.uses) {
        return 0;
    }
    status_row row = status_continue(out, capacity);
    status_key(&row, "worked");
    status_append_u64(&row, gravidar_work_state.uses);
    status_append_text(&row, "/");
    status_append_u64(&row, gravidar_work_state.ms);
    status_append_text(&row, "/");
    if (gravidar_work_state.untold) {
        status_append_text(&row, "untold");
    } else {
        status_append_u64(&row, gravidar_work_state.cpu_ms);
    }
    return status_end_or_negative(&row);
}

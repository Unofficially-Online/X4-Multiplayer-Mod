/* x4/code_protect.h: a page that runs code keeps that right while writers come and go, two writers on one page
 * are counted, and the page is back to its own protection once the last one leaves. The race: one thread runs code on
 * a page while two others restore a site each on that same page, one of them asking for PAGE_READWRITE as the stub
 * page installers do. Any fault on the page (the runner's execute fault, a writer's write fault
 * after the other one put the page back) is counted by a first vectored handler, which lets the instruction run
 * again, and fails the test. */
typedef BOOL(WINAPI *tcp_protect_fn)(LPVOID, SIZE_T, DWORD, PDWORD);
static tcp_protect_fn tcp_real; /* the system's VirtualProtect: the handler's own way back */
/* The system's VirtualProtect, below the wrapper: a protection change by another hand (X4, another module, a debugger),
 * and the call of a test's hook that stands for the system (its refusals are the system's, so the wrapper sees none of
 * that hook's calls; a refusal above the wrapper would leave a writer it never sees leave). */
static BOOL test_system_protect(void *at, SIZE_T size, DWORD protect, DWORD *old) {
    if (!tcp_real) {
        tcp_real = (tcp_protect_fn)(void (*)(void))GetProcAddress(GetModuleHandleA("kernel32.dll"),
                                                                  "VirtualProtect");
    }
    return tcp_real && tcp_real(at, size, protect, old);
}
static unsigned char *volatile tcp_page;
static volatile LONG tcp_stop, tcp_faults, tcp_run_faults, tcp_errors, tcp_wrong;
static volatile LONG64 tcp_runs;
typedef struct {
    unsigned offset, rounds;
    DWORD ask;
    unsigned changed;
} tcp_writer;

static LONG CALLBACK tcp_fault(PEXCEPTION_POINTERS e) {
    const EXCEPTION_RECORD *r = e->ExceptionRecord;
    unsigned char *page = tcp_page;
    if (r->ExceptionCode != EXCEPTION_ACCESS_VIOLATION || r->NumberParameters < 2 || !page) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    const uintptr_t at = (uintptr_t)r->ExceptionInformation[1];
    if (at < (uintptr_t)page || at >= (uintptr_t)page + 4096) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    InterlockedIncrement(&tcp_faults);
    if (r->ExceptionInformation[0] == 8) {
        InterlockedIncrement(&tcp_run_faults);
    }
    DWORD ignored;
    tcp_real(page, 4096, PAGE_EXECUTE_READWRITE, &ignored);
    return EXCEPTION_CONTINUE_EXECUTION;
}
static DWORD tcp_protection(const void *at) {
    MEMORY_BASIC_INFORMATION m;
    assert(VirtualQuery(at, &m, sizeof(m)) == sizeof(m) && m.State == MEM_COMMIT);
    return m.Protect;
}
static DWORD WINAPI tcp_runner(LPVOID unused) {
    (void)unused;
    int (*run)(void) = (int (*)(void))(void *)tcp_page;
    while (!tcp_stop) {
        if (run() != 1) {
            InterlockedIncrement(&tcp_wrong);
        }
        InterlockedIncrement64(&tcp_runs);
    }
    return 0;
}
/* One site restored again and again: the page writable, the site's 16 bytes changed by CAS, the old protection back. */
static DWORD WINAPI tcp_write(LPVOID arg) {
    tcp_writer *w = arg;
    unsigned char *site = tcp_page + w->offset;
    for (unsigned i = 0; i < w->rounds; i++) {
        DWORD old = 0, ignored;
        if (!VirtualProtect(site, 16, (i & 1) ? PAGE_EXECUTE_READWRITE : w->ask, &old)) {
            InterlockedIncrement(&tcp_errors);
            continue;
        }
        if (old != PAGE_EXECUTE_READ) {
            InterlockedIncrement(&tcp_errors); /* told the page's own protection, never a writer's */
        }
        unsigned __int128 now;
        memcpy(&now, site, 16);
        if (__sync_val_compare_and_swap((unsigned __int128 *)site, now, now ^ 1u) == now) {
            ++w->changed;
        }
        if (!VirtualProtect(site, 16, old, &ignored)) {
            InterlockedIncrement(&tcp_errors);
        }
        FlushInstructionCache(GetCurrentProcess(), site, 16);
    }
    return 0;
}
static void test_code_protect(void) {
    tcp_real = (tcp_protect_fn)(void (*)(void))GetProcAddress(GetModuleHandleA("kernel32.dll"),
                                                              "VirtualProtect");
    assert(tcp_real && tcp_real != VirtualProtect);
    unsigned char *page = VirtualAlloc(NULL, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(page);
    static const unsigned char one[6] = {0xb8, 1, 0, 0, 0, 0xc3}; /* mov eax,1; ret */
    memset(page, 0xcc, 4096);
    memcpy(page, one, sizeof(one));
    DWORD x = 0, o1 = 0, o2 = 0;
    const LONG64 raised0 = cprot_raised;
    const unsigned open0 = cprot_count;
    /* Filled while it cannot run: the calls as written. */
    assert(VirtualProtect(page, 4096, PAGE_EXECUTE_READ, &x) && x == PAGE_READWRITE &&
           tcp_protection(page) == PAGE_EXECUTE_READ);
    assert(cprot_raised == raised0 && !cprot_find((uintptr_t)page));
    /* Two writers on one page: the first opens it (PAGE_READWRITE keeps the right to run), the second is told the
     * page's own protection, the first leaving leaves it writable, the last leaving puts it back. */
    assert(VirtualProtect(page + 0x800, 16, PAGE_READWRITE, &o1) && o1 == PAGE_EXECUTE_READ);
    assert(tcp_protection(page) == PAGE_EXECUTE_READWRITE && cprot_raised == raised0 + 1);
    assert(VirtualProtect(page + 0xc00, 16, PAGE_EXECUTE_READWRITE, &o2) && o2 == PAGE_EXECUTE_READ);
    assert(cprot_find((uintptr_t)page) && cprot_find((uintptr_t)page)->writers == 2 &&
           cprot_max_writers >= 2);
    assert(VirtualProtect(page + 0x800, 16, o1, &x) && tcp_protection(page) == PAGE_EXECUTE_READWRITE);
    assert(cprot_find((uintptr_t)page)->writers == 1);
    assert(VirtualProtect(page + 0xc00, 16, o2, &x) && tcp_protection(page) == PAGE_EXECUTE_READ &&
           !cprot_find((uintptr_t)page));
    /* A page that cannot run code gets the call as written; so does a deliberate trap. */
    unsigned char *data = VirtualAlloc(NULL, 8192, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(data);
    assert(VirtualProtect(data, 8, PAGE_READONLY, &x) && x == PAGE_READWRITE &&
           tcp_protection(data) == PAGE_READONLY);
    assert(VirtualProtect(data, 8, PAGE_READWRITE, &x) && x == PAGE_READONLY &&
           tcp_protection(data) == PAGE_READWRITE);
    assert(VirtualProtect(page, 4096, PAGE_NOACCESS, &x) && x == PAGE_EXECUTE_READ &&
           tcp_protection(page) == PAGE_NOACCESS);
    assert(VirtualProtect(page, 4096, PAGE_EXECUTE_READ, &x) && x == PAGE_NOACCESS &&
           tcp_protection(page) == PAGE_EXECUTE_READ);
    /* A range over a page that runs code and one that does not: each page on its own. */
    assert(VirtualProtect(data + 4096, 4096, PAGE_EXECUTE_READ, &x));
    assert(VirtualProtect(data + 4000, 200, PAGE_READWRITE, &x) && x == PAGE_READWRITE);
    assert(tcp_protection(data) == PAGE_READWRITE && tcp_protection(data + 4096) == PAGE_EXECUTE_READWRITE);
    assert(cprot_find((uintptr_t)data + 4096) && !cprot_find((uintptr_t)data));
    assert(VirtualProtect(data + 4000, 200, PAGE_EXECUTE_READ, &x));
    assert(tcp_protection(data) == PAGE_EXECUTE_READ && tcp_protection(data + 4096) == PAGE_EXECUTE_READ &&
           !cprot_find((uintptr_t)data + 4096));
    assert(VirtualFree(data, 0, MEM_RELEASE));
    /* The freeze holds the lock for its writes (no suspended thread can hold it), and the thaw leaves it. */
    assert(pmath_freeze() && cprot_owner == GetCurrentThreadId() && cprot_depth == 1);
    assert(VirtualProtect(page + 0x800, 16, PAGE_EXECUTE_READWRITE, &o1) && o1 == PAGE_EXECUTE_READ &&
           cprot_depth == 1);
    assert(VirtualProtect(page + 0x800, 16, o1, &x));
    pmath_thaw();
    assert(!cprot_owner && !cprot_depth && tcp_protection(page) == PAGE_EXECUTE_READ);
    /* The lock if it is free, by its owner again as often as it likes. */
    assert(cprot_try_enter() && cprot_owner == GetCurrentThreadId() && cprot_depth == 1);
    assert(cprot_try_enter() && cprot_depth == 2);
    cprot_leave();
    cprot_leave();
    assert(!cprot_owner && !cprot_depth);
    /* The race: a thread runs the page's code while two threads restore a site each on it. */
    tcp_page = page;
    tcp_stop = tcp_faults = tcp_run_faults = tcp_errors = tcp_wrong = 0;
    tcp_runs = 0;
    PVOID handler = AddVectoredExceptionHandler(1, tcp_fault);
    assert(handler);
    tcp_writer writers[2] = {{0x800, 20000, PAGE_READWRITE, 0}, {0xc00, 20000, PAGE_EXECUTE_READWRITE, 0}};
    const LONG64 raised1 = cprot_raised, closed1 = cprot_closed;
    HANDLE runner = CreateThread(NULL, 0, tcp_runner, NULL, 0, NULL);
    assert(runner);
    while (tcp_runs < 1000) {
        Sleep(0);
    }
    HANDLE a = CreateThread(NULL, 0, tcp_write, &writers[0], 0, NULL),
           b = CreateThread(NULL, 0, tcp_write, &writers[1], 0, NULL);
    assert(a && b);
    assert(WaitForSingleObject(a, 60000) == WAIT_OBJECT_0 && WaitForSingleObject(b, 60000) == WAIT_OBJECT_0);
    InterlockedExchange(&tcp_stop, 1);
    assert(WaitForSingleObject(runner, 60000) == WAIT_OBJECT_0);
    CloseHandle(a);
    CloseHandle(b);
    CloseHandle(runner);
    assert(RemoveVectoredExceptionHandler(handler));
    assert(!tcp_faults && !tcp_run_faults && !tcp_errors && !tcp_wrong && tcp_runs > 1000);
    assert(writers[0].changed == 20000 && writers[1].changed == 20000);
    assert(cprot_raised - raised1 == 10000); /* writer 0's PAGE_READWRITE asks, every other round */
    assert(cprot_closed > closed1 && !cprot_find((uintptr_t)page) &&
           tcp_protection(page) == PAGE_EXECUTE_READ);
    /* 20000 changes of the low bit: each site's bytes as they were. */
    for (unsigned i = 0; i < 16; i++) {
        assert(page[0x800 + i] == 0xcc && page[0xc00 + i] == 0xcc);
    }
    char status[768];
    const int n = code_protect_status(status, sizeof(status));
    assert(cprot_count == open0 && n > 0 && strstr(status, " raised=") && strstr(status, " first_raised=") &&
           strchr(status, '@'));
    assert(code_protect_status(status, 24) == 0);
    tcp_page = NULL;
    assert(VirtualFree(page, 0, MEM_RELEASE));
}

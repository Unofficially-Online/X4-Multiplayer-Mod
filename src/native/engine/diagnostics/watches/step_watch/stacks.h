/* Step watch part, kept C: the module table, a frame's name and a thread's stack. A stack is taken with the
 * thread suspended only for GetThreadContext, then walked under SEH within the stack bounds from its TEB.
 * Included by diagnostics/watches/step_watch.h and (Rust build) its c_kept.h. */

/* qsort order of the module table: by base. */
static int swatch_module_order(const void *a, const void *b) {
    const swatch_module *x = a, *y = b;
    return x->base < y->base ? -1 : x->base > y->base;
}
/* The modules loaded now: base, end (SizeOfImage from its own headers) and name. Nothing is suspended. */
static void swatch_modules_take(void) {
    static HMODULE handles[SWATCH_MODULES];
    DWORD bytes = 0;
    HMODULE kernel = GetModuleHandleW(L"kernel32.dll");
    swatch_enum_fn enumerate = (swatch_enum_fn)(void *)GetProcAddress(kernel, "K32EnumProcessModules");
    swatch_name_fn name = (swatch_name_fn)(void *)GetProcAddress(kernel, "K32GetModuleBaseNameA");
    if (!enumerate || !name || !enumerate(GetCurrentProcess(), handles, sizeof(handles), &bytes)) {
        ++swatch_failed;
        return;
    }
    unsigned n = 0;
    InterlockedExchange(&crash_note_quiet, (LONG)GetCurrentThreadId()); /* a module unloaded meanwhile */
    for (DWORD i = 0; i < bytes / sizeof(HMODULE) && i < SWATCH_MODULES; i++) {
        const unsigned char *base = (const unsigned char *)handles[i];
        IMAGE_DOS_HEADER dos;
        IMAGE_NT_HEADERS64 nt;
        if (!read_local(base, &dos, sizeof(dos)) || dos.e_magic != IMAGE_DOS_SIGNATURE || dos.e_lfanew <= 0 ||
            dos.e_lfanew > 4096 || !read_local(base + dos.e_lfanew, &nt, sizeof(nt)) ||
            nt.Signature != IMAGE_NT_SIGNATURE) {
            continue;
        }
        swatch_module *m = &swatch_modules[n];
        m->base = (uintptr_t)base;
        m->end = m->base + nt.OptionalHeader.SizeOfImage;
        if (!name(GetCurrentProcess(), handles[i], m->name, (DWORD)sizeof(m->name))) {
            snprintf(m->name, sizeof(m->name), "m%llx", (unsigned long long)m->base);
        }
        ++n;
    }
    InterlockedExchange(&crash_note_quiet, 0);
    qsort(swatch_modules, n, sizeof(*swatch_modules), swatch_module_order);
    swatch_module_count = n;
}
/* One frame's text: an X4 9.00 RVA, module+offset, or @address. */
static int swatch_where_text(uintptr_t pc, char *out, size_t capacity) {
    const uintptr_t base = (uintptr_t)image;
    if (base && pc >= base && X4RB(base, pc) < VPL_IMAGE_SPAN) {
        return snprintf(out, capacity, "%llx", (unsigned long long)X4RB(base, pc));
    }
    unsigned lo = 0, hi = swatch_module_count;
    while (lo < hi) {
        unsigned mid = (lo + hi) / 2;
        if (swatch_modules[mid].base <= pc) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if (lo && pc < swatch_modules[lo - 1].end) {
        return snprintf(out, capacity, "%s+%llx", swatch_modules[lo - 1].name,
                        (unsigned long long)(pc - swatch_modules[lo - 1].base));
    }
    return snprintf(out, capacity, "@%llx", (unsigned long long)pc);
}
/* A handle and the TEB of thread id (the main or the UI thread; both are set by the gate). */
static int swatch_follow(swatch_thread *t, DWORD id) {
    if (!id) {
        return 0;
    }
    if (t->id == id && t->handle) {
        return 1;
    }
    if (t->handle) {
        CloseHandle(t->handle);
    }
    memset(t, 0, sizeof(*t));
    HANDLE h = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, FALSE, id);
    if (!h) {
        ++swatch_failed;
        return 0;
    }
    struct {
        LONG exit_status;
        PVOID teb;
        PVOID process, thread;
        ULONG_PTR affinity;
        LONG priority, base_priority;
    } info;
    memset(&info, 0, sizeof(info));
    if (swatch_query && swatch_query(h, 0, &info, sizeof(info), NULL) >= 0) {
        t->teb = (unsigned char *)info.teb;
    }
    t->id = id;
    t->handle = h;
    return 1;
}
/* Unwind a context (modified) over the thread's own stack: the thread runs again by now. */
static unsigned swatch_walk(CONTEXT *c, uintptr_t lo, uintptr_t hi, uintptr_t *pcs, unsigned capacity,
                            int *faulted) {
    unsigned n = 0;
    *faulted = 0;
    __try {
        while (n < capacity && c->Rip) {
            const DWORD64 pc = c->Rip;
            pcs[n++] = (uintptr_t)pc;
            if (!lo || c->Rsp < lo || c->Rsp + 8 > hi) {
                break;
            }
            DWORD64 module = 0;
            /* a return address: look up its call */
            PRUNTIME_FUNCTION fn = RtlLookupFunctionEntry(n > 1 ? pc - 1 : pc, &module, NULL);
            if (fn) {
                PVOID handler = NULL;
                DWORD64 frame = 0;
                RtlVirtualUnwind(UNW_FLAG_NHANDLER, module, pc, fn, c, &handler, &frame, NULL);
            } else {
                DWORD64 back = 0;
                if (!read_local((const void *)(uintptr_t)c->Rsp, &back, 8)) {
                    break;
                }
                c->Rip = back;
                c->Rsp += 8;
            }
            if (c->Rip && (c->Rsp < lo || c->Rsp > hi)) {
                break;
            }
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        InterlockedIncrement64(&swatch_faults);
        *faulted = 1;
    }
    return n;
}
/* One thread's stack as text into out (",>"-joined frames); 0 chars when it could not be taken.
 * "halting": another thread halts them all to write X4's code (or a page's right is being changed). The look is left
 * out: halted by each other in the same moment, the step's thread and this one stood for good, and X4 with them (two
 * games stood in step 1 behind a load, where every hook goes in anew; X4LS_STAND_MS or a short threshold looks there). */
static int swatch_stack(swatch_thread *t, char *out, size_t capacity) {
    if (!capacity) {
        return 0;
    }
    out[0] = 0;
    if (!t->handle) {
        return snprintf(out, capacity, "none");
    }
    if (t->id == GetCurrentThreadId()) {
        return snprintf(out, capacity, "self"); /* never suspend the watch itself */
    }
    if (!cprot_try_enter()) {
        return snprintf(out, capacity, "halting");
    }
    if (SuspendThread(t->handle) == (DWORD)-1) {
        cprot_leave();
        InterlockedIncrement64(&swatch_failed);
        return snprintf(out, capacity, "unsuspended");
    }
    memset(&swatch_context, 0, sizeof(swatch_context));
    swatch_context.ContextFlags = CONTEXT_CONTROL | CONTEXT_INTEGER;
    const BOOL got = GetThreadContext(t->handle, &swatch_context);
    ResumeThread(t->handle);
    cprot_leave();
    if (!got) {
        InterlockedIncrement64(&swatch_failed);
        return snprintf(out, capacity, "nocontext");
    }
    uintptr_t lo = 0, hi = 0;
    int faulted = 0;
    InterlockedExchange(&crash_note_quiet, (LONG)GetCurrentThreadId());
    /* NT_TIB StackLimit and StackBase */
    if (t->teb) {
        read_local(t->teb + 0x10, &lo, sizeof(lo));
        read_local(t->teb + 0x08, &hi, sizeof(hi));
    }
    if (lo >= hi) {
        lo = hi = 0;
    }
    const unsigned n = swatch_walk(&swatch_context, lo, hi, swatch_pcs, SWATCH_DEPTH, &faulted);
    InterlockedExchange(&crash_note_quiet, 0);
    int used = 0;
    for (unsigned i = 0; i < n && (size_t)used + 64 < capacity; i++) {
        if (i) {
            out[used++] = '>';
        }
        const int more = swatch_where_text(swatch_pcs[i], out + used, capacity - (size_t)used);
        if (more < 0 || (size_t)more >= capacity - (size_t)used) {
            break;
        }
        used += more;
    }
    if (faulted && (size_t)used + 8 < capacity) {
        used += snprintf(out + used, capacity - (size_t)used, "%sfault", used ? ">" : "");
    }
    out[used] = 0;
    InterlockedIncrement64(&swatch_samples);
    return used;
}

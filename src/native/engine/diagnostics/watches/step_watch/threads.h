/* Step watch part, kept C: every thread of the process, from one system call into a buffer of the watch's own
 * (VirtualAlloc: no heap lock), taken only for stretches past the poll period; a thread's description and
 * start; X4's asset loaders. Included by diagnostics/watches/step_watch.h and (Rust build) its c_kept.h. */

static int swatch_threads_take(swatch_ttable *table) {
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    table->n = 0;
    table->hard_faults = 0;
    table->at = now.QuadPart;
    if (!swatch_system) {
        return 0;
    }
    for (unsigned tries = 0; tries < 4; tries++) {
        if (!swatch_sysbuf) {
            if (!swatch_sysbuf_size) {
                swatch_sysbuf_size = SWATCH_SYS_FIRST;
            }
            swatch_sysbuf = VirtualAlloc(NULL, swatch_sysbuf_size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
            if (!swatch_sysbuf) {
                InterlockedIncrement64(&swatch_failed);
                return 0;
            }
        }
        ULONG need = 0;
        const LONG status = swatch_system(5, swatch_sysbuf, swatch_sysbuf_size, &need);
        if (status == (LONG)0xC0000004L) { /* STATUS_INFO_LENGTH_MISMATCH: room for more */
            VirtualFree(swatch_sysbuf, 0, MEM_RELEASE);
            swatch_sysbuf = NULL;
            const ULONG grow = (need > swatch_sysbuf_size ? need : swatch_sysbuf_size) * 2u;
            if (grow > SWATCH_SYS_MAX) {
                InterlockedIncrement64(&swatch_failed);
                return 0;
            }
            swatch_sysbuf_size = grow;
            continue;
        }
        if (status < 0) {
            InterlockedIncrement64(&swatch_failed);
            return 0;
        }
        const uint64_t pid = GetCurrentProcessId();
        for (size_t at = 0; at + 0x100 <= swatch_sysbuf_size;) {
            const unsigned char *p = swatch_sysbuf + at;
            uint32_t next = 0, count = 0, hard = 0;
            uint64_t id = 0;
            memcpy(&next, p, 4);
            memcpy(&count, p + 4, 4);
            memcpy(&hard, p + 0x10, 4);
            memcpy(&id, p + 0x50, 8);
            if (id == pid) {
                table->hard_faults = hard;
                for (uint32_t i = 0; i < count && table->n < SWATCH_THREADS; i++) {
                    const size_t entry = at + 0x100 + (size_t)i * 0x50;
                    if (entry + 0x50 > swatch_sysbuf_size) {
                        break;
                    }
                    const unsigned char *t = swatch_sysbuf + entry;
                    swatch_tinfo *o = &table->t[table->n++];
                    uint64_t tid = 0;
                    memcpy(&o->kernel, t, 8);
                    memcpy(&o->user, t + 8, 8);
                    memcpy(&tid, t + 0x30, 8);
                    o->id = (DWORD)tid;
                    memcpy(&o->switches, t + 0x40, 4);
                    memcpy(&o->state, t + 0x44, 4);
                    memcpy(&o->wait, t + 0x48, 4);
                }
                InterlockedIncrement64(&swatch_thread_takes);
                return 1;
            }
            if (!next) {
                break;
            }
            at += next;
        }
        return 0;
    }
    return 0;
}
/* A thread's description (ThreadNameInformation, 38, into the watch's own buffer) as one word; '-' none. */
static void swatch_thread_name(HANDLE h, char *out, size_t capacity) {
    static unsigned char buffer[600];
    ULONG got = 0;
    size_t n = 0;
    if (capacity < 2) {
        return;
    }
    out[0] = 0;
    if (h && swatch_query && swatch_query(h, 38, buffer, sizeof(buffer), &got) >= 0) {
        USHORT bytes = 0;
        const WCHAR *text = NULL;
        memcpy(&bytes, buffer, 2);
        memcpy(&text, buffer + 8, 8);
        const unsigned char *from = (const unsigned char *)text;
        if (text && from >= buffer && from + bytes <= buffer + sizeof(buffer)) {
            for (size_t i = 0; i < bytes / 2u && n + 1 < capacity && n < 40; i++) {
                WCHAR c = text[i];
                out[n++] = c > 32 && c < 127 && c != '=' ? (char)c : '_';
            }
        }
    }
    if (!n) {
        out[n++] = '-';
    }
    out[n] = 0;
}
/* Its start address (ThreadQuerySetWin32StartAddress, 9) as swatch_where_text names it. */
static void swatch_thread_start(HANDLE h, char *out, size_t capacity) {
    void *start = NULL;
    if (!h || !swatch_query || swatch_query(h, 9, &start, sizeof(start), NULL) < 0 || !start) {
        snprintf(out, capacity, "-");
        return;
    }
    swatch_where_text((uintptr_t)start, out, capacity);
}
/* X4's asset loader threads ('Asset...') and the thread that reads their files ('Async File Loader', which they
 * sleep for), by their description, at each gate start. */
static void swatch_loaders_find(void) {
    swatch_loader_count = 0;
    if (!swatch_threads_take(&swatch_tnow)) {
        return;
    }
    for (unsigned i = 0; i < swatch_tnow.n && swatch_loader_count < SWATCH_LOADERS; i++) {
        HANDLE h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, FALSE, swatch_tnow.t[i].id);
        char name[48];
        if (!h) {
            continue;
        }
        swatch_thread_name(h, name, sizeof(name));
        CloseHandle(h);
        if (!strncmp(name, "Asset", 5) || !strcmp(name, "Async_File_Loader")) {
            swatch_loader_ids[swatch_loader_count++] = swatch_tnow.t[i].id;
        }
    }
}
/* ---- A stand: who is waited for ----
 * One STEP_HANG_STAND row for a stretch of SWATCH_STAND_MS or longer, whatever the threshold of the samples: every thread a step may wait
 * for (the pathing pass's, its helpers, the radar's, the octree's), awake or asleep, and every thread of X4 that is ready and has no
 * processor. All states are of one look, taken before anything else is asked. Then the one that is waited for: a helper without work sleeps
 * where the others sleep, so a sleeping thread whose stack no other one has gets a STEP_HANG_WAITED row.
 * A test game may ask for shorter ones, X4LS_STAND_MS=250 to 999: which PC's thread held a pass for half a second. Its row ends with
 * step=, the stack of the step's own thread, for which the main thread waits in X4's main loop. */
#define SWATCH_STAND_TAIL 1000u /* bytes of the row kept free for its end, the main thread's stack (and as many for the step's) */
#define SWATCH_STAND_NAMED 2400u /* and for the threads a step may wait for, before one that is only ready */
static size_t swatch_stand_room = 8192; /* the row's bytes; a test takes fewer */
static int64_t swatch_stand_of; /* the stretch that has its row (the watch thread) */
static unsigned swatch_stand_rows;
static unsigned swatch_stand_ms; /* from how long on; 0: not asked yet (the watch thread) */
static unsigned swatch_stand_from(void) {
    if (!swatch_stand_ms) {
        char value[8];
        const DWORD got = GetEnvironmentVariableA("X4LS_STAND_MS", value, sizeof(value));
        const unsigned long ms = got && got < sizeof(value) ? strtoul(value, NULL, 10) : 0;
        swatch_stand_ms = ms >= SWATCH_PERIOD_MS && ms < SWATCH_STAND_MS ? (unsigned)ms : SWATCH_STAND_MS;
    }
    return swatch_stand_ms;
}
/* The threads a step may wait for, by the names X4 gives them. */
static int swatch_stand_wanted(const char *name) {
    static const char *const names[] = {"Pathing", "JobThread", "Gravidar", "Octree"};
    for (unsigned i = 0; i < sizeof(names) / sizeof(*names); i++) {
        if (!strncmp(name, names[i], strlen(names[i]))) {
            return 1;
        }
    }
    return 0;
}
/* A thread's processor mask (ThreadBasicInformation, as in swatch_follow); 0 unknown. */
static uint64_t swatch_stand_mask(HANDLE h) {
    uint64_t info[6] = {0};
    return h && swatch_query && swatch_query(h, 0, info, sizeof(info), NULL) >= 0 ? info[4] : 0;
}
static void swatch_stand(int64_t since, uint64_t age) {
    static char line[8192], stacks[SWATCH_STAND_STACKS][720];
    static struct {
        DWORD id;
        char name[48];
    } asleep[SWATCH_STAND_STACKS];
    if (!since || age < swatch_stand_from() || swatch_stand_of == since) {
        return;
    }
    swatch_stand_of = since;
    if (swatch_stand_rows >= SWATCH_HANGS || !swatch_threads_take(&swatch_tnow)) {
        return;
    }
    ++swatch_stand_rows;
    char at[40];
    swatch_wall(at, sizeof(at));
    /* the growth since the stretch's first look, when it had one */
    const int based = swatch_tlast_set && swatch_tbase_since == since;
    LARGE_INTEGER f;
    QueryPerformanceFrequency(&f);
    const uint64_t interval_ms =
            based && f.QuadPart > 0 ? (uint64_t)((swatch_tnow.at - swatch_tlast.at) * 1000 / f.QuadPart) : 0;
    const unsigned long long tick = stats.issued;
    int n = snprintf(line, sizeof(line),
                     "[X4LAN] NATIVE_GATE STEP_HANG_STAND tick=%llu ms=%llu at=%s from=%u where=%ld path_pass=%ld "
                     "radar=%d interval_ms=%llu threads=",
                     tick, (unsigned long long)age, at, swatch_stand_from(), InterlockedCompareExchange(&swatch_where, 0, 0),
                     InterlockedCompareExchange(&path_pass_open, 0, 0), gravidar_pending ? 1 : 0,
                     (unsigned long long)interval_ms);
    unsigned named = 0, slept = 0, ready = 0, left = 0;
    const int with_step = swatch_stand_from() < SWATCH_STAND_MS; /* a test game's row */
    const size_t tail = with_step ? 2 * SWATCH_STAND_TAIL : SWATCH_STAND_TAIL;
    const DWORD self = GetCurrentThreadId();
    for (unsigned i = 0; i < swatch_tnow.n; i++) {
        const swatch_tinfo *t = &swatch_tnow.t[i], *b = NULL;
        const int waits = t->state == 1 || t->state == 7; /* ready, deferred ready: no processor */
        if (t->id == self) {
            continue;
        }
        HANDLE h = OpenThread(THREAD_QUERY_INFORMATION, FALSE, t->id);
        char name[48];
        swatch_thread_name(h, name, sizeof(name));
        const int wanted = swatch_stand_wanted(name);
        if (wanted || waits) {
            for (unsigned k = 0; based && k < swatch_tlast.n; k++) {
                if (swatch_tlast.t[k].id == t->id) {
                    b = &swatch_tlast.t[k];
                    break;
                }
            }
            const uint64_t cpu_ms = b ? (t->kernel + t->user - b->kernel - b->user) / 10000 : 0;
            ready += (unsigned)waits;
            /* name:id:state/wait reason:priority:processors:+cpu ms:+switches; what finds no room is counted in left= */
            const int more = n < 0 || (size_t)n + 160 + tail + (wanted ? 0 : SWATCH_STAND_NAMED) > swatch_stand_room
                                     ? -1
                                     : snprintf(line + n, sizeof(line) - (size_t)n,
                                                "%s%s:%lu:%u/%u:%d:%llx:+%llu:+%u", named ? "," : "",
                                                name, (unsigned long)t->id, t->state, t->wait,
                                                h ? GetThreadPriority(h) : 99,
                                                (unsigned long long)swatch_stand_mask(h),
                                                (unsigned long long)cpu_ms, b ? t->switches - b->switches : 0);
            if (more < 0) {
                ++left;
            } else {
                n += more;
                ++named;
            }
            /* not one of those that go round */
            if (wanted && cpu_ms * 4 <= interval_ms && slept < SWATCH_STAND_STACKS) {
                asleep[slept].id = t->id;
                memcpy(asleep[slept++].name, name, sizeof(name));
            }
        }
        if (h) {
            CloseHandle(h);
        }
    }
    if (n < 0) {
        return;
    }
    n += snprintf(line + n, sizeof(line) - (size_t)n, "%s ready=%u left=%u main=", named ? "" : "-", ready,
                  left);
    swatch_follow(&swatch_threads[0], main_thread);
    n += swatch_stack(&swatch_threads[0], line + n, 900);
    if (with_step) {
        n += snprintf(line + n, sizeof(line) - (size_t)n, " step=");
        swatch_follow(&swatch_threads[1], ui_thread);
        n += swatch_stack(&swatch_threads[1], line + n, 900);
    }
    n += snprintf(line + n, sizeof(line) - (size_t)n, "\r\n");
    crash_note_write(line, n);
    for (unsigned i = 0; i < slept; i++) {
        swatch_thread t;
        memset(&t, 0, sizeof(t));
        stacks[i][0] = 0;
        if (swatch_follow(&t, asleep[i].id)) {
            swatch_stack(&t, stacks[i], sizeof(stacks[i]));
        }
        if (t.handle) {
            CloseHandle(t.handle);
        }
    }
    for (unsigned i = 0, rows = 0; i < slept && rows < 6; i++) {
        unsigned same = 0;
        for (unsigned k = 0; k < slept; k++) {
            same += k != i && !strcmp(stacks[i], stacks[k]);
        }
        if (same || !stacks[i][0]) {
            continue;
        }
        ++rows;
        n = snprintf(line, sizeof(line), "[X4LAN] NATIVE_GATE STEP_HANG_WAITED tick=%llu name=%s id=%lu stack=%s\r\n", tick,
                     asleep[i].name, (unsigned long)asleep[i].id, stacks[i]);
        crash_note_write(line, n);
    }
}

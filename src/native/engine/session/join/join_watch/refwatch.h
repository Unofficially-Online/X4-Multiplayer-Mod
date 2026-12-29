/* Join watch part: REFWATCH, hardware write and execution breakpoints on watched fields. Included by
 * session/join/join_watch.h only. */

/* ---- REFWATCH (diagnostic) ---- */

/* JOIN_REFWATCH (with the watch, both sides): who writes a watched field, by default the reference counts of
 * the first four watched objects. From the dump after T+1 to the end of the watch span each field has a
 * hardware write breakpoint on every thread. The vectored handler records the tick, the slot, the value, the
 * instruction and six callers, and continues; JOIN_REFWATCH rows at each dump. Limits: the exception round
 * trips cost time on the writing threads. */
#ifndef JOIN_OWN_PLATFORM
#include <tlhelp32.h>
#endif
#define JOIN_RW_SET 0xE04A5257u
#define JOIN_RW_ROWS 16384u
#define JOIN_RW_CHAIN 6u
#define JOIN_RW_PEEK 0x80u
typedef struct {
    uint64_t tick;
    uint32_t slot, count;
    uint64_t rip;
    uint64_t chain[JOIN_RW_CHAIN];
    uint64_t value;
    uint64_t regs[4];
    uint64_t regs2[2];
    uint32_t xmm[4];
    uint32_t peek_len;
    unsigned char peek[JOIN_RW_PEEK];
} join_rw_row;
/* regs: rax, rbx, r12, r13; an execution breakpoint's row adds regs2 (rsi, rcx) and the low lane of
 * xmm0..xmm3 (a float argument or result) */
/* native_gate_join_refwatch = {'<portable>:<deref>/<deref>:<offset>:<len>', ...} (hex; up to four; the derefs
 * may be empty; len 1, 2, 4 or 8): watch that field instead (object -> *(object+deref) ... -> +offset).
 * Without it: the first four watched objects' counts. The portable ID must also be in native_gate_join_watch.
 */
typedef struct {
    uint64_t portable;
    uint32_t nderef, deref[3], offset, len;
} join_rw_spec_t;
static join_rw_spec_t join_rw_spec[4];
static uint32_t join_rw_nspec;
static uint32_t join_rw_len[4];
/* an execution breakpoint (the pseudo ID fffffffffffffffe: the image, offset = RVA, len 1) */
static unsigned char join_rw_exec[4];
/* An execution breakpoint's filter: 'fffffffffffffffe:<k>:<rva>:1' keeps only the hits where a general
 * register holds watched object k's pointer (1-based), its controller or that controller's Agent, taken when
 * the watch arms. Without <k>: every hit. The filtered-out hits still cost the exception. */
static uintptr_t join_rw_match[4][3];
/* native_gate_join_refwatch_peek = {'<slot>:<reg>:<offset>[*<offset2>]:<len>', ...} (slot 0..3, the field's
 * position in native_gate_join_refwatch; reg rax .. r15; offset hex, a leading '-' below the register; with
 * *offset2 the qword there is a pointer and the copy starts at it plus offset2; len hex 1 .. 80): that
 * execution breakpoint's rows also copy len bytes, read in the handler at the hit, printed as peek= (hex,
 * memory order; 'x' when unreadable). */
typedef struct {
    uint32_t reg, len, deref, offset2;
    int64_t offset;
} join_rw_peek_t;
static join_rw_peek_t join_rw_peek[4];
/* native_gate_join_refwatch_at = n: with the watch, the fields are armed from the boundary of step n-1 on
 * (both sides), not at T, so unfiltered execution breakpoints on a busy path keep their rows for the steps
 * that matter. The watch stays armed past native_gate_join_watch_span: from n-1 to n-1+JOIN_RW_AT_STEPS each
 * boundary refreshes the watched objects, re-arms every 10 steps and prints the new rows, without the
 * JOIN_WATCH dumps. */
/* long enough for a split that lands at another step from run to run; a field written twice a step fills
 * 4,800 of the 16,384 rows */
#define JOIN_RW_AT_STEPS 2400u
static uint64_t join_rw_at;

/* ---- Parsing the switches ---- */

static int join_rw_peek_add(const char *text, size_t length) { /* 1 set, 0 refused */
    static const char *const regs[16] = {"rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp",
                                         "r8",  "r9",  "r10", "r11", "r12", "r13", "r14", "r15"};
    char buf[48];
    if (!text || length < 8u || length >= sizeof(buf)) {
        return 0;
    }
    memcpy(buf, text, length);
    buf[length] = 0;
    if (buf[0] < '0' || buf[0] > '3' || buf[1] != ':') {
        return 0;
    }
    const unsigned slot = (unsigned)(buf[0] - '0');
    char *p = buf + 2, *colon = strchr(p, ':');
    if (!colon) {
        return 0;
    }
    *colon = 0;
    unsigned reg = 16u;
    for (unsigned r = 0; r < 16u; r++) {
        if (!strcmp(p, regs[r])) {
            reg = r;
            break;
        }
    }
    if (reg >= 16u) {
        return 0;
    }
    p = colon + 1;
    int negative = 0;
    if (*p == '-') {
        negative = 1;
        ++p;
    }
    uint64_t v = 0;
    int digits = 0;
    for (; *p && *p != ':' && *p != '*'; p++) {
        const char c = *p;
        const unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                           : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                                  : 16u;
        if (d > 15u || ++digits > 8) {
            return 0;
        }
        v = v << 4 | d;
    }
    if (!digits) {
        return 0;
    }
    const int64_t offset = negative ? -(int64_t)v : (int64_t)v;
    uint32_t deref = 0, offset2 = 0;
    if (*p == '*') {
        deref = 1;
        digits = 0;
        for (++p; *p && *p != ':'; p++) {
            const char c = *p;
            const unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                               : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                                      : 16u;
            if (d > 15u || ++digits > 6) {
                return 0;
            }
            offset2 = offset2 << 4 | d;
        }
        if (!digits) {
            return 0;
        }
    }
    if (*p != ':') {
        return 0;
    }
    uint64_t n = 0;
    digits = 0;
    for (++p; *p; p++) {
        const char c = *p;
        const unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                           : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                                  : 16u;
        if (d > 15u || ++digits > 2) {
            return 0;
        }
        n = n << 4 | d;
    }
    if (!digits || !n || n > JOIN_RW_PEEK) {
        return 0;
    }
    join_rw_peek[slot].reg = reg;
    join_rw_peek[slot].offset = offset;
    join_rw_peek[slot].len = (uint32_t)n;
    join_rw_peek[slot].deref = deref;
    join_rw_peek[slot].offset2 = offset2;
    return 1;
}
static int join_rw_add(const char *text, size_t length) { /* 1 added, 0 refused */
    join_rw_spec_t s;
    memset(&s, 0, sizeof(s));
    size_t i = 0;
    unsigned field = 0;
    uint64_t v = 0;
    int digits = 0;
    for (; i <= length; i++) {
        const char c = i < length ? text[i] : ':';
        const unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                           : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                           : c >= 'A' && c <= 'F' ? (unsigned)(c - 'A' + 10)
                                                  : 16u;
        if (d < 16u) {
            v = v << 4 | d;
            ++digits;
            if (digits > 16) {
                return 0;
            }
            continue;
        }
        if (c == '/' && field == 1u) {
            if (!digits || s.nderef >= 3u) {
                return 0;
            }
            s.deref[s.nderef++] = (uint32_t)v;
            v = 0;
            digits = 0;
            continue;
        }
        if (c != ':') {
            return 0;
        }
        if (field == 0u) {
            if (digits != 16) {
                return 0;
            }
            s.portable = v;
        } else if (field == 1u) {
            if (digits) {
                if (s.nderef >= 3u) {
                    return 0;
                }
                s.deref[s.nderef++] = (uint32_t)v;
            }
        } else if (field == 2u) {
            if (!digits) {
                return 0;
            }
            s.offset = (uint32_t)v;
        } else if (field == 3u) {
            if (v != 1u && v != 2u && v != 4u && v != 8u) {
                return 0;
            }
            s.len = (uint32_t)v;
        } else {
            return 0;
        }
        ++field;
        v = 0;
        digits = 0;
    }
    if (field != 4u || !s.portable || !s.len || (s.offset & (s.len - 1u))) {
        return 0; /* the end closes field 3 */
    }
    for (uint32_t k = 0; k < join_rw_nspec; k++) {
        if (!memcmp(&join_rw_spec[k], &s, sizeof(s))) {
            return 1; /* the probe's config again (a UI reload) */
        }
    }
    if (join_rw_nspec >= 4u) {
        return 0;
    }
    join_rw_spec[join_rw_nspec++] = s;
    return 1;
}

/* ---- The breakpoints and their handler ---- */

static join_rw_row join_rw_rows[JOIN_RW_ROWS];
static volatile LONG join_rw_n, join_rw_shown;
static volatile LONG64 join_rw_dropped, join_rw_strays, join_rw_threads, join_rw_failed;
static volatile uintptr_t join_rw_addr[4];
static void *join_rw_veh_handle;
#ifndef JOIN_OWN_PLATFORM
static DWORD64 join_rw_dr7(void) {
    DWORD64 dr7 = 0;
    for (unsigned i = 0; i < 4u; i++) {
        if (join_rw_addr[i]) { /* local enable, write; LEN 00 1 byte, 01 2, 11 4, 10 8 */
            const unsigned len = join_rw_len[i] == 1u   ? 0u
                                 : join_rw_len[i] == 2u ? 1u
                                 : join_rw_len[i] == 8u ? 2u
                                                        : 3u;
            if (join_rw_exec[i]) {
                /* RW 00 execute, LEN 00 */
                dr7 |= 1ull << (2u * i);
                continue;
            }
            dr7 |= (1ull << (2u * i)) | (1ull << (16u + 4u * i)) | ((DWORD64)len << (18u + 4u * i));
        }
    }
    return dr7;
}
static void join_rw_load(CONTEXT *c) {
    /* else the raised exception's continue drops them */
    c->ContextFlags |= CONTEXT_DEBUG_REGISTERS;
    c->Dr0 = join_rw_addr[0];
    c->Dr1 = join_rw_addr[1];
    c->Dr2 = join_rw_addr[2];
    c->Dr3 = join_rw_addr[3];
    c->Dr6 = 0;
    c->Dr7 = join_rw_dr7();
}
static LONG CALLBACK join_rw_veh(EXCEPTION_POINTERS *e) {
    CONTEXT *c = e->ContextRecord;
    const DWORD code = e->ExceptionRecord->ExceptionCode;
    if (code == JOIN_RW_SET) {
        join_rw_load(c);
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    if (code != EXCEPTION_SINGLE_STEP) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    const DWORD64 hit = c->Dr6 & 0xfu;
    unsigned slot = 4u;
    for (unsigned i = 0; i < 4u; i++) {
        if ((hit >> i) & 1u && join_rw_addr[i]) {
            slot = i;
            break;
        }
    }
    if (slot >= 4u) {
        if (c->Dr7 == join_rw_dr7() && c->Dr7) {
            InterlockedIncrement64(&join_rw_strays);
            c->Dr6 = 0;
            return EXCEPTION_CONTINUE_EXECUTION;
        }
        return EXCEPTION_CONTINUE_SEARCH;
    }
    if (join_rw_exec[slot] && join_rw_match[slot][0]) {
        const DWORD64 g[] = {c->Rax, c->Rbx, c->Rcx, c->Rdx, c->Rsi, c->Rdi, c->R8,
                             c->R9,  c->R10, c->R11, c->R12, c->R13, c->R14, c->R15};
        int mine = 0;
        for (unsigned q = 0; q < sizeof(g) / sizeof(*g) && !mine; q++) {
            for (unsigned m = 0; m < 3u; m++) {
                if (join_rw_match[slot][m] && g[q] == join_rw_match[slot][m]) {
                    mine = 1;
                    break;
                }
            }
        }
        if (!mine) {
            c->Dr6 = 0;
            c->EFlags |= 0x10000u;
            return EXCEPTION_CONTINUE_EXECUTION;
        }
    }
    const LONG k = InterlockedIncrement(&join_rw_n) - 1;
    if (k < (LONG)JOIN_RW_ROWS) {
        join_rw_row *r = &join_rw_rows[k];
        uint64_t v = 0;
        const uint32_t len = join_rw_len[slot] ? join_rw_len[slot] : 4u;
        r->tick = stats.issued;
        r->slot = slot;
        r->rip = c->Rip;
        if (join_rw_exec[slot]) {
            r->value = c->Rax;
            r->count = (uint32_t)c->R13;
        } else if (join_read((void *)join_rw_addr[slot], &v, len)) {
            r->value = v;
            r->count = (uint32_t)v;
        } else {
            r->value = ~0ull;
            r->count = 0xffffffffu;
        }
        r->regs[0] = c->Rax;
        r->regs[1] = c->Rbx;
        r->regs[2] = c->R12;
        r->regs[3] = c->R13;
        r->regs2[0] = c->Rsi;
        r->regs2[1] = c->Rcx;
        for (unsigned x = 0; x < 4u; x++) {
            memcpy(&r->xmm[x], &c->FltSave.XmmRegisters[x], 4);
        }
        r->peek_len = 0;
        if (join_rw_exec[slot] && join_rw_peek[slot].len) {
            DWORD64 base = 0;
            switch (join_rw_peek[slot].reg) {
                case 0:
                    base = c->Rax;
                    break;
                case 1:
                    base = c->Rbx;
                    break;
                case 2:
                    base = c->Rcx;
                    break;
                case 3:
                    base = c->Rdx;
                    break;
                case 4:
                    base = c->Rsi;
                    break;
                case 5:
                    base = c->Rdi;
                    break;
                case 6:
                    base = c->Rbp;
                    break;
                case 7:
                    base = c->Rsp;
                    break;
                case 8:
                    base = c->R8;
                    break;
                case 9:
                    base = c->R9;
                    break;
                case 10:
                    base = c->R10;
                    break;
                case 11:
                    base = c->R11;
                    break;
                case 12:
                    base = c->R12;
                    break;
                case 13:
                    base = c->R13;
                    break;
                case 14:
                    base = c->R14;
                    break;
                default:
                    base = c->R15;
                    break;
            }
            DWORD64 at = base + (DWORD64)join_rw_peek[slot].offset;
            int ok = 1;
            if (join_rw_peek[slot].deref) {
                uint64_t q = 0;
                ok = join_read((const void *)(uintptr_t)at, &q, 8) && q;
                at = q + join_rw_peek[slot].offset2;
            }
            if (ok && join_read((const void *)(uintptr_t)at, r->peek, join_rw_peek[slot].len)) {
                r->peek_len = join_rw_peek[slot].len;
            } else {
                r->peek_len = ~0u;
            }
        }
        CONTEXT u = *c;
        for (unsigned f = 0; f < JOIN_RW_CHAIN; f++) {
            DWORD64 base = 0;
            PVOID data = NULL;
            DWORD64 frame = 0;
            PRUNTIME_FUNCTION fn = RtlLookupFunctionEntry(u.Rip, &base, NULL);
            if (fn) {
                RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, u.Rip, fn, &u, &data, &frame, NULL);
            } else {
                DWORD64 ret = 0;
                if (!join_read((void *)u.Rsp, &ret, 8)) {
                    break;
                }
                u.Rip = ret;
                u.Rsp += 8;
            }
            r->chain[f] = u.Rip;
            if (!u.Rip) {
                break;
            }
        }
    } else {
        InterlockedIncrement64(&join_rw_dropped);
    }
    c->Dr6 = 0;
    if (join_rw_exec[slot]) {
        c->EFlags |= 0x10000u; /* RF: run the instruction once without the breakpoint */
    }
    return EXCEPTION_CONTINUE_EXECUTION;
}
/* The debug registers of every thread of the process to join_rw_addr. */
static void join_rw_apply(void) {
    const DWORD self = GetCurrentThreadId(), pid = GetCurrentProcessId();
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
    if (snap != INVALID_HANDLE_VALUE) {
        THREADENTRY32 te;
        te.dwSize = sizeof(te);
        for (BOOL more = Thread32First(snap, &te); more; more = Thread32Next(snap, &te)) {
            if (te.th32OwnerProcessID != pid || te.th32ThreadID == self) {
                continue;
            }
            HANDLE h = OpenThread(THREAD_GET_CONTEXT | THREAD_SET_CONTEXT | THREAD_SUSPEND_RESUME, FALSE,
                                  te.th32ThreadID);
            if (!h) {
                InterlockedIncrement64(&join_rw_failed);
                continue;
            }
            cprot_enter(); /* nobody halts all threads meanwhile (code_protect.h); this one must not be left out */
            if (SuspendThread(h) != (DWORD)-1) {
                CONTEXT c;
                memset(&c, 0, sizeof(c));
                c.ContextFlags = CONTEXT_DEBUG_REGISTERS;
                if (GetThreadContext(h, &c)) {
                    join_rw_load(&c);
                    if (SetThreadContext(h, &c)) {
                        InterlockedIncrement64(&join_rw_threads);
                    } else {
                        InterlockedIncrement64(&join_rw_failed);
                    }
                } else {
                    InterlockedIncrement64(&join_rw_failed);
                }
                ResumeThread(h);
            } else {
                InterlockedIncrement64(&join_rw_failed);
            }
            cprot_leave();
            CloseHandle(h);
        }
        CloseHandle(snap);
    }
    /* this thread: the handler loads the registers into the context it continues */
    RaiseException(JOIN_RW_SET, 0, 0, NULL);
}
#endif

/* ---- Arming ---- */

static void join_rw_arm(int on) {
#ifndef JOIN_OWN_PLATFORM
    if (on && !join_rw_veh_handle) {
        join_rw_veh_handle = AddVectoredExceptionHandler(1, join_rw_veh);
    }
    if (!join_rw_veh_handle) {
        return;
    }
    for (unsigned i = 0; i < 4u; i++) {
        uintptr_t a = 0;
        uint32_t len = 4u;
        if (on && join_rw_nspec) {
            if (i < join_rw_nspec) {
                const join_rw_spec_t *s = &join_rw_spec[i];
                unsigned char *o = NULL;
                memset(join_rw_match[i], 0, sizeof(join_rw_match[i]));
                if (s->portable == ~0ull) {
                    o = join_jobe_engine(); /* the pseudo ID ffffffffffffffff: the job engine (JOIN_JOBQ) */
                } else if (s->portable == ~1ull) {
                    /* fffffffffffffffe: the image (an execution breakpoint); its derefs field is the filter
                     */
                    o = (unsigned char *)image;
                    if (s->nderef && s->deref[0] && s->deref[0] <= join_watch.n &&
                        join_watch.object[s->deref[0] - 1u]) {
                        unsigned char *w = join_watch.object[s->deref[0] - 1u], *ctl = NULL, *agt = NULL;
                        join_rw_match[i][0] = (uintptr_t)w;
                        if (join_read(w + 0x200, &ctl, 8) && ctl) {
                            join_rw_match[i][1] = (uintptr_t)ctl;
                            if (join_read(ctl + 0x40, &agt, 8) && agt) {
                                join_rw_match[i][2] = (uintptr_t)agt;
                            }
                        }
                    }
                }
                for (unsigned w = 0; w < join_watch.n && !o; w++) {
                    if (join_watch.portable[w] == s->portable) {
                        o = join_watch.object[w];
                        break;
                    }
                }
                for (uint32_t d = 0; o && s->portable != ~1ull && d < s->nderef; d++) {
                    unsigned char *p = NULL;
                    o = join_read(o + s->deref[d], &p, 8) ? p : NULL;
                }
                if (o) {
                    a = (uintptr_t)(o + s->offset);
                }
                len = s->len;
                join_rw_exec[i] = s->portable == ~1ull;
            }
        } else if (on && i < join_watch.n && join_watch.object[i]) {
            a = (uintptr_t)(join_watch.object[i] + 0x40);
        }
        join_rw_addr[i] = a;
        join_rw_len[i] = len;
    }
    join_rw_apply();
#else
    (void)on;
#endif
}

/* ---- During the joiner's load ---- */

/* With native_gate_join_ids: the watched objects' counts from the moment the ID load gives each its session
 * ID, on the loading thread, so the load's own references show. join_rw_load_prepare maps the first four
 * watched portable IDs to the session's runtime IDs from the package. With JOIN_REFWATCH fields (no
 * dereference): each field's object by its portable or session runtime ID, the field itself watched from that
 * moment. */
static uint64_t join_rw_from;
static uint32_t join_rw_early_found; /* native_gate_join_refwatch_from (join_rw_early_probe) */
static uint64_t join_rw_load_runtime[4];
static volatile LONG64 join_rw_load_calls, join_rw_load_hits;
static uint32_t join_rw_load_prepared;
static void join_rw_load_prepare(const join_tables *t) {
    for (unsigned i = 0; i < 4u; i++) {
        join_rw_load_runtime[i] = 0;
        if (join_rw_nspec) { /* the fields' objects (no dereference in the load) */
            if (i >= join_rw_nspec || join_rw_spec[i].nderef) {
                continue;
            }
            const uint64_t want = join_rw_spec[i].portable;
            for (uint32_t k = 0; k < t->nids; k++) {
                if (t->ids[k].portable == want || t->ids[k].runtime == want) {
                    join_rw_load_runtime[i] = t->ids[k].runtime;
                    ++join_rw_load_prepared;
                    break;
                }
            }
            continue;
        }
        if (i >= join_watch.n) {
            continue; /* default mode: the watched objects' counts */
        }
        for (uint32_t k = 0; k < t->nids; k++) {
            if (t->ids[k].portable == join_watch.portable[i]) {
                join_rw_load_runtime[i] = t->ids[k].runtime;
                ++join_rw_load_prepared;
                break;
            }
        }
    }
}
static void join_rw_load_hit(void *object, uint64_t id) {
#ifndef JOIN_OWN_PLATFORM
    InterlockedIncrement64(&join_rw_load_calls);
    for (unsigned i = 0; i < 4u; i++) {
        if (!join_rw_load_runtime[i] || join_rw_load_runtime[i] != id) {
            continue;
        }
        InterlockedIncrement64(&join_rw_load_hits);
        if (!join_rw_veh_handle) {
            join_rw_veh_handle = AddVectoredExceptionHandler(1, join_rw_veh);
        }
        if (!join_rw_veh_handle) {
            return;
        }
        if (join_rw_nspec) {
            join_rw_addr[i] = (uintptr_t)object + join_rw_spec[i].offset;
            join_rw_len[i] = join_rw_spec[i].len;
        } else {
            join_rw_addr[i] = (uintptr_t)object + 0x40u;
            join_rw_len[i] = 4u;
        }
        /* the loading thread; the others from the admission on (side k) */
        RaiseException(JOIN_RW_SET, 0, 0, NULL);
    }
#else
    (void)object;
    (void)id;
#endif
}

/* ---- The rows ---- */

static size_t join_rw_rows_text(char *out, size_t cap, char side, uint64_t tick) {
    size_t at = 0;
    LONG n = join_rw_n;
    if (n > (LONG)JOIN_RW_ROWS) {
        n = (LONG)JOIN_RW_ROWS;
    }
    const uintptr_t lo = (uintptr_t)image, hi = (uintptr_t)X4P(JOIN_FLIGHT_IMAGE);
    for (LONG k = join_rw_shown; k < n && at + 720u < cap; k++) {
        const join_rw_row *r = &join_rw_rows[k];
        const uint64_t who = join_rw_nspec ? (r->slot < join_rw_nspec ? join_rw_spec[r->slot].portable : 0u)
                                           : join_watch.portable[r->slot];
        at += (size_t)snprintf(
                out + at, cap - at,
                "[X4LAN] NATIVE_GATE JOIN_REFWATCH side=%c tick=%llu at=%llu id=%llx slot=%u count=%u value=%llx rip=",
                side, (unsigned long long)tick, (unsigned long long)r->tick, (unsigned long long)who, r->slot,
                r->count, (unsigned long long)r->value);
        for (unsigned f = 0; f <= JOIN_RW_CHAIN; f++) {
            const uint64_t a = f ? r->chain[f - 1] : r->rip;
            if (f && !a) {
                break;
            }
            if (a >= lo && a < hi) {
                at += (size_t)snprintf(out + at, cap - at, "%s%x", f ? "," : "", (unsigned)(X4R(a)));
            } else {
                at += (size_t)snprintf(out + at, cap - at, "%sx%x", f ? "," : "", (unsigned)a);
            }
        }
        if (join_rw_nspec && r->slot < join_rw_nspec && join_rw_spec[r->slot].portable == ~1ull) {
            at += (size_t)snprintf(out + at, cap - at, " regs=%llx,%llx,%llx,%llx",
                                   (unsigned long long)r->regs[0], (unsigned long long)r->regs[1],
                                   (unsigned long long)r->regs[2], (unsigned long long)r->regs[3]);
        }
        if (join_rw_nspec && r->slot < join_rw_nspec && join_rw_spec[r->slot].portable == ~1ull) {
            at += (size_t)snprintf(out + at, cap - at, " regs2=%llx,%llx xmm=%08x,%08x,%08x,%08x",
                                   (unsigned long long)r->regs2[0], (unsigned long long)r->regs2[1],
                                   r->xmm[0], r->xmm[1], r->xmm[2], r->xmm[3]);
            /* rbx_obj= and rsi_obj=: what the two registers point at, keyed as the watch keys a component,
             * with its vtable RVA (0: none in the image), read at the dump, not in the handler */
            uintptr_t vb = 0, vs = 0;
            (void)join_read((const void *)(uintptr_t)r->regs[1], &vb, 8);
            (void)join_read((const void *)(uintptr_t)r->regs2[0], &vs, 8);
            at += (size_t)snprintf(
                    out + at, cap - at, " rbx_obj=%llx/%x rsi_obj=%llx/%x",
                    (unsigned long long)join_watch_key((unsigned char *)(uintptr_t)r->regs[1]),
                    vb >= lo && vb < hi ? (unsigned)(X4R(vb)) : 0u,
                    (unsigned long long)join_watch_key((unsigned char *)(uintptr_t)r->regs2[0]),
                    vs >= lo && vs < hi ? (unsigned)(X4R(vs)) : 0u);
            if (r->peek_len == ~0u) {
                at += (size_t)snprintf(out + at, cap - at, " peek=x");
            } else if (r->peek_len && r->peek_len <= JOIN_RW_PEEK) {
                at += (size_t)snprintf(out + at, cap - at, " peek=");
                for (uint32_t b = 0; b < r->peek_len; b++) {
                    at += (size_t)snprintf(out + at, cap - at, "%02x", r->peek[b]);
                }
            }
        }
        at += (size_t)snprintf(out + at, cap - at, "\r\n");
        join_rw_shown = k + 1;
    }
    at += (size_t)snprintf(
            out + at, cap - at,
            "[X4LAN] NATIVE_GATE JOIN_REFWATCH side=%c tick=%llu rows=%ld dropped=%lld strays=%lld threads=%lld failed=%lld load=%u:%lld:%lld early=%llu:%x\r\n",
            side, (unsigned long long)tick, (long)join_rw_n, (long long)join_rw_dropped,
            (long long)join_rw_strays, (long long)join_rw_threads, (long long)join_rw_failed,
            join_rw_load_prepared, (long long)join_rw_load_calls, (long long)join_rw_load_hits,
            (unsigned long long)join_rw_from, join_rw_early_found);
    return at;
}

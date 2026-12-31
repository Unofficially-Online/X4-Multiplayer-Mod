/* Word watch: who throws on the step's random word so that the throw stays in it (a test switch, row 402).
 * X4's generator writes the next word of a chain that begins with the step's seed; a keyed scope writes a
 * word of another chain and then puts the old one back: the word itself says which throws stay. One debug
 * register of the step's thread stops behind every write, and who wrote is kept by place, with its callers.
 * Switch: environment X4MP_WORD_WATCH beside native_gate_frame_word: 1, or from-to in steps, as
 * 4960-5300: outside of these the register is off and the game as fast as any (MEASURED, word402-0591b:
 * 5,500 stops a step, 16 minutes for 1,000 steps). determinism/random/frame_word.h holds the state and
 * calls in. Row FRAME_WORD_DRAWS: word_watch= and word_sites=, each PC's own.
 * Limits: whoever draws more than WW_REACH numbers for one write counts as lost; each costs an exception. */

#define WW_SET 0xE0465757u /* the raised code that loads the register on this thread */
#define WW_CHAIN 64u       /* throws of one step that are followed */
#define WW_REACH 16u       /* numbers one thrower may draw before it writes the word once */
#define WW_FRAMES 10u
#define WW_SITES 256u

typedef struct {
    uint64_t key;           /* 0 empty */
    uint64_t at[WW_FRAMES]; /* offset << 2 | module (0 other, 1 X4, 2 the gate), nearest first; 0 none */
    uint64_t last;          /* the step of the last throw that stayed */
    uint32_t count, said;   /* throws that stayed; as many as the row has told */
} ww_site;
typedef struct {
    int mode;          /* 0 not read, 1 off, 2 on */
    uint64_t from, to; /* in these steps */
    int is_set;        /* the register stops */
    DWORD thread; /* the step's thread: armed once, for good, and no other */
    uint64_t *word;
    uint64_t files[2][2]; /* X4 and the gate: begin, end */
    int open;             /* between the step's seed and its end */
    unsigned n;           /* throws in the word now */
    uint64_t chain[WW_CHAIN + 1u];
    unsigned site[WW_CHAIN + 1u];
    uint64_t hits, stayed, undone, lost, dropped;
    ww_site sites[WW_SITES];
} ww_watch;

/* X4's generator step (Random::*State; tools/dev/rng_steps.c). */
static uint64_t ww_step(uint64_t v) {
    v = v * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    return (v >> 30) | (v << 34);
}

/* ---- Who wrote ---- */

static uint64_t ww_place(const ww_watch *w, uint64_t rip) {
    for (unsigned m = 0; m < 2u; m++) {
        if (rip >= w->files[m][0] && rip < w->files[m][1]) {
            return (rip - w->files[m][0]) << 2 | (m + 1u);
        }
    }
    return rip << 2;
}
/* The writer and its callers; the place's index, WW_SITES when the list is full. */
static unsigned ww_site_of(ww_watch *w, const CONTEXT *c) {
    uint64_t at[WW_FRAMES] = {0}, key = 1;
    CONTEXT u = *c;
    for (unsigned f = 0; f < WW_FRAMES && u.Rip; f++) {
        DWORD64 base = 0, frame = 0;
        PVOID data = NULL;
        at[f] = ww_place(w, u.Rip);
        key = lockstep_mix(key ^ at[f]);
        PRUNTIME_FUNCTION fn = RtlLookupFunctionEntry(u.Rip, &base, NULL);
        if (fn) {
            RtlVirtualUnwind(UNW_FLAG_NHANDLER, base, u.Rip, fn, &u, &data, &frame, NULL);
        } else if (!f) { /* the writer may be a leaf: its return address lies on top of this thread's stack */
            u.Rip = *(const uint64_t *)u.Rsp;
            u.Rsp += 8;
        } else {
            break;
        }
    }
    unsigned i = (unsigned)(key % WW_SITES);
    for (unsigned probe = 0; probe < WW_SITES; probe++, i = (i + 1u) % WW_SITES) {
        if (w->sites[i].key == key) {
            return i;
        }
        if (!w->sites[i].key) {
            memcpy(w->sites[i].at, at, sizeof(at));
            w->sites[i].key = key;
            return i;
        }
    }
    return WW_SITES;
}

/* ---- The chain ---- */

/* The word was just written: put back to an earlier one, thrown on, or a keyed scope's (another chain). */
static void ww_wrote(ww_watch *w, uint64_t word, const CONTEXT *c) {
    for (unsigned i = w->n + 1u; i-- > 0u;) {
        if (w->chain[i] == word) {
            w->undone += w->n - i;
            w->n = i;
            return;
        }
    }
    uint64_t v = w->chain[w->n];
    for (unsigned k = 0; k < WW_REACH; k++) {
        v = ww_step(v);
        if (v != word) {
            continue;
        }
        if (w->n == WW_CHAIN) { /* too many to follow: the word goes on without a name */
            ++w->dropped;
        } else {
            w->site[++w->n] = ww_site_of(w, c);
        }
        w->chain[w->n] = word;
        return;
    }
}
static void ww_step_begins(ww_watch *w, uint64_t seed) {
    w->chain[0] = seed;
    w->n = 0;
    w->open = 1;
}
/* Before the next step's seed is written: what is in the word now has stayed. */
static void ww_step_ends(ww_watch *w, uint64_t tick, uint64_t word) {
    if (!w->open) {
        return;
    }
    w->open = 0;
    w->lost += w->chain[w->n] != word;
    w->stayed += w->n;
    for (unsigned i = 1; i <= w->n; i++) {
        if (w->site[i] >= WW_SITES) {
            ++w->dropped;
            continue;
        }
        w->sites[w->site[i]].last = tick;
        ++w->sites[w->site[i]].count;
    }
}

/* ---- The register ---- */

/* Whether the throws of step `tick` are watched. */
static int ww_on(ww_watch *w, uint64_t tick) {
    if (!w->mode) {
        char v[32] = "", *end = v;
        const DWORD n = GetEnvironmentVariableA("X4MP_WORD_WATCH", v, sizeof(v));
        w->from = n && n < sizeof(v) ? strtoull(v, &end, 10) : 0;
        w->to = *end == '-' ? strtoull(end + 1, NULL, 10) : w->from == 1 ? UINT64_MAX : 0;
        w->mode = w->to ? 2 : 1;
    }
    return w->mode == 2 && tick >= w->from && tick <= w->to;
}
/* On the step's thread, which is armed: the register stops there, or no longer. */
static void ww_set(ww_watch *w, int is_set) {
    if (w->is_set != is_set && w->word && GetCurrentThreadId() == w->thread) {
        w->is_set = is_set;
        RaiseException(WW_SET, 0, 0, NULL);
    }
}
/* The vectored handler's body. Whatever stops on the step's thread is this watch's: nobody else arms that
 * thread, and a stop that is handed on would end X4. */
static LONG ww_exception(ww_watch *w, EXCEPTION_POINTERS *e) {
    CONTEXT *c = e->ContextRecord;
    const DWORD code = e->ExceptionRecord->ExceptionCode;
    if ((code != WW_SET && code != EXCEPTION_SINGLE_STEP) || !w->word || GetCurrentThreadId() != w->thread) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    c->Dr6 = 0;
    if (code == WW_SET) {
        c->ContextFlags |= CONTEXT_DEBUG_REGISTERS; /* else the raised exception's continue drops them */
        c->Dr0 = (uintptr_t)w->word;
        c->Dr1 = c->Dr2 = c->Dr3 = 0;
        /* register 0 on this thread: writes, 8 bytes */
        c->Dr7 = w->is_set ? 1ull | 1ull << 16 | 2ull << 18 : 0;
        return EXCEPTION_CONTINUE_EXECUTION;
    }
    ++w->hits;
    if (w->open) {
        ww_wrote(w, *w->word, c);
    }
    return EXCEPTION_CONTINUE_EXECUTION;
}
static void ww_range(uint64_t range[2], HMODULE h) {
    const unsigned char *base = (const unsigned char *)h;
    if (base) {
        const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)base;
        const IMAGE_NT_HEADERS *nt = (const IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
        range[0] = (uintptr_t)base;
        range[1] = range[0] + nt->OptionalHeader.SizeOfImage;
    }
}
/* On the step's thread, once. `handler` calls ww_exception with this watch. */
static void ww_arm(ww_watch *w, uint64_t *word, PVECTORED_EXCEPTION_HANDLER handler) {
    HMODULE gate = NULL;
    ww_range(w->files[0], GetModuleHandleW(NULL));
    if (GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                   GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                           (LPCWSTR)(const void *)w, &gate)) {
        ww_range(w->files[1], gate);
    }
    if (!AddVectoredExceptionHandler(1, handler)) {
        w->mode = 1;
        return;
    }
    w->word = word;
    w->thread = GetCurrentThreadId();
    ww_set(w, 1);
}

/* ---- The row ---- */

/* " word_watch=writes/stayed/undone/lost/dropped word_sites=count@step:x97f5b0<g1234;..": the places whose
 * count rose since the row before, x X4, g the gate, o other; what finds no room waits for the next row. */
static int ww_text(ww_watch *w, char *out, size_t cap) {
    int n = snprintf(out, cap, " word_watch=%llu/%llu/%llu/%llu/%llu word_sites=", (unsigned long long)w->hits,
                     (unsigned long long)w->stayed, (unsigned long long)w->undone, (unsigned long long)w->lost,
                     (unsigned long long)w->dropped);
    if (n <= 0 || (size_t)n >= cap) {
        out[0] = 0;
        return 0;
    }
    for (unsigned i = 0; i < WW_SITES; i++) {
        ww_site *s = &w->sites[i];
        const uint32_t count = s->count;
        char one[288];
        if (count == s->said) {
            continue;
        }
        int m = snprintf(one, sizeof(one), "%u@%llu:", count, (unsigned long long)s->last);
        for (unsigned f = 0; f < WW_FRAMES && s->at[f]; f++) {
            m += snprintf(one + m, sizeof(one) - (size_t)m, "%s%c%llx", f ? "<" : "", "oxg?"[s->at[f] & 3u],
                          (unsigned long long)(s->at[f] >> 2));
        }
        if ((size_t)n + (size_t)m + 2u > cap) {
            break;
        }
        memcpy(out + n, one, (size_t)m);
        n += m;
        out[n++] = ';';
        out[n] = 0;
        s->said = count;
    }
    return n;
}

/* Join precise, kept C part: the text-to-number hook X4 calls through thunk slot JOIN_PARSE_THUNK during the
 * joiner's load (strtod and nextafter around the Rust digit checks), the redirect of a list of calls (also
 * join_sref.h and join_ids.h) and install/restore. Included by session/join/join_precise.h at this spot, and
 * at the end of join_precise/rust.h. */

/* The fifth place is the caller's default: X4's parser returns it for every text that is not a plain number (a word,
 * inf, nan), and a caller may compare with it to ask whether the text was a number. X4 looks at none of 2 to 4. */
typedef double (*join_parse_fn)(const char *, uint64_t, uint64_t, uint64_t, double);
static double join_parse_native(const char *s, uint64_t a2, uint64_t a3, uint64_t a4, double otherwise) {
    return ((join_parse_fn)(void *)(X4P(JOIN_PARSE_ENTRY)))(s, a2, a3, a4, otherwise);
}
static join_parse_fn join_parse_next = join_parse_native; /* tests replace it */
/* 16 or more digits: strtod's candidate and its neighbours, the one whose 17 digits are the string's. */
static __attribute__((noinline)) double join_parse_hook(const char *s, uint64_t a2, uint64_t a3, uint64_t a4,
                                                        double otherwise) {
    InterlockedIncrement64(&join_parse_calls);
    const double native = join_parse_next(s, a2, a3, a4, otherwise);
    char digits[32];
    unsigned n = 0;
    int e = 0;
    if (!join_parse_on || !s || !join_precise_digits(s, digits, &n, &e) || n < 16u) {
        return native;
    }
    InterlockedIncrement64(&join_parse_long);
    double v = strtod(s, NULL);
    if (!isfinite(v)) {
        InterlockedIncrement64(&join_parse_far);
        return native;
    }
    double c = v;
    for (int step = 0; step < 4; step++) {
        c = nextafter(c, -INFINITY);
    }
    for (int step = 0; step < 9; step++, c = nextafter(c, INFINITY)) {
        if (join_precise_names(c, digits, n, e)) {
            InterlockedIncrement64(&join_parse_exact);
            return c;
        }
    }
    InterlockedIncrement64(&join_parse_far);
    return v;
}

/* ---- Redirecting a list of calls ---- */

#ifndef JOIN_OWN_PLATFORM
/* A call's rel32 at site+1: by one CAS inside a 64-byte line; across one only with split, by a plain store. 1 swapped. */
static int join_precise_rel(uint32_t site, int32_t expected, int32_t value, int split) {
    unsigned char *rel = X4P(site) + 1;
    DWORD old, ignored;
    int32_t actual = 0;
    const int crossing = ((uintptr_t)rel & 63) > 60;
    if (crossing && !split) {
        return 0;
    }
    if (!VirtualProtect(rel, 4, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    if (crossing) {
        memcpy(&actual, rel, 4);
        if (actual == expected) {
            memcpy(rel, &value, 4);
        }
    } else {
        actual = (int32_t)InterlockedCompareExchange((volatile LONG *)rel, (LONG)value, (LONG)expected);
    }
    VirtualProtect(rel, 4, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(site), 5);
    return actual == expected;
}
static unsigned join_precise_take(const uint32_t *sites, unsigned n, uint32_t entry, unsigned slot,
                                  int32_t *original, int32_t *patched, unsigned char *taken, int split) {
    unsigned on = 0;
    for (unsigned i = 0; i < n; i++) {
        unsigned char call[5];
        int32_t rel;
        if (taken[i]) {
            ++on;
            continue;
        }
        if (!read_local(X4P(sites[i]), call, 5) || call[0] != 0xe8) {
            continue;
        }
        memcpy(&rel, call + 1, 4);
        const intptr_t distance = (intptr_t)(thunk + slot) - (intptr_t)(X4P(sites[i]) + 5);
        if ((uintptr_t)(X4P(sites[i]) + 5) + (intptr_t)rel != (uintptr_t)(X4P(entry)) ||
            distance < INT32_MIN || distance > INT32_MAX) {
            continue;
        }
        original[i] = rel;
        patched[i] = (int32_t)distance;
        if (join_precise_rel(sites[i], original[i], patched[i], split)) {
            taken[i] = 1;
            ++on;
        }
    }
    return on;
}
static void join_precise_give(const uint32_t *sites, unsigned n, const int32_t *original,
                              const int32_t *patched, unsigned char *taken) {
    for (unsigned i = 0; i < n; i++) {
        if (taken[i] && join_precise_rel(sites[i], patched[i], original[i], 1)) {
            taken[i] = 0;
        }
    }
}

/* ---- Install and restore ---- */

static int join_fmt_install(void) {
    if (!thunk || !thunk_slot_ready(JOIN_FMT_THUNK) ||
        !hash_ok(X4P(JOIN_FMT_ENTRY), 268,
                 "ae75a2da67f1e1c8b1b4a1ec1dc64f999ce39c4e33ac0e71e1332ff22adf3fb6")) {
        return 0;
    }
    join_fmt_sites_on =
            join_precise_take(join_fmt_sites, (unsigned)JOIN_FMT_SITES, JOIN_FMT_ENTRY, JOIN_FMT_THUNK,
                              join_fmt_original, join_fmt_patched, join_fmt_taken, 1);
    if (hash_ok(X4P(JOIN_FMTF_ENTRY), 0x117,
                "88e270ed7246cfec1ef1a07df200a20751d2d3f8b353de03b4366fce728c5689")) {
        join_fmtf_sites_on =
                join_precise_take(join_fmtf_sites, (unsigned)JOIN_FMTF_SITES, JOIN_FMTF_ENTRY, JOIN_FMT_THUNK,
                                  join_fmtf_original, join_fmtf_patched, join_fmtf_taken, 1);
    }
    return join_fmt_sites_on != 0;
}
/* Calls of X4's formatter that do not come to our hook: a number that is none still ends X4 at them. */
static unsigned join_fmt_open(int installed) {
    const unsigned all = (unsigned)(JOIN_FMT_SITES + JOIN_FMTF_SITES);
    return installed ? all - join_fmt_sites_on - join_fmtf_sites_on : all;
}
static void join_fmt_restore(void) {
    join_fmt_stands = 0;
    join_precise_give(join_fmt_sites, (unsigned)JOIN_FMT_SITES, join_fmt_original, join_fmt_patched,
                      join_fmt_taken);
    join_precise_give(join_fmtf_sites, (unsigned)JOIN_FMTF_SITES, join_fmtf_original, join_fmtf_patched,
                      join_fmtf_taken);
}
static int join_parse_install(void) {
    if (!thunk || !thunk_slot_ready(JOIN_PARSE_THUNK) ||
        !hash_ok(X4P(JOIN_PARSE_ENTRY), 1053,
                 "5b57e095e34143eb960c1d9050a3f1f7afaaca335d1340dec1fb730ead7636be")) {
        return 0;
    }
    join_parse_sites_on =
            join_precise_take(join_parse_sites, (unsigned)JOIN_PARSE_SITES, JOIN_PARSE_ENTRY,
                              JOIN_PARSE_THUNK, join_parse_original, join_parse_patched, join_parse_taken, 0);
    return join_parse_sites_on != 0;
}
static void join_parse_restore(void) {
    join_precise_give(join_parse_sites, (unsigned)JOIN_PARSE_SITES, join_parse_original, join_parse_patched,
                      join_parse_taken);
}
#else
static int join_fmt_install(void) {
    return 0;
}
static unsigned join_fmt_open(int installed) {
    (void)installed;
    return 0;
}   /* the Linux gate: its own entries (not yet) */
static void join_fmt_restore(void) {
}
static int join_parse_install(void) {
    return 0;
}
static void join_parse_restore(void) {
}
#endif
/* The status row's word on the hook: with `open` of X4's calls not coming to it. */
static void join_fmt_tell(unsigned open) {
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
    x4nones_guard((uint32_t)(JOIN_FMT_SITES + JOIN_FMTF_SITES) - open, open);
#else
    (void)open;
#endif
}
/* The session's own hook, in from its start to its end: X4's scripts make texts of a craft's distance too (our
 * launcher asks for their lines), and an infinite one ends X4 there as it does in a save. Both of the gate's starts
 * call it (core/gate/thunk_start.h, which the library is built with, and the Rust one). */
static void join_fmt_stand(void) {
    join_fmt_stands = join_fmt_install();
    join_fmt_tell(join_fmt_open(join_fmt_stands));
}
/* After a save of ours: X4's own calls again, but where the session's hook stands. */
static void join_fmt_leave(void) {
    if (!join_fmt_stands) {
        join_fmt_restore();
    }
}

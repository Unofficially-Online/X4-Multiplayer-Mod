/* X4's save of ours with several threads. The main thread walks the world as X4 does, but in a sector's
 * place it writes a mark; helpers write the sectors (sector.h), then the main thread helps them, all of it
 * inside X4's own call for the universe, with the locks X4 holds there. The text is X4's to the byte, the
 * packed file is another one than X4's. A fault: the save is made once more in X4's own way.
 * X4MP_SAVE_LANES in the environment, read at every save; off without it. The launcher asks for "sorq":
 *   p  only the packing by several threads        s  the sectors too
 *   o  beside s: X4 goes on with the rest of the save while the helpers are still at the sectors
 *   c  beside it: the save is made without sectors first, and the texts are compared (row SAVE_LANES_TEXT)
 *   r  a row a save in the crash text (c has it too; a fault always)
 *   q  the packer looks back less far: less work, a larger file
 *   f  a test's fault: the disk is full in the middle of the file        e  one at its very end
 * "sc/s/-": the first save by sc, the second by s, the third as X4 does, and so on in turn (tests). */
#pragma once

#define SVL_X4_UNIVERSE 0x8de190u /* (universe, writer): 1 */
#define SVL_X4_ELEMENT 0x12419c0u /* (element writer, kind, node, words): 1; what the text is made of */
#define SVL_X4_UNIVERSE_AT 0x9f1a56u /* the calls taken while a save is made */
#define SVL_X4_CHILD_AT 0x8e6e8eu
#define SVL_X4_CHILD_MORE_AT 0x8e6fc5u
#define SVL_UNIVERSE_THUNK 288u
#define SVL_PASSING_AT 0x830c17u /* a zone's save: its waiting ships, two calls */
#define SVL_PASSING_MORE_AT 0x830cd6u
#define SVL_CHILD_THUNK 304u
#define SVL_PASSING_THUNK 3600u
#define SVL_X4_VALUES_END 0xcbdc30u /* the table of script values is cleared: behind all text of the world */
#define SVL_VALUES_END_AT 0x9f1ff8u
#define SVL_VALUES_END_FAULT_AT 0x9f22feu
#define SVL_REST_THUNK 3616u
#define SVL_SITES 7u
#define SVL_X4_FILES 0x6cf1558u      /* the pointer to X4's files */
#define SVL_X4_FILE_REMOVE 0x14cc360u /* (files, name, 1 in the player's folder, ms to try): 1 it is gone */
#define SVL_PATHS_LOCK 0x48u         /* in X4's paths' manager: the lock its Save holds round the universe */
#define SVL_FAULT_BYTES (12u << 20)
#define SVL_QUICK 8u /* chain positions tried, by letter q */
enum { SVL_ELEMENT_BEGIN = 2, SVL_ELEMENT_END = 3, SVL_HANDLER_HAS_JOB = 0x10 };
#define SVL_DECIDED_MS 30000u /* X4's writer job has begun by then */

/* The helpers ask X4 where a player's ship is; it keeps its answers in a list that knows no threads, and
 * perf/pose_guard has the lock on it. 1: it is in, and knows of the helpers; 0 again when they are home. */
#ifdef X4_RUST_BRIDGE
int x4perf_pose_guard_save_lanes(int on);
#else
static int x4perf_pose_guard_save_lanes(int on) {
    return on;
}
#endif

static const uint32_t svl_site[SVL_SITES] = {SVL_X4_UNIVERSE_AT, SVL_X4_CHILD_AT, SVL_X4_CHILD_MORE_AT,
                                             SVL_PASSING_AT, SVL_PASSING_MORE_AT,
                                             SVL_VALUES_END_AT, SVL_VALUES_END_FAULT_AT};
static const uint32_t svl_site_entry[SVL_SITES] = {SVL_X4_UNIVERSE, SVL_X4_CHILD, SVL_X4_CHILD,
                                                   SVL_X4_PASSING, SVL_X4_PASSING,
                                                   SVL_X4_VALUES_END, SVL_X4_VALUES_END};
static const unsigned svl_site_thunk[SVL_SITES] = {SVL_UNIVERSE_THUNK, SVL_CHILD_THUNK, SVL_CHILD_THUNK,
                                                   SVL_PASSING_THUNK, SVL_PASSING_THUNK,
                                                   SVL_REST_THUNK, SVL_REST_THUNK};
static int32_t svl_site_original[SVL_SITES], svl_site_patched[SVL_SITES];
static unsigned char svl_site_taken[SVL_SITES];

static struct {
    int pack, sectors, beside, compare, rows, full, torn, quick; /* the letters */
    svl_file *file;             /* the save being made, for the hooks */
    volatile DWORD marks;       /* the saver's thread while a mark stands for each sector, else 0 */
    unsigned next, marked;      /* the sector it probably comes to next; marks written */
    CRITICAL_SECTION *paths;    /* held for the helpers while X4 goes on with the rest */
    volatile LONG passing;      /* waiting ships dealt with beside the helpers: must stay 0 */
    LONG64 due; /* influences that had run out, met by the sectors' reads and left to the simulation */
    /* the clock: sectors begun, X4's own walk done, the saver begins to help, all sectors written */
    uint64_t went, walked, rested, helped;
    unsigned looks, saves;
    svl_sums sums[2]; /* without sectors, with them */
} svl_state;

typedef struct {
    const char *text;
    size_t size;
} svl_words;
static unsigned svl_ms(uint64_t from, uint64_t to) {
    LARGE_INTEGER f;
    QueryPerformanceFrequency(&f);
    return from && to > from ? (unsigned)((to - from) * 1000u / (uint64_t)f.QuadPart) : 0u;
}

/* ---- X4's calls, taken for the length of a save ---- */

/* A sector's place in X4's text. */
static int svl_mark(const unsigned char *writer, unsigned sector) {
    typedef unsigned char (*element_fn)(void *handler, int kind, void *node, const svl_words *name);
    const element_fn element = (element_fn)(X4P(SVL_X4_ELEMENT));
    void *const handler = svl_pointer(writer + SVL_WRITER_HANDLER);
    char name[24];
    const svl_words none = {NULL, 0};
    const svl_words mark = {name, (size_t)snprintf(name, sizeof(name), SVL_MARK_NAME, sector)};
    return element(handler, SVL_ELEMENT_BEGIN, NULL, &mark) && element(handler, SVL_ELEMENT_END, NULL, &none);
}
static __attribute__((noinline)) uint64_t svl_child_hook(void *universe, void *object, void *writer) {
    if (svl_state.marks && svl_state.marks == GetCurrentThreadId()) {
        const svl_sectors *const s = &svl_state.file->sectors;
        for (unsigned i = 0; i < s->count; i++) {
            const unsigned sector = (svl_state.next + i) % s->count;
            if (s->object[sector] == object) {
                svl_state.next = sector + 1u;
                svl_state.marked++;
                return (uint64_t)svl_mark(writer, sector);
            }
        }
    }
    return ((svl_child_fn)(X4P(SVL_X4_CHILD)))(universe, object, writer);
}
/* X4 lets a zone's waiting ships go in the zone's save. All of them went before the helpers began; one that
 * goes later changes the world while a helper reads it. */
static __attribute__((noinline)) void svl_passing_hook(void *network) {
    const unsigned char *const end = (const unsigned char *)network + SVL_PASSING_END;
    const void *const before = svl_pointer(end);
    ((void (*)(void *))(X4P(SVL_X4_PASSING)))(network);
    if (join_fmt_several && svl_pointer(end) != before) {
        InterlockedIncrement(&svl_state.passing);
    }
}
/* 1: the helpers have begun with the sectors. X4 has run the queued path orders and holds the paths' lock. */
static int svl_sectors_go(svl_file *f, void *universe, const unsigned char *writer) {
    const unsigned char *const handler = svl_pointer(writer + SVL_WRITER_HANDLER);
    const unsigned char *const mine = join_tls_block();
    if (!f->sectors.count || WaitForSingleObject(f->decided, SVL_DECIDED_MS) != WAIT_OBJECT_0 ||
        f->job != 1 || !handler || !handler[SVL_HANDLER_HAS_JOB] || !x4perf_pose_guard_save_lanes(1)) {
        return 0; /* X4 writes the sectors too, and the helpers only pack */
    }
    for (unsigned i = 0; i < f->sectors.count; i++) {
        svl_children(f->sectors.object[i], svl_zone_found, NULL);
    }
    f->universe = universe;
    memcpy(f->clock, mine + SVL_TLS_CLOCK, 8);
    memcpy(f->view, mine + SVL_TLS_VIEW, 4);
    memcpy(f->random, mine + SVL_TLS_RANDOM, 8);
    f->control = __builtin_ia32_stmxcsr();
    svl_state.next = svl_state.marked = 0;
    svl_state.due = tsw_by[TSW_BY_MAIN];
    svl_state.went = svl_clock();
    InterlockedExchange(&join_fmt_several, 1);
    svl_line_go(&f->line);
    return 1;
}
/* The saver's thread writes sectors too until all are written, and nobody is in one. 1: without a fault. */
static int svl_sectors_home(svl_file *f) {
    unsigned char *const random = join_tls_block() + SVL_TLS_RANDOM;
    unsigned char word[8];
    svl_state.rested = svl_clock();
    memcpy(word, random, 8);
    const int ok = svl_help_out(&f->line, SVL_HELPERS);
    svl_writer_close(&f->workers[SVL_HELPERS].writer);
    memcpy(random, word, 8);
    InterlockedExchange(&join_fmt_several, 0);
    x4perf_pose_guard_save_lanes(0);
    svl_state.due = tsw_by[TSW_BY_MAIN] - svl_state.due;
    svl_state.helped = svl_clock();
    return ok;
}
static __attribute__((noinline)) uint64_t svl_universe_hook(void *universe, void *writer) {
    typedef unsigned char (*universe_fn)(void *universe, void *writer);
    const universe_fn save = (universe_fn)(X4P(SVL_X4_UNIVERSE));
    svl_file *const f = svl_state.file;
    unsigned char *const paths = svl_pointer((unsigned char *)(X4P(X4_RVA_PATHING_MANAGER_INSTANCE)));
    if (!f || !paths || !svl_sectors_go(f, universe, writer)) {
        return save(universe, writer);
    }
    svl_state.marks = GetCurrentThreadId();
    const int ok = save(universe, writer);
    svl_state.marks = 0;
    svl_state.walked = svl_clock();
    f->marked = svl_state.marked; /* before the text's end, at which the job reads it */
    if (!ok) {
        svl_line_fail(&f->line);
    }
    if (!ok || !svl_state.beside) {
        return (uint64_t)(svl_sectors_home(f) && ok);
    }
    svl_state.paths = (CRITICAL_SECTION *)(void *)(paths + SVL_PATHS_LOCK);
    EnterCriticalSection(svl_state.paths); /* once more: X4 leaves it now, the helpers need it still */
    return 1;
}
/* The helpers were left at the sectors while X4 went on: now they come home, and the paths are free. */
static void svl_rest_home(void) {
    if (svl_state.paths) {
        svl_sectors_home(svl_state.file);
        LeaveCriticalSection(svl_state.paths);
        svl_state.paths = NULL;
    }
}
/* On both ways out of X4's Save: the helpers look values up in the table that is cleared here. */
static __attribute__((noinline)) void svl_rest_hook(void *unused) {
    svl_rest_home();
    ((void (*)(void *))(X4P(SVL_X4_VALUES_END)))(unused);
}
static void svl_sites_give(void) {
    join_precise_give(svl_site, SVL_SITES, svl_site_original, svl_site_patched, svl_site_taken);
}
/* 1: all of the calls come to us. */
static int svl_sites_take(void) {
    unsigned on = 0;
    for (unsigned i = 0; i < SVL_SITES && thunk && thunk_slot_ready(svl_site_thunk[i]); i++) {
        on += join_precise_take(&svl_site[i], 1, svl_site_entry[i], svl_site_thunk[i], &svl_site_original[i],
                                &svl_site_patched[i], &svl_site_taken[i], 1);
    }
    if (on != SVL_SITES) {
        svl_sites_give();
    }
    return on == SVL_SITES;
}

/* ---- One save ---- */

static svl_file *svl_file_new(int sectors, svl_sums *sums) {
    svl_file *const f = calloc(1, sizeof(*f));
    if (!f) {
        return NULL;
    }
    f->decided = CreateEventW(NULL, TRUE, FALSE, NULL);
    f->through = CreateEventW(NULL, TRUE, FALSE, NULL);
    f->priority = GetThreadPriority(GetCurrentThread());
    f->sums = sums;
    for (unsigned i = 0; i <= SVL_HELPERS; i++) {
        f->workers[i].file = f;
        f->workers[i].number = i;
    }
    if (sums) {
        memset(sums, 0, sizeof(*sums));
    }
    const unsigned char *const universe = svl_pointer((unsigned char *)(X4P(X4_RVA_UNIVERSE_INSTANCE)));
    const unsigned char *const galaxy = universe ? svl_pointer(universe + 0x228) : NULL;
    if (sectors && galaxy) {
        svl_sectors_find(&f->sectors, galaxy);
    }
    return f;
}
/* Behind X4's Save: the job is through, or it never came. */
static void svl_file_free(svl_file *f) {
    if (f->job == 1) {
        free(f->cutter.text);
        svl_line_free(&f->line);
    }
    CloseHandle(f->decided);
    CloseHandle(f->through);
    free(f);
}
static void svl_file_tell(const svl_file *f, int ok, uint64_t begin) {
    char row[320];
    const unsigned long long text = f->line.bytes, file = f->packed;
    const uint64_t went = svl_state.went, walked = svl_state.walked, helped = svl_state.helped;
    const uint64_t rested = svl_state.rested;
    const unsigned behind = svl_ms(helped ? helped : begin, svl_clock());
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE SAVE_LANES save=%u ok=%d job=%d saved=%d passing=%ld "
                           "sectors=%u marks=%u same=%d helpers=%u text=%llu file=%llu before_ms=%u "
                           "walk_ms=%u rest_ms=%u help_ms=%u behind_ms=%u\r\n",
                           svl_state.saves, ok, f->job, f->saved, (long)svl_state.passing,
                           f->sectors.count, f->marked, f->same, f->helpers, text, file,
                           svl_ms(begin, went), svl_ms(went, walked), svl_ms(walked, rested),
                           svl_ms(rested, helped), behind);
    if (n > 0 && (size_t)n < sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* Where the threads' time went (all of them together), when the signer was through, how much plain text
 * waited for it at the most, and the influences that the reads left to the simulation. */
static void svl_file_tell_work(const svl_file *f, uint64_t begin) {
    const svl_line *const l = &f->line;
    char row[240];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE SAVE_LANES_WORK save=%u sectors_ms=%u longest_ms=%u "
                           "packing_ms=%u signing_ms=%u signed_at_ms=%u waited_mb=%u due=%d\r\n",
                           svl_state.saves, svl_ms(1, 1u + l->wrote), svl_ms(1, 1u + l->longest),
                           svl_ms(1, 1u + l->packing), svl_ms(1, 1u + l->signing), svl_ms(begin, l->through),
                           (unsigned)(l->most >> 20), (int)svl_state.due);
    if (n > 0 && (size_t)n < sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* X4 says 'saved' and our job failed: the broken file stands under the save's name, in place of an older one
 * if there was any. Away with it before the next try, which may fail too. The job's name for the file is one
 * inside the player's folder, so X4's own function takes it. */
static void svl_broken_away(const svl_file *f, const char *file) {
    typedef unsigned char (*remove_fn)(void *files, const svl_words *name, char player, unsigned ms);
    static const char temporary[] = "temp_save";
    const char *at = NULL;
    for (const char *next = strstr(f->path, temporary); next; next = strstr(next + 1, temporary)) {
        at = next; /* the last one: a folder may be called so too */
    }
    char path[SVL_PATH + 64], row[120];
    void *const files = svl_pointer((unsigned char *)(X4P(SVL_X4_FILES)));
    int gone = 0;
    if (at && files) {
        const char *const ending = at + sizeof(temporary) - 1u;
        const int n = snprintf(path, sizeof(path), "%.*s%s%s", (int)(at - f->path), f->path, file, ending);
        const svl_words name = {path, (size_t)n};
        gone = n > 0 && (size_t)n < sizeof(path) &&
               ((remove_fn)(X4P(SVL_X4_FILE_REMOVE)))(files, &name, 1, 2500);
    }
    const int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE SAVE_LANES_BROKEN save=%u gone=%d\r\n",
                           svl_state.saves, gone);
    crash_note_write(row, n);
}
/* 1 saved, 0 X4 did not save, -1 the fault is ours. */
static int svl_save_once(const char *file, const char *name, int sectors, svl_sums *sums) {
    svl_file *const f = svl_file_new(sectors, sums);
    if (!f || !f->decided || !f->through) {
        return -1; /* no memory: the few bytes are not looked after */
    }
    svl_state.went = svl_state.walked = svl_state.rested = svl_state.helped = 0;
    f->full = svl_state.full && f->sectors.count ? SVL_FAULT_BYTES : 0;
    f->torn = svl_state.torn && f->sectors.count;
    f->depth = svl_state.quick ? SVL_QUICK : 0;
    svl_state.passing = 0;
    svl_state.due = 0;
    svl_state.saves++;
    const uint64_t begin = svl_clock();
    if (f->sectors.count && !svl_sites_take()) {
        f->sectors.count = 0;
    }
    svl_state.file = f;
    InterlockedExchangePointer((void *volatile *)(void *)&svl_offered, f);
    const int ok = join_save_call(file, name);
    svl_rest_home(); /* nothing to do: X4 clears its table on every way out */
    if (!InterlockedExchangePointer((void *volatile *)(void *)&svl_offered, NULL)) {
        WaitForSingleObject(f->through, INFINITE);
    }
    svl_state.file = NULL;
    svl_sites_give();
    const int fault = f->job == 1 && !f->saved;
    if (fault || svl_state.rows) {
        svl_file_tell(f, ok, begin);
        svl_file_tell_work(f, begin);
    }
    if (fault && ok) {
        svl_broken_away(f, file);
    }
    svl_file_free(f);
    return fault ? -1 : ok;
}

/* ---- The save call ---- */

/* The letters for the save that comes now. */
static void svl_look(void) {
    static const char letters[] = "pscoferq"; /* and one place for all others */
    int on[sizeof(letters)] = {0};
    char plan[64];
    const DWORD got = GetEnvironmentVariableA("X4MP_SAVE_LANES", plan, sizeof(plan));
    unsigned parts = 1, part;
    plan[got < sizeof(plan) ? got : 0] = 0;
    for (const char *at = plan; *at; at++) {
        parts += *at == '/';
    }
    part = svl_state.looks++ % parts;
    for (const char *at = plan; *at; at++) {
        if (*at == '/') {
            part--; /* below 0 it is none any more */
        } else if (!part) {
            on[strcspn(letters, (const char[2]){*at, 0})] = 1;
        }
    }
    svl_state.sectors = on[1];
    svl_state.pack = on[0] || on[1];
    svl_state.compare = svl_state.pack && on[2];
    svl_state.beside = on[3];
    svl_state.full = on[4];
    svl_state.torn = on[5];
    svl_state.rows = on[6] || on[2];
    svl_state.quick = on[7];
}
/* The first piece holds the time of the day and may differ; no other one. */
static void svl_compare_tell(void) {
    const svl_sums *const a = &svl_state.sums[0], *const b = &svl_state.sums[1];
    const uint64_t bytes = a->bytes > b->bytes ? a->bytes : b->bytes;
    uint64_t pieces = (bytes + SVL_SUM_BYTES - 1u) / SVL_SUM_BYTES;
    pieces = pieces < SVL_SUMS ? pieces : SVL_SUMS;
    unsigned unlike = 0, first = 0, last = 0;
    for (unsigned i = 0; i < pieces; i++) {
        if (a->sum[i] != b->sum[i]) {
            first = unlike++ ? first : i;
            last = i;
        }
    }
    char row[200];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE SAVE_LANES_TEXT save=%u pieces=%u unlike=%u first=%u last=%u "
                           "bytes=%llu/%llu\r\n",
                           svl_state.saves, (unsigned)pieces, unlike, first, last,
                           (unsigned long long)a->bytes, (unsigned long long)b->bytes);
    if (n > 0 && (size_t)n < sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* The same save once more: the thread's random word as it was, the joiner's notes (if on) empty. */
static void svl_again(const unsigned char *word, int notes) {
    memcpy(join_tls_block() + SVL_TLS_RANDOM, word, 8);
    if (notes) {
        join_sref_save_begin();
    }
}
/* X4's Save for a save of ours, on the saver's thread; 1 saved. swapped: the thread has the MoveWorker's
 * words for the length of the save and gets its own back. Without that a second Save would leave this PC
 * another random word than the others: X4's Save runs what waits in the mission scheduler, and only the
 * first time. The save for a joiner stays X4's own: its notes (join_sref.h) stand in the text's order. */
static unsigned char svl_save(const char *file, const char *name, int notes, int swapped) {
    static const char joiner[] = "mpjoin";
    unsigned char word[8];
    if (!swapped || !strncmp(file, joiner, sizeof(joiner) - 1u)) {
        return join_save_call(file, name);
    }
    svl_look();
    if (!svl_state.pack || !svl_x4_known() || !svl_job_take()) {
        return join_save_call(file, name);
    }
    memcpy(word, join_tls_block() + SVL_TLS_RANDOM, 8);
    if (svl_state.compare) {
        svl_save_once(file, name, 0, &svl_state.sums[0]);
        svl_again(word, notes);
    }
    int ok = svl_save_once(file, name, svl_state.sectors, svl_state.compare ? &svl_state.sums[1] : NULL);
    if (svl_state.compare) {
        svl_compare_tell();
    }
    svl_job_give();
    if (ok < 0) {
        svl_again(word, notes);
        ok = join_save_call(file, name);
    }
    return ok > 0;
}

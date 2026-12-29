/* libx4mp_big_pages.so (Linux, LD_PRELOAD; X4MP_BIG_PAGES=1): X4's own memory in pages of 2 MB.
 *
 * A step of a big game looks up hundreds of thousands of 4-kB pages the processor holds no entry for. The kernel puts
 * memory that is in use into 2-MB pages when its process asks for it (madvise MADV_COLLAPSE, Linux 6.1): no right and no
 * setting of the PC is needed. One thread of this library asks, inside X4's process: X4.exe under Proton (X4 lives in
 * Wine's Linux process there) or the native X4. In every other process of the chain the library does nothing.
 *
 * It changes no byte and no address X4 can see, only how long a look-up takes: nothing of a game's world hangs on it, so
 * each PC decides for itself.
 *
 * The rules:
 * - only private read-write memory without a file, whole 2-MB pieces, at least half of them in use (an empty rest would
 *   cost memory), nothing swapped out; the kernel itself refuses what was told to stay in small pages or is held fast;
 * - one piece at a time, then a pause of 16 times what it took (at least 8 ms): of a 33 ms step at most 2 ms. X4 waits
 *   only while the kernel exchanges the piece (a part of that time), and only if it needs that piece or new memory then;
 * - no reading that holds the process's memory lock for long: /proc/self/maps for the areas and one question a piece
 *   (PAGEMAP_SCAN, Linux 6.7) for what lies in it. smaps would hold it 13 to 40 ms at X4's largest areas;
 * - no low priority: the kernel holds that lock while it exchanges a piece, and a thread that is put aside there would
 *   keep X4 waiting;
 * - it begins when X4 has stopped growing (behind the load) and goes through again when X4's memory has changed by 2 %
 *   (a Resync, a new sector), else every 5 minutes;
 * - it rests while a child of the process lives: a save by fork() (the native X4) shares every page with it, and an
 *   exchange would copy them all. A child that stays longer than 2 minutes is no save;
 * - a PC that has big pages switched off ('never') keeps them off; every refusal is counted by name. A piece the kernel
 *   refuses is left out;
 * - before every piece it looks at the PC's free memory: 6 GB or a quarter of all of it, the larger, stay free. With less
 *   it stops and looks again some minutes later. X4MP_BIG_PAGES_LEAVE_MB sets another limit, for tests;
 * - eight answers 'no memory' in a row: it stops for good;
 * - a piece that took over 20 ms: it rests 5 s, and at the third one while the game plays it stops for good. A piece is
 *   the least the kernel takes, so it cannot ask for less at a time. While X4 loads nobody plays and they do not count:
 *   X4 loads as long as its memory has changed by a twentieth within the last 30 s;
 * - no malloc, no locks, all signals blocked: Wine uses signals of its own.
 *
 * Its rows are added to X4MP_BIG_PAGES_FILE, else to x4lan-big-pages.txt in the X4 profile's folder; each start of X4
 * begins with a 'version' row. big_mb is what the kernel says lies in big pages, not what was asked. */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#ifndef MADV_COLLAPSE
#define MADV_COLLAPSE 25
#endif
#ifndef PR_GET_THP_DISABLE
#define PR_GET_THP_DISABLE 42
#endif
/* linux/fs.h, Linux 6.7: which pages of a range are there, swapped out, part of a big one. */
struct page_region { uint64_t start, end, categories; };
struct pm_scan_arg {
    uint64_t size, flags, start, end, walk_end, vec, vec_len, max_pages;
    uint64_t category_inverted, category_mask, category_anyof_mask, return_mask;
};
#ifndef PAGEMAP_SCAN
#define PAGEMAP_SCAN _IOWR('f', 16, struct pm_scan_arg)
#endif
#define PAGE_THERE (1u << 3)
#define PAGE_SWAPPED (1u << 4)
#define PAGE_BIG (1u << 6)

#define PIECE 0x200000ul             /* one big page */
#define SMALL_PAGES 512u             /* 4-kB pages in it */
#define HALF (SMALL_PAGES / 2)       /* fewer in use: not worth the memory */
#define AREAS 16384u
#define PAUSE_US 8000L
#define PAUSE_LONGEST_US 250000L
#define PAUSE_TIMES 16L
#define NO_MEMORY_IN_A_ROW 8u        /* the kernel has no free 2 MB: every further try would only make it search */
#define REFUSED_IN_A_ROW 32u         /* an area told to stay in small pages, or not written since a save by fork() */
#define CHILD_US 120000000ul
#define LEAVE_LEAST_MB 6144ul
#define LONG_US 20000L               /* a piece that took this long */
#define LONG_REST_US 5000000L
#define LONG_WHILE_PLAYING 3u
#define PLAYS_AFTER_US 30000000ul
#define MB(bytes) ((unsigned long)((bytes) >> 20))

struct area { uintptr_t start, end; };

/* What one time through all areas saw, in pieces. */
struct seen { unsigned long big, sparse, swapped, asked; };

/* The answers since the start. */
struct totals {
    unsigned long asked, got, no_memory, again, refused, busy, other, over_2ms, long_loading, long_playing;
    int last_errno;
    long worst_us;
    uint64_t spent_us;
};

static struct area areas[AREAS];
static unsigned area_count, areas_left_out;
static struct totals totals;
static int rows = -1, pagemap = -1;
static int quick;                    /* X4MP_BIG_PAGES_TEST=1: small and soon, for the library's own test; 2: and every
                                        piece counts as a long one of a game that plays */
static unsigned long leave_mb;       /* X4MP_BIG_PAGES_LEAVE_MB; 0: the rule above */

static uint64_t now_us(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000000u + (uint64_t)t.tv_nsec / 1000u;
}

static void rest_us(long us) {
    struct timespec t = {us / 1000000, us % 1000000 * 1000};
    while (nanosleep(&t, &t) && errno == EINTR) { }
}

/* A small file of /proc or /sys as text; -1 when it cannot be read. */
static ssize_t read_text(const char *path, char *text, size_t size) {
    int f = open(path, O_RDONLY | O_CLOEXEC);
    if (f < 0) return -1;
    size_t n = 0;
    ssize_t r;
    while (n < size - 1 && (r = read(f, text + n, size - 1 - n)) > 0) n += (size_t)r;
    close(f);
    text[n] = 0;
    return (ssize_t)n;
}

__attribute__((format(printf, 1, 2))) static void row(const char *format, ...) {
    char text[1024];
    int head = snprintf(text, sizeof text, "X4MP_BIG_PAGES unix=%lld ", (long long)time(NULL));
    va_list list;
    va_start(list, format);
    int n = vsnprintf(text + head, sizeof text - (size_t)head - 1, format, list);
    va_end(list);
    if (rows < 0 || n < 0) return;
    size_t size = (size_t)head + (size_t)n;
    if (size > sizeof text - 2) size = sizeof text - 2;
    text[size++] = '\n';
    if (write(rows, text, size) < 0) { }
}

/* ---- which process this is ---- */

static const char *base_name(const char *path) {
    const char *name = path;
    for (; *path; path++) if (*path == '/' || *path == '\\') name = path + 1;
    return name;
}

static int is_x4(const char *path) {
    const char *name = base_name(path);
    return !strcmp(name, "X4.exe") || !strcmp(name, "X4");
}

/* This process's command line: 2 it is X4 (its own name), 1 X4 stands among the arguments (Wine names its process later),
 * 0 neither. `profile`: X4's -personalfolderid, empty when there is none. */
static int command_line(char *profile, size_t size) {
    static char text[16384];
    ssize_t n = read_text("/proc/self/cmdline", text, sizeof text);
    int found = 0, take = 0;
    *profile = 0;
    for (ssize_t i = 0, k = 0; i < n; i += (ssize_t)strlen(text + i) + 1, k++) {
        if (is_x4(text + i) && (k == 0 || !found)) found = k == 0 ? 2 : 1;
        if (take) { snprintf(profile, size, "%s", text + i); take = 0; }
        if (!strcmp(text + i, "-personalfolderid")) take = 1;
    }
    return found;
}

static int open_row_file(const char *path) {
    struct stat file;
    rows = open(path, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0644);
    if (rows >= 0 && !fstat(rows, &file) && file.st_size > 1 << 20 && ftruncate(rows, 0)) { }
    return rows >= 0;
}

/* X4's profile folder: Wine's own prefix (a runner may give each player another one than Steam's), Steam's, the native
 * X4's. The first that is there. */
static void open_rows(const char *profile) {
    static const struct { const char *variable, *folder; } places[] = {
        {"WINEPREFIX", "drive_c/users/steamuser/Documents/Egosoft/X4"},
        {"STEAM_COMPAT_DATA_PATH", "pfx/drive_c/users/steamuser/Documents/Egosoft/X4"},
        {"HOME", ".config/EgoSoft/X4"},
    };
    char path[4096];
    const char *file = getenv("X4MP_BIG_PAGES_FILE");
    if (file && *file) { (void)open_row_file(file); return; }
    if (!*profile || strchr(profile, '/')) return;
    for (size_t i = 0; i < sizeof places / sizeof *places; i++) {
        const char *root = getenv(places[i].variable);
        if (!root || !*root) continue;
        int n = snprintf(path, sizeof path, "%s/%s/%s/x4lan-big-pages.txt", root, places[i].folder, profile);
        if (n > 0 && (size_t)n < sizeof path && open_row_file(path)) return;
    }
}

/* ---- what the kernel says and allows ---- */

enum { LOOK_FAILED, SMALL, BIG, SWAPPED };

/* What lies in a piece; `used`: how many of its small pages are there. */
static int look_into(uintptr_t piece, unsigned *used) {
    static struct page_region regions[SMALL_PAGES];
    struct pm_scan_arg ask = {
        .size = sizeof ask, .start = piece, .end = piece + PIECE, .vec = (uintptr_t)regions, .vec_len = SMALL_PAGES,
        .category_anyof_mask = PAGE_THERE | PAGE_SWAPPED, .return_mask = PAGE_THERE | PAGE_SWAPPED | PAGE_BIG,
    };
    int n = ioctl(pagemap, PAGEMAP_SCAN, &ask), kind = SMALL;
    *used = 0;
    if (n < 0) return LOOK_FAILED;
    for (int i = 0; i < n; i++) {
        if (regions[i].categories & PAGE_BIG) return BIG;
        if (regions[i].categories & PAGE_SWAPPED) kind = SWAPPED;
        *used += (unsigned)((regions[i].end - regions[i].start) / 4096);
    }
    return kind;
}

/* NULL: it may be asked. Otherwise the reason it is left alone. */
static const char *refused(char *setting, size_t size) {
    if (read_text("/sys/kernel/mm/transparent_hugepage/enabled", setting, size) < 0) return "no_big_pages_in_this_kernel";
    setting[strcspn(setting, "\n")] = 0;
    if (strstr(setting, "[never]")) return "switched_off_on_this_pc";
    if (prctl(PR_GET_THP_DISABLE, 0, 0, 0, 0) == 1) return "switched_off_for_this_process";
    if (pagemap < 0) return "no_pagemap";
    char *own = mmap(NULL, 2 * PIECE, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (own == MAP_FAILED) return "no_memory_for_the_trial";
    char *piece = (char *)(((uintptr_t)own + PIECE - 1) & ~(PIECE - 1));
    memset(piece, 1, PIECE);
    unsigned used;
    int kind = look_into((uintptr_t)piece, &used), answer = madvise(piece, PIECE, MADV_COLLAPSE) ? errno : 0;
    munmap(own, 2 * PIECE);
    if (kind == LOOK_FAILED) return "kernel_older_than_6.7";
    return answer == EINVAL ? "kernel_does_not_exchange" : answer == EPERM || answer == ENOSYS ? "not_allowed_here" : NULL;
}

/* ---- X4's memory ---- */

/* The areas of this process that may go into big pages. */
static void list_areas(void) {
    static char text[16384 + 1];
    size_t held = 0;
    ssize_t r;
    int f = open("/proc/self/maps", O_RDONLY | O_CLOEXEC);
    area_count = areas_left_out = 0;
    if (f < 0) return;
    while ((r = read(f, text + held, sizeof text - 1 - held)) > 0) {
        size_t size = held + (size_t)r, at = 0;
        text[size] = 0;
        for (char *end; (end = memchr(text + at, '\n', size - at)); at = (size_t)(end - text) + 1) {
            char *line = text + at, mode[8];
            unsigned long start, stop, inode;
            int name = 0;
            *end = 0;
            if (sscanf(line, "%lx-%lx %7s %*s %*s %lu %n", &start, &stop, mode, &inode, &name) != 4) continue;
            const char *path = name ? line + name : "";
            if (strcmp(mode, "rw-p") || inode) continue;
            if (*path && strcmp(path, "[heap]") && strncmp(path, "[anon", 5)) continue;
            start = (start + PIECE - 1) & ~(PIECE - 1);
            stop &= ~(PIECE - 1);
            if (start >= stop) continue;
            if (area_count == AREAS) areas_left_out++;
            else areas[area_count++] = (struct area){start, stop};
        }
        held = size - at;
        if (held == sizeof text - 1) held = 0; /* no line of maps is that long */
        memmove(text, text + at, held);
        rest_us(200);
    }
    close(f);
}

static unsigned long number_after(const char *text, const char *name) {
    const char *at = strstr(text, name);
    return at ? strtoul(at + strlen(name), NULL, 10) : 0;
}

static unsigned long resident_mb(void) {
    char text[128];
    if (read_text("/proc/self/statm", text, sizeof text) < 0) return 0;
    char *second = strchr(text, ' ');
    return second ? strtoul(second, NULL, 10) / 256 : 0;
}

static unsigned long to_leave_mb(unsigned long all_mb) {
    return leave_mb ? leave_mb : all_mb / 4 > LEAVE_LEAST_MB ? all_mb / 4 : LEAVE_LEAST_MB;
}

/* Memory the PC can still give, and whether that is little: one piece more, and less than the limit stays. */
static unsigned long free_mb(int *little) {
    static char text[4096];
    if (read_text("/proc/meminfo", text, sizeof text) < 0) { *little = 1; return 0; }
    unsigned long all = number_after(text, "MemTotal:") / 1024, there = number_after(text, "MemAvailable:") / 1024;
    *little = there < to_leave_mb(all) + MB(PIECE);
    return there;
}

static unsigned long all_mb(void) {
    static char text[4096];
    return read_text("/proc/meminfo", text, sizeof text) < 0 ? 0 : number_after(text, "MemTotal:") / 1024;
}

/* A child of this process lives (a save by fork). One that stays is something else and no longer counts. */
static int child_lives(void) {
    static uint64_t since;
    siginfo_t child;
    child.si_pid = 0;
    if (waitid(P_ALL, 0, &child, WEXITED | WNOHANG | WNOWAIT) || child.si_pid) { since = 0; return 0; }
    if (!since) since = now_us();
    return now_us() - since < CHILD_US;
}

/* Within a `part` of each other. */
static int near(unsigned long a, unsigned long b, unsigned long part) {
    return a <= b + b / part + 1 && b <= a + a / part + 1;
}

/* X4 plays: its memory has not changed by a twentieth for 30 s. */
static int plays(void) {
    static unsigned long mb;
    static uint64_t since;
    unsigned long now_mb = resident_mb();
    if (!since || !near(now_mb, mb, 20)) { mb = now_mb; since = now_us(); }
    return quick || now_us() - since >= PLAYS_AFTER_US;
}

/* Asks for one piece and rests. The kernel's answer: 0 or an errno. */
static int ask(uintptr_t piece) {
    uint64_t before = now_us();
    int answer = madvise((void *)piece, PIECE, MADV_COLLAPSE) ? errno : 0;
    long us = (long)(now_us() - before), pause = us * PAUSE_TIMES;
    totals.asked++;
    totals.spent_us += (uint64_t)us;
    totals.over_2ms += us > 2000;
    if (us > totals.worst_us) totals.worst_us = us;
    if (answer) totals.last_errno = answer;
    switch (answer) {
    case 0: totals.got++; break;
    case ENOMEM: totals.no_memory++; break;
    case EAGAIN: totals.again++; break;
    case EINVAL: totals.refused++; break;
    case EBUSY: totals.busy++; break;
    default: totals.other++;
    }
    const int playing = plays();
    if (us > LONG_US || quick == 2) {
        if (playing) totals.long_playing++;
        else totals.long_loading++;
        pause = quick ? PAUSE_US : LONG_REST_US;
    } else if (pause > PAUSE_LONGEST_US) {
        pause = PAUSE_LONGEST_US;
    }
    rest_us(pause < PAUSE_US ? PAUSE_US : pause);
    return answer;
}

/* Once through all areas; `asking`: and asks for every piece that is worth it. What ended it. */
static const char *go_through(struct seen *seen, int asking) {
    unsigned failed = 0;
    int little = 0;
    *seen = (struct seen){0, 0, 0, 0};
    list_areas();
    for (unsigned i = 0; i < area_count; i++) {
        unsigned refusals = 0;
        for (uintptr_t p = areas[i].start; p < areas[i].end && refusals < REFUSED_IN_A_ROW; p += PIECE) {
            unsigned used;
            int kind = look_into(p, &used);
            seen->big += kind == BIG;
            seen->swapped += kind == SWAPPED;
            seen->sparse += kind == SMALL && used && used < HALF;
            if (!asking || kind != SMALL || used < HALF) continue;
            while (child_lives()) rest_us(500000);
            (void)free_mb(&little);
            if (little) return "little_memory";
            int answer = ask(p);
            seen->asked++;
            refusals = answer == EINVAL ? refusals + 1 : 0;
            failed = answer == ENOMEM ? failed + 1 : 0;
            if (failed == NO_MEMORY_IN_A_ROW) return "no_free_piece";
            if (totals.long_playing >= LONG_WHILE_PLAYING) return "too_slow";
        }
    }
    return "done";
}

/* Why it ended is a reason never to ask again. */
static int for_good(const char *end) { return !strcmp(end, "no_free_piece") || !strcmp(end, "too_slow"); }

static void state_row(unsigned n, const char *end, const struct seen *before, const struct seen *after, uint64_t took_us) {
    int little;
    unsigned long there = free_mb(&little);
    row("sweep=%u end=%s for_good=%d took_ms=%lu areas=%u left_out=%u rss_mb=%lu big_mb=%lu big_before_mb=%lu asked_mb=%lu "
        "sparse=%lu swapped=%lu all_asked_mb=%lu all_got_mb=%lu no_memory=%lu again=%lu refused=%lu busy=%lu other=%lu "
        "last_errno=%d worst_us=%ld over_2ms=%lu over_20ms_loading=%lu over_20ms_playing=%lu spent_ms=%lu free_mb=%lu "
        "leave_mb=%lu",
        n, end, for_good(end), (unsigned long)(took_us / 1000), area_count, areas_left_out, resident_mb(),
        MB(after->big * PIECE), MB(before->big * PIECE), MB(before->asked * PIECE), after->sparse, after->swapped,
        MB(totals.asked * PIECE), MB(totals.got * PIECE), totals.no_memory, totals.again, totals.refused,
        totals.busy, totals.other,
        totals.last_errno, totals.worst_us, totals.over_2ms, totals.long_loading, totals.long_playing,
        (unsigned long)(totals.spent_us / 1000), there, to_leave_mb(all_mb()));
}

/* Until X4 has stopped growing: three looks, 2 s apart, within 2 % of each other. */
static void wait_for_the_load(void) {
    unsigned long before = 0, least = quick ? 32 : 1024;
    for (unsigned calm = 0; calm < 3;) {
        rest_us(quick ? 100000 : 2000000);
        unsigned long mb = resident_mb();
        calm = mb >= least && near(mb, before, 50) ? calm + 1 : 0;
        before = mb;
    }
}

static void *run(void *unused) {
    char profile[256], setting[128] = "";
    struct utsname system;
    (void)unused;
    prctl(PR_SET_NAME, "x4mp-bigpages", 0, 0, 0);
    /* Wine names its process after the program a moment after the start; steam.exe and Proton's python never become X4 */
    for (int i = 0; command_line(profile, sizeof profile) != 2; i++) {
        if (i == 120) return NULL;
        rest_us(quick ? 50000 : 500000);
    }
    open_rows(profile);
    pagemap = open("/proc/self/pagemap", O_RDONLY | O_CLOEXEC);
    const char *why = refused(setting, sizeof setting);
    uname(&system);
    row("version=1 pid=%d kernel=%s setting=%s state=%s", (int)getpid(), system.release, setting, why ? why : "on");
    if (why) return NULL;
    long wait_s = 30;
    for (unsigned n = 1;; n++) {
        struct seen before, after;
        wait_for_the_load();
        uint64_t begun = now_us();
        const char *end = go_through(&before, 1);
        uint64_t took = now_us() - begun;
        after = before;
        if (before.asked) (void)go_through(&after, 0);
        state_row(n, end, &before, &after, took);
        if (for_good(end)) return NULL;
        unsigned long then = resident_mb();
        int done = !strcmp(end, "done");
        wait_s = done ? 30 : wait_s < 480 ? wait_s * 2 : 480;
        /* all had: not again before X4's memory has changed, or 5 minutes */
        for (int i = 0; i < 10; i++) {
            rest_us(quick ? 100000 : wait_s * 1000000);
            if (!done || !near(resident_mb(), then, 50)) break;
        }
    }
}

__attribute__((constructor)) static void start(void) {
    const char *on = getenv("X4MP_BIG_PAGES"), *test = getenv("X4MP_BIG_PAGES_TEST");
    const char *leave = getenv("X4MP_BIG_PAGES_LEAVE_MB");
    char profile[256];
    if (!on || strcmp(on, "1") || !command_line(profile, sizeof profile)) return;
    quick = test && !strcmp(test, "1") ? 1 : test && !strcmp(test, "2") ? 2 : 0;
    leave_mb = leave ? strtoul(leave, NULL, 10) : 0;
    sigset_t all, old;
    pthread_attr_t small;
    pthread_t thread;
    sigfillset(&all);
    pthread_sigmask(SIG_SETMASK, &all, &old);
    pthread_attr_init(&small);
    pthread_attr_setstacksize(&small, 256 * 1024);
    pthread_attr_setdetachstate(&small, PTHREAD_CREATE_DETACHED);
    if (pthread_create(&thread, &small, run, NULL)) { }
    pthread_attr_destroy(&small);
    pthread_sigmask(SIG_SETMASK, &old, NULL);
}

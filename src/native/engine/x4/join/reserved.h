/* Reservations of wares that have run out, taken off by every client behind the save of a late join. A
 * container keeps a list of what is reserved with it. One that has run out, or whose owner or deal is gone,
 * stays in the list until X4 next searches it, which takes it off and gives its amount back to the offer.
 * X4's save leaves such a one out. So behind a join the session still held some that the joiner had not,
 * and an offer there was smaller by their amounts: a trader's search could end on one client alone
 * (READING; seen are such searches, not their cause). */

/* With native_gate_join_shape_hold every playing client has X4 search every container behind step T, and
 * the joiner in its admission: X4's own question what is reserved of a ware, asked for no ware. It draws
 * nothing, tells nobody and makes nothing; what it gives back it adds, so the order of the containers does
 * not matter. It goes by the clock of the thread that asks: the MoveWorker's (cues.h).
 * Crash note JOIN_RESERVED: code= 1 X4's code is the one this was written for, 2 the same behind the menus'
 * hook, clock= 1 that clock is the step's (either 0: nothing was asked), containers= those with
 * reservations, had= these, cleared= of them taken off, sum= where and how many: the same on all who
 * played at T; on the joiner cleared=0, else its load made some that X4's save does not know.
 * Included by session/join/join_parts.h only. History: docs/native/history/join.md */

#define JOIN_RESERVED_LIST 0x980u /* U::Container: {begin, end} */
#define JOIN_RESERVED_SIZE 48u
#define JOIN_RESERVED_MAX 4096u /* our bound */
#define JOIN_RESERVED_ASK 0x412490u
#define JOIN_RESERVED_ASK_SIZE 561u
#define JOIN_RESERVED_OUT 0x4133e0u  /* has it run out */
#define JOIN_RESERVED_BACK 0x413480u /* gives it back */
#define JOIN_RESERVED_CLOCK 0x300u   /* in the worker's block: the game's time */
typedef int (*join_reserved_fn)(void *container, const void *ware, const uint32_t *flags, uint64_t who,
                                uint8_t, uint8_t, uint8_t);
static struct {
    join_reserved_fn test; /* a test's own, in place of X4's */
    join_reserved_fn ask;  /* X4's, behind its pins; NULL: not that code */
    int code, clock;       /* the row's */
    unsigned char *worker; /* the block with the step's clock, NULL: nothing is asked */
    uint32_t containers, had, cleared, over;
    uint64_t sum;
} join_reserved;

/* X4's question, asked again at every join: the hook that keeps a menu's look from taking any off
 * (presentation/ui/replay/ui_lazy.h) lies on it in every session. To it this question would be a menu's
 * too, so it is asked behind the hook, where X4's first bytes lie. */
static int join_reserved_pins(void) {
    unsigned char *at, code[JOIN_RESERVED_ASK_SIZE];
    join_reserved.ask = join_reserved.test;
    join_reserved.code = join_reserved.test != NULL;
    if (join_reserved.test) {
        return join_reserved.code;
    }
    /* near its checksum: the address table's maker finds a check by the address in the lines before it */
    at = X4P(JOIN_RESERVED_ASK);
    if (!read_local(at, code, sizeof(code))) {
        return 0;
    }
    const int hooked = ul_state(UL_RESERVED) == 1;
    if (hooked) {
        at = ul_page + UL_STUB * UL_RESERVED;
        memcpy(code, at, ul_targets[UL_RESERVED].stolen);
    }
    if (hash_ok(code, JOIN_RESERVED_ASK_SIZE,
                "59b6c014fa40c92cfe3df8df41bf22a809e9a69044ab76811d19ebc2abbe566c") &&
        hash_ok(X4P(JOIN_RESERVED_OUT), 151,
                "53c67affaf5dd3a0e3e8581be028dd4eda3339ae61dfb90688512b53d232e612") &&
        hash_ok(X4P(JOIN_RESERVED_BACK), 1384,
                "f6f49c766322abb1c7cfd47938cc3100f6b22bd077ac900ab7bdfafacb67483d")) {
        join_reserved.ask = (join_reserved_fn)(void *)at;
        join_reserved.code = 1 + hooked;
    }
    return join_reserved.code;
}
static void join_reserved_begin(double now) {
    unsigned char *const worker = join_cues_worker ? (unsigned char *)join_cues_worker : join_cues_tls();
    const join_reserved_fn test = join_reserved.test;
    double clock;
    memset(&join_reserved, 0, sizeof(join_reserved));
    join_reserved.test = test;
    join_reserved.clock =
            worker && join_read(worker + JOIN_RESERVED_CLOCK, &clock, 8) && fabs(clock - now) <= 1e-3;
    if (join_reserved_pins() && join_reserved.clock) {
        join_reserved.worker = worker;
    }
}
static void join_reserved_search(unsigned char *container) {
    static const uint32_t any = 0xffffffffu;
    (void)join_reserved.ask(container, NULL, &any, 0, 0, 0, 0);
}
static void join_reserved_clear(uint64_t key, unsigned char *o) {
    uintptr_t from = 0, to = 0, left = 0;
    if (!join_reserved.worker || !join_read(o + JOIN_RESERVED_LIST, &from, 8) ||
        !join_read(o + JOIN_RESERVED_LIST + 8, &to, 8) || from == to) {
        return;
    }
    if (to < from || (to - from) % JOIN_RESERVED_SIZE ||
        (to - from) / JOIN_RESERVED_SIZE > JOIN_RESERVED_MAX) {
        ++join_reserved.over;
        return;
    }
    ++join_reserved.containers;
    join_reserved.had += (uint32_t)((to - from) / JOIN_RESERVED_SIZE);
    join_as_worker(join_reserved.worker, join_reserved_search, o);
    if (join_read(o + JOIN_RESERVED_LIST + 8, &left, 8) && left >= from && left < to) {
        const uint32_t n = (uint32_t)((to - left) / JOIN_RESERVED_SIZE);
        join_reserved.cleared += n;
        join_reserved.sum += (key ^ n) * 0x9e3779b97f4a7c15ull;
    }
}
static void join_reserved_row(uint64_t tick) {
    char row[240];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_RESERVED tick=%llu joiner=%d code=%d clock=%d "
                           "containers=%u had=%u cleared=%u over=%u sum=%016llx",
                           (unsigned long long)tick, join_shape_joiner, join_reserved.code,
                           join_reserved.clock, join_reserved.containers, join_reserved.had,
                           join_reserved.cleared, join_reserved.over, (unsigned long long)join_reserved.sum);
    join_moved_write(row, n, (int)sizeof(row));
}

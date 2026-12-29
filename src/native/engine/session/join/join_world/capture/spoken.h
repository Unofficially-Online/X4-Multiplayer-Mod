/* Row JOIN_SPOKEN (below); 0 while this part is Rust. */
static int join_spoken_on = 1;
static uint32_t join_spoken_unnamed, join_spoken_twice, join_spoken_undue, join_spoken_unread;
static uint32_t join_spoken_moved, join_spoken_alike, join_spoken_missing, join_spoken_unlike, join_spoken_extra;
static uint32_t join_spoken_odd;
/* A record the joiner takes: its package is refused for any other (spoken_shape), so the saver leaves such a one out. */
static inline int join_spoken_fine(const join_spoken_rec *r) {
    const double start = join_double(r->start), length = join_double(r->length), due = join_double(r->due);
    return r->portable && r->state && r->state <= 8u && r->index < r->lines && r->lines <= JOIN_SPOKEN_LINES_MAX &&
           !(r->event & ~0x010101u) && isfinite(start) && isfinite(length) && isfinite(due) && start >= 0 &&
           length >= 0 && due >= 0;
}
#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: the lines that are spoken at T. Included by session/join/join_world.h only. */

/* Whoever speaks stands in X4's set of running lines. A line ends at the first look of its timer, every 0.05 s of
 * game time, at which the unpaused clock has reached its start + its length; then X4 posts its events and what
 * waited goes on. A save keeps which line of how many it is, not since when, nor what the timer has done. A load
 * begins every line of the set anew, by the clock of the joiner's boot, and join_admit_unpaused puts the session's
 * clock in its place, thousands of seconds on: at the joiner every line was over two steps after T, at everybody
 * else when it was (MEASURED: a line of 2.28 s begun in step 5,433, T = 5,478, over in 5,480 and in 5,491; its
 * script made an object with a shared ID at the joiner alone). So the package carries for every speaker the start
 * and the length by the session's clock, the state, the three bytes about the line's own event, and when its timer
 * looks next; the joiner writes them behind the clock. Nobody who plays changes anything. A line is named by its
 * speaker, an entity has one; the voice's handle stays the joiner's. */
#define JOIN_SPOKEN_SET 0x2f57660u    /* the set of running lines: its header */
#define JOIN_SPOKEN_TICKER 0x6cf15e8u /* a pointer to X4's timers: objects by when they are due */
#define JOIN_SPOKEN_INSERT 0x14d23e0u /* (timers, object, seconds from the thread's game time on) */
#define JOIN_SPOKEN_REMOVE 0x14d2900u /* (anything, object, one of the two maps) */
#define JOIN_SPOKEN_BY_GAME 0x10u     /* the timers' map of game times */
#define JOIN_SPOKEN_FIRST 0x20u       /* a tree's header: its first node */
#define JOIN_SPOKEN_VALUE 0x20u       /* a node: its key */
#define JOIN_SPOKEN_OBJECTS 0x30u     /* a node of the map: the header of the objects due then */
#define JOIN_SPOKEN_WHO 0x8u
#define JOIN_SPOKEN_STATE 0x10u
#define JOIN_SPOKEN_LENGTH 0x18u
#define JOIN_SPOKEN_START 0x20u
#define JOIN_SPOKEN_LINES 0x38u /* a vector of lines, 0x30 each */
#define JOIN_SPOKEN_INDEX 0x50u
#define JOIN_SPOKEN_EVENT 0x90u /* wants an event at a time of its own; is cut there; the event is posted */
#define JOIN_SPOKEN_NODES 200000u
typedef void (*join_spoken_insert_fn)(void *timers, void *object, double seconds);
typedef void (*join_spoken_remove_fn)(void *timers, void *object, void *map);
static join_spoken_insert_fn join_spoken_insert; /* tests: in place of X4's */
static join_spoken_remove_fn join_spoken_remove;
static const double *join_spoken_now; /* tests: the thread's game time */
typedef struct {
    unsigned char *data;
    join_spoken_rec r;
} join_spoken_line;

static int join_spoken_cmp(const void *a, const void *b) {
    const join_spoken_line *x = a, *y = b;
    return x->r.portable < y->r.portable ? -1 : x->r.portable > y->r.portable;
}
/* One line's fields; 0 when they do not read. */
static int join_spoken_fields(unsigned char *data, join_spoken_rec *r) {
    uintptr_t lines[2];
    unsigned char event[3];
    if (!join_read(data + JOIN_SPOKEN_STATE, &r->state, 4) || !join_read(data + JOIN_SPOKEN_LENGTH, &r->length, 8) ||
        !join_read(data + JOIN_SPOKEN_START, &r->start, 8) || !join_read(data + JOIN_SPOKEN_INDEX, &r->index, 4) ||
        !join_read(data + JOIN_SPOKEN_LINES, lines, sizeof(lines)) || !join_read(data + JOIN_SPOKEN_EVENT, event, 3) ||
        lines[1] < lines[0] || (lines[1] - lines[0]) % 0x30u || (lines[1] - lines[0]) / 0x30u > JOIN_SPOKEN_LINES_MAX) {
        return 0;
    }
    r->lines = (uint32_t)((lines[1] - lines[0]) / 0x30u);
    r->event = event[0] | (uint32_t)event[1] << 8 | (uint32_t)event[2] << 16;
    return 1;
}
/* When the timer of every line looks next, by the timers' map; a line it does not hold keeps 0. */
static void join_spoken_due(join_spoken_line *line, uint32_t n) {
    unsigned char *timers = NULL, *map, *node = NULL;
    uint32_t left = n;
    if (!n || !join_read(X4P(JOIN_SPOKEN_TICKER), &timers, 8) || !timers) {
        return;
    }
    map = timers + JOIN_SPOKEN_BY_GAME;
    (void)join_read(map + JOIN_SPOKEN_FIRST, &node, 8);
    for (uint32_t seen = 0; left && node && node != map && seen < JOIN_SPOKEN_NODES; seen++) {
        unsigned char *const objects = node + JOIN_SPOKEN_OBJECTS, *at = NULL, *object = NULL;
        (void)join_read(objects + JOIN_SPOKEN_FIRST, &at, 8);
        for (; left && at && at != objects && seen < JOIN_SPOKEN_NODES; seen++) {
            if (!join_read(at + JOIN_SPOKEN_VALUE, &object, 8)) {
                break;
            }
            for (uint32_t i = 0; i < n; i++) {
                if (line[i].data == object && !line[i].r.due) {
                    (void)join_read(node + JOIN_SPOKEN_VALUE, &line[i].r.due, 8);
                    --left;
                }
            }
            at = join_resv_next(at);
        }
        node = join_resv_next(node);
    }
}
/* The lines of the set, by their speakers' portable IDs; their count. The caller frees them. */
static uint32_t join_spoken_read(join_spoken_line **lines) {
    unsigned char *const set = (unsigned char *)X4P(JOIN_SPOKEN_SET);
    unsigned char *node = NULL;
    join_spoken_line *list = NULL;
    uint32_t n = 0, cap = 0, kept = 0;
    join_spoken_unnamed = join_spoken_twice = join_spoken_undue = join_spoken_unread = 0;
    (void)join_read(set + JOIN_SPOKEN_FIRST, &node, 8);
    for (uint32_t seen = 0; node && node != set && seen < JOIN_SPOKEN_NODES; seen++) {
        join_spoken_line line;
        uint64_t runtime = 0;
        unsigned klass = 0;
        memset(&line, 0, sizeof(line));
        if (!join_read(node + JOIN_SPOKEN_VALUE, &line.data, 8) || !line.data ||
            !join_read(line.data + JOIN_SPOKEN_WHO, &runtime, 8) || !join_spoken_fields(line.data, &line.r)) {
            ++join_spoken_unread;
        } else if (!runtime || !(line.r.portable = join_key(runtime, &klass))) {
            ++join_spoken_unnamed;
        } else if (!JOIN_PUSH(list, n, cap, line)) {
            ++join_spoken_unread;
            break;
        }
        node = join_resv_next(node);
    }
    if (n > 1) {
        qsort(list, n, sizeof(*list), join_spoken_cmp);
    }
    for (uint32_t i = 0; i < n; i++) {
        if (kept && list[kept - 1].r.portable == list[i].r.portable) {
            ++join_spoken_twice;
            continue;
        }
        list[kept++] = list[i];
    }
    join_spoken_due(list, kept);
    for (uint32_t i = 0; i < kept; i++) {
        join_spoken_undue += !list[i].r.due;
    }
    *lines = list;
    return kept;
}
/* The saver, on X4's main thread behind the step T: nothing is spoken on while it reads. */
static void join_capture_spoken(join_tables *t) {
    join_spoken_line *line = NULL;
    const uint32_t n = join_spoken_on ? join_spoken_read(&line) : 0;
    uint32_t cap = 0;
    join_spoken_odd = 0;
    for (uint32_t i = 0; i < n; i++) {
        if (!join_spoken_fine(&line[i].r)) { /* one odd line must not keep the joiner out */
            ++join_spoken_odd;
            continue;
        }
        if (!JOIN_PUSH(t->spoken, t->nspoken, cap, line[i].r)) {
            break;
        }
    }
    free(line);
    char row[224];
    const int put = snprintf(row, sizeof(row),
                             "[X4LAN] NATIVE_GATE JOIN_SPOKEN_SAVED on=%d lines=%u unnamed=%u twice=%u undue=%u "
                             "unread=%u odd=%u\r\n",
                             join_spoken_on, t->nspoken, join_spoken_unnamed, join_spoken_twice, join_spoken_undue,
                             join_spoken_unread, join_spoken_odd);
    if (put > 0 && put < (int)sizeof(row)) {
        crash_note_write(row, put);
    }
}
/* Both of X4's functions begin as they were read, so nobody has put a jump there. */
static int join_spoken_calls(void) {
    static const unsigned char insert[11] = {0x48, 0x89, 0x5c, 0x24, 0x18, 0x48, 0x89, 0x74, 0x24, 0x20, 0x57},
                               remove[9] = {0x40, 0x53, 0x55, 0x41, 0x56, 0x48, 0x83, 0xec, 0x20};
    unsigned char at[11];
    if (join_spoken_insert && join_spoken_remove) {
        return 1;
    }
    return join_read(X4P(JOIN_SPOKEN_INSERT), at, sizeof(insert)) && !memcmp(at, insert, sizeof(insert)) &&
           join_read(X4P(JOIN_SPOKEN_REMOVE), at, sizeof(remove)) && !memcmp(at, remove, sizeof(remove));
}
/* The thread's game time; NULL: none. */
static const unsigned char *join_spoken_clock(void) {
    void **const slots = join_spoken_now ? NULL : *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return join_spoken_now     ? (const unsigned char *)join_spoken_now
           : slots && slots[0] ? (const unsigned char *)slots[0] + X4_OFF_THREAD_STATE_GAME_TIME
                               : NULL;
}
/* The timer of one line of the joiner's looks when the session's does. X4 adds the thread's game time to the seconds
 * it is given; for two times this near each other the difference and the sum are exact. */
static void join_spoken_timer(unsigned char *data, uint64_t due) {
    const unsigned char *const now = join_spoken_clock();
    unsigned char *timers = NULL;
    double time;
    if (!now || !join_spoken_calls() || !join_read(X4P(JOIN_SPOKEN_TICKER), &timers, 8) || !timers) {
        return;
    }
    memcpy(&time, now, 8);
    (join_spoken_remove ? join_spoken_remove : (join_spoken_remove_fn)(X4P(JOIN_SPOKEN_REMOVE)))(
            timers, data, timers + JOIN_SPOKEN_BY_GAME);
    (join_spoken_insert ? join_spoken_insert : (join_spoken_insert_fn)(X4P(JOIN_SPOKEN_INSERT)))(
            timers, data, join_double(due) - time);
}
static join_spoken_line *join_spoken_of(join_spoken_line *line, uint32_t n, uint64_t portable) {
    join_spoken_line key;
    key.r.portable = portable;
    return n ? bsearch(&key, line, n, sizeof(*line), join_spoken_cmp) : NULL;
}
/* The joiner, behind join_admit_unpaused. */
static void join_admit_spoken(const join_tables *s) {
    join_spoken_line *mine = NULL;
    uint32_t n = join_spoken_on ? join_spoken_read(&mine) : 0;
    join_spoken_moved = join_spoken_alike = join_spoken_missing = join_spoken_unlike = join_spoken_extra = 0;
    for (uint32_t i = 0; join_spoken_on && i < s->nspoken; i++) {
        const join_spoken_rec *r = &s->spoken[i];
        join_spoken_line *own = join_spoken_of(mine, n, r->portable);
        if (!own) {
            ++join_spoken_missing;
            continue;
        }
        if (own->r.index != r->index || own->r.lines != r->lines) {
            ++join_spoken_unlike;
            continue;
        }
        const unsigned char event[3] = {(unsigned char)r->event, (unsigned char)(r->event >> 8),
                                        (unsigned char)(r->event >> 16)};
        int moved = join_poke((uintptr_t)(own->data + JOIN_SPOKEN_START), &r->start, 8);
        moved |= join_poke((uintptr_t)(own->data + JOIN_SPOKEN_LENGTH), &r->length, 8);
        moved |= join_poke((uintptr_t)(own->data + JOIN_SPOKEN_STATE), &r->state, 4);
        moved |= join_poke((uintptr_t)(own->data + JOIN_SPOKEN_EVENT), event, 3);
        if (r->due && own->r.due != r->due) {
            join_spoken_timer(own->data, r->due);
            moved = 1;
        }
        join_spoken_moved += moved != 0;
    }
    free(mine);
    mine = NULL;
    /* read again: what stands there now is what the session has */
    n = join_spoken_on ? join_spoken_read(&mine) : 0;
    for (uint32_t i = 0; join_spoken_on && i < s->nspoken; i++) {
        const join_spoken_line *own = join_spoken_of(mine, n, s->spoken[i].portable);
        join_spoken_alike += own && !memcmp(&own->r, &s->spoken[i], sizeof(own->r));
    }
    for (uint32_t i = 0, k = 0; join_spoken_on && i < n; i++) {
        while (k < s->nspoken && s->spoken[k].portable < mine[i].r.portable) {
            ++k;
        }
        join_spoken_extra += k == s->nspoken || s->spoken[k].portable != mine[i].r.portable;
    }
    free(mine);
    char row[288];
    const int put = snprintf(row, sizeof(row),
                             "[X4LAN] NATIVE_GATE JOIN_SPOKEN on=%d lines=%u alike=%u moved=%u missing=%u unlike=%u "
                             "extra=%u unnamed=%u twice=%u undue=%u unread=%u\r\n",
                             join_spoken_on, s->nspoken, join_spoken_alike, join_spoken_moved, join_spoken_missing,
                             join_spoken_unlike, join_spoken_extra, join_spoken_unnamed, join_spoken_twice,
                             join_spoken_undue, join_spoken_unread);
    if (put > 0 && put < (int)sizeof(row)) {
        crash_note_write(row, put);
    }
}
#endif

/* Speak order: spoken lines that are due at one moment end in the same order on every PC. X4 calls the timers of one
 * moment in the order of their addresses in memory; a spoken line is such a timer, and every PC has other addresses.
 * Copies of a story whose lines ended together woke their scripts the other way round on two PCs (MEASURED: three
 * players, step 2,434; two players, 4,867.777 s) and took each other's numbers. Right before a step each of those
 * lines gets a moment of its own, 1e-7 s apart and ahead of the shared one, by its speaker's shared ID.
 * Turn on: native_gate_speak_order (on in every session). Row SPEAK_ORDER: alike on every PC but for local (and the
 * counts from before a late join). Limits: other timers due at that moment keep X4's order among themselves.
 * History: docs/native/history/speak_order.md */

/* Entry points.
 *   speak_order_frame()     gate_original_once (core/gate/frame.h; Rust: gate/steps_run.rs), right before a
 *                           step's frame
 *   speak_order_status()    the SPEAK_ORDER row
 * The set of running lines, the timers' map and X4's two functions:
 * session/join/join_world/capture/spoken.h. */

#define SPEAK_ORDER_LINES 256u
#define SPEAK_ORDER_APART 1e-7 /* seconds; a double keeps it apart up to a game time of three years */
#define SPEAK_ORDER_AHEAD 0.25 /* seconds of the timers that are looked at: a line looks every 0.05 s */

/* ---- State (main thread) ---- */

static int speak_order_on = 1;
static uint64_t speak_order_ties, speak_order_moved, speak_order_last, speak_order_full;
static uint64_t speak_order_local; /* lines without a shared ID, a step each: this PC's own */

/* ---- The lines and when they are due ---- */

static int speak_order_cmp(const void *a, const void *b) {
    const join_spoken_line *x = a, *y = b;
    const double p = join_double(x->r.due), q = join_double(y->r.due);
    return p != q ? (p < q ? -1 : 1) : join_spoken_cmp(a, b);
}
/* The lines somebody speaks, with their speakers' shared IDs; one without such an ID stays where it is.
 * More of them than there is room for: none, for the set begins with others on every PC. */
static uint32_t speak_order_read(join_spoken_line *line) {
    unsigned char *const set = (unsigned char *)X4P(JOIN_SPOKEN_SET);
    unsigned char *node = NULL;
    uint32_t n = 0, left = JOIN_SPOKEN_NODES;
    (void)join_read(set + JOIN_SPOKEN_FIRST, &node, 8);
    for (; node && node != set && left; left--, node = join_resv_next(node)) {
        join_spoken_line one;
        uint64_t runtime = 0;
        unsigned klass = 0;
        memset(&one, 0, sizeof(one));
        if (!join_read(node + JOIN_SPOKEN_VALUE, &one.data, 8) || !one.data ||
            !join_read(one.data + JOIN_SPOKEN_WHO, &runtime, 8) || !runtime ||
            !(one.r.portable = join_key(runtime, &klass))) {
            ++speak_order_local;
        } else if (n == SPEAK_ORDER_LINES) {
            ++speak_order_full;
            return 0;
        } else {
            line[n++] = one;
        }
    }
    return n;
}
/* When their timers look, for those that look in the next quarter of a second; the others keep 0. */
static void speak_order_due(join_spoken_line *line, uint32_t n) {
    const unsigned char *const now = join_spoken_clock();
    unsigned char *timers = NULL, *map, *node = NULL;
    uint32_t left = JOIN_SPOKEN_NODES;
    double until, due;
    if (!now || !join_read(X4P(JOIN_SPOKEN_TICKER), &timers, 8) || !timers) {
        return;
    }
    memcpy(&until, now, 8);
    until += SPEAK_ORDER_AHEAD;
    map = timers + JOIN_SPOKEN_BY_GAME;
    (void)join_read(map + JOIN_SPOKEN_FIRST, &node, 8);
    for (; node && node != map && left; left--, node = join_resv_next(node)) {
        unsigned char *const objects = node + JOIN_SPOKEN_OBJECTS, *at = NULL, *object = NULL;
        if (!join_read(node + JOIN_SPOKEN_VALUE, &due, 8) || !(due <= until)) {
            return;
        }
        (void)join_read(objects + JOIN_SPOKEN_FIRST, &at, 8);
        for (; at && at != objects && left && join_read(at + JOIN_SPOKEN_VALUE, &object, 8); left--) {
            for (uint32_t i = 0; i < n; i++) {
                if (line[i].data == object) {
                    line[i].r.due = join_bits(due);
                }
            }
            at = join_resv_next(at);
        }
    }
}

/* ---- Right before a step ---- */

/* Boot, loading and render-only frames run with issued == completed: nothing is due in them that a step
 * would not find so too. Lines that have moments of their own already stay as they are. */
static void speak_order_frame(void) {
    static join_spoken_line line[SPEAK_ORDER_LINES];
    if (!speak_order_on || !stats.active || stats.issued <= stats.completed) {
        return;
    }
    const uint32_t n = speak_order_read(line);
    if (n < 2) {
        return;
    }
    speak_order_due(line, n);
    qsort(line, n, sizeof(*line), speak_order_cmp);
    for (uint32_t i = 0, end; i < n; i = end) {
        const double due = join_double(line[i].r.due);
        for (end = i + 1; end < n && line[end].r.due == line[i].r.due; end++) {
        }
        if (end - i < 2 || !(due > 0)) {
            continue;
        }
        ++speak_order_ties;
        speak_order_moved += end - i;
        speak_order_last = stats.issued;
        for (uint32_t k = i; k < end; k++) {
            join_spoken_timer(line[k].data, join_bits(due - (double)(end - k) * SPEAK_ORDER_APART));
        }
    }
}

/* ---- Status ---- */

static int speak_order_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "on", speak_order_on);
    status_u64(&row, "ties", speak_order_ties);
    status_u64(&row, "moved", speak_order_moved);
    status_u64(&row, "last", speak_order_last);
    status_u64(&row, "full", speak_order_full);
    status_u64(&row, "local", speak_order_local);
    return status_end(&row);
}

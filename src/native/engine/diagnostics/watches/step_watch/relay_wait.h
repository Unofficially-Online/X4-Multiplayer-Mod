/* Step watch, kept C part: how long this PC waited for the relay's next step, seen by the watch thread
 * alone. A relay wait is no stretch (marks.h), so a step that came seconds late left no trace in a
 * player's own log: a silent line and a PC that stood looked the same from outside. The step number stands
 * while the main thread only goes round in short pieces: that is the wait for the relay. watch_gap_ms is
 * the longest time between two polls of this thread: near ms= the whole PC stood, near the poll period the
 * PC ran and nothing came. Reads the marks and the step number, writes one row behind the wait; nothing
 * simulated sees it. */

/* The watch thread's own. */
static struct {
    int64_t last, wrote; /* performance counter: the last poll, the last row; 0 none */
    uint64_t tick, ms, gap; /* the step it stands at, its wait and longest poll gap so far */
    unsigned rows, skipped;
} swatch_relay_now;

/* Milliseconds between two readings of the performance counter (lines.h's is not there in the Rust build). */
static uint64_t swatch_relay_between(int64_t from, int64_t to) {
    LARGE_INTEGER f;
    QueryPerformanceFrequency(&f);
    return f.QuadPart > 0 && to > from ? (uint64_t)((to - from) * 1000 / f.QuadPart) : 0;
}
/* The step went on (or the session ended): its row, when it waited long enough or this thread itself stood so
 * long. */
static void swatch_relay_close(int64_t now, const char *ended) {
    const int often = swatch_relay_now.wrote &&
                      swatch_relay_between(swatch_relay_now.wrote, now) < SWATCH_RELAY_EVERY_MS;
    if (swatch_relay_now.ms < SWATCH_RELAY_MS && swatch_relay_now.gap < SWATCH_RELAY_MS) {
        swatch_relay_now.ms = swatch_relay_now.gap = 0;
        return;
    }
    if (often || swatch_relay_now.rows >= SWATCH_RELAY_ROWS) {
        ++swatch_relay_now.skipped;
    } else {
        char line[256], at[40];
        swatch_wall(at, sizeof(at));
        const int n = snprintf(line, sizeof(line),
                               "[X4LAN] NATIVE_GATE STEP_HANG_RELAY tick=%llu ms=%llu watch_gap_ms=%llu "
                               "at=%s ended=%s skipped=%u\r\n",
                               (unsigned long long)swatch_relay_now.tick,
                               (unsigned long long)swatch_relay_now.ms,
                               (unsigned long long)swatch_relay_now.gap, at, ended, swatch_relay_now.skipped);
        crash_note_write(line, n);
        swatch_relay_now.wrote = now;
        swatch_relay_now.skipped = 0;
        ++swatch_relay_now.rows;
    }
    swatch_relay_now.ms = swatch_relay_now.gap = 0;
}
/* Every poll: active, the main thread's stretch and its age (0 while it waits). */
static void swatch_relay(int active, int64_t since, uint64_t age) {
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    const int64_t last = swatch_relay_now.last;
    const uint64_t gap = last ? swatch_relay_between(last, now.QuadPart) : 0;
    const uint64_t tick = stats.issued;
    if (gap > swatch_relay_now.gap) {
        swatch_relay_now.gap = gap; /* also the gap in which the step went on: it began in the old one */
    }
    if (!active) {
        if (last) {
            swatch_relay_close(now.QuadPart, "stopped");
        }
        swatch_relay_now.last = 0;
        return;
    }
    if (last && tick != swatch_relay_now.tick) {
        swatch_relay_close(now.QuadPart, "step");
    } else if (!since || age < SWATCH_PERIOD_MS) {
        swatch_relay_now.ms += gap;
    }
    swatch_relay_now.tick = tick;
    swatch_relay_now.last = now.QuadPart;
}

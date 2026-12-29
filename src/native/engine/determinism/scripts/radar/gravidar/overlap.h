/* Gravidar, part: the overlap, the radar pass beside the pathing pass. */

/* Where the publish is. 'early': where the gated frame publishes. 'pass': right before the pathing release.
 * 'before' and 'after' (diagnostic): at the pass point, the two passes in a fixed order. 'shadow': at the
 * pass point, the worker lock held over the publish so the pass starts once the shadow window is open. Every
 * mode joins the radar pass right after the pathing join. */
static volatile LONG gravidar_overlap;
static int gravidar_pending; /* a kicked pass not joined yet (MoveWorker) */
/* native_gate_gravidar_first (candidate, excluded): the modes at the pass point publish before the route
 * calculator's first drain instead of after it, still after every pre-release module. */
static volatile LONG gravidar_first;
#include "determinism/scripts/radar/gravidar/c_shared.h"
static uint64_t gravidar_overlap_kicks, gravidar_overlap_joins, gravidar_overlap_wait_us,
        gravidar_overlap_sum_wait_us, gravidar_overlap_idle;
static int gravidar_kick(gravidar_publish_fn original, void *worker, unsigned timeout) {
    if (!gravidar_wait(worker, timeout) || !gravidar_thread_prepare()) {
        return 0;
    }
    InterlockedExchange(&gravidar_in_frame, 1);
    int ok = 0;
    __try {
        original(worker, 0);
        ++gravidar_frames;
        ++gravidar_overlap_kicks;
        gravidar_pending = 1;
        ok = 1;
    } __finally {
        if (AbnormalTermination()) {
            InterlockedIncrement64(&gravidar_failures);
            InterlockedExchange(&gravidar_in_frame, 0);
        }
    }
    return ok;
}
/* After the pathing join: the kicked pass done (1), or nothing kicked (1); 0 on a timeout or a changed
 * worker. */
static int gravidar_join(void *worker, unsigned timeout) {
    if (!gravidar_pending) {
        return 1;
    }
    LARGE_INTEGER a, b, f;
    QueryPerformanceCounter(&a);
    unsigned char ready = *(volatile unsigned char *)((unsigned char *)worker + 0x6988);
    int ok = gravidar_wait(worker, timeout);
    QueryPerformanceCounter(&b);
    QueryPerformanceFrequency(&f);
    gravidar_overlap_wait_us = f.QuadPart ? (uint64_t)((b.QuadPart - a.QuadPart) * 1000000 / f.QuadPart) : 0;
    gravidar_overlap_sum_wait_us += gravidar_overlap_wait_us;
    gravidar_overlap_idle += ready == 1;
    gravidar_pending = 0;
    InterlockedExchange(&gravidar_in_frame, 0);
    ++gravidar_overlap_joins;
    if (ok) {
        gplay_done();
    }
    if (ok) {
        gshadow_verify(worker); /* 'shadow': its copies against the units, both passes over (diagnostic) */
    }
    return ok;
}
#include "determinism/scripts/radar/gravidar/c_kept_hold.h"
/* 'early', 'pass', 'before', 'after' or 'shadow' (a NULL text: 'early', the key's first meaning); 0 for
 * anything else. */
static int gravidar_overlap_mode_of(const char *text, size_t length) {
    if (!text) {
        return GRAVIDAR_OVERLAP_EARLY;
    }
    if (length == 5 && !memcmp(text, "early", 5)) {
        return GRAVIDAR_OVERLAP_EARLY;
    }
    if (length == 4 && !memcmp(text, "pass", 4)) {
        return GRAVIDAR_OVERLAP_PASS;
    }
    if (length == 6 && !memcmp(text, "before", 6)) {
        return GRAVIDAR_OVERLAP_BEFORE;
    }
    if (length == 5 && !memcmp(text, "after", 5)) {
        return GRAVIDAR_OVERLAP_AFTER;
    }
    if (length == 6 && !memcmp(text, "shadow", 6)) {
        return GRAVIDAR_OVERLAP_SHADOW;
    }
    return GRAVIDAR_OVERLAP_OFF;
}
static int gravidar_overlap_arm(int mode) {
    if ((mode != GRAVIDAR_OVERLAP_EARLY && !GRAVIDAR_OVERLAP_AT_PASS(mode)) || !gravidar_installed ||
        !stats.active || stats.issued) {
        return 0;
    }
    if (mode == GRAVIDAR_OVERLAP_SHADOW && !gshadow_install()) {
        return 0;
    }
    InterlockedExchange(&gravidar_overlap, mode);
    return 1;
}
/* With gate.gravidar_overlap(mode,'first'): after the mode is armed. */
static int gravidar_first_arm(void) {
    if (!GRAVIDAR_OVERLAP_AT_PASS(InterlockedCompareExchange(&gravidar_overlap, 0, 0)) || !stats.active ||
        stats.issued) {
        return 0;
    }
    InterlockedExchange(&gravidar_first, 1);
    return 1;
}
static int gravidar_overlap_status(char *out, size_t capacity) {
    const LONG mode = InterlockedCompareExchange(&gravidar_overlap, 0, 0);
    const char *mode_name = mode == GRAVIDAR_OVERLAP_PASS     ? "pass"
                            : mode == GRAVIDAR_OVERLAP_EARLY  ? "early"
                            : mode == GRAVIDAR_OVERLAP_BEFORE ? "before"
                            : mode == GRAVIDAR_OVERLAP_AFTER  ? "after"
                            : mode == GRAVIDAR_OVERLAP_SHADOW ? "shadow"
                                                              : "off";
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", mode);
    status_text(&row, "mode", mode_name);
    status_int(&row, "pending", gravidar_pending);
    status_u64(&row, "kicks", gravidar_overlap_kicks);
    status_u64(&row, "joins", gravidar_overlap_joins);
    status_u64(&row, "wait_us", gravidar_overlap_wait_us);
    status_u64(&row, "sum_wait_us", gravidar_overlap_sum_wait_us);
    status_u64(&row, "idle", gravidar_overlap_idle);
    if (!status_fits(&row)) {
        return 0;
    }
    /* the shadow's and the scan's tails: their own functions write them at the row's end */
    if (mode == GRAVIDAR_OVERLAP_SHADOW) {
        const int written = gshadow_status(status_at(&row), status_room(&row));
        if (!written) {
            return 0;
        }
        status_counted(&row, written);
    }
    const int scanned = gscan_status(status_at(&row), status_room(&row));
    if (scanned < 0) {
        return 0;
    }
    status_counted(&row, scanned);
    const int worked = gravidar_work_status(status_at(&row), status_room(&row));
    if (worked < 0) {
        return 0;
    }
    status_counted(&row, worked);
    if (gravidar_first) {
        status_text(&row, "first", "1");
    }
    return status_end(&row);
}

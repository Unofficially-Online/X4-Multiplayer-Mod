/* Docking path observations shared by both schedulers. Only the pathing thread merges groups. */
#include "x4/navigation/dock_path.h"
#define PDOCK_FLAGGED_MAX 256u /* such agents a pass the order check follows */
#define PDOCK_ROWS_PASS 64u
#define PDOCK_RING 512u
enum {
    PDOCK_OFF,
    PDOCK_ON,
    PDOCK_OBSERVE
};
enum {
    PDOCK_FLAG_ACTIVE = 1,
    PDOCK_FLAG_ASKED = 2,
    PDOCK_FLAG_LAST = 4 /* beside one of them, until the order check: it ran behind the group (leavers.rs) */
};
static int pdock_mode;
static uint64_t pdock_rows_from = 1, pdock_rows_to = 0;
static unsigned char pdock_flag
        [PPAR_MAX_TASKS]; /* the key stage: 1 the behaviour is there, 2 a waypoint asks for it, 0 neither */
static unsigned char
        pdock_steer[PPAR_MAX_TASKS]; /* the key stage: a Steering model (only such an agent can have one) */
static uint32_t pdock_seq[PPAR_MAX_TASKS];
static volatile LONG pdock_seq_next;
static _Thread_local int pdock_own_thread;
static uint64_t pdock_passes, pdock_flagged, pdock_merged, pdock_at_risk, pdock_order_differs,
        pdock_last_differs, pdock_rows, pdock_dropped;
static uint64_t pdock_asked_sum;
static uint32_t pdock_last_pass_count = 1u;
static volatile LONG64 pdock_late, pdock_late_tick;
typedef struct {
    pdock_fields before, after;
    unsigned char own, used;
} pdock_trace;
static pdock_trace *pdock_traces; /* PPAR_MAX_TASKS of them, made when rows are asked for */
static char pdock_ring[PDOCK_RING][400];
static volatile LONG pdock_ring_write, pdock_ring_read;
/* gate.dock_path_group(mode, from, to): 0 off, 1 on, 2 observe; rows of steps [from, to] (to < from:
 * none). Before the first admitted frame (the pass reads it on the pathing thread). */
static int pdock_arm(int mode, uint64_t from, uint64_t to) {
    if (mode < PDOCK_OFF || mode > PDOCK_OBSERVE) {
        return 0;
    }
    if (mode && to >= from && !pdock_traces &&
        !(pdock_traces = VirtualAlloc(NULL, sizeof(*pdock_traces) * PPAR_MAX_TASKS, MEM_COMMIT | MEM_RESERVE,
                                      PAGE_READWRITE))) {
        return 0;
    }
    pdock_mode = mode;
    pdock_rows_from = from;
    pdock_rows_to = to;
    return 1;
}
static int pdock_rows_now(void) {
    return pdock_mode && pdock_traces && stats.issued >= pdock_rows_from && stats.issued <= pdock_rows_to;
}
/* The group order the merged group runs its tasks in: by key with keyed turns (keyless last, in task
 * order), else task order. */
static int pdock_before(uint32_t a, uint32_t b) {
    if (ppar_now) {
        const uint64_t p = ppar_ids[a] - 1u, q = ppar_ids[b] - 1u;
        if (p != q) {
            return p < q;
        }
    }
    return a < b;
}
/* Around one agent's update (its group's thread). */
static void pdock_enter(uint32_t i, const unsigned char *agent) {
    if (!pdock_mode) {
        return;
    }
    const int rows = pdock_rows_now();
    if (!pdock_flag[i] && !rows) {
        return;
    }
    if (pdock_flag[i]) {
        pdock_seq[i] = (uint32_t)InterlockedIncrement(&pdock_seq_next);
    }
    if (rows) {
        pdock_trace *r = &pdock_traces[i];
        r->used = 0;
        r->own = (unsigned char)pdock_own_thread;
        pdock_read(pdock_behaviour(agent), &r->before);
    }
}
static void pdock_leave(uint32_t i, const unsigned char *agent) {
    if (!pdock_mode) {
        return;
    }
    const int rows = pdock_rows_now();
    if (!pdock_flag[i] && !pdock_steer[i] && !rows) {
        return; /* no Steering model: no dock behaviour can appear in its update */
    }
    const unsigned char *beh = pdock_flag[i] && !rows ? NULL : pdock_behaviour(agent);
    if (!pdock_flag[i] && beh) {
        InterlockedIncrement64(&pdock_late);
        InterlockedExchange64(&pdock_late_tick, (LONG64)stats.issued);
    }
    if (!rows) {
        return;
    }
    pdock_trace *r = &pdock_traces[i];
    if (!pdock_flag[i] && !beh) {
        return; /* a row for an agent that is a dock path agent before or after its update */
    }
    if (!pdock_flag[i]) {
        r->own = (unsigned char)pdock_own_thread;
    }
    pdock_read(beh, &r->after);
    r->used = 1;
}
static void pdock_row_push(const char *text, int n) {
    if (n <= 0) {
        return;
    }
    const LONG w = pdock_ring_write;
    if (w - InterlockedCompareExchange(&pdock_ring_read, 0, 0) >= (LONG)PDOCK_RING) {
        ++pdock_dropped;
        return;
    }
    memcpy(pdock_ring[w % PDOCK_RING], text, (size_t)n + 1u);
    MemoryBarrier();
    InterlockedExchange(&pdock_ring_write, w + 1);
    ++pdock_rows;
}
static int pdock_fields_text(char *out, size_t cap, const char *tag, const pdock_fields *f) {
    return snprintf(out, cap, " %s=%d:%x:%016llx:%x:%d:%08x:%08x:%08x:%u:%08x,%08x,%08x", tag, f->ok, f->vt,
                    (unsigned long long)f->dock, f->path, (int)f->slot, f->p28, f->p2c, f->p90, f->phase,
                    f->fx, f->fy, f->fz);
}
/* After every group is done (the pathing thread): the order check and the rows. */
static void pdock_after_pass(uint32_t t) {
    if (!pdock_mode) {
        return;
    }
    if (!pdock_last_pass_count && !pdock_rows_now()) {
        return;
    }
    static uint32_t list[PDOCK_FLAGGED_MAX];
    uint32_t n = 0;
    for (uint32_t i = 0; i < t && n < PDOCK_FLAGGED_MAX; i++) {
        if (pdock_flag[i] & PDOCK_FLAG_LAST) {
            pdock_flag[i] &= (unsigned char)~PDOCK_FLAG_LAST;
        } else if (pdock_flag[i]) {
            uint32_t at = n++; /* insertion into the merged group's order */
            while (at && pdock_before(i, list[at - 1])) {
                list[at] = list[at - 1];
                --at;
            }
            list[at] = i;
        }
    }
    int differs = 0;
    for (uint32_t k = 1; k < n; k++) {
        if (pdock_seq[list[k]] < pdock_seq[list[k - 1]]) {
            differs = 1;
        }
    }
    if (differs) {
        ++pdock_order_differs;
        pdock_last_differs = stats.issued;
    }
    if (!pdock_rows_now()) {
        return;
    }
    unsigned written = 0;
    for (uint32_t i = 0; i < t; i++) {
        pdock_trace *r = &pdock_traces[i];
        if (!r->used) {
            continue;
        }
        r->used = 0;
        if (written >= PDOCK_ROWS_PASS) {
            ++pdock_dropped;
            continue;
        }
        const ppar_task *k = &ppar_tasks[i];
        char row[400];
        int at = snprintf(
                row, sizeof(row),
                "tick=%llu key=%016llx batch=%u place=%u group=%u seq=%u own=%u flagged=%u differs=%d",
                (unsigned long long)stats.issued, (unsigned long long)ppar_ids[i], (unsigned)k->batch,
                (unsigned)(i - ppar_jobs[k->batch].first), ppar_find(i), pdock_seq[i], (unsigned)r->own,
                (unsigned)pdock_flag[i], differs);
        if (at > 0 && (size_t)at < sizeof(row)) {
            at += pdock_fields_text(row + at, sizeof(row) - (size_t)at, "before", &r->before);
        }
        if (at > 0 && (size_t)at < sizeof(row)) {
            at += pdock_fields_text(row + at, sizeof(row) - (size_t)at, "after", &r->after);
        }
        if (at > 0 && (size_t)at < sizeof(row)) {
            pdock_row_push(row, at);
            ++written;
        }
    }
}
/* gate.dock_path_group_row(): the next DOCK_PATH_ROW (without its tag) or 0. */
static int pdock_row_next(char *out, size_t cap) {
    const LONG r = pdock_ring_read;
    if (r == InterlockedCompareExchange(&pdock_ring_write, 0, 0)) {
        return 0;
    }
    const int n = snprintf(out, cap, "%s", pdock_ring[r % PDOCK_RING]);
    InterlockedExchange(&pdock_ring_read, r + 1);
    return n > 0 && (size_t)n < cap ? n : 0;
}
static int pdock_status(char *out, size_t cap) {
    static const char *const names[3] = {"off", "on", "observe"};
    return snprintf(out, cap, " dock=%s:%llu:%llu:%llu:%llu:%llu:%llu:%llu:%llu:%llu:%lld:%lld",
                    names[pdock_mode >= 0 && pdock_mode < 3 ? pdock_mode : 0],
                    (unsigned long long)pdock_passes, (unsigned long long)pdock_flagged,
                    (unsigned long long)pdock_merged, (unsigned long long)pdock_at_risk,
                    (unsigned long long)pdock_order_differs, (unsigned long long)pdock_last_differs,
                    (unsigned long long)pdock_rows, (unsigned long long)pdock_dropped,
                    (unsigned long long)pdock_asked_sum,
                    (long long)InterlockedCompareExchange64(&pdock_late, 0, 0),
                    (long long)InterlockedCompareExchange64(&pdock_late_tick, 0, 0));
}

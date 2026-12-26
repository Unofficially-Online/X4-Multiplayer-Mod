/* Spline phase: X4's route calculator thread runs only at two fixed points of each step, and each route's
 * obstacle vector is canonicalized into portable-ID order before SplineCalculator::Run mutates waypoints.
 * The calculator reads the live world whenever its thread gets to a job, so a busy PC computes a route
 * from another world than the others; and 0xeb55a0 fills request->obstacles from unsorted ComponentViewCache
 * child vectors (0x4834c0 / 0x4835e0), so client-local cache order would change obstacle avoidance waypoints.
 * The phase holds the calculator, the main thread drains both its queues, and scw_hook sorts the obstacles.
 * Turn on: native_gate_spline_phase, on in every session.
 * Limits: while the game's steps run a job is held up to 150 s, longer than any player is waited for; before the first
 * step and behind the stop 10 s. Then it runs anyway and is counted. A drain past 25 s stops the gate (199).
 * History: docs/native/history/spline_calc_watch.md (shared with its watches) */

#ifndef X4MP_RUST_SPLINE_PHASE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The entries of X4's route request job and steering path job jump to stubs on our page; trampolines there
 * replay the entries' first instructions. The hooks wait until the main thread opens the phase. The path
 * release opens it before it releases the pathing pass and after it joins it, and waits until both queues are
 * empty; nothing else moves the world meanwhile. */

/* Entry points (callers in core/gate.c unless named).
 *   scw_phase_arm()            lua_spline_phase: the probe, before the first admitted step (session default)
 *   scw_install()              scw_phase_arm, and the test delay: the hooks, once
 *   scw_phase_drain(point)     the pathing pass's release (point 0) and after its join (point 1), every step
 *   scw_hook, scw_steer_hook   called by X4's calculator thread through the two patched entries
 *   scw_overlaps, scw_unpatch_copy   the gate's pin and copy helpers: X4's own bytes under the patches
 *   scw_check(), scw_owned()   every gate tick and the ownership list: sites ours, else 199
 *   scw_restore()              finish(), at the stop: a held calculator runs on, X4's bytes back
 *   scw_status(out, size)      lua_spline_calc_watch_status: one row for the phase and its diagnostics
 * Also read: scw_frame_open and scw_frame_qpc, set by core/gate.c around the gated frame;
 * scw_phase_on, read by determinism/flight/spline.h (the join is not needed while the phase holds). */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_spline_phase   on in every session: routes and steering path jobs at the phase points
 *   Stop reason: SCW_STOP_REASON, a site changed, a queue unreadable or a drain timed out.
 *   Status: scw_status, one line for the phase and its diagnostics (phase=, xform=, delay=, steer=, us=,
 *   max=, rqw=); tests parse its keys. */

/* ---- X4 facts and the hooks' state ---- */

#include "determinism/flight/spline_phase/types.h"
/* Both entries (the route request's 0xec0cb0 and the steering path job's 0xecc6f0) begin with these seven bytes. */
static const unsigned char scw_original[7] = {0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08};
/* The hook: installed at arming on the UI thread, restored by the gate thread; scw_any is read by the gate's
 * copy helpers on any thread. */
static int scw_installed, scw_restored;
static unsigned char *scw_page;
static volatile LONG scw_any;
/* Set by gate_step around the gated frame's original FrameTick (core/gate.c): inside it, and the frame's
 * start (QPC). */
static volatile LONG scw_frame_open;
static volatile LONG64 scw_frame_qpc;
static LONG64 scw_qpc_hz;

/* ---- The phase: facts and state ---- */

/* The calculator's two queues: each pops a job under its lock, runs it, publishes it, and only then takes it
 * off the count. A held job runs anyway past SCW_PHASE_WAIT_MS, while steps run past SCW_PHASE_HOLDS of them; a drain
 * past SCW_DRAIN_MS stops the gate. */
/* The phase: on, its event (the main thread sets it while it drains), the bounds, the status's counts. */
static int scw_phase_on;
static HANDLE scw_phase_event;
static DWORD scw_drain_ms = SCW_DRAIN_MS, scw_hold_ms = SCW_PHASE_WAIT_MS; /* tests: shorter */
static volatile LONG64 scw_phase_drains, scw_phase_jobs, scw_phase_held, scw_phase_timeouts, scw_phase_max_us;
static volatile LONG64 scw_steer_calls, scw_steer_held;
/* The route queue's lock and count, the steering queue's: set at the install (tests: their own). */
static CRITICAL_SECTION *scw_queue_lock, *scw_steer_lock;
static const uint64_t *scw_queue_at, *scw_steer_at;

static volatile LONG64 scw_calls, scw_in_frame_calls, scw_failures;
static volatile LONG64 scw_obs_sorted, scw_obs_reordered;
static const char *scw_stage = "idle";
static volatile LONG64 scw_route_us_sum, scw_steer_us_sum, scw_route_us_max, scw_steer_us_max;
/* A job's time, in the hook after the original (the calculator thread). */
static void scw_job_done(int steer, LONG64 us) {
    if (us < 0) {
        us = 0;
    }
    volatile LONG64 *tm = steer ? &scw_steer_us_max : &scw_route_us_max;
    if (us > *tm) {
        *tm = us;
    }
    InterlockedAdd64(steer ? &scw_steer_us_sum : &scw_route_us_sum, us);
}

/* ---- The phase: drain and hold ---- */

/* Both queues' counts under X4's own locks: 1 when read. */
static int scw_queue_count(uint64_t *count) {
    if (!scw_queue_lock || !scw_queue_at || !scw_steer_lock || !scw_steer_at) {
        return 0;
    }
    uint64_t routes = 0, jobs = 0;
    EnterCriticalSection(scw_queue_lock);
    int ok = read_local(scw_queue_at, &routes, 8);
    LeaveCriticalSection(scw_queue_lock);
    EnterCriticalSection(scw_steer_lock);
    ok = ok && read_local(scw_steer_at, &jobs, 8);
    LeaveCriticalSection(scw_steer_lock);
    *count = routes + jobs;
    return ok;
}
/* The main thread at a phase point (0 before the pass's release, 1 after its join): let the calculator run
 * until its queues are empty. 0: unreadable or timed out (stop). */
static int scw_phase_drain(unsigned point) {
    (void)point;
    if (!scw_phase_on || !scw_phase_event) {
        return 1;
    }
    uint64_t count = 0;
    if (!scw_queue_count(&count)) {
        if (InterlockedIncrement64(&scw_failures) == 1) {
            scw_stage = "phase_queue";
        }
        return 0;
    }
    if (!count) {
        return 1;
    }
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    const LONG64 before = InterlockedCompareExchange64(&scw_calls, 0, 0) +
                          InterlockedCompareExchange64(&scw_steer_calls, 0, 0);
    InterlockedIncrement64(&scw_phase_drains);
    SetEvent(scw_phase_event);
    const DWORD start = GetTickCount();
    for (;;) {
        if (!scw_queue_count(&count)) {
            ResetEvent(scw_phase_event);
            if (InterlockedIncrement64(&scw_failures) == 1) {
                scw_stage = "phase_queue";
            }
            return 0;
        }
        if (!count) {
            break;
        }
        if (GetTickCount() - start > scw_drain_ms) {
            ResetEvent(scw_phase_event);
            if (InterlockedIncrement64(&scw_failures) == 1) {
                scw_stage = "phase_drain_timeout";
            }
            return 0;
        }
        SwitchToThread();
    }
    ResetEvent(scw_phase_event);
    QueryPerformanceCounter(&t1);
    InterlockedAdd64(&scw_phase_jobs, InterlockedCompareExchange64(&scw_calls, 0, 0) +
                                              InterlockedCompareExchange64(&scw_steer_calls, 0, 0) - before);
    const LONG64 us = scw_qpc_hz ? (t1.QuadPart - t0.QuadPart) * 1000000 / scw_qpc_hz : 0;
    if (us > scw_phase_max_us) {
        scw_phase_max_us = us;
    }
    return 1;
}
/* The calculator's entry while the phase is on: wait for it to open (bounded).
 * kind: 1 a route, 2 a steering job (parked). */
static void scw_phase_hold(void) {
    if (!scw_phase_on || !scw_phase_event || WaitForSingleObject(scw_phase_event, 0) == WAIT_OBJECT_0) {
        return;
    }
    InterlockedIncrement64(&scw_phase_held);
    /* Another player's PC may stand, or this step's pathing pass: a route worked out meanwhile would read another world than
     * the other PCs' do. Before the first step and behind the stop nobody opens the phase. */
    for (unsigned i = 1; WaitForSingleObject(scw_phase_event, scw_hold_ms) != WAIT_OBJECT_0; i++) {
        if (i >= SCW_PHASE_HOLDS || !stats.active || !stats.issued) {
            InterlockedIncrement64(&scw_phase_timeouts); /* it runs, counted */
            return;
        }
    }
}

/* ---- The test delay (test only) ---- */

/* native_gate_spline_calc_delay = {slot, ms}, that client alone: the worker sleeps ms at the entry of every
 * job, before the phase's hold, as a worker does that a busy PC keeps from its processor. */
static volatile LONG scw_delay_ms;
static volatile LONG64 scw_delayed;
static void scw_delay_wait(void) {
    const LONG ms = InterlockedCompareExchange(&scw_delay_ms, 0, 0);
    if (ms > 0) {
        InterlockedIncrement64(&scw_delayed);
        Sleep((DWORD)ms);
    }
}

/* ---- Route obstacle order ---- */

/* One obstacle entry for canonical ordering: saved IDs first, then created IDs, then unmapped/null in X4's
 * original relative order. Only the vector's elements are permuted in place; no pointer is ever dropped or
 * duplicated, preserving the component refcounts incremented by 0x4835e0. */
typedef struct {
    uint64_t key;
    uintptr_t pointer;
    uint32_t index;
    uint32_t klass;
} scw_obstacle_entry;
static int scw_obstacle_less(const scw_obstacle_entry *a, const scw_obstacle_entry *b) {
    if (a->klass != b->klass) {
        return a->klass < b->klass;
    }
    if (a->klass != WORLD_KEY_NONE && a->key != b->key) {
        return a->key < b->key;
    }
    return a->index < b->index;
}
static int scw_obstacle_compare(const void *a, const void *b) {
    const scw_obstacle_entry *x = a, *y = b;
    return scw_obstacle_less(x, y) ? -1 : scw_obstacle_less(y, x) ? 1 : 0;
}
/* Canonicalize *(request + 0x10) (std::vector<U::Component *>) in place. Returns 1 if reordered, 0 if
 * unchanged, absent, empty, single-element, or unreadable. */
static int scw_sort_obstacles(void *request) {
    uintptr_t vec = 0;
    if (!request || !x4_spline_request_read_obstacles_at(request, &vec, sizeof(vec)) || !vec) {
        return 0;
    }
    uintptr_t head[3];
    if (!read_local((const void *)vec, head, sizeof(head)) || !head[0] || (head[0] & 7u) ||
        head[1] < head[0] || head[2] < head[1] || ((head[1] - head[0]) & 7u)) {
        return 0;
    }
    const size_t count = (size_t)((head[1] - head[0]) / sizeof(uintptr_t));
    if (count < 2u || count > SCW_OBSTACLES_MAX) {
        return 0;
    }
    uintptr_t stack_raw[SCW_OBSTACLES_STACK];
    scw_obstacle_entry stack_entries[SCW_OBSTACLES_STACK];
    uintptr_t *raw = stack_raw;
    scw_obstacle_entry *entries = stack_entries;
    if (count > SCW_OBSTACLES_STACK) {
        raw = (uintptr_t *)malloc(count * sizeof(*raw));
        entries = (scw_obstacle_entry *)malloc(count * sizeof(*entries));
        if (!raw || !entries) {
            free(raw);
            free(entries);
            return 0;
        }
    }
    int reordered = 0;
    if (!read_local((const void *)head[0], raw, count * sizeof(*raw))) {
        goto done;
    }
    for (size_t i = 0; i < count; i++) {
        const uintptr_t ptr = raw[i];
        uint64_t runtime = 0, key = 0;
        unsigned klass = WORLD_KEY_NONE;
        if (ptr) {
            if (!read_local((const unsigned char *)ptr + X4_OFF_COMPONENT_RUNTIME_ID, &runtime,
                            sizeof(runtime))) {
                goto done;
            }
            if (runtime) {
                key = world_identity_key(runtime, &klass);
                if (!key || klass > WORLD_KEY_NONE) {
                    key = 0;
                    klass = WORLD_KEY_NONE;
                }
            }
        }
        entries[i].key = key;
        entries[i].pointer = ptr;
        entries[i].index = (uint32_t)i;
        entries[i].klass = (uint32_t)klass;
    }
    InterlockedIncrement64(&scw_obs_sorted);
    if (count <= SCW_OBSTACLES_INSERTION) {
        for (size_t i = 1; i < count; i++) {
            scw_obstacle_entry v = entries[i];
            size_t j = i;
            while (j && scw_obstacle_less(&v, &entries[j - 1])) {
                entries[j] = entries[j - 1];
                --j;
            }
            entries[j] = v;
        }
    } else {
        qsort(entries, count, sizeof(*entries), scw_obstacle_compare);
    }
    int moved = 0;
    for (size_t i = 0; i < count; i++) {
        if (entries[i].index != i) {
            moved = 1;
            break;
        }
    }
    if (!moved) {
        goto done;
    }
    int ok = 0;
    __try {
        uintptr_t *out = (uintptr_t *)head[0];
        for (size_t i = 0; i < count; i++) {
            out[i] = entries[i].pointer;
        }
        ok = 1;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        ok = 0;
    }
    if (ok) {
        InterlockedIncrement64(&scw_obs_reordered);
        reordered = 1;
    }
done:
    if (count > SCW_OBSTACLES_STACK) {
        free(raw);
        free(entries);
    }
    return reordered;
}

/* ---- The hooks, ---- */

/* The route request's entry: the delay, the phase's hold, obstacle canonicalization, then X4's job. */
static __attribute__((noinline)) uint64_t scw_hook(void *request, void *a2, void *a3, void *a4) {
    scw_delay_wait(); /* SPLINE_CALC_DELAY (test only): a starved worker */
    scw_phase_hold(); /* SPLINE_PHASE: only inside a phase */
    scw_sort_obstacles(request);
    InterlockedIncrement64(&scw_calls);
    const int open_in = InterlockedCompareExchange(&scw_frame_open, 0, 0) != 0;
    if (open_in) {
        InterlockedIncrement64(&scw_in_frame_calls);
    }
    LARGE_INTEGER j0, j1;
    QueryPerformanceCounter(&j0);
    const uint64_t result = ((scw_fn)(void *)(scw_page + SCW_TRAMP))(request, a2, a3, a4);
    QueryPerformanceCounter(&j1);
    const LONG64 job_us = scw_qpc_hz ? (LONG64)((j1.QuadPart - j0.QuadPart) * 1000000 / scw_qpc_hz) : 0;
    scw_job_done(0, job_us);
    return result;
}
/* STEER_PHASE: the steering path job's entry (one worker; the job's own code runs unchanged). */
static __attribute__((noinline)) void scw_steer_hook(void *job) {
    scw_delay_wait(); /* SPLINE_CALC_DELAY (test only): a starved worker */
    if (scw_phase_on && scw_phase_event && WaitForSingleObject(scw_phase_event, 0) != WAIT_OBJECT_0) {
        InterlockedIncrement64(&scw_steer_held);
    }
    scw_phase_hold();
    InterlockedIncrement64(&scw_steer_calls);
    LARGE_INTEGER j0, j1;
    QueryPerformanceCounter(&j0);
    ((scw_steer_fn)(void *)(scw_page + SCW_STEER_TRAMP))(job);
    QueryPerformanceCounter(&j1);
    const LONG64 job_us = scw_qpc_hz ? (LONG64)((j1.QuadPart - j0.QuadPart) * 1000000 / scw_qpc_hz) : 0;
    scw_job_done(1, job_us);
}

/* ---- The page, the entries (determinism/flight/safe_pos_order.h's scheme) ---- */

/* The page's code: each entry's stub and trampoline, the two transform stubs. */
static void scw_code(unsigned char out[SCW_CODE]) {
    memset(out, 0xcc, SCW_CODE);
    spo_jump_to(out + SCW_STUB, (const void *)scw_hook);
    memcpy(out + SCW_TRAMP, scw_original, 7);
    spo_jump_to(out + SCW_TRAMP + 7, (const void *)(X4P(SCW_RESUME)));
    spo_jump_to(out + SCW_STEER_STUB, (const void *)scw_steer_hook);
    memcpy(out + SCW_STEER_TRAMP, scw_original, 7);
    spo_jump_to(out + SCW_STEER_TRAMP + 7, (const void *)(X4P(SCW_STEER_RESUME)));
}
static int scw_reach_one(const unsigned char *page, unsigned stub, unsigned entry) {
    const intptr_t d = (intptr_t)(page + stub) - (intptr_t)(X4P(entry) + 5);
    return d > INT32_MIN + 0x2000 && d < INT32_MAX - 0x2000;
}
static int scw_reach(const unsigned char *page) {
    return scw_reach_one(page, SCW_STUB, SCW_ENTRY) && scw_reach_one(page, SCW_STEER_STUB, SCW_STEER_ENTRY);
}
static unsigned char *scw_alloc_page(void) {
    const uintptr_t at = (uintptr_t)(X4P(SCW_PAGE_ANCHOR)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            const uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            if (scw_reach(p)) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int scw_write_page(void) {
    DWORD old, ignored;
    if (!VirtualProtect(scw_page, 0x1000, PAGE_READWRITE, &old)) {
        return 0;
    }
    memset(scw_page, 0xcc, 0x1000);
    scw_code(scw_page);
    if (!VirtualProtect(scw_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), scw_page, 0x1000);
    return 1;
}
static int scw_page_ok(void) {
    unsigned char want[SCW_CODE];
    if (!scw_page) {
        return 0;
    }
    scw_code(want);
    return !memcmp(scw_page, want, SCW_CODE);
}
/* An entry's seven bytes while installed: jmp rel32 to its stub, two int3. */
static const unsigned scw_entries[SCW_ENTRIES] = {SCW_ENTRY, SCW_STEER_ENTRY},
                      scw_stubs[SCW_ENTRIES] = {SCW_STUB, SCW_STEER_STUB};
static void scw_patch_bytes_at(unsigned i, unsigned char out[7]) {
    const int32_t rel = (int32_t)((intptr_t)(scw_page + scw_stubs[i]) - (intptr_t)(X4P(scw_entries[i]) + 5));
    out[0] = 0xe9;
    memcpy(out + 1, &rel, 4);
    out[5] = 0xcc;
    out[6] = 0xcc;
}
/* One entry: 0 the original, 1 ours, -1 anything else. */
static int scw_entry_state(unsigned i) {
    unsigned char now[7], ours[7];
    memcpy(now, (const void *)(X4P(scw_entries[i])), 7);
    if (!memcmp(now, scw_original, 7)) {
        return 0;
    }
    if (scw_page && scw_reach(scw_page)) {
        scw_patch_bytes_at(i, ours);
        if (!memcmp(now, ours, 7)) {
            return 1;
        }
    }
    return -1;
}
/* Both entries: 0 both original, 1 both ours, -1 anything else (one of each too). */
static int scw_state(void) {
    const int a = scw_entry_state(0), b = scw_entry_state(1);
    return a == b ? a : -1;
}
/* The calculator loop as the phase reads it: the route queue's lock it pops under, its call of the route
 * entry, the publication, and only then the count's decrement. */
static int scw_loop_pins(void) {
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    unsigned char a[7],b[5],c[6],e[8];int32_t d1,d2,d3;
    if(!read_local(X4P(0x1099722),a,7) || !read_local(X4P(0x109976c),b,5) || !read_local(X4P(0x1099792),c,6) || !read_local(X4P(0x10997b3),e,8)) return 0;
    memcpy(&d1,a+3,4);memcpy(&d2,b+1,4);memcpy(&d3,e+3,4);
    static const unsigned char lea[3]={0x48,0x8d,0x0d},xchg[6]={0x87,0x83,0xa8,0x00,0x00,0x00},sub[3]={0x48,0x83,0x2d};
    return !memcmp(a,lea,3) && X4REL(0x1099729u,d1)==SCW_QUEUE_LOCK && b[0]==0xe8 && X4REL(0x1099771u,d2)==SCW_ENTRY &&
          // clang-format on
          !memcmp(c, xchg, 6) && !memcmp(e, sub, 3) && e[7] == 1 && X4REL(0x10997bbu, d3) == SCW_QUEUE_COUNT;
}
/* The same loop's steering part: the lock it takes the front job under, its call of the steering entry, the
 * publication, and only then the count's decrement. */
static int scw_steer_loop_pins(void) {
    unsigned char a[7], b[5], c[3], e[8];
    int32_t d1, d2, d3;
    if (!read_local(X4P(0x1099807), a, 7) || !read_local(X4P(0x1099851), b, 5) ||
        !read_local(X4P(0x109985b), c, 3) || !read_local(X4P(0x109986b), e, 8)) {
        return 0;
    }
    memcpy(&d1, a + 3, 4);
    memcpy(&d2, b + 1, 4);
    memcpy(&d3, e + 3, 4);
    static const unsigned char lea[3] = {0x48, 0x8d, 0x0d}, xchg[3] = {0x87, 0x43, 0x58},
                               sub[3] = {0x48, 0x83, 0x2d};
    return !memcmp(a, lea, 3) && X4REL(0x109980eu, d1) == SCW_STEER_LOCK && b[0] == 0xe8 &&
           X4REL(0x1099856u, d2) == SCW_STEER_ENTRY && !memcmp(c, xchg, 3) && !memcmp(e, sub, 3) &&
           e[7] == 1 && X4REL(0x1099873u, d3) == SCW_STEER_COUNT;
}
/* Both entries' functions and both loop parts are X4's own. */
static int scw_pins(void) {
    static unsigned char body[SCW_SIZE];
    if (!read_local(X4P(SCW_ENTRY), body, SCW_SIZE) || !hash_ok(body, SCW_SIZE, SCW_SHA) ||
        memcmp(body, scw_original, 7) || !scw_loop_pins()) {
        return 0;
    }
    return read_local(X4P(SCW_STEER_ENTRY), body, SCW_SIZE) && hash_ok(body, SCW_SIZE, SCW_STEER_SHA) &&
           !memcmp(body, scw_original, 7) && scw_steer_loop_pins();
}
static int scw_overlaps(const void *source, size_t bytes) {
    if (!*(volatile LONG *)&scw_any || !image || !source || !bytes) {
        return 0;
    }
    const uintptr_t a = (uintptr_t)source;
    for (unsigned k = 0; k < SCW_ENTRIES; k++) {
        const uintptr_t lo = (uintptr_t)(X4P(scw_entries[k])), hi = lo + 7;
        if (a < hi && a + bytes > lo) {
            return 1;
        }
    }
    return 0;
}
static void scw_unpatch_copy(const void *source, void *copy, size_t bytes) {
    if (!scw_overlaps(source, bytes)) {
        return;
    }
    const uintptr_t a = (uintptr_t)source;
    for (unsigned k = 0; k < SCW_ENTRIES; k++) {
        const uintptr_t lo = (uintptr_t)(X4P(scw_entries[k]));
        for (unsigned i = 0; i < 7; i++) {
            if (lo + i >= a && lo + i < a + bytes) {
                ((unsigned char *)copy)[lo + i - a] = scw_original[i];
            }
        }
    }
}
#include "determinism/flight/spline_phase/c_kept.h"
/* Both entries to ours (install) or back, every other thread suspended; all or none. */
static int scw_switch(int install) {
    if (install) {
        InterlockedExchange(&scw_any, 1);
    }
    for (unsigned attempt = 0; attempt < 200; attempt++) {
        if (!pmath_freeze()) {
            break;
        }
        if (!scw_window_clear()) {
            pmath_thaw();
            Sleep(1);
            continue;
        }
        unsigned done = 0;
        int ok = 1;
        for (unsigned k = 0; k < SCW_ENTRIES && ok; k++) {
            unsigned char ours[7];
            scw_patch_bytes_at(k, ours);
            if (view_cas_bytes(scw_entries[k], install ? scw_original : ours, install ? ours : scw_original,
                               7)) {
                done |= 1u << k;
            } else {
                ok = 0;
            }
        }
        if (!ok) {
            for (unsigned k = 0; k < SCW_ENTRIES; k++) {
                if (done & (1u << k)) { /* undo */
                    unsigned char ours[7];
                    scw_patch_bytes_at(k, ours);
                    view_cas_bytes(scw_entries[k], install ? ours : scw_original,
                                   install ? scw_original : ours, 7);
                }
            }
        }
        pmath_thaw();
        if (ok != install) {
            InterlockedExchange(&scw_any, 0);
        }
        return ok;
    }
    if (install) {
        InterlockedExchange(&scw_any, 0);
    }
    return 0;
}
static int scw_owned(void); /* below */
/* The entry hook, used by the phase and the test delay: UI thread, before the first admitted frame. */
static int scw_install(void) {
    if (scw_installed) {
        return scw_owned();
    }
    if (!stats.active || stats.issued || (boot_mode && boot_phase) || GetCurrentThreadId() != ui_thread) {
        scw_stage = "state";
        return 0;
    }
    if (!scw_pins()) {
        scw_stage = "pins";
        return 0;
    }
    if (scw_state() != 0) {
        scw_stage = "entry";
        return 0;
    }
    {
        LARGE_INTEGER hz;
        QueryPerformanceFrequency(&hz);
        scw_qpc_hz = hz.QuadPart;
    }
    scw_queue_lock = (CRITICAL_SECTION *)(X4P(SCW_QUEUE_LOCK));
    scw_queue_at = (const uint64_t *)(X4P(SCW_QUEUE_COUNT));
    scw_steer_lock = (CRITICAL_SECTION *)(X4P(SCW_STEER_LOCK));
    scw_steer_at = (const uint64_t *)(X4P(SCW_STEER_COUNT));
    if (!scw_page) {
        scw_page = scw_alloc_page();
    }
    if (!scw_page || !scw_write_page() || !scw_page_ok()) {
        scw_stage = "page";
        return 0;
    }
    scw_calls = scw_in_frame_calls = scw_failures = 0;
    scw_obs_sorted = scw_obs_reordered = 0;
    scw_restored = 0;
    if (!scw_switch(1)) {
        scw_stage = "busy";
        return 0;
    }
    scw_installed = 1;
    scw_stage = "armed";
    return 1;
}

/* ---- Arming the phase; ownership ---- */

/* gate.spline_phase(1): the calculator at the frame's phase points only (repeatable, as the setup's repeat
 * needs). */
static int scw_phase_arm(void) {
    if (scw_phase_on) {
        return scw_owned();
    }
    if (!scw_phase_event) {
        scw_phase_event = CreateEventW(NULL, TRUE, FALSE, NULL);
    }
    if (!scw_phase_event) {
        scw_stage = "phase_event";
        return 0;
    }
    if (!scw_install()) {
        return 0;
    }
    scw_phase_drains = scw_phase_jobs = scw_phase_held = scw_phase_timeouts = scw_phase_max_us = 0;
    scw_steer_calls = scw_steer_held = 0;
    scw_phase_on = 1;
    return 1;
}
static int scw_owned(void) {
    if (!scw_installed) {
        return 1;
    }
    if (scw_state() != 1 || !scw_page_ok()) {
        return 0;
    }
    return 1;
}

/* ---- Check, restore, status (the status preserves the retired watch keys as zeroes) ---- */

/* Every gate tick: 0 (stop 199) when a site or the page changed, or a drain failed. */
static int scw_check(void) {
    if (InterlockedCompareExchange64(&scw_failures, 0, 0)) {
        return 0;
    }
    if (!scw_owned()) {
        scw_stage = "site_changed";
        InterlockedIncrement64(&scw_failures);
        return 0;
    }
    return 1;
}
/* At the stop: the phase opens, a held calculator runs on, X4's bytes back. */
static void scw_restore(void) {
    if (scw_phase_on) {
        scw_phase_on = 0;
        if (scw_phase_event) {
            SetEvent(scw_phase_event);
        }
    } /* a held calculator runs on */
    InterlockedExchange(&scw_delay_ms, 0);
    if (!scw_installed) {
        return;
    }
    if (scw_state() != 1) {
        scw_stage = "restore_foreign";
        return;
    }
    if (scw_switch(0)) {
        scw_installed = 0;
        scw_restored = 1;
        if (!InterlockedCompareExchange64(&scw_failures, 0, 0)) {
            scw_stage = "restored";
        }
    } else {
        scw_stage = "restore_busy";
    }
}
static int scw_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "installed", scw_installed);
    status_int(&row, "restored", scw_restored);
    status_text(&row, "stage", scw_stage);
    status_key(&row, "window");
    status_append_text(&row, "0:0");
    status_i64(&row, "calls", scw_calls);
    status_i64(&row, "in_frame", scw_in_frame_calls);
    status_i64(&row, "rows", 0);
    status_i64(&row, "dropped", 0);
    status_i64(&row, "failures", scw_failures);
    status_key(&row, "phase");
    status_append_int(&row, scw_phase_on);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_phase_drains);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_phase_jobs);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_phase_held);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_phase_timeouts);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_phase_max_us);
    status_key(&row, "xform");
    status_append_text(&row, "0:0");
    status_key(&row, "delay");
    status_append_int(&row, scw_delay_ms);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_delayed);
    status_key(&row, "steer");
    status_append_i64(&row, scw_steer_calls);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_steer_held);
    status_key(&row, "us");
    status_append_i64(&row, scw_route_us_sum);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_steer_us_sum);
    status_key(&row, "max");
    status_append_i64(&row, scw_route_us_max);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_steer_us_max);
    status_key(&row, "rqw");
    status_append_text(&row, "0:0:0");
    status_key(&row, "obs");
    status_append_i64(&row, scw_obs_sorted);
    status_append_text(&row, ":");
    status_append_i64(&row, scw_obs_reordered);
    return status_end(&row);
}
/* gate.spline_calc_delay(ms): test only; 1..SCW_DELAY_MAX_MS, repeatable with the same value (the setup's
 * repeat). */
static int scw_delay_arm(double ms) {
    if (!isfinite(ms) || floor(ms) != ms || ms < 1 || ms > SCW_DELAY_MAX_MS) {
        scw_stage = "delay";
        return 0;
    }
    if (scw_delay_ms) {
        return (LONG)ms == scw_delay_ms && scw_owned();
    }
    if (!scw_install()) {
        return 0;
    }
    scw_delayed = 0;
    InterlockedExchange(&scw_delay_ms, (LONG)ms);
    return 1;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/flight/spline_phase/rust_check.h"
#endif
#else
#include "determinism/flight/spline_phase/rust.h"
#endif

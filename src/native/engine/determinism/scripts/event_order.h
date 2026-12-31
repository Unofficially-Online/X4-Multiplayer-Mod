/* Event order: due events are delivered in an order that is the same on every PC.
 * X4 delivers the events that fall due at the same time in the heap-address order of their sources. Here each
 * pass's batch is reordered by run (one source's events of one time): time, then saved ID (created ID, runtime
 * ID), then native order.
 * On in every session: native_gate_event_order = true.
 * Limits: sources without a saved identity are ordered by runtime ID (local=); a failure stops (stop 80).
 * History: docs/native/history/event_order.md */

#ifndef X4MP_RUST_EVENT_ORDER /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Only the DeliverEvent call in ProcessDueEvents is redirected, through a thunk; X4's schedule is unchanged.
 * The first call of a pass reorders the undelivered rest of the batch by run. A run is one source's events of
 * one time: what only this PC has for a source (its player's radar has mapped more of a sector) must not carry
 * the source's other events along with it. Events inside a run keep their order. Each entry is still delivered
 * once, from the slot X4's loop is about to release.
 * View-local sources (UI elements) are delivered in place and left out of the order hash and the counts.
 * The Linux gate includes this file with EVENT_ORDER_OWN_PLATFORM: its own addresses, patch and reads. */

/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in determinism/scripts/lua/event_order_lua.h.
 *   event_order_arm()                       gate.event_order, before load: patch the delivery call
 *   event_order_deliver(source, event, t)   called by X4 through the thunk, for every due event
 *   event_order_deliver_with(...)           the body, with X4's parts as arguments (tests, the Linux gate)
 *   event_order_rows_arm_from(ticks, from)  gate.event_rows, before load: the rows' window
 *   event_order_restore()                   at the stop: X4's bytes back
 *   event_order_status(out, size)           the EVENT_ORDER status row
 *   event_order_row(index, out, size)       one census row
 *   event_order_scope_enter/leave/forward   set by pilot_death.h: a slot player's events in its scope
 *   event_order_catch_up                    set by anim_clock.h: its units caught up first
 *   event_order_ahead                       set when armed: the next events' objects into the cache
 *   event_order_clock                       set when armed: the times of a delivery by the event's kind
 *   event_order_word                        set by mission_owners.h: player 1's own word to a mod's scripts
 *   event_order_tls()                       also scan_mode.h: the delivering thread's TLS block */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_event_order       default on
 *   X4MP_EVENT_TIMES=0            the host's, for tests: one run for all events of a source, as before 0.29.8
 *   native_gate_event_rows        diagnostic: rows for this many ticks, at most EVENT_ORDER_ROW_TICKS_MAX
 *   native_gate_event_rows_from   diagnostic: the rows' window starts at this tick (a hot joiner's join tick)
 * Stop reason: 80 (core/gate.c), after any failure. */

#include "determinism/scripts/event_order/types.h"

#include "determinism/scripts/event_order/c_shared.h"

/* ---- Runs and their order ---- */

/* Vtable pointer as an image RVA; no virtual call is made. Foreign: ffffffff. */
static uint32_t event_order_rva(uint64_t pointer) {
    uintptr_t base = (uintptr_t)image;
    return base && pointer >= base && pointer < X4B(base, X4_RVA_IMAGE_END) ? (uint32_t)(X4RB(base, pointer))
                                                                            : 0xffffffffu;
}
static uint64_t event_order_fnv(uint64_t hash, const void *data, size_t size) {
    const unsigned char *p = data;
    for (size_t i = 0; i < size; i++) {
        hash ^= p[i];
        hash *= 0x100000001b3ULL;
    }
    return hash;
}
/* Monotone over finite doubles; NaN still gets a fixed place (strict order). */
static uint64_t event_order_time_key(uint64_t bits) {
    return bits & 0x8000000000000000ULL ? ~bits : bits | 0x8000000000000000ULL;
}
/* Order rank of a class: saved, created, runtime, cleared. Without created
 * runs the ranks of 0/1/2 keep the order of the class values. */
static unsigned event_order_rank(unsigned klass) {
    return klass == EVENT_ORDER_CREATED ? 1 : klass == EVENT_ORDER_SAVED ? 0 : klass + 1;
}
static int event_order_is_local(unsigned klass) {
    return klass == EVENT_ORDER_RUNTIME || klass == EVENT_ORDER_NONE;
}
static int event_order_compare(const void *a, const void *b) {
    const event_order_run *x = a, *y = b;
    if (x->time != y->time) {
        return x->time < y->time ? -1 : 1;
    }
    if (x->klass != y->klass) {
        return event_order_rank(x->klass) < event_order_rank(y->klass) ? -1 : 1;
    }
    if (x->id != y->id) {
        return x->id < y->id ? -1 : 1;
    }
    if (x->source != y->source) {
        return (uintptr_t)x->source < (uintptr_t)y->source ? -1 : 1;
    }
    return x->first < y->first ? -1 : x->first > y->first;
}
static event_order_entry event_order_read(const unsigned char *batch, uint64_t i) {
    event_order_entry e;
    const unsigned char *slot = batch + i * EVENT_ORDER_STRIDE;
    memcpy(&e.source, slot + X4_OFF_DUE_EVENT_SLOT_SOURCE, 8);
    memcpy(&e.event, slot + X4_OFF_DUE_EVENT_SLOT_EVENT, 8);
    memcpy(&e.time, slot + X4_OFF_DUE_EVENT_SLOT_TIME, 8);
    return e;
}
/* Saved ID first (class 0), else runtime ID (class 1); a cleared slot is class 2;
 * a created ID (portable keys on) is class 3. */
static int event_order_identify(unsigned runs) {
    int ok = 1;
#ifdef EVENT_ORDER_OWN_PLATFORM
    for (unsigned i = 0; ok && i < runs; i++) {
        event_order_run *r = &event_order_runs[i];
        uint64_t vtable = 0;
        r->klass = r->source ? 1 : 2;
        r->id = 0;
        ok = !r->source ||
             (gate_read_local(r->source + 8, &r->id, 8) && gate_read_local(r->source, &vtable, 8));
        r->type = r->source ? event_order_rva(vtable) : 0xffffffffu;
    }
#else
    __try {
        for (unsigned i = 0; i < runs; i++) {
            event_order_run *r = &event_order_runs[i];
            r->klass = r->source ? 1 : 2;
            r->id = r->source ? *(volatile uint64_t *)(r->source + 8) : 0;
            r->type = r->source ? event_order_rva(*(volatile uint64_t *)r->source) : 0xffffffffu;
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        ok = 0;
    }
#endif
    for (unsigned i = 0; ok && i < runs; i++) {
        event_order_run *r = &event_order_runs[i];
        unsigned klass = WORLD_KEY_NONE;
        uint64_t saved = r->klass == EVENT_ORDER_RUNTIME ? world_identity_key(r->id, &klass) : 0;
        if (saved) {
            r->klass = klass == WORLD_KEY_CREATED ? EVENT_ORDER_CREATED : EVENT_ORDER_SAVED;
            r->id = saved;
        }
    }
    return ok;
}

/* ---- Census rows ---- */

/* The delivering thread's game time: the Linux gate's own read, or the TLS block's. */
#ifdef EVENT_ORDER_OWN_PLATFORM
static uint64_t event_order_now(void) {
    uint64_t now = 0;
    unsigned char *tls = gate_tls_self();
    if (tls && !gate_read_local(tls + EVENT_ORDER_TLS_TIME, &now, 8)) {
        now = 0;
    }
    return now;
}
#else
/* noinline keeps MinGW's NtCurrentTeb inline out of a Clang SEH funclet (as ai_current_rng). */
static __attribute__((noinline)) void *event_order_tls(void) {
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return slots ? slots[0] : NULL;
}
static uint64_t event_order_now(void) {
    uint64_t now = 0;
    unsigned char *tls = event_order_tls();
    __try {
        if (tls) {
            memcpy(&now, tls + X4_OFF_THREAD_STATE_GAME_TIME, 8);
        }
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        now = 0;
    }
    return now;
}
#endif
/* Single writer (the delivering thread); a row is published by the cursor. */
static void event_order_record(uint64_t begin, unsigned runs, uint64_t now) {
    uint64_t cursor = (uint64_t)event_order_row_cursor;
    unsigned at = 0;
    for (unsigned k = 0; k < runs; k++) {
        const event_order_run *r = &event_order_runs[k];
        for (unsigned i = 0; i < r->length; i++, at++) {
            const event_order_entry *e = &event_order_entries[r->first + i];
            event_order_row_t *row = &event_order_ring[cursor % EVENT_ORDER_ROWS];
            uint64_t vtable = 0;
#ifdef EVENT_ORDER_OWN_PLATFORM
            if (e->event && !gate_read_local(e->event, &vtable, 8)) {
                vtable = 0;
                ++event_order_row_faults;
            }
#else
            __try {
                if (e->event) {
                    vtable = *(volatile uint64_t *)e->event;
                }
            } __except (EXCEPTION_EXECUTE_HANDLER) {
                vtable = 0;
                ++event_order_row_faults;
            }
#endif
            row->id = r->id;
            row->klass = (uint8_t)r->klass;
            row->source_type = r->type;
            row->event_type = event_order_rva(vtable);
            row->due = e->time;
            row->now = now;
            row->pass = (uint32_t)event_order_passes;
            row->slot = (uint32_t)(begin + at);
            row->tick = (uint32_t)stats.issued;
            row->phase = (uint8_t)boot_phase;
            InterlockedExchange64(&event_order_row_cursor, (LONG64)++cursor);
        }
    }
}

/* ---- One pass ---- */

/* Reorders [begin,end) of the batch; the prefix and every slot field other
 * than source/event/time stay in place. Pure stores follow all reads. */
static int event_order_sort(unsigned char *batch, uint64_t begin, uint64_t end, int boot) {
    if (begin >= end || end > EVENT_ORDER_CAPACITY) {
        event_order_stage = "range";
        return 0;
    }
    unsigned n = (unsigned)(end - begin), runs = 0;
    event_order_stage = "collect";
    for (unsigned i = 0; i < n; i++) {
        event_order_entries[i] = event_order_read(batch, begin + i);
        const uint64_t time = event_order_time_key(event_order_entries[i].time);
        if (runs && event_order_runs[runs - 1].source == event_order_entries[i].source) {
            if (event_order_by_source || event_order_runs[runs - 1].time == time) {
                ++event_order_runs[runs - 1].length;
                continue;
            }
            ++event_order_split;
        }
        event_order_run *r = &event_order_runs[runs++];
        r->source = event_order_entries[i].source;
        r->first = i;
        r->length = 1;
        r->time = time;
    }
    event_order_stage = "identity";
    if (!event_order_identify(runs)) {
        return 0;
    }
    qsort(event_order_runs, runs, sizeof(*event_order_runs), event_order_compare);
    uint64_t ties = 0, local_ties = 0, collisions = 0, moved = 0, local = 0, created = 0, view_runs = 0,
             view_entries = 0, hash = event_order_hash;
    unsigned at = 0;
    const event_order_run *p = NULL; /* the previous run that is not view-local */
    for (unsigned k = 0; k < runs; k++) {
        const event_order_run *r = &event_order_runs[k];
        if (r->first != at) {
            ++moved;
        }
        if (r->type == EVENT_ORDER_VIEW_LOCAL) {
            ++view_runs;
            view_entries += r->length;
            at += r->length;
            continue;
        }
        if (event_order_is_local(r->klass)) {
            ++local;
        } else if (r->klass == EVENT_ORDER_CREATED) {
            ++created;
        }
        if (p && p->time == r->time) {
            ++ties;
            if (event_order_is_local(p->klass) || event_order_is_local(r->klass)) {
                ++local_ties;
            }
            if (p->klass == r->klass && p->id == r->id && p->source != r->source) {
                ++collisions;
            }
        }
        uint64_t portable = event_order_is_local(r->klass) ? 0 : r->id, length = r->length, klass = r->klass;
        hash = event_order_fnv(
                event_order_fnv(event_order_fnv(event_order_fnv(hash, &klass, 8), &portable, 8),
                                &event_order_entries[r->first].time, 8),
                &length, 8);
        at += r->length;
        p = r;
    }
    if (at != n) {
        event_order_stage = "partition";
        return 0;
    }
    event_order_stage = "write";
    at = 0;
    for (unsigned k = 0; k < runs; k++) {
        for (unsigned i = 0; i < event_order_runs[k].length; i++, at++) {
            const event_order_entry *e = &event_order_entries[event_order_runs[k].first + i];
            unsigned char *slot = batch + (begin + at) * EVENT_ORDER_STRIDE;
            memcpy(slot + X4_OFF_DUE_EVENT_SLOT_SOURCE, &e->source, 8);
            memcpy(slot + X4_OFF_DUE_EVENT_SLOT_EVENT, &e->event, 8);
            memcpy(slot + X4_OFF_DUE_EVENT_SLOT_TIME, &e->time, 8);
            event_order_mark *m = &event_order_marks[begin + at];
            m->event = e->event;
            m->time = e->time;
            m->end = end;
        }
    }
    /* Marks past this pass belong to no live pass: an enclosing pass that is
     * still delivering owns only slots below begin. */
    for (uint64_t i = end; i < event_order_marked; i++) {
        event_order_marks[i].event = NULL;
    }
    event_order_marked = end;
    ++event_order_passes;
    event_order_boot_passes += boot != 0;
    event_order_total += n;
    event_order_run_total += runs;
    event_order_local += local;
    event_order_created += created;
    event_order_ties += ties;
    event_order_local_ties += local_ties;
    event_order_collisions += collisions;
    event_order_moved += moved;
    event_order_saturated += end == EVENT_ORDER_CAPACITY;
    event_order_view_runs += view_runs;
    event_order_view_entries += view_entries;
    event_order_hash = hash;
    event_order_last_count = n;
    event_order_last_runs = runs;
    event_order_stage = "done";
    if (event_order_rows_armed &&
        (boot || (stats.issued >= event_order_rows_from &&
                  stats.issued - event_order_rows_from <= event_order_rows_ticks))) {
        event_order_record(begin, runs, event_order_now());
    }
    return 1;
}
static uint64_t event_order_find(const unsigned char *batch, uint64_t count, const void *source,
                                 const void *event, uint64_t time) {
    for (uint64_t pass = 0; pass < 2; pass++) {
        uint64_t from = pass ? 0 : event_order_next,
                 to = pass ? (event_order_next < count ? event_order_next : count) : count;
        for (uint64_t i = from; i < to; i++) {
            event_order_entry e = event_order_read(batch, i);
            if (e.source == source && e.event == event && e.time == time) {
                return i;
            }
        }
    }
    return count;
}

/* ---- Delivery ---- */

#include "determinism/scripts/event_order/c_shared_hooks.h"
/* perf/v3_events/ahead.rs (X4MP_V3_EVENTS_AHEAD): the place behind the one delivered now, and the batch's count. */
typedef void (*event_order_ahead_fn)(const unsigned char *batch, uint64_t next, uint64_t count);
static event_order_ahead_fn event_order_ahead;
/* perf/v3_events/kinds.rs (X4MP_V3_EVENTS): one delivery's clock, kept here. stage 0 our code begins, 1 X4's begins,
 * 2 X4's has ended, 3 ours has ended. Left 0 by stage 0: no clock, nothing more is asked. */
typedef void (*event_order_clock_fn)(uint64_t clock[3], const void *event, uint32_t stage);
static event_order_clock_fn event_order_clock;
#ifdef X4_RUST_BRIDGE
extern void x4v3ev_ahead(const unsigned char *batch, uint64_t next, uint64_t count);
extern void x4v3ev_clock(uint64_t clock[3], const void *event, uint32_t stage);
#else
#define x4v3ev_ahead NULL
#define x4v3ev_clock NULL
#endif
/* X4's delivery of one event: native unless native_gate_event_rng is armed. */
static void event_order_hand_out(event_order_deliver_fn native, void *source, void *event, double due) {
    const int word = event_order_word.begin && event_order_word.begin(source, event);
    event_rng_deliver(native, source, event, due);
    if (word) {
        event_order_word.end();
    }
}
/* The native loop already read slot j into (source, event, time) and releases slot j after this returns, so
 * the slot's current contents are delivered. */
static void event_order_deliver_with(event_order_deliver_fn native, unsigned char *batch,
                                     const volatile uint64_t *count_slot, void *source, void *event,
                                     double time) {
    /* After any failure the remaining calls stay native until the gate stops (80). */
    if (!event_order_armed || !stats.active || event_order_failures) {
        native(source, event, time);
        return;
    }
    uint64_t clock[3] = {0};
    if (event_order_clock) {
        event_order_clock(clock, NULL, 0);
    }
    uint64_t bits, count = *count_slot, j;
    memcpy(&bits, &time, 8);
    ++event_order_calls;
    if (count > EVENT_ORDER_CAPACITY || (j = event_order_find(batch, count, source, event, bits)) >= count) {
        event_order_stage = "find";
        InterlockedIncrement64(&event_order_failures);
        native(source, event, time);
        return;
    }
    const event_order_mark *m = &event_order_marks[j];
    if (!(m->event == event && m->time == bits && m->end == count) &&
        !event_order_sort(batch, j, count, boot_mode && boot_phase < 3)) {
        InterlockedIncrement64(&event_order_failures);
        native(source, event, time);
        return;
    }
    event_order_entry e = event_order_read(batch, j);
    event_order_marks[j].event = NULL;
    event_order_next = j + 1;
    if (event_order_ahead) {
        event_order_ahead(batch, event_order_next, count);
    }
    double due;
    memcpy(&due, &e.time, 8);
    if (e.source) {
        if (event_order_catch_up) {
            event_order_catch_up(e.source, e.event);
        }
        const int scope = event_order_scope_enter ? event_order_scope_enter(e.source) : 0;
        unsigned char *const outer_source = event_order_now_source;
        unsigned char *const outer_event = event_order_now_event;
        event_order_now_source = e.source;
        event_order_now_event = e.event;
        if (clock[0]) {
            event_order_clock(clock, e.event, 1);
        }
        event_order_hand_out(native, e.source, e.event, due);
        if (clock[0]) {
            event_order_clock(clock, e.event, 2);
        }
        if (scope && event_order_scope_forward) {
            event_order_scope_forward(scope, e.event, due);
        }
        event_order_now_source = outer_source;
        event_order_now_event = outer_event;
        if (scope && event_order_scope_leave) {
            event_order_scope_leave(scope);
        }
        if (event_order_scope_after) {
            event_order_scope_after(e.source, e.event, due);
        }
        if (clock[0]) {
            event_order_clock(clock, e.event, 3);
        }
    }
}
static void event_order_deliver(void *source, void *event, double time) {
    event_order_deliver_with((event_order_deliver_fn)(X4P(EVENT_ORDER_DELIVER)), X4P(EVENT_ORDER_BATCH),
                             (const volatile uint64_t *)(X4P(EVENT_ORDER_COUNT)), source, event, time);
}

/* ---- Install ---- */

/* The Linux gate installs its own patch. */
#ifndef EVENT_ORDER_OWN_PLATFORM
static int event_order_swap(uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(EVENT_ORDER_SITE), 8, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    uint64_t actual = (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)(X4P(EVENT_ORDER_SITE)),
                                                             (LONG64)value, (LONG64)expected);
    VirtualProtect(X4P(EVENT_ORDER_SITE), 8, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(EVENT_ORDER_SITE), 8);
    return actual == expected;
}
static void event_order_restore(void) {
    if (!event_order_installed) {
        return;
    }
    event_order_restored = event_order_swap(event_order_patched_word, event_order_original_word);
    if (event_order_restored) {
        event_order_installed = 0;
    }
}
/* ProcessDueEvents around the rel32, DeliverEvent, the slot release and the EventSource destructor's batch
 * scan (it clears only the source of its slots). */
static int event_order_pins(void) {
    return hash_ok(X4P(X4_RVA_EVENT_SYSTEM_PROCESS_DUE_EVENTS), 0x882,
                   "0ca7057e3b157a79c5479532d13ac6d04f9be534b9435f72b7abc281c458e475") &&
           hash_ok(X4P(EVENT_ORDER_RETURN), 0x95,
                   "e352aaa4dad9fe5916d82aa7f1849a70aaa78286e6b43e8b5e191ee981530d18") &&
           hash_ok(X4P(EVENT_ORDER_DELIVER), 0x1d3,
                   "b605dc6a10b27c1d26b2ecd6f30d8e7c93641c56162a89c9c995eee83d3447f5") &&
           hash_ok(X4P(X4_RVA_EVENT_SYSTEM_RELEASE_DUE_SLOT), 0xab,
                   "59552f2255c6310a705813c8826d465b6db645356ed77771f8606a8f8e0a561d") &&
           hash_ok(X4P(0x998f83), 0x37, "6a3f4d8e6edf314e86efc269ee3745a5549ae4ad5b506ab86b1c69f20bb79c75");
}
static int event_order_arm(void) {
    /* A loading-UI reload reruns configuration: accept the installed owner. */
    if (event_order_armed) {
        return stats.active && event_order_installed;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        !world_identity_installed || !thunk || !event_order_pins() || !thunk_slot_ready(EVENT_ORDER_THUNK)) {
        return 0;
    }
    intptr_t distance = (intptr_t)(thunk + EVENT_ORDER_THUNK) - (intptr_t)(X4P(EVENT_ORDER_RETURN));
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    memcpy(&event_order_original_word, X4P(EVENT_ORDER_SITE), 8);
    if (event_order_original_word != EVENT_ORDER_NATIVE_WORD) {
        return 0;
    }
    int32_t rel = (int32_t)distance;
    event_order_patched_word = event_order_original_word;
    memcpy((unsigned char *)&event_order_patched_word + 2, &rel, 4);
    if (!event_order_swap(event_order_original_word, event_order_patched_word)) {
        return 0;
    }
    event_order_installed = 1;
    event_order_ahead = x4v3ev_ahead;
    event_order_clock = x4v3ev_clock;
    event_order_read_switch();
    InterlockedExchange(&event_order_armed, 1);
    return 1;
}
#endif

/* ---- Rows and status ---- */

static int event_order_rows_window(unsigned ticks, uint64_t from, int ring) {
    if (event_order_rows_armed) {
        return stats.active && event_order_rows_ticks == ticks && event_order_rows_from == from;
    }
    if (!event_order_armed || !event_order_installed || !stats.active || !boot_mode || boot_phase ||
        stats.issued || GetCurrentThreadId() != ui_thread || (!ring && ticks > EVENT_ORDER_ROW_TICKS_MAX)) {
        return 0;
    }
    event_order_rows_ticks = ticks;
    event_order_rows_from = from;
    InterlockedExchange(&event_order_rows_armed, 1);
    return 1;
}
static int event_order_rows_arm_from(unsigned ticks, uint64_t from) {
    return event_order_rows_window(ticks, from, 0);
}
__attribute__((unused)) static int event_order_rows_ring(void) {
    return event_order_rows_window(UINT32_MAX, 0, 1);
}
__attribute__((unused)) static int event_order_rows_arm(unsigned ticks) {
    return event_order_rows_arm_from(ticks, 0);
}
/* One row per call; the probe walks absolute indices until nil. Rows
 * overwritten before they were drained report evicted=1. */
static int event_order_row(uint64_t index, char *out, size_t capacity) {
    static const char *const kinds[5] = {"saved", "runtime", "none", "created", "?"};
    LONG64 cursor = InterlockedCompareExchange64(&event_order_row_cursor, 0, 0);
    if ((LONG64)index >= cursor) {
        return 0;
    }
    status_row row = status_begin(out, capacity);
    if (cursor > (LONG64)EVENT_ORDER_ROWS && index < (uint64_t)(cursor - (LONG64)EVENT_ORDER_ROWS)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
    } else {
        const event_order_row_t *r = &event_order_ring[index % EVENT_ORDER_ROWS];
        status_u64(&row, "index", index);
        status_uint(&row, "pass", r->pass);
        status_uint(&row, "phase", r->phase);
        status_uint(&row, "tick", r->tick);
        status_uint(&row, "slot", r->slot);
        status_key(&row, "source");
        status_append_text(&row, kinds[r->klass < 4 ? r->klass : 4]);
        status_append_text(&row, ":");
        status_append_hex64(&row, r->id);
        status_hex(&row, "stype", r->source_type);
        status_hex(&row, "etype", r->event_type);
        status_hex64(&row, "due", r->due);
        status_hex64(&row, "now", r->now);
    }
    return status_end(&row);
}
static int event_order_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", event_order_armed);
    status_int(&row, "installed", event_order_installed);
    status_u64(&row, "calls", event_order_calls);
    status_u64(&row, "passes", event_order_passes);
    status_u64(&row, "boot_passes", event_order_boot_passes);
    status_u64(&row, "entries", event_order_total);
    status_u64(&row, "runs", event_order_run_total);
    status_u64(&row, "local", event_order_local);
    status_u64(&row, "ties", event_order_ties);
    status_u64(&row, "local_ties", event_order_local_ties);
    status_u64(&row, "collisions", event_order_collisions);
    status_u64(&row, "moved", event_order_moved);
    status_u64(&row, "saturated", event_order_saturated);
    status_key(&row, "last");
    status_append_uint(&row, event_order_last_count);
    status_append_text(&row, "/");
    status_append_uint(&row, event_order_last_runs);
    status_hex64(&row, "order", event_order_hash);
    status_text(&row, "stage", event_order_stage);
    status_int(&row, "restored", event_order_restored);
    status_i64(&row, "failures", event_order_failures);
    status_int(&row, "rows_armed", event_order_rows_armed);
    status_uint(&row, "row_ticks", event_order_rows_ticks);
    status_i64(&row, "rows", event_order_row_cursor);
    status_i64(&row, "row_overwritten",
               event_order_row_cursor > (LONG64)EVENT_ORDER_ROWS
                       ? event_order_row_cursor - (LONG64)EVENT_ORDER_ROWS
                       : 0);
    status_u64(&row, "row_faults", event_order_row_faults);
    status_u64(&row, "created", event_order_created);
    status_u64(&row, "view_runs", event_order_view_runs);
    status_u64(&row, "view_entries", event_order_view_entries);
    status_u64(&row, "split", event_order_split);
    return status_end(&row);
}
#else
#include "determinism/scripts/event_order/rust.h"
#endif

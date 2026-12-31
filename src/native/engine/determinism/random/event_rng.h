/* Event RNG: every due event is delivered inside its own keyed RNG scope.
 * A handler draws from the delivering thread's word, so it agreed between clients only while every earlier
 * draw of the frame did. X4's delivery runs with that word set from (tick, the source's portable key, the
 * event's type, its due time). The caller's word is put back after, also when X4 throws.
 * On in every session: native_gate_event_rng = 'key' ('observe' only counts draws). Stop 151.
 * Limits: it rides event_order's delivery and needs the world identities.
 * History: docs/native/history/event_rng.md */

#ifndef X4MP_RUST_EVENT_RNG /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c unless named).
 *   event_rng_window(from, to), event_rng_arm(mode, order_installed)   Lua gate.event_rng(mode, from, to),
 *       UI thread, before the first admitted frame and after event_order arms
 *   event_rng_deliver(native, source, event, due)   determinism/scripts/event_order.h's delivery loop: the
 *       MoveWorker in admitted frames, the loading thread in boot passes
 *   event_rng_check(order_owned)       every gate tick; false stops the gate (151)
 *   event_rng_stop()                   at the stop
 *   event_rng_status(), event_rng_row(i)   Lua gate.event_rng_status, gate.event_rng_row (EVENT_RNG rows)
 * The Lua methods are in determinism/random/lua/event_rng_lua.h. */

/* Switches.
 *   native_gate_event_rng        'key' (every session) | 'observe'; needs native_gate_event_order and
 *                                native_gate_world_identities
 *   native_gate_event_rng_rows   diagnostic: {from, to}, every delivery of those ticks is a row (at most 600)
 * Stop 151 (EVENT_RNG_STOP_REASON): in an admitted frame a delivery off the MoveWorker or without a TLS word,
 * an unwound scope, or event_order's redirect gone. Test seam: event_rng_word. */

/* ---- Constants and records ---- */

#include "determinism/random/event_rng/types.h"
static int sample_read(const void *, void *, size_t);

/* ---- State ---- */

/* Counters are written by the delivering thread (the MoveWorker); the volatile ones by any thread. */
static volatile LONG event_rng_armed;
static int event_rng_mode;
static const char *event_rng_stage = "idle";
static uint64_t event_rng_calls, event_rng_keyed, event_rng_local, event_rng_drawn, event_rng_draws,
        event_rng_unknown, event_rng_boot, event_rng_boot_keyed;
static uint64_t event_rng_trade, event_rng_trade_drawn, event_rng_trade_draws, event_rng_keyset,
        event_rng_drawset, event_rng_unreadable;
static volatile LONG64 event_rng_foreign, event_rng_failures, event_rng_unwound;
static unsigned event_rng_depth, event_rng_max_depth;
static uint64_t event_rng_all_from, event_rng_all_to; /* row window, 0/0: drawn deliveries only */
static event_rng_row_t *event_rng_ring;
static volatile LONG64 event_rng_rows;

/* ---- Helpers ---- */

/* The calling thread's TLS RNG word (tests swap in a local word). */
static __attribute__((noinline)) uint64_t *event_rng_tls_word(void) {
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
}
static uint64_t *(*event_rng_word)(void) = event_rng_tls_word;
static uint32_t event_rng_rva(uint64_t pointer) {
    uintptr_t base = (uintptr_t)image;
    return base && pointer >= base && pointer < X4B(base, 0x6fa9000u) ? (uint32_t)(X4RB(base, pointer))
                                                                      : 0xffffffffu;
}
/* Generator steps of the engine PCG (Random::FloatRange's step) from one word to another. */
static uint32_t event_rng_steps(uint64_t from, uint64_t to) {
    for (uint32_t n = 0; n <= EVENT_RNG_STEP_CAP; n++) {
        if (from == to) {
            return n;
        }
        from = from * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
        from = (from >> 30) | (from << 34);
    }
    return UINT32_MAX;
}
/* The delivery's identity: portable key and class of its source (or the
 * source's vtable RVA, class none), both vtable RVAs; 0 when unreadable. */
static int event_rng_identify(void *source, void *event, uint64_t *key, unsigned *klass, uint32_t *stype,
                              uint32_t *etype) {
    uint64_t runtime = 0, svt = 0, evt = 0;
    if (!sample_read(source, &svt, 8) || !sample_read((unsigned char *)source + 8, &runtime, 8) || !event ||
        !sample_read(event, &evt, 8)) {
        return 0;
    }
    *stype = event_rng_rva(svt);
    *etype = event_rng_rva(evt);
    *klass = WORLD_KEY_NONE;
    *key = runtime ? world_identity_key(runtime, klass) : 0;
    if (!*key) {
        *klass = WORLD_KEY_NONE;
        *key = *stype;
    }
    return 1;
}
static uint64_t event_rng_seed(uint64_t tick, uint64_t key, unsigned klass, uint32_t etype, uint64_t due) {
    return lockstep_seed(EVENT_RNG_DOMAIN, tick, key, etype, due, klass);
}
static void event_rng_record(uint64_t key, unsigned klass, uint32_t stype, uint32_t etype, uint64_t due,
                             uint64_t entry, uint32_t draws, int keyed) {
    if (!event_rng_ring) {
        return;
    }
    LONG64 index = InterlockedIncrement64(&event_rng_rows) - 1;
    event_rng_row_t *r = &event_rng_ring[(uint64_t)index % EVENT_RNG_RING];
    InterlockedExchange64(&r->ready, -1);
    r->tick = stats.issued;
    r->key = key;
    r->due = due;
    r->entry = entry;
    r->stype = stype;
    r->etype = etype;
    r->draws = draws;
    r->klass = (uint8_t)klass;
    r->keyed = (uint8_t)keyed;
    InterlockedExchange64(&r->ready, index);
}

/* ---- The scope ---- */

#ifdef X4_RUST_BRIDGE
extern uintptr_t x4sown_event(uintptr_t source);
extern uint64_t x4sown_late_begins(uintptr_t event, double due, uintptr_t *before);
extern void x4sown_late_over(uint64_t sender, uintptr_t before);
extern int32_t x4sown_wreck_waits(void *source, void *event, double due);
#endif
/* Rides event_order_deliver_with's delivery: the source is live (the native loop just read its slot). */
static void event_rng_deliver(event_rng_deliver_fn native, void *source, void *event, double due) {
    if (!event_rng_armed || !source) {
        native(source, event, due);
        return;
    }
    if (!stats.active || boot_phase != 3) {
        uint64_t key = 0, bits;
        unsigned klass = WORLD_KEY_NONE;
        uint32_t stype = 0xffffffffu, etype = 0xffffffffu;
        memcpy(&bits, &due, 8);
        uint64_t *word =
                stats.active && boot_mode && event_rng_mode == EVENT_RNG_KEY ? event_rng_word() : NULL;
        ++event_rng_boot;
        if (!word || !event_rng_identify(source, event, &key, &klass, &stype, &etype)) {
            native(source, event, due);
            return;
        }
        const uint64_t entry = *word;
        ++event_rng_boot_keyed;
        __try {
            *word = event_rng_seed(0, key, klass, etype, bits);
            native(source, event, due);
        } __finally {
            *word = entry;
        }
        return;
    }
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&event_rng_foreign);
        InterlockedIncrement64(&event_rng_failures);
        native(source, event, due);
        return;
    }
    uint64_t *word = event_rng_word();
    if (!word) {
        InterlockedIncrement64(&event_rng_failures);
        event_rng_stage = "word";
        native(source, event, due);
        return;
    }
    uint64_t key = 0, bits;
    unsigned klass = WORLD_KEY_NONE;
    uint32_t stype = 0xffffffffu, etype = 0xffffffffu;
    memcpy(&bits, &due, 8);
    if (!event_rng_identify(source, event, &key, &klass, &stype, &etype)) {
        /* Not readable here: the native call reads it next; leave it native and count it. */
        ++event_rng_unreadable;
        native(source, event, due);
        return;
    }
    ++event_rng_calls;
    if (klass == WORLD_KEY_NONE) {
        ++event_rng_local;
    }
    int keyed = event_rng_mode == EVENT_RNG_KEY;
    uint64_t entry = *word, start = keyed ? event_rng_seed(stats.issued, key, klass, etype, bits) : entry;
    if (keyed) {
        *word = start;
        ++event_rng_keyed;
    }
    ++event_rng_depth;
    if (event_rng_depth > event_rng_max_depth) {
        event_rng_max_depth = event_rng_depth;
    }
    volatile int finished = 0;
    volatile uint64_t last = start;
#ifdef X4_RUST_BRIDGE
    const uintptr_t outer = x4sown_event((uintptr_t)source); /* perf/sector_owner: whose event it is */
    uintptr_t before = 0;
    const uint64_t sender = x4sown_late_begins((uintptr_t)event, due, &before);
#endif
    __try {
#ifdef X4_RUST_BRIDGE
        /* the end of a wreck in a sector with an owner goes by that one's word (perf/sector_owner/wreck_ends.rs) */
        if (!x4sown_wreck_waits(source, event, due))
#endif
            native(source, event, due);
        finished = 1;
    } __finally {
#ifdef X4_RUST_BRIDGE
        x4sown_late_over(sender, before);
        x4sown_event(outer);
#endif
        --event_rng_depth;
        last = *word;
        if (keyed) {
            *word = entry;
        }
        if (!finished) {
            InterlockedIncrement64(&event_rng_unwound);
            InterlockedIncrement64(&event_rng_failures);
        }
    }
    uint32_t draws = event_rng_steps(start, last);
    uint64_t id = lockstep_mix(key ^ ((uint64_t)klass << 62)) ^ lockstep_mix(((uint64_t)etype << 32) ^ bits);
    event_rng_keyset += id;
    event_rng_drawset += lockstep_mix(id ^ (uint64_t)draws);
    if (draws == UINT32_MAX) {
        ++event_rng_unknown;
    } else if (draws) {
        ++event_rng_drawn;
        event_rng_draws += draws;
    }
    if (etype == EVENT_RNG_TRADE_EVENT) {
        ++event_rng_trade;
        if (draws) {
            ++event_rng_trade_drawn;
            if (draws != UINT32_MAX) {
                event_rng_trade_draws += draws;
            }
        }
    }
    if (draws ||
        (event_rng_all_to && stats.issued >= event_rng_all_from && stats.issued <= event_rng_all_to)) {
        event_rng_record(key, klass, stype, etype, bits, entry, draws, keyed);
    }
}

/* ---- Arm, check, stop ---- */

/* The two X4 functions that step the word with the PCG the step count assumes. */
static int event_rng_pins(void) {
    return hash_ok(X4P(EVENT_RNG_FLOAT_RANGE), 0x78,
                   "584854a7bdbf956043c7756157888674152bd0ffc0a307c00f29537332e8780e") &&
           hash_ok(X4P(EVENT_RNG_RESCHEDULE), 0xe0,
                   "61628271288d5c65b23b62aa6c7ce5e023b577802f1a58d769257569e4401216");
}
static void event_rng_reset(void) {
    event_rng_calls = event_rng_keyed = event_rng_local = event_rng_drawn = event_rng_draws =
            event_rng_unknown = event_rng_boot = event_rng_boot_keyed = 0;
    event_rng_trade = event_rng_trade_drawn = event_rng_trade_draws = event_rng_keyset = event_rng_drawset =
            event_rng_unreadable = 0;
    event_rng_foreign = event_rng_failures = event_rng_unwound = 0;
    event_rng_depth = event_rng_max_depth = 0;
    event_rng_rows = 0;
}
/* The row window: every delivery of ticks [from, to] is a row; to=0 turns it off. Before arming. */
static int event_rng_window(uint64_t from, uint64_t to) {
    if (event_rng_armed) {
        return from == event_rng_all_from &&
               to == event_rng_all_to; /* a configuration rerun: the same window */
    }
    if (to && (from < 1 || to < from || to - from > 600)) {
        return 0;
    }
    event_rng_all_from = from;
    event_rng_all_to = to;
    return 1;
}
/* Before the first admitted frame, on the MoveWorker, after the event order arms. */
static int event_rng_arm(int mode, int order_installed) {
    if (event_rng_armed) {
        return stats.active && event_rng_mode == mode;
    }
    if (mode != EVENT_RNG_OBSERVE && mode != EVENT_RNG_KEY) {
        event_rng_stage = "mode";
        return 0;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    if (!world_identity_installed || !order_installed) {
        event_rng_stage = "needs";
        return 0;
    }
    if (!event_rng_pins()) {
        event_rng_stage = "pins";
        return 0;
    }
    if (!event_rng_ring) {
        event_rng_ring = VirtualAlloc(NULL, sizeof(event_rng_row_t) * EVENT_RNG_RING,
                                      MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        SESSION_BUFFER(event_rng_ring);
    }
    if (!event_rng_ring) {
        event_rng_stage = "ring";
        return 0;
    }
    event_rng_reset();
    event_rng_mode = mode;
    event_rng_stage = "armed";
    InterlockedExchange(&event_rng_armed, 1);
    return 1;
}
/* Main-thread tick check: any failure, or the redirect it rides gone, stops the gate (151). */
static int event_rng_check(int order_owned) {
    if (!event_rng_armed) {
        return 1;
    }
    if (!order_owned) {
        event_rng_stage = "order";
        return 0;
    }
    if (event_rng_failures) {
        if (!strcmp(event_rng_stage, "armed")) {
            event_rng_stage = "failure";
        }
        return 0;
    }
    return 1;
}
static void event_rng_stop(void) {
    InterlockedExchange(&event_rng_armed, 0);
}

/* ---- Status and rows ---- */

/* One row per call, by absolute index; an evicted row says evicted=1. */
static int event_rng_row(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&event_rng_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if (!event_rng_ring || (LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)EVENT_RNG_RING && index < (uint64_t)(count - (LONG64)EVENT_RNG_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const event_rng_row_t *r = &event_rng_ring[index % EVENT_RNG_RING];
    if (InterlockedCompareExchange64((volatile LONG64 *)&r->ready, 0, 0) != (LONG64)index) {
        return 0;
    }
    static const char *const classes[3] = {"saved", "created", "none"};
    char draws[16];
    if (r->draws == UINT32_MAX) {
        strcpy(draws, "-1");
    } else {
        snprintf(draws, sizeof(draws), "%u", r->draws);
    }
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "class", classes[r->klass < 3 ? r->klass : 2]);
    status_hex64(&row, "key", r->key);
    status_hex(&row, "stype", r->stype);
    status_hex(&row, "etype", r->etype);
    status_hex64(&row, "due", r->due);
    status_hex64(&row, "entry", r->entry);
    status_text(&row, "draws", draws);
    status_uint(&row, "keyed", r->keyed);
    return status_end(&row);
}
static int event_rng_status(char *out, size_t cap) {
    static const char *const modes[3] = {"off", "observe", "key"};
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", event_rng_armed);
    status_text(&row, "mode", modes[event_rng_mode >= 0 && event_rng_mode < 3 ? event_rng_mode : 0]);
    status_u64(&row, "frame", stats.issued);
    status_u64(&row, "calls", event_rng_calls);
    status_u64(&row, "keyed", event_rng_keyed);
    status_u64(&row, "local", event_rng_local);
    status_u64(&row, "drawn", event_rng_drawn);
    status_u64(&row, "draws", event_rng_draws);
    status_u64(&row, "unknown", event_rng_unknown);
    status_u64(&row, "trade", event_rng_trade);
    status_u64(&row, "trade_drawn", event_rng_trade_drawn);
    status_u64(&row, "trade_draws", event_rng_trade_draws);
    status_u64(&row, "boot", event_rng_boot);
    status_u64(&row, "boot_keyed", event_rng_boot_keyed);
    status_u64(&row, "unreadable", event_rng_unreadable);
    status_i64(&row, "foreign", event_rng_foreign);
    status_i64(&row, "unwound", event_rng_unwound);
    status_uint(&row, "max_depth", event_rng_max_depth);
    status_i64(&row, "rows", event_rng_rows);
    status_hex64(&row, "keyset", event_rng_keyset);
    status_hex64(&row, "drawset", event_rng_drawset);
    status_key(&row, "window");
    status_append_u64(&row, event_rng_all_from);
    status_append_text(&row, "-");
    status_append_u64(&row, event_rng_all_to);
    status_i64(&row, "failures", event_rng_failures);
    status_text(&row, "stage", event_rng_stage);
    return status_end(&row);
}
#else
#include "determinism/random/event_rng/rust.h"
#endif

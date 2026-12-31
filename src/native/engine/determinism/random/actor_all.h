/* Actor all: every ship with a portable ID draws from its own keyed word, not the thread's.
 * The fixture modules key only their actors. Every other ship drew from the thread's word, which on the
 * simulation thread depends on every earlier draw of the frame and on the pathing threads is never reseeded.
 * Two umbrella scopes key a ship's Move (tick, ID, ordinal) and its pathing update (tick, ID, dt, time).
 * Steering, navigation upkeep and weapon Move have fallbacks with their own domains.
 * On in every session: native_gate_actor_rng_all = true (needs the agent and ship RNG, world identities).
 * History: docs/native/history/actor_all.md */

#ifndef X4MP_RUST_ACTOR_ALL /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * A fixture actor takes its own module's path as before. A ship nested in an open fixture or umbrella scope
 * (a docked ship moved by its carrier's walk) continues the enclosing stream. A ship without a portable ID
 * keeps the thread's word (unmapped=). Each thread adds to its own tally shard; at every gate boundary the
 * frame's tallies are folded into sums that two clients compare per tick. */

/* Entry points.
 *   actor_all_ship_execute(...)     determinism/random/ship.h: a ship's Move, no fixture match, sim thread
 *   actor_all_agent_execute(...)    determinism/navigation/agent.h: a pathing Agent update, any thread
 *   actor_all_flight_execute(...)   determinism/flight/flight.h: a steering update outside an agent scope
 *   actor_all_nav_execute(...)      determinism/navigation/nav.h: navigation upkeep outside a ship scope
 *   actor_all_weapon_execute(...)   determinism/physics/weapon.h: a weapon's Move outside a ship scope
 *   actor_all_frame(tick)           core/gate.c at every gate boundary: fold the frame's tallies
 *   actor_all_row(index, ...)       Lua gate.actor_rng_row(): one row per keyed scope that drew
 *   actor_all_status(out, cap)      Lua gate.actor_rng_all_status(): the ACTOR_RNG_ALL row
 * Armed by actor_all_arm() (Lua gate.actor_rng_all(), before the load). Also used by others:
 * actor_all_on, actor_all_tls_rng, actor_all_steps, actor_all_ship_depth and the path_lean hints
 * (determinism/navigation/path_parallel.h).
 * The Linux gate defines ACTOR_ALL_OWN_PLATFORM and ACTOR_ALL_AGENT_OBJECT.
 * The Lua methods are in determinism/random/lua/actor_all_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_actor_rng_all      default on
 *   native_gate_actor_rng_ml       default on: medium and large ships' Move too (determinism/random/ship.h)
 *   native_gate_portable_created   created ships keyed by their created ID
 *   native_gate_actor_rng_rows     diagnostic: one row per keyed scope that drew */

/* ---- Paths and fields ---- */

#include "determinism/random/actor_all/types.h"
static const char *const actor_all_names[ACTOR_ALL_PATHS] = {"ship", "agent", "flight", "nav", "weapon"};
static const uint64_t actor_all_domains[ACTOR_ALL_PATHS] = {
        0x58344c4153484950ULL, /* "X4LASHIP" */
        0x58344c4141474e54ULL, /* "X4LAAGNT" */
        0x58344c41464c4954ULL, /* "X4LAFLIT" */
        0x58344c414e415655ULL, /* "X4LANAVU" */
        0x58344c4157454150ULL  /* "X4LAWEAP" */
};

/* ---- Tallies and state ---- */

/* Tallies: each thread owns one shard (plain adds, single writer) until the
 * shards run out; later threads share the last shard with atomic adds. The
 * boundary reads them while no scope runs (MoveWorker and pathing joined). */
static actor_all_shard actor_all_shards[ACTOR_ALL_SHARDS];
static volatile LONG actor_all_shard_next;
#ifndef ACTOR_ALL_OWN_PLATFORM /* the Linux gate keeps these per thread its own way (gate_actor_all.h) */
static _Thread_local int actor_all_shard_slot = -1;
static _Thread_local unsigned actor_all_timer;
#endif
static uint64_t actor_all_total[ACTOR_ALL_PATHS][AA_FIELDS],
        actor_all_frame_delta[ACTOR_ALL_PATHS][AA_FIELDS];
static uint64_t actor_all_frame_tick, actor_all_frames, actor_all_table_full;
static volatile LONG actor_all_armed;
static volatile LONG64 actor_all_failures;
/* Open fixture or umbrella scopes: ship scopes on the sim thread only, agent
 * scopes per thread (the pathing JobThreads run agents in parallel). */
static unsigned actor_all_ship_depth;
#include "determinism/random/actor_all/c_shared.h"
static actor_all_slot actor_all_slots[ACTOR_ALL_ORDINALS];
static uint32_t actor_all_epoch;
static uint64_t actor_all_epoch_tick = UINT64_MAX;
static uint64_t actor_all_tsc0;
static LARGE_INTEGER actor_all_qpc0;

/* ---- Guarded read, tallies, identity ---- */

static int actor_all_on(void) {
    return *(volatile LONG *)&actor_all_armed != 0;
}

/* The Linux gate shares the scopes, keys, tallies, rows and status. The guarded read, the thread's word,
 * the agent's object offset and the hooks are its own; the three fallbacks are Windows only. */
#ifndef ACTOR_ALL_OWN_PLATFORM
/* Guarded copy (clang's __try covers faults only inside calls). */
static __attribute__((noinline)) void actor_all_copy(void *dest, const void *source, size_t bytes) {
    memcpy(dest, source, bytes);
}

static void (*volatile actor_all_copy_fn)(void *, const void *, size_t) = actor_all_copy;
static int actor_all_read(const void *source, void *dest, size_t bytes) {
    if (!source) {
        return 0;
    }
    __try {
        actor_all_copy_fn(dest, source, bytes);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        return 0;
    }
    return 1;
}
#else
static int actor_all_read(const void *source, void *dest, size_t bytes) {
    return source && gate_read_local(source, dest, bytes);
}
#endif

/* This thread's shard; threads past the last shard share it with atomic adds. */
static actor_all_shard *actor_all_shard_here(void) {
    if (actor_all_shard_slot < 0) {
        LONG next = InterlockedIncrement(&actor_all_shard_next) - 1;
        actor_all_shard_slot = next < (LONG)ACTOR_ALL_SHARDS - 1 ? (int)next : (int)ACTOR_ALL_SHARDS - 1;
    }
    return &actor_all_shards[actor_all_shard_slot];
}

static void actor_all_add(actor_all_shard *s, unsigned path, unsigned field, uint64_t value) {
    if (s == &actor_all_shards[ACTOR_ALL_SHARDS - 1]) {
        InterlockedExchangeAdd64((volatile LONG64 *)&s->v[path][field], (LONG64)value);
    } else {
        s->v[path][field] += value;
    }
}

/* Portable ID of the object at object (+8 runtime ID); 0 when it has none. */
static uint64_t actor_all_identity(const unsigned char *object, unsigned *klass) {
    uint64_t runtime = 0;
    *klass = WORLD_KEY_NONE;
    if (!object || !actor_all_read(object + 8, &runtime, 8) || !runtime) {
        return 0;
    }
    return world_identity_key(runtime, klass);
}

/* Generator steps of the engine PCG from seed to exit (UINT32_MAX: not reached). */
static uint32_t actor_all_steps(uint64_t from, uint64_t to) {
    for (uint32_t n = 0; n <= ACTOR_ALL_STEP_CAP; n++) {
        if (from == to) {
            return n;
        }
        from = from * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
        from = (from >> 30) | (from << 34);
    }
    return UINT32_MAX;
}

/* ---- Ordinal, key, scope ---- */

/* Per-tick (path, ID) ordinal on the sim thread; 0 when the table is full. */
static uint64_t actor_all_ordinal(unsigned path, uint64_t id) {
    if (actor_all_epoch_tick != stats.issued) {
        actor_all_epoch_tick = stats.issued;
        if (!++actor_all_epoch) {
            memset(actor_all_slots, 0, sizeof(actor_all_slots));
            actor_all_epoch = 1;
        }
    }
    unsigned first = (unsigned)lockstep_mix(id ^ ((uint64_t)path << 59)) & (ACTOR_ALL_ORDINALS - 1u);
    for (unsigned n = 0; n < ACTOR_ALL_PROBES; n++) {
        actor_all_slot *s = &actor_all_slots[(first + n) & (ACTOR_ALL_ORDINALS - 1u)];
        if (s->epoch != actor_all_epoch) {
            s->epoch = actor_all_epoch;
            s->id = id;
            s->path = path;
            s->count = 1;
            return 1;
        }
        if (s->id == id && s->path == path) {
            return ++s->count;
        }
    }
    ++actor_all_table_full;
    return 0;
}

static uint64_t actor_all_key(unsigned path, uint64_t tick, uint64_t id, uint64_t stream, uint64_t ordinal,
                              uint64_t detail) {
    return lockstep_seed(actor_all_domains[path], tick, id, stream, ordinal, detail);
}

/* One keyed scope: seed, original (by the caller, under __try/__finally),
 * then tally and restore. */
typedef struct {
    actor_all_shard *shard;
    uint64_t saved, seed, t0, t1, id;
    unsigned path, timed, created;
} actor_all_scope;
/* Scope rows (diagnostic, native_gate_actor_rng_rows): one per keyed scope that drew, or whose draws could
 * not be counted. Any thread writes (agent and flight scopes run on the pathing workers): an interlocked
 * ring, read after the join. */
static actor_all_row_t actor_all_ring[ACTOR_ALL_ROW_RING];
static volatile LONG64 actor_all_rows;
static volatile LONG actor_all_rows_armed;

static void actor_all_open(actor_all_scope *c, unsigned path, uint64_t *rng, uint64_t key, uint64_t id,
                           unsigned klass, uint64_t t0, int timed) {
    c->shard = actor_all_shard_here();
    c->path = path;
    c->id = id;
    c->created = klass == WORLD_KEY_CREATED;
    c->timed = timed;
    c->t0 = t0;
    c->saved = *rng;
    c->seed = key;
    *rng = key;
    if (timed) {
        c->t1 = __builtin_ia32_rdtsc();
    }
}

/* Puts the caller's word back, then counts the scope's draws into this thread's shard. */
static void actor_all_close(actor_all_scope *c, uint64_t *rng) {
    uint64_t t2 = c->timed ? __builtin_ia32_rdtsc() : 0, exit = *rng;
    *rng = c->saved;
    uint32_t draws = actor_all_steps(c->seed, exit);
    actor_all_shard *s = c->shard;
    unsigned p = c->path;
    actor_all_add(s, p, AA_KEYED, 1);
    if (c->created) {
        actor_all_add(s, p, AA_CREATED, 1);
    }
    if (draws == UINT32_MAX) {
        actor_all_add(s, p, AA_UNKNOWN, 1);
    } else if (draws) {
        actor_all_add(s, p, AA_DRAWN, 1);
        actor_all_add(s, p, AA_DRAWS, draws);
    }
    if (draws && InterlockedCompareExchange(&actor_all_rows_armed, 0, 0)) {
        LONG64 index = InterlockedIncrement64(&actor_all_rows) - 1;
        actor_all_ring[(uint64_t)index % ACTOR_ALL_ROW_RING] =
                (actor_all_row_t){stats.issued, c->id, p, draws};
    }
    actor_all_add(s, p, AA_KEYSET, lockstep_mix(c->seed));
    actor_all_add(s, p, AA_DRAWSET, lockstep_mix(c->seed ^ ((uint64_t)draws * 0x9e3779b97f4a7c15ULL)));
    if (c->timed) {
        uint64_t t3 = __builtin_ia32_rdtsc();
        actor_all_add(s, p, AA_TIMED, 1);
        actor_all_add(s, p, AA_TICKS, (c->t1 - c->t0) + (t3 - t2));
    }
}

/* One call in 16 per thread is timed. */
static int actor_all_timed(void) {
    return (++actor_all_timer & ACTOR_ALL_TIMED_MASK) == 0;
}

static void actor_all_count(unsigned path, unsigned field) {
    actor_all_add(actor_all_shard_here(), path, field, 1);
}

/* ---- The five scopes: ship, agent, and the steering, navigation and weapon fallbacks ---- */

/* Crash note SHIP_UNNAMED, the first eight times: a ship without a portable ID moves, so it draws from the
 * thread's common word. Its class (9.00 RVA of its table), its runtime ID and X4's callers, innermost first. */
#if !defined(_WIN32)
static void actor_all_unnamed(const void *ship) {
    (void)ship;
}
#else
static void crash_note_write(const char *text, int length); /* diagnostics/crash_note.h */
static void actor_all_unnamed(const void *ship) {
    static volatile long told;
    const uintptr_t low = (uintptr_t)image, high = low + 0x6fa9000u;
    uint64_t words[2] = {0, 0}; /* its table, its runtime ID */
    void *stack[24];
    char row[400];
    if (!image || InterlockedIncrement(&told) > 8) {
        return;
    }
    if (!actor_all_read(ship, words, sizeof(words))) {
        words[0] = words[1] = 0;
    }
    int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE SHIP_UNNAMED tick=%llu id=%llx class=%x frames=",
                     (unsigned long long)stats.issued, (unsigned long long)words[1],
                     words[0] >= low && words[0] < high ? (unsigned)X4R(words[0]) : 0u);
    const USHORT got = unwind_capture(1, 24, stack, NULL);
    for (USHORT i = 0; i < got; i++) {
        if ((uintptr_t)stack[i] >= low && (uintptr_t)stack[i] < high) {
            n += snprintf(row + n, sizeof(row) - (size_t)n, "%x,", (unsigned)X4R(stack[i]));
        }
    }
    n += snprintf(row + n, sizeof(row) - (size_t)n, "\r\n");
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
#endif

/* Ship Move, sim thread, no fixture match. */
static void actor_all_ship_execute(actor_all_ship_fn original, void *self, uint64_t *rng) {
    int timed = actor_all_timed();
    uint64_t t0 = timed ? __builtin_ia32_rdtsc() : 0;
    unsigned klass;
    if (actor_all_ship_depth) {
        actor_all_count(ACTOR_ALL_SHIP, AA_NESTED);
        original(self);
        return;
    }
    uint64_t id = rng ? actor_all_identity(self, &klass) : 0;
    if (!id) {
        actor_all_count(ACTOR_ALL_SHIP, AA_UNMAPPED);
        actor_all_unnamed(self);
        original(self);
        return;
    }
    actor_all_scope c;
    actor_all_open(
            &c, ACTOR_ALL_SHIP, rng,
            actor_all_key(ACTOR_ALL_SHIP, stats.issued, id, 0, actor_all_ordinal(ACTOR_ALL_SHIP, id), 0), id,
            klass, t0, timed);
    ++actor_all_ship_depth;
    __try {
        original(self);
    } __finally {
        --actor_all_ship_depth;
        actor_all_close(&c, rng);
        if (AbnormalTermination()) {
            InterlockedIncrement64(&actor_all_failures);
        }
    }
}

/* The number of the step an autopilot is flown on by outside its pass, for a ship that makes up for steps it missed
 * (navigation/path_parallel/alone.rs): its word is the one that step had. 0: a pass of the step the game is in. */
#ifdef X4_RUST_BRIDGE
extern uint64_t x4ppar_flown_step(void);
#else
static uint64_t x4ppar_flown_step(void) {
    return 0;
}
#endif

/* Pathing Agent update, any thread, no fixture match. */
/* path_lean: the identity of the agent whose update follows on this thread, as the parallel pathing pass's
 * key stage found it (the same read and lookup; the simulation is parked in between). Set and cleared
 * around each update by ppar_run_group. */

static void actor_all_agent_execute(actor_all_agent_fn original, void *self, void *commands, float dt,
                                    double time, unsigned char cheap, uint64_t *rng) {
    int timed = actor_all_timed();
    uint64_t t0 = timed ? __builtin_ia32_rdtsc() : 0;
    unsigned klass = 0;
    unsigned char *object = NULL;
    if (actor_all_agent_depth) {
        actor_all_count(ACTOR_ALL_AGENT, AA_NESTED);
        original(self, commands, dt, time, cheap);
        return;
    }
    uint64_t id;
    if (rng && lean_mode && actor_all_hint_agent == self && actor_all_hint_id) {
        id = actor_all_hint_id;
        klass = actor_all_hint_klass;
        if (lean_mode ==
            2) { /* check: the old way beside it; a difference is counted and the old value used */
            unsigned fresh_klass = 0;
            const uint64_t fresh = actor_all_read((unsigned char *)self + ACTOR_ALL_AGENT_OBJECT, &object, 8)
                                           ? actor_all_identity(object, &fresh_klass)
                                           : 0;
            if (fresh != id || (fresh && fresh_klass != klass)) {
                InterlockedIncrement64(&lean_hint_bad);
                id = fresh;
                klass = fresh_klass;
            }
        }
    } else {
        id = rng && actor_all_read((unsigned char *)self + ACTOR_ALL_AGENT_OBJECT, &object, 8)
                     ? actor_all_identity(object, &klass)
                     : 0;
    }
    if (!id) {
        actor_all_count(ACTOR_ALL_AGENT, AA_UNMAPPED);
        original(self, commands, dt, time, cheap);
        return;
    }
    uint32_t dt_bits;
    uint64_t time_bits;
    memcpy(&dt_bits, &dt, 4);
    memcpy(&time_bits, &time, 8);
    const uint64_t flown = x4ppar_flown_step(), tick = flown ? flown : stats.issued;
    actor_all_scope c;
    actor_all_open(&c, ACTOR_ALL_AGENT, rng,
                   actor_all_key(ACTOR_ALL_AGENT, tick, id, dt_bits, 0, time_bits), id, klass, t0, timed);
    ++actor_all_agent_depth;
    __try {
        original(self, commands, dt, time, cheap);
    } __finally {
        --actor_all_agent_depth;
        actor_all_close(&c, rng);
        if (AbnormalTermination()) {
            InterlockedIncrement64(&actor_all_failures);
        }
    }
}
#ifndef ACTOR_ALL_OWN_PLATFORM
/* Steering update outside an agent scope (fallback). */
static void actor_all_flight_execute(actor_all_flight_fn original, void *self, void *slot, float dt,
                                     double time, unsigned char cheap, unsigned char player, uint64_t *rng) {
    int timed = actor_all_timed();
    uint64_t t0 = timed ? __builtin_ia32_rdtsc() : 0;
    unsigned klass;
    unsigned char *agent = NULL, *object = NULL;
    if (actor_all_agent_depth) {
        actor_all_count(ACTOR_ALL_FLIGHT, AA_NESTED);
        original(self, slot, dt, time, cheap, player);
        return;
    }
    uint64_t id = rng && actor_all_read((unsigned char *)self + 0x10, &agent, 8) &&
                                  actor_all_read(agent + 0xef0, &object, 8)
                          ? actor_all_identity(object, &klass)
                          : 0;
    if (!id) {
        actor_all_count(ACTOR_ALL_FLIGHT, AA_UNMAPPED);
        original(self, slot, dt, time, cheap, player);
        return;
    }
    uint32_t dt_bits;
    uint64_t time_bits;
    memcpy(&dt_bits, &dt, 4);
    memcpy(&time_bits, &time, 8);
    actor_all_scope c;
    actor_all_open(&c, ACTOR_ALL_FLIGHT, rng,
                   actor_all_key(ACTOR_ALL_FLIGHT, stats.issued, id, dt_bits, 0, time_bits), id, klass, t0,
                   timed);
    ++actor_all_agent_depth;
    __try {
        original(self, slot, dt, time, cheap, player);
    } __finally {
        --actor_all_agent_depth;
        actor_all_close(&c, rng);
        if (AbnormalTermination()) {
            InterlockedIncrement64(&actor_all_failures);
        }
    }
}

/* Navigation upkeep outside a ship scope (fallback, sim thread). */
static void actor_all_nav_execute(actor_all_nav_fn original, void *self, double time, uint64_t *rng) {
    int timed = actor_all_timed();
    uint64_t t0 = timed ? __builtin_ia32_rdtsc() : 0;
    unsigned klass;
    unsigned char *object = NULL;
    if (actor_all_ship_depth) {
        actor_all_count(ACTOR_ALL_NAV, AA_NESTED);
        original(self, time);
        return;
    }
    uint64_t id = rng && actor_all_read((unsigned char *)self + 0x28, &object, 8)
                          ? actor_all_identity(object, &klass)
                          : 0;
    if (!id) {
        actor_all_count(ACTOR_ALL_NAV, AA_UNMAPPED);
        original(self, time);
        return;
    }
    uint64_t time_bits;
    memcpy(&time_bits, &time, 8);
    actor_all_scope c;
    actor_all_open(&c, ACTOR_ALL_NAV, rng,
                   actor_all_key(ACTOR_ALL_NAV, stats.issued, id, 0, actor_all_ordinal(ACTOR_ALL_NAV, id),
                                 time_bits),
                   id, klass, t0, timed);
    ++actor_all_ship_depth;
    __try {
        original(self, time);
    } __finally {
        --actor_all_ship_depth;
        actor_all_close(&c, rng);
        if (AbnormalTermination()) {
            InterlockedIncrement64(&actor_all_failures);
        }
    }
}

/* Weapon Move outside a ship scope (fallback, sim thread): the weapon's own ID. */
static void actor_all_weapon_execute(actor_all_ship_fn original, void *self, uint64_t *rng) {
    int timed = actor_all_timed();
    uint64_t t0 = timed ? __builtin_ia32_rdtsc() : 0;
    unsigned klass;
    if (actor_all_ship_depth) {
        actor_all_count(ACTOR_ALL_WEAPON, AA_NESTED);
        original(self);
        return;
    }
    uint64_t id = rng ? actor_all_identity(self, &klass) : 0;
    if (!id) {
        actor_all_count(ACTOR_ALL_WEAPON, AA_UNMAPPED);
        original(self);
        return;
    }
    actor_all_scope c;
    actor_all_open(
            &c, ACTOR_ALL_WEAPON, rng,
            actor_all_key(ACTOR_ALL_WEAPON, stats.issued, id, 0, actor_all_ordinal(ACTOR_ALL_WEAPON, id), 0),
            id, klass, t0, timed);
    ++actor_all_ship_depth;
    __try {
        original(self);
    } __finally {
        --actor_all_ship_depth;
        actor_all_close(&c, rng);
        if (AbnormalTermination()) {
            InterlockedIncrement64(&actor_all_failures);
        }
    }
}

/* The calling thread's RNG word, as the per-actor modules read it. */
static uint64_t *actor_all_tls_rng(void) {
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
}
#else
static uint64_t *actor_all_tls_rng(void) {
    return gate_tls_rng(gate_tls_self());
}
#endif

/* ---- Frame fold, timing, rows and status ---- */

/* Gate boundary (main thread; MoveWorker and pathing joined): fold frame T. */
static void actor_all_frame(uint64_t tick) {
    if (!actor_all_on()) {
        return;
    }
    for (unsigned p = 0; p < ACTOR_ALL_PATHS; p++) {
        for (unsigned f = 0; f < AA_FIELDS; f++) {
            uint64_t sum = 0;
            for (unsigned i = 0; i < ACTOR_ALL_SHARDS; i++) {
                sum += (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)&actor_all_shards[i].v[p][f],
                                                              0, 0);
            }
            actor_all_frame_delta[p][f] = sum - actor_all_total[p][f];
            actor_all_total[p][f] = sum;
        }
    }
    actor_all_frame_tick = tick;
    ++actor_all_frames;
}

/* The sampled cost of one keyed call in nanoseconds, from the time stamp counter's rate. */
static uint64_t actor_all_ns(uint64_t ticks, uint64_t calls) {
    LARGE_INTEGER now, frequency;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&frequency);
    uint64_t tsc = __builtin_ia32_rdtsc();
    if (!calls || !actor_all_tsc0 || tsc <= actor_all_tsc0 || now.QuadPart <= actor_all_qpc0.QuadPart ||
        frequency.QuadPart <= 0) {
        return 0;
    }
    double ns = (double)ticks / (double)calls *
                ((double)(now.QuadPart - actor_all_qpc0.QuadPart) * 1e9 / (double)frequency.QuadPart) /
                (double)(tsc - actor_all_tsc0);
    return ns >= 1.8e19 ? UINT64_MAX : (uint64_t)ns;
}

static int actor_all_row(uint64_t index, char *out, size_t cap) {
    LONG64 count = InterlockedCompareExchange64(&actor_all_rows, 0, 0);
    status_row row = status_begin(out, cap);
    if ((LONG64)index >= count) {
        return 0;
    }
    if (count > (LONG64)ACTOR_ALL_ROW_RING && index < (uint64_t)(count - (LONG64)ACTOR_ALL_ROW_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
        return status_end(&row);
    }
    const actor_all_row_t *r = &actor_all_ring[index % ACTOR_ALL_ROW_RING];
    char draws[16];
    if (r->draws == UINT32_MAX) {
        strcpy(draws, "unknown");
    } else {
        snprintf(draws, sizeof(draws), "%u", r->draws);
    }
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "path", actor_all_names[r->path < ACTOR_ALL_PATHS ? r->path : 0]);
    status_hex64(&row, "id", r->id);
    status_text(&row, "draws", draws);
    return status_end(&row);
}

/* Per path: the totals, the sampled cost per keyed call, then the last folded frame and its two sums. */
static int actor_all_status(char *out, size_t capacity) {
    status_row row = status_begin(out, capacity);
    status_int(&row, "armed", actor_all_armed);
    status_u64(&row, "frames", actor_all_frames);
    status_u64(&row, "last_tick", actor_all_frame_tick);
    status_u64(&row, "table_full", actor_all_table_full);
    status_i64(&row, "failures", actor_all_failures);
    for (unsigned p = 0; status_fits(&row) && p < ACTOR_ALL_PATHS; p++) {
        const uint64_t *t = actor_all_total[p], *d = actor_all_frame_delta[p];
        const char *name = actor_all_names[p];
        status_key_join(&row, name, "_keyed");
        status_append_u64(&row, t[AA_KEYED]);
        status_key_join(&row, name, "_nested");
        status_append_u64(&row, t[AA_NESTED]);
        status_key_join(&row, name, "_unmapped");
        status_append_u64(&row, t[AA_UNMAPPED]);
        status_key_join(&row, name, "_created");
        status_append_u64(&row, t[AA_CREATED]);
        status_key_join(&row, name, "_drawn");
        status_append_u64(&row, t[AA_DRAWN]);
        status_key_join(&row, name, "_draws");
        status_append_u64(&row, t[AA_DRAWS]);
        status_key_join(&row, name, "_unknown");
        status_append_u64(&row, t[AA_UNKNOWN]);
        status_key_join(&row, name, "_ns");
        status_append_u64(&row, actor_all_ns(t[AA_TICKS], t[AA_TIMED]));
        status_key_join(&row, name, "_last");
        status_append_u64(&row, d[AA_KEYED]);
        status_append_text(&row, "/");
        status_append_u64(&row, d[AA_UNMAPPED]);
        status_append_text(&row, "/");
        status_append_u64(&row, d[AA_DRAWN]);
        status_append_text(&row, "/");
        status_append_u64(&row, d[AA_DRAWS]);
        status_key_join(&row, name, "_keyset");
        status_append_hex64(&row, d[AA_KEYSET]);
        status_key_join(&row, name, "_drawset");
        status_append_hex64(&row, d[AA_DRAWSET]);
    }
    return status_end(&row);
}
#else
#include "determinism/random/actor_all/rust.h"
#endif

/* Flight: X4's steering flight update of a ship, keyed, and every new steering model's wander angles.
 * A fixture ship's update draws from a stream keyed by tick, ship and call, with fresh obstacle geometry and
 * always the full update; other ships are keyed by actor_all. Every new steering model starts its wander
 * straight ahead, so a loaded save's mines and fleeing ships wander alike on every PC. Also: the fixture
 * diagnostic records (FLIGHT rows) and named fault rows (stop reason 55).
 * On in every session: native_gate_flight_rng, _flight_full, _avoidance_refresh, _steering_init.
 * History: docs/native/history/flight.md */

#ifndef X4MP_RUST_FLIGHT /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c unless named).
 *   flight_install(seed, full, refresh, initial)   boot, with boot option 4, 8 or 16; stop 28 if it fails
 *   flight_update(self, slot, dt, time, ...)       called by X4 through the swapped vtable entry (pathing)
 *   flight_construct(self, agent)                  called by X4 through the thunk at the steering constructor
 *   flight_restore()                               at the stop
 *   flight_register(actor, slots)                  a fixture's model at tick 1; registry_native.h
 *   flight_register_with(actor, slots, 0)          session/snapshot_fixture.h: a hot joiner's fixture actor
 *   flight_fault_status, flight_fault_row          gate.flight_faults, gate.flight_fault_row
 *   flight_current_model, flight_current_slot      read by navigation/path_transforms.h dock rows
 *   flight_step_observer                           set by diagnostics/traces/fit_trace_win.h
 * The gate.* methods are in determinism/flight/lua/flight_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua; boot option bit in brackets).
 *   native_gate_flight_diag          diagnostic: FLIGHT and AVOIDANCE rows [4]
 *   native_gate_flight_rng           on: a fixture's update keyed by tick, ship and call [8]
 *   native_gate_flight_full          on: never the cheap update [16]
 *   native_gate_avoidance_refresh    on: fresh obstacle geometry before each fixture update [bit 31]
 *   native_gate_steering_init        on: keyed constructor angles for fixtures, wander start for all [bit 32]
 * Stop reasons: 28 the install failed; 55 a fatal fault (flight_failures; the fault rows name it).
 * Status: flight_fault_status (failures, truncated, rows, sites).
 * gate.flight and gate.avoidance read flight_samples: the FLIGHT and AVOIDANCE rows. */

/* ---- X4 facts and fixture records ---- */

#include "determinism/flight/flight/types.h"
/* By actor number - 1: written on the pathing threads, registered by the UI thread. */
static flight_sample flight_samples[ACTOR_CAPACITY];
/* Set on the UI thread at install and restore. */
static int flight_installed, flight_restored, flight_seeded, flight_full, flight_avoidance_refresh,
        flight_initial;
/* Interlocked counters. */
static uint64_t flight_calls, flight_failures, flight_refreshes, flight_inits, flight_avoidance_truncated;
static volatile LONG64
        flight_steer_seq;   /* every Steering update, at entry and at a fixture's exit (seq_in/seq_out) */
/* The constructor's patched entry (UI thread at install and restore) and its counters. */
static uint64_t flight_ctor_original_word, flight_ctor_patched_word, flight_ctor_calls,
        flight_registration_inits;
static int flight_ctor_installed, flight_ctor_restored;
static int read_local(const void *, void *, size_t);

/* ---- Named faults ---- */

static const char *const flight_fault_names[FLIGHT_FAULT_SITES] = {
        "stale_agent", "stale_model", "avoidance_before", "avoidance_after", "construct", "unwind"};
static flight_fault_row_t flight_fault_ring[FLIGHT_FAULT_RING];
static volatile LONG64 flight_fault_counts[FLIGHT_FAULT_SITES], flight_fault_rows;
static void flight_fault(unsigned site, unsigned actor, uint64_t other, int fatal) {
    LONG64 seen = InterlockedIncrement64(&flight_fault_counts[site]);
    if (fatal) {
        InterlockedIncrement64((volatile LONG64 *)&flight_failures);
    }
    if (seen > (LONG64)FLIGHT_FAULT_ROWS_PER_SITE) {
        return;
    }
    LONG64 index = InterlockedIncrement64(&flight_fault_rows) - 1;
    if (index >= (LONG64)FLIGHT_FAULT_RING) {
        return;
    }
    flight_fault_row_t *r = &flight_fault_ring[index];
    r->tick = stats.issued;
    r->other = other;
    r->site = site;
    r->actor = actor;
    r->fatal = (unsigned)fatal;
    InterlockedExchange64(&r->ready, index + 1);
}
static __attribute__((unused)) void flight_fault_reset(void) { /* tests */
    memset((void *)flight_fault_counts, 0, sizeof(flight_fault_counts));
    memset(flight_fault_ring, 0, sizeof(flight_fault_ring));
    flight_fault_rows = 0;
}
static int flight_fault_row(uint64_t index, char *out, size_t cap) {
    if (index >= FLIGHT_FAULT_RING) {
        return 0;
    }
    const flight_fault_row_t *r = &flight_fault_ring[index];
    if (InterlockedCompareExchange64((volatile LONG64 *)&r->ready, 0, 0) != (LONG64)index + 1) {
        return 0;
    }
    status_row row = status_begin(out, cap);
    status_u64(&row, "index", index);
    status_u64(&row, "tick", r->tick);
    status_text(&row, "site", flight_fault_names[r->site < FLIGHT_FAULT_SITES ? r->site : 0]);
    status_uint(&row, "actor", r->actor);
    status_hex64(&row, "other", r->other);
    status_uint(&row, "fatal", r->fatal);
    return status_end(&row);
}
static int flight_fault_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_u64(&row, "failures", flight_failures);
    status_u64(&row, "truncated", flight_avoidance_truncated);
    status_i64(&row, "rows", flight_fault_rows);
    status_key(&row, "sites");
    if (!status_fits(&row)) {
        return 0;
    }
    int any = 0;
    for (unsigned i = 0; i < FLIGHT_FAULT_SITES; i++) {
        LONG64 count = InterlockedCompareExchange64(&flight_fault_counts[i], 0, 0);
        if (!count) {
            continue;
        }
        if (any) {
            status_append_text(&row, ",");
        }
        status_append_text(&row, flight_fault_names[i]);
        status_append_text(&row, ":");
        status_append_i64(&row, count);
        if (!status_fits(&row)) {
            return 0;
        }
        any = 1;
    }
    if (!any) {
        if (!status_has_room(&row, 1)) {
            return 0;
        }
        status_append_text(&row, "-");
    }
    return status_length(&row);
}

/* ---- Is it still this fixture ---- */

/* Still this actor's Agent? other: the runtime ID of the ship it belongs to now. */
static int flight_identity(unsigned i, const unsigned char *agent, uint64_t *other) {
    unsigned char *component = NULL;
    uint64_t id = 0;
    *other = 0;
    if (!x4_navigation_agent_read_component_at(agent, &component, 8) || !component ||
        !read_local(component + 8, &id, 8)) {
        return 0;
    }
    *other = id;
    return component == actor_components[i] && id == actor_ids[i];
}
static void flight_retire(unsigned i, unsigned site, uint64_t other) {
    flight_samples[i].agent = NULL;
    flight_samples[i].model = NULL;
    flight_fault(site, i + 1, other, 0);
}
/* The fixture this model is, if it still is one. */
static flight_sample *flight_sample_for(void *self, unsigned *actor) {
    void *owner = *(void **)((unsigned char *)self + X4_OFF_FLIGHT_CONTROL_MODEL_AGENT);
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        if (flight_samples[i].model == self && flight_samples[i].agent == owner) {
            uint64_t other;
            if (!flight_identity(i, owner, &other)) {
                flight_retire(i, FLIGHT_FAULT_STALE_MODEL, other);
                return NULL;
            }
            *actor = i + 1;
            return &flight_samples[i];
        }
    }
    return NULL;
}

/* ---- Wander start (every new steering model) ---- */

static volatile LONG64 flight_wander_starts;
static void flight_wander_start(unsigned char *model) {
    if (!model || !stats.active) {
        return;
    }
    memset(model + FLIGHT_WANDER, 0, 8);
    InterlockedIncrement64(&flight_wander_starts);
}

/* ---- The constructor ---- */

static void flight_init_model(flight_random_fn random, flight_sample *s, unsigned actor,
                              unsigned char *model) {
    if (s->initialized_model == model) {
        return;
    }
    uint64_t rng = actor_seed(0x5354454552494e49ULL, 0, actor, s->init_generation + 1, 0, 0);
    /* Exactly X4's two constructor draws with its float limits; not the model or its orders. */
    uint32_t bits[2] = {X4_STEERING_FLIGHT_CONTROL_MODEL_WANDER_AZIMUTH_LIMIT,
                        X4_STEERING_FLIGHT_CONTROL_MODEL_WANDER_POLAR_LIMIT};
    float limits[2];
    memcpy(limits, bits, 8);
    float azimuth = random(&rng, limits[0]), polar = random(&rng, limits[1]);
    memcpy(model + X4_OFF_STEERING_FLIGHT_CONTROL_MODEL_WANDER_ANGLES, &azimuth, 4);
    memcpy(model + X4_OFF_STEERING_FLIGHT_CONTROL_MODEL_WANDER_POLAR, &polar, 4);
    s->initialized_model = model;
    ++s->init_generation;
    InterlockedIncrement64((volatile LONG64 *)&flight_inits);
}

static void flight_init_generation(flight_random_fn random, flight_sample *s, unsigned actor,
                                   unsigned char *model) {
    /* Placement construction is a new lifetime even at the same address. */
    s->initialized_model = NULL;
    s->model = model;
    flight_init_model(random, s, actor, model);
}
static void flight_construct_observe(flight_random_fn random, void *result, void *self, void *agent) {
    if (!stats.active || boot_phase != 3) {
        return;
    }
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        if (flight_samples[i].agent == agent) {
            void *owner, *vtable;
            uint64_t other;
            if (!flight_identity(i, agent, &other)) {
                flight_retire(i, FLIGHT_FAULT_STALE_AGENT, other);
                continue;
            }
            if (result != self || !x4_flight_control_model_read_agent_at((unsigned char *)self, &owner, 8) ||
                owner != agent || !read_local(self, &vtable, 8) ||
                vtable != X4P(FLIGHT_ENTRY) - X4_STEERING_FLIGHT_CONTROL_MODEL_UPDATE_SLOT_OFFSET) {
                flight_fault(FLIGHT_FAULT_CONSTRUCT, i + 1, other, 1);
                return;
            }
            flight_init_generation(random, &flight_samples[i], i + 1, self);
            InterlockedIncrement64((volatile LONG64 *)&flight_ctor_calls);
            break;
        }
    }
}
#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/dice.rs: where a sector has an owner that PC alone makes the model. X4's two draws for it, the angles
 * set to 0 below, are taken back from the step's word: what draws behind them draws the same on every PC. */
extern uint64_t x4sown_model_begins(void); /* the word to put back; 0: none */
extern void x4sown_model_made(uint64_t before);
#else
static uint64_t test_flight_word, test_flight_words_back; /* tests */
static uint64_t x4sown_model_begins(void) {
    return test_flight_word;
}
static void x4sown_model_made(uint64_t before) {
    test_flight_words_back += test_flight_word != before;
    test_flight_word = before;
}
#endif
static void *flight_make(flight_ctor_fn make, void *self, void *agent) {
    const uint64_t before = x4sown_model_begins();
    void *result = make(self, agent);
    x4sown_model_made(before);
    return result;
}
static void *flight_construct(void *self, void *agent) {
    void *result = flight_make((flight_ctor_fn)(thunk + 640), self, agent);
    flight_wander_start((unsigned char *)result);
    flight_construct_observe((flight_random_fn)(X4P(X4_RVA_RANDOM_FLOAT_RANGE)), result, self, agent);
    return result;
}
static int flight_ctor_swap(uint64_t expected, uint64_t value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(FLIGHT_CTOR), 8, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    uint64_t actual = (uint64_t)InterlockedCompareExchange64((volatile LONG64 *)(X4P(FLIGHT_CTOR)),
                                                             (LONG64)value, (LONG64)expected);
    VirtualProtect(X4P(FLIGHT_CTOR), 8, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(FLIGHT_CTOR), 8);
    return actual == expected;
}
static int flight_ctor_install(void) {
    /* Full function already pinned by flight_install before any mutation. */
    intptr_t distance = (intptr_t)(thunk + 672) - (intptr_t)(X4P(FLIGHT_CTOR) + 5);
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    if (!thunk_slot_ready(640)) {
        return 0;
    }
    memcpy(&flight_ctor_original_word, X4P(FLIGHT_CTOR), 8);
    flight_ctor_patched_word = flight_ctor_original_word;
    unsigned char *patch = (unsigned char *)&flight_ctor_patched_word;
    patch[0] = 0xe9;
    int32_t rel = (int32_t)distance;
    memcpy(patch + 1, &rel, 4);
    if (!flight_ctor_swap(flight_ctor_original_word, flight_ctor_patched_word)) {
        return 0;
    }
    flight_ctor_installed = 1;
    return 1;
}

/* ---- Avoidance copy ---- */

static int flight_read_avoidance(flight_sample *s, const unsigned char *model, unsigned phase) {
    uintptr_t begin, end, capacity;
    if (phase > 1 ||
        !x4_steering_flight_control_model_read_obstacles_time_at(model, &s->avoidance_time[phase], 8) ||
        !x4_steering_flight_control_model_read_obstacles_at(model, &begin, 8) ||
        !x4_steering_flight_control_model_read_obstacles_end_at(model, &end, 8) ||
        !x4_steering_flight_control_model_read_obstacles_capacity_at(model, &capacity, 8) || end < begin ||
        capacity < end || (end - begin) % X4_STEERING_FLIGHT_CONTROL_MODEL_OBSTACLE_SIZE ||
        (end - begin) / X4_STEERING_FLIGHT_CONTROL_MODEL_OBSTACLE_SIZE > 65536) {
        return 0;
    }
    /* A crowded battle may list more obstacles than the copy holds: keep the first, count the rest. */
    uintptr_t count = (end - begin) / X4_STEERING_FLIGHT_CONTROL_MODEL_OBSTACLE_SIZE;
    if (count > FLIGHT_OBSTACLES) {
        count = FLIGHT_OBSTACLES;
        InterlockedIncrement64((volatile LONG64 *)&flight_avoidance_truncated);
    }
    s->avoidance_count[phase] = (unsigned)count;
    return !count || read_local((void *)begin, s->avoidance[phase],
                                count * X4_STEERING_FLIGHT_CONTROL_MODEL_OBSTACLE_SIZE);
}

/* ---- Keyed update ---- */

static uint64_t flight_seed(uint64_t tick, unsigned actor, uint64_t ordinal) {
    return actor_seed(0x464c49474854524eULL, tick, actor, 0, ordinal, 0);
}
static void flight_execute(flight_fn original, flight_sample *sample, unsigned actor, uint64_t *rng,
                           void *self, void *slot, float dt, double time, unsigned char cheap,
                           unsigned char player) {
    uint64_t saved = rng ? *rng : 0;
    /* The restore belongs to this call, even if the stop changes the options before an exception arrives. */
    const int restore_rng = flight_seeded && rng, keyed = flight_seeded;
    __try {
        if (restore_rng) {
            *rng = flight_seed(stats.issued, actor, sample->calls);
        }
        sample->rng_before = rng ? *rng : 0;
        /* Wrecks have no live pathing cache: fresh contact geometry, not Gravidar's timing. */
        if (flight_avoidance_refresh) {
            *(double *)((unsigned char *)self + X4_OFF_STEERING_FLIGHT_CONTROL_MODEL_OBSTACLES_TIME) = -1.0;
            InterlockedIncrement64((volatile LONG64 *)&flight_refreshes);
        }
        original(self, slot, dt, time, flight_full ? 0 : cheap, player);
        sample->rng_after = rng ? *rng : 0;
    } __finally {
        DWORD error = GetLastError();
        if (restore_rng) {
            *rng = saved;
        }
        if (AbnormalTermination()) {
            flight_fault(FLIGHT_FAULT_UNWIND, actor, 0, keyed);
        }
        SetLastError(error);
    }
}

/* ---- The wrapper ---- */

/* The Steering update this thread is in, NULL outside one; nested updates (a docked ship moved by its
 * carrier) put the outer one back. Read by the dock rows of determinism/navigation/path_transforms.h. */
static _Thread_local void *flight_current_model, *flight_current_slot;
static void flight_update_body(void *self, void *slot, float dt, double time, unsigned char cheap,
                               unsigned char player);
static void ptf_gate_note(const unsigned char *model, double time,
                          unsigned char cheap); /* determinism/navigation/path_transforms.h: dock gate rows */
#include "determinism/flight/flight/c_shared.h"
#ifdef X4_RUST_BRIDGE
/* A ship without a way to its dock keeps X4's pause (Rust's flight/dock_pause.rs). kept: 4 words. */
extern int32_t x4dockp_before(const unsigned char *model, uint64_t *kept);
extern void x4dockp_after(const unsigned char *model, uint64_t *kept, double time);
/* Counts the updates that run while routes are still open behind the step (Rust's spline_phase/beside.rs). */
extern void x4beside_model_moves(void);
#endif
static void flight_update(void *self, void *slot, float dt, double time, unsigned char cheap,
                          unsigned char player) {
#ifdef X4_RUST_BRIDGE
    x4beside_model_moves();
#endif
    void *const outer_model = flight_current_model, *const outer_slot = flight_current_slot;
    void (*const observer)(void *, void *, unsigned, unsigned char) = flight_step_observer;
    if (observer) {
        observer(self, slot, 0, cheap);
    }
    if (stats.active && boot_phase == 3) {
        ptf_gate_note((const unsigned char *)self, time, cheap);
    }
#ifdef X4_RUST_BRIDGE
    uint64_t asks[4];
    const int is_kept = stats.active && boot_phase == 3 && x4dockp_before(self, asks);
#endif
    flight_current_model = self;
    flight_current_slot = slot;
    __try {
        flight_update_body(self, slot, dt, time, cheap, player);
    } __finally {
        flight_current_model = outer_model;
        flight_current_slot = outer_slot;
    }
#ifdef X4_RUST_BRIDGE
    if (is_kept) {
        x4dockp_after(self, asks, time);
    }
#endif
    if (observer) {
        observer(self, slot, 1, cheap);
    }
}
static void flight_update_body(void *self, void *slot, float dt, double time, unsigned char cheap,
                               unsigned char player) {
    flight_fn original = (flight_fn)(X4P(FLIGHT_UPDATE));
    flight_sample *sample = NULL;
    unsigned actor = 0;
    const LONG64 enter = InterlockedIncrement64(&flight_steer_seq);
    if (stats.active && boot_phase == 3) {
        sample = flight_sample_for(self, &actor);
    }
    if (!sample) {
        if (stats.active && boot_phase == 3 && actor_all_on()) {
            actor_all_flight_execute(original, self, slot, dt, time, cheap, player, actor_all_tls_rng());
        } else {
            original(self, slot, dt, time, cheap, player);
        }
        return;
    }
    if (sample->tick != stats.issued) {
        sample->tick = stats.issued;
        sample->calls = sample->cheap = sample->applied_cheap = 0;
    }
    ++sample->calls;
    sample->cheap += cheap != 0;
    sample->applied_cheap += !flight_full && cheap != 0;
    memcpy(&sample->dt, &dt, 4);
    memcpy(sample->before, slot, sizeof(sample->before));
    memcpy(&sample->time_bits, &time, 8);
    sample->last_cheap = cheap;
    sample->last_player = player;
    memcpy(sample->model_before, self, sizeof(sample->model_before));
    memcpy(sample->agent_limits, (unsigned char *)sample->agent + X4_OFF_NAVIGATION_AGENT_LIMITS,
           sizeof(sample->agent_limits));
    memcpy(sample->slot_before, slot, sizeof(sample->slot_before));
    memcpy(sample->params_before, (unsigned char *)sample->agent + X4_OFF_NAVIGATION_AGENT_LIMITS,
           sizeof(sample->params_before));
    void *behaviour = *(void **)((unsigned char *)self + X4_OFF_STEERING_FLIGHT_CONTROL_MODEL_BEHAVIOUR);
    if (!behaviour) {
        behaviour =
                *(void **)((unsigned char *)self + X4_OFF_STEERING_FLIGHT_CONTROL_MODEL_BEHAVIOUR_FALLBACK);
    }
    sample->behaviour_rva = behaviour ? (uint64_t)(X4R(*(void **)behaviour)) : 0;
    /* Clear the known pointer fields; the rest are local diagnostics. */
    memset(sample->model_before, 0, 0x20);
    memset((unsigned char *)sample->model_before + 0x70, 0, 0x10);
    if (!flight_read_avoidance(sample, self, 0)) {
        flight_fault(FLIGHT_FAULT_AVOIDANCE_BEFORE, actor, 0, 0);
    }
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    uint64_t *rng =
            tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
    sample->tls_time = 0;
    sample->tls_view = 0;
    if (tls && tls[0]) {
        memcpy(&sample->tls_time, (unsigned char *)tls[0] + X4_OFF_THREAD_STATE_GAME_TIME, 8);
        memcpy(&sample->tls_view, (unsigned char *)tls[0] + X4_OFF_THREAD_STATE_VIEW_SELECTOR, 4);
    }
    sample->seq_in = (uint64_t)enter;
    sample->thread = GetCurrentThreadId();
    sample->slot_rel = (uint64_t)((unsigned char *)slot - (unsigned char *)sample->agent);
    sample->bank_read = sample->bank_write = 0xffffffffu;
    (void)read_local(X4P(X4_RVA_PATHING_MANAGER_STATE_BUFFER_INDEX_READ), &sample->bank_read, 4);
    (void)read_local(X4P(X4_RVA_PATHING_MANAGER_STATE_BUFFER_INDEX_WRITE), &sample->bank_write, 4);
    flight_execute(original, sample, actor, rng, self, slot, dt, time, cheap, player);
    sample->seq_out = (uint64_t)InterlockedIncrement64(&flight_steer_seq);
    if (!flight_read_avoidance(sample, self, 1)) {
        flight_fault(FLIGHT_FAULT_AVOIDANCE_AFTER, actor, 0, 0);
    }
    memcpy(sample->after, slot, sizeof(sample->after));
    InterlockedIncrement64((volatile LONG64 *)&flight_calls);
}

/* ---- Install, restore, register ---- */

static int flight_swap(void *expected, void *value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(FLIGHT_ENTRY), 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)(X4P(FLIGHT_ENTRY)), value, expected);
    VirtualProtect(X4P(FLIGHT_ENTRY), 8, old, &ignored);
    return actual == expected;
}
static int flight_install(int seed, int full, int refresh, int initial) {
    if (!boot_mode || GetModuleHandleW(L"x4lan_fixedtick_64.dll") || (refresh && !full) ||
        !hash_ok(X4P(FLIGHT_UPDATE), 32,
                 "20c822202b85f4ecfcc9892f075241b6fddced6cc71ea149c42c224145ff066b")) {
        return 0;
    }
    if (initial &&
        (!seed ||
         !hash_ok(X4P(0xec40c0), 1532, "799fa233b280c0cb8f818b124e06ba31e7e63204cc386726721a2f5be9397dcf") ||
         !hash_ok(X4P(X4_RVA_RANDOM_FLOAT_RANGE), 32,
                  "b979e629881a2dacae664e2e1849bc808bf1f2e12be10ab9deeb875f076fc027"))) {
        return 0;
    }
    if (!flight_swap(X4P(FLIGHT_UPDATE), (void *)flight_update)) {
        return 0;
    }
    flight_seeded = seed;
    flight_full = full;
    flight_avoidance_refresh = refresh;
    flight_initial = initial;
    flight_installed = 1;
    if (initial && !flight_ctor_install()) {
        return 0; /* finish() restores the owned vtable on failure. */
    }
    return 1;
}
static void flight_restore(void) {
    if (flight_ctor_installed) {
        flight_ctor_restored = flight_ctor_swap(flight_ctor_patched_word, flight_ctor_original_word);
        if (flight_ctor_restored) {
            flight_ctor_installed = 0;
        }
    }
    if (!flight_installed) {
        return;
    }
    flight_restored = flight_swap((void *)flight_update, X4P(FLIGHT_UPDATE));
    if (flight_restored) {
        flight_installed = 0;
    }
}
/* init=0 (a hot joiner's fixture actor, session/snapshot_fixture.h): the model is registered as initialized without the
 * constructor draw the session made when it built it (the joiner's model keeps what its load gave it). */
static unsigned flight_registration_kept;
static int flight_register_with(unsigned actor, unsigned char *slots, int init) {
    if (!flight_installed || !actor_is_ship(actor) || !slots) {
        return 0;
    }
    unsigned char *agent = slots - X4_OFF_NAVIGATION_AGENT_STATE_BANKS, *model;
    void *vtable, *owner;
    if (!x4_navigation_agent_read_flight_model_at(agent, &model, 8) || !read_local(model, &vtable, 8) ||
        !read_local(model + 0x10, &owner, 8) || owner != agent) {
        return 0;
    }
    flight_samples[actor - 1].agent = agent;
    if (vtable != X4P(FLIGHT_ENTRY) - X4_STEERING_FLIGHT_CONTROL_MODEL_UPDATE_SLOT_OFFSET) {
        flight_samples[actor - 1].model = NULL;
        return 0;
    }
    flight_samples[actor - 1].model = model;
    if (flight_initial && !init) {
        if (flight_samples[actor - 1].initialized_model != model) {
            flight_samples[actor - 1].initialized_model = model;
            ++flight_registration_kept;
        }
    } else if (flight_initial) {
        uint64_t before = flight_samples[actor - 1].init_generation;
        flight_init_model((flight_random_fn)(X4P(X4_RVA_RANDOM_FLOAT_RANGE)), &flight_samples[actor - 1],
                          actor, model);
        if (flight_samples[actor - 1].init_generation != before) {
            ++flight_registration_inits;
        }
    }
    return 1;
}
static int flight_register(unsigned actor, unsigned char *slots) {
    return flight_register_with(actor, slots, 1);
}
#else
#include "determinism/flight/flight/rust.h"
#endif

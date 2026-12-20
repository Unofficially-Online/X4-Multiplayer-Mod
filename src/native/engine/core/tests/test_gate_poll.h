/* gate.c part 13, gate.poll: nil off the UI thread; on it every key in C's order with its value: the schema
 * numbers, the origin and MD registry counters, the wire's inputs, the gate's counters, the dynamic ships'
 * manifest, evidence and first navigation update (a ship without one left out), the snapshot's boundary,
 * every module's plain counter (each set to its own value first), the flight and shape init totals with the
 * docks' calls and this thread's RNG word. The record is "key=value" lines, numbers as %.17g. Each case puts
 * back what it set. */
#define TEST_GATE_POLL_PATHS_A(X) \
    X(path_joins)                 \
    X(path_restored)              \
    X(rng_seeds)                  \
    X(boot_phase)
#define TEST_GATE_POLL_PATHS_B(X) \
    X(dt_restored)                \
    X(flight_restored)            \
    X(flight_calls)               \
    X(flight_failures)            \
    X(flight_refreshes)           \
    X(flight_avoidance_truncated) \
    X(flight_inits)               \
    X(flight_ctor_calls)          \
    X(flight_ctor_restored)       \
    X(flight_registration_inits)  \
    X(shield_refresh_calls)       \
    X(shield_refresh_failures)    \
    X(spline_calls)               \
    X(spline_failures)            \
    X(spline_restored)            \
    X(spline_refreshes)           \
    X(spline_joins)               \
    X(spline_waits)               \
    X(spline_timeouts)            \
    X(spline_join_all)            \
    X(spline_all_joins)           \
    X(spline_all_waits)           \
    X(spline_all_timeouts)        \
    X(spline_all_failures)
#define TEST_GATE_POLL_MODULES_A(X) \
    X(ai_restored)                  \
    X(ai_calls)                     \
    X(ai_failures)                  \
    X(radar_restored)               \
    X(radar_calls)                  \
    X(radar_failures)               \
    X(gravidar_restored)            \
    X(gravidar_frames)              \
    X(gravidar_waits)               \
    X(gravidar_timeouts)            \
    X(gravidar_calls)               \
    X(gravidar_failures)            \
    X(gravidar_inits)               \
    X(interrupt_seeds)              \
    X(interrupt_restored)           \
    X(interrupt_calls)              \
    X(interrupt_failures)           \
    X(interrupt_step_calls)         \
    X(nested_action_calls)          \
    X(npc_action_calls)             \
    X(npc_trigger_calls)            \
    X(npc_cause_calls)              \
    X(npc_trigger_seen)             \
    X(npc_trigger_foreign_thread)   \
    X(npc_trigger_unsupported)      \
    X(npc_provenance_calls)         \
    X(npc_provenance_unresolved)    \
    X(npc_provenance_unowned)       \
    X(npc_provenance_failures)      \
    X(npc_provenance_overflows)     \
    X(npc_pilot_calls)              \
    X(npc_pilot_failures)           \
    X(npc_pilot_overflows)          \
    X(npc_pilot_foreign)            \
    X(npc_pilot_unmapped)           \
    X(npc_pilot_unreadable)         \
    X(npc_pilot_retired)            \
    X(npc_pilot_after_unresolved)   \
    X(npc_exec_calls)               \
    X(npc_exec_restored)            \
    X(npc_speak_calls)              \
    X(npc_speak_restored)           \
    X(npc_speak_seen)               \
    X(npc_speak_foreign_thread)     \
    X(npc_speak_unowned)            \
    X(npc_enqueue_calls)            \
    X(npc_enqueue_restored)         \
    X(npc_finish_calls)             \
    X(npc_finish_restored)          \
    X(npc_finish_seen)              \
    X(npc_finish_foreign_thread)    \
    X(npc_finish_unowned)           \
    X(npc_ready_calls)              \
    X(npc_ready_seen)               \
    X(npc_ready_foreign)            \
    X(npc_ready_foreign_thread)     \
    X(npc_ready_restored)           \
    X(npc_deadline_calls)           \
    X(npc_deadline_seen)            \
    X(npc_deadline_foreign)         \
    X(npc_deadline_foreign_thread)  \
    X(npc_deadline_restored)        \
    X(nested_action_restored)       \
    X(world_identity_calls)         \
    X(world_hash_scans)             \
    X(world_hash_failures)          \
    X(world_identity_count)         \
    X(world_identity_rev_builds)    \
    X(world_identity_rev_build_us)  \
    X(world_identity_rev_hits)      \
    X(world_identity_rev_walks)     \
    X(world_identity_late)          \
    X(world_identity_failures)      \
    X(world_identity_restored)      \
    X(interrupt_step_restored)      \
    X(shape_lifetime_calls)         \
    X(agent_restored)               \
    X(agent_calls)                  \
    X(agent_failures)               \
    X(ship_restored)                \
    X(ship_calls)                   \
    X(ship_failures)                \
    X(params_calls)                 \
    X(weapon_restored)              \
    X(weapon_calls)                 \
    X(weapon_failures)              \
    X(weapon_registered)            \
    X(params_restored)              \
    X(params_trace_calls)           \
    X(params_trace_failures)        \
    X(nav_restored)                 \
    X(nav_calls)                    \
    X(nav_failures)                 \
    X(nav_inits)                    \
    X(velocity_restored)            \
    X(velocity_calls)               \
    X(velocity_failures)            \
    X(attention_restored)           \
    X(attention_calls)              \
    X(attention_failures)           \
    X(attention_inits)              \
    X(death_restored)               \
    X(death_calls)                  \
    X(death_failures)
#define TEST_GATE_POLL_MODULES_B(X) \
    X(bullet_restored)              \
    X(bullet_calls)                 \
    X(bullet_created)               \
    X(bullet_failures)              \
    X(bullet_unknown)               \
    X(bullet_outside)               \
    X(bullet_unsupported)           \
    X(shape_restored)               \
    X(shape_calls)                  \
    X(shape_failures)               \
    X(shape_inits)
/* The break-up counters sit between the two halves; their keys are not their C names. */
#define TEST_GATE_POLL_BREAKUP(X)                                                           \
    X("breakup_installed", brk_installed)                                                   \
    X("breakup_keyed", brk_keyed) X("breakup_other", brk_other) X("breakup_lost", brk_lost)
#define TEST_GATE_POLL_MODULES(X) TEST_GATE_POLL_MODULES_A(X) TEST_GATE_POLL_MODULES_B(X)
#define TEST_GATE_POLL_SHAPES(X) \
    X(shape_dock_registered)     \
    X(shape_extra_registered)    \
    X(shape_extra_replaced)
#define TEST_GATE_POLL_SNAPSHOTS(X) \
    X(snapshot_bound)               \
    X(snapshot_prepared)            \
    X(snapshot_enrolled)            \
    X(snapshot_failures)
#define TEST_GATE_POLL_LAST(X) X(shape_forced_refreshes)
#define TEST_GATE_POLL_PLAIN(X) \
    TEST_GATE_POLL_SNAPSHOTS(X) \
    TEST_GATE_POLL_PATHS_A(X)   \
    TEST_GATE_POLL_PATHS_B(X) TEST_GATE_POLL_MODULES(X) TEST_GATE_POLL_SHAPES(X) TEST_GATE_POLL_LAST(X)
typedef struct {
    char *out; /* where setfield writes: the method's record or the expected text */
    size_t *length;
    char pending[8192];
    unsigned tables, nils;
} test_gate_poll_lua;
/* The method's record and the expected text. */
typedef struct {
    char record[98304], expected[98304];
    size_t record_length, expected_length;
} test_gate_poll_texts;
static test_gate_poll_texts *test_gate_poll_buffers(void) {
    static test_gate_poll_texts texts;
    return &texts;
}
#define test_gate_poll_record (test_gate_poll_buffers()->record)
#define test_gate_poll_expected (test_gate_poll_buffers()->expected)
#define test_gate_poll_record_length (test_gate_poll_buffers()->record_length)
#define test_gate_poll_expected_length (test_gate_poll_buffers()->expected_length)
static test_gate_poll_lua *test_gate_poll_seen(void) {
    static test_gate_poll_lua seen;
    return &seen;
}
static void test_gate_poll_append(const char *key, const char *value) {
    test_gate_poll_lua *seen = test_gate_poll_seen();
    size_t room = sizeof(test_gate_poll_record) - *seen->length;
    int n = snprintf(seen->out + *seen->length, room, "%s=%s\n", key, value);
    assert(n > 0 && (size_t)n < room);
    *seen->length += (size_t)n;
}
static void test_gate_poll_table(lua_State *L, int array, int hash) {
    (void)L;
    assert(array == 0 && hash == 12);
    test_gate_poll_seen()->tables++;
}
static void test_gate_poll_number(lua_State *L, double value) {
    (void)L;
    snprintf(test_gate_poll_seen()->pending, sizeof(test_gate_poll_seen()->pending), "%.17g", value);
}
static void test_gate_poll_string(lua_State *L, const char *text, size_t length) {
    (void)L;
    test_gate_poll_lua *seen = test_gate_poll_seen();
    assert(length < sizeof(seen->pending));
    memcpy(seen->pending, text, length);
    seen->pending[length] = 0;
}
static void test_gate_poll_field(lua_State *L, int index, const char *key) {
    (void)L;
    assert(index == -2);
    test_gate_poll_append(key, test_gate_poll_seen()->pending);
}
static void test_gate_poll_nil(lua_State *L) {
    (void)L;
    test_gate_poll_seen()->nils++;
}
/* The expected text: one number, one text. */
static void test_gate_poll_expect(const char *key, double value) {
    char text[64];
    snprintf(text, sizeof(text), "%.17g", value);
    test_gate_poll_append(key, text);
}
/* `method` (lua_poll, or push_inputs into the expected text) with the stubs, writing to `out`. */
static int test_gate_poll_run(int (*method)(lua_State *), void (*inputs)(lua_State *), char *out,
                              size_t *length) {
    test_gate_poll_lua *seen = test_gate_poll_seen();
    __typeof__(p_lua_createtable) old_table = p_lua_createtable;
    __typeof__(p_lua_pushnumber) old_number = p_lua_pushnumber;
    __typeof__(p_lua_pushlstring) old_string = p_lua_pushlstring;
    __typeof__(p_lua_setfield) old_field = p_lua_setfield;
    __typeof__(p_lua_pushnil) old_nil = p_lua_pushnil;
    seen->out = out;
    seen->length = length;
    p_lua_createtable = test_gate_poll_table;
    p_lua_pushnumber = test_gate_poll_number;
    p_lua_pushlstring = test_gate_poll_string;
    p_lua_setfield = test_gate_poll_field;
    p_lua_pushnil = test_gate_poll_nil;
    int answers = 0;
    if (method) {
        answers = method(NULL);
    } else {
        inputs(NULL);
    }
    p_lua_createtable = old_table;
    p_lua_pushnumber = old_number;
    p_lua_pushlstring = old_string;
    p_lua_setfield = old_field;
    p_lua_pushnil = old_nil;
    return answers;
}
static void test_gate_poll_text(const char *key, const char *text) {
    test_gate_poll_append(key, text);
}
/* The flight and shape init totals as C's poll writes them (the same rules, written out here). */
static void test_gate_poll_totals(void) {
    char text[4096];
    int n = 0;
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        if (actor_is_ship(i + 1)) {
            n += snprintf(text + n, sizeof(text) - (size_t)n, "%s%u/%llu", n ? "," : "", i + 1,
                          (unsigned long long)flight_samples[i].init_generation);
        }
    }
    test_gate_poll_text("flight_init_totals", text);
}
static void test_gate_poll_shapes(uint64_t *extra_calls, uint64_t *dock_calls) {
    char text[4096];
    int n = 0;
    text[0] = 0;
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        int dock = actor_is_dock(i + 1);
        if (!actor_is_ship(i + 1) && !(shape_docking && dock)) {
            continue;
        }
        for (unsigned j = 0; j < (dock ? SHAPE_RECORDS : 2u); j++) {
            if (j >= 2 && !shape_extra[i - 12][j - 2].record) {
                continue;
            }
            n += snprintf(text + n, sizeof(text) - (size_t)n, "%s%u/%u/%llu", n ? "," : "", i + 1, j,
                          (unsigned long long)shape_samples[i][j].init_total);
            *extra_calls += j >= 2 ? shape_samples[i][j].total_calls : 0;
            *dock_calls += dock ? shape_samples[i][j].total_calls : 0;
        }
    }
    test_gate_poll_text("shape_init_totals", text);
}
#define TEST_GATE_POLL_SAVE(v) __typeof__(v) test_gate_poll_saved_##v = v;
#define TEST_GATE_POLL_SET(v) v = (__typeof__(v))(1000 + 7 * value++);
#define TEST_GATE_POLL_EXPECT(v) test_gate_poll_expect(#v, (double)v);
#define TEST_GATE_POLL_EXPECT_AS(key, v) test_gate_poll_expect(key, (double)v);
#define TEST_GATE_POLL_RESTORE(v) v = test_gate_poll_saved_##v;
static void test_gate_poll(void) {
    const DWORD saved_ui = ui_thread, self = GetCurrentThreadId();
    test_gate_poll_lua *seen = test_gate_poll_seen();
    /* Off the UI thread: nil, no table. */
    ui_thread = self + 8;
    seen->tables = seen->nils = 0;
    test_gate_poll_record_length = 0;
    assert(test_gate_poll_run(lua_poll, NULL, test_gate_poll_record, &test_gate_poll_record_length) == 1);
    assert(seen->nils == 1 && seen->tables == 0 && test_gate_poll_record_length == 0);
    ui_thread = self;
    TEST_GATE_POLL_PLAIN(TEST_GATE_POLL_SAVE)
    unsigned value = 0;
    TEST_GATE_POLL_PLAIN(TEST_GATE_POLL_SET)
    const gate_stats saved_stats = stats;
    stats = (gate_stats){11, 12, 13, 14, 0.5, 1.25, -0.125, 0.0625, 1, 3, 1, 2};
    const __typeof__(path_boot_passes[0]) saved_passes[3] = {path_boot_passes[0], path_boot_passes[1],
                                                             path_boot_passes[2]};
    path_boot_passes[0] = 31;
    path_boot_passes[1] = 32;
    path_boot_passes[2] = 33;
    const char *saved_stage = snapshot_prepare_stage;
    const unsigned saved_attempt[5] = {snapshot_attempt_actor, snapshot_attempt_ui, snapshot_attempt_main,
                                       snapshot_attempt_view, snapshot_attempt_model};
    const uint64_t saved_attempt_tick = snapshot_attempt_tick, saved_attempt_time = snapshot_attempt_time;
    const world_bank_phase saved_banks[2] = {snapshot_bound_banks, snapshot_prepared_banks};
    unsigned char saved_views[12];
    memcpy(saved_views, snapshot_bound_views, sizeof(saved_views));
    snapshot_prepare_stage = "test_stage";
    snapshot_attempt_actor = 5;
    snapshot_attempt_tick = 77;
    snapshot_attempt_ui = 1;
    snapshot_attempt_main = 0;
    snapshot_attempt_view = 2;
    snapshot_attempt_time = 2748;
    snapshot_attempt_model = 48879;
    snapshot_bound_banks = (world_bank_phase){3, 4};
    snapshot_prepared_banks = (world_bank_phase){5, 6};
    memset(snapshot_bound_views, 0, sizeof(saved_views));
    snapshot_bound_views[0] = 13;
    snapshot_bound_views[11] = 2;
    flight_sample saved_flight[ACTOR_CAPACITY];
    memcpy(saved_flight, flight_samples, sizeof(saved_flight));
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        flight_samples[i].init_generation = 100 + i;
    }
    static shape_sample saved_shapes[ACTOR_CAPACITY][SHAPE_RECORDS];
    shape_extra_identity saved_extra[2][SHAPE_EXTRA_ROLES];
    memcpy(saved_shapes, shape_samples, sizeof(saved_shapes));
    memcpy(saved_extra, shape_extra, sizeof(saved_extra));
    const int saved_docking = shape_docking;
    shape_docking = 1;
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        for (unsigned j = 0; j < SHAPE_RECORDS; j++) {
            shape_samples[i][j].init_total = 1000 * i + j;
            shape_samples[i][j].total_calls = 10 * i + j;
        }
    }
    memset(shape_extra, 0, sizeof(saved_extra));
    shape_extra[1][3].record = test_gate_poll_record; /* any address: the record is in use */
    /* The method's record. */
    seen->tables = seen->nils = 0;
    test_gate_poll_record_length = 0;
    assert(test_gate_poll_run(lua_poll, NULL, test_gate_poll_record, &test_gate_poll_record_length) == 1);
    assert(seen->tables == 1 && seen->nils == 0);
    /* The expected text, in C's order. */
    test_gate_poll_expected_length = 0;
    seen->out = test_gate_poll_expected;
    seen->length = &test_gate_poll_expected_length;
    test_gate_poll_run(NULL, push_inputs, test_gate_poll_expected, &test_gate_poll_expected_length);
    seen->out = test_gate_poll_expected;
    seen->length = &test_gate_poll_expected_length;
    test_gate_poll_expect("issued", 11);
    test_gate_poll_expect("completed", 12);
    test_gate_poll_expect("waits", 13);
    test_gate_poll_expect("report_tick", 14);
    test_gate_poll_expect("game", 0.5);
    test_gate_poll_expect("real", 1.25);
    TEST_GATE_POLL_SNAPSHOTS(TEST_GATE_POLL_EXPECT)
    char boundary[512];
    snprintf(boundary, sizeof(boundary),
             "stage=test_stage actor=5 tick=77 ui=1 main=0 view=2 time=0000000000000abc model=beef "
             "bind_banks=3/4 prepare_banks=5/6 views=%s/300000000002 %s",
             join_views_text(join_rx.t.gate.fixture, (char[13]){0}), snapshot_check);
    test_gate_poll_text("snapshot_boundary", boundary);
    test_gate_poll_expect("wait_game_delta", -0.125);
    test_gate_poll_expect("max_dt_error", 0.0625);
    test_gate_poll_expect("active", 1);
    test_gate_poll_expect("reason", 3);
    test_gate_poll_expect("restored", 1);
    test_gate_poll_expect("slot", 2);
    TEST_GATE_POLL_PATHS_A(TEST_GATE_POLL_EXPECT)
    test_gate_poll_expect("path_boot_passes_menu", 63);
    test_gate_poll_expect("path_boot_passes_load", 33);
    TEST_GATE_POLL_PATHS_B(TEST_GATE_POLL_EXPECT)
    test_gate_poll_totals();
    test_gate_poll_expect("rng_schema", 2);
    TEST_GATE_POLL_MODULES_A(TEST_GATE_POLL_EXPECT)
    TEST_GATE_POLL_BREAKUP(TEST_GATE_POLL_EXPECT_AS)
    TEST_GATE_POLL_MODULES_B(TEST_GATE_POLL_EXPECT)
    uint64_t extra_calls = 0, dock_calls = 0;
    test_gate_poll_shapes(&extra_calls, &dock_calls);
    TEST_GATE_POLL_SHAPES(TEST_GATE_POLL_EXPECT)
    test_gate_poll_expect("shape_extra_calls", (double)extra_calls);
    test_gate_poll_expect("shape_dock_calls", (double)dock_calls);
    test_gate_poll_expect("shape_forced_refreshes", (double)shape_forced_refreshes);
    /* Last, when this thread has an X4 block: "rng=" and 16 hex digits (observation only, not compared). */
    size_t compared = test_gate_poll_record_length;
    const char *rng = compared >= 21 ? test_gate_poll_record + compared - 21 : "";
    if (!strncmp(rng, "rng=", 4) && strspn(rng + 4, "0123456789abcdef") == 16 && rng[20] == '\n') {
        compared -= 21;
    }
    if (compared != test_gate_poll_expected_length ||
        memcmp(test_gate_poll_record, test_gate_poll_expected, compared)) {
        size_t at = 0;
        while (at < compared && test_gate_poll_record[at] == test_gate_poll_expected[at]) {
            at++;
        }
        fprintf(stderr, "gate.poll differs at %zu: got '%.80s' expected '%.80s'\n", at,
                test_gate_poll_record + at, test_gate_poll_expected + at);
        assert(!"gate.poll: the record differs from C's order and values");
    }
    assert(extra_calls == 10 * 13 + 5 && dock_calls > extra_calls); /* the dock's extra record was counted */
    /* Put back. */
    TEST_GATE_POLL_PLAIN(TEST_GATE_POLL_RESTORE)
    stats = saved_stats;
    memcpy(path_boot_passes, saved_passes, sizeof(saved_passes));
    snapshot_prepare_stage = saved_stage;
    snapshot_attempt_actor = saved_attempt[0];
    snapshot_attempt_ui = saved_attempt[1];
    snapshot_attempt_main = saved_attempt[2];
    snapshot_attempt_view = saved_attempt[3];
    snapshot_attempt_model = saved_attempt[4];
    snapshot_attempt_tick = saved_attempt_tick;
    snapshot_attempt_time = saved_attempt_time;
    snapshot_bound_banks = saved_banks[0];
    snapshot_prepared_banks = saved_banks[1];
    memcpy(snapshot_bound_views, saved_views, sizeof(saved_views));
    memcpy(flight_samples, saved_flight, sizeof(saved_flight));
    memcpy(shape_samples, saved_shapes, sizeof(saved_shapes));
    memcpy(shape_extra, saved_extra, sizeof(saved_extra));
    shape_docking = saved_docking;
    ui_thread = saved_ui;
}

/* Status row tests (diagnostics/status_row.h, synthetic; no game runs here).
 * test_status_row_rule checks srow_done's rule. test_status_rows_widest calls every status method the probe
 * asks once, with the test program's widest snprintf, and no row may be cut.
 * History: docs/native/history/status_row.md */

/* test_status_row_rule: srow_done's rule: a row that fits, a buffer used up (cut, marked, counted by name), a
 * builder that answers a length beyond the buffer (as snprintf's own count), nothing written (nil), a failure
 * with room left (nil). test_status_rows_widest: every method the probe asks through ticklog.status
 * (SROW_METHODS: the list tests/test_native_gate_status_rows.py holds against the probe) is called once with
 * the test program's snprintf at its widest (diagnostics/tests/test_wide_snprintf.h: every integer of every
 * format at the widest value of its type), with eight pilot slots, the weapon fire row's shot list full and
 * the aim presentation's joints full. No row may be cut: each buffer holds its row's worst case by format for
 * the lists at hand, and no append may pass a buffer's end. The modules are as the program starts them (an
 * empty image); the four whose rows are nil while not armed are armed for the pass, and a row that is nil all
 * the same fails the test by name: it was not measured. A method that faults in that state (it reads an
 * object the probe only asks for once its module is armed) is named and counted: test_srow_fault (none now).
 */
#define SROW_METHODS(X)               \
    X(highway_players_status)         \
    X(pilot_death_status)             \
    X(hit_claims_status)              \
    X(pilot_predict_status)           \
    X(own_predict_status)             \
    X(own_throttle_status)            \
    X(own_solver_status)              \
    X(solver_init_status)             \
    X(pilot_inputs_status)            \
    X(pilot_fire_status)              \
    X(pilot_aim_status)               \
    X(pilot_aim_present_status)       \
    X(hud_weapons_status)             \
    X(pilot_bomb_status)              \
    X(anim_clock_status)              \
    X(anim_load_status)               \
    X(present_rng_status)             \
    X(sample_profile_status)          \
    X(nav_local_hold_status)          \
    X(seta_status)                    \
    X(attention_all_status)           \
    X(view_points_status)             \
    X(fpc_seat_status)                \
    X(ui_codes_status)                \
    X(render_radar_bars_status)       \
    X(slot_walk_status)               \
    X(frame_word_status)              \
    X(frame_word_draws_status)        \
    X(swarm_seed_status)              \
    X(zone_pending_status)            \
    X(anim_listeners_status)          \
    X(undock_screen_status)           \
    X(faction_present_status)         \
    X(company_vision_status)          \
    X(company_accounts_status)        \
    X(price_owner_status)             \
    X(escort_present_status)          \
    X(player_colours_status)          \
    X(hud_boxes_status)               \
    X(view_cameras_status)            \
    X(player_sound_status)            \
    X(scan_long_status)               \
    X(scan_mode_status)               \
    X(region_camera_status)           \
    X(runtime_ids_status)             \
    X(runtime_ids_ui_elements_status) \
    X(guidance_local_status)          \
    X(tempzone_local_status)          \
    X(weapon_fire_rng_status)         \
    X(physics_trace_status)           \
    X(shape_order_status)             \
    X(character_play_status)          \
    X(nav_octree_status)              \
    X(nav_mesh_status)                \
    X(mass_traffic_status)            \
    X(ship_sound_rng_status)          \
    X(death_all_status)               \
    X(view_events_status)             \
    X(map_specs_status)               \
    X(map_fresh_status)               \
    X(local_audio_status)             \
    X(fpc_base_status)                \
    X(talk_look_status)               \
    X(head_own_status)                \
    X(timed_sweep_status)             \
    X(ctl_setpoint_status)            \
    X(display_clock_status)           \
    X(ui_holds_status)                \
    X(move_rng_status)                \
    X(player_timer_status)            \
    X(hazard_check_status)            \
    X(island_order_status)            \
    X(contact_orient_status)          \
    X(unwind_status)                  \
    X(warp_rng_status)                \
    X(tempzone_order_status)          \
    X(region_pass_status)             \
    X(gravidar_deadlines_status)      \
    X(gravidar_posts_status)          \
    X(gravidar_wide_status)           \
    X(gravidar_overlap_status)        \
    X(gravidar_players_status)        \
    X(field_scan_status)              \
    X(quiet_cells_status)             \
    X(path_determinism_status)        \
    X(virtual_players_status)         \
    X(travel_determinism_status)      \
    X(path_parallel_status)           \
    X(path_stamp_status)              \
    X(path_pass_status)               \
    X(travel_snapshot_status)         \
    X(path_transforms_status)         \
    X(body_pose_status)               \
    X(path_budget_status)             \
    X(worker_layout_status)           \
    X(render_rng_split_status)        \
    X(render_frames_status)           \
    X(parked_status)                  \
    X(render_present_status)          \
    X(render_pace_status)             \
    X(render_midstep_status)          \
    X(render_smooth_status)           \
    X(render_wide_status)             \
    X(ui_frames_status)               \
    X(ui_half_status)                 \
    X(render_display_status)          \
    X(render_radar_status)            \
    X(render_shots_status)            \
    X(render_foot_status)             \
    X(foot_predict_status)            \
    X(walk_smooth_status)             \
    X(foot_look_status)               \
    X(pilot_early_status)             \
    X(input_times_status)             \
    X(id_maps_status)                 \
    X(bullet_cadence_status)          \
    X(cutscene_ready_status)          \
    X(speak_timer_status)             \
    X(speech_local_status)            \
    X(md_media_status)                \
    X(md_fullscreen_status)           \
    X(speech_clock_status)            \
    X(speak_order_status)             \
    X(conversation_gone_status)       \
    X(world_nav_status)               \
    X(nav_cadence_status)             \
    X(nav_player_status)              \
    X(gravidar_key_status)            \
    X(ai_schedule_status)             \
    X(event_order_status)             \
    X(event_rng_status)               \
    X(ui_lazy_status)                 \
    X(ui_lazy_callers)                \
    X(ui_exports_status)              \
    X(script_rng_status)              \
    X(scope_flags_status)             \
    X(traffic_signal_status)          \
    X(traffic_keep_status)            \
    X(radar_walk_status)              \
    X(radar_warm_status)              \
    X(texture_find_status)            \
    X(md_timed_rng_status)            \
    X(boot_hold_status)               \
    X(md_resume_rng_status)           \
    X(ai_wait_rng_status)             \
    X(economy_load_rng_status)        \
    X(load_steer_status)              \
    X(load_keys_status)               \
    X(find_order_status)              \
    X(region_rng_status)              \
    X(spawn_rng_status)               \
    X(created_identities_status)      \
    X(motion_digest_status)           \
    X(actor_rng_all_status)           \
    X(actor_rng_ml_status)            \
    X(speech_language_status)         \
    X(cpu_home_status)                \
    X(damage_ring_status)             \
    X(engine_refresh_rng_status)      \
    X(physics_calls_status)

#define TEST_SROW_FAULTS 0u /* methods known to fault while their module is not armed */
/* The status row tests' state; the test program's main thread (its fault handler reads now). */
static struct {
    uint64_t strings;
    uint64_t nils;
    size_t length;
    char text[96];
    void *jump[5];
    const char *volatile now;
} test_srow_state;
static void test_srow_pushlstring(lua_State *L, const char *text, size_t length) {
    (void)L;
    ++test_srow_state.strings;
    test_srow_state.length = length;
    const size_t tail = length < sizeof(test_srow_state.text) - 1 ? length : sizeof(test_srow_state.text) - 1;
    memcpy(test_srow_state.text, text + length - tail, tail);
    test_srow_state.text[tail] = 0; /* the row's end */
}
static void test_srow_pushnil(lua_State *L) {
    (void)L;
    ++test_srow_state.nils;
}
static void test_srow_pushnumber(lua_State *L, double value) {
    (void)L;
    (void)value;
}
static double test_srow_tonumber(lua_State *L, int index) {
    (void)L;
    (void)index;
    return 0;
}
static const char *test_srow_tolstring(lua_State *L, int index, size_t *length) {
    (void)L;
    (void)index;
    if (length) {
        *length = 0;
    }
    return NULL;
}
/* A method that reads through a null pointer of a module that is not armed: the access violation returns to
 * the loop. */
static void test_srow_recover(void) {
    __builtin_longjmp(test_srow_state.jump, 1);
}
static LONG CALLBACK test_srow_fault(EXCEPTION_POINTERS *e) {
    if (!test_srow_state.now || e->ExceptionRecord->ExceptionCode != EXCEPTION_ACCESS_VIOLATION) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    e->ContextRecord->Rsp = ((e->ContextRecord->Rsp - 0x400) & ~(DWORD64)0xf) -
                            8; /* a call's stack, below what the method used */
    e->ContextRecord->Rip = (DWORD64)(uintptr_t)test_srow_recover;
    return EXCEPTION_CONTINUE_EXECUTION;
}
static int
test_srow_fill(char *out,
               size_t capacity) { /* a builder as the gate's: a chain of snprintf, 0 when it does not fit */
    int n = snprintf(out, capacity, "stage=armed failures=%d", 0);
    for (unsigned i = 0; n > 0 && (size_t)n < capacity && i < 8; i++) {
        n += snprintf(out + n, capacity - (size_t)n, " field%u=%llu", i, 1000000ull + i);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static void test_status_row_rule(void) {
    const LONG64 cuts = srow_cuts;
    const unsigned names = srow_name_count;
    const uint64_t unnamed = srow_unnamed;
    char saved_names[SROW_NAMES][SROW_NAME];
    uint64_t saved_cuts[SROW_NAMES];
    memcpy(saved_names, srow_names, sizeof(saved_names));
    memcpy(saved_cuts, srow_name_cuts, sizeof(saved_cuts));
    srow_cuts = 0;
    srow_name_count = 0;
    srow_unnamed = 0;
    char row[512];
    /* It fits: the row and its length, nothing counted. */
    row[0] = 0;
    int n = srow_done("test_fits", row, sizeof(row), test_srow_fill(row, sizeof(row)));
    assert(n == (int)strlen(row) && n > 100 && strstr(row, " field7=1000007") && !srow_cuts);
    const int whole = n;
    /* The buffer is used up: cut, the mark at the end, the front as it was, counted under the method's
     * name. */
    char small[64];
    small[0] = 0;
    n = srow_done("test_small", small, sizeof(small), test_srow_fill(small, sizeof(small)));
    assert(n == (int)sizeof(small) - 1 && n == (int)strlen(small) &&
           !strncmp(small, row, sizeof(small) - sizeof(SROW_MARK)) &&
           !strcmp(small + sizeof(small) - sizeof(SROW_MARK), SROW_MARK) &&
           !strncmp(small, "stage=armed failures=0", 22) && srow_cuts == 1);
    /* A builder that answers snprintf's own count (beyond the buffer): the same cut, never that count. */
    small[0] = 0;
    n = srow_done("test_small", small, sizeof(small), snprintf(small, sizeof(small), "%s", row));
    assert(whole > (int)sizeof(small) && n == (int)sizeof(small) - 1 &&
           !strcmp(small + sizeof(small) - sizeof(SROW_MARK), SROW_MARK) && srow_cuts == 2);
    /* Nothing written (not armed, not the UI thread): nil as before, not counted. */
    small[0] = 0;
    assert(!srow_done("test_nil", small, sizeof(small), 0) && srow_cuts == 2);
    /* A part failed with room left: not a size question, nil as before. */
    small[0] = 0;
    snprintf(small, sizeof(small), "stage=armed");
    assert(!srow_done("test_part", small, sizeof(small), 0) && srow_cuts == 2);
    /* A buffer too small for the mark: nil. */
    {
        char tiny[4];
        tiny[0] = 0;
        assert(!srow_done("test_tiny", tiny, sizeof(tiny), snprintf(tiny, sizeof(tiny), "%s", row)) &&
               srow_cuts == 2);
    }
    /* The counts by name, the list's end, the status text. */
    assert(srow_name_count == 1 && !strcmp(srow_names[0], "test_small") && srow_name_cuts[0] == 2);
    for (unsigned i = 0; i < SROW_NAMES + 2; i++) {
        char name[32];
        snprintf(name, sizeof(name), "test_name_%u", i);
        small[0] = 0;
        assert(srow_done(name, small, sizeof(small), test_srow_fill(small, sizeof(small))) ==
               (int)sizeof(small) - 1);
    }
    assert(srow_name_count == SROW_NAMES && srow_unnamed == 3 && srow_cuts == 2 + SROW_NAMES + 2);
    {
        char status[1536];
        assert(srow_status(status, sizeof(status)) &&
               strstr(status, "cuts=20 names=test_small:2,test_name_0:1,") && strstr(status, " more=3"));
    }
    srow_cuts = 0;
    srow_name_count = 0;
    srow_unnamed = 0;
    {
        char status[64];
        assert(srow_status(status, sizeof(status)) && !strcmp(status, "cuts=0 names=- more=0"));
    }
    srow_cuts = cuts;
    srow_name_count = names;
    srow_unnamed = unnamed;
    memcpy(srow_names, saved_names, sizeof(saved_names));
    memcpy(srow_name_cuts, saved_cuts, sizeof(saved_cuts));
}
/* The test program's snprintf at its widest: the widest values through the conversions' own flags. */
static void test_wide_snprintf_rule(void) {
    char text[160];
    test_wide = 1;
    int n = snprintf(text, sizeof(text), "a=%d b=%u c=%llu d=%lld e=%016llx f=%s g=%.2f h=%x i=%c", 1, 2u,
                     3ull, (long long)4, 5ull, "six", 7.0, 8u, '9');
    test_wide = 0;
    assert(n == (int)strlen(text) &&
           !strcmp(text,
                   "a=-2147483648 b=4294967295 c=18446744073709551615 d=-9223372036854775808 e=ffffffffffffffff f=six g=7.00 h=ffffffff i=9"));
    test_wide = 1;
    n = snprintf(text, 8, "c=%llu", 3ull);
    test_wide = 0;
    assert(n == 22 &&
           !strcmp(text, "c=18446")); /* snprintf's answer: the full length; the text cut at the buffer */
    n = snprintf(text, sizeof(text), "a=%d %s", 1, "plain");
    assert(n == 9 && !strcmp(text, "a=1 plain"));
    /* an append whose offset passed its buffer's end (the size wrapped): nothing is written, the call is
     * counted */
    {
        char small[16];
        memset(small, 'x', sizeof(small));
        const size_t k = 12;
        const unsigned before = test_wide_past, kept = test_wide_past_kept;
        test_wide = 1;
        n = snprintf(small + 8, (size_t)8 - k, "%d", 1);
        test_wide = 0;
        assert(n == 11 && test_wide_past == before + 1 && small[8] == 'x' && small[15] == 'x');
        test_wide_past = before;
        test_wide_past_kept = kept;
    }
}
static void test_status_rows_widest(void) {
    void (*const old_string)(lua_State *, const char *, size_t) = p_lua_pushlstring;
    void (*const old_nil)(lua_State *) = p_lua_pushnil;
    void (*const old_number)(lua_State *, double) = p_lua_pushnumber;
    double (*const old_tonumber)(lua_State *, int) = p_lua_tonumber;
    const char *(*const old_tolstring)(lua_State *, int, size_t *) = p_lua_tolstring;
    const DWORD old_thread = ui_thread;
    const unsigned old_slots = pilot_slot_count;
    const uint64_t old_wfire_tick = wfire_tick, old_wfire_keyed = wfire_frame_keyed;
    p_lua_pushlstring = test_srow_pushlstring;
    p_lua_pushnil = test_srow_pushnil;
    p_lua_pushnumber = test_srow_pushnumber;
    p_lua_tonumber = test_srow_tonumber;
    p_lua_tolstring = test_srow_tolstring;
    ui_thread = GetCurrentThreadId();
    pilot_slot_count = PILOT_SLOTS; /* eight players */
    /* the rows that are nil while their module is not armed: armed for the pass (their state as the tests
     * before left it) */
    const int old_pdeath = pdeath_armed, old_predict = predict_armed, old_opred = opred_armed,
              old_vpl = vpl_armed;
    pdeath_armed = predict_armed = opred_armed = vpl_armed = 1;
    wfire_tick = stats.issued;
    wfire_frame_keyed = WFIRE_FRAME_SHOTS + 7; /* the frame's shot list full, and more */
    paimp_last.count = PAIMP_JOINTS;
    for (unsigned k = 0; k < PAIMP_JOINTS; k++) {
        paimp_last.shown[k] = -3.1416f;
        paimp_last.sim[k] = -3.1416f;
    }
    memset(paimp_dofs_seen, '7', sizeof(paimp_dofs_seen) - 1);
    paimp_dofs_seen[sizeof(paimp_dofs_seen) - 1] = 0;
    const LONG64 cuts = srow_cuts;
    const unsigned names = srow_name_count;
    volatile unsigned rows = 0, nils = 0, failed = 0, faults = 0;
    volatile size_t longest = 0;
    const char *volatile longest_name = "-";
    void *const handler = AddVectoredExceptionHandler(1, test_srow_fault);
    assert(handler);
    test_wide = 1;
#define X(name)                                                                                       \
    {                                                                                                 \
        const LONG64 before = srow_cuts;                                                              \
        test_srow_state.strings = test_srow_state.nils = 0;                                           \
        test_srow_state.length = 0;                                                                   \
        test_srow_state.text[0] = 0;                                                                  \
        if (__builtin_setjmp(test_srow_state.jump)) {                                                 \
            test_srow_state.now = NULL;                                                               \
            ++faults;                                                                                 \
            printf("status method faults while its module is not armed (left out): %s\n", #name);     \
        } else {                                                                                      \
            test_srow_state.now = #name;                                                              \
            test_wide_where = #name;                                                                  \
            const int pushed = lua_##name(NULL);                                                      \
            test_srow_state.now = NULL;                                                               \
            assert(pushed == 1 && test_srow_state.strings + test_srow_state.nils == 1);               \
            if (srow_cuts != before || strstr(test_srow_state.text, SROW_MARK)) {                     \
                ++failed;                                                                             \
                printf("status row cut at its widest: %s (%u bytes given)\n", #name,                  \
                       (unsigned)test_srow_state.length);                                             \
            }                                                                                         \
            if (test_srow_state.strings)                                                              \
                ++rows;                                                                               \
            else {                                                                                    \
                ++nils;                                                                               \
                printf("status method gives nil in the test's state (its row is not measured): %s\n", \
                       #name);                                                                        \
            }                                                                                         \
            if (test_srow_state.length > longest) {                                                   \
                longest = test_srow_state.length;                                                     \
                longest_name = #name;                                                                 \
            }                                                                                         \
        }                                                                                             \
    }
    SROW_METHODS(X)
#undef X
    test_wide = 0;
    test_srow_state.now = NULL;
    test_wide_where = "-";
    pdeath_armed = old_pdeath;
    predict_armed = old_predict;
    opred_armed = old_opred;
    vpl_armed = old_vpl;
    RemoveVectoredExceptionHandler(handler);
    for (unsigned i = 0; i < test_wide_past_kept; i++) {
        printf("status method appends past a buffer's end at its widest: %s, format \"%.60s\"\n",
               test_wide_past_where[i], test_wide_past_format[i]);
    }
    memcpy(paimp_dofs_seen, "-", 2);
    paimp_last.count = 0;
    wfire_tick = old_wfire_tick;
    wfire_frame_keyed = old_wfire_keyed;
    pilot_slot_count = old_slots;
    ui_thread = old_thread;
    p_lua_pushlstring = old_string;
    p_lua_pushnil = old_nil;
    p_lua_pushnumber = old_number;
    p_lua_tonumber = old_tonumber;
    p_lua_tolstring = old_tolstring;
    printf("status rows at their widest (synthetic: every integer at its type's widest value, eight pilot slots): %u rows, %u nil, "
           "longest %u bytes (%s), cut %u, left out %u, appends past a buffer %u\n",
           rows, nils, (unsigned)longest, longest_name, failed, faults, test_wide_past);
    assert(!failed && !nils && rows >= 120 && faults <= TEST_SROW_FAULTS && !test_wide_past);
    srow_cuts = cuts;
    srow_name_count = names;
}
static void test_status_row(void) {
    test_wide_snprintf_rule();
    test_status_row_rule();
    test_status_rows_widest();
    puts("status rows: cut, marked and counted instead of nil; every probed row's worst case by format fits tests PASS");
}

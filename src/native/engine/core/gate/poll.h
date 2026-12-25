/* Gate, part: gate.poll: the counters and many modules' state as one table (its keys are the probe's
 * interface). */
#ifndef X4MP_RUST_GATE /* this part's C; Rust: src/native/rust/engine (counters_poll) */
/* gate.poll([mode]): the counters and many modules' state as one table; nil off the UI thread.
 * Passing 'step' while s.active != 0 returns only the live-step fields needed per tick. */
static int lua_poll(lua_State *L) {
    gate_stats s;
    if (!x4gate_poll(&s)) {
        p_lua_pushnil(L);
        return 1;
    }
    size_t mode_len = 0;
    const char *mode = (s.active && L && p_lua_tolstring) ? p_lua_tolstring(L, 1, &mode_len) : NULL;
    if (mode && mode_len == 4 && !memcmp(mode, "step", 4)) {
        p_lua_createtable(L, 0, 32);
        push_inputs(L);
#define SFIELD(name)                     \
    p_lua_pushnumber(L, (double)s.name); \
    p_lua_setfield(L, -2, #name)
        SFIELD(issued);
        SFIELD(completed);
        SFIELD(waits);
        SFIELD(report_tick);
        SFIELD(game);
        SFIELD(real);
        SFIELD(wait_game_delta);
        SFIELD(max_dt_error);
        SFIELD(active);
        SFIELD(reason);
        SFIELD(restored);
        SFIELD(slot);
#undef SFIELD
        p_lua_pushnumber(L, boot_phase);
        p_lua_setfield(L, -2, "boot_phase");
        p_lua_pushnumber(L, LOCKSTEP_RNG_SCHEMA);
        p_lua_setfield(L, -2, "rng_schema");
        p_lua_pushnumber(L, (double)brk_installed);
        p_lua_setfield(L, -2, "breakup_installed");
        p_lua_pushnumber(L, (double)brk_keyed);
        p_lua_setfield(L, -2, "breakup_keyed");
        p_lua_pushnumber(L, (double)brk_other);
        p_lua_setfield(L, -2, "breakup_other");
        p_lua_pushnumber(L, (double)brk_lost);
        p_lua_setfield(L, -2, "breakup_lost");
        void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
        if (slots && slots[0]) {
            uint64_t rng = *(uint64_t *)((unsigned char *)slots[0] + 0x318);
            char value[17];
            snprintf(value, sizeof(value), "%016llx", (unsigned long long)rng);
            p_lua_pushlstring(L, value, 16);
            p_lua_setfield(L, -2, "rng");
        }
        return 1;
    }
    p_lua_createtable(L, 0, 12);
    push_inputs(L);
#define FIELD(name)                      \
    p_lua_pushnumber(L, (double)s.name); \
    p_lua_setfield(L, -2, #name)
    FIELD(issued);
    FIELD(completed);
    FIELD(waits);
    FIELD(report_tick);
    FIELD(game);
    FIELD(real);
    p_lua_pushnumber(L, snapshot_bound);
    p_lua_setfield(L, -2, "snapshot_bound");
    p_lua_pushnumber(L, snapshot_prepared);
    p_lua_setfield(L, -2, "snapshot_prepared");
    p_lua_pushnumber(L, snapshot_enrolled);
    p_lua_setfield(L, -2, "snapshot_enrolled");
    p_lua_pushnumber(L, (double)snapshot_failures);
    p_lua_setfield(L, -2, "snapshot_failures");
    /* views: the session's view of each actor (a joiner's package; '-' elsewhere) / the bound views; check:
     * the actor check that refused last (session/snapshot_fixture.h). */
    char views[2][13];
    char boundary[768];
    int boundary_size = snprintf(
            boundary, sizeof(boundary),
            "stage=%s actor=%u tick=%llu ui=%u main=%u view=%u time=%016llx model=%x bind_banks=%u/%u prepare_banks=%u/%u views=%s/%s %s",
            snapshot_prepare_stage, snapshot_attempt_actor, (unsigned long long)snapshot_attempt_tick,
            snapshot_attempt_ui, snapshot_attempt_main, snapshot_attempt_view,
            (unsigned long long)snapshot_attempt_time, snapshot_attempt_model, snapshot_bound_banks.read,
            snapshot_bound_banks.write, snapshot_prepared_banks.read, snapshot_prepared_banks.write,
            join_views_text(join_rx.t.gate.fixture, views[0]),
            join_views_text(snapshot_bound_views, views[1]), snapshot_check);
    if (boundary_size < 0 || (size_t)boundary_size >= sizeof(boundary)) {
        boundary_size = (int)strlen(boundary);
    }
    p_lua_pushlstring(L, boundary, (size_t)boundary_size);
    p_lua_setfield(L, -2, "snapshot_boundary");
    FIELD(wait_game_delta);
    FIELD(max_dt_error);
    FIELD(active);
    FIELD(reason);
    FIELD(restored);
    FIELD(slot);
#undef FIELD
    p_lua_pushnumber(L, (double)path_joins);
    p_lua_setfield(L, -2, "path_joins");
    p_lua_pushnumber(L, path_restored);
    p_lua_setfield(L, -2, "path_restored");
    p_lua_pushnumber(L, (double)rng_seeds);
    p_lua_setfield(L, -2, "rng_seeds");
    p_lua_pushnumber(L, boot_phase);
    p_lua_setfield(L, -2, "boot_phase");
    p_lua_pushnumber(L, (double)(path_boot_passes[0] + path_boot_passes[1]));
    p_lua_setfield(L, -2, "path_boot_passes_menu");
    p_lua_pushnumber(L, (double)path_boot_passes[2]);
    p_lua_setfield(L, -2, "path_boot_passes_load");
    p_lua_pushnumber(L, dt_restored);
    p_lua_setfield(L, -2, "dt_restored");
    p_lua_pushnumber(L, flight_restored);
    p_lua_setfield(L, -2, "flight_restored");
    p_lua_pushnumber(L, (double)flight_calls);
    p_lua_setfield(L, -2, "flight_calls");
    p_lua_pushnumber(L, (double)flight_failures);
    p_lua_setfield(L, -2, "flight_failures");
    p_lua_pushnumber(L, (double)flight_refreshes);
    p_lua_setfield(L, -2, "flight_refreshes");
    p_lua_pushnumber(L, (double)flight_avoidance_truncated);
    p_lua_setfield(L, -2, "flight_avoidance_truncated");
    p_lua_pushnumber(L, (double)flight_inits);
    p_lua_setfield(L, -2, "flight_inits");
    p_lua_pushnumber(L, (double)flight_ctor_calls);
    p_lua_setfield(L, -2, "flight_ctor_calls");
    p_lua_pushnumber(L, flight_ctor_restored);
    p_lua_setfield(L, -2, "flight_ctor_restored");
    p_lua_pushnumber(L, (double)flight_registration_inits);
    p_lua_setfield(L, -2, "flight_registration_inits");
    p_lua_pushnumber(L, (double)shield_refresh_calls);
    p_lua_setfield(L, -2, "shield_refresh_calls");
    p_lua_pushnumber(L, (double)shield_refresh_failures);
    p_lua_setfield(L, -2, "shield_refresh_failures");
    p_lua_pushnumber(L, (double)spline_calls);
    p_lua_setfield(L, -2, "spline_calls");
    p_lua_pushnumber(L, (double)spline_failures);
    p_lua_setfield(L, -2, "spline_failures");
    p_lua_pushnumber(L, spline_restored);
    p_lua_setfield(L, -2, "spline_restored");
    p_lua_pushnumber(L, (double)spline_refreshes);
    p_lua_setfield(L, -2, "spline_refreshes");
    p_lua_pushnumber(L, (double)spline_joins);
    p_lua_setfield(L, -2, "spline_joins");
    p_lua_pushnumber(L, (double)spline_waits);
    p_lua_setfield(L, -2, "spline_waits");
    p_lua_pushnumber(L, (double)spline_timeouts);
    p_lua_setfield(L, -2, "spline_timeouts");
    p_lua_pushnumber(L, spline_join_all);
    p_lua_setfield(L, -2, "spline_join_all");
    p_lua_pushnumber(L, (double)spline_all_joins);
    p_lua_setfield(L, -2, "spline_all_joins");
    p_lua_pushnumber(L, (double)spline_all_waits);
    p_lua_setfield(L, -2, "spline_all_waits");
    p_lua_pushnumber(L, (double)spline_all_timeouts);
    p_lua_setfield(L, -2, "spline_all_timeouts");
    p_lua_pushnumber(L, (double)spline_all_failures);
    p_lua_setfield(L, -2, "spline_all_failures");
    char flight_totals[1024];
    int flight_n = 0;
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        if (actor_is_ship(i + 1)) {
            flight_n += snprintf(flight_totals + flight_n, sizeof(flight_totals) - (size_t)flight_n,
                                 "%s%u/%llu", flight_n ? "," : "", i + 1,
                                 (unsigned long long)flight_samples[i].init_generation);
        }
    }
    p_lua_pushlstring(L, flight_totals, (size_t)flight_n);
    p_lua_setfield(L, -2, "flight_init_totals");
    p_lua_pushnumber(L, LOCKSTEP_RNG_SCHEMA);
    p_lua_setfield(L, -2, "rng_schema");
    p_lua_pushnumber(L, ai_restored);
    p_lua_setfield(L, -2, "ai_restored");
    p_lua_pushnumber(L, (double)ai_calls);
    p_lua_setfield(L, -2, "ai_calls");
    p_lua_pushnumber(L, (double)ai_failures);
    p_lua_setfield(L, -2, "ai_failures");
    p_lua_pushnumber(L, radar_restored);
    p_lua_setfield(L, -2, "radar_restored");
    p_lua_pushnumber(L, (double)radar_calls);
    p_lua_setfield(L, -2, "radar_calls");
    p_lua_pushnumber(L, (double)radar_failures);
    p_lua_setfield(L, -2, "radar_failures");
    p_lua_pushnumber(L, gravidar_restored);
    p_lua_setfield(L, -2, "gravidar_restored");
    p_lua_pushnumber(L, (double)gravidar_frames);
    p_lua_setfield(L, -2, "gravidar_frames");
    p_lua_pushnumber(L, (double)gravidar_waits);
    p_lua_setfield(L, -2, "gravidar_waits");
    p_lua_pushnumber(L, (double)gravidar_timeouts);
    p_lua_setfield(L, -2, "gravidar_timeouts");
    p_lua_pushnumber(L, (double)gravidar_calls);
    p_lua_setfield(L, -2, "gravidar_calls");
    p_lua_pushnumber(L, (double)gravidar_failures);
    p_lua_setfield(L, -2, "gravidar_failures");
    p_lua_pushnumber(L, gravidar_inits);
    p_lua_setfield(L, -2, "gravidar_inits");
    p_lua_pushnumber(L, (double)interrupt_seeds);
    p_lua_setfield(L, -2, "interrupt_seeds");
    p_lua_pushnumber(L, interrupt_restored);
    p_lua_setfield(L, -2, "interrupt_restored");
    p_lua_pushnumber(L, (double)interrupt_calls);
    p_lua_setfield(L, -2, "interrupt_calls");
    p_lua_pushnumber(L, (double)interrupt_failures);
    p_lua_setfield(L, -2, "interrupt_failures");
    p_lua_pushnumber(L, (double)interrupt_step_calls);
    p_lua_setfield(L, -2, "interrupt_step_calls");
    p_lua_pushnumber(L, (double)nested_action_calls);
    p_lua_setfield(L, -2, "nested_action_calls");
    p_lua_pushnumber(L, (double)npc_action_calls);
    p_lua_setfield(L, -2, "npc_action_calls");
    p_lua_pushnumber(L, (double)npc_trigger_calls);
    p_lua_setfield(L, -2, "npc_trigger_calls");
    p_lua_pushnumber(L, (double)npc_cause_calls);
    p_lua_setfield(L, -2, "npc_cause_calls");
    p_lua_pushnumber(L, (double)npc_trigger_seen);
    p_lua_setfield(L, -2, "npc_trigger_seen");
    p_lua_pushnumber(L, (double)npc_trigger_foreign_thread);
    p_lua_setfield(L, -2, "npc_trigger_foreign_thread");
    p_lua_pushnumber(L, (double)npc_trigger_unsupported);
    p_lua_setfield(L, -2, "npc_trigger_unsupported");
    p_lua_pushnumber(L, (double)npc_provenance_calls);
    p_lua_setfield(L, -2, "npc_provenance_calls");
    p_lua_pushnumber(L, (double)npc_provenance_unresolved);
    p_lua_setfield(L, -2, "npc_provenance_unresolved");
    p_lua_pushnumber(L, (double)npc_provenance_unowned);
    p_lua_setfield(L, -2, "npc_provenance_unowned");
    p_lua_pushnumber(L, (double)npc_provenance_failures);
    p_lua_setfield(L, -2, "npc_provenance_failures");
    p_lua_pushnumber(L, (double)npc_provenance_overflows);
    p_lua_setfield(L, -2, "npc_provenance_overflows");
    p_lua_pushnumber(L, (double)npc_pilot_calls);
    p_lua_setfield(L, -2, "npc_pilot_calls");
    p_lua_pushnumber(L, (double)npc_pilot_failures);
    p_lua_setfield(L, -2, "npc_pilot_failures");
    p_lua_pushnumber(L, (double)npc_pilot_overflows);
    p_lua_setfield(L, -2, "npc_pilot_overflows");
    p_lua_pushnumber(L, (double)npc_pilot_foreign);
    p_lua_setfield(L, -2, "npc_pilot_foreign");
    p_lua_pushnumber(L, (double)npc_pilot_unmapped);
    p_lua_setfield(L, -2, "npc_pilot_unmapped");
    p_lua_pushnumber(L, (double)npc_pilot_unreadable);
    p_lua_setfield(L, -2, "npc_pilot_unreadable");
    p_lua_pushnumber(L, (double)npc_pilot_retired);
    p_lua_setfield(L, -2, "npc_pilot_retired");
    p_lua_pushnumber(L, (double)npc_pilot_after_unresolved);
    p_lua_setfield(L, -2, "npc_pilot_after_unresolved");
    p_lua_pushnumber(L, (double)npc_exec_calls);
    p_lua_setfield(L, -2, "npc_exec_calls");
    p_lua_pushnumber(L, npc_exec_restored);
    p_lua_setfield(L, -2, "npc_exec_restored");
    p_lua_pushnumber(L, (double)npc_speak_calls);
    p_lua_setfield(L, -2, "npc_speak_calls");
    p_lua_pushnumber(L, npc_speak_restored);
    p_lua_setfield(L, -2, "npc_speak_restored");
    p_lua_pushnumber(L, (double)npc_speak_seen);
    p_lua_setfield(L, -2, "npc_speak_seen");
    p_lua_pushnumber(L, (double)npc_speak_foreign_thread);
    p_lua_setfield(L, -2, "npc_speak_foreign_thread");
    p_lua_pushnumber(L, (double)npc_speak_unowned);
    p_lua_setfield(L, -2, "npc_speak_unowned");
    p_lua_pushnumber(L, (double)npc_enqueue_calls);
    p_lua_setfield(L, -2, "npc_enqueue_calls");
    p_lua_pushnumber(L, npc_enqueue_restored);
    p_lua_setfield(L, -2, "npc_enqueue_restored");
    p_lua_pushnumber(L, (double)npc_finish_calls);
    p_lua_setfield(L, -2, "npc_finish_calls");
    p_lua_pushnumber(L, npc_finish_restored);
    p_lua_setfield(L, -2, "npc_finish_restored");
    p_lua_pushnumber(L, (double)npc_finish_seen);
    p_lua_setfield(L, -2, "npc_finish_seen");
    p_lua_pushnumber(L, (double)npc_finish_foreign_thread);
    p_lua_setfield(L, -2, "npc_finish_foreign_thread");
    p_lua_pushnumber(L, (double)npc_finish_unowned);
    p_lua_setfield(L, -2, "npc_finish_unowned");
    p_lua_pushnumber(L, (double)npc_ready_calls);
    p_lua_setfield(L, -2, "npc_ready_calls");
    p_lua_pushnumber(L, (double)npc_ready_seen);
    p_lua_setfield(L, -2, "npc_ready_seen");
    p_lua_pushnumber(L, (double)npc_ready_foreign);
    p_lua_setfield(L, -2, "npc_ready_foreign");
    p_lua_pushnumber(L, (double)npc_ready_foreign_thread);
    p_lua_setfield(L, -2, "npc_ready_foreign_thread");
    p_lua_pushnumber(L, npc_ready_restored);
    p_lua_setfield(L, -2, "npc_ready_restored");
    p_lua_pushnumber(L, (double)npc_deadline_calls);
    p_lua_setfield(L, -2, "npc_deadline_calls");
    p_lua_pushnumber(L, (double)npc_deadline_seen);
    p_lua_setfield(L, -2, "npc_deadline_seen");
    p_lua_pushnumber(L, (double)npc_deadline_foreign);
    p_lua_setfield(L, -2, "npc_deadline_foreign");
    p_lua_pushnumber(L, (double)npc_deadline_foreign_thread);
    p_lua_setfield(L, -2, "npc_deadline_foreign_thread");
    p_lua_pushnumber(L, npc_deadline_restored);
    p_lua_setfield(L, -2, "npc_deadline_restored");
    p_lua_pushnumber(L, nested_action_restored);
    p_lua_setfield(L, -2, "nested_action_restored");
    p_lua_pushnumber(L, (double)world_identity_calls);
    p_lua_setfield(L, -2, "world_identity_calls");
    p_lua_pushnumber(L, (double)world_hash_scans);
    p_lua_setfield(L, -2, "world_hash_scans");
    p_lua_pushnumber(L, (double)world_hash_failures);
    p_lua_setfield(L, -2, "world_hash_failures");
    p_lua_pushnumber(L, (double)world_identity_count);
    p_lua_setfield(L, -2, "world_identity_count");
    p_lua_pushnumber(L, (double)world_identity_rev_builds);
    p_lua_setfield(L, -2, "world_identity_rev_builds");
    p_lua_pushnumber(L, (double)world_identity_rev_build_us);
    p_lua_setfield(L, -2, "world_identity_rev_build_us");
    p_lua_pushnumber(L, (double)world_identity_rev_hits);
    p_lua_setfield(L, -2, "world_identity_rev_hits");
    p_lua_pushnumber(L, (double)world_identity_rev_walks);
    p_lua_setfield(L, -2, "world_identity_rev_walks");
    p_lua_pushnumber(L, (double)world_identity_late);
    p_lua_setfield(L, -2, "world_identity_late");
    p_lua_pushnumber(L, (double)world_identity_failures);
    p_lua_setfield(L, -2, "world_identity_failures");
    p_lua_pushnumber(L, world_identity_restored);
    p_lua_setfield(L, -2, "world_identity_restored");
    p_lua_pushnumber(L, interrupt_step_restored);
    p_lua_setfield(L, -2, "interrupt_step_restored");
    p_lua_pushnumber(L, (double)shape_lifetime_calls);
    p_lua_setfield(L, -2, "shape_lifetime_calls");
    p_lua_pushnumber(L, agent_restored);
    p_lua_setfield(L, -2, "agent_restored");
    p_lua_pushnumber(L, (double)agent_calls);
    p_lua_setfield(L, -2, "agent_calls");
    p_lua_pushnumber(L, (double)agent_failures);
    p_lua_setfield(L, -2, "agent_failures");
    p_lua_pushnumber(L, ship_restored);
    p_lua_setfield(L, -2, "ship_restored");
    p_lua_pushnumber(L, (double)ship_calls);
    p_lua_setfield(L, -2, "ship_calls");
    p_lua_pushnumber(L, (double)ship_failures);
    p_lua_setfield(L, -2, "ship_failures");
    p_lua_pushnumber(L, params_calls);
    p_lua_setfield(L, -2, "params_calls");
    p_lua_pushnumber(L, weapon_restored);
    p_lua_setfield(L, -2, "weapon_restored");
    p_lua_pushnumber(L, (double)weapon_calls);
    p_lua_setfield(L, -2, "weapon_calls");
    p_lua_pushnumber(L, (double)weapon_failures);
    p_lua_setfield(L, -2, "weapon_failures");
    p_lua_pushnumber(L, weapon_registered);
    p_lua_setfield(L, -2, "weapon_registered");
    p_lua_pushnumber(L, params_restored);
    p_lua_setfield(L, -2, "params_restored");
    p_lua_pushnumber(L, (double)params_trace_calls);
    p_lua_setfield(L, -2, "params_trace_calls");
    p_lua_pushnumber(L, (double)params_trace_failures);
    p_lua_setfield(L, -2, "params_trace_failures");
    p_lua_pushnumber(L, nav_restored);
    p_lua_setfield(L, -2, "nav_restored");
    p_lua_pushnumber(L, (double)nav_calls);
    p_lua_setfield(L, -2, "nav_calls");
    p_lua_pushnumber(L, (double)nav_failures);
    p_lua_setfield(L, -2, "nav_failures");
    p_lua_pushnumber(L, nav_inits);
    p_lua_setfield(L, -2, "nav_inits");
    p_lua_pushnumber(L, velocity_restored);
    p_lua_setfield(L, -2, "velocity_restored");
    p_lua_pushnumber(L, (double)velocity_calls);
    p_lua_setfield(L, -2, "velocity_calls");
    p_lua_pushnumber(L, (double)velocity_failures);
    p_lua_setfield(L, -2, "velocity_failures");
    p_lua_pushnumber(L, attention_restored);
    p_lua_setfield(L, -2, "attention_restored");
    p_lua_pushnumber(L, (double)attention_calls);
    p_lua_setfield(L, -2, "attention_calls");
    p_lua_pushnumber(L, (double)attention_failures);
    p_lua_setfield(L, -2, "attention_failures");
    p_lua_pushnumber(L, attention_inits);
    p_lua_setfield(L, -2, "attention_inits");
    p_lua_pushnumber(L, death_restored);
    p_lua_setfield(L, -2, "death_restored");
    p_lua_pushnumber(L, (double)death_calls);
    p_lua_setfield(L, -2, "death_calls");
    p_lua_pushnumber(L, (double)death_failures);
    p_lua_setfield(L, -2, "death_failures");
    p_lua_pushnumber(L, (double)brk_installed);
    p_lua_setfield(L, -2, "breakup_installed");
    p_lua_pushnumber(L, (double)brk_keyed);
    p_lua_setfield(L, -2, "breakup_keyed");
    p_lua_pushnumber(L, (double)brk_other);
    p_lua_setfield(L, -2, "breakup_other");
    p_lua_pushnumber(L, (double)brk_lost);
    p_lua_setfield(L, -2, "breakup_lost");
    p_lua_pushnumber(L, bullet_restored);
    p_lua_setfield(L, -2, "bullet_restored");
    p_lua_pushnumber(L, (double)bullet_calls);
    p_lua_setfield(L, -2, "bullet_calls");
    p_lua_pushnumber(L, (double)bullet_created);
    p_lua_setfield(L, -2, "bullet_created");
    p_lua_pushnumber(L, (double)bullet_failures);
    p_lua_setfield(L, -2, "bullet_failures");
    p_lua_pushnumber(L, (double)bullet_unknown);
    p_lua_setfield(L, -2, "bullet_unknown");
    p_lua_pushnumber(L, (double)bullet_outside);
    p_lua_setfield(L, -2, "bullet_outside");
    p_lua_pushnumber(L, (double)bullet_unsupported);
    p_lua_setfield(L, -2, "bullet_unsupported");
    p_lua_pushnumber(L, shape_restored);
    p_lua_setfield(L, -2, "shape_restored");
    p_lua_pushnumber(L, (double)shape_calls);
    p_lua_setfield(L, -2, "shape_calls");
    p_lua_pushnumber(L, (double)shape_failures);
    p_lua_setfield(L, -2, "shape_failures");
    p_lua_pushnumber(L, shape_inits);
    p_lua_setfield(L, -2, "shape_inits");
    char init_totals[4096];
    int init_n = 0;
    uint64_t extra_calls = 0, dock_calls = 0;
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        if (actor_is_ship(i + 1) || (shape_docking && actor_is_dock(i + 1))) {
            for (unsigned j = 0; j < (actor_is_dock(i + 1) ? SHAPE_RECORDS : 2u); j++) {
                if (j >= 2 && !shape_extra[i - 12][j - 2].record) {
                    continue;
                }
                init_n += snprintf(init_totals + init_n, sizeof(init_totals) - (size_t)init_n, "%s%u/%u/%llu",
                                   init_n ? "," : "", i + 1, j,
                                   (unsigned long long)shape_samples[i][j].init_total);
                if (j >= 2) {
                    extra_calls += shape_samples[i][j].total_calls;
                }
                if (actor_is_dock(i + 1)) {
                    dock_calls += shape_samples[i][j].total_calls;
                }
            }
        }
    }
    p_lua_pushlstring(L, init_totals, (size_t)init_n);
    p_lua_setfield(L, -2, "shape_init_totals");
    p_lua_pushnumber(L, shape_dock_registered);
    p_lua_setfield(L, -2, "shape_dock_registered");
    p_lua_pushnumber(L, shape_extra_registered);
    p_lua_setfield(L, -2, "shape_extra_registered");
    p_lua_pushnumber(L, shape_extra_replaced);
    p_lua_setfield(L, -2, "shape_extra_replaced");
    p_lua_pushnumber(L, (double)extra_calls);
    p_lua_setfield(L, -2, "shape_extra_calls");
    p_lua_pushnumber(L, (double)dock_calls);
    p_lua_setfield(L, -2, "shape_dock_calls");
    p_lua_pushnumber(L, (double)shape_forced_refreshes);
    p_lua_setfield(L, -2, "shape_forced_refreshes");
    /* Observation only: this thread's RNG word, not all of the engine's RNG state. */
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    if (slots && slots[0]) {
        uint64_t rng = *(uint64_t *)((unsigned char *)slots[0] + 0x318);
        char value[17];
        snprintf(value, sizeof(value), "%016llx", (unsigned long long)rng);
        p_lua_pushlstring(L, value, 16);
        p_lua_setfield(L, -2, "rng");
    }
    return 1;
}
#endif

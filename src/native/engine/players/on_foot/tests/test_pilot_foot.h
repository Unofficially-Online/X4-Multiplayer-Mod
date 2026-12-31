/* Slot 1 on foot (players/on_foot/pilot_foot.h, presentation/ui/replay/pilot_foot_guard.h) on the fake image region of the stock tests:
 * the verdicts and the record, the FIRST_PERSON edge (local input side, recorded, replayed through X4's callback with
 * this client's +0x9063 kept), mouselook split between the camera here and the walking handler in the replay, the pick's
 * click refused, the docked menu's GetUp claimed into the record (slot 1) or refused (slots 2..N), the walking pass
 * without a PlayerController, the flight check's grace, adoption when slot 1 sits down again, the receipt's walking bank,
 * the schedule's install/intact/uninstall and every fail-closed path with stop reason 185. */
/* The post tests' X4 player (pfoot_post_player_test). */
static const unsigned char *test_pfoot_post_player;
static const unsigned char *test_pfoot_post_player_fn(void) {
    return test_pfoot_post_player;
}
static unsigned char test_pfoot_on_original;
/* The context vector of a client with a loaded world: X4's GameClient::Init entry and the loaded player's FPC entry. */
static void *test_pfoot_vector[8];
static void test_pfoot_state(int id, unsigned char active) { /* d7d3b0: one bank byte per id */
    test_pstk_log('w', id, active, NULL);
    pnat_base[PFOOT_BANK + 0x40u + (unsigned)(id & 0xf)] = active;
}
static void test_pfoot_range(int id, float value) { /* d7d5c0 */
    test_pstk_log('y', id, value, NULL);
    memcpy(pnat_base + PFOOT_BANK + 4u * (unsigned)(id & 7), &value, 4);
}
static void **test_pfoot_no_ship(void *player, void **out) {
    (void)player;
    *out = NULL;
    return out;
} /* 55aeb0 off the seat */
static int test_pfoot_ship_docks(const unsigned char *ship) {
    (void)ship;
    return 1;
} /* X4's docking controller is on the ship */
static int test_pfoot_ship_free(const unsigned char *ship) {
    (void)ship;
    return 0;
}
static unsigned char *test_pfoot_around_ship;
static unsigned char *test_pfoot_around(const unsigned char *player) {
    (void)player;
    return test_pfoot_around_ship;
}
static unsigned char *test_pfoot_find_ship_obj;
static uint64_t test_pfoot_find_ship_id;
static void *test_pfoot_find_ship(void *map, uint64_t id, unsigned mode) {
    (void)map;
    (void)mode;
    return id && id == test_pfoot_find_ship_id ? test_pfoot_find_ship_obj : NULL;
}
static const unsigned char *test_pfoot_only_docked_ship;
static int test_pfoot_ship_docks_only(const unsigned char *ship) {
    return ship && ship == test_pfoot_only_docked_ship;
}
static unsigned char test_pfoot_is_container_yes(void *obj, int cls) {
    (void)obj;
    return (unsigned char)(cls == 0x6f);
}
static unsigned char test_pfoot_is_container_no(void *obj, int cls) {
    (void)obj;
    (void)cls;
    return 0;
}
static void test_pfoot_action(int id) {
    test_pstk_log('u', id, 0, NULL);
    pnat_base[PFOOT_BANK + 0x39] ^= 1;
} /* d7d690: FP_RUN toggles */
static void test_pfoot_camera(int id, float value) {
    test_pstk_log('c', id, value, NULL);
} /* 122d970: presentation */
/* d7d6c0 as X4 has it: the bank reset, the active flag, the player's flag, the input object's +0x9063. */
/* d81d20 as X4 has it: the FPC's contexts requested when asked and the FP share is zero, else withdrawn. */
static unsigned test_pfoot_fp_refreshes;
static unsigned test_pfoot_ui_calls[2];
static unsigned char *test_pfoot_ui_flag;
static unsigned test_pfoot_getup_calls[2];
static unsigned char test_pfoot_getup_node[0x30];
static void test_pfoot_getup_request(void) { /* 730f30's effect on the set: one node (0x47, requester 6) */
    unsigned char *set = pfoot_input() + PFOOT_CONTEXT_SET, *node = test_pfoot_getup_node;
    uint64_t one = 1;
    uint32_t value[2] = {PFOOT_GETUP_CONTEXT, 6u};
    ++test_pfoot_getup_calls[1];
    memset(node, 0, sizeof(test_pfoot_getup_node));
    memcpy(node, &set, 8);
    memcpy(node + PFOOT_CONTEXT_VALUE, value, 8);
    memcpy(set + 8, &node, 8);
    memcpy(set + 0x28, &one, 8);
}
static void test_pfoot_getup_withdraw(void *at, int context, int requester) {
    unsigned char *set = pfoot_input() + PFOOT_CONTEXT_SET;
    assert(at == pfoot_input() + 0x10 && context == (int)PFOOT_GETUP_CONTEXT && requester == 6);
    ++test_pfoot_getup_calls[0];
    memset(set, 0, 0x30);
}
static unsigned test_pfoot_undock_calls;
static void *test_pfoot_undock_player;
static unsigned char test_pfoot_undock_flag;
static void test_pfoot_undock_set(void *player, unsigned char withdraw) {
    ++test_pfoot_undock_calls;
    test_pfoot_undock_player = player;
    test_pfoot_undock_flag = withdraw;
}
static unsigned test_pfoot_mgr_calls;
static void test_pfoot_set_player(void *manager, void *player) {
    ++test_pfoot_mgr_calls;
    memcpy((unsigned char *)manager + PFOOT_UI_MANAGER_PLAYER, &player, 8);
}
static void *
        test_pfoot_canon_controller; /* what X4's lookup of its own player's PlayerController answers now (client 1's K1) */
static void *test_pfoot_controller_of(void *key) {
    (void)key;
    return test_pfoot_canon_controller;
}
static void test_pfoot_ui_off(void) {
    ++test_pfoot_ui_calls[0];
    *test_pfoot_ui_flag = 0;
}
static void test_pfoot_ui_on(void) {
    ++test_pfoot_ui_calls[1];
    *test_pfoot_ui_flag = 1;
}
static int test_pfoot_dialog(int *state, int *current) {
    *state = 5;
    *current = 1;
    return 1;
}
/* The conversation manager while somebody speaks. */
static int test_pfoot_speech(int *state, int *current) {
    *state = 4;
    *current = 1;
    return 1;
}
static void test_pfoot_fp_refresh(char present) {
    ++test_pfoot_fp_refreshes;
    uint32_t share = *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER);
    pnat_base[PFOOT_FP_REQUESTED] = (unsigned char)(present && !share);
}
static void test_pfoot_context_original(int context, unsigned char active) {
    test_pstk_log('F', context, active, NULL);
    if (context != (int)PFOOT_CONTEXT) {
        return;
    }
    memset(pnat_base + PFOOT_BANK, 0, PFOOT_BANK_SIZE);
    pnat_base[PFOOT_ACTIVE] = active;
    test_pnat_player[PFOOT_PLAYER_FLAG] = active;
    test_pnat_input[PFOOT_INPUT_FLAG] = active;
    test_pfoot_on_original = active;
}
static void test_pfoot_record(uint64_t tick) { /* capture this tick on slot 1's client and stage it */
    unsigned char rec[PSTK_BYTES_MAX];
    unsigned length = 0;
    const char *why = "";
    stats.issued = tick;
    assert(pstk_capture(tick, rec, &length, &why) && pstk_stage(1, rec, length, tick));
}
static int test_pfoot_pass(uint64_t tick, unsigned char *controller) {
    stats.issued = tick;
    return pnat_pass(tick, controller, test_pnat_refresh, (uint32_t *)(pnat_base + PNAT_COUNTER),
                     pnat_base + PNAT_CONTEXTS, pnat_base + PNAT_FLIGHT, pnat_authority_stock);
}
/* This client's own map is open, and another slot sits down in its scope: X4 asks for the flight contexts there, so an
 * on edge comes at the next input poll, outside every scope. It is not this client's: the pass withdraws the contexts
 * again and the off edge that answers is not recorded either. The closing map's on edge is its own, also when it comes
 * before that answer (then no edge comes, and the pass records it). MEASURED, under-map-02956a: player 1's flight control
 * went on under the open map as player 2 sat down, and a push on the stick turned the ship by 5.5 degrees. */
static void test_pfoot_seat_under_map(void) {
    const LONG64 ig = pfoot_k1_ignored, tn = pfoot_k1_turned, fx = pfoot_k1_fixed;
    const unsigned n = pstk_build.count;
    volatile uint32_t *const holds = (volatile uint32_t *)(pnat_base + PNAT_COUNTER);
    assert(!pfoot_k1_held && !*holds);
    *holds = 1;
    pstk_space(0);
    assert(pstk_build.count == n + 1 && !pstk_build.events[n].value); /* the map: its own */
    pstk_space(1);
    assert(pstk_build.count == n + 1 && pfoot_k1_held == -1 && pfoot_k1_ignored == ig + 1);
    pfoot_k1_reconcile();
    assert(pstk_build.count == n + 1 && pfoot_k1_held == -1 && pfoot_k1_turned == tn + 1 &&
           !*PNAT_U8(PNAT_CONTEXTS));
    pstk_space(0);
    assert(pstk_build.count == n + 1 && !pfoot_k1_held && pfoot_k1_ignored == ig + 2);
    *holds = 0;
    pstk_space(1);
    assert(pstk_build.count == n + 2 && pstk_build.events[n + 1].value == 1 && !pfoot_k1_held);
    *holds = 1;
    pstk_space(0);
    pstk_space(1);
    assert(pstk_build.count == n + 3 && pfoot_k1_held == -1);
    *holds = 0;
    pfoot_k1_reconcile();
    assert(pstk_build.count == n + 4 && pstk_build.events[n + 3].value == 1 && !pfoot_k1_held);
    memset(&pstk_build.events[n], 0, 4 * sizeof(pstk_build.events[0]));
    pstk_build.count = n;
    InterlockedExchange64(&pfoot_k1_ignored, ig);
    InterlockedExchange64(&pfoot_k1_turned, tn);
    InterlockedExchange64(&pfoot_k1_fixed, fx);
}
static void test_pilot_foot(void) {
    pstk_focus_forced = 1;
    unsigned char *saved_image_base = pnat_base;
    pnat_fns saved_fns = pnat_fn;
    pstk_fns saved_pstk = pstk_fn;
    uint64_t saved_issued = stats.issued;
    unsigned saved_slot = stats.slot;
    const void *saved_ptrs[PSTK_HANDLERS];
    memcpy(saved_ptrs, pstk_handler_ptrs, sizeof(saved_ptrs));
    const uiguard_entry *saved_tab = uiguard_tab;
    unsigned saved_count = uiguard_count;
    int saved_guard = uiguard_armed;
    unsigned saved_groups = uiguard_groups;
    unsigned char *region = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(region);
    pnat_base = region;
    pnat_fn = (pnat_fns){test_pnat_refresh,    test_pnat_controller_of,  test_pnat_option,
                         test_pnat_steer_mode, test_pnat_steer_direct,   test_pnat_steer_reset,
                         test_pnat_throttle,   test_pnat_match_reset,    test_pnat_state,
                         test_pnat_range,      test_pnat_space_original, test_pstk_cursor_original,
                         test_pnat_time};
    pstk_fn = (pstk_fns){test_pstk_handoff, test_pstk_release,   test_pstk_started,      test_pstk_stopped,
                         test_pstk_curve,   test_pstk_authority, test_pstk_aim_original, test_pstk_transform,
                         test_pstk_ship,    test_pstk_ray,       test_pstk_zone_of};
    {
        void *aim = (void *)test_pstk_aim_original;
        memcpy(region + PSTK_SHOOT_VTABLE + 8 * PSTK_AIM_SLOT, &aim, 8);
    }
    pview_fns saved_view = pview_fn;
    pview_fn = (pview_fns){test_pview_fov, test_pview_floating, test_pview_portable};
    for (unsigned i = 0; i < PVIEW_SITES; i++) {
        memcpy(region + pview_sites[i].rva, pview_sites[i].original, pview_sites[i].length);
    }
    test_pview_floating_value = 0;
    DWORD saved_ui_thread = ui_thread;
    ui_thread = GetCurrentThreadId();
    pstk_handler_ptrs[0] = (void *)test_pstk_action;
    pstk_handler_ptrs[1] = (void *)test_pstk_state;
    pstk_handler_ptrs[2] = (void *)test_pstk_range;
    pstk_handler_ptrs[3] = (void *)test_pstk_action;
    pstk_handler_ptrs[4] = (void *)test_pstk_state;
    unsigned char *input = test_pnat_input, *controller = test_pnat_controller, *map = input + 0x63e0,
                  *states = map + 0x40, *ranges = map + 0x80;
    memset(test_pnat_input, 0, sizeof(test_pnat_input));
    memset(test_pnat_universe, 0, sizeof(test_pnat_universe));
    memset(test_pnat_player, 0, sizeof(test_pnat_player));
    void *p = input;
    memcpy(region + PNAT_INPUT, &p, 8);
    p = test_pnat_universe;
    memcpy(region + PNAT_UNIVERSE, &p, 8);
    memcpy(region + PNAT_OPTIONS, &p, 8);
    p = test_pnat_player;
    memcpy(test_pnat_universe + 0x230, &p, 8);
    static unsigned char config[0x300];
    memset(config, 0, sizeof(config));
    p = config;
    memcpy(region + PNAT_CONFIG, &p, 8);
    test_pnat_vtable[49] = (void *)test_pnat_assist;
    p = test_pnat_vtable;
    memcpy(controller, &p, 8);
    p = test_pnat_ship;
    memcpy(controller + 0x28, &p, 8);
    test_pnat_ship[0xd1] = 1;
    test_pnat_cursor_vtable[1] = (void *)test_pnat_cursor_slot1;
    test_pnat_cursor_vtable[2] = (void *)test_pnat_cursor_slot2;
    p = test_pnat_cursor_vtable;
    memcpy(test_pnat_cursor_object, &p, 8);
    p = test_pnat_cursor_object;
    memcpy(input + 0x8fe0, &p, 8);
    /* The context vector: SPACE's d88710 and FIRST_PERSON's d7d6c0 twice (GameClient::Init's and the loaded player's
     * FirstPersonController's, d7c530: live w1foot stopped at take+1 when the install wanted exactly one). */
    memset(test_pfoot_vector, 0, sizeof(test_pfoot_vector));
    test_pfoot_vector[0] = (void *)test_pnat_handler_action;
    test_pfoot_vector[1] = region + PNAT_SPACE_RVA;
    test_pfoot_vector[2] = (void *)test_pnat_handler_state;
    test_pfoot_vector[3] = (void *)test_pfoot_context_original;
    test_pfoot_vector[4] = (void *)test_pfoot_context_original;
    p = test_pfoot_vector;
    memcpy(input + 0x10, &p, 8);
    p = test_pfoot_vector + 5;
    memcpy(input + 0x18, &p, 8);
    for (unsigned i = 0; i < 3; i++) {
        p = region + pnat_vf_originals[i];
        memcpy(region + PNAT_VTABLE + 8 * pnat_vf_slots[i], &p, 8);
    }
    for (unsigned i = 0; i < PNAT_PATCH_COUNT; i++) {
        test_pnat_bytes(pnat_patches[i].rva, pnat_patches[i].expected);
    }
    for (unsigned kind = 0; kind < 3; kind++) {
        pnat_node *h = (pnat_node *)(map + 0x40 * kind);
        memset(h, 0, 0x40);
        h->parent = h;
    }
    test_pnat_node_count = 0;
    /* The multimaps as 9ed1f0 and 71b6c0 leave them (one id each kind is enough), and the camera's mouselook handler. */
    for (int id = 0x1a; id <= 0x24; id++) {
        test_pnat_insert(states, id, (void *)test_pfoot_state);
    }
    test_pnat_insert(states, 0x57, (void *)test_pfoot_state);
    test_pnat_insert(states, 0x78, (void *)test_pstk_state);
    test_pnat_insert(ranges, 0xf, (void *)test_pfoot_range);
    test_pnat_insert(ranges, 0x10, (void *)test_pfoot_range);
    test_pnat_insert(ranges, 7, (void *)test_pfoot_range);
    test_pnat_insert(ranges, 7, (void *)test_pfoot_camera);
    test_pnat_insert(ranges, 8, (void *)test_pfoot_range);
    test_pnat_insert(ranges, 8, (void *)test_pfoot_camera);
    test_pnat_insert(map, 0xdc, (void *)test_pfoot_action);
    test_pnat_insert(map, 0x115, (void *)test_pstk_action);
    test_pnat_insert(states, 0x11, (void *)test_pstk_state);
    {
        void *camera = test_pview_camera;
        memset(test_pview_camera, 0, sizeof(test_pview_camera));
        memcpy(test_pnat_universe + 0x3d0, &camera, 8);
    }
    pfoot_context_original = test_pfoot_context_original;
    pfoot_handler_ptrs[0] = (void *)test_pfoot_state;
    pfoot_handler_ptrs[1] = (void *)test_pfoot_range;
    pfoot_handler_ptrs[2] = (void *)test_pfoot_action;
    uiguard_tab = uiguard_table;
    uiguard_count = UIGUARD_ENTRIES;
    uiguard_unclaim(NULL);
    /* Verdicts before the arming: X4's get up refused, walking local (as before this module). */
    assert(!pfoot_armed && pstk_verdict(PSTK_ACTION, 0x115) == PSTK_REFUSE &&
           pstk_verdict(PSTK_STATE, 0x1a) == PSTK_LOCAL && pstk_verdict(PSTK_RANGE, 7) == PSTK_LOCAL &&
           pstk_verdict(PSTK_STATE, 0x78) == PSTK_LOCAL);
    {
        pstk_record r, d;
        unsigned char b[PSTK_BYTES_MAX];
        memset(&r, 0, sizeof(r));
        r.count = 1;
        r.events[0] = (pstk_event){PSTK_SPACE, PFOOT_CONTEXT, 1};
        unsigned n = pstk_encode(&r, b);
        assert(!pstk_decode(b, n, &d));
    } /* no FIRST_PERSON edge without the module */
    /* Arming: after stock piloting only; the GetUp entry must exist and be free. */
    pilot_armed = 1;
    pilot_suppress = 1;
    pilot_source = PILOT_SOURCE_WIRE;
    pilot_slot_count = 2;
    pilot_delay = 3;
    pnat_armed = 0;
    pnat_mode = 0;
    stats.slot = 1;
    assert(!pfoot_arm_using() && !strcmp(pstk_arm_why, "foot_without_stock"));
    assert(pnat_arm_stock_using(1, 1));
    {
        unsigned index = UINT_MAX;
        for (unsigned i = 0; i < uiguard_count; i++) {
            if (!strcmp(uiguard_tab[i].name, "GetUp")) {
                index = i;
            }
        }
        assert(index != UINT_MAX && uiguard_tab[index].kind == UIGUARD_FFI &&
               uiguard_tab[index].group == UIGUARD_G_FLIGHT && !uiguard_tab[index].covered);
        assert(uiguard_claim(index, uimis_claim));
        assert(!pfoot_arm_using() && !strcmp(pstk_arm_why, "foot_claim_taken") && !pfoot_armed);
        uiguard_unclaim(uimis_claim);
        uiguard_count = index; /* a table without GetUp (the entries before it) */
        assert(!pfoot_arm_using() && !strcmp(pstk_arm_why, "foot_guard_entry"));
        uiguard_tab = uiguard_table;
        uiguard_count = UIGUARD_ENTRIES;
        pfoot_context_original = NULL;
        assert(!pfoot_arm_using() && !strcmp(pstk_arm_why, "foot_functions"));
        pfoot_context_original = test_pfoot_context_original;
        assert(pfoot_arm_using() && pfoot_armed && pfoot_getup_index == index && pfoot_claim_ready() &&
               pfoot_state == PFOOT_SEATED);
        assert(pfoot_arm_using());
    } /* identical rerun */
    /* Verdicts armed: slot 1's walking ids, GET_UP and mouselook are replay ids, the pick's click refused; slots 2..N refused. */
    for (int id = 0x1a; id <= 0x24; id++) {
        assert(pstk_verdict(PSTK_STATE, id) == PSTK_REPLAY &&
               pstk_verdict_slot(PSTK_STATE, id, 2) == PSTK_REFUSE);
    }
    assert(pstk_verdict(PSTK_STATE, 0x57) == PSTK_REPLAY && pstk_verdict(PSTK_ACTION, 0xdc) == PSTK_REPLAY &&
           pstk_verdict(PSTK_ACTION, 0x115) == PSTK_REPLAY);
    for (int id = 0xd; id <= 0x10; id++) {
        assert(pstk_verdict(PSTK_RANGE, id) == PSTK_REPLAY &&
               pstk_verdict_slot(PSTK_RANGE, id, 2) == PSTK_REFUSE);
    }
    assert(pstk_verdict(PSTK_RANGE, 7) == PSTK_REPLAY && pstk_verdict(PSTK_RANGE, 8) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_RANGE, 8, 2) == PSTK_REFUSE);
    assert(pstk_verdict(PSTK_STATE, 0x78) == PSTK_REFUSE &&
           pstk_verdict_slot(PSTK_ACTION, 0x115, 2) == PSTK_REFUSE);
    assert(pstk_verdict(PSTK_STATE, 0x11) == PSTK_REPLAY &&
           pstk_verdict_slot(PSTK_STATE, 0x11, 2) == PSTK_REPLAY && /* flight unchanged */
           pstk_verdict(PSTK_STATE, 0x17) == PSTK_LOCAL &&
           pstk_verdict(PSTK_RANGE, 9) == PSTK_LOCAL); /* the interact menu: UI */
    {
        pstk_record r, d;
        unsigned char b[PSTK_BYTES_MAX];
        memset(&r, 0, sizeof(r));
        r.count = 2;
        r.events[0] = (pstk_event){PSTK_SPACE, PFOOT_CONTEXT, 1};
        r.events[1] = (pstk_event){PSTK_STATE, 0x1a, 1};
        unsigned n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d) && pstk_slot_record_ok(&d, 1) && !pstk_slot_record_ok(&d, 2));
        r.events[0] = (pstk_event){PSTK_SPACE, 0xe, 1};
        n = pstk_encode(&r, b);
        assert(!pstk_decode(b, n, &d)); /* another context */
        r.count = 1;
        r.events[0] = (pstk_event){PSTK_SPACE, 8, 1};
        n = pstk_encode(&r, b);
        assert(pstk_decode(b, n, &d) && pstk_slot_record_ok(&d, 2));
    }
    /* Schedule: start 10 (take 7, live 8), stop 60, delay 3. The swap needs the guard (the docked menu's GetUp). */
    pilot_start = 10;
    pilot_stop = 60;
    pilot_controls_owned = 0;
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pilot_failures = 0;
    pnat_installed = 0;
    pnat_restored = 1;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].player = 1;
    *(uint32_t *)(region + PNAT_COUNTER) = 0;
    region[PNAT_CONTEXTS] = 1;
    region[PNAT_FLIGHT] = 0;
    uiguard_armed = 1;
    uiguard_groups = UIGUARD_ALL_GROUPS;
    /* Armed, before the window, controls parked at take: nothing of this module runs, no stop (w1foot: 185 at tick 37). */
    assert(test_pfoot_pass(5, controller) && test_pfoot_pass(6, controller) && !pfoot_installed &&
           !pnat_failed && !pfoot_failed);
    assert(test_pfoot_pass(7, controller) && !strcmp(pnat_stage, "parked") && !pfoot_installed &&
           test_pfoot_vector[3] == (void *)test_pfoot_context_original);
    {
        char why[768];
        assert(pilot_why_text(why, sizeof(why)) && strstr(why, "reason=91 ") &&
               strstr(why, " native=parked ") && strstr(why, " foot_why=- "));
    }
    /* take+1: both of X4's entries are this module's now. */
    assert(test_pfoot_pass(8, controller) && pnat_is_live() && pfoot_installed && !pfoot_restored &&
           pfoot_entries == 2 && !pfoot_entries_late && test_pfoot_vector[3] == (void *)pfoot_context &&
           test_pfoot_vector[4] == (void *)pfoot_context && test_pfoot_vector[1] == (void *)pnat_space &&
           !strcmp(pfoot_stage, "live") && pfoot_local_fp == 0);
    /* Capture on slot 1's client (tick 8): X4's FIRST_PERSON edge here runs the input side only and is recorded; walking
     * ids are recorded (nothing runs here), mouselook runs the camera here and is recorded, the pick's click is refused. */
    stats.issued = 8;
    test_pstk_call_count = 0;
    input[PFOOT_INPUT_FLAG] = 0;
    pfoot_context(8, 1);
    assert(!test_pstk_call_count && !pstk_build.count); /* SPACE is d88710's */
    pfoot_context((int)PFOOT_CONTEXT, 1);
    pfoot_context((int)PFOOT_CONTEXT, 1); /* X4 calls both entries: one edge */
    assert(!test_pstk_count('F') && input[PFOOT_INPUT_FLAG] == 1 && pfoot_local_fp == 1 &&
           pstk_build.count == 1 && pfoot_edges_local == 1 && pfoot_edges_recorded == 1);
    pnat_dispatch_state(map, 0x1a, 1);
    pnat_dispatch_range(map, 0xf, 0.75f);
    pnat_dispatch_action(map, 0xdc);
    assert(!test_pstk_call_count && pstk_build.count == 4);
    pnat_dispatch_range(map, 7, 0.5f);
    assert(test_pstk_count('c') == 1 && !test_pstk_count('y') && pstk_build.count == 5 &&
           pfoot_split_local == 1 && pfoot_split_recorded == 1);
    {
        LONG64 refused = pnat_refused;
        pnat_dispatch_state(map, 0x78, 1);
        assert(pnat_refused == refused + 1 && pfoot_refused_pick == 1 && !test_pstk_count('s'));
    }
    /* The docked menu's GetUp in a local phase: the GET_UP key in the record, the menu gets true; X4's GetUp does not run. */
    {
        uint64_t ret = 7;
        assert(pfoot_claim_decide(pfoot_getup_index, NULL, &ret) == 1 && ret == 1 && pstk_build.count == 6 &&
               pfoot_getups_claimed == 1);
        ret = 7;
        assert(!pfoot_claim_decide(pfoot_getup_index + 1, NULL, &ret) && !ret);
    } /* not its entry */
    /* On foot there is nothing to get up from: refused. In a chair that is no post (X4's player holds a
     * control position, the state says walking) the menu's Get Up is slot 1's key as in every other seat. */
    {
        static unsigned char chair[0x6c00];
        unsigned char *const p1_was = pslot_p1;
        const unsigned state_was = pfoot_state;
        const LONG64 refused = pfoot_getups_refused;
        const int none = -7, desk = 5;
        int none_was = 0;
        uint64_t ret = 7;
        memcpy(&none_was, pnat_base + PFOOT_POSITION_NONE, 4);
        memcpy(pnat_base + PFOOT_POSITION_NONE, &none, 4);
        memcpy(chair + PFOOT_POSITION, &none, 4);
        pslot_p1 = chair;
        pfoot_state = PFOOT_WALKING;
        (void)pfoot_claim_decide(pfoot_getup_index, NULL, &ret);
        assert(!ret && pstk_build.count == 6 && pfoot_getups_refused == refused + 1 &&
               pfoot_getups_claimed == 1);
        memcpy(chair + PFOOT_POSITION, &desk, 4);
        ret = 7;
        assert(pfoot_claim_decide(pfoot_getup_index, NULL, &ret) == 1 && ret == 1 && pstk_build.count == 7 &&
               pfoot_getups_claimed == 2 && pfoot_getups_refused == refused + 1);
        pstk_build.count = 6; /* this tick's record as it was */
        pfoot_getups_claimed = 1;
        pfoot_getups_refused = refused;
        pfoot_state = state_was;
        pslot_p1 = p1_was;
        memcpy(pnat_base + PFOOT_POSITION_NONE, &none_was, 4);
    }
    {
        unsigned char rec[PSTK_BYTES_MAX];
        unsigned length = 0;
        const char *why = "";
        pstk_record r;
        assert(pstk_capture(8, rec, &length, &why) && pstk_decode(rec, length, &r) && r.count == 6);
        assert(r.events[0].kind == PSTK_SPACE && r.events[0].id == PFOOT_CONTEXT && r.events[0].value == 1 &&
               r.events[1].id == 0x1a && r.events[2].kind == PSTK_RANGE && r.events[3].id == 0xdc &&
               r.events[4].kind == PSTK_RANGE && r.events[4].id == 7 && r.events[5].kind == PSTK_ACTION &&
               r.events[5].id == 0x115);
        assert(pstk_stage(1, rec, length, 8));
    }
    for (uint64_t t = 9; t <= 12; t++) {
        test_pfoot_record(t);
    }
    {
        static unsigned char universe[HOWN_UNIVERSE_PLAYER + sizeof(void *)], player[16];
        unsigned char *at = universe, *const one = player;
        unsigned char *const volatile *const was_universe = hown_universe;
        const DWORD was_thread = ui_thread;
        const unsigned was_own = hown_own_test;
        void *const was_judge_owner = hown_judge.own, *const was_blur_owner = hown_blur.own;
        const int was_installed = hown_installed, was_judge = hown_judge_installed,
                  was_blur = hown_blur_installed, was_mode = hown_mode;
        memcpy(universe + HOWN_UNIVERSE_PLAYER, &one, sizeof(one));
        hown_universe = (unsigned char *const volatile *)&at;
        ui_thread = GetCurrentThreadId();
        hown_installed = 1;
        hown_judge_installed = 1;
        hown_blur_installed = 1;
        hown_mode = HOWN_ON;
        hown_own_test = 1;
        hown_judge.own = hown_blur.own = NULL;
        assert(test_pfoot_pass(9, controller) && hown_judge.own == (void *)player &&
               hown_blur.own == (void *)player);
        hown_installed = 0;
        hown_judge.own = hown_blur.own = NULL; /* the module off: the pass leaves the cell alone */
        assert(test_pfoot_pass(10, controller) && !hown_judge.own && !hown_blur.own);
        hown_installed = was_installed;
        hown_judge_installed = was_judge;
        hown_blur_installed = was_blur;
        hown_mode = was_mode;
        hown_judge.own = was_judge_owner;
        hown_blur.own = was_blur_owner;
        hown_own_test = was_own;
        hown_universe = was_universe;
        ui_thread = was_thread;
    }
    /* Tick 11: every client runs X4's FIRST_PERSON callback (this client's +0x9063 kept), the walking handlers, the walking
     * handler alone for mouselook, and GET_UP through the player's handler. */
    input[PFOOT_INPUT_FLAG] = 0;
    test_pstk_call_count = 0;
    pnat_base[PFOOT_BANK + 0x2a] = 0x33;
    assert(test_pfoot_pass(11, controller));
    assert(test_pstk_calls[0].what == 'F' && test_pstk_calls[0].id == (int)PFOOT_CONTEXT &&
           test_pfoot_on_original == 1 && !input[PFOOT_INPUT_FLAG] &&
           test_pnat_player[PFOOT_PLAYER_FLAG] == 1 && region[PFOOT_ACTIVE] == 1 && pfoot_on &&
           pfoot_edges_replayed == 1 && !pnat_base[PFOOT_BANK + 0x2a]);
    assert(test_pstk_calls[1].what == 'w' && test_pstk_calls[1].id == 0x1a &&
           test_pstk_calls[2].what == 'y' && test_pstk_calls[2].id == 0xf && test_pstk_calls[3].what == 'u' &&
           test_pstk_calls[4].what == 'y' && test_pstk_calls[4].id == 7 && test_pstk_calls[5].what == 'a' &&
           test_pstk_calls[5].id == 0x115 && test_pstk_call_count == 6 && !test_pstk_count('c'));
    assert(pfoot_state == PFOOT_LEAVING && pfoot_walking() && pfoot_getups_replayed == 1 &&
           pfoot_split_replayed == 1);
    char text[1024];
    {
        assert(pstk_frame_text(text, sizeof(text)));
        char *w = strstr(text, "|W1.1:");
        assert(w && strlen(w) == 6 + 16 && strcmp(w + 6, "0000000000000000"));
        uint64_t h = pfoot_bank_hash();
        pnat_base[PFOOT_BANK + 0x4b] ^= 1;
        assert(pfoot_bank_hash() != h);
        pnat_base[PFOOT_BANK + 0x4b] ^= 1;
        pnat_base[PFOOT_COUNTER] ^= 1;
        assert(pfoot_bank_hash() == h);
        pnat_base[PFOOT_COUNTER] ^= 1; /* the counter is not hashed */
        /* a negative zero in a look value is a zero (a menu on slot 1's own client); any other value of it is hashed */
        {
            const uint32_t negative = 0x80000000u, was_yaw = *(uint32_t *)(pnat_base + 0x38f4e48u),
                           was_pitch = *(uint32_t *)(pnat_base + 0x38f4e54u);
            *(uint32_t *)(pnat_base + 0x38f4e48u) = 0;
            *(uint32_t *)(pnat_base + 0x38f4e54u) = 0;
            const uint64_t zero = pfoot_bank_hash();
            *(uint32_t *)(pnat_base + 0x38f4e54u) = negative;
            assert(pfoot_bank_hash() == zero);
            *(uint32_t *)(pnat_base + 0x38f4e48u) = negative;
            assert(pfoot_bank_hash() == zero);
            *(uint32_t *)(pnat_base + 0x38f4e54u) = negative | 1u;
            assert(pfoot_bank_hash() != zero);
            *(uint32_t *)(pnat_base + 0x38f4e48u) = was_yaw;
            *(uint32_t *)(pnat_base + 0x38f4e54u) = was_pitch;
        }
        test_pnat_player[PFOOT_PLAYER_FLAG] ^= 1;
        assert(pfoot_bank_hash() != h);
        test_pnat_player[PFOOT_PLAYER_FLAG] ^= 1;
    }
    /* Tick 12: X4 took the player out of the seat: no PlayerController, walking. Flight control may still be the
     * seated state until the replayed SPACE edge: tolerated for PFOOT_GRACE ticks, then it must match. */
    region[PNAT_FLIGHT] = 1;
    assert(test_pfoot_pass(12, NULL) && pfoot_state == PFOOT_WALKING && pfoot_walking() &&
           pfoot_walk_passes == 1 && !strcmp(pfoot_stage, "walking"));
    assert(!pnat_controller); /* X4 deleted the seat's controller with the stand-up: not held past this pass (live footlook4) */
    region[PNAT_FLIGHT] = 0;
    /* Off the seat the player has no ship to aim from: a PlayerShootController's aim is X4's own (counted), not a stop. */
    {
        pstk_ship_fn ship = pstk_fn.ship;
        pstk_fn.ship = test_pfoot_no_ship;
        float out[4];
        unsigned calls = test_pstk_aim_calls;
        assert(test_pstk_weapon_aim(region, out) == 1 && test_pstk_aim_calls == calls + 1 &&
               pfoot_aim_off_seat == 1 && !pnat_fail_stage);
        pstk_fn.ship = ship;
    }
    for (uint64_t t = 13; t <= 40; t++) {
        test_pfoot_record(t - 3 + 3);
    }
    for (uint64_t t = 13; t <= 36; t++) {
        assert(test_pfoot_pass(t, NULL));
    }
    assert(pfoot_walk_passes == 25 && pnat_is_live());
    region[PNAT_FLIGHT] = 1;
    assert(test_pfoot_pass(37, NULL) == 0 && !strcmp(pnat_stage, "foot_flight_drift") && pfoot_failed &&
           pilot_stop_reason() == PFOOT_STOP_REASON);
    region[PNAT_FLIGHT] = 0;
    pnat_failed = 0;
    pfoot_failed = 0;
    pnat_fail_stage = NULL;
    /* A PlayerController again on slot 1's ship: sat down, adopted (seated checks from then on); on another ship: stop. */
    {
        static __attribute__((aligned(16))) unsigned char other[0x100], other_ship[0x100];
        void *q = test_pnat_ship;
        memcpy(other, controller, 0x30);
        memcpy(other + 0x28, &q, 8);
        assert(test_pfoot_pass(37, other) && pfoot_state == PFOOT_SEATED && pfoot_adopted == 1 &&
               pnat_controller == other);
        pnat_controller = controller;
        pfoot_state = PFOOT_WALKING;
        q = other_ship;
        memcpy(other + 0x28, &q, 8);
        assert(!test_pfoot_pass(38, other) && !strcmp(pnat_stage, "foot_controller") &&
               pilot_stop_reason() == PFOOT_STOP_REASON);
        pnat_failed = 0;
        pfoot_failed = 0;
        pnat_fail_stage = NULL;
        pfoot_state = PFOOT_WALKING;
    }
    /* A GET_UP that X4 did not take (the player stays seated): leaving ends after PFOOT_LEAVE_TICKS. */
    {
        pfoot_state = PFOOT_LEAVING;
        pfoot_leave_tick = 1;
        LONG64 kept = pfoot_kept_seated;
        assert(pfoot_check(10, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
               pfoot_state == PFOOT_LEAVING);
        assert(pfoot_check(1 + PFOOT_LEAVE_TICKS + 1, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
               pfoot_state == PFOOT_SEATED && pfoot_kept_seated == kept + 1);
        pfoot_state = PFOOT_LEAVING;
        unsigned char *was = pnat_controller;
        assert(pfoot_check(5, test_pnat_ship, &pnat_controller, pnat_ship, 0, 0) < 0 &&
               !strcmp(pfoot_why, "foot_controller") && pnat_controller == was);
        pfoot_failed = 0;
        pfoot_state = PFOOT_WALKING;
        pfoot_stage = "walking";
    }
    /* Docked (16 Nov): X4 takes a docking ship's PlayerController for its docking controller. Seated with the controller
     * the pass held, then none: docked when the ship's movement controller is X4's docking one, in its seat; anything
     * else is no state of this module (the caller's stock_controller_changed). From docked: the pass of a walker, the
     * get-up's replay leaves, a PlayerController on the ship again (the undocking's end) is adopted. */
    {
        const int state = pfoot_state;
        unsigned char *held = pnat_controller;
        const LONG64 docks = pfoot_docks, adopted = pfoot_adopted;
        const uint64_t transition = pfoot_transition_tick;
        const char *stage = pfoot_stage;
        const LONG64 getups = pfoot_getups_replayed, walks = pfoot_walk_passes;
        const uint64_t leave = pfoot_leave_tick;
        pfoot_state = PFOOT_SEATED;
        pnat_controller = controller;
        pfoot_ship_docks_test = test_pfoot_ship_free;
        assert(pfoot_check(50, NULL, &pnat_controller, pnat_ship, 0, 0) == 0 && pfoot_state == PFOOT_SEATED &&
               pnat_controller == controller && pfoot_docks == docks);
        pfoot_ship_docks_test = test_pfoot_ship_docks;
        assert(pfoot_check(50, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
               pfoot_state == PFOOT_SEATED); /* still held: seated */
        assert(pfoot_check(51, NULL, &pnat_controller, pnat_ship, 1, 0) == 1 && pfoot_state == PFOOT_DOCKED &&
               !pnat_controller && pfoot_docks == docks + 1 && pfoot_walking() &&
               !strcmp(pfoot_stage, "docked") && pfoot_transition_tick == 51);
        assert(pfoot_check(51 + PFOOT_GRACE, NULL, &pnat_controller, pnat_ship, 1, 0) ==
               1); /* the SPACE edge's grace */
        assert(pfoot_check(52 + PFOOT_GRACE, NULL, &pnat_controller, pnat_ship, 1, 0) < 0 &&
               !strcmp(pfoot_why, "foot_flight_drift"));
        pfoot_failed = 0;
        pfoot_why = "-";
        assert(pfoot_check(52 + PFOOT_GRACE, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
               pfoot_state == PFOOT_DOCKED);
#ifndef X4MP_RUST_PILOT_FOOT /* Rust: bank_compute.rs */
        {
            /* THE FAULT: player 1 takes off alone, the others hear of it some steps later, and the check parted in between */
            char docked[64], alone[64], seated[64];
            pfoot_frame_of(0);
            assert(pfoot_frame_text(docked, sizeof(docked)) && !strncmp(docked, "|W3.", 4));
            pfoot_frame_of(1);
            assert(pfoot_frame_text(alone, sizeof(alone)));
            pfoot_state = PFOOT_SEATED;
            pfoot_frame_of(1);
            assert(pfoot_frame_text(seated, sizeof(seated)) && !strcmp(alone, seated) && strcmp(docked, seated));
            pfoot_state = PFOOT_WALKING;
            pfoot_frame_of(1);
            assert(pfoot_frame_text(alone, sizeof(alone)) && !strncmp(alone, "|W2.", 4)); /* who walks is told */
            pfoot_state = PFOOT_DOCKED;
        }
#endif
        pfoot_note_replay(0u, PFOOT_GET_UP, 60);
        assert(pfoot_state == PFOOT_LEAVING && pfoot_leave_tick == 60); /* the get-up from a docked seat */
        assert(pfoot_check(61, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 && pfoot_state == PFOOT_WALKING);
        pfoot_state = PFOOT_DOCKED;
        assert(pfoot_check(70, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
               pfoot_state == PFOOT_SEATED && pnat_controller == controller &&
               pfoot_adopted == adopted + 1); /* undocked: its controller again */
        pfoot_ship_docks_test = NULL;
        pfoot_state = state;
        pnat_controller = held;
        pfoot_transition_tick = transition;
        pfoot_stage = stage;
        pfoot_failed = 0;
        pfoot_why = "-";
        pfoot_getups_replayed = getups;
        pfoot_walk_passes = walks;
        pfoot_adopted = adopted;
        pfoot_leave_tick = leave;
    }
    /* A secondary post (PFOOT_POST; 5 Dec, a save made at a yacht's gunner post): the start at take+1 with no PlayerController
     * and X4's player at a post of the stock slot's ship, refused with a PlayerController, at the pilot position, standing,
     * or aboard another ship; the walking pass at the post (flight control the replayed state); the docked menu's Get Up
     * leaves and walks; a walking player X4 seats at a post is at the post; one X4 stands up walks; the pilot seat taken (a
     * PlayerController on slot 1's ship) is adopted. */
    {
        static unsigned char player[0x6c00], cockpit[0x100], other[0x100];
        const int state = pfoot_state;
        unsigned char *held = pnat_controller;
        const uint64_t transition = pfoot_transition_tick, leave = pfoot_leave_tick;
        const char *stage = pfoot_stage;
        const LONG64 posts = pfoot_posts, leaves = pfoot_post_leaves, adopted = pfoot_adopted,
                     getups = pfoot_getups_replayed, walks = pfoot_walk_passes;
        int pilot_was = 0, none_was = 0;
        memcpy(&pilot_was, pnat_base + PFOOT_PILOT_POSITION, 4);
        memcpy(&none_was, pnat_base + PFOOT_POSITION_NONE, 4);
        memset(player, 0, sizeof(player));
        memset(cockpit, 0, sizeof(cockpit));
        memset(other, 0, sizeof(other));
        const int pilot = 313, none = -7, gunner = 249;
        memcpy(pnat_base + PFOOT_PILOT_POSITION, &pilot, 4);
        memcpy(pnat_base + PFOOT_POSITION_NONE, &none, 4);
        unsigned char *up = cockpit;
        memcpy(player + 0x70, &up, 8);
        up = pnat_ship;
        memcpy(cockpit + 0x70, &up, 8);
        memcpy(player + PFOOT_POSITION, &gunner, 4);
        test_pfoot_post_player = player;
        pfoot_post_player_test = test_pfoot_post_player_fn;
        pfoot_state = PFOOT_SEATED;
        pnat_controller = NULL;
        assert(!pfoot_post_start(36, controller, pnat_ship) &&
               pfoot_state == PFOOT_SEATED); /* X4's PlayerController: no post */
        memcpy(player + PFOOT_POSITION, &pilot, 4);
        assert(!pfoot_post_start(36, NULL, pnat_ship) && pfoot_state == PFOOT_SEATED);
        memcpy(player + PFOOT_POSITION, &none, 4);
        assert(!pfoot_post_start(36, NULL, pnat_ship) && pfoot_state == PFOOT_SEATED);
        memcpy(player + PFOOT_POSITION, &gunner, 4);
        assert(!pfoot_post_start(36, NULL, other) && pfoot_state == PFOOT_SEATED);
        assert(pfoot_post_start(37, NULL, pnat_ship) && pfoot_state == PFOOT_POST &&
               pfoot_posts == posts + 1 && pfoot_walking() && pfoot_seated_off_controls() &&
               !strcmp(pfoot_stage, "post") && pfoot_transition_tick == 37);
        assert(pfoot_check(38, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 && pfoot_state == PFOOT_POST &&
               !strcmp(pfoot_stage, "post") && !pnat_controller);
        assert(pfoot_check(38 + PFOOT_GRACE, NULL, &pnat_controller, pnat_ship, 1, 0) < 0 &&
               !strcmp(pfoot_why, "foot_flight_drift"));
        pfoot_failed = 0;
        pfoot_why = "-";
        pfoot_note_replay(0u, PFOOT_GET_UP, 60);
        assert(pfoot_state == PFOOT_LEAVING && pfoot_leave_tick == 60 && pfoot_post_leaves == leaves + 1);
        memcpy(player + PFOOT_POSITION, &none, 4);
        assert(pfoot_check(61, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
               pfoot_state == PFOOT_WALKING && !strcmp(pfoot_stage, "walking"));
        memcpy(player + PFOOT_POSITION, &gunner, 4);
        assert(pfoot_check(70, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 && pfoot_state == PFOOT_POST &&
               pfoot_posts == posts + 2 && pfoot_transition_tick == 70);
        memcpy(player + PFOOT_POSITION, &none, 4);
        assert(pfoot_check(80, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
               pfoot_state == PFOOT_WALKING && pfoot_post_leaves == leaves + 2);
        unsigned char *ship_was = NULL;
        memcpy(&ship_was, cockpit + 0x70, 8);
        up = other;
        memcpy(cockpit + 0x70, &up, 8);
        memcpy(player + PFOOT_POSITION, &gunner, 4); /* a post of another ship: still walking */
        assert(pfoot_check(85, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 && pfoot_state == PFOOT_WALKING);
        /* ...but it sits, and can get up: the get-up key's replay leaves it walking until X4 has stood it up,
         * with the grace of every other stand-up. Up again, or with X4's player not known, it is in no
         * chair. */
        {
            unsigned char *const p1_was = pslot_p1;
            const LONG64 left = pfoot_chair_leaves;
            pslot_p1 = NULL;
            assert(!pfoot_in_chair() && !pfoot_sits());
            pslot_p1 = player;
            assert(pfoot_in_chair() && pfoot_sits() && pfoot_walking() && !pfoot_seated_off_controls());
            pfoot_note_replay(0u, PFOOT_GET_UP, 200);
            assert(pfoot_state == PFOOT_WALKING && pfoot_chair_leaves == left + 1 &&
                   pfoot_transition_tick == 200 && pfoot_post_leaves == leaves + 2);
            assert(pfoot_check(201, NULL, &pnat_controller, pnat_ship, 1, 0) == 1 && !pfoot_failed);
            memcpy(player + PFOOT_POSITION, &none, 4);
            assert(!pfoot_in_chair() && !pfoot_sits());
            pfoot_note_replay(0u, PFOOT_GET_UP, 210); /* on foot: nothing */
            assert(pfoot_state == PFOOT_WALKING && pfoot_chair_leaves == left + 1 &&
                   pfoot_transition_tick == 200);
            {
                char out[4096];
                assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " chair_leaves="));
            }
            memcpy(player + PFOOT_POSITION, &gunner, 4);
            pfoot_state = PFOOT_LEAVING;
            assert(!pfoot_in_chair() && !pfoot_sits());
            pfoot_state = PFOOT_WALKING;
            pfoot_getups_replayed -= 2;
            pfoot_chair_leaves = left;
            pfoot_transition_tick = 80;
            pslot_p1 = p1_was;
        }
        /* ...unless that ship is another player's (slots 3 and 8 fly it): at a post there too, slot 1's ship kept; a
         * dead slot's ship is none */
        for (unsigned k = 3; k <= 8; k += 5) {
            const pilot_slot was = pilot_slots[k - 1];
            const unsigned count = pilot_slot_count;
            const LONG64 other_posts = pfoot_posts_other, p0 = pfoot_posts;
            unsigned char *const ship1 = pnat_ship;
            pilot_slot_count = 8;
            pilot_slots[k - 1].resolved = 1;
            pilot_slots[k - 1].object = other;
            pilot_slots[k - 1].dead = 1;
            assert(pfoot_check(86, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING);
            pilot_slots[k - 1].dead = 0;
            assert(pfoot_check(87, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_POST && pfoot_posts == p0 + 1 &&
                   pfoot_posts_other == other_posts + 1 && pnat_ship == ship1 && !pnat_controller);
            memcpy(player + PFOOT_POSITION, &none, 4); /* stood up there: walks */
            assert(pfoot_check(88, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING);
            memcpy(player + PFOOT_POSITION, &gunner, 4);
            pilot_slots[k - 1] = was;
            pilot_slot_count = count;
            pfoot_posts_other = other_posts;
            pfoot_posts = p0;
            pfoot_post_leaves = leaves + 2;
            /* A save made there starts there; one made at a post of a ship no player flies (or a dead slot's) starts
             * walking, as it is taken while playing. A pilot's position in that ship without a controller is a script's
             * move into one of its rooms, saved there; with a controller somebody is at a helm: no such start. */
            for (unsigned flown = 0; flown < 2; flown++) {
                const LONG64 w0 = pfoot_walking_starts;
                pilot_slot_count = 8;
                pilot_slots[k - 1].resolved = 1;
                pilot_slots[k - 1].object = other;
                pilot_slots[k - 1].dead = !flown;
                pfoot_state = PFOOT_SEATED;
                assert(pfoot_post_start(86, NULL, pnat_ship) == (int)flown &&
                       pfoot_walking_start(86, NULL, pnat_ship) == (int)!flown &&
                       pfoot_state == (flown ? PFOOT_POST : PFOOT_WALKING) &&
                       pfoot_posts_other == other_posts + flown && pfoot_walking_starts == w0 + !flown);
                memcpy(player + PFOOT_POSITION, &pilot, 4);
                {
                    const LONG64 moved = pfoot_moved_outs;
                    pfoot_state = PFOOT_SEATED;
                    assert(!pfoot_script_seat && !pfoot_post_start(86, NULL, pnat_ship) &&
                           !pfoot_walking_start(86, controller, pnat_ship) && pfoot_state == PFOOT_SEATED);
                    assert(pfoot_walking_start(86, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_DOCKED &&
                           pfoot_script_seat && pfoot_moved_outs == moved + 1 && pfoot_walking_starts == w0 + !flown);
                    pfoot_script_seat = 0;
                    pfoot_moved_outs = moved;
                }
                memcpy(player + PFOOT_POSITION, &gunner, 4);
                pilot_slots[k - 1] = was;
                pilot_slot_count = count;
                pfoot_walking_starts = w0;
                pfoot_posts_other = other_posts;
                pfoot_posts = p0;
            }
            pfoot_state = PFOOT_WALKING;
            pfoot_transition_tick = 80;
        }
        memcpy(cockpit + 0x70, &ship_was, 8);
        assert(pfoot_check(90, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 && pfoot_state == PFOOT_POST);
        assert(pfoot_check(100, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
               pfoot_state == PFOOT_SEATED && pnat_controller == controller && pfoot_adopted == adopted + 1);
        /* The ship they sit in is sold (26 Dec: both games stopped with 155 in the step of the sale): X4 takes its player's
         * PlayerController and stands them up inside that ship, without a GET_UP. Walking from here. In the pilot's seat
         * of that ship without a controller is no such thing: the caller's stop as before. */
        {
            unsigned char *(*const around_was)(const unsigned char *) = pveh_around_test;
            unsigned char *const around_ship_was = test_pfoot_around_ship;
            const LONG64 outs = pfoot_put_outs, adopted_was = pfoot_adopted;
            pveh_around_test = test_pfoot_around;
            test_pfoot_around_ship = pnat_ship;
            pfoot_ship_docks_test = test_pfoot_ship_free;
            memcpy(player + PFOOT_POSITION, &pilot, 4);
            assert(pfoot_check(101, NULL, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                   pfoot_state == PFOOT_SEATED && pnat_controller == controller);
            memcpy(player + PFOOT_POSITION, &none, 4);
            assert(pfoot_check(102, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                   pfoot_state == PFOOT_SEATED); /* still flies it */
            assert(pfoot_check(103, NULL, &pnat_controller, pnat_ship, 1, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && !pnat_controller && pfoot_put_outs == outs + 1 &&
                   pfoot_walking() && pfoot_transition_tick == 103 && !strcmp(pfoot_stage, "walking"));
            assert(pfoot_check(103 + PFOOT_GRACE, NULL, &pnat_controller, pnat_ship, 1, 0) == 1);
            assert(pfoot_check(104 + PFOOT_GRACE, NULL, &pnat_controller, pnat_ship, 1, 0) < 0 &&
                   !strcmp(pfoot_why, "foot_flight_drift"));
            pfoot_failed = 0;
            pfoot_why = "-";
            assert(pfoot_check(105 + PFOOT_GRACE, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                   pfoot_state == PFOOT_SEATED && pnat_controller == controller); /* sat down again */
            pfoot_ship_docks_test = NULL;
            pveh_around_test = around_was;
            test_pfoot_around_ship = around_ship_was;
            pfoot_put_outs = outs;
            pfoot_adopted = adopted_was;
        }
        /* A story puts its player from the pilot's seat into another ship's room (26 Dec: both games stopped with 155 two
         * seconds into the Oberth's second chapter). X4 stands nobody up on that way: the position still says pilot. */
        {
            unsigned char *(*const around_was)(const unsigned char *) = pveh_around_test;
            unsigned char *const around_ship_was = test_pfoot_around_ship;
            const LONG64 moved = pfoot_moved_outs, outs = pfoot_put_outs, adopted_was = pfoot_adopted,
                         docks_was = pfoot_docks;
            unsigned char *nowhere = NULL, *room = NULL;
            memcpy(&room, player + 0x70, 8);
            pveh_around_test = test_pfoot_around;
            pfoot_ship_docks_test = test_pfoot_ship_free;
            pfoot_state = PFOOT_SEATED;
            pnat_controller = controller;
            memcpy(player + PFOOT_POSITION, &pilot, 4);
            test_pfoot_around_ship = other;
            memcpy(player + 0x70, &nowhere, 8); /* in no room at all: the caller's stop as before */
            assert(pfoot_check(201, NULL, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                   pfoot_state == PFOOT_SEATED && pnat_controller == controller && pfoot_moved_outs == moved);
            memcpy(player + 0x70, &room, 8);
            assert(pfoot_check(202, NULL, &pnat_controller, pnat_ship, 1, 0) == 1 &&
                   pfoot_state == PFOOT_DOCKED && !pnat_controller && pfoot_moved_outs == moved + 1 &&
                   pfoot_script_seat && pfoot_transition_tick == 202 && !strcmp(pfoot_stage, "docked"));
            assert(pfoot_stands()); /* a save has them on foot there, not as that ship's pilot */
            { /* a game continued from it: X4 loads the position as it was; at the own ship's helm it is no such start */
                pfoot_state = PFOOT_SEATED;
                pfoot_script_seat = 0;
                assert(!pfoot_docked_start(36, NULL, pnat_ship) && !pfoot_walking_start(36, controller, pnat_ship));
                test_pfoot_around_ship = pnat_ship;
                assert(!pfoot_walking_start(36, NULL, pnat_ship) && !pfoot_stands());
                test_pfoot_around_ship = other;
                assert(pfoot_walking_start(36, NULL, pnat_ship) && pfoot_state == PFOOT_DOCKED && pfoot_script_seat &&
                       pfoot_moved_outs == moved + 2 && pfoot_transition_tick == 36 && pfoot_stands());
                pfoot_moved_outs = moved + 1;
            }
            pfoot_ship_docks_test = test_pfoot_ship_docks; /* that ship docks: its seat is nobody's to adopt */
            assert(pfoot_check(203, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_DOCKED && pfoot_script_seat && pfoot_docks == docks_was);
            pfoot_ship_docks_test = test_pfoot_ship_free;
            memcpy(player + PFOOT_POSITION, &none, 4); /* the get-up key: X4's stand-up clears the position */
            assert(pfoot_check(204, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && !pfoot_script_seat && pfoot_stands());
            assert(pfoot_check(205, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                   pfoot_state == PFOOT_SEATED && pnat_controller == controller); /* home again */
            /* Stood up by the script first (leave_control_position), then moved: on foot at once. A station's room. */
            test_pfoot_around_ship = NULL;
            assert(pfoot_check(206, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && !pfoot_script_seat && pfoot_moved_outs == moved + 2 &&
                   pfoot_put_outs == outs);
            assert(pfoot_check(207, controller, &pnat_controller, pnat_ship, 0, 0) == 0);
            pfoot_ship_docks_test = NULL;
            pveh_around_test = around_was;
            test_pfoot_around_ship = around_ship_was;
            pfoot_moved_outs = moved;
            pfoot_adopted = adopted_was;
            pfoot_docks = docks_was;
        }
        /* A save made docked in the pilot's seat (7 Dec: stop 155 at take+1): the start is docked; a
         * PlayerController, a ship that does not dock, another ship, a post or standing: not this. Undocked: adopted. */
        {
            const LONG64 ds = pfoot_docked_starts;
            pfoot_state = PFOOT_SEATED;
            pnat_controller = NULL;
            memcpy(player + PFOOT_POSITION, &pilot, 4);
            pfoot_ship_docks_test = test_pfoot_ship_free;
            assert(!pfoot_docked_start(36, NULL, pnat_ship) && pfoot_state == PFOOT_SEATED);
            pfoot_ship_docks_test = test_pfoot_ship_docks;
            assert(!pfoot_docked_start(36, controller, pnat_ship) && !pfoot_docked_start(36, NULL, other) &&
                   pfoot_state == PFOOT_SEATED);
            memcpy(player + PFOOT_POSITION, &gunner, 4);
            assert(!pfoot_docked_start(36, NULL, pnat_ship));
            memcpy(player + PFOOT_POSITION, &none, 4);
            assert(!pfoot_docked_start(36, NULL, pnat_ship));
            memcpy(player + PFOOT_POSITION, &pilot, 4);
            assert(pfoot_docked_start(37, NULL, pnat_ship) && pfoot_state == PFOOT_DOCKED &&
                   pfoot_docked_starts == ds + 1 && !strcmp(pfoot_stage, "docked") &&
                   pfoot_transition_tick == 37 && pfoot_walking() && pfoot_seated_off_controls());
            assert(pfoot_check(38, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_DOCKED && !pnat_controller);
            assert(pfoot_check(60, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                   pfoot_state == PFOOT_SEATED && pnat_controller == controller);
            {
                char out[4096];
                assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " docked_starts="));
            }
            pfoot_ship_docks_test = NULL;
            pfoot_docked_starts = ds;
            memcpy(player + PFOOT_POSITION, &gunner, 4);
        }
        /* Fast travel (19 Dec g33: Shift+D / 'Go to Ship' on foot): X4 puts slot 1 walking into the pilot's
         * seat of its DOCKED ship, no PlayerController: the walking pass makes it docked, from a post too
         * (the docked menu's Get Up is its GET_UP; before, it stayed walking and the guard refused Get Up:
         * 'stuck in the ship'); the pilot's seat of a ship that does not dock, or of another ship: walking.
         * Out of the seat from docked without a GET_UP (a teleport out): walking. Undocked: adopted. */
        {
#define TEST_FT_CHECK(t, c, ship) pfoot_check(t, c, &pnat_controller, ship, 0, 0)
#define TEST_FT_AT(position) memcpy(player + PFOOT_POSITION, &(position), 4)
            const LONG64 docks = pfoot_docks;
            pfoot_ship_docks_test = test_pfoot_ship_docks;
            pfoot_state = PFOOT_WALKING;
            pfoot_transition_tick = 100;
            pnat_controller = NULL;
            TEST_FT_AT(pilot);
            assert(TEST_FT_CHECK(101, NULL, other) == 1 && pfoot_state == PFOOT_WALKING);
            pfoot_ship_docks_test = test_pfoot_ship_free;
            assert(TEST_FT_CHECK(102, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_WALKING);
            pfoot_ship_docks_test = test_pfoot_ship_docks;
            assert(TEST_FT_CHECK(103, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_DOCKED &&
                   !strcmp(pfoot_stage, "docked") && pfoot_transition_tick == 103 &&
                   pfoot_docks == docks + 1 && pfoot_seated_off_controls() && !pnat_controller);
            assert(TEST_FT_CHECK(104, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_DOCKED &&
                   pfoot_docks == docks + 1);
            pfoot_note_replay(0u, PFOOT_GET_UP, 110); /* the docked menu's Get Up, replayed */
            assert(pfoot_state == PFOOT_LEAVING && pfoot_leave_tick == 110);
            TEST_FT_AT(none);
            assert(TEST_FT_CHECK(111, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_WALKING);
            TEST_FT_AT(gunner); /* a post first, then the pilot's seat */
            assert(TEST_FT_CHECK(120, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_POST);
            TEST_FT_AT(pilot);
            assert(TEST_FT_CHECK(121, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_DOCKED);
            TEST_FT_AT(none); /* teleported out of the seat */
            assert(TEST_FT_CHECK(130, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_WALKING &&
                   !strcmp(pfoot_stage, "walking") && pfoot_transition_tick == 130);
            TEST_FT_AT(pilot);
            assert(TEST_FT_CHECK(131, NULL, pnat_ship) == 1 && pfoot_state == PFOOT_DOCKED);
            assert(TEST_FT_CHECK(140, controller, pnat_ship) == 0 && pfoot_state == PFOOT_SEATED &&
                   pnat_controller == controller);
            pfoot_ship_docks_test = NULL;
            pfoot_docks = docks;
            pnat_controller = NULL;
            TEST_FT_AT(gunner);
#undef TEST_FT_AT
#undef TEST_FT_CHECK
        }
        /* Walking onto ANOTHER docked ship (reason=185 foot_controller): sitting in its
         * pilot chair (no PlayerController) adopts it immediately into PFOOT_DOCKED so Get Up works,
         * SAVE_SLOT saves it, and undocking > PVEH_WINDOW ticks later sees ship == pnat_ship_now. Nested
         * ships (B docked on A while A is docked at a station) pick nearest ship B. Refuses when pilot_death
         * is unarmed, on slot 2..N's ship, on a spacesuit, on a dying ship, on an undocked ship, or at a
         * secondary post. */
        {
            static _Alignas(16) unsigned char ship_b[0x200], ship_c[0x200], ctrl_b[0x100], cockpit_b[0x100];
            const int death_armed_was = pdeath_armed, in_suit_was = pveh_in_suit, fire_was = pfire_armed;
            const unsigned count_was = pilot_slot_count;
            const pilot_slot slot0_was = pilot_slots[0], slot1_was = pilot_slots[1];
            const pdeath_slot d0_was = pdeath_slots[0];
            const pslot_slot ps2_was = pslots[2];
            const pilot_find_fn find_was = pdeath_find;
            void *const map_was = pdeath_map;
            const void *const pd_player_was = pdeath_player;
            unsigned char *(*const around_was)(const unsigned char *) = pveh_around_test;
            const uint64_t adopts_was = pveh_adopts, allow_was = pveh_allow_until;
            const LONG64 docks_was = pfoot_docks, adopted_was = pfoot_adopted,
                         walks_was = pfoot_walk_passes, getups_was = pfoot_getups_replayed;
            const uint64_t trans_was = pfoot_transition_tick, leave_was = pfoot_leave_tick;
            const char *const stage_was = pfoot_stage;
            unsigned char *const ship_was_nat = pnat_ship, *const ctl_was_nat = pnat_controller;
            unsigned char *parent_was = NULL;
            memcpy(&parent_was, player + 0x70, 8);

            memset(ship_b, 0, sizeof(ship_b));
            memset(ship_c, 0, sizeof(ship_c));
            memset(ctrl_b, 0, sizeof(ctrl_b));
            memset(cockpit_b, 0, sizeof(cockpit_b));
            const uint64_t id_b = 0x319afULL, id_c = 0x319b0ULL;
            memcpy(ship_b + 8, &id_b, 8);
            memcpy(ship_c + 8, &id_c, 8);
            void *q = ship_b;
            memcpy(ctrl_b + 0x28, &q, 8);
            /* Nested parent chain: player -> cockpit_b -> ship_b -> pnat_ship (carrier A). */
            unsigned char *up_b = cockpit_b;
            memcpy(player + 0x70, &up_b, 8);
            up_b = ship_b;
            memcpy(cockpit_b + 0x70, &up_b, 8);
            up_b = pnat_ship;
            memcpy(ship_b + 0x70, &up_b, 8);

            pfire_armed = 0;
            pveh_in_suit = 0;
            pdeath_find = test_pfoot_find_ship;
            pdeath_map = ship_b;
            pdeath_player = NULL;
            pveh_around_test = test_pfoot_around;
            test_pfoot_find_ship_obj = ship_b;
            test_pfoot_find_ship_id = id_b;
            test_pfoot_around_ship = ship_b;
            pilot_slot_count = 2;
            pilot_slots[0].dead = 0;
            pilot_slots[1].resolved = 0;
            pilot_slots[1].object = NULL;
            pslots[2].seated = 0;
            pslots[2].ship = NULL;
            pdeath_slots[0].lost = 0;
            pdeath_slots[0].state = PDEATH_ALIVE;
            (void)pdeath_take_events();

            /* Refused when pilot_death is unarmed. */
            pdeath_armed = 0;
            pveh_allow_until = 0;
            pfoot_state = PFOOT_WALKING;
            pnat_controller = NULL;
            test_pfoot_only_docked_ship = ship_b;
            pfoot_ship_docks_test = test_pfoot_ship_docks_only;
            memcpy(player + PFOOT_POSITION, &pilot, 4);
            assert(pfoot_check(147470, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && pnat_ship == ship_was_nat);

            /* Refused for another player's slot ship (pilot_slots[1] or pslots[2]), dying ship, suit, or undocked. */
            pdeath_armed = 1;
            pilot_slots[1].resolved = 1;
            pilot_slots[1].object = ship_b;
            assert(pfoot_check(147471, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && pnat_ship == ship_was_nat);
            pilot_slots[1].resolved = 0;
            pilot_slots[1].object = NULL;
            pslots[2].seated = 1;
            pslots[2].ship = ship_b;
            assert(pfoot_check(147472, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && pnat_ship == ship_was_nat);
            pslots[2].seated = 0;
            pslots[2].ship = NULL;
            ship_b[PDEATH_LIFECYCLE] = 1;
            assert(pfoot_check(147473, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && pnat_ship == ship_was_nat);
            ship_b[PDEATH_LIFECYCLE] = 0;
            void *suit_vt = (void *)(X4B(pnat_base, PVEH_SUIT_VTABLE));
            memcpy(ship_b, &suit_vt, 8);
            assert(pfoot_check(147474, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && pnat_ship == ship_was_nat);
            memset(ship_b, 0, 8);
            pfoot_ship_docks_test = test_pfoot_ship_free;
            assert(pfoot_check(147475, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && pnat_ship == ship_was_nat);
            /* Secondary post: never adopts ship_b. */
            pfoot_ship_docks_test = test_pfoot_ship_docks;
            memcpy(player + PFOOT_POSITION, &gunner, 4);
            assert(pfoot_check(147476, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pnat_ship == ship_was_nat);

            /* The reported flow with a nested carrier: BOTH carrier A (pnat_ship) and docked fighter B report docked;
             * sitting in B's pilot chair adopts B immediately even with pveh_allow_until == 0. */
            memcpy(player + PFOOT_POSITION, &pilot, 4);
            pfoot_state = PFOOT_WALKING;
            pveh_allow_until = 147480 + PVEH_WINDOW;
            assert(pfoot_check(147480, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_DOCKED && !strcmp(pfoot_stage, "docked") &&
                   pnat_ship == ship_b && pilot_slots[0].runtime == id_b && pilot_slots[0].object == ship_b &&
                   !pnat_controller && pveh_allow_until == 0 && pveh_adopts == adopts_was + 1 &&
                   pfoot_docks == docks_was + 1);
            {
                const char *e = pdeath_take_events();
                assert(e && strstr(e, "seat1:1"));
            }
            /* Wait > PVEH_WINDOW (2869 ticks, like the report's 147480 -> 150349): stays docked, no re-adopt. */
            assert(pfoot_check(150349, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_DOCKED && pnat_ship == ship_b &&
                   pveh_adopts == adopts_was + 1 && pfoot_docks == docks_was + 1);
            /* Undock completes at tick 150350: PlayerController for ship_b is adopted cleanly (no reason=185). */
            assert(pfoot_check(150350, ctrl_b, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                   pfoot_state == PFOOT_SEATED && !strcmp(pfoot_stage, "seated") &&
                   pnat_controller == ctrl_b && pnat_ship == ship_b &&
                   pfoot_adopted == adopted_was + 1);

            /* GetUp from newly adopted docked ship B: PFOOT_DOCKED -> PFOOT_LEAVING -> PFOOT_WALKING on B. */
            pfoot_state = PFOOT_DOCKED;
            pnat_controller = NULL;
            pfoot_note_replay(0u, PFOOT_GET_UP, 150360);
            assert(pfoot_state == PFOOT_LEAVING && pfoot_leave_tick == 150360);
            memcpy(player + PFOOT_POSITION, &none, 4);
            assert(pfoot_check(150361, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && pnat_ship == ship_b);

            /* Direct docked-to-docked switch (PFOOT_DOCKED on B -> docked pilot seat of C). */
            pfoot_state = PFOOT_DOCKED;
            memcpy(player + PFOOT_POSITION, &pilot, 4);
            test_pfoot_find_ship_obj = ship_c;
            test_pfoot_find_ship_id = id_c;
            test_pfoot_around_ship = ship_c;
            assert(pfoot_check(150370, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_DOCKED && pnat_ship == ship_c &&
                   pilot_slots[0].runtime == id_c && pveh_adopts == adopts_was + 2);
            (void)pdeath_take_events();

            /* Container-ancestor check (pveh_ship_inside): docked/stored ship under carrier/station container
             * (0x6f) is detected even with no DockMovementController, while a free ship in a zone is not. */
            {
                static void *vt_container[0x11f0u / 8u], *vt_zone[0x11f0u / 8u];
                static _Alignas(16) unsigned char carrier_c[0x100], dockbay_c[0x100], zone_c[0x100],
                        stored_c[0x100];
                vt_container[0x11e8u / 8u] = (void *)test_pfoot_is_container_yes;
                vt_zone[0x11e8u / 8u] = (void *)test_pfoot_is_container_no;
                memset(carrier_c, 0, sizeof(carrier_c));
                memset(dockbay_c, 0, sizeof(dockbay_c));
                memset(zone_c, 0, sizeof(zone_c));
                memset(stored_c, 0, sizeof(stored_c));
                void *vtc = vt_container, *vtz = vt_zone;
                unsigned char *p_zone = zone_c, *p_bay = dockbay_c, *p_carrier = carrier_c;
                memcpy(carrier_c, &vtc, 8);
                memcpy(dockbay_c, &vtz, 8);
                memcpy(zone_c, &vtz, 8);
                memcpy(stored_c, &vtc, 8);
                memcpy(stored_c + 0x70, &p_zone, 8);
                assert(!pveh_ship_inside(stored_c)); /* free in space: parent is zone */
                memcpy(dockbay_c + 0x70, &p_carrier, 8);
                memcpy(stored_c + 0x70, &p_bay, 8);
                assert(pveh_ship_inside(stored_c)); /* docked/stored under carrier container */
                assert(!pveh_ship_inside(NULL));
            }

            /* On foot aboard another player's ship while it is shot down (315e78): X4 throws its player
             * into a spacesuit with no action before it. That suit is slot 1's vehicle from there on; its own
             * ship is whole. Another ship, a dead suit or an unarmed gate: still the stop. */
            {
                const uint64_t adopts_now = pveh_adopts;
                const char *const why_was = pfoot_why;
                const int failed_was = pfoot_failed;
                test_pfoot_find_ship_obj = ship_b;
                test_pfoot_find_ship_id = id_b;
                pnat_ship = ship_was_nat;
                pnat_controller = NULL;
                pveh_allow_until = 0;
                pfoot_state = PFOOT_WALKING;
                assert(pfoot_check(160000, ctrl_b, &pnat_controller, pnat_ship, 0, 0) == -1 &&
                       !strcmp(pfoot_why, "foot_controller"));
                memcpy(ship_b, &suit_vt, 8);
                ship_b[PDEATH_LIFECYCLE] = 1;
                assert(pfoot_check(160001, ctrl_b, &pnat_controller, pnat_ship, 0, 0) == -1);
                ship_b[PDEATH_LIFECYCLE] = 0;
                pdeath_armed = 0;
                assert(pfoot_check(160002, ctrl_b, &pnat_controller, pnat_ship, 0, 0) == -1);
                pdeath_armed = 1;
                assert(!pdeath_take_events() && pveh_adopts == adopts_now);
                assert(pfoot_check(160003, ctrl_b, &pnat_controller, pnat_ship, 0, 0) == 2 &&
                       pfoot_state == PFOOT_SEATED);
                assert(pveh_adopt(160003, ctrl_b) && pveh_in_suit && pnat_ship == ship_b &&
                       pnat_controller == ctrl_b && pilot_slots[0].runtime == id_b &&
                       pveh_adopts == adopts_now + 1);
                {
                    const char *e = pdeath_take_events();
                    assert(e && strstr(e, "thrown:1") && strstr(e, "suit1:1"));
                }
                /* the next pass is the suit's own: no second throw */
                assert(pfoot_check(160004, ctrl_b, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                       !pdeath_take_events());
                memset(ship_b, 0, 8);
                pfoot_why = why_was;
                pfoot_failed = failed_was;
            }

            /* Restore everything cleanly. */
            memcpy(player + 0x70, &parent_was, 8);
            memcpy(player + PFOOT_POSITION, &gunner, 4);
            pfoot_ship_docks_test = NULL;
            test_pfoot_only_docked_ship = NULL;
            test_pfoot_around_ship = NULL;
            test_pfoot_find_ship_obj = NULL;
            test_pfoot_find_ship_id = 0;
            pveh_around_test = around_was;
            pdeath_find = find_was;
            pdeath_map = map_was;
            pdeath_player = pd_player_was;
            pdeath_armed = death_armed_was;
            pveh_in_suit = in_suit_was;
            pfire_armed = fire_was;
            pilot_slot_count = count_was;
            pilot_slots[0] = slot0_was;
            pilot_slots[1] = slot1_was;
            pdeath_slots[0] = d0_was;
            pslots[2] = ps2_was;
            pveh_adopts = adopts_was;
            pveh_allow_until = allow_was;
            pfoot_docks = docks_was;
            pfoot_adopted = adopted_was;
            pfoot_walk_passes = walks_was;
            pfoot_getups_replayed = getups_was;
            pfoot_transition_tick = trans_was;
            pfoot_leave_tick = leave_was;
            pfoot_stage = stage_was;
            pnat_ship = ship_was_nat;
            pnat_controller = ctl_was_nat;
            pfoot_state = PFOOT_POST;
        }
        /* A save made with player 1 on foot (7 Dec): the start walks; a PlayerController, at the pilot's seat or a post, or
         * without a room: not this. A sit-down then is adopted. */
        {
            const LONG64 ws = pfoot_walking_starts;
            pfoot_state = PFOOT_SEATED;
            pnat_controller = NULL;
            memcpy(player + PFOOT_POSITION, &none, 4);
            assert(!pfoot_walking_start(36, controller, pnat_ship) && pfoot_state == PFOOT_SEATED);
            memcpy(player + PFOOT_POSITION, &pilot, 4);
            {
                unsigned char *(*const around_was)(const unsigned char *) = pveh_around_test;
                unsigned char *const around_ship_was = test_pfoot_around_ship;
                pveh_around_test = test_pfoot_around; /* at the helm of the ship around them */
                test_pfoot_around_ship = pnat_ship;
                assert(!pfoot_walking_start(36, NULL, pnat_ship));
                pveh_around_test = around_was;
                test_pfoot_around_ship = around_ship_was;
            }
            memcpy(player + PFOOT_POSITION, &gunner, 4);
            assert(!pfoot_walking_start(36, NULL, pnat_ship));
            memcpy(player + PFOOT_POSITION, &none, 4);
            {
                unsigned char *room_was = NULL, *no = NULL;
                memcpy(&room_was, player + 0x70, 8);
                memcpy(player + 0x70, &no, 8);
                assert(!pfoot_walking_start(36, NULL, pnat_ship));
                memcpy(player + 0x70, &room_was, 8);
            }
            assert(pfoot_walking_start(37, NULL, pnat_ship) && pfoot_state == PFOOT_WALKING &&
                   pfoot_walking_starts == ws + 1 && !strcmp(pfoot_stage, "walking") &&
                   pfoot_transition_tick == 37 && pfoot_walking() && !pfoot_seated_off_controls());
            /* Polluted save heal: Player::Load set controls-enabled (0x2f4b7e0) and leaked +1 onto
             * PFOOT_COUNTER (0x38f4e80) for a walking slot 1. walking_start releases that +1 once
             * (preserving any additional open-menu hold) and clears controls-enabled on slot 1 only. */
            {
                const unsigned cap_was = pstk_capture_slot;
                const unsigned char en_was = pnat_base[PFOOT_CONTROLS_ENABLED];
                const uint32_t cnt_was = *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER);
                /* Slot 1: count=1 -> 0, controls-enabled 1 -> 0. */
                pstk_capture_slot = 1;
                pnat_base[PFOOT_CONTROLS_ENABLED] = 1;
                *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) = 1u;
                pfoot_load_enabled = 1;
                pfoot_state = PFOOT_SEATED;
                assert(pfoot_walking_start(37, NULL, pnat_ship) && !pfoot_load_enabled &&
                       *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) == 0u &&
                       pnat_base[PFOOT_CONTROLS_ENABLED] == 0);
                /* Slot 1 with an extra menu hold (count=2 -> 1): menu hold preserved. */
                pnat_base[PFOOT_CONTROLS_ENABLED] = 1;
                *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) = 2u;
                pfoot_load_enabled = 1;
                pfoot_state = PFOOT_SEATED;
                assert(pfoot_walking_start(37, NULL, pnat_ship) &&
                       *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) == 1u &&
                       pnat_base[PFOOT_CONTROLS_ENABLED] == 0);
                /* Slot 2: count=1 -> 0, controls-enabled untouched (K1 owns it for slot 2's seat). */
                pstk_capture_slot = 2;
                pnat_base[PFOOT_CONTROLS_ENABLED] = 1;
                *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) = 1u;
                pfoot_load_enabled = 1;
                pfoot_state = PFOOT_SEATED;
                assert(pfoot_walking_start(37, NULL, pnat_ship) &&
                       *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) == 0u &&
                       pnat_base[PFOOT_CONTROLS_ENABLED] == 1);
                /* Clean save (load_enabled=0): count untouched. */
                *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) = 1u;
                pfoot_load_enabled = 0;
                pfoot_state = PFOOT_SEATED;
                assert(pfoot_walking_start(37, NULL, pnat_ship) &&
                       *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) == 1u);
                pstk_capture_slot = cap_was;
                pnat_base[PFOOT_CONTROLS_ENABLED] = en_was;
                *(volatile uint32_t *)(pnat_base + PFOOT_COUNTER) = cnt_was;
                pfoot_load_enabled = 0;
            }
            assert(pfoot_check(38, NULL, &pnat_controller, pnat_ship, 0, 0) == 1 &&
                   pfoot_state == PFOOT_WALKING && !pnat_controller);
            assert(pfoot_check(60, controller, &pnat_controller, pnat_ship, 0, 0) == 0 &&
                   pfoot_state == PFOOT_SEATED && pnat_controller == controller);
            {
                char out[4096];
                assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " walking_starts="));
            }
            pfoot_walking_starts = ws;
            memcpy(player + PFOOT_POSITION, &gunner, 4);
        }
        pfoot_post_player_test = NULL;
        test_pfoot_post_player = NULL;
        memcpy(pnat_base + PFOOT_PILOT_POSITION, &pilot_was, 4);
        memcpy(pnat_base + PFOOT_POSITION_NONE, &none_was, 4);
        pfoot_state = state;
        pnat_controller = held;
        pfoot_transition_tick = transition;
        pfoot_leave_tick = leave;
        pfoot_stage = stage;
        pfoot_failed = 0;
        pfoot_why = "-";
        pfoot_posts = posts;
        pfoot_post_leaves = leaves;
        pfoot_adopted = adopted;
        pfoot_getups_replayed = getups;
        pfoot_walk_passes = walks;
    }
    /* While walking: mouselook stays split; the context swap must stay intact; the guard must stay armed. */
    test_pstk_call_count = 0;
    pfoot_local_fp = 0;
    stats.issued = 39;
    pnat_dispatch_range(map, 7, -0.25f);
    assert(test_pstk_count('c') == 1 && !test_pstk_count('y') && pfoot_split_local == 2); /* pfoot_on */
    /* A scripted local mouse look (input_local: pstk_local_press, the pass's drain) takes a person's path: the camera here,
     * the value recorded for the walking handler in the replay, the window's focus and the device state as a person's. */
    {
        const LONG64 pressed = pstk_local_pressed, recorded = pfoot_split_recorded, held = pfoot_look_held;
        const unsigned count = pstk_build.count;
        const int focus = pstk_focus_forced;
        float f = 0.5f;
        uint32_t bits;
        memcpy(&bits, &f, 4);
        pstk_focus_forced = -1;
        pstk_local_queued = 0;
        unsigned char *const input_was = pnat_input;
        pnat_input = input;
        assert(pstk_local_press(PSTK_RANGE, 7, bits) && pstk_local_queued == 1);
        pstk_local_drain();
        assert(test_pstk_count('c') == 2 && !test_pstk_count('y') && pfoot_split_local == 3 &&
               pfoot_split_recorded == recorded + 1 && pstk_build.count == count + 1 &&
               pstk_build.events[count].kind == PSTK_RANGE && pstk_build.events[count].id == 7 &&
               pstk_build.events[count].value == bits && pstk_local_pressed == pressed + 1 &&
               pfoot_look_held == held && !pfoot_look_scripted && pstk_focus_forced == -1 &&
               !pstk_local_queued);
        pstk_focus_forced = focus;
        pnat_input = input_was;
    }
    /* The scripted input uses the same split and can merge a second turn into this record. */
    {
        const LONG64 recorded = pfoot_split_recorded;
        const unsigned count = pstk_build.count;
        const int focus = pstk_focus_forced;
        const float f = 0.25f;
        uint32_t bits;
        memcpy(&bits, &f, 4);
        pstk_focus_forced = -1;
        pstk_local_queued = 0;
        unsigned char *const input_was = pnat_input;
        pnat_input = input;
        assert(count >= 1 && pstk_build.events[count - 1].id == 7);
        assert(pflook_arm(1, 0) && pstk_local_press(PSTK_RANGE, 7, bits));
        pstk_local_drain();
        float sum;
        memcpy(&sum, &pstk_build.events[count - 1].value, 4);
        assert(pstk_build.count == count && sum == 0.75f);
        assert(pfoot_split_recorded == recorded + 1 && pflook.merged == 1);
        assert(pflook_arm(0, 0));
        pstk_focus_forced = focus;
        pnat_input = input_was;
    }
    memset(&pstk_build, 0, sizeof(pstk_build));
    /* An FPC constructed during the session pushes one more entry: swapped at the next pass, counted. */
    test_pfoot_vector[5] = (void *)test_pfoot_context_original;
    p = test_pfoot_vector + 6;
    memcpy(input + 0x18, &p, 8);
    assert(test_pfoot_pass(39, NULL) && test_pfoot_vector[5] == (void *)pfoot_context && pfoot_entries == 3 &&
           pfoot_entries_late == 1);
    /* None of this module's entries left (the vector rebuilt without them): the hook is lost. */
    for (unsigned i = 3; i < 6; i++) {
        test_pfoot_vector[i] = (void *)test_pnat_handler_state;
    }
    assert(!test_pfoot_pass(39, NULL) && !strcmp(pnat_stage, "foot_hook_lost") &&
           pilot_stop_reason() == PFOOT_STOP_REASON);
    {
        char why[768];
        assert(pilot_why_text(why, sizeof(why)) && strstr(why, "reason=185 ") &&
               strstr(why, " foot_why=foot_hook_lost ") && strstr(why, " native=foot_hook_lost ") &&
               strstr(why, " foot_entries=3/1"));
    }
    for (unsigned i = 3; i < 6; i++) {
        test_pfoot_vector[i] = (void *)pfoot_context;
    }
    pnat_failed = 0;
    pfoot_failed = 0;
    pnat_fail_stage = NULL;
    pfoot_why = "-";
    uiguard_armed = 0;
    assert(!test_pfoot_pass(39, NULL) && !strcmp(pnat_stage, "foot_needs_guard"));
    uiguard_armed = 1;
    pnat_failed = 0;
    pfoot_failed = 0;
    pnat_fail_stage = NULL;
    /* With FIRST_PERSON off (menu open while walking, or seated): local mouselook runs camera/UI handlers
     * only and NEVER invokes X4's walking range handler (pfoot_handler_ptrs[1]), so local map/cockpit mouse
     * movement on any client cannot dirty X4's global PFOOT_BANK (W2.0 desync). */
    {
        const int on = pfoot_on;
        const unsigned state = pfoot_state;
        const uint64_t bank_before = pfoot_bank_hash();
        pfoot_on = 0;
        pfoot_local_fp = 0;
        pfoot_state = PFOOT_WALKING;
        test_pstk_call_count = 0;
        pnat_dispatch_range(map, 7, 0.4f);
        pnat_dispatch_range(map, 8, -0.3f);
        assert(test_pstk_count('c') == 2 && !test_pstk_count('y') && !pstk_build.count &&
               pfoot_bank_hash() == bank_before);
        pfoot_state = PFOOT_SEATED;
        test_pstk_call_count = 0;
        pnat_dispatch_range(map, 7, 0.1f);
        assert(test_pstk_count('c') == 1 && !test_pstk_count('y') && !pstk_build.count &&
               pfoot_bank_hash() == bank_before);
        pfoot_state = state;
        pfoot_on = on;
    }
    /* A client of slot 2: its walking keys and the GetUp button are refused (the guard's refusal with its flight group). */
    {
        int capturing = pstk_capturing;
        unsigned slot = pstk_capture_slot;
        pstk_capture_slot = 2;
        LONG64 refused = pnat_refused;
        uint64_t ret = 7;
        test_pstk_call_count = 0;
        pnat_dispatch_state(map, 0x1a, 1);
        pnat_dispatch_action(map, 0x115);
        assert(pnat_refused == refused + 2 && !test_pstk_call_count && !pstk_build.count);
        pfoot_state = PFOOT_SEATED;
        assert(!pfoot_claim_decide(pfoot_getup_index, NULL, &ret) && !ret &&
               pfoot_getups_refused == 1); /* the guard refuses (flight armed) */
        uiguard_groups = 0;
        assert(pfoot_claim_decide(pfoot_getup_index, NULL, &ret) == 1 && !ret &&
               pfoot_getups_refused == 2); /* refused here */
        uiguard_groups = UIGUARD_ALL_GROUPS;
        pstk_capture_slot = slot;
        pstk_capturing = capturing;
        pfoot_state = PFOOT_WALKING;
    }
    /* With native_gate_pilot_foot_slots (players/on_foot/pilot_foot_slots.h): client 2's walking key and its Get Up button are
     * slot 2's, in its stock record, while slot 2 sits in its ship; up already, the button is refused as before. */
    {
        int capturing = pstk_capturing;
        unsigned slot = pstk_capture_slot;
        void *saved_controller = pslots[2].controller;
        int saved_seated = pslots[2].seated;
        pstk_capturing = 1;
        pstk_capture_slot = 2;
        pslots[2].seated = 1;
        pslots[2].controller = (void *)test_pnat_controller;
        pilot_slots[1].dead = 0;
        pfslot_armed = 1;
        pfslots[2].walking = 0;
        memset(&pstk_build, 0, sizeof(pstk_build));
        uint64_t ret = 7;
        LONG64 claimed = pfslot_getups_claimed;
        test_pstk_call_count = 0;
        pnat_dispatch_state(map, 0x1a, 1);
        assert(pstk_build.count == 1 && pstk_build.events[0].kind == PSTK_STATE &&
               pstk_build.events[0].id == 0x1a && !test_pstk_call_count);
        assert(pfoot_claim_decide(pfoot_getup_index, NULL, &ret) == 1 && ret == 1 && pstk_build.count == 2 &&
               pstk_build.events[1].kind == PSTK_ACTION && pstk_build.events[1].id == PFOOT_GET_UP &&
               !pstk_build.events[1].value &&
               pfslot_getups_claimed == claimed + 1); /* the key's: a stand-up */
        /* Sector loading on, and somebody speaks to this PC's player: neither the button nor the key is recorded. */
        {
            const int armed_was = cvo_armed;
            int (*const state_was)(int *, int *) = cvo_state;
            cvo_armed = 0;
            cvo_state = test_pfoot_speech;
            cvo_talk_local_test = 1;
            ret = 7;
            assert(pfoot_claim_decide(pfoot_getup_index, NULL, &ret) == 1 && !ret && pstk_build.count == 2);
            pstk_dispatch_record(PSTK_ACTION, PFOOT_GET_UP, 0);
            assert(pstk_build.count == 2);
            cvo_talk_local_test = -1;
            cvo_state = state_was;
            cvo_armed = armed_was;
        }
        pfslots[2].walking = 1;
        ret = 7;
        assert(!pfoot_claim_decide(pfoot_getup_index, NULL, &ret) && !ret && pstk_build.count == 2);
        pfslots[2].walking = 0;
        pfslot_armed = 0;
        memset(&pstk_build, 0, sizeof(pstk_build));
        pstk_capture_slot = slot;
        pstk_capturing = capturing;
        pslots[2].controller = saved_controller;
        pslots[2].seated = saved_seated;
    }
    /* K1: a client of slot 2 while slot 1 walks. X4 withdrew this client's flight contexts (the canonical player has no
     * controller): that SPACE off edge and the on edge answering it are not slot 2's; menus still are; every pass puts
     * this client's contexts back to what slot 2 wants (flight on, walking off); client 1 stays X4's own. */
    {
        int capturing = pstk_capturing;
        unsigned slot = pstk_capture_slot;
        void *saved_controller = pslots[2].controller;
        int saved_seated = pslots[2].seated;
        pstk_capturing = 1;
        pstk_capture_slot = 2;
        pslots[2].seated = 1;
        pslots[2].controller = (void *)test_pnat_controller;
        pilot_slots[1].dead = 0;
        pfoot_fp_refresh = test_pfoot_fp_refresh;
        region[PFOOT_CONTROLS_ENABLED] = 1;
        *(uint32_t *)(region + PNAT_COUNTER) = 0;
        *(uint32_t *)(region + PFOOT_COUNTER) = 0;
        memset(&pstk_build, 0, sizeof(pstk_build));
        pfoot_k1_held = 0;
        LONG64 ignored = pfoot_k1_ignored, fixed = pfoot_k1_fixed;
        unsigned refreshes = test_pnat_refreshes;
        region[PNAT_CONTEXTS] = 0;
        pstk_space(0); /* 716e20 -> 70e0f0 -> d9cc30(0) on this client */
        assert(!pstk_build.count && pfoot_k1_held && pfoot_k1_ignored == ignored + 1 &&
               test_pnat_refreshes == refreshes + 1 && region[PNAT_CONTEXTS] == 1);
        pstk_space(1);
        assert(!pstk_build.count && !pfoot_k1_held && pfoot_k1_ignored == ignored + 2 &&
               pstk_local_active == 1);
        *(uint32_t *)(region + PNAT_COUNTER) = 1;
        pstk_space(0); /* a menu on this client: slot 2's own edge */
        assert(pstk_build.count == 1 && pstk_build.events[0].kind == PSTK_SPACE &&
               pstk_build.events[0].id == 8 && !pstk_build.events[0].value && !pfoot_k1_held);
        *(uint32_t *)(region + PNAT_COUNTER) = 0;
        pstk_space(1);
        assert(pstk_build.count == 2 && pstk_build.events[1].value == 1);
        test_pfoot_seat_under_map(); /* slot 1 sits down under slot 2's open map */
        /* The enabled byte clear, no menu, slot 2 holding its controls: X4 cleared it for its own player (slot 1's
         * stand-up at 70e48b, an eject) and a refresh withdrew the contexts: not slot 2's, whatever slot 1 does now; the
         * pass sets the byte again before X4's refresh reads it, and the on edge that answers is not recorded either. */
        {
            const int state = pfoot_state;
            const LONG64 en = pfoot_k1_enabled, ig = pfoot_k1_ignored, fx = pfoot_k1_fixed;
            pfoot_state = PFOOT_SEATED;
            region[PFOOT_CONTROLS_ENABLED] = 0;
            pstk_space(0);
            assert(pstk_build.count == 2 && pfoot_k1_held == 1); /* slot 1 seated (in its suit) */
            pfoot_k1_reconcile();
            assert(region[PFOOT_CONTROLS_ENABLED] == 1);
            pstk_space(1);
            assert(pstk_build.count == 2 && !pfoot_k1_held);
            *(uint32_t *)(region + PNAT_COUNTER) = 1;
            pstk_space(0);
            assert(pstk_build.count == 3 && !pfoot_k1_held); /* a menu: its own */
            *(uint32_t *)(region + PNAT_COUNTER) = 0;
            pstk_space(1);
            assert(pstk_build.count == 4 && pstk_build.events[3].value == 1);
            /* the canonical player's eject holds one deactivation (its Player+0x6a0e): not a menu of slot 2's, the off edge
             * is not recorded, nor the on edge that answers; the refresh runs with the count without it and puts it back */
            {
                unsigned char *u = NULL, *pl = NULL;
                const LONG64 unlocked = pfoot_k1_unlocked;
                memcpy(&u, region + 0x3d198f8u, 8);
                assert(u);
                memcpy(&pl, u + 0x230, 8);
                assert(pl);
                pl[PFOOT_EJECT_LOCK] = 1;
                *(uint32_t *)(region + PNAT_COUNTER) = 1;
                assert(pfoot_canon_lock());
                pstk_space(0);
                assert(pstk_build.count == 4 && pfoot_k1_held == 1);
                pfoot_k1_reconcile();
                assert(*(uint32_t *)(region + PNAT_COUNTER) == 1 && pfoot_k1_unlocked == unlocked + 1);
                pstk_space(1);
                assert(pstk_build.count == 4 && !pfoot_k1_held);
                {
                    const unsigned scope = pstk_scope_slot;
                    pstk_scope_slot = 2;
                    assert(!pfoot_canon_lock());
                    pstk_scope_slot = scope;
                }
                pl[PFOOT_EJECT_LOCK] = 0;
                *(uint32_t *)(region + PNAT_COUNTER) = 0;
                assert(!pfoot_canon_lock());
                InterlockedExchange64(&pfoot_k1_unlocked, unlocked);
            }
            InterlockedExchange64(&pfoot_k1_enabled, en);
            InterlockedExchange64(&pfoot_k1_ignored, ig);
            pfoot_state = PFOOT_WALKING;
            region[PFOOT_CONTROLS_ENABLED] = 0;
            pstk_space(0);
            assert(pstk_build.count == 4 && pfoot_k1_held == 1 && pfoot_k1_ignored == ig + 1 &&
                   !region[PFOOT_CONTROLS_ENABLED]);
            pfoot_k1_reconcile();
            assert(region[PFOOT_CONTROLS_ENABLED] == 1 && pfoot_k1_enabled == en + 1 && pfoot_k1_held == 1);
            pstk_space(1);
            assert(pstk_build.count == 4 && !pfoot_k1_held && pfoot_k1_ignored == ig + 2);
            /* ...and without any edge (the usual order: the contexts came back at once, then the byte went): set again. */
            region[PFOOT_CONTROLS_ENABLED] = 0;
            pfoot_k1_reconcile();
            assert(region[PFOOT_CONTROLS_ENABLED] == 1 && pfoot_k1_enabled == en + 2);
            pfoot_state = PFOOT_SEATED;
            region[PFOOT_CONTROLS_ENABLED] = 0;
            pfoot_k1_reconcile();
            assert(region[PFOOT_CONTROLS_ENABLED] == 1 && pfoot_k1_enabled == en + 3);
            /* Slot 1 sits down while slot 2 walks: the on edge is not slot 2's, nor the off edge the pass's refresh gives. */
            pslots[2].controller = NULL;
            pstk_space(1);
            assert(pstk_build.count == 4 && pfoot_k1_held == -1);
            pfoot_k1_reconcile();
            assert(!region[PFOOT_CONTROLS_ENABLED] && pfoot_k1_held == -1);
            pstk_space(0);
            assert(pstk_build.count == 4 && !pfoot_k1_held);
            /* An open edge that slot 2 itself made true meanwhile is recorded by the pass: it stood up after a foreign off. */
            pslots[2].controller = (void *)test_pnat_controller;
            region[PFOOT_CONTROLS_ENABLED] = 1;
            pfoot_state = PFOOT_WALKING;
            pstk_space(0);
            assert(pstk_build.count == 4 && pfoot_k1_held == 1);
            pslots[2].controller = NULL;
            pfoot_k1_reconcile();
            assert(pstk_build.count == 5 && pstk_build.events[4].kind == PSTK_SPACE &&
                   !pstk_build.events[4].value && !pfoot_k1_held);
            pslots[2].controller = (void *)test_pnat_controller;
            pfoot_state = state;
            region[PFOOT_CONTROLS_ENABLED] = 1;
            pstk_local_active = 1;
            memset(&pstk_build, 0, sizeof(pstk_build));
            pstk_build.count = 3;
            InterlockedExchange64(&pfoot_k1_enabled, en);
            InterlockedExchange64(&pfoot_k1_ignored, ig);
            InterlockedExchange64(&pfoot_k1_fixed, fx);
        }
        /* The pass: flight contexts back, walking contexts away (70e0f0's d81d20(1) left them requested). */
        region[PNAT_CONTEXTS] = 0;
        region[PFOOT_FP_REQUESTED] = 1;
        unsigned fp = test_pfoot_fp_refreshes;
        pfoot_k1_reconcile();
        assert(region[PNAT_CONTEXTS] == 1 && !region[PFOOT_FP_REQUESTED] && pfoot_k1_fixed == fixed + 1 &&
               test_pfoot_fp_refreshes == fp + 1);
        pfoot_k1_reconcile();
        assert(pfoot_k1_fixed == fixed + 1); /* nothing to put back */
        {
            uint64_t h = pfoot_bank_hash();
            region[PFOOT_FP_REQUESTED] ^= 1;
            assert(pfoot_bank_hash() == h);
            region[PFOOT_FP_REQUESTED] ^= 1;
        } /* local, not hashed */
        /* A dead slot 2 keeps its contexts as before (its keys are dropped; the respawn's edge relies on them). */
        pslots[2].controller = NULL;
        pilot_slots[1].dead = 1;
        assert(pfoot_own_seated());
        pilot_slots[1].dead = 0;
        assert(!pfoot_own_seated());
        region[PNAT_CONTEXTS] = 1;
        pfoot_k1_reconcile();
        assert(!region[PNAT_CONTEXTS]); /* not seated, not dead: none */
        pslots[2].controller = (void *)test_pnat_controller;
        /* The get-up key's context (0x47, requester 6) follows this client's own slot's seat: asked for while it has
         * one and the set lacks it (X4 withdrew it at slot 1's stand-up), withdrawn while it has none; agreeing,
         * unpinned or an unreadable set: nothing. */
        {
            unsigned char *set = pfoot_input() + PFOOT_CONTEXT_SET, saved[0x30];
            void (*const rq)(void) = pfoot_getup_request;
            void (*const wd)(void *, int, int) = pfoot_context_withdraw;
            const LONG64 asked = pfoot_k1_getup_asked, gone = pfoot_k1_getup_withdrawn,
                         bad = pfoot_k1_getup_unreadable;
            memcpy(saved, set, sizeof(saved));
            memset(set, 0, 0x30);
            test_pfoot_getup_calls[0] = test_pfoot_getup_calls[1] = 0;
            pfoot_getup_request = test_pfoot_getup_request;
            pfoot_context_withdraw = test_pfoot_getup_withdraw;
            assert(vpl_slot_seated(2) && !pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u));
            pfoot_k1_getup();
            assert(test_pfoot_getup_calls[1] == 1 && pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u) == 1 &&
                   pfoot_k1_getup_asked == asked + 1);
            assert(!pfoot_context_held(PFOOT_GETUP_CONTEXT, 5u) && !pfoot_context_held(0x46u, 6u));
            pfoot_k1_getup();
            assert(test_pfoot_getup_calls[1] == 1 && !test_pfoot_getup_calls[0]); /* agrees */
            pslots[2].seated = 0;
            pfoot_k1_getup();
            assert(test_pfoot_getup_calls[0] == 1 && !pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u) &&
                   pfoot_k1_getup_withdrawn == gone + 1);
            pfoot_k1_getup();
            assert(test_pfoot_getup_calls[0] == 1);
            pslots[2].seated = 1;
            { /* slot 1 too: seated/docked/post restores lost CONTEXT_GET_UP, walking withdraws, leaving defers */
                const unsigned saved_slot = pstk_capture_slot, saved_scope = pstk_scope_slot,
                               saved_state = pfoot_state;
                pstk_capture_slot = 1;
                pfoot_state = PFOOT_SEATED;
                memset(set, 0, 0x30);
                pfoot_k1_getup();
                assert(test_pfoot_getup_calls[1] == 2 && pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u) == 1);
                pfoot_state = PFOOT_LEAVING;
                memset(set, 0, 0x30);
                pfoot_k1_getup();
                assert(test_pfoot_getup_calls[1] == 2 && !pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u));
                pfoot_state = PFOOT_DOCKED;
                pfoot_k1_getup();
                assert(test_pfoot_getup_calls[1] == 3 && pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u) == 1);
                pfoot_state = PFOOT_WALKING;
                pfoot_k1_getup();
                assert(test_pfoot_getup_calls[0] == 2 && !pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u));
                { /* walking by its state, but in a chair that is no post: X4's player holds a position */
                    static unsigned char chair[0x6c00];
                    unsigned char *const p1_was = pslot_p1;
                    const unsigned asked_was = test_pfoot_getup_calls[1],
                                   gone_was = test_pfoot_getup_calls[0];
                    int position = 0;
                    memcpy(&position, pnat_base + PFOOT_POSITION_NONE, 4);
                    ++position;
                    memcpy(chair + PFOOT_POSITION, &position, 4);
                    pslot_p1 = chair;
                    pfoot_k1_getup();
                    assert(test_pfoot_getup_calls[1] == asked_was + 1 &&
                           pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u) == 1);
                    --position;
                    memcpy(chair + PFOOT_POSITION, &position, 4); /* up: withdrawn again */
                    pfoot_k1_getup();
                    assert(test_pfoot_getup_calls[0] == gone_was + 1 &&
                           !pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u));
                    test_pfoot_getup_calls[1] = asked_was;
                    test_pfoot_getup_calls[0] = gone_was;
                    pslot_p1 = p1_was;
                }
                pfoot_state = PFOOT_POST;
                pstk_scope_slot = 2;
                pfoot_k1_getup(); /* inside another slot's scope: untouched */
                assert(test_pfoot_getup_calls[1] == 3 && !pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u));
                pstk_scope_slot = 0;
                pfoot_k1_getup();
                assert(test_pfoot_getup_calls[1] == 4 && pfoot_context_held(PFOOT_GETUP_CONTEXT, 6u) == 1);
                memset(set, 0, 0x30);
                pstk_capture_slot = saved_slot;
                pstk_scope_slot = saved_scope;
                pfoot_state = saved_state;
            }
            {
                uint64_t many = PFOOT_CONTEXT_WALK + 1u;
                memcpy(set + 0x28, &many, 8);
                pfoot_k1_getup(); /* not the shape this reads */
                assert(test_pfoot_getup_calls[1] == 4 && pfoot_k1_getup_unreadable == bad + 1);
                memset(set, 0, 0x30);
            }
            pfoot_getup_request = NULL;
            pfoot_k1_getup();
            assert(test_pfoot_getup_calls[1] == 4); /* not pinned: X4's */
            {
                char out[4096];
                assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " k1_gu="));
            }
            pfoot_getup_request = rq;
            pfoot_context_withdraw = wd;
            memcpy(set, saved, sizeof(saved));
            InterlockedExchange64(&pfoot_k1_getup_asked, asked);
            InterlockedExchange64(&pfoot_k1_getup_withdrawn, gone);
            InterlockedExchange64(&pfoot_k1_getup_unreadable, bad);
        }
        /* The UI's message manager: its player is X4's own singleton; another one (set inside a slot's scope) is put back
         * through X4's own setter, outside any scope only; agreeing or unpinned: nothing. */
        {
            static _Alignas(16) unsigned char root[0x400], controller[0x80], manager[0x80];
            static unsigned char *holder;
            static unsigned char another[16];
            unsigned char *p = root, *before = NULL, *universe = test_pnat_universe, *own = test_pnat_player,
                          *other = another, *now = NULL;
            unsigned char *universe_was = NULL, *own_was = NULL;
            void (*const setter)(void *, void *) = pfoot_ui_set_player;
            const LONG64 fixed_was = pfoot_k1_manager_fixed;
            const unsigned scope = pstk_scope_slot;
            memcpy(&before, region + PFOOT_UI_ROOT, 8);
            memcpy(&universe_was, region + 0x3d198f8u, 8);
            memcpy(&own_was, universe + 0x230, 8);
            memcpy(region + 0x3d198f8u, &universe, 8);
            memcpy(universe + 0x230, &own, 8);
            memset(root, 0, sizeof(root));
            memset(controller, 0, sizeof(controller));
            memset(manager, 0, sizeof(manager));
            holder = controller;
            memcpy(region + PFOOT_UI_ROOT, &p, 8);
            p = (unsigned char *)&holder;
            memcpy(root + PFOOT_UI_HOLDER, &p, 8);
            p = manager;
            memcpy(controller + PFOOT_UI_MANAGER, &p, 8);
            memcpy(manager + PFOOT_UI_MANAGER_PLAYER, &other, 8);
            test_pfoot_mgr_calls = 0;
            pfoot_ui_set_player = test_pfoot_set_player;
            pstk_scope_slot = 0;
            pfoot_k1_manager();
            memcpy(&now, manager + PFOOT_UI_MANAGER_PLAYER, 8);
            assert(test_pfoot_mgr_calls == 1 && now == own && pfoot_k1_manager_fixed == fixed_was + 1);
            pfoot_k1_manager();
            assert(test_pfoot_mgr_calls == 1); /* agrees */
            memcpy(manager + PFOOT_UI_MANAGER_PLAYER, &other, 8);
            pstk_scope_slot = 2;
            pfoot_k1_manager();
            assert(test_pfoot_mgr_calls == 1); /* inside a scope: later */
            pstk_scope_slot = 0;
            pfoot_ui_set_player = NULL;
            pfoot_k1_manager();
            assert(test_pfoot_mgr_calls == 1); /* not pinned: X4's */
            {
                char out[4096];
                assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " k1_mgr="));
            }
            pfoot_ui_set_player = setter;
            pstk_scope_slot = scope;
            memcpy(region + PFOOT_UI_ROOT, &before, 8);
            InterlockedExchange64(&pfoot_k1_manager_fixed, fixed_was);
            memcpy(universe + 0x230, &own_was, 8);
            memcpy(region + 0x3d198f8u, &universe_was, 8);
        }
        /* The UNDOCK key's context: X4's own routine asked again with this client's own player (slot 1: the singleton, slot
         * k: P_k while it has a seat), never as a withdrawal by force, outside any scope only; unpinned: nothing. */
        {
            static _Alignas(16) unsigned char uni[0x400], pl[0x40];
            unsigned char *p = uni, *before = NULL;
            void *own = pl;
            void (*const was)(void *, unsigned char) = pfoot_undock_set;
            const unsigned scope = pstk_scope_slot, slot = pstk_capture_slot;
            memcpy(&before, region + 0x3d198f8u, 8);
            memset(uni, 0, sizeof(uni));
            memcpy(region + 0x3d198f8u, &p, 8);
            memcpy(uni + 0x230, &own, 8);
            pfoot_undock_set = test_pfoot_undock_set;
            pstk_scope_slot = 0;
            pstk_capture_slot = 1;
            test_pfoot_undock_calls = 0;
            test_pfoot_undock_flag = 9;
            pfoot_k1_undock();
            assert(test_pfoot_undock_calls == 1 && test_pfoot_undock_player == own &&
                   !test_pfoot_undock_flag);
            pstk_capture_slot = 2;
            test_pfoot_undock_calls = 0;
            pfoot_k1_undock();
            assert(vpl_slot_player(2)
                           ? (test_pfoot_undock_calls == 1 && test_pfoot_undock_player == vpl_slot_player(2))
                           : !test_pfoot_undock_calls);
            pstk_capture_slot = 1;
            test_pfoot_undock_calls = 0;
            pstk_scope_slot = 2;
            pfoot_k1_undock();
            assert(!test_pfoot_undock_calls); /* inside a scope: later */
            pstk_scope_slot = 0;
            pfoot_undock_set = NULL;
            pfoot_k1_undock();
            assert(!test_pfoot_undock_calls); /* not pinned: X4's */
            {
                char out[4096];
                assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " k1_ud=") &&
                       strstr(out, " k1_lock="));
            }
            pfoot_undock_set = was;
            pstk_scope_slot = scope;
            pstk_capture_slot = slot;
            memcpy(region + 0x3d198f8u, &before, 8);
        }
        /* The UI's half: the controller's first-person flag follows this client's own slot through X4's own two
         * functions; agreeing: nothing; no controller or no functions: nothing. */
        {
            static _Alignas(16) unsigned char root[0x400], controller[0x80];
            static unsigned char *holder;
            const int farmed = pfslot_armed;
            const unsigned char walking = (unsigned char)pfslots[2].walking;
            void (*const f0)(void) = pfoot_fp_ui[0], (*const f1)(void) = pfoot_fp_ui[1];
            unsigned char *p = root, *before = NULL;
            memcpy(&before, region + PFOOT_UI_ROOT, 8);
            const LONG64 ui = pfoot_k1_ui_fixed;
            const int local = pstk_local_active;
            pstk_local_active = 0;
            memset(root, 0, sizeof(root));
            memset(controller, 0, sizeof(controller));
            holder = controller;
            memcpy(region + PFOOT_UI_ROOT, &p, 8);
            p = (unsigned char *)&holder;
            memcpy(root + PFOOT_UI_HOLDER, &p, 8);
            test_pfoot_ui_flag = controller + PFOOT_UI_FP_FLAG;
            test_pfoot_ui_calls[0] = test_pfoot_ui_calls[1] = 0;
            pfoot_fp_ui[0] = test_pfoot_ui_off;
            pfoot_fp_ui[1] = test_pfoot_ui_on;
            pfslot_armed = 1;
            pfslots[2].walking = 1;
            pfoot_k1_ui();
            assert(test_pfoot_ui_calls[1] == 1 && !test_pfoot_ui_calls[0] &&
                   controller[PFOOT_UI_FP_FLAG] == 1 && pfoot_k1_ui_fixed == ui + 1);
            pfoot_k1_ui();
            assert(test_pfoot_ui_calls[1] == 1); /* agrees */
            /* The owner's active choices take the pointer away from the walking controls. Slot 2 still walks.
             * Another slot's choice wheel and the end of one's own both give the local control back. */
            {
                const int saved_armed = cvo_armed;
                const unsigned saved_owner = cvo_owner;
                int (*const saved_state)(int *, int *) = cvo_state;
                cvo_armed = 1;
                cvo_owner = 3;
                cvo_state = test_pfoot_dialog;
                assert(pfoot_walk_controls());
                pfoot_k1_ui();
                assert(controller[PFOOT_UI_FP_FLAG]);
                cvo_owner = 2;
                assert(!pfoot_walk_controls() && pfslot_own_walking());
                pfoot_k1_ui();
                assert(!controller[PFOOT_UI_FP_FLAG]);
                cvo_owner = 0;
                assert(pfoot_walk_controls());
                pfoot_k1_ui();
                assert(controller[PFOOT_UI_FP_FLAG]);
                cvo_armed = saved_armed;
                cvo_owner = saved_owner;
                cvo_state = saved_state;
                test_pfoot_ui_calls[0] = 0;
                test_pfoot_ui_calls[1] = 1;
            }
            pfslots[2].walking = 0;
            pfoot_k1_ui();
            assert(test_pfoot_ui_calls[0] == 1 &&
                   !controller
                           [PFOOT_UI_FP_FLAG]); /* off its feet without flight control (a menu), or slot 1's walk left it on */
            pstk_local_active = 1;
            pfoot_k1_ui();
            assert(test_pfoot_ui_calls[1] == 2 &&
                   controller[PFOOT_UI_FP_FLAG] == 1); /* flying: on, as X4 has it for its own player */
            pfoot_k1_ui();
            assert(test_pfoot_ui_calls[1] == 2);
            pstk_local_active = 0;
            pfoot_k1_ui();
            assert(test_pfoot_ui_calls[0] == 2 &&
                   !controller[PFOOT_UI_FP_FLAG]); /* a menu took its controls: off */
            controller[PFOOT_UI_FP_FLAG] = 1;
            holder = NULL;
            pfoot_k1_ui();
            assert(test_pfoot_ui_calls[0] == 2); /* no controller */
            holder = controller;
            pfoot_fp_ui[0] = NULL;
            pfoot_k1_ui();
            assert(test_pfoot_ui_calls[0] == 2); /* not pinned: X4's */
            /* Client 1: its own walk is X4's player's, not a slot 2..N's; another slot's edge left the flag wrong. */
            {
                const unsigned slot = pstk_capture_slot;
                const int state = pfoot_state, armed = pfoot_armed;
                pfoot_fp_ui[0] = test_pfoot_ui_off;
                pfoot_fp_ui[1] = test_pfoot_ui_on;
                controller[PFOOT_UI_FP_FLAG] = 0;
                const unsigned on = test_pfoot_ui_calls[1], off = test_pfoot_ui_calls[0];
                pstk_capture_slot = 1;
                pfoot_armed = 1;
                pfoot_state = PFOOT_SEATED;
                pstk_local_active = 0;
                pfslots[2].walking = 1;
                pfoot_k1_ui();
                assert(test_pfoot_ui_calls[1] == on &&
                       !controller[PFOOT_UI_FP_FLAG]); /* slot 2 walks: not client 1's */
                pfoot_state = PFOOT_WALKING;
                pfoot_k1_ui();
                assert(test_pfoot_ui_calls[1] == on + 1 &&
                       controller[PFOOT_UI_FP_FLAG] == 1); /* its player walks: on */
                pfoot_state = PFOOT_SEATED;
                pfoot_k1_ui();
                assert(test_pfoot_ui_calls[0] == off + 1 &&
                       !controller[PFOOT_UI_FP_FLAG]); /* seated, no flight control */
                pstk_local_active = 1;
                pfoot_k1_ui();
                assert(test_pfoot_ui_calls[1] == on + 2 &&
                       controller[PFOOT_UI_FP_FLAG] == 1); /* flying: on */
                pstk_local_active = 0;
                controller[PFOOT_UI_FP_FLAG] = 0;
                pstk_capture_slot = slot;
                pfoot_state = state;
                pfoot_armed = armed;
            }
            pfoot_fp_ui[0] = f0;
            pfoot_fp_ui[1] = f1;
            pfslot_armed = farmed;
            pfslots[2].walking = walking;
            memcpy(region + PFOOT_UI_ROOT, &before, 8);
            pstk_local_active = local;
            InterlockedExchange64(&pfoot_k1_ui_fixed, ui);
        }
        /* Client 1: X4's own answers, every edge its slot's; no reconcile. */
        pstk_capture_slot = 1;
        memset(&pstk_build, 0, sizeof(pstk_build));
        fixed = pfoot_k1_fixed;
        pstk_space(0);
        assert(pstk_build.count == 1 && !pfoot_k1_held);
        region[PNAT_CONTEXTS] = 0;
        pfoot_k1_reconcile();
        assert(!region[PNAT_CONTEXTS] && pfoot_k1_fixed == fixed);
        /* Client 1 once slots 2..N can walk: slot 2's stand-up and sit-down run X4's functions in slot 2's scope on this
         * client too. Their SPACE edges are not slot 1's (player 1 kept losing its flight control for as long as player 2
         * walked); the pass sets the enabled byte again and X4's refresh gives the contexts back, that edge unrecorded
         * as well. Slot 1's own edges, outside any scope, are recorded as before. */
        {
            const int farmed = pfslot_armed;
            unsigned char *const pc = pnat_controller;
            const LONG64 en = pfoot_k1_enabled, ig = pfoot_k1_ignored, fx = pfoot_k1_fixed;
            const LONG64 tn = pfoot_k1_turned;
            const unsigned scope = pstk_scope_slot;
            void *(*const lookup)(void *) = pnat_fn.controller;
            pfslot_armed = 1;
            pnat_controller = (unsigned char *)test_pnat_controller;
            memset(&pstk_build, 0, sizeof(pstk_build));
            region[PFOOT_CONTROLS_ENABLED] = 1;
            pnat_fn.controller = test_pfoot_controller_of;
            test_pfoot_canon_controller = test_pnat_controller;
            *(uint32_t *)(region + PNAT_COUNTER) = 0;
            pstk_scope_slot = 2;
            pstk_space(0);
            pstk_scope_slot = 0;
            assert(!pstk_build.count && pfoot_k1_held == 1 && pfoot_k1_ignored == ig + 1);
            region[PFOOT_CONTROLS_ENABLED] = 0;
            region[PNAT_CONTEXTS] = 0;
            pfoot_k1_reconcile();
            assert(region[PFOOT_CONTROLS_ENABLED] == 1 && pfoot_k1_enabled == en + 1 &&
                   pfoot_k1_turned == tn);
            pstk_space(1);
            assert(!pstk_build.count && !pfoot_k1_held);
            /* X4 tells of the change at its next input poll, outside the scope: slot 1 holds its controls, they are enabled,
             * no menu: not its own; its byte still said "requested" (slot 2's scope had its own), turned for X4's refresh. */
            region[PNAT_CONTEXTS] = 1;
            pstk_space(0);
            assert(!pstk_build.count && pfoot_k1_held == 1);
            region[PNAT_CONTEXTS] = 1;
            {
                const unsigned refreshes = test_pnat_refreshes;
                pfoot_k1_reconcile();
                assert(pfoot_k1_turned == tn + 1 && test_pnat_refreshes == refreshes + 1 &&
                       pfoot_k1_held == 1);
            }
            pstk_space(1);
            assert(!pstk_build.count && !pfoot_k1_held);
            *(uint32_t *)(region + PNAT_COUNTER) = 1;
            pstk_space(0);
            assert(pstk_build.count == 1); /* a menu on this client: its own */
            *(uint32_t *)(region + PNAT_COUNTER) = 0;
            pstk_space(1);
            assert(pstk_build.count == 2 && !pfoot_k1_held);
            test_pfoot_seat_under_map(); /* slot 2 sits down under slot 1's open map */
            /* Slot 2 sits down while slot 1 walks (X4's player has no PlayerController): the on edge is not slot 1's, the
             * pass clears the byte the seat set and withdraws; slot 1's own stand-up (its controller gone) is recorded. */
            pnat_controller = NULL;
            test_pfoot_canon_controller = NULL;
            pstk_space(1);
            assert(pstk_build.count == 2 && pfoot_k1_held == -1);
            pfoot_k1_reconcile();
            assert(!region[PFOOT_CONTROLS_ENABLED]);
            pstk_space(0);
            assert(pstk_build.count == 2 && !pfoot_k1_held);
            region[PFOOT_CONTROLS_ENABLED] = 0;
            pstk_space(0);
            assert(pstk_build.count == 3 && !pstk_build.events[2].value && !pfoot_k1_held);
            /* 7 Dec (a refit at a wharf): client 1, slot 1 docked in its seat (no PlayerController): an on edge not
             * its own leaves the byte set; slot 1 seated with X4's own PlayerController and the byte clear (the undocking
             * after that, or a save that carried it): set again; X4's lookup without that controller (its stand-up): clear. */
            {
                const int st = pfoot_state;
                const LONG64 en2 = pfoot_k1_enabled;
                pfoot_state = PFOOT_DOCKED;
                pnat_controller = NULL;
                test_pfoot_canon_controller = NULL;
                region[PFOOT_CONTROLS_ENABLED] = 1;
                pfoot_k1_held = -1;
                pfoot_k1_reconcile();
                assert(region[PFOOT_CONTROLS_ENABLED] == 1 && pfoot_k1_enabled == en2);
                pfoot_k1_held = 0;
                pfoot_state = PFOOT_SEATED;
                pnat_controller = (unsigned char *)test_pnat_controller;
                region[PFOOT_CONTROLS_ENABLED] = 0;
                pfoot_k1_reconcile();
                assert(!region[PFOOT_CONTROLS_ENABLED] && pfoot_k1_enabled == en2);
                test_pfoot_canon_controller = test_pnat_controller;
                *(uint32_t *)(region + PNAT_COUNTER) = 0;
                {
                    const int focus = pstk_focus_forced;
                    pstk_focus_forced = -1; /* the window not active: waits */
                    pfoot_k1_reconcile();
                    assert(!region[PFOOT_CONTROLS_ENABLED] && pfoot_k1_enabled == en2);
                    pstk_focus_forced = 1;
                    pfoot_k1_reconcile();
                    assert(region[PFOOT_CONTROLS_ENABLED] == 1 && pfoot_k1_enabled == en2 + 1);
                    pstk_focus_forced = focus;
                }
                pfoot_k1_reconcile();
                assert(pfoot_k1_enabled == en2 + 1); /* set: nothing more */
                pfoot_state = st;
                pfoot_k1_held = 0;
                pnat_controller = NULL;
                test_pfoot_canon_controller = NULL;
            }
            {
                char out[4096];
                assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " k1_en="));
            }
            pfslot_armed = farmed;
            pnat_controller = pc;
            pstk_scope_slot = scope;
            region[PFOOT_CONTROLS_ENABLED] = 1;
            memset(&pstk_build, 0, sizeof(pstk_build));
            pnat_fn.controller = lookup;
            InterlockedExchange64(&pfoot_k1_turned, tn);
            InterlockedExchange64(&pfoot_k1_enabled, en);
            InterlockedExchange64(&pfoot_k1_ignored, ig);
            InterlockedExchange64(&pfoot_k1_fixed, fx);
        }
        memset(&pstk_build, 0, sizeof(pstk_build));
        pstk_capturing = capturing;
        pstk_capture_slot = slot;
        pslots[2].controller = saved_controller;
        pslots[2].seated = saved_seated;
        region[PNAT_CONTEXTS] = 1;
        pfoot_fp_refresh = NULL;
    }
    /* Already up: the button does not post a second GetUpEvent. */
    {
        uint64_t ret = 7;
        assert(!pfoot_claim_decide(pfoot_getup_index, NULL, &ret) && !ret && pfoot_getups_claimed == 1);
    }
    {
        static char row[8192];
        assert(pnat_status(row, sizeof(row)) && strstr(row, " foot=") &&
               strstr(row, " foot_state=2 foot_on=1 ") && strstr(row, " getup=1/1 ") &&
               strstr(row, " pick_refused=1 ") && strstr(row, " foot_entries=3/1 k1=2/2"));
    }
    /* stop+1: the vector entry is X4's again. */
    pilot_stop = 40;
    assert(test_pfoot_pass(41, NULL) && !pfoot_installed && pfoot_restored &&
           test_pfoot_vector[3] == (void *)test_pfoot_context_original &&
           test_pfoot_vector[4] == (void *)test_pfoot_context_original &&
           test_pfoot_vector[5] == (void *)test_pfoot_context_original);
    /* After the window X4's callback runs untouched. */
    test_pstk_call_count = 0;
    pfoot_context((int)PFOOT_CONTEXT, 0);
    assert(test_pstk_count('F') == 1);
    /* Walking bank canonicalization at install(): stale FIRST_PERSON=1 and player +0x6a0d=1 from a prior
     * in-place resync round or pre-window focus asymmetry are cleared to 0 (matching pfoot_on == 0) while
     * client-local CONTEXTS_REQUESTED, SEAT_COUNT and input +0x9063 stay untouched; a focused slot 1
     * walking start emits an initial SPACE / CONTEXT_FIRST_PERSON / 1 edge so replay turns both clients on. */
    {
        uint32_t seat_count = 2;
        double tap = 0.0;
        pfoot_on = 0;
        pfoot_state = PFOOT_WALKING;
        pfoot_local_fp = -1;
        memset(&pstk_build, 0, sizeof(pstk_build));
        region[PFOOT_ACTIVE] = 1;
        region[PFOOT_FP_REQUESTED] = 1;
        memcpy(region + PFOOT_COUNTER, &seat_count, 4);
        region[PFOOT_BANK + 0x4b] = 1;
        test_pnat_player[PFOOT_PLAYER_FLAG] = 1;
        input[PFOOT_INPUT_FLAG] = 0;
        assert(pfoot_pass() && pfoot_installed && !region[PFOOT_ACTIVE] && !region[PFOOT_BANK + 0x4b] &&
               !test_pnat_player[PFOOT_PLAYER_FLAG] && region[PFOOT_FP_REQUESTED] == 1 &&
               !memcmp(region + PFOOT_COUNTER, &seat_count, 4) && !pfoot_local_fp && !pstk_build.count);
        memcpy(&tap, region + PFOOT_TAP_TIME, 8);
        assert(tap == -1.0);
        const uint64_t hash_unfocused = pfoot_bank_hash();
        pfoot_uninstall();
        assert(!pfoot_installed && pfoot_restored);
        /* Focused slot 1 walking start: bank & player flag canonicalized to 0 (identical hash), local_fp=1,
         * and initial FIRST_PERSON=1 edge emitted into slot 1's capture buffer. */
        const LONG64 rec_before = pfoot_edges_recorded;
        region[PFOOT_ACTIVE] = 1;
        test_pnat_player[PFOOT_PLAYER_FLAG] = 1;
        input[PFOOT_INPUT_FLAG] = 1;
        pstk_capturing = 1;
        pstk_capture_slot = 1;
        assert(pfoot_pass() && pfoot_installed && !region[PFOOT_ACTIVE] &&
               !test_pnat_player[PFOOT_PLAYER_FLAG] && pfoot_local_fp == 1 &&
               pfoot_bank_hash() == hash_unfocused && pstk_build.count == 1 &&
               pstk_build.events[0].kind == PSTK_SPACE && pstk_build.events[0].id == PFOOT_CONTEXT &&
               pstk_build.events[0].value == 1 && pfoot_edges_recorded == rec_before + 1);
        pfoot_uninstall();
        assert(!pfoot_installed && pfoot_restored);
        memset(&pstk_build, 0, sizeof(pstk_build));
        input[PFOOT_INPUT_FLAG] = 0;
        region[PFOOT_FP_REQUESTED] = 0;
        memset(region + PFOOT_COUNTER, 0, 4);
        /* A late joiner beside a walking player 1 (pilot_join_modules/hands.h): the bank and the context that came with
         * the package are still there after the first pass, which would begin them anew. */
        pjoin_b1 *const b = &pjoin_b1_rx;
        const pjoin_b1 kept = *b;
        const int seen = pjoin_b1_seen;
        unsigned char bank[PFOOT_BANK_SIZE];
        pstk_capture_slot = 2;
        memset(b, 0, sizeof(*b));
        b->tick = 40;
        b->walks = b->foot_on = 1;
        memset(b->walk, 0x31, sizeof(b->walk));
        b->walk[PFOOT_ACTIVE - PFOOT_BANK] = 1;
        pjoin_b1_seen = 1;
        pjoin_b1_apply();
        assert(pfoot_installed && pfoot_on == 1 && test_pnat_player[PFOOT_PLAYER_FLAG] == 1);
        memcpy(bank, region + PFOOT_BANK, sizeof(bank));
        assert(bank[PFOOT_ACTIVE - PFOOT_BANK] == 1 && bank[PFOOT_TAP_TIME - PFOOT_BANK] == 0x31 &&
               bank[PFOOT_COUNTER - PFOOT_BANK] == 0 && !bank[PFOOT_FP_REQUESTED - PFOOT_BANK]);
        assert(pfoot_pass() && !memcmp(bank, region + PFOOT_BANK, sizeof(bank)) && pfoot_on == 1);
        pfoot_uninstall();
        pfoot_on = 0;
        *b = kept;
        pjoin_b1_seen = seen;
        test_pnat_player[PFOOT_PLAYER_FLAG] = 0;
        memset(region + PFOOT_BANK, 0, sizeof(bank));
    }
    pnat_armed = 0;
    pnat_mode = 0;
    pstk_capturing = 0;
    pstk_slot = 0;
    pilot_stock_slots = 0;
    pstk_slot_mask = 0;
    pstk_capture_slot = 0;
    pnat_stage = "off";
    pnat_failed = 0;
    pnat_fail_stage = NULL;
    pfoot_armed = 0;
    pfoot_reset_state();
    pfoot_stage = "off";
    pfoot_installed = 0;
    pfoot_restored = 1;
    pfoot_entries = 0;
    pfoot_entries_late = 0;
    uiguard_unclaim(NULL);
    pfoot_getup_index = UINT_MAX;
    pfoot_context_original = NULL;
    memset(pfoot_handler_ptrs, 0, sizeof(pfoot_handler_ptrs));
    /* K3: the look step's site on a stand-in: patched once, intact, restored; other bytes there refuse; no site, no patch.
     * While it is in, the capture asks this process's device state (none of it set here: a value is held back). */
    {
        static unsigned char site[16];
        uint64_t v = PFOOT_LOOK_ORIGINAL, now = 0;
        memcpy(site + 3, &v, 8);
        pfoot_look_site = site + 3;
        assert(pfoot_look_record() && pfoot_look_install() && pfoot_look_patched && pfoot_look_intact() &&
               (memcpy(&now, site + 3, 8), now == PFOOT_LOOK_PATCHED) && pfoot_look_install());
        {
            const LONG64 held = pfoot_look_held;
            assert(!pfoot_look_device() && !pfoot_look_record() && pfoot_look_held == held + 1);
            InterlockedExchange64(&pfoot_look_held, held);
        }
        site[4] ^= 1;
        assert(!pfoot_look_intact() && !pfoot_look_uninstall() && pfoot_look_patched);
        site[4] ^= 1;
        assert(pfoot_look_uninstall() && !pfoot_look_patched);
        memcpy(&now, site + 3, 8);
        assert(now == PFOOT_LOOK_ORIGINAL && pfoot_look_record());
        site[3] ^= 1;
        assert(!pfoot_look_install() && !pfoot_look_patched);
        pfoot_look_site = NULL;
        assert(pfoot_look_install() && !pfoot_look_patched && pfoot_look_intact() && pfoot_look_uninstall());
        /* the jump's length in every build: GOG's look step has one question less to jump over */
        const unsigned build = x4_build;
        for (x4_build = 0; x4_build < X4_BUILDS; x4_build++) {
            assert(test_look_jump_right(PFOOT_LOOK_PATCHED));
        }
        x4_build = build;
    }
    uiguard_tab = saved_tab;
    uiguard_count = saved_count;
    uiguard_armed = saved_guard;
    uiguard_groups = saved_groups;
    pilot_armed = 0;
    pilot_suppress = 0;
    pilot_source = 0;
    pilot_slot_count = 0;
    pilot_delay = 0;
    pilot_controls_owned = 0;
    pilot_failures = 0;
    pilot_start = pilot_stop = 0;
    pilot_stage = "off";
    memset(pilot_slots, 0, sizeof(pilot_slots));
    stats.issued = saved_issued;
    stats.slot = saved_slot;
    memcpy(pstk_handler_ptrs, saved_ptrs, sizeof(saved_ptrs));
    pstk_fn = saved_pstk;
    ui_thread = saved_ui_thread;
    pstk_aim_tick = 0;
    pstk_aim_valid_replay = 0;
    pstk_aim_installed = 0;
    InterlockedExchange(&pstk_aim_on, 0);
    pview_fn = saved_view;
    if (pview_page) {
        unwind_page_free(pview_page, PVIEW_PAGE);
        VirtualFree(pview_page, 0, MEM_RELEASE);
        pview_page = NULL;
    }
    pview_installed = 0;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        InterlockedExchange64(&pview_state[i], 0);
    }
    memset(test_pnat_universe + 0x3d0, 0, 8);
    pnat_base = saved_image_base;
    pnat_fn = saved_fns;
    VirtualFree(region, 0, MEM_RELEASE);
    printf("pilot foot: walking ids/GET_UP/mouselook split in the record, FIRST_PERSON edge, GetUp claim, walking pass, grace, adoption, receipt, fail-closed tests PASS\n");
}
/* The walking diagnostic (pfoot_diag): the bank as hashed, the FPC blocks, the parent, the client-local values. */
static void test_pilot_foot_diag(void) {
    unsigned char *saved_base = pnat_base;
    int saved_armed = pfoot_armed;
    unsigned saved_state = pfoot_state;
    int saved_on = pfoot_on;
    unsigned char *region = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(region);
    pnat_base = region;
    static __attribute__((aligned(16))) unsigned char universe[0x400], player[0x400], fpc[0x300],
            parent[0x80], camera[0x900], input[0x9100], tree[3][0x30], manager[0xc0];
    memset(universe, 0, sizeof(universe));
    memset(player, 0, sizeof(player));
    memset(fpc, 0, sizeof(fpc));
    memset(parent, 0, sizeof(parent));
    memset(camera, 0, sizeof(camera));
    memset(input, 0, sizeof(input));
    memset(tree, 0, sizeof(tree));
    memset(manager, 0, sizeof(manager));
    unsigned char *p;
    p = universe;
    memcpy(region + 0x3d198f8u, &p, 8);
    p = player;
    memcpy(universe + 0x230, &p, 8);
    p = camera;
    memcpy(universe + 0x3d0, &p, 8);
    p = fpc;
    memcpy(player + 0x200, &p, 8);
    p = parent;
    memcpy(player + 0x70, &p, 8);
    {
        void *vt = region + PFOOT_FPC_VTABLE;
        memcpy(fpc, &vt, 8);
    }
    fpc[0x20] = 0xab;
    fpc[0x88] = 0x11;
    fpc[0x100] = 0x22;
    fpc[0x19f] = 0x33;
    fpc[0x2e0] = 1;
    p = input;
    memcpy(region + 0x6cf1560u, &p, 8);
    input[0x9053] = 1;
    /* The sensitivity map: header, root = FP_PITCH 0xe with FP_YAW 0xd on its left. */
    unsigned char *header = input + 0x6380;
    p = tree[0];
    memcpy(header + 8, &p, 8);
    {
        int k = 0xe;
        float v = 2.5f;
        memcpy(tree[0] + 0x1c, &k, 4);
        memcpy(tree[0] + 0x20, &v, 4);
    }
    p = tree[1];
    memcpy(tree[0] + 8, &p, 8);
    {
        int k = 0xd;
        float v = 0.75f;
        memcpy(tree[1] + 0x1c, &k, 4);
        memcpy(tree[1] + 0x20, &v, 4);
    }
    {
        float v = 0;
        assert(pfoot_sensitivity(input, 0xd, &v) && v == 0.75f && pfoot_sensitivity(input, 0xe, &v) &&
               v == 2.5f && !pfoot_sensitivity(input, 0xf, &v));
    }
    region[PFOOT_BANK] = 0x5a;
    region[PFOOT_FP_REQUESTED] = 1;
    region[PFOOT_COUNTER] = 7; /* this client's own: printed as zero */
    {
        uint32_t one = 1;
        memcpy(camera + 0x868, &one, 4);
        memcpy(region + 0x38f4ee0u, &one, 4);
    }
    char out[4096];
    int n = pfoot_diag(out, sizeof(out));
    assert(n > 0 && (size_t)n == strlen(out));
    {
        const char *b = strstr(out, " foot_bank=5a");
        assert(b);
        b += 11;
        unsigned hex = 0;
        while ((b[hex] >= '0' && b[hex] <= '9') || (b[hex] >= 'a' && b[hex] <= 'f')) {
            ++hex;
        }
        assert(hex == 2 * PFOOT_BANK_SIZE);
        assert(b[2 * (PFOOT_FP_REQUESTED - PFOOT_BANK)] == '0' &&
               b[2 * (PFOOT_FP_REQUESTED - PFOOT_BANK) + 1] == '0' &&
               b[2 * (PFOOT_COUNTER - PFOOT_BANK) + 1] == '0');
    }
    {
        const char *f = strstr(out, " foot_fpc=ab");
        assert(f);
        f += 10;
        assert(f[0x80] == '/' && f[0x81 + 0x10] == '1' && f[0x81 + 0x11] == '1' && f[0x81 + 0xc0] == '/' &&
               f[0x81 + 0xc1] == '2' && f[0x81 + 0xc1 + 0x13e] == '3' &&
               !strncmp(f + 0x81 + 0xc1 + 0x140, "/01 ", 4));
    }
    assert(strstr(
            out, " foot_parent=0000000000000000/2 foot_locals=ext:1/cut:0/dev:1,0,0,0/sens:0.75,2.5/view:1"));
    /* Another controller class: no blocks; no sensitivities set. */
    {
        void *vt = region + 0x1234;
        memcpy(fpc, &vt, 8);
    }
    memset(header + 8, 0, 8);
    assert(pfoot_diag(out, sizeof(out)) > 0 && strstr(out, " foot_fpc=- ") && strstr(out, "/sens:-,-/"));
    /* In the status only while slot 1 is off its seat or its context is on. */
    pfoot_armed = 1;
    pfoot_state = PFOOT_SEATED;
    pfoot_on = 0;
    assert(pfoot_status(out, sizeof(out)) > 0 && !strstr(out, " foot_bank="));
    pfoot_state = PFOOT_WALKING;
    assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " foot_bank=") && strstr(out, " foot_locals="));
    assert(!pfoot_diag(out, 512)); /* a short buffer prints nothing */
    pfoot_armed = saved_armed;
    pfoot_state = saved_state;
    pfoot_on = saved_on;
    pnat_base = saved_base;
    VirtualFree(region, 0, MEM_RELEASE);
    printf("pilot foot diagnostic: bank as hashed, FPC blocks, parent, client-local values, sensitivity map, gating tests PASS\n");
}
/* The run's double-tap clock (pfoot_replay_state; report 14). d7d3b0's case 0x1a as X4 has it (d7d48f..d7d4e4): MD's input
 * lock, the forward byte, and on a press e9f90's real time (read under the time lock) into 0x38f4e70, the run flag 0x38f4e79
 * set when the press before is less than 0.4 s older. Two clients are one region run twice with their own real time: the
 * boot's at tick 0 (df2b's relay rows: 5.679268966666667 and 5.507744466666668, game 7.083) plus the fixed dt per tick,
 * accumulated as FrameTick does (tick 3903 gives df2b's 135.77926896666153 and 135.60774446666156 exactly). */
static CRITICAL_SECTION test_pfoot_time_cs;
static double test_pfoot_session;
static int test_pfoot_session_ok = 1, test_pfoot_lock_depth, test_pfoot_forward_calls,
           test_pfoot_forward_throw;
static double test_pfoot_seen;
static int test_pfoot_time(double *now) {
    *now = test_pfoot_session;
    return test_pfoot_session_ok;
}
static void test_pfoot_forward(int id, unsigned char active) {
    assert(id == 0x1a);
    ++test_pfoot_forward_calls;
    if (pnat_base[0x38f4dc8u]) {
        return; /* MD's input lock */
    }
    pnat_base[0x38f4e8bu] = active;
    if (!active) {
        return;
    }
    double now, last;
    EnterCriticalSection(&test_pfoot_time_cs); /* e9f90 */
    memcpy(&now, pnat_base + PFOOT_REAL_TIME, 8);
    test_pfoot_lock_depth = (int)test_pfoot_time_cs.RecursionCount;
    LeaveCriticalSection(&test_pfoot_time_cs);
    test_pfoot_seen = now;
    memcpy(&last, pnat_base + PFOOT_TAP_TIME, 8);
    memcpy(pnat_base + PFOOT_TAP_TIME, &now, 8);
    if (last + 0.4 > now) {
        pnat_base[0x38f4e79u] = 1;
    }
    if (test_pfoot_forward_throw) {
        RaiseException(0xe0464f54, 0, 0, NULL);
    }
}
/* One client: the bank reset (d7d6c0's half), presses of slot 1's forward key replayed at ticks a and b (released between);
 * the walking bank hash, e70 and the run flag after. */
typedef struct {
    uint64_t hash;
    double tap;
    unsigned char run;
} test_pfoot_walk;
static test_pfoot_walk test_pfoot_client(unsigned char *states, double real0, uint64_t a, uint64_t b) {
    const double dt = 1.0 / 30.0;
    double real = real0, game = 7.083;
    memset(pnat_base + PFOOT_BANK, 0, PFOOT_BANK_SIZE);
    {
        double minus = -1.0;
        memcpy(pnat_base + PFOOT_TAP_TIME, &minus, 8);
    }
    pnat_base[PFOOT_ACTIVE] = 1;
    for (uint64_t t = 1; t <= b; t++) {
        real += dt;
        game += dt;
        if (t != a && t != b && t != a + 1) {
            continue;
        }
        memcpy(pnat_base + PFOOT_REAL_TIME, &real, 8);
        test_pfoot_session = game;
        pstk_replay_walk(states, PSTK_STATE, 0x1a, t == a + 1 ? 0u : 1u);
        double back;
        memcpy(&back, pnat_base + PFOOT_REAL_TIME, 8);
        assert(back == real); /* this process's real time is back */
    }
    test_pfoot_walk w;
    w.hash = pfoot_bank_hash();
    memcpy(&w.tap, pnat_base + PFOOT_TAP_TIME, 8);
    w.run = pnat_base[0x38f4e79u];
    return w;
}
static void test_pilot_foot_clock(void) {
    unsigned char *saved_base = pnat_base;
    pnat_fns saved_fns = pnat_fn;
    int saved_armed = pfoot_armed;
    const void *saved_ptrs[3];
    memcpy(saved_ptrs, pfoot_handler_ptrs, sizeof(saved_ptrs));
    CRITICAL_SECTION *saved_lock = pfoot_time_lock;
    unsigned saved_nodes = test_pnat_node_count;
    LONG64 saved_failures = pilot_failures, saved_async = pnat_async_failures;
    unsigned char *region = VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(region);
    pnat_base = region;
    pnat_fn.time = test_pfoot_time;
    InitializeCriticalSection(&test_pfoot_time_cs);
    static __attribute__((aligned(16))) unsigned char states[0x40];
    {
        pnat_node *h = (pnat_node *)states;
        memset(h, 0, 0x40);
        h->parent = h;
    }
    test_pnat_insert(states, 0x1a,
                     (void *)test_pfoot_forward); /* a fresh node; the count is put back at the end */
    pfoot_handler_ptrs[0] = (void *)test_pfoot_forward;
    const double c1 = 5.679268966666667, c2 = 5.507744466666668;
    /* Before (the module's replay without the session clock: X4's real time): df2b. One press at 3903: 0x38f4e70 is each
     * client's real time, the bank hash parts (|W2.1 from 3903). Presses at 7498 and 7510 (0.4 s apart): the run flag on
     * client 2 only. */
    pfoot_armed = 0;
    pfoot_time_lock = NULL;
    {
        test_pfoot_walk a = test_pfoot_client(states, c1, 3903, 3903),
                        b = test_pfoot_client(states, c2, 3903, 3903);
        assert(a.tap == 135.77926896666153 && b.tap == 135.60774446666156 && a.hash != b.hash && !a.run &&
               !b.run);
        a = test_pfoot_client(states, c1, 7498, 7510);
        b = test_pfoot_client(states, c2, 7498, 7510);
        assert(!a.run && b.run && a.hash != b.hash);
    }
    /* With the session clock: the same bank on both, e70 the game time of the press; the run flag from the session's 0.4 s. */
    pfoot_armed = 1;
    pfoot_time_lock = &test_pfoot_time_cs;
    {
        LONG64 calls = pfoot_clock_calls;
        test_pfoot_walk a = test_pfoot_client(states, c1, 3903, 3903),
                        b = test_pfoot_client(states, c2, 3903, 3903);
        assert(a.tap == b.tap && a.tap == test_pfoot_session && a.hash == b.hash && !a.run && !b.run);
        assert(pfoot_clock_calls == calls + 2 &&
               test_pfoot_lock_depth == 2); /* the lock held around the call; e9f90 enters again */
        a = test_pfoot_client(states, c1, 7498, 7510);
        b = test_pfoot_client(states, c2, 7498, 7510);
        assert(a.hash == b.hash && a.run == b.run && !a.run);
        a = test_pfoot_client(states, c1, 7498, 7507);
        b = test_pfoot_client(states, c2, 7498, 7507); /* 0.3 s: a run on both */
        assert(a.hash == b.hash && a.run && b.run);
    }
    /* Only X4's walking state handler: another handler of the same id gets X4's real time; another kind is not taken. */
    {
        assert(pfoot_replay_clock(PSTK_STATE, (void *)test_pfoot_forward) &&
               !pfoot_replay_clock(PSTK_RANGE, (void *)test_pfoot_forward) &&
               !pfoot_replay_clock(PSTK_STATE, (void *)test_pfoot_state) &&
               !pfoot_replay_clock(PSTK_STATE, NULL));
        pfoot_armed = 0;
        assert(!pfoot_replay_clock(PSTK_STATE, (void *)test_pfoot_forward));
        pfoot_armed = 1;
    }
    /* A handler that faults: the real time is back and the lock free before the exception leaves the call. */
    {
        double real = 42.5;
        memcpy(region + PFOOT_REAL_TIME, &real, 8);
        test_pfoot_session = 99.0;
        test_pfoot_forward_throw = 1;
        int caught = 0;
        __try {
            pstk_replay_walk(states, PSTK_STATE, 0x1a, 1u);
        } __except (GetExceptionCode() == 0xe0464f54 ? EXCEPTION_EXECUTE_HANDLER
                                                     : EXCEPTION_CONTINUE_SEARCH) {
            caught = 1;
        }
        test_pfoot_forward_throw = 0;
        double back;
        memcpy(&back, region + PFOOT_REAL_TIME, 8);
        assert(caught && back == 42.5 && test_pfoot_seen == 99.0 && !test_pfoot_time_cs.OwningThread &&
               test_pfoot_time_cs.RecursionCount == 0);
    }
    /* No session clock: nothing runs, the module stops (185, foot_clock). */
    {
        int calls = test_pfoot_forward_calls;
        test_pfoot_session_ok = 0;
        pnat_fail_stage = NULL;
        pnat_failed = 0;
        pfoot_failed = 0;
        pstk_replay_walk(states, PSTK_STATE, 0x1a, 1u);
        assert(test_pfoot_forward_calls == calls && pfoot_failed && !strcmp(pfoot_why, "foot_clock") &&
               pnat_failed && !strcmp(pnat_fail_stage, "foot_clock"));
        test_pfoot_session_ok = 1;
        pfoot_failed = 0;
        pfoot_why = "-";
        pfoot_stage = "off";
        pnat_failed = 0;
        pnat_fail_stage = NULL;
    }
    /* The status names the calls. */
    {
        char out[4096];
        assert(pfoot_status(out, sizeof(out)) > 0 && strstr(out, " foot_clock="));
    }
    pilot_failures = saved_failures;
    pnat_async_failures = saved_async;
    DeleteCriticalSection(&test_pfoot_time_cs);
    test_pnat_node_count = saved_nodes;
    pfoot_time_lock = saved_lock;
    memcpy(pfoot_handler_ptrs, saved_ptrs, sizeof(saved_ptrs));
    pfoot_armed = saved_armed;
    pnat_fn = saved_fns;
    pnat_base = saved_base;
    VirtualFree(region, 0, MEM_RELEASE);
    printf("pilot foot clock: the double-tap's real time is the session's in the replay (df2b's split and a one-sided run before), lock held, fault, no clock tests PASS\n");
}
/* The facts on the pinned image: the registrations and the vector push of 9ed1f0, the walking bank the handlers write,
 * the context callback, the GetUp export and 71bac0's GET_UP case posting the same event, the frame's FPC update. */
static void test_pilot_foot_image(const char *path) {
    FILE *f = fopen(path, "rb");
    assert(f);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && nt.Signature == IMAGE_NT_SIGNATURE &&
           nt.FileHeader.NumberOfSections <= 32);
    assert(fread(sections, sizeof(*sections), nt.FileHeader.NumberOfSections, f) ==
           nt.FileHeader.NumberOfSections);
    unsigned char *mapped =
            VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    assert(mapped);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        if (sections[i].SizeOfRawData) {
            assert(!fseek(f, sections[i].PointerToRawData, SEEK_SET));
            unsigned size = sections[i].SizeOfRawData < sections[i].Misc.VirtualSize
                                    ? sections[i].SizeOfRawData
                                    : sections[i].Misc.VirtualSize;
            assert(fread(mapped + sections[i].VirtualAddress, 1, size, f) == size);
        }
    }
    fclose(f);
    unsigned char *saved_image = image;
    image = mapped;
    pfoot_pins_checked = 0;
    assert(pfoot_pins());
    /* K3: the look step's site in the image is what the patch expects, and the jump lands on the FPC's own test */
    {
        uint64_t at = 0;
        memcpy(&at, X4P(PFOOT_LOOK_SITE), 8);
        assert(at == PFOOT_LOOK_ORIGINAL && !memcmp(X4P(0xd7f340u), "\x80\xbb\xe0\x02\x00\x00\x00", 7) &&
               test_look_jump_lands(PFOOT_LOOK_SITE, PFOOT_LOOK_PATCHED));
    }
    /* players/ui_reload_hold.h: the frame update's test of the UI reload flag is what the hold expects (je 9fe771 over
     * the call of the reload ab1c40, the flag's clear after it), its pin holds. */
    {
        uint64_t at = 0;
        int32_t rel = 0;
        memcpy(&at, X4P(UIRH_JUMP), 8);
        memcpy(&rel, X4P(UIRH_JUMP) + 3, 4);
        assert(at == UIRH_ORIGINAL && X4REL(UIRH_JUMP + 7u, rel) == 0xab1c40u &&
               hash_ok(X4P(UIRH_PIN), UIRH_PIN_SIZE, UIRH_PIN_SHA));
        memcpy(&rel, X4P(0x9fe75cu), 4);
        assert(X4P(0x9fe75a)[0] == 0x80 && X4P(0x9fe75b)[0] == 0x3d && X4REL(0x9fe761u, rel) == UIRH_FLAG);
    }
/* RIP-relative targets read in the code the pins hold. */
#define TPF_RIP(at, len) ((unsigned)X4REL((at) + (len), *(int32_t *)(X4B(mapped, (at) + (len) - 4))))
    assert(X4B(mapped, 0x9ed389)[0] == 0x48 && X4B(mapped, 0x9ed38a)[0] == 0x8d &&
           TPF_RIP(0x9ed389, 7) == PFOOT_CONTEXT_RVA); /* lea rax,d7d6c0: the vector push */
    assert(X4B(mapped, 0x9ed395)[0] == 0x48 && TPF_RIP(0x9ed395, 7) == 0x6cf1560u &&
           X4B(mapped, 0x9ed3a0)[0] == 0x48 &&
           X4B(mapped, 0x9ed3a3)[0] == 0x10); /* the input object's +0x10 */
    assert(X4B(mapped, 0x9ed2e4 - 0x0f)[0] == 0x4c && TPF_RIP(0x9ed2d5, 7) == PFOOT_STATE_HANDLER &&
           *(uint32_t *)(X4B(mapped, 0x9ed2dc) + 1) == 0x23u); /* FP_WALK -> d7d3b0 */
    assert(TPF_RIP(0x9ed339, 7) == PFOOT_RANGE_HANDLER &&
           *(uint32_t *)(X4B(mapped, 0x9ed340) + 1) == 0xfu); /* FP_WALK range -> d7d5c0 */
    assert(X4B(mapped, 0xd7d6c4)[0] == 0x83 && X4B(mapped, 0xd7d6c5)[0] == 0xf9 &&
           X4B(mapped, 0xd7d6c6)[0] == 0x0d); /* cmp ecx,0xd */
    assert(TPF_RIP(0xd7d6e4, 6) == PFOOT_ACTIVE); /* mov [0x38f4e7d],dl */
    assert(TPF_RIP(0xd7d3ed, 6) == 0x38f4e84u && TPF_RIP(0xd7d49c, 6) == 0x38f4e8bu); /* the bank */
    assert(TPF_RIP(0xd7d4cb, 8) == 0x38f4e70u);
    /* The double-tap clock (report 14): case 0x1a (jump table d7d540/d7d574) is d7d48f; a press calls e9f90 (d7d4aa), which
     * reads the real time 0x6b60e40 between EnterCriticalSection and LeaveCriticalSection of 0x6b60e10; the old press time
     * plus 0.4 (0x2cbe7c0) against the new one sets 0x38f4e79. */
    assert(x4_rva900(*(uint32_t *)(X4B(mapped, 0xd7d540) + 4 * X4B(mapped, 0xd7d574)[0])) == 0xd7d48fu &&
           X4B(mapped, 0xd7d4aa)[0] == 0xe8 &&
           (unsigned)(X4REL(0xd7d4af, *(int32_t *)(X4B(mapped, 0xd7d4ab)))) == 0xe9f90u);
    assert(TPF_RIP(0xd7d4af, 8) == PFOOT_TAP_TIME && TPF_RIP(0xd7d4c3, 8) == 0x2cbe7c0u &&
           *(double *)(X4B(mapped, 0x2cbe7c0)) == 0.4 && TPF_RIP(0xd7d4da, 6) == 0x38f4e79u);
    assert(TPF_RIP(0xe9f99, 7) == PFOOT_TIME_LOCK && TPF_RIP(0xe9fa6, 8) == PFOOT_REAL_TIME &&
           TPF_RIP(0xe9fae, 7) == PFOOT_TIME_LOCK && TPF_RIP(0xe9fa0, 6) == 0x1bc1408u &&
           TPF_RIP(0xe9fb5, 6) == 0x1bc1410u);
    assert(*(double *)(X4B(mapped, 0x2cbf098)) == -1.0 && TPF_RIP(0xd7cded, 8) == PFOOT_TAP_TIME &&
           TPF_RIP(0xd7d6dc, 8) == PFOOT_TAP_TIME); /* resets: -1.0 */
    assert(*(uint32_t *)(X4B(mapped, 0xd7d784) + 2) == PFOOT_PLAYER_FLAG &&
           *(uint32_t *)(X4B(mapped, 0xd7d7d0) + 2) == PFOOT_INPUT_FLAG); /* +0x6a0d, +0x9063 */
    assert(X4B(mapped, 0x9fe5f7)[0] == 0xe8 &&
           (unsigned)(X4REL(0x9fe5fc, *(int32_t *)(X4B(mapped, 0x9fe5f8)))) == 0x9fc670u);
    assert(X4B(mapped, 0x9fe604)[0] == 0xe8 &&
           (unsigned)(X4REL(0x9fe609, *(int32_t *)(X4B(mapped, 0x9fe605)))) == 0xd7f8d0u);
    assert(X4B(mapped, 0x9fe2b4)[0] == 0x74 && X4B(mapped, 0x9fe2d7)[0] == 0xe8 &&
           (unsigned)(X4REL(0x9fe2dc, *(int32_t *)(X4B(mapped, 0x9fe2d8)))) == 0xd95180u);
    /* GetUp and the GET_UP case: the same GetUpEvent vtable (0x2a85278), the same post 99a3f0. */
    assert(TPF_RIP(0x1ababe, 7) == 0x2a85278u && TPF_RIP(0x71bdf6, 7) == 0x2a85278u);
    assert((unsigned)(X4REL(0x1abb0c, *(int32_t *)(X4B(mapped, 0x1abb08)))) == 0x99a3f0u &&
           (unsigned)(X4REL(0x71be44, *(int32_t *)(X4B(mapped, 0x71be40)))) == 0x99a3f0u);
    /* K1: d81d20 requests FIRST_PERSON (0xd) for the FPC requester (5) and marks 0x38f4e7c; d81ce0 clears it; d9cc30
     * withdraws SPACE (8) for the PlayerController requester (6, lea r8d,[rdx-2]); d7c530 (every FPC) pushes d7d6c0. */
    assert(*(uint32_t *)(X4B(mapped, 0xd81d59) + 4) == PFOOT_CONTEXT &&
           *(uint32_t *)(X4B(mapped, 0xd81d61) + 5) == 5u);
    assert(X4B(mapped, 0xd81e5a)[0] == 0xc6 && X4B(mapped, 0xd81e5a)[6] == 1 &&
           (unsigned)X4REL(0xd81e5a + 7, *(int32_t *)(X4B(mapped, 0xd81e5a) + 2)) == PFOOT_FP_REQUESTED);
    assert(X4B(mapped, 0xd81d11)[0] == 0xc6 && X4B(mapped, 0xd81d11)[6] == 0 &&
           (unsigned)X4REL(0xd81d11 + 7, *(int32_t *)(X4B(mapped, 0xd81d11) + 2)) == PFOOT_FP_REQUESTED);
    assert(X4B(mapped, 0xd9cc6a)[0] == 0xba && *(uint32_t *)(X4B(mapped, 0xd9cc6b)) == 8u &&
           X4B(mapped, 0xd9cc7d)[0] == 0x44 && X4B(mapped, 0xd9cc7e)[0] == 0x8d &&
           X4B(mapped, 0xd9cc7f)[0] == 0x42 && X4B(mapped, 0xd9cc80)[0] == 0xfe);
    assert(X4B(mapped, 0xd7c7ed)[0] == 0x48 && X4B(mapped, 0xd7c7ee)[0] == 0x8d &&
           TPF_RIP(0xd7c7ed, 7) == PFOOT_CONTEXT_RVA);
    /* Bodies (players/on_foot/pilot_foot_body.h): 3d8420 pinned, 716670's lea/call pair, the filter object's vtable. */
    pfbody_pins_checked = 0;
    assert(pfbody_pins());
    pfbody_pins_checked = 0;
    assert(*(uint64_t *)(X4B(mapped, PFBODY_FILTER)) == 0x140000000ull + x4_rva(PFBODY_FILTER_VTABLE));
/* What X4's parent change does to a Player besides the tree (the bodies' header; on-foot report 13g-13i). 3d8420 without a
 * target: 3d8240(component, 0x15), which skips its own Kill and calls the component's vfunc 0x1380, for a Player 702f40
 * -> 553660 -> 748790 -> 3d7010. There, no new parent (3d724c/3d7253 -> 3d7830), an old one (rbx), alive (+0xd3, 3d7847)
 * and unheld (+0xd4, 3d7851): Kill (vtable +0x1548) with 13, 'removed' (3d787f, 3d78af, 3d78b7). 702f40 makes the
 * Player a camera only when +0x4e8 is NULL (703051/703058 -> 71a560 at 70308e), which sets Universe+0x3d0 (71a744) and,
 * through 97df60, +0x3c8 (97df82). ~PlayerController (d84730) drops a head controller only from the camera at +0x3d0
 * (d849e3 -> d89840, d89855): with P_k's camera there, slot 1's own camera kept one bound to its freed controller (df2). */
#define TPB_CALL(at) \
    (X4B(mapped, at)[0] == 0xe8 ? (unsigned)X4REL((at) + 5u, *(int32_t *)(X4B(mapped, at) + 1)) : 0u)
#define TPB_IS(at, ...)                                             \
    (!memcmp(X4B(mapped, at), (const unsigned char[]){__VA_ARGS__}, \
             sizeof((const unsigned char[]){__VA_ARGS__})))
    assert(TPB_IS(0x3d8489, 0xba, 0x15, 0, 0, 0) && TPB_CALL(0x3d848e) == 0x3d8240u &&
           TPB_IS(0x3d8252, 0x83, 0xfa, 0x15) && TPB_IS(0x3d8324, 0xff, 0x90, 0x80, 0x13, 0, 0) &&
           *(uint64_t *)(X4B(mapped, VPS_PLAYER_VTABLE) + 0x1380) == 0x140000000ull + x4_rva(0x702f40u));
    assert(TPB_CALL(0x70312a) == 0x553660u && TPB_CALL(0x553785) == 0x748790u &&
           TPB_CALL(0x74896b) == 0x3d7010u);
    assert(TPB_IS(0x3d724c, 0x4d, 0x8b, 0x4e, 0x70) && TPB_IS(0x3d7253, 0x0f, 0x84) &&
           (unsigned)(X4REL(0x3d7259u, *(int32_t *)(X4B(mapped, 0x3d7255)))) == 0x3d7830u);
    assert(TPB_IS(0x3d7842, 0x48, 0x85, 0xdb) &&
           TPB_IS(0x3d7847, 0x41, 0x80, 0xbe, PFBODY_LIFECYCLE, 0, 0, 0, 0) &&
           TPB_IS(0x3d7851, 0x41, 0x83, 0xbe, PFBODY_HOLD, 0, 0, 0, 0) &&
           TPB_IS(0x3d787f, 0x48, 0x8b, 0xb0, 0x48, 0x15, 0, 0) && TPB_IS(0x3d78af, 0xba, 0x0d, 0, 0, 0) &&
           TPB_IS(0x3d78b7, 0xff, 0xd6));
    assert(TPB_IS(0x703051, 0x48, 0x39, 0xbb, PFBODY_CAMERA & 0xff, PFBODY_CAMERA >> 8, 0, 0) &&
           TPB_IS(0x703058, 0x75, 0x39) && TPB_CALL(0x70308e) == 0x71a560u);
    assert(TPB_IS(0x71a744, 0x48, 0x89, 0xbe, 0xd0, 0x03, 0, 0) && TPB_CALL(0x71a736) == 0x97df60u &&
           TPB_IS(0x97df82, 0x48, 0x89, 0x8f, PFBODY_CAMERAS & 0xff, PFBODY_CAMERAS >> 8, 0, 0));
    assert(TPB_CALL(0xd849e3) == 0xd89840u && TPB_IS(0xd89855, 0x48, 0x8b, 0xb8, 0xd0, 0x03, 0, 0));
#undef TPB_IS
#undef TPB_CALL
/* Slots 2..N on foot (players/on_foot/pilot_foot_slots.h): its pins; the GetUpEvent's handler (706cc0: 716d80, the conversation
 * manager idle, 716e20(player, 1, 0)); 716e20's placement (8d3f60, 455f90, 771430, class 0x4d, 7176f0 or 717c30) and
 * the control position none; 70eee0 (9fc670 first, d7c230, vfunc829 with replace 1); the first update at +0x80 and
 * its context ask d81d20 returning at once when 0x38f4e7c is set and 0x38f4e80 clear; the seat flag +0x2e0 from
 * d7d2e0, which compares the control position with 0x6d113d0; 717c30 asking 716d80 and the FPC (5a3da0). */
#define TPF_CALL(at) \
    (X4B(mapped, at)[0] == 0xe8 ? (unsigned)X4REL((at) + 5u, *(int32_t *)(X4B(mapped, at) + 1)) : 0u)
#define TPF_RIP8(at) ((unsigned)X4REL((at) + 7u, *(int32_t *)(X4B(mapped, (at) + 2))))
    pfslot_pins_checked = 0;
    assert(pfslot_pins());
    pfslot_pins_checked = 0;
    assert(TPF_RIP(0x706cd6, 7) == PFSLOT_CONVERSATION && X4B(mapped, 0x706cdd)[0] == 0x83 &&
           *(uint32_t *)(X4B(mapped, 0x706cdd) + 2) == 0x1a0 && X4B(mapped, 0x706cdd)[6] == 1);
    assert(TPF_CALL(0x706ccd) == PFSLOT_MAY_STAND && TPF_CALL(0x706cee) == 0x716e20u &&
           X4B(mapped, 0x706ce9)[0] == 0xb2 && X4B(mapped, 0x706cea)[0] == 1);
    assert(TPF_CALL(0x7172e1) == PFSLOT_CONN_TYPE && TPF_CALL(0x717303) == PFSLOT_SHIP_CONN &&
           TPF_CALL(0x717322) == PFSLOT_DOCK_CONN && TPF_CALL(0x7173a3) == PFSLOT_PLACE &&
           TPF_CALL(0x717391) == 0x7176f0u);
    assert(*(uint32_t *)(X4B(mapped, 0x717344) + 1) == PFSLOT_TARGET_CLASS &&
           *(uint32_t *)(X4B(mapped, 0x71734c) + 2) == 0x11e0u);
    assert(TPF_RIP(0x7173a8, 6) == PFSLOT_POSITION_NONE &&
           *(uint32_t *)(X4B(mapped, 0x7173ae) + 3) == PFSLOT_POSITION &&
           TPF_CALL(0x7170da) == PFSLOT_FPC_MAKE);
    assert(TPF_CALL(0x70eee9) == 0x9fc670u && TPF_CALL(0x70ef79) == 0xd7c230u &&
           *(uint32_t *)(X4B(mapped, 0x70ef58) + 3) == 0x19e8u && X4B(mapped, 0x70ef84)[0] == 0x41 &&
           X4B(mapped, 0x70ef85)[0] == 0xb0 && X4B(mapped, 0x70ef86)[0] == 1);
    assert(X4B(mapped, 0xd81ed2)[0] == 0x80 && *(uint32_t *)(X4B(mapped, 0xd81ed2) + 2) == PFSLOT_FPC_READY &&
           TPF_CALL(0xd81eef) == 0xd7cdb0u && TPF_CALL(0xd7ce74) == 0xd81d20u);
    assert(TPF_RIP8(0xd81d2c) == PFOOT_COUNTER && TPF_RIP8(0xd81d39) == PFOOT_FP_REQUESTED &&
           X4B(mapped, 0xd81d40)[0] == 0x0f && X4B(mapped, 0xd81d41)[0] == 0x85 &&
           (unsigned)(X4REL(0xd81d46u, *(int32_t *)(X4B(mapped, 0xd81d42)))) == 0xd81eb9u &&
           X4B(mapped, 0xd81ebd)[0] == 0xc3);
    assert(X4B(mapped, 0xd7cebc)[0] == 0x88 && *(uint32_t *)(X4B(mapped, 0xd7cebc) + 2) == PFSLOT_FPC_SEAT &&
           TPF_CALL(0xd7ceb4) == 0xd7d2e0u);
    assert(TPF_RIP(0xd7d346, 6) == PFSLOT_POSITION_NONE &&
           *(uint32_t *)(X4B(mapped, 0xd7d34c) + 2) == PFSLOT_POSITION);
    assert(TPF_CALL(0x717cb3) == PFSLOT_MAY_STAND && TPF_CALL(0x717ccb) == 0x5a3da0u);
    /* The pilot chair (players/on_foot/pilot_foot_slots.h pfslot_chair): its pins and the three trigger table entries; 7173f0's
     * target test (class 0x4d at vtable +0x11e8), the record's name (+0x128), the chair config (0x11 unless P+0x60 ->
     * 5a3e40 -> +0x368, its name at +0x300 -> 3148d0 says another), then 6; each event 0x48 bytes at alignment 0x10 from
     * 14b7140, built by 9a1830 with the flag twice, posted by 99a3f0 not immediate; the constructor's vtable and fields;
     * 716670's tail: its lookup, the tag, 7173f0 with the instant flag of its fourth argument or 717a90; the seat click,
     * the teleport's seat (0) and the game's start seat from HelperModule::InitializeUI (1); 7176f0's 0x25, immediate. */
    pchair_pins_checked = 0;
    assert(pchair_pins());
    pchair_pins_checked = 0;
    assert(X4B(mapped, 0x71742f)[0] == 0xba && *(uint32_t *)(X4B(mapped, 0x717430)) == PFSLOT_TARGET_CLASS &&
           *(uint32_t *)(X4B(mapped, 0x717436)) == PCHAIR_TARGET_SLOT &&
           *(uint32_t *)(X4B(mapped, 0x71745b)) == PFSLOT_RECORD_NAME &&
           X4B(mapped, 0x71747c)[0] == PCHAIR_MACRO &&
           *(uint32_t *)(X4B(mapped, 0x717485)) == PCHAIR_CONFIG &&
           *(uint32_t *)(X4B(mapped, 0x717490)) == PCHAIR_CONFIG_NAME && X4B(mapped, 0x717474)[0] == 0xbe &&
           *(uint32_t *)(X4B(mapped, 0x717475)) == PCHAIR_CONFIG_DEFAULT);
    assert(TPF_CALL(0x71747d) == PCHAIR_CHARACTER && TPF_CALL(0x7174bc) == PCHAIR_TRIGGER_ID &&
           !memcmp(X4B(mapped, 0x7174c1), "\x85\xc0\x0f\x45\xf0", 5));
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    assert(TPF_CALL(0x7174fd)==PCHAIR_ALLOCATE && TPF_CALL(0x71755c)==PCHAIR_ALLOCATE && *(uint32_t*)(X4B(mapped,0x7174f9))==PCHAIR_EVENT_SIZE &&
           *(uint32_t*)(X4B(mapped,0x7174f4))==0x10u && *(uint32_t*)(X4B(mapped,0x717558))==PCHAIR_EVENT_SIZE && *(uint32_t*)(X4B(mapped,0x717553))==0x10u);
    assert(TPF_CALL(0x71751d)==PCHAIR_EVENT && TPF_CALL(0x717582)==PCHAIR_EVENT && X4B(mapped,0x71757a)[0]==0xba && *(uint32_t*)(X4B(mapped,0x71757b))==PCHAIR_ACTIVATE &&
           !memcmp(X4B(mapped,0x717518),"\x8b\xd6",2) && !memcmp(X4B(mapped,0x717511),"\x45\x0f\xb6\xce",4) && !memcmp(X4B(mapped,0x717573),"\x45\x0f\xb6\xce",4));
    assert(TPF_CALL(0x717534)==PCHAIR_POST && TPF_CALL(0x717594)==PCHAIR_POST && !memcmp(X4B(mapped,0x717523),"\x45\x33\xc9",3) &&
           // clang-format on
           !memcmp(X4B(mapped, 0x717588), "\x45\x33\xc9", 3));
    assert(TPF_RIP(0x9a1854, 7) == PCHAIR_EVENT_VTABLE && !memcmp(X4B(mapped, 0x9a185e), "\x89\x51\x18", 3) &&
           !memcmp(X4B(mapped, 0x9a187b), "\x48\x8d\x4b\x20", 4) &&
           !memcmp(X4B(mapped, 0x9a1884), "\x40\x88\x7b\x40", 4) &&
           !memcmp(X4B(mapped, 0x9a188d), "\x88\x43\x41", 3));
    assert(TPF_CALL(0x716c34) == PFSLOT_CONN_TYPE && TPF_CALL(0x716c56) == PFSLOT_SHIP_CONN &&
           TPF_CALL(0x716c64) == PFSLOT_SHIP_RECORD && TPF_CALL(0x716c75) == PFSLOT_DOCK_CONN &&
           TPF_CALL(0x716c83) == PFSLOT_DOCK_RECORD && TPF_CALL(0x716cb2) == PFSLOT_TAG_HAS &&
           TPF_RIP(0x716c9e, 6) == PFSLOT_GETUP_TAG && TPF_CALL(0x716cc9) == 0x7173f0u &&
           TPF_CALL(0x716cd7) == 0x717a90u && !memcmp(X4B(mapped, 0x716cc2), "\x45\x0f\xb6\xce", 4) &&
           !memcmp(X4B(mapped, 0x716c0e), "\x44\x0f\xb6\x75\x58", 5));
    assert(TPF_CALL(0x35bdc8) == 0x716670u &&
           !memcmp(X4B(mapped, 0x35bdbb), "\x45\x33\xc9", 3)); /* the seat click: 0 */
    assert(TPF_CALL(0x7055ff) == 0x716670u && !memcmp(X4B(mapped, 0x7055ef), "\x45\x33\xc9", 3) &&
           TPF_RIP(0x7055f2, 7) == PSLOT_PILOT_POSITION); /* teleport: 0 */
    assert(TPF_CALL(0x71430b) == 0x716670u && !memcmp(X4B(mapped, 0x7142f2), "\x41\xb1\x01", 3) &&
           TPF_RIP(0x7142fe, 7) == PSLOT_PILOT_POSITION && TPF_CALL(0xabe053) == 0x7142a0u &&
           TPF_CALL(0xabe103) == 0x7142a0u); /* the start: 1 */
    assert(TPF_RIP(0x71778e, 7) == PCHAIR_EVENT_VTABLE &&
           *(uint32_t *)(X4B(mapped, 0x71779b)) == PCHAIR_DEACTIVATE &&
           !memcmp(X4B(mapped, 0x7177be), "\x41\xb1\x01", 3) && TPF_CALL(0x7177ca) == PCHAIR_POST);
#undef TPF_CALL
#undef TPF_RIP8
#undef TPF_RIP
    pfoot_pins_checked = 0;
    image = saved_image;
    VirtualFree(mapped, 0, MEM_RELEASE);
    printf("pilot foot image: pins, registrations, vector pushes (init and every FPC), walking bank, FIRST_PERSON callback, GetUp = GET_UP key, FPC update, K1 context requests, body connect pins, slot k's stand-up facts PASS\n");
}

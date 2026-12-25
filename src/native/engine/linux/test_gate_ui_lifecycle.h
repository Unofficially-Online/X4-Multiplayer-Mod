/* White-box synthetic + real-ELF64 611726 tests for Slice 2D-4:
 *   - ui_replay wire codec (version=1, 4B head, 12B refs, queue/take/fill/room, stage/lua drain, split-hold)
 *   - ui_codes object-code counter rewind on local UI move vs canonical preservation in probe frame
 *   - ui_reload_hold 16-byte atomic patch & byte-exact restore on real ELF64 611726
 *   - ui_build multi-part batching/reassembly & step machine, ui_trade faction scope, ui_missions, ui_faction, ui_inventory
 *   - pilot_death GameOver guard patch/restore on real ELF64 611726, KillEvent cause tracking,
 *     ship destruction -> spacesuit -> respawn -> live lifecycle, airlock exit
 *   - pilot_join & hot-join handover: absent/rejoin state roundtrip, park_at T -> T+1,
 *     join package write + SHA-256 verification + join_load + lua_state + handover.
 * Included by test_gate_linux.c only. */

static unsigned char tui_comp_buf[0x100];
static unsigned char tui_player1[0x7000];
static unsigned char tui_player2[0x7000];
static int tui_ship2_alive = 1;

static unsigned char *tui_find_comp(uint64_t runtime) {
    if (runtime == 0x55550001ULL || runtime == 0x55550002ULL || runtime == 0x55550003ULL ||
        runtime == 0x55550004ULL) {
        memcpy(tui_comp_buf + LX_COMP_ID, &runtime, 8);
        uint32_t st = (runtime == 0x55550002ULL && !tui_ship2_alive) ? 0u : 1u;
        memcpy(tui_comp_buf + LX_COMP_STATE, &st, 4);
        return tui_comp_buf;
    }
    return NULL;
}

static uint64_t tui_portable(uint64_t runtime) {
    return runtime ^ 0xa5a5000011110000ULL;
}

static uint64_t tui_reverse(uint64_t saved) {
    return saved == 0x1122334455667788ULL ? 0x55550001ULL : 0;
}

static int tui_alive(unsigned slot, uint64_t runtime) {
    if (slot == 2u && runtime == 0x55550002ULL) {
        return tui_ship2_alive;
    }
    return 1;
}

static void test_ui_replay_and_codes_linux(void) {
    /* 1. Reference encode/resolve roundtrip & mismatch detection. */
    lx_uirep_comp_override = tui_find_comp;
    lx_uirep_portable_override = tui_portable;
    lx_uirep_reverse_override = tui_reverse;
    lx_uirep_armed = 1;
    lx_uirep_stopped = 0;
    lx_uirep_families = LX_UIREP_FAMILIES;
    lx_uirep_q_head = lx_uirep_q_count = 0;
    memset(lx_uirep_ring, 0, sizeof(lx_uirep_ring));

    unsigned char ref[LX_UIREP_REF];
    lx_uirep_put_ref(ref, 0x55550001ULL);
    uint64_t rt = 0;
    unsigned char *comp = NULL;
    assert(lx_uirep_resolve(ref, &rt, &comp) == 1 && rt == 0x55550001ULL && comp == tui_comp_buf);
    /* X4 has ended it (life byte 2), a menu of this PC still holds it -> 0 gone, whatever its check bytes; a dying
     * one is found */
    tui_comp_buf[LXW_OBJ_STATE] = 2;
    assert(lx_uirep_resolve(ref, &rt, &comp) == 0);
    ref[8] ^= 0xff;
    assert(lx_uirep_resolve(ref, &rt, &comp) == 0);
    ref[8] ^= 0xff;
    tui_comp_buf[LXW_OBJ_STATE] = 1;
    assert(lx_uirep_resolve(ref, &rt, &comp) == 1);
    tui_comp_buf[LXW_OBJ_STATE] = 0;
    /* Corrupt check bytes -> -1 mismatch */
    ref[8] ^= 0xff;
    assert(lx_uirep_resolve(ref, &rt, &comp) == -1);
    /* Gone object -> 0 */
    lx_uirep_put_ref(ref, 0x99990001ULL);
    assert(lx_uirep_resolve(ref, &rt, &comp) == 0);
    assert(lx_uirep_reverse_saved(0x1122334455667788ULL) == 0x55550001ULL);

    /* 2. Push + take_room + take + stage + lua_events drain + native activity apply. */
    static unsigned char fake_u[0x500];
    memset(fake_u, 0, sizeof(fake_u));
    memset(tui_player1, 0, sizeof(tui_player1));
    memset(tui_player2, 0, sizeof(tui_player2));
    void *uptr = fake_u;
    memcpy(LX(LX_UNIVERSE_VA), &uptr, 8);
    unsigned char *p1 = tui_player1;
    memcpy(fake_u + LX_PLAYER_SINGLETON, &p1, 8);
    lx_pslots[2].player = tui_player2;

    unsigned char act_ev[2] = {1u, 0u}; /* travel start */
    unsigned char lua_ev[4] = {1u, 0xaa, 0xbb, 0xcc};
    assert(lx_uirep_push(LX_UIREP_OP_ACTIVITY_START, act_ev, 2u) == 1);
    assert(lx_uirep_push(LX_UIREP_OP_LUA_GLOBAL, lua_ev, 4u) == 1);
    unsigned room = lx_uirep_take_as(10, 236, NULL, 2);
    assert(room == LX_UIREP_HEAD + (2u + 2u) + (2u + 4u) && lx_uirep_q_count == 2u);
    unsigned char sec[LX_UIREP_SECTION_MAX];
    unsigned taken = lx_uirep_take_as(10, 236, sec, 0);
    assert(taken == room && lx_uirep_q_count == 0u);
    assert(sec[0] == LX_UIREP_VERSION && sec[1] == 10u && sec[2] == 0u && sec[3] == 2u);

    const char *why = NULL;
    lx_pilot_delay = 2u;
    lx_pilot_delay_of = NULL;
    stats.active = 1;
    boot_phase = 3;
    stats.issued = 10;
    assert(lx_uirep_stage(1, sec, taken, 10, &why) == 1);
    /* Native activity event applies at tick 12 */
    assert(lx_uirep_pass(12) == 1);
    int32_t act_now = 0;
    memcpy(&act_now, tui_player1 + LX_UI_PLAYER_ACTIVITY_OFF, 4);
    assert(act_now == 1);
    /* Lua event drains at tick 12 */
    char lua_out[256];
    int ln = lx_uirep_lua_events(12, lua_out, sizeof(lua_out));
    assert(ln > 0 && strcmp(lua_out, "1:71:01aabbcc") == 0);
    /* Identical re-stage is idempotent (1); conflicting payload on same apply tick refuses with ui_dup */
    assert(lx_uirep_stage(1, sec, taken, 10, &why) == 1);
    sec[taken - 1u] ^= 1u;
    assert(lx_uirep_stage(1, sec, taken, 10, &why) == 0 && !strcmp(why, "ui_dup"));

    /* 3. ui_build multi-part batch + reassembly + step machine. */
    lx_uibuild_armed = 1;
    lx_uibuild_long_on = 1;
    lx_uibuild_tx_len = 0;
    memset(lx_uibuild_rx_slot, 0, sizeof(lx_uibuild_rx_slot));
    unsigned char bpayload[200];
    for (unsigned i = 0; i < sizeof(bpayload); i++) {
        bpayload[i] = (unsigned char)(i ^ 0x5a);
    }
    assert(lx_uibuild_add_lua(1, bpayload, sizeof(bpayload), 1, &why) == 1);
    assert(lx_uibuild_flush() == 1 && lx_uibuild_stream.sent_parts == 2u);
    /* Drain both build parts via take_as and feed into lx_uibuild_part */
    unsigned got_whole = 0;
    while (lx_uirep_q_count) {
        unsigned n = lx_uirep_take_as(20, 236, sec, 0);
        assert(n > LX_UIREP_HEAD);
        unsigned cnt = sec[3], at = LX_UIREP_HEAD;
        for (unsigned i = 0; i < cnt; i++) {
            unsigned op = sec[at], l = sec[at + 1u];
            at += 2u;
            assert(op == LX_UIBUILD_OP_PART);
            int pr = lx_uibuild_part(2, sec + at, l, &why);
            assert(pr >= 0);
            if (pr == 1) {
                got_whole = 1;
            }
            at += l;
        }
    }
    assert(got_whole == 1);
    char bwhat[64];
    unsigned bid = 0, blen = 0;
    int bscoped = 0;
    const unsigned char *bptr = NULL;
    assert(lx_uibuild_step(2, 20, bwhat, sizeof(bwhat), &bid, &bptr, &blen, &why, &bscoped) == 2);
    assert(bid == 1u && bscoped == 1 && blen == sizeof(bpayload) && memcmp(bptr, bpayload, blen) == 0);
    assert(lx_uibuild_step(2, 20, bwhat, sizeof(bwhat), &bid, &bptr, &blen, &why, &bscoped) == 0);

    /* 4. ui_codes rewind on local UI move, keep in probe frame. */
    volatile uint32_t fake_counter = 100u;
    ui_thread = GetCurrentThreadId();
    lx_uicode.counter_test = &fake_counter;
    lx_uicode.on = 1;
    lx_uicode.window = lx_uicode.in_probe = 0;
    lx_uicode.moves = lx_uicode.rewinds = lx_uicode.rewound = lx_uicode.kept = lx_uicode.large = 0;
    lx_uirep_ui_enter();
    fake_counter += 5u; /* local menu preview draws 5 codes */
    lx_uicode_probe(1); /* entering probe rewinds the 5 local codes first! */
    assert(fake_counter == 100u && lx_uicode.rewound == 5u && lx_uicode.rewinds == 1u);
    fake_counter += 3u; /* canonical probe apply draws 3 codes */
    lx_uicode_probe(0); /* leaving probe keeps the 3 canonical codes */
    assert(fake_counter == 103u && lx_uicode.kept == 3u);
    fake_counter += 2u; /* trailing local menu preview draws 2 codes */
    lx_uirep_ui_leave(); /* leaving UI rewinds the 2 local codes */
    assert(fake_counter == 103u && lx_uicode.rewound == 7u && lx_uicode.rewinds == 2u);
    lx_uicode.counter_test = NULL;
    lx_uicode.on = 0;

    /* Clean up test state */
    lx_uirep_comp_override = NULL;
    lx_uirep_portable_override = NULL;
    lx_uirep_reverse_override = NULL;
    lx_uirep_armed = lx_uirep_installed = lx_uirep_stopped = 0;
    lx_uibuild_armed = lx_uibuild_long_on = 0;
    printf("ui_replay + ui_codes + ui_build synthetic PASS\n");
}

static char tui_join_dir[256];
static int tui_join_save_calls;
static unsigned char tui_join_obj[0x320];
static unsigned char tui_join_ctl[0x80];
static void *tui_join_fake_map = (void *)0xdeadbeefULL;

static void *tui_join_world_find(void *map, uint64_t runtime, unsigned mode, unsigned extra) {
    (void)mode;
    (void)extra;
    if (map == tui_join_fake_map && runtime == 0x1001ULL) {
        return tui_join_obj;
    }
    return NULL;
}

static int tui_join_possible(unsigned char online) {
    assert(online == 0);
    return 1;
}

static unsigned char tui_join_save(unsigned char online) {
    assert(online == 0);
    ++tui_join_save_calls;
    /* Verify Linux GameClass::Save(0) globals were properly configured before invocation. */
    assert(*LX(LX_FS_COMPRESS_VA) == 1);
    assert(*LX(LX_FS_FORMATTER_JOB_VA) == 0);
    assert(*LX(LX_FS_WRITER_THREAD_VA) == 0);
    assert(*LX(LX_FS_ONLINE_DONE_VA) == 1);
    assert(*LX(LX_FS_MODIFIED_WARN_VA) == 0);
    const char *dir_ptr = NULL, *file_ptr = NULL;
    size_t dir_len = 0, file_len = 0;
    memcpy(&dir_ptr, LX(LX_FS_SAVE_DIR_VA), 8);
    memcpy(&dir_len, LX(LX_FS_SAVE_DIR_VA) + 8, 8);
    memcpy(&file_ptr, LX(LX_FS_FILE_NAME_VA), 8);
    memcpy(&file_len, LX(LX_FS_FILE_NAME_VA) + 8, 8);
    assert(dir_len == strlen(LX_JOIN_FS_DIR) && memcmp(dir_ptr, LX_JOIN_FS_DIR, dir_len) == 0);
    assert(file_len == 4u && memcmp(file_ptr, "j400", 4) == 0);
    char gz_path[320];
    snprintf(gz_path, sizeof(gz_path), "%s/mpjoin/j400.xml.gz", tui_join_dir);
    /* Write a valid minimal gzip stream ("<savegame/>") for realistic save SHA-256 verification. */
    static const unsigned char gz_bytes[] = {
            0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x0a, 0xb3,
            0x29, 0x4e, 0x2c, 0x4b, 0x4d, 0x4f, 0xcc, 0x4d, 0xd5, 0xb7, 0x03,
            0x00, 0xd2, 0x5a, 0xae, 0x49, 0x0b, 0x00, 0x00, 0x00};
    FILE *f = fopen(gz_path, "wb");
    assert(f != NULL);
    assert(fwrite(gz_bytes, 1, sizeof(gz_bytes), f) == sizeof(gz_bytes));
    fclose(f);
    return 1;
}

static void test_pilot_death_and_join_linux(void) {
    /* 1. Pilot death lifecycle: alive -> dead -> suit -> suited -> create -> respawn -> live. */
    memset(lx_pilot_slots, 0, sizeof(lx_pilot_slots));
    memset(lx_pdeath_slots, 0, sizeof(lx_pdeath_slots));
    lx_pilot_slot_count = 2u;
    lx_pilot_slots[0].runtime = 0x55550001ULL;
    lx_pilot_slots[0].resolved = 1;
    lx_pilot_slots[1].runtime = 0x55550002ULL;
    lx_pilot_slots[1].resolved = 1;
    lx_uirep_comp_override = tui_find_comp;
    lx_pdeath_alive_override = tui_alive;
    tui_ship2_alive = 1;

    /* Pretend guard already installed on synthetic image (real ELF guard tested in _elf). */
    lx_pdeath_armed = 1;
    lx_pdeath_delay = 10u;
    lx_pdeath_suit_mode = LX_PDEATH_SUIT_NORMAL;
    lx_pdeath_failed = 0;
    lx_pdeath_events[0] = 0;
    lx_pdeath_events_len = 0;
    uint64_t dummy_guard = 0x1122334455667788ULL;
    memcpy(LX(LX_PDEATH_GAME_OVER_CALL_VA), &dummy_guard, 8);
    lx_pdeath_guard_patched = dummy_guard;
    lx_pdeath_guard_installed = 1;

    assert(lx_pdeath_pass(50) == 1 && lx_pdeath_events_len == 0);
    /* Kill slot 2 ship + note KillEvent cause */
    tui_ship2_alive = 0;
    lx_pdeath_cause_note(51, 0x55550002ULL, 2u, 0x55550001ULL);
    assert(lx_pdeath_pass(51) == 1);
    assert(strstr(lx_pdeath_events, "die:2") && strstr(lx_pdeath_events, "suit:2"));
    assert(lx_pdeath_slots[1].state == LX_PDEATH_SUIT_WAIT && lx_pdeath_slots[1].cause.killer == 0x55550001ULL);
    lx_pdeath_events[0] = 0;
    lx_pdeath_events_len = 0;

    /* MD returns spacesuit 0x55550003 */
    lx_pdeath_slots[1].suit_ship = 0x55550003ULL;
    lx_pdeath_slots[1].state = LX_PDEATH_SUITED;
    lx_pilot_slots[1].runtime = 0x55550003ULL;
    assert(lx_pdeath_is_suited(2) == 1);

    /* At tick 51 + 10 = 61 -> create:2 emitted */
    assert(lx_pdeath_pass(61) == 1 && strstr(lx_pdeath_events, "create:2"));
    assert(lx_pdeath_slots[1].state == LX_PDEATH_RESPAWN_WAIT);
    lx_pdeath_events[0] = 0;
    lx_pdeath_events_len = 0;

    /* MD delivers replacement ship 0x55550004 -> live:2 on next pass */
    lx_pdeath_slots[1].pending_ship = 0x55550004ULL;
    assert(lx_pdeath_pass(62) == 1 && strstr(lx_pdeath_events, "live:2"));
    assert(lx_pdeath_slots[1].state == LX_PDEATH_ALIVE && lx_pilot_slots[1].runtime == 0x55550004ULL);
    lx_pdeath_events[0] = 0;
    lx_pdeath_events_len = 0;

    /* GameOver guard hit (player killed on foot / removed room) never stops the session: respawns slot 1. */
    lx_pdeath_suit_mode = LX_PDEATH_SUIT_NORMAL | LX_PDEATH_SUIT_STAY;
    lx_pdeath_game_over();
    assert(!lx_pdeath_failed && lx_pdeath_game_overs == 1 && (lx_pdeath_player_killed_mask & 1) != 0);
    assert(lx_pdeath_pass(63) == 1 && strstr(lx_pdeath_events, "die:1"));
    assert(lx_pdeath_slots[0].state == LX_PDEATH_DEAD && lx_pdeath_slots[0].no_stay == 1);
    lx_pdeath_events[0] = 0;
    lx_pdeath_events_len = 0;
    assert(lx_pdeath_pass(73) == 1 && strstr(lx_pdeath_events, "create:1"));
    assert(lx_pdeath_slots[0].state == LX_PDEATH_RESPAWN_WAIT);
    lx_pdeath_events[0] = 0;
    lx_pdeath_events_len = 0;
    lx_pdeath_slots[0].pending_ship = 0x55550005ULL;
    assert(lx_pdeath_pass(74) == 1 && strstr(lx_pdeath_events, "live:1"));
    assert(lx_pdeath_slots[0].state == LX_PDEATH_ALIVE && lx_pilot_slots[0].runtime == 0x55550005ULL &&
           lx_pdeath_slots[0].no_stay == 0);
    lx_pdeath_guard_installed = 0;
    lx_pdeath_armed = 0;
    lx_pdeath_alive_override = NULL;
    lx_uirep_comp_override = NULL;

    /* 2. Absent/handover state roundtrip (canonical Windows/Linux "1|<hex>|..." format + legacy "v1|..."). */
    lx_pilot_open_mask = 0x0eu; /* slots 2, 3, 4 */
    lx_pilot_absent_mask = 0x06u; /* slots 2 & 3 */
    lx_pilot_rejoin_mask = 0x08u; /* slot 4 */
    memset(lx_pilot_handover_tick, 0, sizeof(lx_pilot_handover_tick));
    memset(lx_pilot_abort_tick, 0, sizeof(lx_pilot_abort_tick));
    memset(lx_pilot_drop_tick, 0, sizeof(lx_pilot_drop_tick));
    memset(lx_pilot_enroll_tick, 0, sizeof(lx_pilot_enroll_tick));
    lx_pilot_handover_tick[1] = 120u;
    lx_pilot_enroll_tick[1] = 120u;
    lx_pilot_abort_tick[2] = 150u;
    char state_buf[512];
    int sn = lx_pilot_absent_state_text(state_buf, sizeof(state_buf));
    assert(sn > 0 && strncmp(state_buf, "1|e|120,-1,120|-1,150,-1|0,-1,0|-1,-1,-1|-1,-1,-1|-1,-1,-1|-1,-1,-1", 67) == 0);
    lx_pilot_open_mask = lx_pilot_absent_mask = lx_pilot_rejoin_mask = 0;
    memset(lx_pilot_handover_tick, 0, sizeof(lx_pilot_handover_tick));
    memset(lx_pilot_abort_tick, 0, sizeof(lx_pilot_abort_tick));
    memset(lx_pilot_enroll_tick, 0, sizeof(lx_pilot_enroll_tick));
    assert(lx_pilot_absent_restore_text(state_buf) == 1);
    assert(lx_pilot_open_mask == 0x0eu && lx_pilot_rejoin_mask == 0x08u &&
           lx_pilot_handover_tick[1] == 120u && lx_pilot_abort_tick[2] == 150u &&
           lx_pilot_enroll_tick[1] == 120u);

    /* Park window T=300 -> parked at 300, resumed at 301 */
    lx_pjoin.park_tick = 300u;
    lx_pjoin.parked = 0;
    lx_pjoin_pass(300u);
    assert(lx_pjoin.parked == 1);
    lx_pjoin_pass(301u);
    assert(lx_pjoin.parked == 0 && lx_pjoin.park_tick == 0);

    /* Real X4MPJN01 v13 save + package write -> SHA-256 -> join_load -> lua_state & base_tick verified */
    const char *dump_env = getenv("X4_JOIN_TEST_DUMP_DIR");
    if (dump_env && dump_env[0]) {
        snprintf(tui_join_dir, sizeof(tui_join_dir), "%s", dump_env);
    } else {
        snprintf(tui_join_dir, sizeof(tui_join_dir), "/tmp/x4_join_test_%d", (int)getpid());
        mkdir(tui_join_dir, 0755);
    }

    /* Seed initial save globals to confirm exact save & restore around GameClass::Save(0). */
    *LX(LX_FS_FORMATTER_JOB_VA) = 1;
    *LX(LX_FS_WRITER_THREAD_VA) = 1;
    *LX(LX_FS_COMPRESS_VA) = 0;
    *LX(LX_FS_ONLINE_DONE_VA) = 0;
    *LX(LX_FS_MODIFIED_WARN_VA) = 1;
    unsigned char orig_dir[32], orig_file[32], orig_title[32];
    memset(orig_dir, 0x31, 32);
    memset(orig_file, 0x32, 32);
    memset(orig_title, 0x33, 32);
    memcpy(LX(LX_FS_SAVE_DIR_VA), orig_dir, 32);
    memcpy(LX(LX_FS_FILE_NAME_VA), orig_file, 32);
    memcpy(LX(LX_FS_SAVE_NAME_VA), orig_title, 32);

    /* Populate synthetic saved identity, live object (U::Object with hull, static pose, attention) and KEYS. */
    world_identity_entry *prev_ids = world_identities;
    int prev_sealed = world_identity_sealed;
    int64_t prev_id_count = world_identity_count;
    lxw_find_fn prev_find = world_find;
    void **prev_map = world_component_map;
    world_identity_entry *fake_ids =
            (world_identity_entry *)calloc(WORLD_IDENTITY_CAPACITY, sizeof(*fake_ids));
    assert(fake_ids != NULL);
    world_identities = fake_ids;
    world_identity_sealed = 0;
    world_identity_count = 0;
    assert(world_identity_record(0x1001ULL, 0x0000000000176a13ULL) == 1);
    assert(world_identity_record(0x1002ULL, 0x0000000000176a74ULL) == 1);
    world_identity_sealed = 1;

    memset(tui_join_obj, 0, sizeof(tui_join_obj));
    memset(tui_join_ctl, 0, sizeof(tui_join_ctl));
    /* U::Object vtable = 0x3c7dc00 (flags 0x7: destructible + positional + object), StaticMovementController = 0x3b00110 */
    uintptr_t obj_vt = (uintptr_t)LX(0x3c7dc00u);
    uintptr_t ctl_vt = (uintptr_t)LX(0x3b00110u);
    uint64_t obj_rt = 0x1001ULL;
    double hull_val = 4200.5, due_val = 12.25;
    uint32_t attn_lvl = 5u;
    void *ctl_ptr = tui_join_ctl;
    memcpy(tui_join_obj, &obj_vt, 8);
    memcpy(tui_join_obj + LXW_OBJ_RUNTIME, &obj_rt, 8);
    memcpy(tui_join_obj + LXW_OBJ_ATTENTION, &attn_lvl, 4);
    memcpy(tui_join_obj + LXW_OBJ_CONTROLLER, &ctl_ptr, 8);
    memcpy(tui_join_obj + LXW_OBJ_HULL, &hull_val, 8);
    memcpy(tui_join_obj + LX_ATTENTION_DUE, &due_val, 8);
    memcpy(tui_join_ctl, &ctl_vt, 8);
    float pos[16] = {10.0f, 20.0f, 30.0f, 0.0f, 1.0f, 0.0f, 0.0f, 0.0f,
                     0.0f,  1.0f,  0.0f,  0.0f, 0.0f, 0.0f, 1.0f, 0.0f};
    memcpy(tui_join_ctl + LXW_TRANSFORM, pos, sizeof(pos));
    world_find = tui_join_world_find;
    world_component_map = &tui_join_fake_map;

    int prev_att_arm = attention_all_armed;
    attention_all_armed = 1;
    attention_all_table[0] = 0x0000000000176a13ULL;

    free(lx_join_cap.lua_text);
    free(lx_join_rx.lua_text);
    memset(&lx_join_cap, 0, sizeof(lx_join_cap));
    memset(&lx_join_rx, 0, sizeof(lx_join_rx));
    stats.slot = 1u;
    stats.game = 25.5;
    stats.real = 35.25;
    wire_version = 3u;
    wire_clients = 2u;
    memset(digest, 'a', 64);
    digest[64] = 0;

    lx_join_possible_hook = tui_join_possible;
    lx_join_save_hook = tui_join_save;
    tui_join_save_calls = 0;

    lx_join_cap.state = LX_JOIN_ARMED;
    lx_join_cap.mode = LX_JOIN_REPORT;
    lx_join_cap.tick = 400u;
    lx_join_cap.slot_k = 2u;
    lx_join_cap.mask = 1u;
    snprintf(lx_join_cap.name, sizeof(lx_join_cap.name), "j400");
    snprintf(lx_join_cap.folder, sizeof(lx_join_cap.folder), "%s", tui_join_dir);
    const char *lua_sample = "grants=v1|-\npilot_absent=v1|2|0|2:0:0:0\n";
    assert(lx_join_lua_put(400u, lua_sample, strlen(lua_sample)) == 1);
    lx_join_boundary(400u);

    assert(tui_join_save_calls == 1);
    assert(lx_join_cap.state == LX_JOIN_DONE && lx_join_cap.why == LX_JOIN_WHY_NONE);
    assert(lx_join_cap.save_bytes == 31u);
    assert(lx_join_cap.package_bytes >= 96u + 102u * 48u + 32u);
    assert(lx_join_cap.modified_cleared == 1u);
    assert(lx_join_cap.cap_ids == 2u && lx_join_cap.cap_health == 1u && lx_join_cap.cap_pose == 1u &&
           lx_join_cap.cap_attn == 1u && lx_join_cap.cap_keys == 1u && lx_join_cap.cap_path == 2u);
    /* Verify every touched save global was restored cleanly! */
    assert(*LX(LX_FS_FORMATTER_JOB_VA) == 1 && *LX(LX_FS_WRITER_THREAD_VA) == 1 &&
           *LX(LX_FS_COMPRESS_VA) == 0 && *LX(LX_FS_ONLINE_DONE_VA) == 0);
    assert(memcmp(LX(LX_FS_SAVE_DIR_VA), orig_dir, 32) == 0 &&
           memcmp(LX(LX_FS_FILE_NAME_VA), orig_file, 32) == 0 &&
           memcmp(LX(LX_FS_SAVE_NAME_VA), orig_title, 32) == 0);

    char pkg_path[320], gz_path[320], pkg_sha[65];
    snprintf(pkg_path, sizeof(pkg_path), "%s/mpjoin/j400.x4join", tui_join_dir);
    snprintf(gz_path, sizeof(gz_path), "%s/mpjoin/j400.xml.gz", tui_join_dir);
    hex32(lx_join_cap.package_sha, pkg_sha);
    /* Wrong SHA must refuse */
    char bad_sha[65];
    memcpy(bad_sha, pkg_sha, 65);
    bad_sha[0] = (bad_sha[0] == 'a') ? 'b' : 'a';
    assert(lx_join_load_package(pkg_path, bad_sha, LX_JOIN_REPORT) == 0);
    /* Valid SHA succeeds and restores exact tick base, v13 version, save SHA, and Lua state */
    assert(lx_join_load_package(pkg_path, pkg_sha, LX_JOIN_REPORT) == 1);
    assert(lx_join_rx.loaded == 1 && lx_join_rx.based == 1 && lx_join_rx.version == 13u &&
           lx_join_rx.base_tick == 400u && lx_join_rx.slot_k == 1u && lx_join_rx.save_bytes == 31u &&
           memcmp(lx_join_rx.save_sha, lx_join_cap.save_sha, 32) == 0 &&
           lx_join_rx.lua_text != NULL && !strcmp(lx_join_rx.lua_text, lua_sample));
    assert(lx_join_admit() == 1 && lx_join_rx.admitted == 1);

    /* Restore test globals & clean up temporary files unless X4_JOIN_TEST_DUMP_DIR requested retention. */
    lx_join_possible_hook = NULL;
    lx_join_save_hook = NULL;
    attention_all_table[0] = 0;
    attention_all_armed = prev_att_arm;
    world_find = prev_find;
    world_component_map = prev_map;
    world_identities = prev_ids;
    world_identity_sealed = prev_sealed;
    world_identity_count = prev_id_count;
    free(fake_ids);
    if (!dump_env || !dump_env[0]) {
        unlink(pkg_path);
        unlink(gz_path);
        char mpdir[320];
        snprintf(mpdir, sizeof(mpdir), "%s/mpjoin", tui_join_dir);
        rmdir(mpdir);
        rmdir(tui_join_dir);
    }
    printf("pilot_death + pilot_join + hot-join X4MPJN01 v13 synthetic PASS\n");
}

static void test_ui_and_lifecycle_elf(void) {
    /* Reset pin caches to verify real ELF64 611726 bytes */
    lx_uirep_pins_checked = 0;
    lx_uiguard_pins_checked = 0;
    lx_uitrade_pins_checked = 0;
    lx_uifac_pins_checked = 0;
    lx_pdeath_pins_checked = 0;

    assert(lx_uirep_pins() == 1);
    assert(lx_uiguard_pins() == 1);
    assert(lx_uitrade_pins() == 1);
    assert(lx_uifac_pins() == 1);
    assert(lx_uiinv_pins() == 1);
    assert(lx_ui_check_pin_list(lx_uibuild_pin_table,
                                (unsigned)(sizeof(lx_uibuild_pin_table) / sizeof(*lx_uibuild_pin_table)),
                                NULL) == 1);
    assert(lx_ui_check_pin_list(lx_uimis_pin_table,
                                (unsigned)(sizeof(lx_uimis_pin_table) / sizeof(*lx_uimis_pin_table)),
                                NULL) == 1);
    assert(lx_uicode_sites_ok() == 1);
    assert(lx_uirh_pins() == 1);
    assert(lx_pdeath_pins() == 1);
    assert(lx_render_rng_pins() == 1);

    /* Real ELF64 atomic patch + byte-exact restore for ui_reload_hold (0xfebe10). */
    unsigned char rh_before[16];
    memcpy(rh_before, LX(LX_UIRH_WINDOW_VA), 16);
    lx_uirh_patched = 0;
    assert(lx_uirh_install() == 1 && lx_uirh_patched == 1);
    assert(memcmp(rh_before, LX(LX_UIRH_WINDOW_VA), 16) != 0);
    assert(LX(LX_UIRH_WINDOW_VA)[3] == 0x66 && LX(LX_UIRH_WINDOW_VA)[4] == 0x0f);
    lx_uirh_restore();
    assert(lx_uirh_patched == 0 && memcmp(rh_before, LX(LX_UIRH_WINDOW_VA), 16) == 0);

    /* Real ELF64 atomic patch + byte-exact restore for pilot_death GameOver guard (0x137d2a8). */
    unsigned char go_before[8];
    memcpy(go_before, LX(LX_PDEATH_GAME_OVER_CALL_VA), 8);
    lx_pdeath_guard_installed = 0;
    assert(lx_pdeath_guard_install() == 1 && lx_pdeath_guard_installed == 1);
    assert(memcmp(go_before, LX(LX_PDEATH_GAME_OVER_CALL_VA), 8) != 0);
    assert(LX(LX_PDEATH_GAME_OVER_CALL_VA)[0] == 0xe8);
    lx_pdeath_restore();
    assert(lx_pdeath_guard_installed == 0 && lx_pdeath_guard_restored == 1 &&
           memcmp(go_before, LX(LX_PDEATH_GAME_OVER_CALL_VA), 8) == 0);
    if (lx_pdeath_page) {
        munmap(lx_pdeath_page, 4096);
        lx_pdeath_page = NULL;
    }

    printf("ui_replay + ui_codes + ui_reload_hold + pilot_death ELF64 611726 PASS\n");
}

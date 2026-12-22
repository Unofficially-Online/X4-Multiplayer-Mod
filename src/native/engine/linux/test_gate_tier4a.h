/* Unit and real-ELF64 tests for Tier 4A cross-OS determinism hooks:
 *   - native_gate_actor_rng_ml (gate_actor_all.h: ShipMedium & ShipLarge Move slots)
 *   - native_gate_move_rng (gate_move_rng.h: NPC, SignalLeak, and Player keyed Move)
 *   - native_gate_turret_boot (gate_turret_boot.h: Defensible::Move weapon-mode boot guard)
 *   - native_gate_view_events (gate_view_events.h: 4 ViewActivatedEvent PostEvent drops)
 *   - native_gate_nav_walk_stamp (gate_path.h: path_det_restamp_arm)
 * Included by test_gate_linux.c. */

static uint64_t t4a_mrng_seen;
static unsigned t4a_mrng_calls_n;
static void t4a_mrng_orig(void *self) {
    (void)self;
    uint64_t *w = actor_all_tls_rng();
    t4a_mrng_seen = *w;
    ++t4a_mrng_calls_n;
    *w = lockstep_mix(*w);
}

static unsigned t4a_vev_dtor_calls, t4a_vev_post_calls;
static void t4a_vev_fake_dtor(void *ev) {
    (void)ev;
    ++t4a_vev_dtor_calls;
}
static uintptr_t t4a_vev_fake_post(unsigned char *src, unsigned char *ev, double t, unsigned char imm) {
    (void)src;
    (void)ev;
    (void)t;
    (void)imm;
    ++t4a_vev_post_calls;
    return 42u;
}

static unsigned t4a_nrw_orig_calls, t4a_nlh_step_calls;
static uint64_t t4a_nrw_orig(void *nav, void *a2, void *a3, void *a4) {
    (void)nav;
    (void)a2;
    (void)a3;
    (void)a4;
    ++t4a_nrw_orig_calls;
    return 77u;
}
static void t4a_nlh_step_orig(void *m, const void *p, float dt, double t) {
    (void)m;
    (void)p;
    (void)dt;
    (void)t;
    ++t4a_nlh_step_calls;
}

static uint64_t t4a_ss_seen;
static unsigned t4a_ss_calls_n;
static uint64_t t4a_rng_step(uint64_t s) {
    s = s * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    return (s >> 30) | (s << 34);
}
static uintptr_t t4a_ss_orig(void *self, void *list, void *data, uintptr_t flag) {
    (void)self;
    (void)list;
    (void)data;
    (void)flag;
    uint64_t *w = gate_tls_rng(gate_tls_self());
    t4a_ss_seen = *w;
    ++t4a_ss_calls_n;
    *w = t4a_rng_step(*w);
    return 99u;
}

static uint64_t t4a_prng_word_val, t4a_prng_seen_eff, t4a_prng_seen_cmb;
static unsigned t4a_prng_eff_calls, t4a_prng_cmb_calls;
static int t4a_prng_unpicked_flag;
static uint64_t *t4a_prng_word_fn(void) {
    return &t4a_prng_word_val;
}
static int t4a_prng_unpicked_fn(void *player) {
    (void)player;
    return t4a_prng_unpicked_flag;
}
static uint64_t t4a_prng_eff_orig(void *a1, void *a2, void *a3, void *a4, uint64_t a5, uint64_t a6,
                                  double time, uint64_t a7) {
    (void)a1;
    (void)a2;
    (void)a3;
    (void)a4;
    (void)a5;
    (void)a6;
    (void)time;
    (void)a7;
    t4a_prng_seen_eff = t4a_prng_word_val;
    ++t4a_prng_eff_calls;
    t4a_prng_word_val = t4a_rng_step(t4a_prng_word_val);
    return 123u;
}
static void t4a_prng_cmb_orig(void *player) {
    (void)player;
    t4a_prng_seen_cmb = t4a_prng_word_val;
    ++t4a_prng_cmb_calls;
    t4a_prng_word_val = t4a_rng_step(t4a_prng_word_val);
}

static void *t4a_view_obj_near;
static int t4a_view_fake_compute(void *obj) {
    void *player = *lx_view_standin_player();
    if (player == obj) {
        return 7; /* below floor 9 -> view_points raises to 9 */
    }
    return player == t4a_view_obj_near ? 8 : 2;
}
static void t4a_sbody_fake_gtr(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)time;
    (void)ancestor;
    (void)flag;
    out[0] = (self == t4a_view_obj_near) ? 1000.0f : 300000.0f;
    out[1] = 0.0f;
    out[2] = 0.0f;
}
static float t4a_gsw_z;
static unsigned t4a_gsw_fired_n;
static void *t4a_gsw_sector_val;
static void t4a_gsw_fake_gtr(void *self, float *out, double time, void *ancestor, unsigned char flag) {
    (void)self;
    (void)time;
    (void)ancestor;
    (void)flag;
    out[0] = 10.0f;
    out[1] = 20.0f;
    out[2] = t4a_gsw_z;
}
static int t4a_gsw_fake_disc(void *gate, float *r, float *h) {
    (void)gate;
    *r = 1761.0f;
    *h = 26.28f;
    return 1;
}
static int t4a_gsw_fake_is_class(void *c, int cls) {
    (void)c;
    return cls == 0x49;
}
static void *t4a_gsw_fake_sector(void *c) {
    (void)c;
    return t4a_gsw_sector_val;
}
static void t4a_gsw_fake_trigger(void *g, void *s) {
    (void)g;
    (void)s;
    ++t4a_gsw_fired_n;
}

static void test_tier4a_linux(void) {
    /* 1. actor_rng_ml synthetic dispatch */
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 3;
    stats.issued = 55;
    ui_thread = GetCurrentThreadId();
    world_identities = calloc(WORLD_IDENTITY_CAPACITY, sizeof(*world_identities));
    assert(world_identities);
    world_identity_installed = 1;
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(8801, 0x701) && world_identity_record(8802, 0x702));
    static unsigned char med_ship[16], npc_obj[0x80], leak_obj[0x80];
    uint64_t r = 8801;
    memcpy(med_ship + 8, &r, 8);
    r = 8802;
    memcpy(npc_obj + 8, &r, 8);
    r = 0;
    memcpy(leak_obj + 8, &r, 8);
    actor_all_armed = 1;
    actor_all_epoch_tick = UINT64_MAX;
    actor_all_ship_depth = 0;
    laa_ml_installed = 1;
    laa_ml_calls = laa_ml_keyed = laa_ml_fixture = laa_ml_native = 0;
    laa_ship_original_override = taa_ship_original;
    uint64_t *word = actor_all_tls_rng();
    *word = 0x1234;
    taa_calls = 0;
    taa_nested_ship = NULL;
    laa_ml_move(med_ship);
    assert(taa_calls == 1 && *word == 0x1234 && laa_ml_calls == 1 && laa_ml_keyed == 1);
    assert(taa_seen == lockstep_seed(actor_all_domains[ACTOR_ALL_SHIP], 55, 0x701, 0, 1, 0));
    laa_ship_original_override = NULL;
    laa_ml_installed = 0;
    actor_all_armed = 0;

    /* 2. move_rng synthetic dispatch (NPC keyed + SignalLeak unkeyed ordinal + Player stand-in) */
    lx_mrng_original_override = t4a_mrng_orig;
    InterlockedExchange(&lx_mrng_active, 1);
    lx_mrng_tick = UINT64_MAX;
    memset((void *)lx_mrng_calls, 0, sizeof(lx_mrng_calls));
    memset((void *)lx_mrng_drew, 0, sizeof(lx_mrng_drew));
    memset((void *)lx_mrng_draws, 0, sizeof(lx_mrng_draws));
    lx_mrng_unkeyed = 0;
    *word = 0x5678;
    t4a_mrng_calls_n = 0;
    lx_mrng_npc(npc_obj);
    assert(t4a_mrng_calls_n == 1 && *word == 0x5678);
    assert(t4a_mrng_seen == lockstep_seed(LX_MRNG_DOMAIN, 55, 0x702, 0u, 0u, WORLD_KEY_SAVED));
    lx_mrng_leak(leak_obj);
    assert(t4a_mrng_calls_n == 2 && *word == 0x5678 && lx_mrng_unkeyed == 1);
    assert(t4a_mrng_seen == lockstep_seed(LX_MRNG_DOMAIN, 55, 0u, 1u, 1u, 0u));
    lx_mrng_player(t4a_mrng_orig, leak_obj, 0xf1a7e00000000001ULL);
    assert(t4a_mrng_calls_n == 3 && *word == 0x5678);
    assert(t4a_mrng_seen == lockstep_seed(LX_MRNG_DOMAIN, 55, 0xf1a7e00000000001ULL, LX_MRNG_PLAYER, 0u, 0u));
    char status[768];
    assert(lx_mrng_status(status, sizeof(status)) > 0 && strstr(status, "npc=1/") &&
           strstr(status, "leak=1/") && strstr(status, "player=1/"));
    InterlockedExchange(&lx_mrng_active, 0);
    lx_mrng_original_override = NULL;

    /* 3. view_events synthetic drop vs pass */
    lx_vev_native_post = t4a_vev_fake_post;
    for (unsigned i = 0; i < LX_VEV_KINDS; i++) {
        lx_vev_dtors[i] = t4a_vev_fake_dtor;
    }
    t4a_vev_dtor_calls = t4a_vev_post_calls = 0;
    memset((void *)lx_vev_dropped, 0, sizeof(lx_vev_dropped));
    lx_vev_passed = 0;
    InterlockedExchange(&lx_vev_on, 1);
    unsigned char fake_ev[24];
    uintptr_t vt = (uintptr_t)LX(lx_vev_sites[0].vtable_va);
    memcpy(fake_ev, &vt, 8);
    assert(lx_vev_post(NULL, fake_ev, 1.0, 1) == 0 && t4a_vev_dtor_calls == 1 && t4a_vev_post_calls == 0);
    vt = 0x12345678u;
    memcpy(fake_ev, &vt, 8);
    assert(lx_vev_post(NULL, fake_ev, 1.0, 1) == 42u && t4a_vev_dtor_calls == 1 && t4a_vev_post_calls == 1);
    InterlockedExchange(&lx_vev_on, 0);

    /* 4. path_determinism_restamp (nav_walk_stamp) */
    path_det_armed = 1;
    path_det_mask = PATH_DET_REFRESH_BIT;
    path_det_restamp = 0;
    stats.issued = 0;
    assert(path_det_restamp_arm() == 1 && path_det_restamp == 1);
    path_det_armed = 0;
    path_det_mask = 0;
    path_det_restamp = 0;

    /* 5. nav_local_hold synthetic dispatch (refresh hold + preview step hold) */
    stats.issued = 60;
    lx_nrw_original_override = t4a_nrw_orig;
    lx_nlh_step_native = t4a_nlh_step_orig;
    t4a_nrw_orig_calls = t4a_nlh_step_calls = 0;
    lx_nlh_held = lx_nlh_ticks = lx_nlh_pairs = lx_nlh_steps_held = 0;
    lx_nlh_text_used = 0;
    memset(lx_nlh_scopes, 0, sizeof(lx_nlh_scopes));
    InterlockedExchange(&lx_nlh_on, 1);
    unsigned char fake_nav[0xd0];
    memset(fake_nav, 0, sizeof(fake_nav));
    void *owner_p = med_ship;
    double old_stamp = 1.0, cur_now = 2.0;
    uint32_t old_cursor = 0, bank_sel = 1;
    memcpy(fake_nav + LX_NRW_OWNER, &owner_p, 8);
    memcpy(fake_nav + LX_NRW_STAMP, &old_stamp, 8);
    memcpy(fake_nav + LX_NRW_CURSOR, &old_cursor, 4);
    memcpy(gate_tls_time(gate_tls_self()), &cur_now, 8);
    {
        uintptr_t bpage = (uintptr_t)LX(LX_BANK_READ_VA) & ~(uintptr_t)(GATE_PAGE - 1);
        assert(!mprotect((void *)bpage, GATE_PAGE, PROT_READ | PROT_WRITE));
    }
    memcpy(LX(LX_BANK_READ_VA), &bank_sel, 4);
    /* Outside local scope -> passes through */
    InterlockedExchange(&lx_pres_open, 0);
    InterlockedExchange(&lx_rrng_in_slot, 0);
    InterlockedExchange(&lx_uirep_ui_depth, 0);
    assert(lx_nrw_hook(fake_nav, NULL, NULL, NULL) == 77u && t4a_nrw_orig_calls == 1 && lx_nlh_held == 0);
    lx_nlh_step(NULL, NULL, 0.016f, 2.0);
    assert(t4a_nlh_step_calls == 1 && lx_nlh_steps_held == 0);
    /* Inside present scope -> held */
    InterlockedExchange(&lx_pres_open, 1);
    assert(lx_nrw_hook(fake_nav, NULL, NULL, NULL) == 0u && t4a_nrw_orig_calls == 1 && lx_nlh_held == 1 &&
           lx_nlh_scopes[LX_NLH_PRESENT - 1u] == 1);
    lx_nlh_step(NULL, NULL, 0.016f, 2.0);
    assert(t4a_nlh_step_calls == 1 && lx_nlh_steps_held == 1);
    char nlh_rows[512];
    assert(lx_nlh_take_rows(nlh_rows, sizeof(nlh_rows)) > 0 && strstr(nlh_rows, "scope=present"));
    InterlockedExchange(&lx_pres_open, 0);
    InterlockedExchange(&lx_nlh_on, 0);
    lx_nrw_original_override = NULL;

    /* 6. ship_sound_rng synthetic split */
    lx_ss_original_override = t4a_ss_orig;
    lx_ss_mode = LX_SS_SPLIT;
    lx_ss_calls = lx_ss_drew = lx_ss_draws = lx_ss_counter = 0;
    InterlockedExchange(&lx_ss_active, 1);
    uint64_t *tls_w = gate_tls_rng(gate_tls_self());
    *tls_w = 0x9999;
    t4a_ss_calls_n = 0;
    assert(lx_ss_wrapper(med_ship, NULL, NULL, 0) == 99u && t4a_ss_calls_n == 1 && *tls_w == 0x9999);
    assert(t4a_ss_seen == lockstep_seed(LX_SS_DOMAIN, 1u, 0, 0, 0, 0) && lx_ss_drew == 1 && lx_ss_draws == 1);
    InterlockedExchange(&lx_ss_active, 0);
    lx_ss_original_override = NULL;

    /* 7. present_rng synthetic effect + combat + unpicked skip */
    lx_prng_word_test = t4a_prng_word_fn;
    lx_prng_unpicked_test = t4a_prng_unpicked_fn;
    lx_prng_effect_original_test = t4a_prng_eff_orig;
    lx_prng_combat_original_test = t4a_prng_cmb_orig;
    lx_prng_installed = 1;
    lx_prng_swap = 3u;
    memset(lx_prng_calls, 0, sizeof(lx_prng_calls));
    memset(lx_prng_drew, 0, sizeof(lx_prng_drew));
    memset(lx_prng_draws, 0, sizeof(lx_prng_draws));
    lx_prng_counter = 0;
    lx_prng_unpicked = 0;
    lx_prng_effect_tick = UINT64_MAX;
    lx_prng_effect_key_count = 0;
    t4a_prng_eff_calls = t4a_prng_cmb_calls = 0;
    t4a_prng_word_val = 0xaaaa1111ULL;
    assert(lx_prng_effect(NULL, NULL, NULL, NULL, 0, 0, 1.0, (uint64_t)(uintptr_t)med_ship) == 123u);
    assert(t4a_prng_eff_calls == 1 && t4a_prng_word_val == 0xaaaa1111ULL && lx_prng_calls[0] == 1 &&
           lx_prng_drew[0] == 1 && lx_prng_draws[0] == 1);
    t4a_prng_unpicked_flag = 1;
    lx_prng_combat(med_ship);
    assert(t4a_prng_cmb_calls == 0 && lx_prng_unpicked == 1);
    t4a_prng_unpicked_flag = 0;
    lx_prng_combat(med_ship);
    assert(t4a_prng_cmb_calls == 1 && t4a_prng_word_val == 0xaaaa1111ULL && lx_prng_calls[1] == 1 &&
           lx_prng_drew[1] == 1 && lx_prng_draws[1] == 1 &&
           t4a_prng_seen_cmb == lockstep_seed(LX_PRNG_DOMAIN, 1u, 0, 0, 0, 0));
    lx_prng_installed = 0;
    lx_prng_word_test = NULL;
    lx_prng_unpicked_test = NULL;
    lx_prng_effect_original_test = NULL;
    lx_prng_combat_original_test = NULL;

    /* 8. view_points synthetic multi-player max evaluation + floor 9 + ship_bodies + gate_sweep */
    static unsigned char vp_page[LX_VIEW_PAGE_BYTES];
    static unsigned char vp_ship1[0x200], vp_ship2[0x200], vp_target[0x200], vp_gate[0x200];
    memset(vp_page, 0, sizeof(vp_page));
    memset(vp_ship1, 0, sizeof(vp_ship1));
    memset(vp_ship2, 0, sizeof(vp_ship2));
    memset(vp_target, 0, sizeof(vp_target));
    memset(vp_gate, 0, sizeof(vp_gate));
    uint64_t id1 = 0x1001, id2 = 0x1002, idt = 0x1003, idg = 0x2001;
    memcpy(vp_ship1 + 8, &id1, 8);
    memcpy(vp_ship2 + 8, &id2, 8);
    memcpy(vp_target + 8, &idt, 8);
    memcpy(vp_gate + 8, &idg, 8);
    unsigned char *saved_vp_page = lx_view_page;
    lx_view_page = vp_page;
    lx_view_points[0] = vp_ship1;
    lx_view_points[1] = vp_ship2;
    lx_view_ids[0] = id1;
    lx_view_ids[1] = id2;
    lx_view_count = 2;
    lx_view_latched = 1;
    lx_view_mode = LX_VIEW_PLAYERS;
    lx_view_installed = 1;
    InterlockedExchange(&lx_view_active, 1);
    t4a_view_obj_near = vp_ship2;
    /* Evaluating vp_target over {vp_ship1, vp_ship2}: max(2, 8) == 8 */
    assert(lx_view_evaluate(t4a_view_fake_compute, vp_target) == 8);
    /* Evaluating vp_ship1 itself: 7 raised to floor 9 */
    lx_view_point_floors = 0;
    assert(lx_view_evaluate(t4a_view_fake_compute, vp_ship1) == 9 && lx_view_point_floors == 1);

    /* 9. ship_bodies synthetic: vp_ship2 is within 250 km of vp_target -> returns 1 */
    lx_sbody_installed = 1;
    lx_sbody_asks = lx_sbody_near_count = lx_sbody_self = 0;
    lx_sbody_gtr_override = t4a_sbody_fake_gtr;
    assert(lx_sbody_near(vp_ship2) == 1 && lx_sbody_self == 1 && lx_sbody_near_count == 1);
    assert(lx_sbody_near(vp_target) == 1 && lx_sbody_near_count == 2);
    t4a_view_obj_near = NULL;
    assert(lx_sbody_near(vp_target) == 0);
    lx_sbody_gtr_override = NULL;
    lx_sbody_installed = 0;

    /* 10. gate_sweep synthetic: ship crosses z=+100 -> z=-100 on consecutive ticks, fired 3 ticks later */
    memset(lx_gsw_entries, 0, sizeof(lx_gsw_entries));
    lx_gsw_updates = lx_gsw_crossings = lx_gsw_taken = lx_gsw_fired = lx_gsw_left = 0;
    lx_gsw_gtr_override = t4a_gsw_fake_gtr;
    lx_gsw_disc_override = t4a_gsw_fake_disc;
    lx_gsw_is_class_override = t4a_gsw_fake_is_class;
    lx_gsw_sector_override = t4a_gsw_fake_sector;
    lx_gsw_trigger_native = t4a_gsw_fake_trigger;
    t4a_gsw_sector_val = vp_gate;
    t4a_gsw_fired_n = 0;
    lx_gsw_installed = 1;
    stats.issued = 100;
    t4a_gsw_z = 100.0f;
    lx_gsw_sweep(vp_gate);
    assert(lx_gsw_crossings == 0);
    stats.issued = 101;
    t4a_gsw_z = -100.0f;
    lx_gsw_sweep(vp_gate);
    assert(lx_gsw_crossings == 2); /* both vp_ship1 & vp_ship2 crossed */
    stats.issued = 103;
    lx_gsw_tick();
    assert(t4a_gsw_fired_n == 0); /* delay is 3 ticks -> due at tick 104 */
    stats.issued = 104;
    lx_gsw_tick();
    assert(t4a_gsw_fired_n == 2 && lx_gsw_fired == 2);
    lx_gsw_installed = 0;
    lx_gsw_gtr_override = NULL;
    lx_gsw_disc_override = NULL;
    lx_gsw_is_class_override = NULL;
    lx_gsw_sector_override = NULL;

    InterlockedExchange(&lx_view_active, 0);
    lx_view_installed = 0;
    lx_view_latched = 0;
    lx_view_count = 0;
    lx_view_page = saved_vp_page;

    world_identity_installed = 0;
    world_identity_count = 0;
    free(world_identities);
    world_identities = NULL;
    printf("tier 4A linux PASS\n");
}

/* Real ELF64 image verification: pins, atomic patches, ownership checks, and byte-exact restoration. */
static void test_tier4a_elf(void) {
    /* 1. actor_rng_ml: ShipMedium & ShipLarge vtable slots hold LX_SHIP_MOVE_VA */
    void *raw_m = NULL, *raw_l = NULL;
    memcpy(&raw_m, LX(LX_SHIP_MEDIUM_MOVE_SLOT_VA), 8);
    memcpy(&raw_l, LX(LX_SHIP_LARGE_MOVE_SLOT_VA), 8);
    assert(raw_m == (void *)(uintptr_t)LX_SHIP_MOVE_VA && raw_l == (void *)(uintptr_t)LX_SHIP_MOVE_VA);
    for (unsigned i = 0; i < 2u; i++) {
        uintptr_t page = (uintptr_t)LX(laa_ml_entries[i]) & ~(uintptr_t)(GATE_PAGE - 1);
        assert(!mprotect((void *)page, GATE_PAGE, PROT_READ | PROT_WRITE));
        put64(LX(laa_ml_entries[i]), (uint64_t)(uintptr_t)LX(LX_SHIP_MOVE_VA));
    }
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    laa_page = NULL;
    world_identity_installed = 1;
    assert(laa_ship_install() && laa_agent_install() && laa_arm());
    assert(laa_ml_arm() && laa_ml_installed && laa_ml_slots == 3u && laa_ml_owned() && laa_owned());
    assert(laa_ml_slot(0) == (void *)laa_ml_move && laa_ml_slot(1) == (void *)laa_ml_move);
    laa_restore();
    assert(!laa_ml_installed && !laa_ml_slots && laa_restored);
    assert(laa_ml_slot(0) == LX(LX_SHIP_MOVE_VA) && laa_ml_slot(1) == LX(LX_SHIP_MOVE_VA));
    world_identity_installed = 0;

    /* 2. move_rng: NPC & SignalLeak Move slots */
    void *raw_npc = NULL, *raw_leak = NULL;
    memcpy(&raw_npc, LX(LX_MRNG_NPC_SLOT_VA), 8);
    memcpy(&raw_leak, LX(LX_MRNG_LEAK_SLOT_VA), 8);
    assert(raw_npc == (void *)(uintptr_t)LX_MRNG_NPC_MOVE_VA &&
           raw_leak == (void *)(uintptr_t)LX_MRNG_LEAK_MOVE_VA);
    for (unsigned i = 0; i < LX_MRNG_SITES; i++) {
        uintptr_t page = (uintptr_t)LX(lx_mrng_sites[i].slot_va) & ~(uintptr_t)(GATE_PAGE - 1);
        assert(!mprotect((void *)page, GATE_PAGE, PROT_READ | PROT_WRITE));
        put64(LX(lx_mrng_sites[i].slot_va), (uint64_t)(uintptr_t)LX(lx_mrng_sites[i].move_va));
    }
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    assert(lx_mrng_arm() && lx_mrng_installed && lx_mrng_owned());
    lx_mrng_restore();
    assert(!lx_mrng_installed && lx_mrng_restored);
    void *after_npc = NULL, *after_leak = NULL;
    memcpy(&after_npc, LX(LX_MRNG_NPC_SLOT_VA), 8);
    memcpy(&after_leak, LX(LX_MRNG_LEAK_SLOT_VA), 8);
    assert(after_npc == LX(LX_MRNG_NPC_MOVE_VA) && after_leak == LX(LX_MRNG_LEAK_MOVE_VA));

    /* 3. turret_boot: Defensible::Move comisd+jb site */
    unsigned char tboot_orig[16];
    memcpy(tboot_orig, LX(LX_TBOOT_BLOCK_VA), 16);
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    lx_tboot_page = NULL;
    assert(lx_tboot_pins() && lx_tboot_arm() && lx_tboot_installed && lx_tboot_check());
    assert(__atomic_load_n(&lx_tboot_skip_flag, __ATOMIC_SEQ_CST) == 1);
    boot_phase = 3;
    stats.issued = 1;
    lx_tboot_sync();
    assert(__atomic_load_n(&lx_tboot_skip_flag, __ATOMIC_SEQ_CST) == 0);
    lx_tboot_restore();
    assert(!lx_tboot_installed && !memcmp(tboot_orig, LX(LX_TBOOT_BLOCK_VA), 16));

    /* 4. view_events: 4 ViewActivatedEvent PostEvent sites */
    unsigned char vev_orig_blocks[LX_VEV_KINDS][16];
    for (unsigned i = 0; i < LX_VEV_KINDS; i++) {
        memcpy(vev_orig_blocks[i], LX(lx_vev_sites[i].block_va), 16);
    }
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    lx_vev_page = NULL;
    assert(lx_vev_pins() && lx_vev_arm() && lx_vev_installed && lx_vev_swapped == 0xfu);
    lx_vev_restore();
    assert(!lx_vev_installed && !lx_vev_swapped);
    for (unsigned i = 0; i < LX_VEV_KINDS; i++) {
        assert(!memcmp(vev_orig_blocks[i], LX(lx_vev_sites[i].block_va), 16));
    }

    /* 5. nav_local_hold: RefreshFromPathingState prologue + LinearFlightControlModel::step vtable slot */
    unsigned char nrw_orig[16];
    memcpy(nrw_orig, LX(LX_PATH_REFRESH_VA), 16);
    void *raw_step = NULL;
    memcpy(&raw_step, LX(LX_NLH_STEP_SLOT_VA), 8);
    assert(raw_step == (void *)(uintptr_t)LX_NLH_STEP_VA);
    {
        uintptr_t page = (uintptr_t)LX(LX_NLH_STEP_SLOT_VA) & ~(uintptr_t)(GATE_PAGE - 1);
        assert(!mprotect((void *)page, GATE_PAGE, PROT_READ | PROT_WRITE));
        put64(LX(LX_NLH_STEP_SLOT_VA), (uint64_t)(uintptr_t)LX(LX_NLH_STEP_VA));
    }
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    lx_nrw_page = NULL;
    assert(lx_nlh_arm(1) && lx_nrw_installed && lx_nlh_step_installed && lx_nrw_check());
    assert(lx_nrw_walk_refresh() == lx_nrw_page + LX_NRW_TRAMP);
    lx_nrw_restore();
    assert(!lx_nrw_installed && !lx_nlh_step_installed && lx_nrw_restored);
    assert(!memcmp(nrw_orig, LX(LX_PATH_REFRESH_VA), 16));
    void *after_step = NULL;
    memcpy(&after_step, LX(LX_NLH_STEP_SLOT_VA), 8);
    assert(after_step == LX(LX_NLH_STEP_VA));

    /* 6. ship_sound_rng: 7 ship vtables +0x2448 -> 0x1173440 */
    for (unsigned i = 0; i < LX_SS_VTABLES; i++) {
        void *raw_ss = NULL;
        memcpy(&raw_ss, LX(lx_ss_vtables[i] + LX_SS_SLOT), 8);
        assert(raw_ss == (void *)(uintptr_t)LX_SS_TARGET_VA);
        uintptr_t page = (uintptr_t)LX(lx_ss_vtables[i] + LX_SS_SLOT) & ~(uintptr_t)(GATE_PAGE - 1);
        assert(!mprotect((void *)page, GATE_PAGE, PROT_READ | PROT_WRITE));
        put64(LX(lx_ss_vtables[i] + LX_SS_SLOT), (uint64_t)(uintptr_t)LX(LX_SS_TARGET_VA));
    }
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    assert(lx_ss_pins() && lx_ss_arm(LX_SS_SPLIT) && lx_ss_installed && lx_ss_check());
    lx_ss_restore();
    assert(!lx_ss_installed && lx_ss_restored);
    for (unsigned i = 0; i < LX_SS_VTABLES; i++) {
        void *after_ss = NULL;
        memcpy(&after_ss, LX(lx_ss_vtables[i] + LX_SS_SLOT), 8);
        assert(after_ss == LX(LX_SS_TARGET_VA));
    }

    /* 7. present_rng: SpawnEffect (0x17976b0) & PlayerCombatCheck (0x136ffe0) prologues */
    unsigned char prng_orig[LX_PRNG_ENTRIES][16];
    for (unsigned i = 0; i < LX_PRNG_ENTRIES; i++) {
        memcpy(prng_orig[i], LX(lx_prng_entries[i].va), 16);
    }
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    lx_prng_page = NULL;
    assert(lx_prng_pins() && lx_prng_arm_mode(3u) && lx_prng_installed && lx_prng_on == 3u && lx_prng_check());
    lx_prng_restore();
    assert(!lx_prng_installed && !lx_prng_on);
    for (unsigned i = 0; i < LX_PRNG_ENTRIES; i++) {
        assert(!memcmp(prng_orig[i], LX(lx_prng_entries[i].va), 16));
    }

    /* 8. view_points: 21 g_Universe loads + SetAttention slot-712 call + ConnectTo call + 9 triggers */
    uint32_t vp_orig_loads[LX_VIEW_LOADS];
    for (unsigned i = 0; i < LX_VIEW_LOADS; i++) {
        memcpy(&vp_orig_loads[i], LX(lx_view_universe_loads[i]) + 3, 4);
    }
    unsigned char vp_orig_call[6], vp_orig_conn[5];
    memcpy(vp_orig_call, LX(LX_VIEW_COMPUTE_CALL_VA), 6);
    memcpy(vp_orig_conn, LX(LX_VIEW_CONNECT_CALL_VA), 5);
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    lx_view_page = NULL;
    assert(lx_view_pins() && lx_view_trigger_sites_ok());
    assert(lx_view_arm(LX_VIEW_PLAYERS) && lx_view_installed && lx_view_check());
    assert(lx_view_loads_on == ((1u << LX_VIEW_LOADS) - 1u) && lx_view_call_on && lx_view_connect_on);
    lx_view_restore();
    assert(!lx_view_installed && lx_view_restored);
    for (unsigned i = 0; i < LX_VIEW_LOADS; i++) {
        uint32_t now_d = 0;
        memcpy(&now_d, LX(lx_view_universe_loads[i]) + 3, 4);
        assert(now_d == vp_orig_loads[i]);
    }
    assert(!memcmp(vp_orig_call, LX(LX_VIEW_COMPUTE_CALL_VA), 6));
    assert(!memcmp(vp_orig_conn, LX(LX_VIEW_CONNECT_CALL_VA), 5));

    /* 9. ship_bodies: U::Ship::vfunc876 zone & far sites + 6.25e10f range pin */
    unsigned char sb_orig_z[9], sb_orig_f[6];
    memcpy(sb_orig_z, LX(LX_SBODY_ZONE_SITE_VA), 9);
    memcpy(sb_orig_f, LX(LX_SBODY_FAR_SITE_VA), 6);
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    lx_sbody_page = NULL;
    assert(lx_sbody_pins() && lx_sbody_arm() && lx_sbody_installed && lx_sbody_check());
    lx_sbody_restore();
    assert(!lx_sbody_installed);
    assert(!memcmp(sb_orig_z, LX(LX_SBODY_ZONE_SITE_VA), 9));
    assert(!memcmp(sb_orig_f, LX(LX_SBODY_FAR_SITE_VA), 6));

    /* 10. gate_sweep: U::Gate vtable slots +0x1558 and +0x21f0 */
    {
        void *raw_u = NULL, *raw_t = NULL;
        memcpy(&raw_u, LX(LX_GSW_UPDATE_SLOT_VA), 8);
        memcpy(&raw_t, LX(LX_GSW_TRIGGER_SLOT_VA), 8);
        assert(raw_u == (void *)(uintptr_t)LX_GSW_UPDATE_VA &&
               raw_t == (void *)(uintptr_t)LX_GSW_TRIGGER_VA);
        uintptr_t p1 = (uintptr_t)LX(LX_GSW_UPDATE_SLOT_VA) & ~(uintptr_t)(GATE_PAGE - 1);
        uintptr_t p2 = (uintptr_t)LX(LX_GSW_TRIGGER_SLOT_VA) & ~(uintptr_t)(GATE_PAGE - 1);
        assert(!mprotect((void *)p1, GATE_PAGE, PROT_READ | PROT_WRITE));
        assert(!mprotect((void *)p2, GATE_PAGE, PROT_READ | PROT_WRITE));
        put64(LX(LX_GSW_UPDATE_SLOT_VA), (uint64_t)(uintptr_t)LX(LX_GSW_UPDATE_VA));
        put64(LX(LX_GSW_TRIGGER_SLOT_VA), (uint64_t)(uintptr_t)LX(LX_GSW_TRIGGER_VA));
    }
    reset_session();
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    assert(lx_gsw_pins() && lx_gsw_arm() && lx_gsw_installed && lx_gsw_check());
    lx_gsw_restore();
    assert(!lx_gsw_installed);
    {
        void *after_u = NULL, *after_t = NULL;
        memcpy(&after_u, LX(LX_GSW_UPDATE_SLOT_VA), 8);
        memcpy(&after_t, LX(LX_GSW_TRIGGER_SLOT_VA), 8);
        assert(after_u == LX(LX_GSW_UPDATE_VA) && after_t == LX(LX_GSW_TRIGGER_VA));
    }

    printf("tier 4A ELF PASS\n");
}

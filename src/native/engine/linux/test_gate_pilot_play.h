/* White-box synthetic + real-ELF64 611726 tests for Slice 2D-3:
 *   2D-3A: Secondary U::Player construction/seating + pilot_stock PSTK_VERSION=5 codec & MultiMap replay
 *   2D-3B: Presentation scope (UI/Sound/Camera refill/pick) with SIM write discard & RNG preservation
 *   2D-3C: pilot_fire (Mindless trigger + PFIRE_1 receipt), pilot_aim (Mindless vtable + PAIM_RCP),
 *          and pilot_early (ADAPT_WITH_PILOT: NGEARLY|5, NGDELAY|5, same-step staging & FNV-1a ledger).
 * Included by test_gate_linux.c only. */

/* ---- 2D-3A helpers ---- */
static unsigned char tp_fake_p1[0x7000];
static unsigned char tp_fake_p2[0x7000];
static unsigned char tp_fake_ship2[0x700];
static unsigned char tp_fake_room2[0x200];
static unsigned char tp_fake_ctrl2[0x100];
static unsigned tp_take_calls;
static unsigned char *tp_take_player_seen;

static int tp_fake_make(unsigned char **p1_out, unsigned char **made_out) {
    *p1_out = tp_fake_p1;
    *made_out = tp_fake_p2;
    return 1;
}

static void tp_fake_take(void *ship) {
    assert(ship == tp_fake_ship2);
    unsigned char **pslot = lx_universe_player_slot();
    tp_take_player_seen = pslot ? *pslot : NULL;
    ++tp_take_calls;
}

static void *tp_fake_get_pc(void) {
    return tp_fake_ctrl2;
}

static struct {
    unsigned kind;
    int id;
    uint32_t value;
    unsigned char *player;
} tp_dispatched[16];
static unsigned tp_dispatch_count;

static void tp_record_dispatch(unsigned kind, int id, uint32_t value) {
    if (tp_dispatch_count < 16u) {
        unsigned char **pslot = lx_universe_player_slot();
        tp_dispatched[tp_dispatch_count].kind = kind;
        tp_dispatched[tp_dispatch_count].id = id;
        tp_dispatched[tp_dispatch_count].value = value;
        tp_dispatched[tp_dispatch_count].player = pslot ? *pslot : NULL;
    }
    ++tp_dispatch_count;
}

static void test_pilot_stock_and_seating_linux(void) {
    static unsigned char fake_u[0x500];
    memset(fake_u, 0, sizeof(fake_u));
    memset(tp_fake_p1, 0, sizeof(tp_fake_p1));
    memset(tp_fake_p2, 0, sizeof(tp_fake_p2));
    memset(tp_fake_ship2, 0, sizeof(tp_fake_ship2));
    memset(tp_fake_room2, 0, sizeof(tp_fake_room2));
    void *uptr = fake_u;
    memcpy(LX(LX_UNIVERSE_VA), &uptr, 8);
    unsigned char *p1 = tp_fake_p1;
    memcpy(fake_u + LX_PLAYER_SINGLETON, &p1, 8);
    uint64_t ship2_id = 0x22220001ULL;
    memcpy(tp_fake_ship2 + LX_COMP_ID, &ship2_id, 8);
    LX(LX_PC_BANK_VA)[0] = 0x33;

    /* 1. Secondary U::Player construct & seat via overrides. */
    memset(&lx_pslots, 0, sizeof(lx_pslots));
    lx_pslot_p1 = NULL;
    lx_pslot_make_override = tp_fake_make;
    lx_pslot_take_override = tp_fake_take;
    lx_pslot_get_pc_override = tp_fake_get_pc;
    tp_take_calls = 0;
    tp_take_player_seen = NULL;

    assert(lx_pslot_construct(2) == 1 && lx_pslots[2].player == tp_fake_p2);
    assert(lx_pslot_seat_ship(2, tp_fake_ship2, tp_fake_room2) == 1);
    assert(tp_take_calls == 1 && tp_take_player_seen == tp_fake_p2);
    assert(*lx_universe_player_slot() == tp_fake_p1); /* canonical P1 restored */
    assert(lx_pslots[2].seated == 1 && lx_pslots[2].controller == tp_fake_ctrl2);
    assert(*(unsigned char **)(tp_fake_p2 + LX_COMP_PARENT) == tp_fake_room2);
    assert(lx_pslots[2].vector[0] == tp_fake_ship2);

    /* 2. PSTK_VERSION=5 wire record codec parity (events + cursor + aim + pick + ledger). */
    lx_pilot_early = 1;
    lx_pstk_record rec;
    memset(&rec, 0, sizeof(rec));
    rec.flags = LX_PSTK_FLAG_ACTIVE | LX_PSTK_FLAG_CURSOR | LX_PSTK_FLAG_AIM | LX_PSTK_FLAG_FIRE | LX_PSTK_FLAG_PICK;
    rec.capture16 = 100u;
    rec.cursor[0] = 0.25f;
    rec.cursor[1] = -0.5f;
    rec.cursor[2] = 0.125f;
    rec.aim[0] = 10.0f;
    rec.aim[1] = 20.0f;
    rec.aim[2] = 500.0f;
    rec.steer = 1u | LX_PAIM_STEER_MANUAL | LX_PAIM_STEER_ASSIST;
    rec.count = 3u;
    rec.events[0] = (lx_pstk_event){LX_PSTK_ACTION, 0x7bu, 0u}; /* STOP action */
    rec.events[1] = (lx_pstk_event){LX_PSTK_STATE, 2u, 1u};     /* flight state */
    float throttle = 0.75f;
    uint32_t tbits = 0;
    memcpy(&tbits, &throttle, 4);
    rec.events[2] = (lx_pstk_event){LX_PSTK_RANGE, 4u, tbits}; /* throttle range */
    rec.pick = 0x9988776655443322ULL;
    rec.pick_point[0] = 1.0f;
    rec.pick_vector[2] = 1.0f;
    rec.pick_distance = 123.5f;
    rec.has_ledger = 1;
    rec.ledger = 0xdeadbeefu;

    unsigned char enc[LX_PSTK_BYTES_MAX];
    unsigned elen = lx_pstk_encode(&rec, enc);
    assert(elen == LX_PSTK_HEAD + 3u * LX_PSTK_EVENT + LX_PSTK_PICK + 4u);
    assert(enc[0] == LX_PSTK_VERSION && (enc[42] & 0x80u) != 0 && (enc[42] & 0x7fu) == 3u);
    lx_pstk_record dec;
    assert(lx_pstk_decode(enc, elen, &dec) == 1);
    assert(dec.flags == rec.flags && dec.capture16 == 100u && dec.count == 3u && dec.has_ledger == 1 &&
           dec.ledger == 0xdeadbeefu && dec.pick == rec.pick && fabsf(dec.pick_distance - 123.5f) < 1e-5f);
    assert(dec.events[0].kind == LX_PSTK_ACTION && dec.events[0].id == 0x7bu);
    assert(dec.events[1].kind == LX_PSTK_STATE && dec.events[1].id == 2u && dec.events[1].value == 1u);
    assert(dec.events[2].kind == LX_PSTK_RANGE && dec.events[2].id == 4u && dec.events[2].value == tbits);

    /* Refused IDs (e.g. PAUSE 0x75) must fail decode. */
    rec.events[0] = (lx_pstk_event){LX_PSTK_ACTION, 0x75u, 0u};
    elen = lx_pstk_encode(&rec, enc);
    assert(lx_pstk_decode(enc, elen, &dec) == 0);
    rec.events[0] = (lx_pstk_event){LX_PSTK_ACTION, 0x7bu, 0u};

    /* 3. XLib::MultiMap RB-tree traversal test (matching 0x1fa6770 / 0x1050fa0). */
    lx_imap_node n1 = {0}, n2 = {0}, n3 = {0};
    n2.key = 4;
    n2.handler = (void *)LX(LX_PC_RANGE_HANDLER_VA);
    n2.left = &n1;
    n2.right = &n3;
    n1.parent = &n2;
    n1.key = 2;
    n1.handler = (void *)LX(LX_PC_STATE_HANDLER_VA);
    n3.parent = &n2;
    n3.key = 4;
    n3.handler = (void *)LX(LX_PC_RANGE_HANDLER_VA);
    unsigned char fake_hdr[0x40];
    memset(fake_hdr, 0, sizeof(fake_hdr));
    lx_imap_node *rootp = &n2;
    memcpy(fake_hdr + 8u, &rootp, 8);
    lx_imap_node *upper = NULL;
    lx_imap_node *first = lx_imap_first(fake_hdr, 4, &upper);
    assert(first == &n2 && lx_imap_next(first) == &n3 && lx_imap_next(&n3) == upper && upper == NULL);

    /* 4. Per-slot stock replay (slot 1 on P1, slot 2 inside P2 scope!) + PSTOCK_1 receipt. */
    lx_pilot_early = 0;
    lx_pilot_delay = 2u;
    lx_pilot_start = 10u;
    lx_pilot_stop = 200u;
    lx_pilot_slot_count = 2u;
    lx_pilot_absent_mask = 0u;
    lx_pstk_armed = 1;
    lx_pstk_capturing = 1;
    lx_pstk_slot_mask = 3u;
    lx_pstk_first_apply = 12u;
    lx_pstk_dispatch_override = tp_record_dispatch;
    memset(lx_pstk_ring, 0, sizeof(lx_pstk_ring));
    memset(lx_pstk_slot_frames, 0, sizeof(lx_pstk_slot_frames));

    lx_pstk_record r1 = {0}, r2 = {0};
    r1.flags = LX_PSTK_FLAG_ACTIVE | LX_PSTK_FLAG_FIRE;
    r1.capture16 = 10u;
    r1.count = 1u;
    r1.events[0] = (lx_pstk_event){LX_PSTK_STATE, 2u, 1u};
    r2.flags = LX_PSTK_FLAG_ACTIVE | LX_PSTK_FLAG_AIM;
    r2.capture16 = 10u;
    r2.aim[0] = 1.0f;
    r2.aim[1] = 2.0f;
    r2.aim[2] = 300.0f;
    r2.steer = LX_PAIM_STEER_MANUAL | LX_PAIM_STEER_ASSIST;
    r2.count = 1u;
    r2.events[0] = (lx_pstk_event){LX_PSTK_ACTION, 0x7bu, 0u};

    unsigned char b1[LX_PSTK_BYTES_MAX], b2[LX_PSTK_BYTES_MAX];
    unsigned l1 = lx_pstk_encode(&r1, b1), l2 = lx_pstk_encode(&r2, b2);
    assert(lx_pstk_stage(1, b1, l1, 10u) == 1);
    assert(lx_pstk_stage(2, b2, l2, 10u) == 1);

    tp_dispatch_count = 0;
    const char *why = "-";
    assert(lx_pstk_frame(12u, &why) == 1);
    assert(tp_dispatch_count == 2u);
    assert(tp_dispatched[0].kind == LX_PSTK_STATE && tp_dispatched[0].id == 2 && tp_dispatched[0].player == tp_fake_p1);
    assert(tp_dispatched[1].kind == LX_PSTK_ACTION && tp_dispatched[1].id == 0x7b &&
           tp_dispatched[1].player == tp_fake_p2);
    assert(*lx_universe_player_slot() == tp_fake_p1);
    assert(lx_pstk_fire_on[0] == 1 && lx_pstk_fire_on[1] == 0);
    assert(lx_pstk_aim_valid[1] == 1 && fabsf(lx_pstk_aim_replay[1][2] - 300.0f) < 1e-5f);

    char ftxt[256];
    assert(lx_pstk_frame_text(ftxt, sizeof(ftxt)) > 0);
    assert(!strncmp(ftxt, "PSTOCK_1:12:1:", 14) && strstr(ftxt, "|S2:1:") != NULL);

    /* Cleanup */
    lx_pstk_dispatch_override = NULL;
    lx_pstk_restore();
    lx_pslot_unseat_slot(2);
    assert(lx_pslots[2].seated == 0 && *(unsigned char **)(tp_fake_p2 + LX_COMP_PARENT) == NULL);
    lx_pslot_make_override = NULL;
    lx_pslot_take_override = NULL;
    lx_pslot_get_pc_override = NULL;
    void *nullp = NULL;
    memcpy(LX(LX_UNIVERSE_VA), &nullp, 8);
    printf("pilot stock (PSTK v5 + MultiMap + secondary U::Player seating) PASS\n");
}

/* ---- 2D-3B: Presentation scope synthetic test ---- */
static void test_pilot_present_linux(void) {
    static unsigned char fake_u[0x500];
    static unsigned char fake_p1[0x7000], fake_p2[0x7000];
    static unsigned char fake_room1[0x100], fake_room2[0x100], fake_ship2[0x100];
    memset(fake_u, 0, sizeof(fake_u));
    memset(fake_p1, 0, sizeof(fake_p1));
    memset(fake_p2, 0, sizeof(fake_p2));
    void *uptr = fake_u;
    memcpy(LX(LX_UNIVERSE_VA), &uptr, 8);
    unsigned char *p1 = fake_p1;
    memcpy(fake_u + LX_PLAYER_SINGLETON, &p1, 8);
    *(unsigned char **)(fake_p1 + LX_COMP_PARENT) = fake_room1;
    *(unsigned char **)(fake_p1 + LX_PRES_VIEW_CACHE) = fake_room1;
    uint32_t bank0 = 0, bank1 = 1;
    memcpy(LX(LX_PRES_VIEW_INDEX_VA), &bank0, 4);
    memcpy(LX(LX_PRES_MAIN_INDEX_VA), &bank1, 4);
    uint32_t zero = 0;
    memcpy(LX(LX_PC_REENTRY_VA), &zero, 4);
    LX(LX_PC_FLIGHT_VA)[0] = 0x01; /* canonical P1 SIM byte */

    memset(&lx_pslots, 0, sizeof(lx_pslots));
    lx_pslot_p1 = fake_p1;
    lx_pslots[2].player = fake_p2;
    lx_pslots[2].ship = fake_ship2;
    lx_pslots[2].room = fake_room2;
    lx_pslots[2].seated = 1;
    lx_pslots[2].store.length =
            lx_vpl_gather(LX_PSLOT_CLASSES, fake_p2, lx_pslots[2].store.data, sizeof(lx_pslots[2].store.data));
    assert(lx_pslots[2].store.length > 0);
    lx_pslots[2].store.valid = 1;

    uint64_t *rng = gate_tls_rng(gate_tls_self());
    *rng = 0x1122334455667788ULL;
    lx_pres_slot = 2u;
    lx_pres_active = 1;
    lx_pres_paused = 0;
    lx_pres_refused = 0;
    lx_pres_rng_moved = 0;

    assert(lx_pres_enter() == 1 && lx_pres_is_open() == 1);
    /* Inside scope: P1's upward parent & view cache point to slot 2's room! */
    assert(*(unsigned char **)(fake_p1 + LX_COMP_PARENT) == fake_room2);
    assert(*(unsigned char **)(fake_p1 + LX_PRES_VIEW_CACHE) == fake_room2);
    /* Simulate a rogue presentation write to a SIM byte AND RNG word! */
    LX(LX_PC_FLIGHT_VA)[0] ^= 0xff;
    *rng = 0x9999999999999999ULL;
    lx_pres_leave();

    /* After leave: every P1 byte, SIM byte, and simulation RNG word is restored bit-for-bit! */
    assert(lx_pres_is_open() == 0);
    assert(*(unsigned char **)(fake_p1 + LX_COMP_PARENT) == fake_room1);
    assert(*(unsigned char **)(fake_p1 + LX_PRES_VIEW_CACHE) == fake_room1);
    assert(LX(LX_PC_FLIGHT_VA)[0] == 0x01);
    assert(*rng == 0x1122334455667788ULL);
    assert(lx_pres_refused >= 1 && lx_pres_rng_moved == 1);

    /* Pause suppresses entering the scope. */
    lx_pres_paused = 1;
    assert(lx_pres_enter() == 0);
    lx_pres_paused = 0;
    lx_pres_active = 0;
    lx_pres_slot = 0;
    void *nullp = NULL;
    memcpy(LX(LX_UNIVERSE_VA), &nullp, 8);
    printf("pilot present scope (SIM write discard + RNG hold + pause) PASS\n");
}

/* ---- 2D-3C: pilot_fire, pilot_aim, and pilot_early (ADAPT_WITH_PILOT) tests ---- */
static void test_pilot_weapons_linux(void) {
    static unsigned char fake_gun[0x400], fake_ctrl[0x100];
    memset(fake_gun, 0, sizeof(fake_gun));
    memset(fake_ctrl, 0, sizeof(fake_ctrl));
    uintptr_t gun_vt = (uintptr_t)LX(LX_PFIRE_WEAPON_VTABLE);
    uintptr_t ctrl_vt = (uintptr_t)LX(LX_PFIRE_MINDLESS_VTABLE);
    memcpy(fake_gun, &gun_vt, 8);
    memcpy(fake_ctrl, &ctrl_vt, 8);
    unsigned char *cptr = fake_ctrl;
    memcpy(fake_gun + LX_PFIRE_CONTROLLER, &cptr, 8);
    fake_gun[LX_PFIRE_FIRING] = 1u;
    uint32_t mag = 42u;
    memcpy(fake_gun + LX_PFIRE_MAGAZINE, &mag, 4);

    memset(lx_pfire_slots, 0, sizeof(lx_pfire_slots));
    lx_pilot_slot_count = 2u;
    lx_pilot_slots[1].saved = 0x2222ULL;
    lx_pilot_start = 10u;
    lx_pilot_stop = 200u;
    lx_pilot_absent_mask = 0u;
    lx_pfire_slots[1].leased = 1;
    lx_pfire_slots[1].count = 1;
    lx_pfire_slots[1].guns[0].object = fake_gun;
    lx_pfire_slots[1].guns[0].controller = fake_ctrl;
    lx_pfire_slots[1].guns[0].runtime = 0x5555ULL;

    lx_pfire_armed = 1;
    lx_pfire_mode = LX_PFIRE_RECORD;
    lx_pstk_armed = 1;
    lx_pstk_slot_mask = 3u;
    stats.issued = 20u;
    lx_pstk_fire_tick[1] = 20u;
    lx_pstk_fire_on[1] = 1u;
    assert(lx_pfire_before_release() == 1);
    assert(fake_ctrl[LX_PFIRE_FLAG] == 1u);

    /* pilot_aim manual_get / aim_hook / locked_get / PAIM_RCP fold */
    lx_paim_armed = 1;
    lx_paim_assist_on = 1;
    lx_pstk_aim_valid[1] = 1u;
    lx_pstk_aim_steer[1] = LX_PAIM_STEER_MANUAL | LX_PAIM_STEER_ASSIST;
    lx_pstk_aim_replay[1][0] = 5.0f;
    lx_pstk_aim_replay[1][1] = -3.0f;
    lx_pstk_aim_replay[1][2] = 400.0f;
    assert(lx_paim_manual_get(fake_ctrl) == 1u);
    float out_aim[3] = {0};
    assert(lx_paim_aim_hook(fake_ctrl, out_aim, NULL, fake_gun, NULL, NULL, 0.0f, 0.0f, 0, 0, 0, 0, 0) == 1u);
    assert(fabsf(out_aim[0] - 5.0f) < 1e-5f && fabsf(out_aim[2] - 400.0f) < 1e-5f);
    assert(lx_paim_locked_get(fake_ctrl) == 1u);

    /* PFIRE_1 receipt includes gun firing state + PAIM_RCP fold. */
    char pfire_txt[128];
    assert(lx_pfire_frame_text(pfire_txt, sizeof(pfire_txt)) > 0);
    assert(!strncmp(pfire_txt, "PFIRE_1:20:1:", 13) && lx_pfire_receipt != 0);

    /* Restore clears trigger byte cleanly. */
    lx_pfire_restore();
    assert(fake_ctrl[LX_PFIRE_FLAG] == 0u && lx_pfire_armed == 0);
    lx_paim_armed = 0;
    lx_pstk_armed = 0;
    stats.issued = 0;
    printf("pilot_fire (+0x91 trigger + PFIRE_1) & pilot_aim (manual/aim/lock + PAIM_RCP) PASS\n");
}

/* Fake Protocol 5 relay verifying ADAPT_WITH_PILOT (NGEARLY|5 & NGDELAY|5 + pilot==lag plan). */
typedef struct {
    int fd, port;
    volatile int quit;
    char token[33];
    unsigned early_seen, delay_seen, states;
} fake_relay_early;

static void *relay_early_thread(void *arg) {
    fake_relay_early *r = arg;
    char buf[2048];
    while (!r->quit) {
        struct sockaddr_in from;
        socklen_t sz = sizeof(from);
        ssize_t n = recvfrom(r->fd, buf, sizeof(buf) - 1, 0, (struct sockaddr *)&from, &sz);
        if (n <= 0) {
            continue;
        }
        buf[n] = 0;
        if (!strncmp(buf, "NGEARLY|5|", 10)) {
            ++r->early_seen;
            continue;
        }
        if (!strncmp(buf, "NGDELAY|5|", 10)) {
            ++r->delay_seen;
            continue;
        }
        if (strncmp(buf, "NGSTATE|5|", 10)) {
            continue;
        }
        char tok[64], dig[80], blob[GATE_BLOB_HEX_MAX + 1];
        unsigned slot = 0, clients = 0, epoch = 0;
        unsigned long long tick = 0, game = 0, real = 0;
        blob[0] = 0;
        int matched = sscanf(buf, "NGSTATE|5|%32[0-9a-f]|%u|%llu|%16llx|%16llx|%64[0-9a-f]|%u|%u|%480s", tok,
                             &slot, &tick, &game, &real, dig, &clients, &epoch, blob);
        if (matched < 8) {
            continue;
        }
        ++r->states;
        char reply[1024];
        int m = 0;
        if (tick >= 3) {
            m = snprintf(reply, sizeof(reply), "NGSTOP|5|%s|1|%llu", r->token, tick);
        } else {
            /* Plan with pilot == lag == 2 (only accepted when ADAPT_WITH_PILOT + pilot_early + pearly_ready!). */
            unsigned long long want = tick + 1;
            if (want == 1) {
                m = snprintf(reply, sizeof(reply), "NGGO|5|%s|1|1|-|1|0:2:2|00||", r->token);
            } else {
                m = snprintf(reply, sizeof(reply), "NGGO|5|%s|1|%llu|%llu|1|0:2:2|00||", r->token, want, want - 2);
            }
        }
        sendto(r->fd, reply, (size_t)m, 0, (struct sockaddr *)&from, sz);
    }
    return NULL;
}

static void test_pilot_early_adaptive_linux(void) {
    fake_relay_early r;
    memset(&r, 0, sizeof(r));
    strcpy(r.token, "abcdef0123456789abcdef0123456789");
    r.fd = socket(AF_INET, SOCK_DGRAM, 0);
    assert(r.fd >= 0);
    struct sockaddr_in a;
    memset(&a, 0, sizeof(a));
    a.sin_family = AF_INET;
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    assert(!bind(r.fd, (struct sockaddr *)&a, sizeof(a)));
    socklen_t sz = sizeof(a);
    assert(!getsockname(r.fd, (struct sockaddr *)&a, &sz));
    r.port = ntohs(a.sin_port);
    struct timeval tv = {0, 20000};
    setsockopt(r.fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
    pthread_t th;
    assert(!pthread_create(&th, NULL, relay_early_thread, &r));

    reset_session();
    blob_proposal[0] = 0;
    assert(x4gate_wire(3, 2) == 1);
    assert(adapt_configure(4) == 1);
    assert(lx_pearly_configure(1) == 1);
    /* Arm pilot + stock before boot so pearly_ready() is true when plan 0:2:2 arrives! */
    lx_pilot_armed = 1;
    lx_pilot_source = LX_PILOT_SOURCE_WIRE;
    lx_pilot_slot_count = 2u;
    lx_pilot_delay = 3u;
    lx_pilot_start = 10u;
    lx_pilot_stop = 200u;
    lx_pilot_suppress = 1u;
    lx_pstk_armed = 1;
    lx_pstk_slot_mask = 3u;
    lx_pstk_first_apply = 13u;
    lx_pilot_pins_checked = 1;
    lx_pilot_installed = 1;
    memcpy(&lx_pilot_request_orig, LX(LX_REQUEST_VA), 8);
    lx_pilot_request_patched = lx_pilot_request_orig;
    assert(boot_gate(1, (unsigned)r.port, r.token, 5000, DIGEST0, 0) == 0);
    call_frame(0);
    assert(load_requested());
    memset(fake_table + LX_VBI_LOADING, 1, 1);
    call_frame(1);
    memset(fake_table + LX_VBI_LOADING, 0, 1);

    for (unsigned step = 0; step < 6 && stats.active; step++) {
        if (stats.issued) {
            char hash[65];
            snprintf(hash, sizeof(hash), "%064llx", (unsigned long long)stats.issued);
            assert(x4gate_report(stats.issued, hash));
        }
        call_frame(0);
    }
    if (stats.active || stats.reason != 1 || stats.restored != 1) {
        printf("early FAIL: active=%u reason=%u restored=%u completed=%llu adapt_why=%s pstk_why=%s\n",
               stats.active, stats.reason, stats.restored, (unsigned long long)stats.completed, adapt_why,
               lx_pstk_arm_why);
    }
    assert(!stats.active && stats.reason == 1 && stats.restored == 1);
    /* Verify NGEARLY|5 and NGDELAY|5 were sent and plan pilot==lag==2 was adopted! */
    assert(r.early_seen >= 1 && r.delay_seen >= 1);
    assert(adapt_epoch == 1 && lx_pilot_delay == 2u);

    /* Also test same-step muxed 0x4d 0x01 / 0x53 staging + FNV-1a ledger verification. */
    lx_pstk_armed = 1;
    lx_pstk_slot_mask = 3u;
    wire_adaptive = 1;
    wire_clients = 2;
    adapt_source_set = 1;
    adapt_source = 10u;
    lx_pilot_delay = 2u;
    lx_pearly_note(10u);
    uint32_t expected_ledger = 0;
    assert(lx_pearly_ledger_at(10u, &expected_ledger) == 1);

    lx_pstk_record rec = {0};
    rec.flags = LX_PSTK_FLAG_ACTIVE;
    rec.capture16 = 10u;
    rec.has_ledger = 1;
    rec.ledger = expected_ledger;
    unsigned char raw[LX_PSTK_BYTES_MAX], mux[256];
    unsigned rlen = lx_pstk_encode(&rec, raw);
    mux[0] = 0x4du;
    mux[1] = 1u;
    mux[2] = 0x53u;
    mux[3] = (unsigned char)rlen;
    memcpy(mux + 4u, raw, rlen);
    lx_pilot_hex(mux, 4u + rlen, blob_inputs[0]);
    blob_inputs[1][0] = 0;
    const char *why = "-";
    assert(lx_pearly_stage(12u, &why) == 1 && lx_pearly_staged == 1 && lx_pearly_checked == 1 &&
           lx_pearly_same_step == 1);

    /* Wrong ledger fails closed with early_ledger! */
    rec.ledger ^= 1u;
    rlen = lx_pstk_encode(&rec, raw);
    mux[3] = (unsigned char)rlen;
    memcpy(mux + 4u, raw, rlen);
    lx_pilot_hex(mux, 4u + rlen, blob_inputs[0]);
    assert(lx_pearly_stage(12u, &why) == 0 && !strcmp(why, "early_ledger"));

    r.quit = 1;
    pthread_join(th, NULL);
    close(r.fd);
    lx_pilot_installed = 0;
    lx_pilot_armed = 0;
    lx_pstk_armed = 0;
    lx_pilot_early = 0;
    lx_pilot_pins_checked = 0;
    wire_adaptive = 0;
    printf("pilot_early (ADAPT_WITH_PILOT NGEARLY|5 + NGDELAY|5 + ledger) PASS\n");
}

/* ---- Real ELF64 611726 pin, patch, ownership & restore verification for Slice 2D-3 ---- */
static void test_pilot_play_elf(void) {
    lx_pslot_pins_checked = 0;
    lx_pilot_pins_checked = 0;
    lx_pstk_pins_checked = 0;
    lx_pres_pins_checked = 0;
    lx_pres_sound_pins_checked = 0;
    lx_pfire_pins_checked = 0;
    lx_paim_pins_checked = 0;
    if (lx_pres_page) {
        munmap(lx_pres_page, GATE_PAGE);
        lx_pres_page = NULL;
    }

    assert(lx_pstk_pins() == 1);
    assert(lx_pres_pins() == 1);
    assert(lx_pres_sound_pins() == 1);
    assert(lx_pfire_pins() == 1);
    assert(lx_paim_pins() == 1);

    /* Save original bytes across all Slice 2D-3B/C patch targets. */
    unsigned char orig_ui[8], orig_snd[8], orig_refill[8], orig_pick[8];
    unsigned char orig_aim_vt[LX_PAIM_ENTRIES][8];
    memcpy(orig_ui, LX(LX_PRES_UI_ENTRY_VA), 8);
    memcpy(orig_snd, LX(LX_PRES_SOUND_ENTRY_VA), 8);
    memcpy(orig_refill, LX(LX_PRES_REFILL_WORD_VA), 8);
    memcpy(orig_pick, LX(LX_PRES_PICK_WORD_VA), 8);
    for (unsigned i = 0; i < LX_PAIM_ENTRIES; i++) {
        memcpy(orig_aim_vt[i], LX(LX_PFIRE_MINDLESS_VTABLE) + lx_paim_table[i].slot * 8u, 8);
    }

    /* Install & restore presentation hooks (UI + Sound + Camera refill + Camera pick). */
    lx_pres_sound = 1;
    assert(lx_pres_install() == 1 && lx_pres_owned() == 1);
    assert(lx_pres_ui_installed == 1 && lx_pres_sound_installed == 1 && lx_pres_refill_installed == 1 &&
           lx_pres_pick_installed == 1);
    lx_pres_restore();
    assert(lx_pres_restored == 1 && !lx_pres_ui_installed && !lx_pres_sound_installed && !lx_pres_refill_installed &&
           !lx_pres_pick_installed);
    assert(!memcmp(orig_ui, LX(LX_PRES_UI_ENTRY_VA), 8));
    assert(!memcmp(orig_snd, LX(LX_PRES_SOUND_ENTRY_VA), 8));
    assert(!memcmp(orig_refill, LX(LX_PRES_REFILL_WORD_VA), 8));
    assert(!memcmp(orig_pick, LX(LX_PRES_PICK_WORD_VA), 8));
    lx_pres_sound = 0;

    /* Install & restore MindlessShootController vtable aim hooks (5 slots). */
    assert(lx_paim_install() == 1 && lx_paim_owned() == 1 && lx_paim_any_installed() == 1);
    lx_paim_restore();
    assert(!lx_paim_any_installed() && lx_paim_owned() == 1);
    for (unsigned i = 0; i < LX_PAIM_ENTRIES; i++) {
        assert(!memcmp(orig_aim_vt[i], LX(LX_PFIRE_MINDLESS_VTABLE) + lx_paim_table[i].slot * 8u, 8));
    }

    printf("pilot play (stock + present + fire + aim) real ELF64 611726 pins & patches PASS\n");
}

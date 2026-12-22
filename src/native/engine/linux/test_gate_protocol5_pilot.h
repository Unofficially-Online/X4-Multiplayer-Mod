/* White-box tests for Slice 2D-1 (Protocol 5 adaptive wire, dynamic tick rate, bulk lane,
 * multi-player slots) and Slice 2D-2 (human ship flight controls & SysV Steering hook).
 * Included by test_gate_linux.c only. */

typedef struct {
    int fd, port;
    volatile int quit;
    char token[33];
    unsigned packets, pongs, bl_chunks;
    int bl_on_sent;
    char proposals[16][GATE_BLOB_HEX_MAX + 1];
    int has_proposal[16];
} fake_relay_p5;

static void *relay_p5_thread(void *arg) {
    fake_relay_p5 *r = arg;
    char buf[2048];
    int ping_sent = 0;
    while (!r->quit) {
        struct sockaddr_in from;
        socklen_t sz = sizeof(from);
        ssize_t n = recvfrom(r->fd, buf, sizeof(buf) - 1, 0, (struct sockaddr *)&from, &sz);
        if (n <= 0) {
            continue;
        }
        buf[n] = 0;
        if (!strncmp(buf, "NGPONG|5|", 9)) {
            ++r->pongs;
            continue;
        }
        if (!strncmp(buf, "NGBLHI|1|", 9)) {
            char on[96];
            int m = snprintf(on, sizeof(on), "NGBLON|1|%s|1", r->token);
            sendto(r->fd, on, (size_t)m, 0, (struct sockaddr *)&from, sz);
            r->bl_on_sent = 1;
            continue;
        }
        if (!strncmp(buf, "NGBL|1|", 7)) {
            /* NGBL|1|<token>|<slot>|<id>|<len>|<idx>|<hex> -> acknowledge with NGBLOK */
            char tok[64], id[40];
            unsigned slot = 0;
            if (sscanf(buf, "NGBL|1|%32[0-9a-f]|%u|%32[0-9a-f]|", tok, &slot, id) == 3) {
                ++r->bl_chunks;
                char ok[128];
                int m = snprintf(ok, sizeof(ok), "NGBLOK|1|%s|%u|%s", r->token, slot, id);
                sendto(r->fd, ok, (size_t)m, 0, (struct sockaddr *)&from, sz);
            }
            continue;
        }
        if (!strncmp(buf, "NGLOAD|1|", 9)) {
            continue;
        }
        if (strncmp(buf, "NGSTATE|5|", 10)) {
            continue;
        }
        /* NGSTATE|5|<token>|<slot>|<tick>|<game>|<real>|<digest>|<clients>|<epoch>|<blob> */
        char tok[64], dig[80], blob[GATE_BLOB_HEX_MAX + 1];
        unsigned slot = 0, clients = 0, epoch = 0;
        unsigned long long tick = 0, game = 0, real = 0;
        blob[0] = 0;
        int matched = sscanf(buf, "NGSTATE|5|%32[0-9a-f]|%u|%llu|%16llx|%16llx|%64[0-9a-f]|%u|%u|%480s", tok,
                             &slot, &tick, &game, &real, dig, &clients, &epoch, blob);
        if (matched < 8) {
            continue;
        }
        assert(!strcmp(tok, r->token) && slot == 1 && clients == 2);
        ++r->packets;
        if (tick < 16) {
            strcpy(r->proposals[tick], matched >= 9 ? blob : "");
            r->has_proposal[tick] = 1;
        }
        if (!ping_sent) {
            char ping[96];
            int m = snprintf(ping, sizeof(ping), "NGPING|5|%s|1|42", r->token);
            sendto(r->fd, ping, (size_t)m, 0, (struct sockaddr *)&from, sz);
            ping_sent = 1;
        }
        char reply[1024];
        int m = 0;
        if (tick >= 8) {
            m = snprintf(reply, sizeof(reply), "NGSTOP|5|%s|1|%llu", r->token, tick);
            sendto(r->fd, reply, (size_t)m, 0, (struct sockaddr *)&from, sz);
            continue;
        }
        /* Schedule:
         *   epoch 1: start=0, lag=2, pilot=3 (initial plan), rate entry ~1.5.30 (60Hz -> 30Hz at tick 5)
         *   epoch 2: start=4, lag=3, pilot=3 (announced on tick 3 permit while completed=2)
         * Permit mapping for want = tick + 1:
         *   T=1: gap (c=0 applies at 0+2=2)
         *   T=2: source=0 (epoch 1, ~1.5.30)
         *   T=3: source=1 (epoch 2: 4:3:3, ~1.5.30)
         *   T=4: source=2 (epoch 2, ~1.5.30)
         *   T=5: source=3 (epoch 2, ~1.5.30) -> trate_step(5) switches to 30 Hz!
         *   T=6: gap (c=4 has lag=3 so applies at 7)
         *   T=7: source=4 (epoch 2, ~1.5.30)
         *   T=8: source=5 (epoch 2, ~1.5.30) */
        unsigned long long want = tick + 1;
        unsigned ep = want >= 3 ? 2u : 1u;
        const char *ent = ep == 2u ? "4:3:4" : "0:2:4";
        if (want == 1 || want == 6) {
            m = snprintf(reply, sizeof(reply), "NGGO|5|%s|1|%llu|-|%u|%s|00~1.5.30||", r->token, want, ep, ent);
        } else {
            unsigned long long src = want <= 5 ? want - 2 : want - 3;
            const char *own = (src < 16 && r->has_proposal[src]) ? r->proposals[src] : "";
            m = snprintf(reply, sizeof(reply), "NGGO|5|%s|1|%llu|%llu|%u|%s|00~1.5.30|%s|aa55", r->token, want,
                         src, ep, ent, own);
        }
        sendto(r->fd, reply, (size_t)m, 0, (struct sockaddr *)&from, sz);
    }
    return NULL;
}

static void test_adaptive_protocol5_linux(void) {
    fake_relay_p5 r;
    memset(&r, 0, sizeof(r));
    strcpy(r.token, "0123456789abcdef0123456789abcdef");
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
    assert(!pthread_create(&th, NULL, relay_p5_thread, &r));

    reset_session();
    assert(x4gate_wire(3, 2) == 1);
    assert(adapt_configure(4) == 1);
    assert(trate_configure(20, 60, 0) == 1);
    trate_write_dt = trate_dt_write;
    first_wait_ms = 60000;
    assert(boot_gate(1, (unsigned)r.port, r.token, 5000, DIGEST0, 0) == 0);
    assert(installed && dt_state() == DT_FIXED && dt_own && fabs(*dt_own - 1.0 / 60.0) < 1e-12);
    call_frame(0);
    assert(load_requested());
    memset(fake_table + LX_VBI_LOADING, 1, 1);
    call_frame(1);
    memset(fake_table + LX_VBI_LOADING, 0, 1);

    int bl_put_done = 0, bl_ok_seen = 0;
    unsigned char bl_id[BLANE_ID] = {0};
    for (uint64_t step = 0; step < 12 && stats.active; step++) {
        if (stats.issued) {
            char hash[65];
            snprintf(hash, sizeof(hash), "%064llx", (unsigned long long)stats.issued);
            assert(x4gate_report(stats.issued, hash));
            snprintf(blob_proposal, sizeof(blob_proposal), "%04x", (unsigned)(0x1000u + stats.issued));
        }
        blane_pump(GetTickCount64());
        if (blane_armed() && !bl_put_done) {
            static const unsigned char payload[24] = "x4mp-linux-bulk-lane-p5";
            assert(blane_put(payload, sizeof(payload), bl_id) == 1);
            blane_pump(GetTickCount64());
            bl_put_done = 1;
        }
        if (bl_put_done && blane_ok(bl_id)) {
            bl_ok_seen = 1;
        }
        call_frame(0);
        if (stats.active && stats.issued == 5) {
            assert(gate_tick_hz == 30 && trate_switches == 1 && fabs(*dt_own - 1.0 / 30.0) < 1e-12);
        }
    }
    if (bl_put_done && blane_ok(bl_id)) {
        bl_ok_seen = 1;
    }
    if (stats.active || stats.reason != 1 || stats.restored != 1 || dt_state() != DT_ORIGINAL) {
        printf("p5 FAIL: active=%u reason=%u restored=%u completed=%llu dt_state=%d adapt_why=%s trate_why=%s\n",
               stats.active, stats.reason, stats.restored, (unsigned long long)stats.completed, dt_state(),
               adapt_why, trate_why);
    }
    assert(!stats.active && stats.reason == 1 && stats.restored == 1 && dt_state() == DT_ORIGINAL);
    assert(stats.completed == 8 && stats.max_dt_error < 1e-9);
    assert(gate_tick_hz == 30 && trate_switches == 1 && trate_epoch == 1);
    assert(adapt_epoch == 2 && adapt_pings >= 1 && adapt_gaps == 2 && r.pongs >= 1);
    assert(r.bl_on_sent == 1 && bl_put_done == 1 && bl_ok_seen == 1 && r.bl_chunks >= 1);

    r.quit = 1;
    pthread_join(th, NULL);
    close(r.fd);
    /* Restore 60 Hz default for subsequent tests. */
    trate_reset();
    gate_tick_configure(60, 0, 0);
    wire_adaptive = 0;
    first_wait_ms = 0;
    printf("protocol 5 adaptive + dynamic tick rate (60->30Hz) + bulk lane PASS\n");
}

static unsigned char *pslot_test_seen_player[4];
static void *pslot_test_seen_ctrl[4];
static unsigned pslot_test_calls;
static void pslot_test_update_cb(void *controller, double time) {
    (void)time;
    unsigned char **pslot = lx_universe_player_slot();
    if (pslot_test_calls < 4) {
        pslot_test_seen_ctrl[pslot_test_calls] = controller;
        pslot_test_seen_player[pslot_test_calls] = pslot ? *pslot : NULL;
    }
    /* Mutate first byte of player bank to verify per-slot isolation. */
    LX(LX_PC_BANK_VA)[0] = (unsigned char)(LX(LX_PC_BANK_VA)[0] + 1u);
    ++pslot_test_calls;
}

static void test_pilot_slots_linux(void) {
    static unsigned char fake_universe[0x500];
    static unsigned char fake_p1[0x6b00];
    static unsigned char fake_p2[0x6b00];
    memset(fake_universe, 0, sizeof(fake_universe));
    memset(fake_p1, 0, sizeof(fake_p1));
    memset(fake_p2, 0, sizeof(fake_p2));
    void *uptr = fake_universe;
    memcpy(LX(LX_UNIVERSE_VA), &uptr, 8);
    unsigned char *p1 = fake_p1, *p2 = fake_p2;
    memcpy(fake_universe + LX_PLAYER_SINGLETON, &p1, 8);

    /* Seed distinct bank bytes for slot 1 and slot 2. */
    LX(LX_PC_BANK_VA)[0] = 0x11;
    LX(LX_PC_TRIGGERS_VA)[0] = 0x22;
    memset(&lx_pslots, 0, sizeof(lx_pslots));
    lx_pslots[2].player = p2;
    lx_pslots[2].controller = (unsigned char *)0x2222;
    lx_pslots[2].seated = 1;
    lx_pslots[2].store.length =
            lx_vpl_gather(LX_PSLOT_CLASSES, p2, lx_pslots[2].store.data, sizeof(lx_pslots[2].store.data));
    assert(lx_pslots[2].store.length > 0x278u);
    lx_pslots[2].store.data[0] = 0x55; /* slot 2's bank[0] */
    lx_pslots[2].store.valid = 1;

    assert(lx_pslot_enter(2) == 1);
    assert(*lx_universe_player_slot() == p2);
    assert(LX(LX_PC_BANK_VA)[0] == 0x55);
    LX(LX_PC_BANK_VA)[0] = 0x77; /* simulate slot 2 mutation */
    assert(lx_pslot_leave() == 1);
    assert(*lx_universe_player_slot() == p1);
    assert(LX(LX_PC_BANK_VA)[0] == 0x11); /* slot 1 restored untouched */

    /* Re-entering slot 2 sees slot 2's persisted 0x77! */
    assert(lx_pslot_enter(2) == 1);
    assert(LX(LX_PC_BANK_VA)[0] == 0x77);
    assert(lx_pslot_leave() == 1);

    /* Hook dispatches slot 1 then slot 2 in separate scopes. */
    lx_pslot_update_override = pslot_test_update_cb;
    lx_pslot_armed = 1;
    stats.active = 1;
    pslot_test_calls = 0;
    lx_pslot_update_hook((void *)0x1111, 1.0);
    assert(pslot_test_calls == 2);
    assert(pslot_test_seen_ctrl[0] == (void *)0x1111 && pslot_test_seen_player[0] == p1);
    assert(pslot_test_seen_ctrl[1] == (void *)0x2222 && pslot_test_seen_player[1] == p2);
    assert(LX(LX_PC_BANK_VA)[0] == 0x12); /* slot 1 incremented 0x11->0x12 */
    assert(lx_pslot_enter(2) == 1 && LX(LX_PC_BANK_VA)[0] == 0x78 && lx_pslot_leave() == 1);

    lx_pslot_armed = 0;
    lx_pslot_update_override = NULL;
    stats.active = 0;
    memset(&lx_pslots, 0, sizeof(lx_pslots));
    void *nullp = NULL;
    memcpy(LX(LX_UNIVERSE_VA), &nullp, 8);
    printf("pilot slots + virtual player scope isolation PASS\n");
}

static void test_pilot_inputs_linux(void) {
    /* 1. 28-byte wire codec parity and validation (bit-for-bit Windows pilot_inputs/record.h). */
    lx_pilot_record in = {
            .mode = LX_PILOT_MODE_ASSIST | LX_PILOT_MODE_BOOST,
            .buttons = 0x5u,
            .capture16 = 0x1234u,
            .q = {lx_pilot_quantize(-0.5f), lx_pilot_quantize(0.25f), lx_pilot_quantize(0.8f),
                  lx_pilot_quantize(0.5f), lx_pilot_quantize(-0.25f), lx_pilot_quantize(0.75f),
                  lx_pilot_quantize(0.9f)},
            .target = 0x0123456789abcdefULL,
    };
    unsigned char raw[LX_PILOT_RECORD_BYTES];
    lx_pilot_encode(&in, raw);
    assert(raw[0] == LX_PILOT_RECORD_VERSION && raw[1] == in.mode && raw[18] == 0x5u);
    lx_pilot_record out;
    assert(lx_pilot_decode(raw, &out) == 1);
    assert(out.mode == in.mode && out.buttons == in.buttons && out.capture16 == in.capture16 &&
           out.target == in.target && !memcmp(out.q, in.q, sizeof(in.q)));
    raw[0] = 2u;
    assert(lx_pilot_decode(raw, &out) == 0); /* wrong wire version refused */

    /* 2. Target conversion against flight limits. */
    float lim[8] = {100.0f, 0.0f, -50.0f, 20.0f, 30.0f, 3.0f, 2.0f, 4.0f};
    assert(lx_pilot_limits_valid(lim) == 1);
    int forced = 0;
    assert(fabsf(lx_pilot_target(&in, lim, 0u, 0u, NULL) - (lx_pilot_axis(in.q[3]) * 2.0f)) < 1e-5f);
    assert(fabsf(lx_pilot_target(&in, lim, 0u, 1u, NULL) - (lx_pilot_axis(in.q[4]) * 3.0f)) < 1e-5f);
    assert(fabsf(lx_pilot_target(&in, lim, 0u, 2u, NULL) - (lx_pilot_axis(in.q[5]) * 4.0f)) < 1e-5f);
    assert(fabsf(lx_pilot_target(&in, lim, 1u, 0u, NULL) - (lx_pilot_axis(in.q[0]) * 20.0f)) < 1e-5f);
    assert(fabsf(lx_pilot_target(&in, lim, 1u, 1u, NULL) - (lx_pilot_axis(in.q[1]) * 30.0f)) < 1e-5f);
    assert(fabsf(lx_pilot_target(&in, lim, 1u, 2u, &forced) - 100.0f) < 1e-5f && forced == 1);

    /* 3. Synthetic SysV ABI Steering velocity request trampoline install / intercept / restore. */
    unsigned char *req_addr = LX(LX_REQUEST_VA);
    unsigned char saved_req[32];
    memcpy(saved_req, req_addr, sizeof(saved_req));
    unsigned char *page = (unsigned char *)((uintptr_t)req_addr & ~(uintptr_t)(GATE_PAGE - 1));
    assert(!mprotect(page, GATE_PAGE, PROT_READ | PROT_WRITE));
    /* Exact 6-byte ELF64 611726 prologue: 41 54 48 63 f6 55 (push r12; movsxd rsi, esi; push rbp)
     * followed by: 5d 41 5c f2 0f 11 07 89 77 08 c3 (pop rbp; pop r12; movsd [rdi], xmm0; mov [rdi+8], esi; ret) */
    static const unsigned char synth_req[17] = {
            0x41, 0x54, 0x48, 0x63, 0xf6, 0x55,
            0x5d, 0x41, 0x5c,
            0xf2, 0x0f, 0x11, 0x07,
            0x89, 0x77, 0x08,
            0xc3,
    };
    memcpy(req_addr, synth_req, sizeof(synth_req));
    assert(!mprotect(page, GATE_PAGE, PROT_READ | PROT_EXEC));

    lx_pilot_pins_checked = 1; /* synthetic bytes verified above */
    lx_pilot_armed = 1;
    stats.active = 1;
    assert(lx_pilot_install() == 1 && lx_pilot_installed == 1 && lx_pilot_owned() == 1);
    struct {
        double val;
        int axis;
        int pad;
    } fake_vel = {0.0, -1, 0};
    lx_request_fn call_req = (lx_request_fn)(void *)req_addr;
    call_req(&fake_vel, 2, 12.5, 0.01);
    assert(fabs(fake_vel.val - 12.5) < 1e-9 && fake_vel.axis == 2); /* pass-through when live==0 */

    /* Restore exact bytes and verify. */
    lx_pilot_restore();
    assert(!lx_pilot_installed && lx_pilot_restored == 1);
    assert(!memcmp(req_addr, synth_req, sizeof(synth_req)));
    assert(!mprotect(page, GATE_PAGE, PROT_READ | PROT_WRITE));
    memcpy(req_addr, saved_req, sizeof(saved_req));
    lx_pilot_armed = 0;
    stats.active = 0;
    lx_pilot_pins_checked = 0;
    if (lx_pilot_page) {
        munmap(lx_pilot_page, GATE_PAGE);
        lx_pilot_page = NULL;
    }
    printf("pilot inputs 28B codec + SysV velocity request trampoline PASS\n");
}

static void test_pilot_slots_and_inputs_elf(void) {
    lx_pslot_pins_checked = 0;
    lx_pilot_pins_checked = 0;
    if (lx_pslot_page) {
        munmap(lx_pslot_page, GATE_PAGE);
        lx_pslot_page = NULL;
    }
    if (lx_pilot_page) {
        munmap(lx_pilot_page, GATE_PAGE);
        lx_pilot_page = NULL;
    }
    assert(lx_pslot_pins() == 1);
    assert(lx_pilot_pins() == 1);

    unsigned char orig_upd[16], orig_req[16];
    memcpy(orig_upd, LX(LX_PC_UPDATE_WINDOW_VA), 16);
    memcpy(orig_req, LX(LX_REQUEST_VA), 16);

    assert(lx_pslot_update_install() == 1 && lx_pslot_installed == 1 && lx_pslot_owned() == 1);
    lx_pslot_restore();
    assert(!lx_pslot_installed && lx_pslot_restored == 1 && !memcmp(orig_upd, LX(LX_PC_UPDATE_WINDOW_VA), 16));

    lx_pilot_armed = 1;
    stats.active = 1;
    assert(lx_pilot_install() == 1 && lx_pilot_installed == 1 && lx_pilot_owned() == 1);
    lx_pilot_restore();
    assert(!lx_pilot_installed && lx_pilot_restored == 1 && !memcmp(orig_req, LX(LX_REQUEST_VA), 16));
    lx_pilot_armed = 0;
    stats.active = 0;
    printf("pilot slots + pilot inputs real ELF64 pins & patches PASS\n");
}

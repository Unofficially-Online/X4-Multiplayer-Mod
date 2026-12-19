/* determinism/random/frame_word.h: the guard keys the word slot 7 and later see; a made-up per-PC draw inside the UI
 * slot moves that word only with the guard off; the diagnostic's digests name the boundary where two PCs differ. */

static uint64_t test_fw_tls;
static uint64_t *test_fw_word(void) {
    return &test_fw_tls;
}
static void test_fw_reset(int mode) {
    memset(&fw, 0, sizeof(fw));
    fw_word = test_fw_word;
    assert(fw_arm(mode));
}
/* One step on one 'PC': the pathing kick's seed, slots 0..5 (pre draws), the UI move (ui draws), then what slot 11
 * reads. Returns the word slot 7 and later start from. */
static uint64_t test_fw_step(uint64_t tick, unsigned pre, unsigned ui) {
    fw_step_word();
    test_fw_tls = lockstep_seed(0x4e41544956454741ULL, tick, 0, 0, 0, 0);
    fw_step_seeded(tick);
    for (unsigned i = 0; i < pre; i++) {
        test_fw_tls = fw_step(test_fw_tls);
    }
    const int entered = fw_ui_enter();
    assert(entered);
    for (unsigned i = 0; i < ui; i++) { /* X4's UI on this PC: a menu open here only */
        test_fw_tls = fw_step(test_fw_tls);
    }
    fw_ui_leave(entered);
    return test_fw_tls;
}

static void test_frame_word(void) {
    /* the word's value at a boundary is a pure function of (step, slot) */
    assert(fw_key(1800, FW_UI_KEY) == lockstep_seed(FW_DOMAIN, 1800, FW_UI_KEY, 0, 0, 0));
    assert(fw_key(1800, FW_UI_KEY) == fw_key(1800, FW_UI_KEY));
    assert(fw_key(1800, FW_UI_KEY) != fw_key(1801, FW_UI_KEY) && fw_key(1800, 7) != fw_key(1800, 11));

    /* guard on: PC A draws nothing in its UI, PC B 37 (its map open); slot 7+ sees the same keyed word on both */
    test_fw_reset(FW_GUARD);
    uint64_t a = test_fw_step(1800, 5, 0), a_digest_in = fw.digest[FW_UI_IN], a_digest_out = fw.digest[FW_UI_OUT];
    uint64_t a_next = test_fw_step(1801, 5, 0), a_end = fw.digest[FW_END];
    test_fw_reset(FW_GUARD);
    uint64_t b = test_fw_step(1800, 5, 37), b_digest_in = fw.digest[FW_UI_IN], b_digest_out = fw.digest[FW_UI_OUT];
    uint64_t b_next = test_fw_step(1801, 5, 37), b_end = fw.digest[FW_END];
    assert(a == b && a == fw_key(1800, FW_UI_KEY) && a_next == b_next && a_next == fw_key(1801, FW_UI_KEY));
    /* the diagnostic: equal up to the UI, the UI's arrival differs (the per-PC writer), the step's end agrees */
    assert(a_digest_in == b_digest_in && a_digest_out != b_digest_out && a_end == b_end);
    assert(fw.reseeds == 2 && fw.ui_moves == 2 && fw.draws[FW_UI] == 74 && fw.draws[FW_PRE] == 10 &&
           fw.top[FW_UI] == 37 && fw.lost[FW_UI] == 0 && fw.steps == 2);
    char row[512];
    assert(fw_status(row, sizeof(row)) && strstr(row, "mode=guard steps=2 d_seed="));
    assert(fw_draws_status(row, sizeof(row)) && strstr(row, "ui_moves=2 pre=10 ui=74 post=0 "));

    /* guard off ('observe'): the same made-up draw moves the word every later slot sees */
    test_fw_reset(FW_OBSERVE);
    a = test_fw_step(1800, 5, 0);
    test_fw_reset(FW_OBSERVE);
    b = test_fw_step(1800, 5, 37);
    assert(a != b && fw.reseeds == 0);
    test_fw_step(1801, 5, 37); /* slot 11 draws 0 here: the end word is the UI's word */
    assert(fw.draws[FW_POST] == 0 && fw.last[FW_END] == b);

    /* the camera refill is held under the guard only */
    test_fw_reset(FW_GUARD);
    test_fw_step(1800, 0, 0);
    uint64_t before = test_fw_tls, word = 0, *rng = fw_hold(&word);
    assert(rng == &test_fw_tls && word == before);
    test_fw_tls = fw_step(fw_step(test_fw_tls));
    fw_back(rng, word);
    assert(test_fw_tls == before && fw.held == 1 && fw.refill_moved == 1);
    test_fw_reset(FW_OBSERVE);
    test_fw_step(1800, 0, 0);
    assert(!fw_hold(&word));

    /* a nested UI move is not a boundary; a second UI move in one step neither; unarmed: nothing at all */
    test_fw_reset(FW_GUARD);
    test_fw_tls = 1;
    fw_step_seeded(1800);
    int outer = fw_ui_enter(), inner = fw_ui_enter();
    assert(outer && !inner && fw.nested == 1);
    fw_ui_leave(inner);
    assert(test_fw_tls == 1);
    fw_ui_leave(outer);
    assert(test_fw_tls == fw_key(1800, FW_UI_KEY) && fw.depth == 0);
    assert(!fw_ui_enter() && fw.unseeded == 1);
    fw_ui_leave(0);
    memset(&fw, 0, sizeof(fw));
    test_fw_tls = 5;
    fw_step_seeded(1800);
    assert(!fw_ui_enter() && !fw_hold(&word) && test_fw_tls == 5 && fw.steps == 0);
    fw_ui_leave(0);
    assert(!fw_arm(2) && !fw_active());
    fw_word = fw_tls_word;
}

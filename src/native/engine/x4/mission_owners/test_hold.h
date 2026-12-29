/* Missions per player, test part: behind a load a part waits until its player sits (x4/mission_owners/hold.h). */

enum { TMO_HOLD_TIME_BEFORE_RNG = 0x18 }; /* the game time's place before the thread's RNG word (hold.h, hold_apply.rs) */
/* X4's Schedule and a due check, as the hold behind a load calls them. */
static struct {
    unsigned calls, kind, ran;
    void *scheduler, *cue;
    double time;
} tmo_hold;
static void tmo_hold_schedule(void *scheduler, double time, unsigned kind, void *cue) {
    ++tmo_hold.calls;
    tmo_hold.scheduler = scheduler;
    tmo_hold.time = time;
    tmo_hold.kind = kind;
    tmo_hold.cue = cue;
}
static uintptr_t tmo_hold_check(void *cue, void *a, void *b, void *c) {
    (void)cue;
    (void)a;
    (void)b;
    (void)c;
    ++tmo_hold.ran;
    return 0;
}
/* What the test puts in X4's place, and what stood there. */
static struct {
    _Alignas(16) unsigned char cues[5][0x200];
    unsigned char made[64], heap[64];
    unsigned char *at, *global, *time_at;
    unsigned char code_was[12], global_was[8], time_was[8];
    unsigned char *player_was[2];
    unsigned length_was[2];
    uint64_t issued_was;
    LONG64 timed_was;
    DWORD protect;
} tmo_hw;
/* X4's Schedule jumps to the stand-in; the scheduler and the time of the simulation are the test's. */
static void tmo_hold_plant(double now) {
    unsigned char code[12] = {0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0};
    void (*const to)(void *, double, unsigned, void *) = tmo_hold_schedule;
    const void *scheduler = tmo_hw.heap;
    tmo_hw.at = X4P(X4_RVA_MD_SCHEDULER_SCHEDULE);
    tmo_hw.global = X4P(X4_RVA_MD_SCHEDULER_INSTANCE);
    tmo_hw.time_at = (unsigned char *)interrupt_rng() - TMO_HOLD_TIME_BEFORE_RNG;
    for (unsigned k = 0; k < 2; ++k) {
        tmo_hw.player_was[k] = pslots[k + 2].player;
        tmo_hw.length_was[k] = pslots[k + 2].length;
    }
    tmo_hw.issued_was = stats.issued;
    tmo_hw.timed_was = md_timed_calls[0];
    memcpy(code + 2, &to, 8);
    memcpy(tmo_hw.code_was, tmo_hw.at, sizeof(code));
    memcpy(tmo_hw.global_was, tmo_hw.global, 8);
    memcpy(tmo_hw.time_was, tmo_hw.time_at, 8);
    assert(VirtualProtect(tmo_hw.at, sizeof(code), PAGE_EXECUTE_READWRITE, &tmo_hw.protect));
    memcpy(tmo_hw.at, code, sizeof(code)); /* mov rax, tmo_hold_schedule; jmp rax */
    FlushInstructionCache(GetCurrentProcess(), tmo_hw.at, sizeof(code));
    memcpy(tmo_hw.global, &scheduler, 8);
    memcpy(tmo_hw.time_at, &now, 8);
}
static void tmo_hold_undo(void) {
    DWORD ignored = 0;
    memcpy(tmo_hw.at, tmo_hw.code_was, sizeof(tmo_hw.code_was));
    assert(VirtualProtect(tmo_hw.at, sizeof(tmo_hw.code_was), tmo_hw.protect, &ignored));
    memcpy(tmo_hw.global, tmo_hw.global_was, 8);
    memcpy(tmo_hw.time_at, tmo_hw.time_was, 8);
    for (unsigned k = 0; k < 2; ++k) {
        pslots[k + 2].player = tmo_hw.player_was[k];
        pslots[k + 2].length = tmo_hw.length_was[k];
    }
    stats.issued = tmo_hw.issued_was;
    InterlockedExchange64(&md_timed_calls[0], tmo_hw.timed_was);
}
/* The save's owners are claimed in the first step: every part waits there, then only that of a player who does not
 * sit. m[0] is the script, m[1] to m[3] the parts of players 1 to 3, m[4] a cue below player 2's. */
static void tmo_hold_waits(unsigned char *const *m, double now) {
    stats.issued = 20;
    assert(!mpp_hold_back(1, m[2]) && !tmo_hold.calls); /* no hold set: as X4 has it */
    mpp_hold_until = 48;
    stats.issued = 1;
    assert(mpp_hold_back(2, m[1]) && mpp_hold_back(1, m[0]) && mpp_held_first == 2 && !mpp_held);
    assert(tmo_hold.calls == 2 && tmo_hold.scheduler == tmo_hw.heap && tmo_hold.kind == 1);
    assert(tmo_hold.cue == m[0] && tmo_hold.time == now + MPP_HOLD_NEXT);
    stats.issued = 2; /* player 2 does not sit yet, player 3 does */
    assert(mpp_hold_back(2, m[2]) && tmo_hold.kind == 2 && tmo_hold.cue == m[2] && mpp_hold_back(1, m[4]));
    assert(!mpp_hold_due(m[1]) && !mpp_hold_due(m[3]) && !mpp_hold_due(m[0]));
    assert(mpp_held == 2 && tmo_hold.calls == 4);
    /* the two doors: the scheduler's timed check and its delayed actions; a check of an event never waits */
    md_timed_run((uintptr_t)(X4P(0x1122090)), tmo_hold_check, NULL, m[2]);
    assert(!tmo_hold.ran && tmo_hold.calls == 5 && tmo_hold.kind == 1 && tmo_hold.cue == m[2]);
#ifndef X4MP_RUST_MISSION_OWNERS
    const LONG64 ran = mpp_sched_calls[0];
    mpp_sched_run(0, m[2]);
    assert(mpp_sched_calls[0] == ran && tmo_hold.calls == 6 && tmo_hold.kind == 2);
#else /* the Rust half's scheduler call is its own: the same question as it asks it */
    assert(mpp_hold_back(2, m[2]) && tmo_hold.calls == 6 && tmo_hold.kind == 2);
#endif
}
/* Made but not seated still waits; without a time of the simulation X4 runs it; after the last step it is over. */
static void tmo_hold_ends(unsigned char *m2, double now) {
    char text[2048];
    const double none = 0;
    pslots[2].player = tmo_hw.made;
    pslots[2].length = 0;
    assert(mpp_hold_due(m2));
    pslots[2].length = 8;
    assert(!mpp_hold_due(m2));
    pslots[2].player = NULL;
    stats.issued = 48;
    assert(mpp_hold_due(m2) && mpp_hold_until == 48);
    assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " hold=48/6/2"));
    memcpy(tmo_hw.time_at, &none, 8); /* no time to go by: nothing is put back into the past */
    assert(!mpp_hold_back(1, m2) && tmo_hold.calls == 6);
    memcpy(tmo_hw.time_at, &now, 8);
    stats.issued = 49; /* nobody came: it runs as before, and the hold is over for good */
    assert(!mpp_hold_due(m2) && !mpp_hold_until);
    stats.issued = 30;
    assert(!mpp_hold_due(m2));
    mpp_hold_until = 48;
    mpp_armed = 0;
    assert(!mpp_hold_due(m2));
    mpp_hold_until = 0;
}
/* Behind a load a due check or delayed action of a player's part goes back to X4's scheduler until that player
 * sits; nobody's, player 1's and a seated player's run, and so does everything after the hold's last step. */
static void test_mission_owner_hold(void) {
    const uintptr_t vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
    const double now = 7.5;
    unsigned char *m[5];
    assert(!mpp_hold_set(48) && !mpp_hold_until); /* another build's Schedule: no hold */
    m[0] = tmo_cue(tmo_hw.cues[0], vt, 0x10, NULL);
    for (unsigned k = 1; k < 4; ++k) {
        m[k] = tmo_cue(tmo_hw.cues[k], vt, 0x7b0000 + k, m[0]);
    }
    m[4] = tmo_cue(tmo_hw.cues[4], vt, 0x7b0004, m[2]);
    tmo_hold_plant(now);
    pslots[2].player = NULL;
    pslots[3].player = tmo_hw.made;
    pslots[3].length = 8;
    mpp_armed = 1;
    mpp_count = 0;
    mpp_held = mpp_held_first = 0;
    for (unsigned k = 1; k < 4; ++k) {
        assert(mpp_claim_id(k, 0x7b0000 + k));
    }
    tmo_hold_waits(m, now);
    tmo_hold_ends(m[2], now);
    tmo_hold_undo();
    mpp_count = 0;
    mpp_held = mpp_held_first = 0;
    printf("missions per player: behind a load a player's part waits until that player sits PASS\n");
}

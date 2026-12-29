/* Missions per player, test part: a waiting step tied anew (x4/mission_owners/ties.h), X4's own tie and its
 * call. */

enum {
    TMO_SCRIPT_CUES = 0x60
}; /* a script's cues by name (ties.h, ties_apply.rs) */
/* X4's tie as a step tied anew calls it: which cues, in which player's scope. */
static struct {
    unsigned n, scope[8];
    void *cue[8];
} tmo_tie;
static void tmo_tie_anew(void *cue) {
    assert(tmo_tie.n < 8);
    tmo_tie.scope[tmo_tie.n] = pstk_scope_slot;
    tmo_tie.cue[tmo_tie.n++] = cue;
}
static void tmo_waits(unsigned char *cue, unsigned state, int hears) {
    memcpy(cue + MPP_CUE_STATE, &state, 4);
    cue[0xff] = (unsigned char)hears;
}
static void tmo_list(unsigned char *cue, unsigned at, void **first, unsigned n) {
    void *const ends[2] = {first, first + n};
    memcpy(cue + at, ends, 16);
}
/* The planted world: ten cues, two scripts and the scheduler that holds them, each as X4 lays it out. */
static struct {
    _Alignas(16) unsigned char cues[10][0x200];
    unsigned char made[64], script_a[0x90], script_b[0x90];
    uintptr_t scheduler[6], node[2][9], cue_node[5][9];
    unsigned char *c[10];
    void *made1[1], *under4[3], *made6[1];
} tmo_tw;
/* Cues 5 and 6 lie under the instance 4 that cue 1 made; 6 made 7. */
static void tmo_tie_cues(void) {
    static const signed char under[10] = {-1, -1, -1, -1, 1, 4, 4, 6, -1, -1};
    const uintptr_t vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
    unsigned char **const c = tmo_tw.c;
    for (unsigned i = 0; i < 10; i++) {
        c[i] = tmo_cue(tmo_tw.cues[i], vt, 0x7c0000u + i, under[i] < 0 ? NULL : tmo_tw.cues[under[i]]);
        tmo_waits(c[i], 1, 1);
    }
    tmo_waits(c[4], 2, 1); /* the instance runs, the steps under it wait */
    tmo_tw.made1[0] = c[4];
    tmo_tw.under4[0] = c[5], tmo_tw.under4[1] = NULL, tmo_tw.under4[2] = c[6];
    tmo_tw.made6[0] = c[7];
    tmo_list(c[1], X4_OFF_CUE_CREATED_INSTANCES, tmo_tw.made1, 1);
    /* a static cue's own steps stand in the script's map: not read here */
    tmo_list(c[1], X4_OFF_CUE_SUB_CUES, tmo_tw.made6, 1);
    tmo_list(c[4], X4_OFF_CUE_SUB_CUES, tmo_tw.under4, 3);
    tmo_list(c[6], X4_OFF_CUE_CREATED_INSTANCES, tmo_tw.made6, 1);
}
/* Script A: 0 before 1 before 2, 1 on top; script B: 3 on top, 8 behind it. A on top, B behind it. */
static void tmo_tie_scripts(void) {
    uintptr_t (*const q)[9] = tmo_tw.cue_node, (*const node)[9] = tmo_tw.node, *const top = tmo_tw.scheduler;
    unsigned char **const c = tmo_tw.c;
    memset(tmo_tw.scheduler, 0, sizeof(tmo_tw.scheduler));
    memset(tmo_tw.node, 0, sizeof(tmo_tw.node));
    memset(tmo_tw.cue_node, 0, sizeof(tmo_tw.cue_node));
    const uintptr_t head_a = (uintptr_t)tmo_tw.script_a + TMO_SCRIPT_CUES;
    const uintptr_t head_b = (uintptr_t)tmo_tw.script_b + TMO_SCRIPT_CUES;
    const uintptr_t n0 = (uintptr_t)q[0], n1 = (uintptr_t)q[1], n2 = (uintptr_t)q[2];
    const uintptr_t n3 = (uintptr_t)q[3], n4 = (uintptr_t)q[4];
    q[0][0] = n1, q[0][8] = (uintptr_t)c[0];
    q[1][0] = head_a, q[1][1] = n0, q[1][2] = n2, q[1][8] = (uintptr_t)c[1];
    q[2][0] = n1, q[2][8] = (uintptr_t)c[2];
    q[3][0] = head_b, q[3][2] = n4, q[3][8] = (uintptr_t)c[3];
    q[4][0] = n3, q[4][8] = (uintptr_t)c[8];
    const uintptr_t map_a[5] = {n2, n1, 0, 0, n0}, map_b[5] = {n4, n3, 0, 0, n3};
    memcpy(tmo_tw.script_a + TMO_SCRIPT_CUES, map_a, sizeof(map_a));
    memcpy(tmo_tw.script_b + TMO_SCRIPT_CUES, map_b, sizeof(map_b));
    node[0][0] = (uintptr_t)top, node[0][2] = (uintptr_t)node[1], node[0][8] = (uintptr_t)tmo_tw.script_a;
    node[1][0] = (uintptr_t)node[0], node[1][8] = (uintptr_t)tmo_tw.script_b;
    top[0] = (uintptr_t)node[1], top[1] = top[4] = (uintptr_t)node[0];
    assert(mpp_map_next(n0) == n1 && mpp_map_next(n1) == n2 && mpp_map_next(n2) == head_a);
}
/* A game's real size: a million instances before the last script, whose step is still tied anew. */
static void tmo_tie_many(unsigned char *const *c) {
    enum {
        MANY = 1000000
    };
    void **const many = malloc(MANY * sizeof(*many));
    assert(many);
    for (unsigned i = 0; i < MANY; i++) {
        many[i] = c[9];
    }
    tmo_waits(c[9], 1, 0);
    tmo_list(c[2], X4_OFF_CUE_CREATED_INSTANCES, many, MANY);
    tmo_tie.n = 0;
    assert(mpp_ties_walk() == 3 && tmo_tie.cue[2] == c[3] && !mpp_tie_over);
    tmo_list(c[2], X4_OFF_CUE_CREATED_INSTANCES, NULL, 0);
    free(many);
}
/* Cue 0 is player 1's, 1 with all below player 2's, 2 nobody's, 3 player 2's, 8 the absent player 3's. */
static void tmo_tie_checks(void) {
    unsigned char *const *const c = tmo_tw.c;
    char text[2048];
    assert(mpp_claim_id(1, 0x7c0000) && mpp_claim_id(2, 0x7c0001));
    assert(mpp_claim_id(2, 0x7c0003) && mpp_claim_id(3, 0x7c0008));
    /* not X4's own bytes: nothing is touched */
    assert(mpp_ties_run() == -1 && !tmo_tie.n && !mpp_tie_passes);
    assert(mpp_ties_walk() == 5 && tmo_tie.n == 5 && !pstk_scope_slot && !mpp_depth);
    assert(tmo_tie.cue[0] == c[1] && tmo_tie.cue[1] == c[5] && tmo_tie.cue[2] == c[6]);
    assert(tmo_tie.cue[3] == c[7] && tmo_tie.cue[4] == c[3]);
    assert(tmo_tie.scope[0] == 2 && tmo_tie.scope[1] == 2 && tmo_tie.scope[2] == 2);
    assert(tmo_tie.scope[3] == 2 && tmo_tie.scope[4] == 2);
    assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " ties=1/5/1/0"));
    /* a step that is over or has no event of its own is left alone, and so is everything inside a scope */
    tmo_waits(c[5], 3, 1);
    tmo_waits(c[6], 1, 0);
    tmo_tie.n = 0;
    assert(mpp_ties_walk() == 3);
    assert(tmo_tie.cue[0] == c[1] && tmo_tie.cue[1] == c[7] && tmo_tie.cue[2] == c[3]);
    tmo_tie_many(c);
    pstk_scope_slot = 2;
    assert(mpp_ties_walk() == -1);
    pstk_scope_slot = 0;
    mpp_armed = 0;
    assert(mpp_ties_walk() == -1 && tmo_tie.n == 3 && mpp_tie_passes == 3);
}
/* Called in test_pilot_slots, where slot 2 is seated alive: a frame outside every scope opens the real one.
 * Behind a load and a late join every waiting step of a player who sits is tied anew in that player's
 * scope, once, in the order of X4's own lists: scripts by name, cues by name, a cue, the instances it made,
 * the cues under an instance. Player 1's, nobody's, an absent player's, one that does not wait and one
 * without an event stay as they are. */
static void test_mission_owner_ties(void) {
    unsigned char *const at = X4P(X4_RVA_CUE_LISTEN_ANEW), *const global = X4P(X4_RVA_MD_SCHEDULER_INSTANCE);
    unsigned char code[12] = {0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0};
    unsigned char code_was[12], global_was[8], *const p3 = pslots[3].player;
    void (*const to)(void *) = tmo_tie_anew;
    const void *const scripts = tmo_tw.scheduler;
    const int armed = mpp_armed;
    const unsigned owners = mpp_count;
    const LONG64 refusals = pslot_refusals, fails = pnat_async_failures;
    DWORD protect = 0, ignored = 0;
    assert(!pres_open && !pstk_scope_slot && pslots[2].player && pslots[2].length);
    tmo_tie_cues();
    tmo_tie_scripts();
    memcpy(code + 2, &to, 8);
    memcpy(code_was, at, sizeof(code_was));
    memcpy(global_was, global, 8);
    assert(VirtualProtect(at, sizeof(code), PAGE_EXECUTE_READWRITE, &protect));
    memcpy(at, code, sizeof(code)); /* mov rax, tmo_tie_anew; jmp rax */
    FlushInstructionCache(GetCurrentProcess(), at, sizeof(code));
    memcpy(global, &scripts, 8);
    pslots[3].player = NULL;
    mpp_armed = 1;
    mpp_count = mpp_depth = 0;
    mpp_ties = mpp_tie_passes = mpp_tie_left = mpp_tie_over = 0;
    memset(&tmo_tie, 0, sizeof(tmo_tie));
    tmo_tie_checks();
    assert(pslot_refusals == refusals && pnat_async_failures == fails);
    memcpy(at, code_was, sizeof(code_was));
    assert(VirtualProtect(at, sizeof(code), protect, &ignored));
    memcpy(global, global_was, 8);
    pslots[3].player = p3;
    mpp_armed = armed;
    mpp_count = owners;
    mpp_ties = mpp_tie_passes = mpp_tie_left = mpp_tie_over = mpp_entered = 0;
    printf("missions per player: behind a load a waiting step is tied anew in its player's scope, in order PASS\n");
}
/* X4's tie, whole; the load calls it for every waiting cue (cmp dword [rbx+0x180], 1; jne; mov rcx, rbx;
 * call). */
static void test_mission_owner_tie_call(void) {
    assert(hash_ok(X4P(X4_RVA_CUE_LISTEN_ANEW), 196,
                   "f3537956f31adad7c2fec5e922aa83bc50bd38136d901d8b3f03d6c27fed0a0f"));
    static const unsigned char asks[13] = {0x83, 0xbb, 0x80, 0x01, 0x00, 0x00, 0x01,
                                           0x75, 0x08, 0x48, 0x8b, 0xcb, 0xe8};
    int32_t rel = 0;
    assert(!memcmp(X4P(0x1120535u), asks, sizeof(asks)));
    memcpy(&rel, X4P(0x1120542u), 4);
    assert(X4REL(0x1120546u, rel) == X4_RVA_CUE_LISTEN_ANEW);
}

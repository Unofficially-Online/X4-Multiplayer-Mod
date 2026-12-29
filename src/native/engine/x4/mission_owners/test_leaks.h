/* A leak with a mission behind it (x4/mission_owners/leaks.h). */
enum {
    TMO_LEAK = 0x7d0000
};
static struct {
    unsigned char cue[8][0x200], manager[0x400], list[3 * UIMIS_OFFER_SIZE];
    char name[4][64]; /* a name longer than 15 stands outside the cue, as X4 keeps it */
} tmo_leak;
static void tmo_leak_named(unsigned at, unsigned text, const char *name) {
    char *const to = tmo_leak.name[text];
    const uint64_t n = strlen(name), room = sizeof(tmo_leak.name[text]) - 1;
    assert(n > 15 && n <= room);
    memcpy(to, name, n + 1);
    memcpy(tmo_leak.cue[at] + CUE_PATH_NAME, &to, 8);
    memcpy(tmo_leak.cue[at] + CUE_PATH_NAME + 0x10, &n, 8);
    memcpy(tmo_leak.cue[at] + CUE_PATH_NAME + 0x18, &room, 8);
}
/* X4 makes an instance of this step beside it while player k's scan runs (0: nobody's); our hook sees it. */
static void tmo_leak_made(unsigned step, unsigned k) {
    static _Alignas(16) unsigned char made[0x200];
    const void *parent = NULL;
    const uintptr_t def = (uintptr_t)tmo_leak.cue[step];
    memcpy(&parent, tmo_leak.cue[step] + MPP_CUE_PARENT, 8);
    tmo_cue(made, (uintptr_t)X4P(SCRIPT_RNG_CUE_VT), TMO_LEAK + 0x100, parent);
    memcpy(made + CUE_PATH_DEF, &def, 8);
    pvehk_scanner = k;
    pstk_scope_slot = k >= 2 ? k : 0;
    mpp_created_root(made);
    pvehk_scanner = pstk_scope_slot = 0;
}
/* leaks= in the status row, and how many claims the table holds. */
static int tmo_leak_row(const char *leaks, unsigned claims) {
    char text[2048];
    return mpp_status(text, sizeof(text)) > 0 && strstr(text, leaks) && mpp_count == claims;
}
/* 0 and 1 the offers' own steps, 2 and 3 what lies between, 4 and 5 X4's step, 6 one of another name, 7 X4's
 * step without an offer above it. */
static void tmo_leak_scene(void) {
    static const int above[8] = {-1, -1, 0, 1, 2, 3, 2, -1};
    const uint64_t ids[3] = {TMO_LEAK + 99, TMO_LEAK + 1, TMO_LEAK};
    const uintptr_t range[2] = {(uintptr_t)tmo_leak.list, (uintptr_t)tmo_leak.list + sizeof(tmo_leak.list)};
    memset(&tmo_leak, 0, sizeof(tmo_leak));
    for (unsigned i = 0; i < 8; i++) {
        tmo_cue(tmo_leak.cue[i], (uintptr_t)X4P(SCRIPT_RNG_CUE_VT), TMO_LEAK + i,
                above[i] < 0 ? NULL : tmo_leak.cue[above[i]]);
    }
    tmo_leak_named(4, 0, MPP_LEAK_STEP);
    tmo_leak_named(5, 1, MPP_LEAK_STEP);
    tmo_leak_named(6, 2, "Signal_Leak_Unlocked_Started");
    tmo_leak_named(7, 3, MPP_LEAK_STEP);
    for (unsigned i = 0; i < 3; i++) {
        memcpy(tmo_leak.list + i * UIMIS_OFFER_SIZE, &ids[i], 8);
    }
    memcpy(tmo_leak.manager + UIMIS_OFFERS, range, 16);
}
/* Who opens a leak first has the offer behind it, as if they had accepted it: players 1, 2 and 8 alike. A
 * second opener, another step, a step without an offer above it, no scan, another thread and a session
 * without owners change nothing. */
static void tmo_leak_play(void) {
    tmo_leak_made(6, 2);
    assert(tmo_leak_row(" leaks=0/0/0", 0)); /* the scan has only begun */
    ++ui_thread;
    tmo_leak_made(4, 2);
    --ui_thread;
    mpp_armed = 0;
    tmo_leak_made(4, 2);
    mpp_armed = 1;
    assert(tmo_leak_row(" leaks=0/0/0", 0));
    tmo_leak_made(4, 2);
    assert(tmo_leak_row(" leaks=1/1/0", 1) && mpp_owner_of(TMO_LEAK) == 2);
    assert(mpp_slot_of(tmo_leak.cue[2]) == 2 && mpp_slot_of(tmo_leak.cue[4]) == 2 &&
           !mpp_slot_of(tmo_leak.cue[1]) && !mpp_slot_of(tmo_leak.cue[5]));
    tmo_leak_made(4, 3);
    assert(tmo_leak_row(" leaks=2/1/0", 1) && mpp_owner_of(TMO_LEAK) == 2); /* theirs */
    tmo_leak_made(5, 1);
    assert(tmo_leak_row(" leaks=3/2/0", 2) && mpp_owner_of(TMO_LEAK + 1) == 1);
    mpp_count = 0;
    tmo_leak_made(5, 8);
    assert(tmo_leak_row(" leaks=4/3/0", 1) && mpp_owner_of(TMO_LEAK + 1) == 8);
    tmo_leak_made(4, 0);
    tmo_leak_made(7, 2);
    assert(tmo_leak_row(" leaks=6/3/2", 1));
}
static void test_mission_owner_leaks(void) {
    const uint64_t none = 0;
    unsigned char *const base = pnat_base, *const manager = tmo_leak.manager;
    const unsigned scope_was = pstk_scope_slot;
    const DWORD thread_was = ui_thread;
    uint64_t kept = 0;
    pnat_base = image;
    memcpy(&kept, X4P(UIMIS_MISSION_MANAGER), 8);
    memcpy(X4P(UIMIS_MISSION_MANAGER), &manager, 8);
    ui_thread = GetCurrentThreadId();
    mpp_armed = 1;
    mpp_count = 0;
    mpp_leaks = mpp_leak_claims = mpp_leak_none = 0;
    tmo_leak_scene();
    tmo_leak_play();
    assert(mpp_offer_above(tmo_leak.cue[4]) == TMO_LEAK && mpp_offer_above(tmo_leak.cue[0]) == TMO_LEAK);
    assert(!mpp_offer_above(tmo_leak.cue[7]) && !mpp_offer_above(NULL));
    memcpy(tmo_leak.manager + UIMIS_OFFERS + 8, &none, 8); /* no list */
    assert(!mpp_offer_above(tmo_leak.cue[4]));
    memcpy(X4P(UIMIS_MISSION_MANAGER), &none, 8); /* no manager */
    assert(!mpp_offer_above(tmo_leak.cue[4]));
    memcpy(X4P(UIMIS_MISSION_MANAGER), &kept, 8);
    pnat_base = base;
    ui_thread = thread_was;
    pstk_scope_slot = scope_was;
    mpp_armed = 0;
    mpp_count = 0;
    mpp_leaks = mpp_leak_claims = mpp_leak_none = 0;
    printf("missions per player: the mission behind a leak is the first player's who opened it PASS\n");
}

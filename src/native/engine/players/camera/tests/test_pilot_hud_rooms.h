/* A guest subscribes only inside the presentation scope and preserves existing listeners. */
#include "x4/tests/test_room_scanner.h"

static void tphr_check_add(tphr_fixture *w) {

    tphr_listen(w->rooms[0], w->scanners[0], 1);

    InterlockedExchange(&pres_open, 0);
    phr_scope_pass();
    assert(!phr_passes && !tphr_adds);

    InterlockedExchange(&pres_open, 1);
    phr_scope_pass();
    assert(phr_collects == 1 && tphr_adds == 4 && phr_added_n == 4 && phr_nheld == 2 &&
           phr_last_scanners == 2 && tphr_frees == 1 && tphr_allocs == 1);
    assert(phr_listens(w->rooms[1], w->scanners[0]) == 1 && phr_listens(w->rooms[2], w->scanners[2]) == 1 &&
           !phr_listens(w->rooms[1], w->scanners[1]) && !phr_listens(w->rooms[1], w->stranger));

    tphr_rooms_of[1][2] = w->rooms[3];
    for (unsigned i = 1; i < PHR_EVERY; i++) {
        phr_scope_pass();
    }
    assert(phr_collects == 1 && tphr_adds == 4);
    phr_scope_pass();
    assert(phr_collects == 2 && tphr_adds == 6 && phr_nheld == 3 &&
           phr_listens(w->rooms[3], w->scanners[0]) == 1 && phr_last_room == 0x440003u &&
           phr_last_listeners == 2);

    tphr_rooms_of[1][3] = w->rooms[0];
    for (unsigned i = 0; i < PHR_EVERY; i++) {
        phr_scope_pass();
    }
    assert(tphr_adds == 7 && phr_listens(w->rooms[0], w->scanners[2]) == 1);
}

static void tphr_check_move(tphr_fixture *w) {
    /* Room three vanished from the ID map. The hidden fifth room refuses the add. */
    w->rooms[3][TPHR_CLASS] = 0;
    TPHR_PUT(w->p1, PHZ_PARENT, w->rooms[4]);
    phr_scope_pass();
    assert(tphr_removes == 5 && phr_removed_n == 5 && tphr_adds == 11 &&
           phr_listens(w->rooms[1], w->scanners[0]) == 0 && phr_listens(w->rooms[0], w->scanners[0]) == 1 &&
           phr_listens(w->rooms[0], w->scanners[2]) == 0);
    assert(phr_listens(w->rooms[4], w->scanners[0]) == 1 && phr_refused == 2 && phr_nheld == 1 &&
           phr_held[0].room == w->rooms[4]);

    assert(phr_room_listened(w->npc) == 2);
    TPHR_PUT(w->npc, PHZ_PARENT, w->rooms[5]);
    assert(phr_room_listened(w->npc) == 0);
    TPHR_PUT(w->npc, PHZ_PARENT, w->station);
    assert(phr_room_listened(w->npc) == -1);

    const LONG64 collects = phr_collects;
    TPHR_PUT(w->manager, PHZ_MANAGER_PLAYER, w->other);
    for (unsigned i = 0; i <= PHR_EVERY; i++) {
        phr_scope_pass();
    }
    assert(phr_collects == collects);
    char status[160];
    assert(phr_status(status, sizeof(status)) > 0 && strstr(status, " hud_rooms=1/") &&
           strstr(status, "/2/2/0/440004:2"));
}

/* Player 1's PC, no scope: that player came to a dock in another player's ship, X4 told it none of the rooms. */
static void tphr_check_first(tphr_fixture *w) {
    const unsigned saved_slot = stats.slot, saved_scope = pstk_scope_slot;
    const int saved_active = stats.active, saved_asked = phz_asked;
    tphr_setup_rooms(w);
    tphr_setup_manager(w);
    phr_reset();
    tphr_adds = tphr_removes = 0;
    phz_on = 0; /* as the arming leaves them there */
    phr_on = 0;
    phz_asked = 1;
    stats.active = 1;
    stats.slot = 1;
    pstk_scope_slot = 0;
    InterlockedExchange(&pres_open, 0);
    SetEnvironmentVariableA("X4MP_FIRST_ROOMS", "0");
    phr_first_pass();
    assert(!phr_passes && !tphr_adds); /* switched off: X4 as it is, nothing to click on */
    phr_first = -1;
    SetEnvironmentVariableA("X4MP_FIRST_ROOMS", NULL);
    stats.slot = 2;
    phr_first_pass();
    stats.slot = 1;
    pstk_scope_slot = 2;
    phr_first_pass();
    pstk_scope_slot = 0;
    phz_asked = 0;
    phr_first_pass();
    phz_asked = 1;
    assert(!phr_passes && !tphr_adds); /* a guest's PC, a slot's scope, the HUD module off */
    phr_scope_pass();
    assert(!phr_passes); /* the guests' pass stays off there */
    phr_first_pass();
    assert(phr_collects == 1 && tphr_adds == 4 && phr_added_n == 4 &&
           phr_listens(w->rooms[1], w->scanners[0]) == 1 && phr_listens(w->rooms[2], w->scanners[2]) == 1);
    char status[160];
    assert(phr_status(status, sizeof(status)) > 0 && strstr(status, " hud_rooms=1/1/1/4/0/0/2/0"));
    /* The usual case: X4 told the rooms itself, so there is nothing to add. */
    tphr_listen(w->rooms[4], w->scanners[0], 1);
    tphr_listen(w->rooms[4], w->scanners[2], 1);
    w->rooms[5][TPHR_HIDDEN] = 0;
    tphr_listen(w->rooms[5], w->scanners[0], 1);
    tphr_listen(w->rooms[5], w->scanners[2], 1);
    TPHR_PUT(w->p1, PHZ_PARENT, w->rooms[4]);
    phr_first_pass();
    assert(phr_collects == 2 && phr_added_n == 4 && phr_removed_n == 4 && !phr_nheld);
    phr_fail();
    phr_first_pass();
    assert(phr_collects == 2 && phr_faults == 1); /* a fault ends it for the session */
    stats.slot = saved_slot;
    stats.active = saved_active;
    pstk_scope_slot = saved_scope;
    phz_asked = saved_asked;
}
/* The same through the UI entry as the arming leaves it on player 1's PC: X4 calls its table, our entry runs the pass
 * and then X4's own move (a bare return here). On a guest's PC the entry stays the presentation's. */
static void tphr_check_entry(tphr_fixture *w) {
    unsigned char *const saved_base = pnat_base, *const saved_image = image;
    const DWORD saved_ui = ui_thread;
    const unsigned saved_slot = stats.slot, saved_scope = pstk_scope_slot, saved_pres = pres_slot;
    const int saved_active = stats.active, saved_asked = phz_asked, saved_opred = opred_armed,
              saved_mode = opred_mode, saved_rdisp = rdisp_pins_checked, saved_pins = pres_pins_checked,
              saved_armed = ophud_armed, saved_installed = ophud_ui_installed, saved_in_ui = ophud_in_ui;
    unsigned char *const region =
            VirtualAlloc(NULL, TEST_PNAT_REGION, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    assert(region);
    tphr_setup_rooms(w);
    tphr_setup_manager(w);
    phr_reset();
    tphr_adds = tphr_removes = 0;
    phz_on = 0;
    phr_on = 0;
    phz_asked = 1;
    stats.active = 1;
    pstk_scope_slot = 0;
    InterlockedExchange(&pres_open, 0);
    ui_thread = GetCurrentThreadId();
    pnat_base = image = region;
    void *const x4_move = X4P(PRES_UI_MOVE);
    void *entry = NULL;
    X4P(PRES_UI_MOVE)[0] = 0xc3;
    memcpy(X4P(PRES_UI_ENTRY), &x4_move, 8);
    rdisp_pins_checked = pres_pins_checked = 1;
    opred_mode = OPRED_PRESENT;
    ophud_armed = ophud_ui_installed = 0;
    for (unsigned slot = 1; slot <= 2; slot++) {
        opred_armed = 1;
        stats.slot = slot;
        pres_slot = slot == 1 ? 0 : slot; /* as pres_arm_using sets it */
        assert(ophud_arm());
        opred_armed = 0; /* no predicted pose in this test */
        memcpy(&entry, X4P(PRES_UI_ENTRY), 8);
        assert((entry != x4_move) == (slot == 1));
        ((void (*)(void *))entry)(NULL);
        assert(phr_passes == 1 && phr_collects == 1 && tphr_adds == 4); /* player 1's only */
        ophud_restore();
        memcpy(&entry, X4P(PRES_UI_ENTRY), 8);
        assert(entry == x4_move);
    }
    assert(phr_listens(w->rooms[1], w->scanners[0]) == 1 && phr_listens(w->rooms[2], w->scanners[2]) == 1);
    ophud_armed = saved_armed;
    ophud_ui_installed = saved_installed;
    ophud_in_ui = saved_in_ui;
    opred_armed = saved_opred;
    opred_mode = saved_mode;
    rdisp_pins_checked = saved_rdisp;
    pres_pins_checked = saved_pins;
    pres_slot = saved_pres;
    pnat_base = saved_base;
    image = saved_image;
    ui_thread = saved_ui;
    stats.slot = saved_slot;
    stats.active = saved_active;
    pstk_scope_slot = saved_scope;
    phz_asked = saved_asked;
    VirtualFree(region, 0, MEM_RELEASE);
}
#undef TPHR_PUT

static void test_pilot_hud_rooms(void) {
    static tphr_fixture storage;
    tphr_fixture *w = &storage;
    unsigned char *const saved_p1 = pslot_p1, **const saved_at = phz_manager_at;
    const int saved_phz = phz_on, saved_on = phr_on;
    const LONG saved_open = pres_open;
    const void *saved_vt[PHR_VTABLES];
    memcpy(saved_vt, phr_vt, sizeof(saved_vt));
    phr_room_fn const saved_added = phr_added, saved_removed = phr_removed;
    phr_collect_fn const saved_collect = phr_collect;
    phr_free_fn const saved_free = phr_free;
    void *(*const saved_lookup)(uint64_t) = phr_lookup;
    tphr_setup_rooms(w);
    tphr_setup_manager(w);
    unsigned char *manager_at = w->manager;
    pslot_p1 = w->p1;
    phz_manager_at = &manager_at;
    phz_on = 1;
    phr_on = 1;
    memset(phr_vt, 0, sizeof(phr_vt));
    phr_vt[0] = w->scanner_vt;
    phr_added = tphr_added;
    phr_removed = tphr_removed;
    phr_collect = tphr_collect;
    phr_free = tphr_free;
    phr_lookup = tphr_lookup;
    phr_reset();
    tphr_adds = tphr_removes = tphr_frees = tphr_allocs = 0;
    tphr_check_add(w);
    tphr_check_move(w);
    tphr_check_first(w);
    tphr_check_entry(w);
    pslot_p1 = saved_p1;
    phz_manager_at = saved_at;
    phz_on = saved_phz;
    phr_on = saved_on;
    InterlockedExchange(&pres_open, saved_open);
    memcpy(phr_vt, saved_vt, sizeof(saved_vt));
    phr_added = saved_added;
    phr_removed = saved_removed;
    phr_collect = saved_collect;
    phr_free = saved_free;
    phr_lookup = saved_lookup;
    phr_reset();
}

/* Check image selection, restoration at the menu, and a second call after another copy has started. */
#include "x4/tests/session/image_fixture.h"
static void test_image_restore(void) {
    unsigned char *base = test_imr_new();
    imr.copy = NULL;
    imr.done = 0;
    imr.blocks_restored = imr.blocks_failed = 0;
    imr.stage = "idle";
    assert(imr_sections_of(base, imr.sections, IMR_SECTIONS) == 2);
    assert(imr_take(base) == 1 && imr.count == 2 && imr.bytes == 0x3008 && imr_take(base) == 2);
    imr_diff_t d;
    imr_diff(&d);
    assert(!d.ranges && !d.bytes && !d.listed);
    unsigned char before[0x7000];
    memcpy(before, base, sizeof(before));
    test_imr_changes(base);
    imr_diff(&d);
    assert(d.ranges == 9 && d.bytes == 5 + 3 + 5 + 2 + 4 + 8 + 8 + 8 + 1 && d.split == 1 && d.listed == 9);
    assert(d.rva[0] == 0x110b && d.len[0] == 5 && d.rva[1] == 0x1235 && d.len[1] == 3 && d.rva[5] == 0x1ffc &&
           d.len[5] == 8);
    assert(d.rva[6] == 0x3108 && d.rva[7] == 0x3128 && d.rva[8] == 0x4007);
    {
        char s[1400];
        assert(imr_status(s, sizeof(s)) && strstr(s, "image=taken") && strstr(s, "left=-"));
    }
    /* Not before the session is over and X4 is at its start menu. */
    assert(imr_unhook(0, 0, 1) == -2 && imr_unhook(1, 1, 1) == -2);
    assert(imr_unhook(1, 0, 0) == -3 && !strcmp(imr.stage, "not_menu") && imr.copy && base[0x110b] == 0xe8);
    assert(imr_unhook(1, 0, -1) == -3);
    assert(imr_unhook(1, 0, 1) == 0 && imr.done && !imr.copy && imr.before.ranges == 9 &&
           imr.before.bytes == 44 && !imr.after.ranges && !imr.blocks_failed);
    assert(!memcmp(base + 0x1000, before + 0x1000, 0x3008));
    assert(base[0x5010] != before[0x5010] && base[0x6010] != before[0x6010]);
    assert(imr.blocks_restored == 10);
    {
        char s[1400];
        assert(imr_status(s, sizeof(s)));
        assert(strstr(s, "image=clean") && strstr(s, "before=9/44 after=0/0 split=1") &&
               strstr(s, "failed=0"));
        assert(strstr(s, "was=110b+5,1235+3,1400+5,150c+2,1609+4,1ffc+8,3108+8,3128+8,4007+1 left=-"));
    }
    base[0x1235] ^= 1;
    assert(imr_unhook(1, 0, 1) == 0 &&
           base[0x1235] != before[0x1235]);   /* once: a later copy's patches are not ours */
    assert(imr_take(base) == 2);
    /* A copy that never took its image has nothing to put back. */
    imr.done = 0;
    imr.stage = "idle";
    imr.count = 0;
    imr.bytes = 0;
    imr.base = NULL;
    memset(&imr.before, 0, sizeof(imr.before));
    memset(&imr.after, 0, sizeof(imr.after));
    imr.blocks_restored = imr.blocks_failed = 0;
    assert(imr_restore() == -1 && !strcmp(imr.stage, "no_copy"));
    imr.stage = "idle";
    assert(imr_at_start_menu() == -1);   /* the test program exports no GetGameStartName */
    assert(VirtualFree(base, 0, MEM_RELEASE));
    puts("image restore: listed all changes, restored only read-only sections after teardown, once PASS");
}

/* Only the last player reference should run the release callback. */
#include "x4/tests/session/player_fixture.h"
static void test_players_drop(void) {
    static __attribute__((aligned(16))) unsigned char a[0x400], b[0x400];
    static pslot_slot saved[PILOT_SLOTS + 1];
    memcpy(saved, pslots, sizeof(pslots));
    void *own_vector[3] = {NULL, NULL, NULL};
    test_pdrop_pair(a, b);
    memset(&pslots[2], 0, sizeof(pslots[2]));
    pslots[2].player = a;
    pslots[2].seated = 1;
    memcpy(pslots[2].saved_vector, own_vector, sizeof(own_vector));
    pslots[2].ship = (unsigned char *)0x3333;
    for (unsigned k = 3; k <= PILOT_SLOTS; k++) {
        pslots[k].player = NULL;
        pslots[k].seated = 0;
    }
    if (PILOT_SLOTS >= 3) {
        pslots[3].player = b;
    }
    pdrop_seen.self = NULL;
    pdrop_seen.calls = 0;
    assert(pslot_drop_players() == 1 && pdrop_seen.calls == 1 && pdrop_seen.self == a + 0x38);
    test_pdrop_restored(a, own_vector);
    assert(!pslots[2].player && !pslots[2].seated && pslots[2].released && !pslots[2].ship);
    if (PILOT_SLOTS >= 3) {
        assert(*(LONG *)(b + 0x40) == 1 && *(LONG *)(b + 0x44) == 2 &&
               !pslots[3].player);   /* another holder keeps it */
    }
    assert(pslot_drop_players() == 0 && pdrop_seen.calls == 1);   /* once */
    memcpy(pslots, saved, sizeof(pslots));
    puts("players drop: restored seat, released once and respected remaining references PASS");
}

/* Rewind on the first sync of a reused session only. */
static void test_gravidar_time_again(void) {
    static __attribute__((aligned(16))) unsigned char slot[0x400];
    unsigned char *const saved_slot = gravidar_thread_slot;
    const LONG saved_sync = gravidar_time_sync, saved_key = gravidar_key_all;
    const uint64_t saved_syncs = gravidar_time_syncs, saved_stale = gravidar_time_stale;
    const LONG64 saved_failures = gravidar_time_failures;
    InitializeCriticalSection((CRITICAL_SECTION *)(X4P(X4_RVA_TIMER_BASE_LOCK)));
    gravidar_thread_slot = slot;
    gravidar_time_sync = 1;
    gravidar_key_all = 0;
    gravidar_time_syncs = 0;
    gravidar_time_again = 0;
    gravidar_time_failures = 0;
    const double first_end = 7300.5, load = 7200.25;
    double v;
    memcpy(slot + 0x300, &first_end, 8);
    *(double *)(X4P(X4_RVA_TIMER_GAME_TIME)) = load;
    gravidar_again_reused = 0;
    assert(!gravidar_thread_prepare() && gravidar_time_failures == 1);   /* a first session: refuses */
    gravidar_again_reused = 1;
    assert(gravidar_thread_prepare() && gravidar_time_again == 1 && gravidar_time_syncs == 1);
    memcpy(&v, slot + 0x300, 8);
    assert(v == load);
    memcpy(&v, slot + 0x328, 8);
    assert(v == 0.0);
    memcpy(slot + 0x300, &first_end, 8);
    assert(!gravidar_thread_prepare() && gravidar_time_failures == 2 && gravidar_time_again == 1); /* once */
    DeleteCriticalSection((CRITICAL_SECTION *)(X4P(X4_RVA_TIMER_BASE_LOCK)));
    memset(X4P(X4_RVA_TIMER_BASE_LOCK), 0, sizeof(CRITICAL_SECTION));
    gravidar_thread_slot = saved_slot;
    gravidar_time_sync = saved_sync;
    gravidar_key_all = saved_key;
    gravidar_time_syncs = saved_syncs;
    gravidar_time_stale = saved_stale;
    gravidar_time_failures = saved_failures;
    gravidar_again_reused = 0;
    gravidar_time_again = 0;
    puts("gravidar: first sync resets time once after session reuse PASS");
}

/* The in-place reload's radar clock: a stale clock found at the start menu's reset is zeroed (a busy worker
 * or an unarmed reset leaves it); a clock ahead of the world's before the first gated frame is clamped; a
 * first load (no reset, not reused) is untouched. */
static void test_gravidar_again_zero(void) {
    static __attribute__((aligned(16))) unsigned char slot[0x400];
    const double stale = 7300.5, stale_previous = 7300.45, load = 7200.25, behind = 7100.0;
    const uint64_t saved_zeroed = gravidar_again_zeroed, saved_busy = gravidar_again_busy,
                   saved_clamped = gravidar_early_clamped;
    double v;
    InitializeCriticalSection((CRITICAL_SECTION *)(X4P(X4_RVA_TIMER_BASE_LOCK)));
    *(double *)(X4P(X4_RVA_TIMER_GAME_TIME)) = load;
    gravidar_again_reused = 0;
    /* a first load: no reset ran (not armed), the clock is the thread's own */
    memcpy(slot + 0x300, &stale, 8);
    assert(!gravidar_again_zero_at(slot, 1, 0) && !gravidar_again_armed && !gravidar_again_slot);
    assert(!gravidar_early_clamp());
    memcpy(&v, slot + 0x300, 8);
    assert(v == stale && gravidar_again_zeroed == saved_zeroed && gravidar_early_clamped == saved_clamped);
    /* the reset with the worker still in a pass leaves the clock */
    gravidar_again_reused = 1;
    assert(!gravidar_again_zero_at(slot, 0, 1) && gravidar_again_busy == saved_busy + 1);
    memcpy(&v, slot + 0x300, 8);
    assert(v == stale);
    /* the reset with the worker idle: the stale clock and its previous go back to 0 */
    memcpy(slot + 0x328, &stale_previous, 8);
    assert(gravidar_again_zero_at(slot, 1, 1) && gravidar_again_zeroed == saved_zeroed + 1);
    assert(gravidar_again_clock_ms == 7300500u && gravidar_again_slot == slot && gravidar_again_armed == 1);
    memcpy(&v, slot + 0x300, 8);
    assert(v == 0.0);
    memcpy(&v, slot + 0x328, 8);
    assert(v == 0.0);
    assert(!gravidar_again_zero_at(slot, 1, 1) && gravidar_again_zeroed == saved_zeroed + 1); /* 0 stays */
    /* before the first gated frame: a clock behind the world's is left, one ahead is clamped */
    memcpy(slot + 0x300, &behind, 8);
    assert(!gravidar_early_clamp());
    memcpy(slot + 0x300, &stale, 8);
    memcpy(slot + 0x328, &stale_previous, 8);
    assert(gravidar_early_clamp() && gravidar_early_clamped == saved_clamped + 1);
    memcpy(&v, slot + 0x300, 8);
    assert(v == load);
    memcpy(&v, slot + 0x328, 8);
    assert(v == load);
    DeleteCriticalSection((CRITICAL_SECTION *)(X4P(X4_RVA_TIMER_BASE_LOCK)));
    memset(X4P(X4_RVA_TIMER_BASE_LOCK), 0, sizeof(CRITICAL_SECTION));
    gravidar_again_zero_at(NULL, 0, 0);
    gravidar_again_reused = 0;
    gravidar_again_zeroed = saved_zeroed;
    gravidar_again_busy = saved_busy;
    gravidar_early_clamped = saved_clamped;
    gravidar_again_clock_ms = 0;
    puts("gravidar: in-place reload clock zeroed at the reset, clamped before the first frame, "
         "first load untouched PASS");
}

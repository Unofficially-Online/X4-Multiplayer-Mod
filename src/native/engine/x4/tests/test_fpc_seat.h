/* players/camera/fpc_seat.h: the answer the two calls get (synthetic: X4's function, the
 * universe, its player and the control position of a player that stands are substituted), and
 * the pins and sites on the image below. */
static unsigned char test_fpcs_x4_says;
static unsigned test_fpcs_x4_calls;
static unsigned char test_fpcs_x4(void) {
    ++test_fpcs_x4_calls;
    return test_fpcs_x4_says;
}
static void test_fpcs_answers(unsigned char *player) {
    int position;
    /* X4 says 0 (walking, no camera on the player): 0, X4's function asked every time. */
    test_fpcs_x4_says = 0;
    assert(fpcs_answer_from(0x1005) == 0 && test_fpcs_x4_calls == 1 && fpcs.calls == 1 && !fpcs.camera &&
           !fpcs.seated);
    /* Seated (a control position): X4's 1 stays. */
    position = 3;
    memcpy(player + FPCS_POSITION, &position, 4);
    test_fpcs_x4_says = 1;
    assert(fpcs_answer_from(0x1005) == 1 && fpcs.seated == 1 && !fpcs.camera && !fpcs.held);
    /* Standing, and X4 says 1: this client's camera alone (its conversation camera on the player)
     * -> 0 on, at either site. */
    position = -5;
    memcpy(player + FPCS_POSITION, &position, 4);
    stats.issued = 4614;
    assert(fpcs_answer_from(0x1005) == 0 && fpcs.camera == 1 && fpcs.held == 1 && fpcs.at_update == 1 &&
           !fpcs.at_start && fpcs.first == 4614 && fpcs.last == 4614);
    stats.issued = 4700;
    assert(fpcs_answer_from(0x2005) == 0 && fpcs.camera == 2 && fpcs.held == 2 && fpcs.at_start == 1 &&
           fpcs.first == 4614 && fpcs.last == 4700);
    /* Observe: X4's answer, counted the same. */
    fpcs.mode = FPCS_OBSERVE;
    stats.issued = 4701;
    assert(fpcs_answer_from(0x1005) == 1 && fpcs.camera == 3 && fpcs.held == 2 && fpcs.last == 4701 &&
           fpcs.at_update == 2);
}
static void test_fpc_seat(void) {
    static __attribute__((aligned(16))) unsigned char universe[0x400], player[0x7000];
    unsigned char *at = universe, *p = player, *none_player = NULL;
    const int none = -5;
    int position = -5;
    const fpcs_fn saved_x4 = fpcs.x4;
    unsigned char *const volatile *const saved_universe = fpcs.universe;
    const int *const saved_none = fpcs.none;
    const int saved_mode = fpcs.mode;
    const uintptr_t saved_back = fpcs.back_update;
    const uint64_t issued = stats.issued;
    memset(universe, 0, sizeof(universe));
    memset(player, 0, sizeof(player));
    memcpy(universe + FPCS_UNIVERSE_PLAYER, &p, 8);
    memcpy(player + FPCS_POSITION, &position, 4);
    fpcs.x4 = test_fpcs_x4;
    fpcs.universe = (unsigned char *const volatile *)&at;
    fpcs.none = &none;
    fpcs.back_update = 0x1005;
    fpcs.calls = fpcs.seated = fpcs.camera = fpcs.held = fpcs.first = fpcs.last = fpcs.at_update =
            fpcs.at_start = 0;
    test_fpcs_x4_calls = 0;
    fpcs.mode = FPCS_ON;
    test_fpcs_answers(player);
    /* No universe, no player: X4's answer, nothing counted. */
    fpcs.mode = FPCS_ON;
    at = NULL;
    assert(fpcs_answer_from(0x1005) == 1 && fpcs.camera == 3);
    at = universe;
    memcpy(universe + FPCS_UNIVERSE_PLAYER, &none_player, 8);
    assert(fpcs_answer_from(0x1005) == 1 && fpcs.camera == 3);
    memcpy(universe + FPCS_UNIVERSE_PLAYER, &p, 8);
    assert(test_fpcs_x4_calls == 7 && fpcs.calls == 7 && fpcs.seated == 1);
    {
        char row[512];
        assert(fpcs_status(row, sizeof(row)) &&
               strstr(row, " calls=7 seated=1 camera=3 held=2 first=4614 last=4701 update=2 start=1 "));
    }
    /* Arming refuses an unknown mode and a late call. */
    {
        const int installed = fpcs.installed;
        fpcs.installed = 0;
        assert(!fpcs_arm(3));
        stats.issued = 5;
        assert(!fpcs_arm(FPCS_ON) && !strcmp(fpcs.why, "late"));
        fpcs.installed = installed;
        fpcs.why = "-";
    }
    fpcs.x4 = saved_x4;
    fpcs.universe = saved_universe;
    fpcs.none = saved_none;
    fpcs.mode = saved_mode;
    fpcs.back_update = saved_back;
    stats.issued = issued;
    fpcs.calls = fpcs.seated = fpcs.camera = fpcs.held = fpcs.first = fpcs.last = fpcs.at_update =
            fpcs.at_start = 0;
    puts("fpc seat: local camera held, actual seat preserved, observe and arming checks PASS");
}
/* On the image (9.00 or the hotfix, as mapped): the function's pin, each site's call of it
 * and the window around it (the answer goes to the controller's +0x2e0 in both), and both
 * sites patched to a stub and back. */
static void test_fpc_seat_native_image(const char *path) {
    unsigned char *const m = test_pmath_map(path);
    assert(fpcs_pins(m));
    {
        static const unsigned char update_use[3] = {0x0f, 0xb6, 0xd8},
                                   start_use[9] = {0x48, 0x8b, 0xcb, 0x88, 0x83, 0xe0, 0x02, 0x00, 0x00};
        assert(!memcmp(X4B(m, FPCS_SITE_UPDATE) + 5, update_use, 3) &&
               !memcmp(X4B(m, FPCS_SITE_START) + 5, start_use, 9));
    }
    /* a site that calls something else fails the pins */
    {
        unsigned char *const b = X4B(m, FPCS_SITE_START) + 1;
        const unsigned char was = *b;
        *b ^= 1;
        assert(!fpcs_pins(m));
        *b = was;
        assert(fpcs_pins(m));
    }
    /* the patch itself, by the code the arming runs: each call's rel32 lies inside one aligned
     * 16-byte block (vfunc 33's whole call does not: pview_cas refuses those 5 bytes), goes to a
     * stub and back, and the opcode and the bytes after stay */
    {
        unsigned char *const saved_base = pnat_base;
        unsigned char *const stub = X4B(m, FPCS_FN) + 0x1000;
        pnat_base = m;
        static const unsigned char call5[5] = {0xe8, 0, 0, 0, 0};
        assert(((FPCS_SITE_UPDATE + 4u) & ~15u) != (FPCS_SITE_UPDATE & ~15u) &&
               !pview_cas(FPCS_SITE_UPDATE, call5, call5, 5));
        for (unsigned i = 0; i < 2; i++) {
            const uint32_t site = fpcs_sites[i].site;
            unsigned char before[16], now[16];
            int32_t rel;
            memcpy(before, X4B(m, site) - 4, 16);
            assert(((site + 1u) & ~15u) == ((site + 4u) & ~15u));
            assert(!fpcs_site_set(i, stub, 0));
            assert(fpcs_site_set(i, stub, 1) && !fpcs_pins(m));
            memcpy(&rel, X4B(m, site) + 1, 4);
            memcpy(now, X4B(m, site) - 4, 16);
            assert(X4B(m, site)[0] == 0xe8 && X4B(m, site) + 5 + rel == stub && !memcmp(now, before, 5) &&
                   !memcmp(now + 9, before + 9, 7));
            assert(!fpcs_site_set(i, stub, 1));
            assert(fpcs_site_set(i, stub, 0) && !memcmp(X4B(m, site) - 4, before, 16));
        }
        assert(fpcs_pins(m));
        pnat_base = saved_base;
    }
    VirtualFree(m, 0, MEM_RELEASE);
    puts("fpc seat native image: the seated test's pin, its two calls (vfunc 33's and "
         "the first update's, each answer into +0x2e0) "
         "and their windows; a changed call refused; each call's rel32 inside one "
         "16-byte block, patched to a stub and back by "
         "the arming's own code (the whole 5-byte call of vfunc 33 crosses a block line: "
         "refused) PASS");
}
/* The external view's two calls in the walking update (players/camera/fpc_seat.h fpcx_*):
 * synthetic stand-in controllers, X4's 0x9fc0e0 substituted per 'client' (its own camera),
 * the slot's view through the real replay path (pview_replay -> vpl_external_view); the stub
 * run for real on an executable page; the cutscene guard. */
#include "x4/tests/test_keeps.h"
static unsigned char test_fpcx_camera;
static unsigned test_fpcx_camera_calls;
static unsigned char test_fpcx_x4(void) {
    ++test_fpcx_camera_calls;
    /* a function may leave anything in these */
    __asm__ volatile("movq $-1,%%rdx\n movq %%rdx,%%r8\n movq %%rdx,%%r9\n movq %%rdx,%%r10\n movq %%rdx,%%r11\n"
                     "pcmpeqd %%xmm0,%%xmm0\n movaps %%xmm0,%%xmm1\n movaps %%xmm0,%%xmm2\n"
                     "movaps %%xmm0,%%xmm3\n movaps %%xmm0,%%xmm4\n movaps %%xmm0,%%xmm5\n" ::
                             : "rdx", "r8", "r9", "r10", "r11", "xmm0", "xmm1", "xmm2", "xmm3", "xmm4", "xmm5");
    return test_fpcx_camera;
}
static void test_fpcx_replayed(unsigned char *fpc1, unsigned char *fpc2, unsigned char *fpc3) {
    /* tick 6706: slot 2's record says external (cockpit bit 0), slots 1 and 3 cockpit */
    stats.issued = 6706;
    pview_replay(1, 6706, 1, 1, 1.0f, 0);
    pview_replay(2, 6706, 1, 0, 1.0f, 0);
    pview_replay(3, 6706, 1, 1, 1.0f, 0);
    /* slot 2's own PC (its camera external) and another PC (camera in first person): both pause
     * slot 2's walk, both calls */
    for (unsigned client = 0; client < 2; client++) {
        test_fpcx_camera = client == 0;
        assert(fpcx_answer_from(fpc2, 0x1005) == 1 && fpcx_answer_from(fpc2, 0x2005) == 1);
        assert(fpcx_answer_from(fpc3, 0x2005) == 0 && fpcx_answer_from(fpc1, 0x2005) == 0);
    }
    assert(fpcx.calls == 8 && fpcx.yes == 4 && fpcx.local == 4 && fpcx.apart == 4 && fpcx.look == 2 &&
           fpcx.walk == 6 && fpcx.last == 6706 && fpcx.slot == 1);
    /* the local camera external, the slot's replayed view not: X4's own player (slot 1) and slot
     * 3 keep walking */
    stats.issued = 6707;
    pview_replay(1, 6707, 1, 1, 1.0f, 0);
    pview_replay(2, 6707, 1, 1, 1.0f, 0);
    pview_replay(3, 6707, 1, 1, 1.0f, 0);
    test_fpcx_camera = 1;
    assert(fpcx_answer_from(fpc1, 0x2005) == 0 && fpcx_answer_from(fpc2, 0x2005) == 0 &&
           fpcx_answer_from(fpc3, 0x1005) == 0 && fpcx.apart == 7 && fpcx.last == 6706);
    /* slot 1's own external view (its record): its controller pauses on every client */
    stats.issued = 6708;
    pview_replay(1, 6708, 1, 0, 1.0f, 0);
    test_fpcx_camera = 0;
    assert(fpcx_answer_from(fpc1, 0x2005) == 1 && fpcx_answer_from(fpc2, 0x2005) == 0 && fpcx.last == 6708);
}
static void test_fpcx_absent(unsigned char *fpc1, unsigned char *fpc2, unsigned char *fpc3) {
    /* no record of this tick (silent slot, before the first): neutral, not external */
    stats.issued = 6709;
    test_fpcx_camera = 1;
    assert(fpcx_answer_from(fpc2, 0x2005) == 0 && fpcx_answer_from(fpc1, 0x2005) == 0);
    /* a dead slot's record replays no view: not external */
    pview_replay(2, 6709, 0, 0, 0.0f, 0);
    assert(fpcx_answer_from(fpc2, 0x2005) == 0);
    /* without the stock view (another mode): never external */
    pview_replay(2, 6709, 1, 0, 1.0f, 0);
    assert(fpcx_answer_from(fpc2, 0x2005) == 1);
    pview_installed = 0;
    assert(fpcx_answer_from(fpc2, 0x2005) == 0);
    pview_installed = 1;
    /* observe: X4's answer (this camera), counted */
    fpcs.mode = FPCS_OBSERVE;
    test_fpcx_camera = 0;
    assert(fpcx_answer_from(fpc2, 0x2005) == 0);
    test_fpcx_camera = 1;
    assert(fpcx_answer_from(fpc3, 0x2005) == 1);
    fpcs.mode = FPCS_ON;
    /* inside another slot's scope: counted */
    {
        const LONG64 before = fpcx.scope;
        pstk_scope_slot = 3;
        (void)fpcx_answer_from(fpc2, 0x2005);
        assert(fpcx.scope == before + 1);
        (void)fpcx_answer_from(fpc3, 0x2005);
        assert(fpcx.scope == before + 1);
        pstk_scope_slot = 0;
    }
}
static void test_fpcx_stub(const unsigned char *fpc2, const unsigned char *fpc3) {
    /* the stub run for real, as at the call: it returns X4's way with the answer in al, and what X4 keeps in the
     * registers its own function does not write is still in them */
    unsigned char *page = VirtualAlloc(NULL, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(page);
    static const unsigned char head[5] = {0x48, 0x8b, 0xce, 0xff, 0x25};
    const void *target = (const void *)fpcx_entry;
    assert(fpcx_stub_write(page) == 17 && !memcmp(page, head, 5) && !memcmp(page + 5, "\0\0\0\0", 4) &&
           !memcmp(page + 9, &target, 8) && page[17] == 0xcc);
    FlushInstructionCache(GetCurrentProcess(), page, 4096);
    uint64_t before[TEST_KEEPS], regs[TEST_KEEPS];
    test_keeps_fill(before);
    test_keeps_fill(regs);
    stats.issued = 6710;
    pview_replay(2, 6710, 1, 0, 1.0f, 0);
    pview_replay(3, 6710, 1, 1, 1.0f, 0);
    test_fpcx_camera = 0;
    const LONG64 look = fpcx.look;
    const unsigned calls = test_fpcx_camera_calls;
    /* all but rcx: that one X4's function takes */
    const size_t kept = sizeof(regs) - sizeof(*regs);
    assert((unsigned char)test_keeps_drive(page, fpc2, regs) == 1 && fpcx.slot == 2);
    assert(!memcmp(regs + 1, before + 1, kept));
    assert((unsigned char)test_keeps_drive(page, fpc3, regs) == 0 && fpcx.slot == 3);
    assert(!memcmp(regs + 1, before + 1, kept));
    assert(fpcx.look == look + 2 && test_fpcx_camera_calls == calls + 2);
    VirtualFree(page, 0, MEM_RELEASE);
}
static void test_fpcx_cut(void) {
    /* the cutscene guard: once per tick while a cutscene camera is set and a slot walks */
    {
        static unsigned char manager[0x100];
        unsigned char *mp = manager;
        unsigned char *const volatile cut = mp;
        void *camera = manager;
        int walking[PILOT_SLOTS + 1];
        for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
            walking[k] = pfslots[k].walking;
            pfslots[k].walking = 0;
        }
        fpcs.installed = 1;
        fpcx.cutscene = (unsigned char *const volatile *)&cut;
        fpcx.cut_tick = UINT64_MAX;
        pfslots[2].walking = 1;
        pfoot_on = 0;
        memset(manager, 0, sizeof(manager));
        stats.issued = 7000;
        fpcx_cut_guard();
        assert(fpcx.cut == 0);
        memcpy(manager + FPCX_CUT_CAMERA, &camera, 8);
        fpcx_cut_guard();
        assert(fpcx.cut == 0);
        stats.issued = 7001;
        fpcx_cut_guard();
        fpcx_cut_guard();
        assert(fpcx.cut == 1 && fpcx.cut_mask == 2);
        pfoot_on = 1;
        stats.issued = 7002;
        fpcx_cut_guard();
        assert(fpcx.cut == 2 && fpcx.cut_mask == 3);
        pfslots[2].walking = 0;
        pfoot_on = 0;
        stats.issued = 7003;
        fpcx_cut_guard();
        assert(fpcx.cut == 2);
        fpcs.installed = 0;
        pfslots[2].walking = 1;
        stats.issued = 7004;
        fpcx_cut_guard();
        assert(fpcx.cut == 2);
        {
            char row[512];
            assert(fpcs_status(row, sizeof(row)) && strstr(row, " ext=") &&
                   strstr(row, " cut=2/3 intact=1 "));
        }
        for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
            pfslots[k].walking = walking[k];
        }
    }
}
static void test_fpc_external(void) {
    const fpcs_fn saved_x4 = fpcx.x4;
    const int saved_mode = fpcs.mode, saved_installed = fpcs.installed, saved_armed = pnat_armed,
              saved_view = pview_installed;
    const unsigned saved_pmode = pnat_mode, saved_count = pilot_slot_count, saved_scope = pstk_scope_slot;
    const uint64_t issued = stats.issued;
    const uintptr_t saved_back = fpcx.back_walk;
    const DWORD saved_ui = ui_thread;
    unsigned char *const saved_fpc2 = pfslots[2].fpc, *const saved_fpc3 = pfslots[3].fpc;
    const int saved_foot = pfoot_on;
    unsigned char *const volatile *const saved_cut = fpcx.cutscene;
    static unsigned char fpc1[0x300], fpc2[0x300], fpc3[0x300];
    pnat_armed = 1;
    pnat_mode = PNAT_MODE_STOCK;
    pview_installed = 1;
    pilot_slot_count = 3;
    pstk_scope_slot = 0;
    ui_thread = GetCurrentThreadId();
    pfslots[2].fpc = fpc2;
    pfslots[3].fpc = fpc3;
    fpcx.x4 = test_fpcx_x4;
    fpcx.back_walk = 0x2005;
    fpcs.mode = FPCS_ON;
    fpcx.calls = fpcx.yes = fpcx.local = fpcx.apart = fpcx.look = fpcx.walk = fpcx.scope = fpcx.last =
            fpcx.cut = 0;
    fpcx.slot = fpcx.cut_mask = 0;
    assert(fpcx_slot_of(fpc2) == 2 && fpcx_slot_of(fpc3) == 3 && fpcx_slot_of(fpc1) == 1 &&
           fpcx_slot_of(NULL) == 1);
    test_fpcx_replayed(fpc1, fpc2, fpc3);
    test_fpcx_absent(fpc1, fpc2, fpc3);
    test_fpcx_stub(fpc2, fpc3);
    test_fpcx_cut();
    fpcx.x4 = saved_x4;
    fpcs.mode = saved_mode;
    fpcs.installed = saved_installed;
    pnat_armed = saved_armed;
    pview_installed = saved_view;
    pnat_mode = saved_pmode;
    pilot_slot_count = saved_count;
    pstk_scope_slot = saved_scope;
    stats.issued = issued;
    fpcx.back_walk = saved_back;
    ui_thread = saved_ui;
    pfslots[2].fpc = saved_fpc2;
    pfslots[3].fpc = saved_fpc3;
    pfoot_on = saved_foot;
    fpcx.cutscene = saved_cut;
    fpcx.cut_tick = UINT64_MAX;
    fpcx.calls = fpcx.yes = fpcx.local = fpcx.apart = fpcx.look = fpcx.walk = fpcx.scope = fpcx.last =
            fpcx.cut = 0;
    fpcx.slot = fpcx.cut_mask = 0;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        InterlockedExchange64(&pview_state[i], 0);
    }
    puts("fpc external view: replayed look and walk, observe, callable stub and cutscene guard PASS");
}
/* On the image (9.00 or the hotfix): X4's function, the controller kept in rsi, both calls
 * with their windows; a changed call refused; each rel32 inside one 16-byte block, patched to
 * a stub and back by the arming's own code. */
static void test_fpc_external_native_image(const char *path) {
    unsigned char *const m = test_pmath_map(path);
    assert(fpcx_pins(m));
    assert(X4B(m, FPCX_SITE_LOOK)[0] == 0xe8 && X4B(m, FPCX_SITE_WALK)[0] == 0xe8);
    {
        unsigned char *const b = X4B(m, FPCX_SITE_WALK) + 2;
        const unsigned char was = *b;
        *b ^= 1;
        assert(!fpcx_pins(m));
        *b = was;
        assert(fpcx_pins(m));
    }
    {
        unsigned char *const b = X4B(m, FPCX_RSI) + 2;
        const unsigned char was = *b;
        *b ^= 1;
        assert(!fpcx_pins(m));
        *b = was;
        assert(fpcx_pins(m));
    }
    {
        unsigned char *const saved_base = pnat_base;
        unsigned char *const stub = X4B(m, FPCX_FN) + 0x1040;
        pnat_base = m;
        for (unsigned i = 0; i < 2; i++) {
            const uint32_t site = fpcx_sites[i].site;
            unsigned char before[16], now[16];
            int32_t rel;
            memcpy(before, X4B(m, site) - 4, 16);
            assert(((site + 1u) & ~15u) == ((site + 4u) & ~15u));
            assert(!fpcx_site_set(i, stub, 0));
            assert(fpcx_site_set(i, stub, 1) && !fpcx_pins(m));
            memcpy(&rel, X4B(m, site) + 1, 4);
            memcpy(now, X4B(m, site) - 4, 16);
            assert(X4B(m, site)[0] == 0xe8 && X4B(m, site) + 5 + rel == stub && !memcmp(now, before, 5) &&
                   !memcmp(now + 9, before + 9, 7));
            assert(!fpcx_site_set(i, stub, 1));
            assert(fpcx_site_set(i, stub, 0) && !memcmp(X4B(m, site) - 4, before, 16));
        }
        assert(fpcx_pins(m));
        pnat_base = saved_base;
    }
    test_walker_floor_native_image(m);
    VirtualFree(m, 0, MEM_RELEASE);
    puts("fpc external native image: IsExternalViewActive's pin, mov rsi,rcx, its two "
         "calls in the walking update (the look "
         "step's gate, the walk's) and their windows; a changed call or register "
         "refused; each rel32 patched to a stub and back PASS");
}

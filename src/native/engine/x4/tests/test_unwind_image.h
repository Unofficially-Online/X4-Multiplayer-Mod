/* x4/unwind.h on the native image for the stubs no other image test arms: each module's own stub writer on a page
 * near the mapped image and its own registration; unwind_added_hook (x4/tests/test_unwind.h) checks every entry's ops
 * against the bytes and each call's frame against X4's own unwind at the site. */
static unsigned char *test_unwind_near_page(const unsigned char *at, size_t size) {
    const uintptr_t base = (uintptr_t)at & ~(uintptr_t)0xffff;
    for (uintptr_t d = 0x10000; d < 0x60000000; d += 0x10000) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? base - d : base + d), size,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
            if (p) {
                return p;
            }
        }
    }
    return NULL;
}
static unsigned test_unwind_arenas(void) {
    unsigned n = 0;
    for (unsigned i = 0; i < UNWIND_ARENAS; i++) {
        n += unwind_arenas[i].at != NULL;
    }
    return n;
}
static void test_unwind_native_image(const char *path) {
    unsigned char *const prior = image, *const prior_pnat = pnat_base, *const prior_thunk = thunk;
    unsigned char *const prior_ll = ll_page, *const prior_oc = oc_page, *const prior_po = po_page,
                         *const prior_patk = patk_page, *const prior_pview = pview_page,
                         *const prior_mpp = mpp_page, *const prior_pss = pss_page,
                         *const prior_slotw = slotw.page;
    image = test_pmath_map(path);
    pnat_base = image;
    unsigned char *page = test_unwind_near_page(X4P(0x1000000u), 0x4000);
    assert(page);
    const size_t room = 0x4000;
    /* loadout order's detours, the equipment walk's groups, order canon's less stub, pick order's entries,
     * pilot attack's decision */
    memset(page, 0xcc, room);
    ll_page = page;
    ll_write_code();
    const int first = ll_unwind();
    unsigned arenas = 0;
    for (unsigned i = 0; i < UNWIND_ARENAS; i++) {
        arenas += unwind_arenas[i].at != NULL;
    }
    printf("unwind: %u of %u arenas and %ld of %u entries in use by the tests before%s%s\n", arenas, UNWIND_ARENAS,
           (long)unwind_entry_count, UNWIND_ENTRIES, first ? "" : ", refused: ", first ? "" : unwind_why);
    assert(first);
    unwind_page_free(page, room);
    memset(page, 0xcc, room);
    slotw.page = page;
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        slotw_name_write(slotw_name_stub(i), i);
    }
    assert(slotw_name_unwind());
    unwind_page_free(page, room);
    memset(page, 0xcc, room);
    oc_page = page;
    oc_write_code();
    assert(oc_unwind());
    unwind_page_free(page, room);
    memset(page, 0xcc, room);
    po_page = page;
    for (unsigned i = 0; i < PO_TARGETS; i++) {
        po_write_stub(po_page + PO_STUB * i, i);
    }
    assert(po_unwind());
    unwind_page_free(page, room);
    memset(page, 0xcc, room);
    patk_page = page;
    patk_write_stub(patk_page);
    assert(patk_unwind());
    unwind_page_free(page, room);
    /* the player settings' entries */
    memset(page, 0xcc, room);
    pss_page = page;
    for (unsigned h = 0; h < PSS_HOOKS; h++) {
        pss_write_stub(pss_page + PSS_STUB * h, h);
    }
    assert(pss_unwind());
    unwind_page_free(page, room);
    /* the stock view's trampolines */
    memset(page, 0xcc, room);
    pview_page = page;
    for (unsigned i = 0; i < PVIEW_SITES; i++) {
        pview_write_tramp(i, pview_tramp(i));
    }
    assert(pview_unwind());
    unwind_page_free(page, room);
    /* the slots' page sound stubs at each of their sites (the sound start's entry, the computer's engaged post, the full
     * screen end, its done and its listener, the voice's play) */
    {
        static const struct {
            unsigned site;
            int at_entry;
        } sites[] = {
                {PRES_SOURCE, 1}, {PVEHK_COMPUTER_ENGAGED, 0}, {MFS_DONE_SITE, 0}, {MFS_LISTENER_SITE, 0}};
        memset(page, 0xcc, room);
        for (unsigned i = 0; i < sizeof(sites) / sizeof(*sites); i++) {
            unsigned char *at = page + i * PSND_STUB_ROOM;
            const unsigned n = psnd_stub(at, PSND_STUB_ROOM, NULL, 0, (const void *)pres_source_rule,
                                         PSND_OUT_NONE, sites[i].at_entry, NULL, 0, X4P(sites[i].site) + 8);
            assert(n && psnd_unwind(sites[i].site, at, n, sites[i].at_entry));
        }
        unsigned char *at = page + 4 * PSND_STUB_ROOM;
        unsigned n = mfs_leave_stub(at, PSND_STUB_ROOM);
        assert(n && psnd_unwind(MFS_LEAVE_SITE, at, n, 0));
        at = page + 5 * PSND_STUB_ROOM;
        n = pres_play_stub(at, PSND_STUB_ROOM, (const void *)pres_play_rule, X4P(PRES_PLAY_CALL),
                           X4P(PRES_PLAY_AFTER));
        assert(n && psnd_unwind(PRES_PLAY_SITE, at, n, 0));
        unwind_page_free(page, room);
    }
    /* mission owners' schedule branch; the NPC speech deadline and ready stubs (the thunk page's) */
    memset(page, 0xcc, room);
    mpp_page = page;
    mpp_sched_branch_stub(mpp_page + MPP_SCHED_STUBS);
    assert(mpp_sched_unwind());
    unwind_page_free(page, room);
    memset(page, 0xcc, room);
    assert(npc_deadline_stub(page, 320, (void *)npc_deadline_route, X4P(0x563e93), X4P(0x563f71),
                             X4P(0x563f58)) == 247 &&
           npc_deadline_unwind(page));
    assert(npc_ready_stub(page + 0x200, 320, (void *)npc_ready_observe, X4P(0x563fbc)) == 144 &&
           npc_ready_unwind(page + 0x200));
    unwind_page_free(page, room);
    static const char *const names[] = {
            "loadout_order",         "order_canon",        "pick_order",
            "pilot_attack",          "pilot_attack_boost", "pilot_stock_view",
            "slots page sound stub", "player_settings",    "mission_owners schedule",
            "npc_deadline",          "npc_ready",          "slot_walk names"};
    for (unsigned i = 0; i < sizeof(names) / sizeof(*names); i++) {
        if (test_unwind_checked(names[i]) <= 0) {
            printf("unwind: %s not checked, why=%s entries=%ld arenas=%u\n", names[i], unwind_why,
                   (long)unwind_entry_count, test_unwind_arenas());
            assert(0);
        }
    }
    VirtualFree(page, 0, MEM_RELEASE);
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    pnat_base = prior_pnat;
    thunk = prior_thunk;
    ll_page = prior_ll;
    oc_page = prior_oc;
    po_page = prior_po;
    patk_page = prior_patk;
    pview_page = prior_pview;
    mpp_page = prior_mpp;
    pss_page = prior_pss;
    slotw.page = prior_slotw;
    puts("unwind native image: loadout, order canon, pick order, pilot attack, player settings, stock view, the sound stubs, mission schedule, NPC "
         "deadline and ready stubs unwind as X4's frames at their sites PASS");
}

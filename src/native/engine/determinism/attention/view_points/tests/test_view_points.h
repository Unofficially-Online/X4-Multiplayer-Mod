/* native_gate_view_points: per-viewpoint evaluation, observe, nesting, foreign
 * threads, latch and refresh, patch CAS/rollback, checks and the pinned build. */
/* Slots 688 and 689 as the tests' objects answer them. */
static uint8_t test_vp_now, test_vp_stored;
static uint8_t test_vp_active_at(void *object, int level, int picture) {
    (void)object;
    assert(level >= 0 && !picture);
    return test_vp_now;
}
static uint8_t test_vp_stored_active(void *object, int level, int picture) {
    (void)object;
    assert(level >= 0 && !picture);
    return test_vp_stored;
}
static DWORD WINAPI test_vp_foreign_end(LPVOID object) {
    return view_active_answer(x4_component_from_pointer(object), 6, 0);
}
typedef struct {
    void **vtable;
    uint64_t id;
    unsigned char pad[0x60];
    void *parent;
    unsigned char rest[0x180]; /* include attention at +0x1ec */
} test_vp_object;
static void *test_vp_vtable[704];
static unsigned char test_vp_universe[0x400];
static test_vp_object test_vp_a, test_vp_b, test_vp_player, test_vp_zone, test_vp_zone2, test_vp_root,
        test_vp_outer, test_vp_inner, test_vp_sector2;
static unsigned test_vp_calls, test_vp_shadow_seen, test_vp_refreshed;
static void *test_vp_refresh_log[16];
static int test_vp_native(void *object) {
    ++test_vp_calls;
    unsigned char *universe =
            *(unsigned char **)(view_page + VIEW_PAGE_UNIVERSE); /* what the rewritten loads read */
    if (object == &test_vp_outer) {
        assert(universe == view_page + VIEW_PAGE_SHADOW);
        int inner = view_attention(x4_component_from_pointer(&test_vp_inner));
        assert(inner == 9);
        assert(*(unsigned char **)(view_page + VIEW_PAGE_UNIVERSE) ==
               view_page + VIEW_PAGE_SHADOW); /* nesting keeps the outer shadow */
    }
    void *player = *(void **)(universe + 0x230);
    if (universe == test_vp_universe) {
        return *(uint64_t *)(universe + 0x3c0) ? 10 : 3; /* camera result */
    }
    assert(universe == view_page + VIEW_PAGE_SHADOW && !*(uint64_t *)(universe + 0x3c0) &&
           !*(void **)(universe + 0x3d0));
    ++test_vp_shadow_seen;
    return player == &test_vp_a ? 9 : player == &test_vp_b ? 7 : player == NULL ? 2 : 4;
}
static struct {
    test_vp_object far_object, room, walker;
} test_vp_guest;
static int test_vp_far_is_ship;
static int test_vp_is_a(void *object, int cls) {
    if (cls == X4_CLASS_ID_CONTAINER) {
        return object == &test_vp_guest.far_object || object == &test_vp_a || object == &test_vp_b;
    }
    if (cls == X4_CLASS_ID_SHIP) {
        return test_vp_far_is_ship && object == &test_vp_guest.far_object;
    }
    if (cls == 0x58) {
        return object == &test_vp_root || object == &test_vp_sector2;
    }
    return cls == 0x6d && (object == &test_vp_zone || object == &test_vp_zone2);
}
/* The scenes' function as the latch calls it: when, and how many refreshes had run by then. */
static struct {
    unsigned calls, refreshed;
    uint64_t tick;
    int hold_on;
} test_vp_scene;
static void test_vp_before(uint64_t tick) {
    ++test_vp_scene.calls;
    test_vp_scene.tick = tick;
    test_vp_scene.refreshed = test_vp_refreshed;
}
/* The refresh hold as the scenes' group answers it (1: its zone slot not ours yet). */
static int test_vp_hold(void) {
    return test_vp_scene.hold_on;
}
static void test_vp_set_attention(x4_component handle, int level) {
    void *object = x4_component_pointer(handle);
    assert(level == 1);
    if (test_vp_refreshed < 16) {
        test_vp_refresh_log[test_vp_refreshed] = object;
    }
    ++test_vp_refreshed;
}
/* Zones linked to a zone, as X4's camera handler (slot 366) asks them: in the links' order, then the zone itself. While it
 * runs for the latch every question keeps the old level and evaluates nothing. */
static test_vp_object test_vp_near[3];
static int *test_vp_level(void *object) {
    return (int *)((unsigned char *)object + 0x1ec);
}
static void test_vp_camera_entered(void *zone, void *entered) {
    void *asked[] = {&test_vp_near[2], &test_vp_near[0], &test_vp_near[2], &test_vp_near[1], zone};
    assert(zone == entered);
    for (unsigned i = 0; i < sizeof(asked) / sizeof(*asked); i++) {
        const unsigned calls = test_vp_calls;
        assert(view_attention(x4_component_from_pointer(asked[i])) == *test_vp_level(asked[i]) &&
               test_vp_calls == calls);
    }
}
static void test_vp_raise(x4_component handle, int level) {
    test_vp_set_attention(handle, level);
    if (x4_component_pointer(handle) == &test_vp_near[0] || x4_component_pointer(handle) == &test_vp_near[2]) {
        *test_vp_level(x4_component_pointer(handle)) = 7;
    }
}
static DWORD WINAPI test_vp_foreign(LPVOID object) {
    return (DWORD)view_attention(x4_component_from_pointer(object));
}
static void test_vp_objects(void) {
    test_vp_vtable[703] = (void *)test_vp_native;
    test_vp_vtable[0x11e8 / 8] = (void *)test_vp_is_a;
    test_vp_object *all[] = {&test_vp_a,    &test_vp_b,     &test_vp_player, &test_vp_zone,   &test_vp_zone2,
                             &test_vp_root, &test_vp_outer, &test_vp_inner,  &test_vp_sector2};
    for (unsigned i = 0; i < sizeof(all) / sizeof(*all); i++) {
        memset(all[i], 0, sizeof(test_vp_object));
        all[i]->vtable = test_vp_vtable;
        all[i]->id = 0x100 + i;
    }
    test_vp_a.parent = &test_vp_zone;
    test_vp_b.parent = &test_vp_zone;
    test_vp_zone.parent = &test_vp_root;
    test_vp_zone2.parent = &test_vp_root;
    ((unsigned char *)&test_vp_a)[0xd1] = 1;
    ((unsigned char *)&test_vp_zone)[0xd1] = 1;
    ((unsigned char *)&test_vp_zone2)[0xd1] = 1;
    memset(test_vp_universe, 0, sizeof(test_vp_universe));
    *(void **)(test_vp_universe + 0x230) = &test_vp_player;
    *(uint64_t *)(test_vp_universe + 0x3c0) = 1;
    *(void **)(X4P(X4_RVA_UNIVERSE_INSTANCE)) = test_vp_universe;
}
/* Tests: the module forgets its sites (as a fresh gate would), without touching X4's bytes. */
static void view_points_test_forget_sites(void) {
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        if (view_loads[i].installed) {
            x4_patch_forget(&view_loads[i]);
        }
    }
    if (view_slot_call.installed) {
        x4_patch_forget(&view_slot_call);
    }
    if (view_active_call.installed) {
        x4_patch_forget(&view_active_call);
    }
}
static void test_vp_reset(void) {
    view_mode = VIEW_OFF;
    view_installed = view_points_arming.restored = view_points_arming.patched = 0;
    view_active = 0;
    view_failures = 0;
    view_points_arming.foreign = 0;
    view_points_arming.stage = "idle";
    view_tick = UINT64_MAX;
    view_points_counts.calls = 0;
    view_points_counts.evaluations = 0;
    view_points_counts.differ = 0;
    view_points_counts.first_differ = 0;
    view_points_counts.refreshes = 0;
    view_points_counts.latches = 0;
    view_points_counts.unreadable = 0;
    view_latched = view_count = view_points_latched.previous_count = view_points_latched.source = 0;
    view_depth = 0;
    memset(view_points, 0, sizeof(view_points));
    memset(view_points_latched.previous, 0, sizeof(view_points_latched.previous));
    memset(view_points_latched.previous_zone, 0, sizeof(view_points_latched.previous_zone));
    memset(view_points_latched.previous_zone_id, 0, sizeof(view_points_latched.previous_zone_id));
    view_points_refresh.sector_moves = 0;
    view_before_refresh = NULL;
    view_points_test_forget_sites();
    if (view_page) {
        memset(view_page, 0, VIEW_PAGE_SHADOW + VIEW_SHADOW_SIZE);
        *(uint64_t *)(view_page + VIEW_PAGE_UNIVERSE) = (uint64_t)(uintptr_t)test_vp_universe;
    }
}
/* The page as view_arm fills it: X4's two rewritten calls find our two answers. */
static void test_vp_page_answers(void) {
    void *entry = (void *)view_attention;
    memcpy(view_page + VIEW_PAGE_CALL, &entry, 8);
    entry = (void *)view_active_answer;
    memcpy(view_page + VIEW_PAGE_ACTIVE, &entry, 8);
}
static void test_vp_write_original_sites(void) {
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        unsigned char *p = X4P(x4_attention_universe_loads[i].rva);
        p[0] = 0x48;
        p[1] = 0x8b;
        p[2] = x4_attention_universe_loads[i].modrm;
        view_sites_aim();
        memcpy(p + 3, view_loads[i].original + 3, 4);
    }
    memcpy(X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL), x4_component_set_attention_slot_call_original, 6);
    memcpy(X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL), x4_component_set_attention_active_call_original, 6);
}
static void test_view_points(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    unsigned saved_pilots = pilot_slot_count;
    if (!view_page) {
        view_page = view_page_near();
    }
    assert(view_page);
    if (!view_lock_ready) {
        InitializeCriticalSection(&view_lock);
        view_lock_ready = 1;
    }
    test_vp_objects();
    test_vp_reset();
    ui_thread = GetCurrentThreadId();
    stats.issued = 4;
    /* Inactive: the live universe (camera result), nothing counted. */
    assert(view_attention(x4_component_from_pointer(&test_vp_a)) == 10 && !view_points_counts.calls &&
           !test_vp_shadow_seen);
    /* Active before the first latch: the live player object is the viewpoint. */
    view_mode = VIEW_PLAYERS;
    view_active = 1;
    test_vp_calls = 0;
    assert(view_attention(x4_component_from_pointer(&test_vp_a)) == 4 && view_points_counts.calls == 1 &&
           view_points_counts.evaluations == 1 && test_vp_calls == 1);
    assert(*(unsigned char **)(view_page + VIEW_PAGE_UNIVERSE) == test_vp_universe &&
           !*(void **)(view_page + VIEW_PAGE_SHADOW + 0x230));
    /* Latched viewpoints: one evaluation each, highest level wins; none: no viewer. */
    view_latched = 1;
    view_count = 2;
    view_points[0] = x4_component_from_pointer(&test_vp_b);
    view_points[1] = x4_component_from_pointer(&test_vp_a);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 9 &&
           view_points_counts.evaluations == 3);
    view_count = 0;
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 2 &&
           view_points_counts.evaluations == 4);
    view_count = 1;
    view_points[0] = x4_component_from_pointer(&test_vp_b);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 7);
    /* Nested SetAttention inside an evaluation keeps the outer shadow. */
    view_count = 1;
    view_points[0] = x4_component_from_pointer(&test_vp_a);
    assert(view_attention(x4_component_from_pointer(&test_vp_outer)) == 9);
    assert(*(unsigned char **)(view_page + VIEW_PAGE_UNIVERSE) == test_vp_universe && !view_depth);
    assert(view_points_counts.frame_calls == 6 && view_points_counts.frame_levels[4] == 1 &&
           view_points_counts.frame_levels[9] == 3 && view_points_counts.frame_levels[2] == 1 &&
           view_points_counts.frame_levels[7] == 1);
    /* Observe: the camera result is returned, differences counted. */
    view_mode = VIEW_OBSERVE;
    stats.issued = 5;
    view_points[0] = x4_component_from_pointer(&test_vp_b);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 10 && view_points_counts.differ == 1 &&
           view_points_counts.first_differ == 5 && view_points_counts.frame_differ == 1 &&
           view_points_counts.frame_calls == 1);
    *(uint64_t *)(test_vp_universe + 0x3c0) = 0;
    view_points[0] = x4_component_from_pointer(&test_vp_player);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 3 &&
           view_points_counts.differ == 2); /* 4 vs 3 */
    *(uint64_t *)(test_vp_universe + 0x3c0) = 1;
    view_mode = VIEW_PLAYERS;
    /* Off the MoveWorker: evaluated alike under the lock, and counted. */
    HANDLE h = CreateThread(NULL, 0, test_vp_foreign, &test_vp_zone, 0, NULL);
    assert(h);
    WaitForSingleObject(h, 5000);
    DWORD code = 0;
    GetExitCodeThread(h, &code);
    CloseHandle(h);
    assert(code == 4 && view_points_arming.foreign == 1);
    view_points_arming.foreign = 0;
    /* Latch: resolved slot ships in slot order; refresh on change only. */
    view_set_attention_override = test_vp_set_attention;
    test_vp_refreshed = 0;
    view_latched = 0;
    view_count = 0;
    pilot_slot_count = 2;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].resolved = 1;
    pilot_slots[0].object = (unsigned char *)&test_vp_a;
    pilot_slots[0].runtime = test_vp_a.id;
    pilot_slots[1].resolved = 0;
    pilot_slots[1].object = (unsigned char *)&test_vp_b;
    pilot_slots[1].runtime = test_vp_b.id;
    assert(!view_frame(5)); /* not installed */
    view_failures = 0;
    view_installed = 1;
    stats.active = 1;
    assert(!view_frame(4) && view_failures == 1);
    view_failures = 0; /* tick must be the admitted one */
    assert(view_frame(5) && view_latched && view_count == 1 &&
           x4_component_pointer(view_points[0]) == &test_vp_a && view_points_latched.source == 1 &&
           x4_component_pointer(view_points_latched.previous_zone[0]) == &test_vp_zone);
    assert(test_vp_refreshed == 2 && test_vp_refresh_log[0] == &test_vp_a &&
           test_vp_refresh_log[1] == &test_vp_zone); /* root has no own attention */
    stats.issued = 6;
    assert(view_frame(6) && test_vp_refreshed == 2);   /* unchanged: no refresh */
    pilot_slots[1].resolved = 1;
    stats.issued = 7;
    assert(view_frame(7) && view_count == 2 &&
           test_vp_refreshed == 2 + 2 + 3); /* old A chain, new A and B chains */
    test_vp_a.parent = &test_vp_zone2;
    stats.issued = 8;
    assert(view_frame(8) && x4_component_pointer(view_points_latched.previous_zone[0]) == &test_vp_zone2 &&
           test_vp_refreshed > 7);
    /* A view point in another sector than at the last latch, with the scenes' function set: the function runs before
     * any refresh, the zone it left is refreshed first (its sector is no ancestor of the view point any more), then
     * the chains as always. The same sector, or no function: neither. */
    {
        assert(!view_points_refresh.sector_moves &&
               view_points_latched.previous_zone_id[0] == test_vp_zone2.id);
        test_vp_a.parent = &test_vp_zone;
        assert(view_frame(8) && !view_points_refresh.sector_moves); /* zone2 -> zone, both under the root */
        test_vp_zone2.parent = &test_vp_sector2;
        view_before_refresh = test_vp_before;
        test_vp_refreshed = 0;
        test_vp_scene.calls = 0;
        test_vp_a.parent = &test_vp_zone2;
        assert(view_frame(8)); /* into sector 2 */
        assert(test_vp_scene.calls == 1 && test_vp_scene.tick == 8 && !test_vp_scene.refreshed &&
               view_points_refresh.sector_moves == 1);
        assert(test_vp_refresh_log[0] == &test_vp_zone && test_vp_refresh_log[1] == &test_vp_a &&
               test_vp_refresh_log[2] == &test_vp_zone2);
        assert(view_frame(8) && test_vp_scene.calls == 1 &&
               view_points_refresh.sector_moves == 1); /* unchanged: nothing */
        view_before_refresh = NULL;
        test_vp_refreshed = 0;
        test_vp_a.parent = &test_vp_zone;
        assert(view_frame(8) && view_points_refresh.sector_moves == 1 &&
               test_vp_refresh_log[0] == &test_vp_a); /* back, no function */
        /* A zone that is gone (its ID is another's now) is not touched. */
        view_before_refresh = test_vp_before;
        test_vp_zone.id += 0x1000;
        test_vp_refreshed = 0;
        test_vp_a.parent = &test_vp_zone2;
        assert(view_frame(8) && test_vp_scene.calls == 2 && view_points_refresh.sector_moves == 1 &&
               test_vp_refresh_log[0] == &test_vp_a);
        test_vp_zone.id -= 0x1000;
        view_before_refresh = NULL;
        test_vp_zone2.parent = &test_vp_root;
        assert(view_frame(8));
    }
    /* The zones beside the one a view point comes into are asked too: each once, in the order of their runtime IDs, behind
     * the chains; not the zone itself, nor one that keeps no level of its own. */
    {
        for (unsigned i = 0; i < 3; i++) {
            test_vp_near[i].vtable = test_vp_vtable;
            test_vp_near[i].id = i == 2 ? 0x2ff : 0x300 + i;
            ((unsigned char *)&test_vp_near[i])[0xd1] = i != 1;
            *test_vp_level(&test_vp_near[i]) = i == 2 ? 6 : 5;
        }
        char text[1600];
        test_vp_vtable[X4_SLOT_COMPONENT_CAMERA_ENTERED] = (void *)test_vp_camera_entered;
        view_set_attention_override = test_vp_raise;
        test_vp_refreshed = 0;
        assert(view_frame(8) && !test_vp_refreshed); /* nobody moved */
        test_vp_a.parent = &test_vp_zone;
        assert(view_frame(8) && test_vp_refreshed == 6 + 2 && test_vp_refresh_log[5] == &test_vp_zone &&
               test_vp_refresh_log[6] == &test_vp_near[2] && test_vp_refresh_log[7] == &test_vp_near[0]);
        assert(view_status(text, sizeof(text)) && strstr(text, " neighbours=1/2/1/0@8:300:5:7"));
        /* A refresh that was held asks for every view point's zone when it is made. */
        view_refresh_hold = test_vp_hold;
        test_vp_scene.hold_on = 1;
        test_vp_refreshed = 0;
        test_vp_a.parent = &test_vp_zone2;
        assert(view_frame(8) && !test_vp_refreshed);
        test_vp_scene.hold_on = 0;
        assert(view_frame(8) && test_vp_refreshed);
        assert(view_status(text, sizeof(text)) && strstr(text, " neighbours=3/4/1/0@8:300:5:7"));
        view_refresh_hold = NULL;
        view_refresh_holds = 0;
        view_set_attention_override = test_vp_set_attention;
        test_vp_vtable[X4_SLOT_COMPONENT_CAMERA_ENTERED] = NULL;
        assert(view_frame(8));
    }
    pilot_slots[1].runtime = 0x999;
    unsigned before = test_vp_refreshed;
    stats.issued = 9;
    assert(view_frame(9) && view_count == 1 && view_points_counts.unreadable == 1 &&
           test_vp_refreshed > before); /* a mismatched slot is skipped */
    /* A dead slot (players/slots/pilot_death.h: not resolved, no object) is no viewpoint, nor a seat of its alone (the death module
     * has it in no suit here: below for one that is), and the latch reads the slots only: the client's own slot and what it
     * presents change nothing (missile1: viewpoints=1 ids=1658d6 on both clients from slot 2's death on;
     * reports/LOCKSTEP-SUIT-VIEW-20261101.txt). */
    {
        unsigned saved_slot = stats.slot, saved_pres = pres_slot;
        pslot_slot saved_seat = pslots[2];
        void *sets[2][VIEW_MAX];
        unsigned counts[2];
        pilot_slots[1].runtime = test_vp_b.id;
        pilot_slots[1].resolved = 0;
        pilot_slots[1].object = NULL;
        pilot_slots[1].dead = 1;
        for (unsigned client = 0; client < 2; client++) {
            stats.slot = client + 1;
            pres_slot = client ? 2u : 0u;
            memset(&pslots[2], 0, sizeof(pslots[2]));
            if (client) {
                pslots[2].seated = 1;
                pslots[2].roomless = 1;
                pslots[2].ship = pslots[2].room = (unsigned char *)&test_vp_b;
            } /* seated in its suit */
            assert(view_frame(9));
            counts[client] = view_count;
            memcpy(sets[client], view_points, sizeof(view_points));
        }
        assert(counts[0] == 1 && counts[1] == 1 && sets[0][0] == &test_vp_a && sets[1][0] == &test_vp_a &&
               view_points_counts.unreadable == 1);
        stats.slot = saved_slot;
        pres_slot = saved_pres;
        pslots[2] = saved_seat;
        pilot_slots[1].dead = 0;
    }
    /* #111: a dead slot 2..N seated in its own spacesuit has that suit as its view point (slots 2, 3 and 8), in slot order, the
     * same whichever client latches; waiting without its suit, or the death module off, it has none; alive again, its ship. */
    {
        int saved_armed = pdeath_armed;
        static pdeath_slot saved_death[PILOT_SLOTS];
        static pslot_slot saved_seats[PILOT_SLOTS + 1];
        memcpy(saved_death, pdeath_slots, sizeof(saved_death));
        memcpy(saved_seats, pslots, sizeof(saved_seats));
        unsigned saved_slot = stats.slot, saved_pres = pres_slot;
        const unsigned slots[3] = {2, 3, 8};
        pilot_slot_count = 8;
        memset(pilot_slots, 0, sizeof(pilot_slots));
        pilot_slots[0].resolved = 1;
        pilot_slots[0].object = (unsigned char *)&test_vp_a;
        pilot_slots[0].runtime = test_vp_a.id;
        for (unsigned t = 0; t < 3; t++) {
            const unsigned k = slots[t];
            memset(pdeath_slots, 0, sizeof(pdeath_slots));
            memset(pslots, 0, sizeof(pslots));
            pdeath_armed = 1;
            pilot_slots[k - 1].dead = 1;
            pilot_slots[k - 1].runtime = 0x777; /* its dead ship: no object */
            pdeath_slots[k - 1].state = PDEATH_DEAD;
            pdeath_slots[k - 1].in_suit = 1;
            pslots[k].seated = 1;
            pslots[k].roomless = 1;
            pslots[k].ship = pslots[k].room = (unsigned char *)&test_vp_b;
            pslots[k].runtime = test_vp_b.id;
            for (unsigned client = 0; client < 2; client++) {
                stats.slot = client ? k : 1;
                pres_slot = client ? k : 0u;
                assert(view_frame(9) && view_count == 2 &&
                       x4_component_pointer(view_points[0]) == &test_vp_a &&
                       x4_component_pointer(view_points[1]) == &test_vp_b && view_ids[1] == test_vp_b.id);
                assert(view_points_latched.suits == 1 && view_points_latched.source == 1);
            }
            {
                char text[1280];
                assert(view_status(text, sizeof(text)) && strstr(text, " suits=1"));
            }
            pdeath_slots[k - 1].in_suit = 0;
            assert(view_frame(9) && view_count == 1 && x4_component_pointer(view_points[0]) == &test_vp_a &&
                   !view_points_latched.suits);
            pdeath_slots[k - 1].in_suit = 1;
            pdeath_armed = 0;
            assert(view_frame(9) && view_count == 1 && !view_points_latched.suits);
            pdeath_armed = 1;
            pslots[k].runtime = 0x888; /* the seat's ID is not the object's: skipped as unreadable */
            {
                unsigned long long was = (unsigned long long)view_points_counts.unreadable;
                assert(view_frame(9) && view_count == 1 &&
                       (unsigned long long)view_points_counts.unreadable == was + 1);
            }
            pilot_slots[k - 1].dead = 0;
            pilot_slots[k - 1].resolved = 1;
            pilot_slots[k - 1].object = (unsigned char *)&test_vp_b;
            pilot_slots[k - 1].runtime = test_vp_b.id;
            pdeath_slots[k - 1].state = PDEATH_ALIVE;
            pdeath_slots[k - 1].in_suit = 0;
            pslots[k].runtime = test_vp_b.id;
            assert(view_frame(9) && view_count == 2 && x4_component_pointer(view_points[1]) == &test_vp_b &&
                   !view_points_latched.suits); /* respawned: its ship */
            memset(&pilot_slots[k - 1], 0, sizeof(pilot_slot));
        }
        memcpy(pdeath_slots, saved_death, sizeof(saved_death));
        memcpy(pslots, saved_seats, sizeof(saved_seats));
        pdeath_armed = saved_armed;
        stats.slot = saved_slot;
        pres_slot = saved_pres;
        pilot_slot_count = 2;
        memset(pilot_slots, 0, sizeof(pilot_slots));
        pilot_slots[0].resolved = 1;
        pilot_slots[0].object = (unsigned char *)&test_vp_a;
        pilot_slots[0].runtime = test_vp_a.id;
        pilot_slots[1].runtime = test_vp_b.id;
        assert(view_frame(9) && view_count == 1 && !view_points_latched.suits);
    }
    /* A walker leaves the ship's zone. Both clients must move the view point to the new container. */
    {
        static pslot_slot saved[PILOT_SLOTS + 1];
        memcpy(saved, pslots, sizeof(saved));
        unsigned char *const first = pslot_p1, *const saved_parent = pres_parent_saved;
        const LONG swapped = pres_parent_swapped;
        const unsigned local = stats.slot;
        void *const old_zone = test_vp_a.parent;
        test_vp_a.parent = &test_vp_zone;
        pres_parent_swapped = 0;
        pres_parent_saved = NULL;
        test_vp_object *objects[] = {&test_vp_guest.far_object, &test_vp_guest.room, &test_vp_guest.walker};
        for (unsigned i = 0; i < 3; ++i) {
            memset(objects[i], 0, sizeof(*objects[i]));
            objects[i]->vtable = test_vp_vtable;
            objects[i]->id = 0x200 + i;
        }
        test_vp_guest.far_object.parent = &test_vp_zone2;
        test_vp_guest.room.parent = &test_vp_guest.far_object;
        test_vp_guest.walker.parent = &test_vp_guest.room;
        memset(pslots, 0, sizeof(pslots));
        pslot_p1 = NULL;
        pilot_slots[1].resolved = 1;
        pilot_slots[1].object = (unsigned char *)&test_vp_b;
        pslots[2].seated = 1;
        pslots[2].player = (unsigned char *)&test_vp_guest.walker;
        stats.slot = 2;
        assert(view_frame(9) && view_count == 2);
        assert(x4_component_pointer(view_points[0]) == &test_vp_a);
        assert(x4_component_pointer(view_points[1]) == &test_vp_guest.far_object &&
               view_ids[1] == test_vp_guest.far_object.id);
        assert(view_points_latched.followed == 1);
#ifdef PTELE_ROOM_SUPPORT
        {
            const int old = ptele_room_entry, installed = ptele_installed, failed = ptele_failed;
            const uint64_t was = ptele_slots[2].room;
            const x4_component room = x4_component_from_pointer(&test_vp_guest.room);
            const x4_component walker = x4_component_from_pointer(&test_vp_guest.walker);
            const x4_component far_zone = x4_component_from_pointer(&test_vp_guest.far_object);
            pslots[2].walking = 1;
            pslots[2].walk_room = (unsigned char *)&test_vp_guest.room;
            ptele_slots[2].room = test_vp_guest.room.id;
            ptele_room_entry = 1;
            ptele_installed = 1;
            ptele_failed = 0;
            assert(x4_same(view_arrival_player(1, room), walker));
            assert(x4_same(view_arrival_player(1, far_zone), walker));
            assert(x4_is_null(view_arrival_player(1, x4_component_from_pointer(&test_vp_b))));
            assert(x4_is_null(view_arrival_player(0, room)));
            assert(view_arrival_compute((view_attention_fn)X4P(X4_RVA_ROOM_COMPUTE_ATTENTION)));
            assert(view_arrival_compute((view_attention_fn)X4P(X4_RVA_WALKABLE_MODULE_COMPUTE_ATTENTION)));
            assert(!view_arrival_compute((view_attention_fn)X4P(X4_RVA_POSITIONAL_COMPUTE_ATTENTION)));
            ptele_room_entry = 0;
            assert(x4_is_null(view_arrival_player(1, room)));
            ptele_room_entry = 1;
            ++ptele_slots[2].room;
            assert(x4_is_null(view_arrival_player(1, room)));
            ptele_room_entry = old;
            ptele_installed = installed;
            ptele_failed = failed;
            ptele_slots[2].room = was;
            pslots[2].walking = 0;
            pslots[2].walk_room = NULL;
        }
#endif
        char text[1600], here[80];
        snprintf(here, sizeof(here), " here=2:%llx:0:1", (unsigned long long)test_vp_zone2.id);
        assert(view_status(text, sizeof(text)) && strstr(text, " follow=1/") && strstr(text, here));
        const size_t base = (size_t)(strstr(text, " follow=") - text);
        assert(view_status(text, base + 2) == (int)base && !text[base]);
        /* Around the walker the room and the zone would be told anew: their two answers differ. */
        assert(strstr(text, " owed=") == NULL && view_status(text, sizeof(text)) && strstr(text, " owed=-"));
        test_vp_vtable[X4_SLOT_COMPONENT_ACTIVE_AT] = (void *)test_vp_active_at;
        test_vp_vtable[X4_SLOT_COMPONENT_STORED_ACTIVE] = (void *)test_vp_stored_active;
        ((unsigned char *)&test_vp_guest.room)[0xd1] = 1;
        *(int *)((unsigned char *)&test_vp_guest.room + 0x1ec) = 11;
        test_vp_now = 1;
        test_vp_stored = 0;
        assert(view_status(text, sizeof(text)) && strstr(text, " owed=2:2:201:11:0:1"));
        test_vp_stored = 1;
        assert(view_status(text, sizeof(text)) && strstr(text, " owed=-"));
        test_vp_vtable[X4_SLOT_COMPONENT_ACTIVE_AT] = test_vp_vtable[X4_SLOT_COMPONENT_STORED_ACTIVE] = NULL;
        ((unsigned char *)&test_vp_guest.room)[0xd1] = 0;
        /* In the ship's zone, a station (0) and a ship (1): their own ship docked there keeps the point, and when it
         * flies off without them the point stays with the player, in the step in which it leaves. */
        test_vp_guest.far_object.parent = &test_vp_zone;
        for (test_vp_far_is_ship = 0; test_vp_far_is_ship < 2; ++test_vp_far_is_ship) {
            test_vp_b.parent = &test_vp_guest.far_object;
            assert(view_frame(9) && !view_points_latched.followed);
            assert(x4_component_pointer(view_points[1]) == &test_vp_b);
            test_vp_b.parent = &test_vp_zone;
            assert(view_frame(9) && view_points_latched.followed == 1);
            assert(x4_component_pointer(view_points[1]) == &test_vp_guest.far_object);
        }
        test_vp_far_is_ship = 0;
        test_vp_guest.far_object.parent = &test_vp_zone2;
        test_vp_guest.room.parent = &test_vp_b;
        assert(view_frame(9) && !view_points_latched.followed);
        assert(x4_component_pointer(view_points[1]) == &test_vp_b);
        test_vp_guest.room.parent = &test_vp_guest.far_object;
        pslots[2].seated = 0;
        assert(view_frame(9) && x4_component_pointer(view_points[1]) == &test_vp_b);
        pslots[2].seated = 1;
        /* The first steps after a load: player one is not set up yet, X4's own player is that player. Saved on
         * foot far from their ship, they need the view point where they stand from the first latch on. */
        test_vp_player.parent = &test_vp_guest.room;
        assert(!pslot_p1 && x4_component_pointer(view_slot_parent(1)) == &test_vp_guest.room);
        assert(view_frame(9) && view_points_latched.followed == 2);
        assert(x4_component_pointer(view_points[0]) == &test_vp_guest.far_object &&
               view_ids[0] == test_vp_guest.far_object.id);
        test_vp_player.parent = NULL; /* no place known: the ship, as before */
        assert(view_frame(9) && view_points_latched.followed == 1);
        assert(x4_component_pointer(view_points[0]) == &test_vp_a);
        pslot_p1 = (unsigned char *)&test_vp_player;
        test_vp_player.parent = &test_vp_guest.room;
        assert(x4_component_pointer(view_slot_parent(1)) == &test_vp_guest.room);
        assert(view_frame(9) && view_points_latched.followed == 2);
        assert(x4_component_pointer(view_points[0]) == &test_vp_guest.far_object &&
               view_ids[0] == test_vp_guest.far_object.id);
        assert(x4_component_pointer(view_points[1]) == &test_vp_guest.far_object);
        pres_parent_swapped = 1;
        pres_parent_saved = (unsigned char *)&test_vp_a;
        assert(view_frame(9) && view_points_latched.followed == 1);
        assert(x4_component_pointer(view_points[0]) == &test_vp_a);
        assert(x4_component_pointer(view_points[1]) == &test_vp_guest.far_object);
        pres_parent_swapped = swapped;
        pres_parent_saved = saved_parent;
        /* Player one's ship is lost while they walk elsewhere: they are the view point where they stand, so X4 goes on
         * moving that place and everybody's player. Dead, still aboard the dying ship, or not looked for yet: none. */
        pilot_slots[0].resolved = 0;
        pilot_slots[0].object = NULL;
        assert(view_frame(9) && view_count == 1 && view_slots[0] == 2);
        pilot_slots[0].reversed = 1;
        assert(view_frame(9) && view_count == 2 && view_slots[0] == 1 && view_slots[1] == 2);
        assert(x4_component_pointer(view_points[0]) == &test_vp_guest.far_object &&
               view_ids[0] == test_vp_guest.far_object.id);
        pilot_slots[0].dead = 1;
        assert(view_frame(9) && view_count == 1 && view_slots[0] == 2);
        pilot_slots[0].dead = 0;
        pilot_slots[0].runtime = test_vp_guest.far_object.id;
        assert(view_frame(9) && view_count == 1 && view_slots[0] == 2);
        pilot_slots[0].runtime = test_vp_a.id;
        /* The same of player 2, whose ship was let go. */
        pilot_slots[1].resolved = 0;
        pslots[2].ship = NULL;
        assert(view_frame(9) && view_count == 1 && view_slots[0] == 1);
        pslots[2].walking = 1;
        assert(view_frame(9) && view_count == 2 && view_slots[1] == 2);
        assert(x4_component_pointer(view_points[1]) == &test_vp_guest.far_object);
        pslots[2].walking = 0;
        pilot_slots[1].resolved = 1;
        pilot_slots[0].resolved = 1;
        pilot_slots[0].reversed = 0;
        pilot_slots[0].object = (unsigned char *)&test_vp_a;
        test_vp_player.parent = NULL;
        pslot_p1 = first;
        stats.slot = local;
        test_vp_a.parent = old_zone;
        memcpy(pslots, saved, sizeof(saved));
        pilot_slots[1].object = NULL;
        pilot_slots[1].resolved = 0;
        assert(view_frame(9) && view_count == 1 && !view_points_latched.followed);
    }
    view_mode = VIEW_OBSERVE;
    pilot_slot_count = 0;
    before = test_vp_refreshed;
    stats.issued = 10;
    assert(view_frame(10) && view_count == 1 && x4_component_pointer(view_points[0]) == &test_vp_player &&
           view_points_latched.source == 2 && test_vp_refreshed == before); /* observe never refreshes */
    view_set_attention_override = NULL;
    pilot_slot_count = saved_pilots;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    char status[1280];
    int n = view_status(status, sizeof(status));
    assert(n > 0 &&
           strstr(status,
                  "mode=observe armed=1 installed=1 frame=8 source=player viewpoints=1 ids=102 calls=0 evaluations=0 levels=0/0/0/0/0/0/0/0/0/0/0"));
    /* Aligned-block CAS: a straddling write lands in both blocks or in neither. */
    unsigned char want[4] = {0xaa, 0xbb, 0xcc, 0xdd}, had[4] = {1, 2, 3, 4};
    memcpy(X4P(0x100e), had, 4);
    assert(view_cas_bytes(0x100e, had, want, 4) && !memcmp(X4P(0x100e), want, 4));
    X4P(0x1010)[0] = 0x77;
    assert(!view_cas_bytes(0x100e, want, had, 4) &&
           !memcmp(X4P(0x100e), "\xaa\xbb\x77\xdd", 4)); /* first block rolled back */
    memset(X4P(0x1000), 0, 0x20);
    /* Patches: install, ownership, a foreign site stays marked, remove. */
    test_vp_reset();
    test_vp_write_original_sites();
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        assert(view_site_state(i) == 0);
    }
    assert(view_call_state() == 0 && view_active_call_state() == 0 && view_install_patches());
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        assert(view_site_state(i) == 1);
    }
    assert(view_call_state() == 1 && X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL)[0] == 0xff &&
           X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL + 1)[0] == 0x15);
    assert(view_active_call_state() == 1 && X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL)[0] == 0xff &&
           X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL + 1)[0] == 0x15);
    test_vp_page_answers();
    view_points_arming.patched = 1;
    view_installed = 1;
    assert(view_owned());
    memset(view_page + VIEW_PAGE_ACTIVE, 0, 8);
    assert(!view_owned()); /* the second answer is checked too */
    test_vp_page_answers();
    X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL + 5)[0] ^= 1;
    assert(!view_owned() && view_active_call_state() < 0);
    X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL + 5)[0] ^= 1;
    assert(view_owned());
    unsigned char saved_byte = X4P(x4_attention_universe_loads[7].rva + 4)[0];
    X4P(x4_attention_universe_loads[7].rva + 4)[0] ^= 0x55;
    assert(!view_owned() && !view_check() && !strcmp(view_points_arming.stage, "site_changed"));
    view_failures = 0;
    view_restore();
    assert(view_installed && view_points_arming.patched && !view_points_arming.restored &&
           view_loads[7].installed && !view_loads[0].installed && !view_slot_call.installed);
    X4P(x4_attention_universe_loads[7].rva + 4)[0] = saved_byte;
    view_restore();
    assert(view_points_arming.restored && !view_installed && !view_points_arming.patched &&
           view_call_state() == 0 && view_active_call_state() == 0);
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        assert(view_site_state(i) == 0);
    }
    /* finish() restores; a foreign call site keeps stats.restored at 0. */
    test_vp_reset();
    assert(view_install_patches());
    view_points_arming.patched = view_installed = 1;
    view_active = 1;
    uint32_t saved_reason = stats.reason;
    stats.active = 1;
    stats.restored = 1;
    finish(97);
    assert(stats.reason == 97 && stats.restored == 1 && !view_installed && view_call_state() == 0 &&
           !view_active);
    test_vp_reset();
    assert(view_install_patches());
    view_points_arming.patched = view_installed = 1;
    X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL + 5)[0] ^= 1;
    stats.active = 1;
    stats.restored = 1;
    finish(97);
    assert(!stats.restored && view_installed);
    X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL + 5)[0] ^= 1;
    view_restore();
    assert(!view_installed && view_call_state() == 0);
    /* Arming refusals on the unpinned zero image. */
    test_vp_reset();
    stats.active = 0;
    assert(!view_arm(VIEW_PLAYERS));
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!view_arm(VIEW_PLAYERS));
    ui_thread = GetCurrentThreadId();
    boot_phase = 1;
    assert(!view_arm(VIEW_PLAYERS));
    boot_phase = 0;
    assert(!view_arm(VIEW_OFF) && !view_arm(3));
    assert(!view_arm(VIEW_PLAYERS) && !strcmp(view_points_arming.stage, "pins") && !view_installed &&
           view_call_state() == 0);
    /* Status bounds at the widest values. */
    view_count = VIEW_MAX;
    for (unsigned i = 0; i < VIEW_MAX; i++) {
        view_ids[i] = UINT64_MAX;
    }
    view_points_latched.source = 1;
    view_mode = VIEW_OBSERVE;
    view_tick = stats.issued = UINT64_MAX - 1;
    view_points_counts.frame_calls = view_points_counts.frame_evaluations = view_points_counts.frame_differ =
            UINT64_MAX;
    for (unsigned i = 0; i < VIEW_LEVELS; i++) {
        view_points_counts.frame_levels[i] = UINT64_MAX;
    }
    view_points_counts.calls = view_points_counts.evaluations = view_points_counts.differ =
            view_points_counts.first_differ = view_points_counts.refreshes = view_points_counts.latches =
                    view_points_counts.unreadable = UINT64_MAX;
    view_points_arming.foreign = view_failures = INT64_MAX;
    view_points_arming.stage = "frame_guard";
    view_points_source.ship_misses = UINT64_MAX;
    view_points_source.masked = UINT64_MAX;
    view_points_sites.connect_calls = view_points_sites.connect_raises = INT64_MAX;
    view_connect_call.installed = 1;
    n = view_status(status, sizeof(status));
    assert(n > 0 && n + strlen("[X4LAN] NATIVE_GATE VIEW_POINTS tick=18446744073709551615 \n") < 2048);
    view_points_source.masked = 0;
    view_points_sites.connect_calls = view_points_sites.connect_raises = 0;
    view_connect_call.installed = 0;
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        memset(X4P(x4_attention_universe_loads[i].rva), 0, 7);
    }
    memset(X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL), 0, 6);
    memset(X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL), 0, 6);
    *(void **)(X4P(X4_RVA_UNIVERSE_INSTANCE)) = NULL;
    test_vp_reset();
    VirtualFree(view_page, 0, MEM_RELEASE);
    view_page = NULL;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    stats.reason = saved_reason;
    stats.restored = 0;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("view points evaluation/observe/nesting/foreign/latch/refresh/CAS/check/finish/status tests PASS\n");
}
/* ConnectTo's SetAttention of the object (determinism/attention/view_points/view_points.h view_connect_attention, 28 Nov): for a latched view point
 * or an ancestor of one, the new parent's chain first, top-down (own attention only), then the object; anything else as
 * X4 calls it. Slots 2, 3 (its ship docked in a carrier that moves) and 8; the phantom players; the site's bytes. */
static test_vp_object test_vcn_cluster, test_vcn_sector, test_vcn_zone, test_vcn_zone_plain, test_vcn_carrier,
        test_vcn_other;
static test_vp_object test_vcn_ships[VIEW_MAX], test_vcn_phantom;
static struct {
    void *log[24];
    int levels[24];
    unsigned logged, after_n;
    void *after_on;
} test_vcn_trace;
static void test_vcn_after(void *object) {
    test_vcn_trace.after_n++;
    test_vcn_trace.after_on = object;
}
static void test_vcn_set(x4_component handle, int level) {
    void *object = x4_component_pointer(handle);
    if (test_vcn_trace.logged < 24) {
        test_vcn_trace.log[test_vcn_trace.logged] = object;
        test_vcn_trace.levels[test_vcn_trace.logged] = level;
    }
    ++test_vcn_trace.logged;
}
static int test_vcn_is(unsigned at, const void *object, int level) {
    return at < test_vcn_trace.logged && test_vcn_trace.log[at] == object &&
           test_vcn_trace.levels[at] == level;
}
static void test_view_connect(void) {
    const uint64_t saved_issued = stats.issued;
    const DWORD saved_ui = ui_thread;
    const uint32_t saved_active = stats.active;
    if (!view_lock_ready) {
        InitializeCriticalSection(&view_lock);
        view_lock_ready = 1;
    }
    test_vp_object *all[] = {&test_vcn_cluster, &test_vcn_sector, &test_vcn_zone,   &test_vcn_zone_plain,
                             &test_vcn_carrier, &test_vcn_other,  &test_vcn_phantom};
    for (unsigned i = 0; i < sizeof(all) / sizeof(*all); i++) {
        memset(all[i], 0, sizeof(test_vp_object));
        all[i]->vtable = test_vp_vtable;
        all[i]->id = 0x500 + i;
    }
    for (unsigned i = 0; i < VIEW_MAX; i++) {
        memset(&test_vcn_ships[i], 0, sizeof(test_vp_object));
        test_vcn_ships[i].vtable = test_vp_vtable;
        test_vcn_ships[i].id = 0x600 + i;
        test_vcn_ships[i].parent = &test_vcn_zone;
        ((unsigned char *)&test_vcn_ships[i])[0xd1] = 1;
    }
    test_vcn_sector.parent = &test_vcn_cluster;
    test_vcn_zone.parent = &test_vcn_sector;
    test_vcn_zone_plain.parent = &test_vcn_sector;
    test_vcn_carrier.parent = &test_vcn_zone;
    test_vcn_other.parent = &test_vcn_zone;
    test_vcn_phantom.parent = &test_vcn_zone;
    test_vcn_ships[2].parent = &test_vcn_carrier; /* slot 3's ship docked in a carrier (no own attention) */
    test_vcn_ships[7].parent = &test_vcn_zone_plain; /* slot 8's ship in a zone that follows its sector */
    test_vp_object *own[] = {&test_vcn_cluster, &test_vcn_sector, &test_vcn_zone, &test_vcn_other,
                             &test_vcn_phantom};
    for (unsigned i = 0; i < sizeof(own) / sizeof(*own); i++) {
        ((unsigned char *)own[i])[0xd1] = 1;
    }
    test_vp_reset();
    view_set_attention_override = test_vcn_set;
    view_points_sites.connect_on = 1;
    view_mode = VIEW_PLAYERS;
    view_active = 1;
    view_latched = 1;
    view_count = VIEW_MAX;
    for (unsigned i = 0; i < VIEW_MAX; i++) {
        view_points[i] = x4_component_from_pointer(&test_vcn_ships[i]);
    }
    const LONG64 raises = view_points_sites.connect_raises, calls = view_points_sites.connect_calls;
    /* Slot 2's ship into the zone: cluster, sector, zone, then the ship (X4's player order). */
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
    assert(test_vcn_trace.logged == 4 && test_vcn_is(0, &test_vcn_cluster, 1) &&
           test_vcn_is(1, &test_vcn_sector, 1) && test_vcn_is(2, &test_vcn_zone, 1) &&
           test_vcn_is(3, &test_vcn_ships[1], 1) && view_points_sites.connect_raises == raises + 1 &&
           view_points_sites.connect_calls == calls + 1 && !view_points_counts.refreshing);
    /* Slot 3: its carrier moves (an ancestor of the view point), then the ship itself into the carrier (no own attention:
     * skipped in the chain). */
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_carrier), 1);
    assert(test_vcn_trace.logged == 4 && test_vcn_is(2, &test_vcn_zone, 1) &&
           test_vcn_is(3, &test_vcn_carrier, 1) && view_points_sites.connect_raises == raises + 2);
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[2]), 1);
    assert(test_vcn_trace.logged == 4 && test_vcn_is(0, &test_vcn_cluster, 1) &&
           test_vcn_is(2, &test_vcn_zone, 1) && test_vcn_is(3, &test_vcn_ships[2], 1));
    /* Slot 8 in a zone without its own attention: the sector and the cluster, then the ship. */
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[7]), 1);
    assert(test_vcn_trace.logged == 3 && test_vcn_is(0, &test_vcn_cluster, 1) &&
           test_vcn_is(1, &test_vcn_sector, 1) && test_vcn_is(2, &test_vcn_ships[7], 1) &&
           view_points_sites.connect_raises == raises + 4);
    /* Slot 1 the same (X4 raised the parent already when its player sits in it; once more changes nothing). */
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[0]), 1);
    assert(test_vcn_trace.logged == 4 && test_vcn_is(3, &test_vcn_ships[0], 1));
    /* Anything else, another level, no latch, not active, observe, switched off: the object alone, as X4 calls it. */
    const LONG64 kept = view_points_sites.connect_raises;
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_other), 1);
    assert(test_vcn_trace.logged == 1 && test_vcn_is(0, &test_vcn_other, 1));
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_zone), 1);
    assert(test_vcn_trace.logged == 3); /* the zone holds view points */
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 6);
    assert(test_vcn_trace.logged == 1 && test_vcn_is(0, &test_vcn_ships[1], 6));
    view_latched = 0;
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
    assert(test_vcn_trace.logged == 1);
    view_latched = 1;
    view_active = 0;
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
    assert(test_vcn_trace.logged == 1);
    view_active = 1;
    view_mode = VIEW_OBSERVE;
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
    assert(test_vcn_trace.logged == 1);
    view_mode = VIEW_PLAYERS;
    view_points_sites.connect_on = 0;
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
    assert(test_vcn_trace.logged == 1);
    view_points_sites.connect_on = 1;
    view_count = 1;
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
    assert(test_vcn_trace.logged == 1); /* slot 2 not latched */
    assert(view_points_sites.connect_raises == kept + 1);
    /* A phantom player's ship, while it is the one latched (its ID). */
    view_points_phantom_set.count = 1;
    view_points_phantom_set.points[0] = x4_component_from_pointer(&test_vcn_phantom);
    view_points_phantom_set.ids[0] = test_vcn_phantom.id;
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_phantom), 1);
    assert(test_vcn_trace.logged == 4 && test_vcn_is(3, &test_vcn_phantom, 1));
    view_points_phantom_set.ids[0] = 0x999;
    test_vcn_trace.logged = 0;
    view_connect_attention(x4_component_from_pointer(&test_vcn_phantom), 1);
    assert(test_vcn_trace.logged == 1);
    view_points_phantom_set.count = 0;
    view_points_phantom_set.points[0] = x4_component_none();
    view_points_phantom_set.ids[0] = 0;
    /* After X4's recompute, the hook (a factions session's discovery) sees a latched view point's ship, nothing else. */
    {
        const unsigned saved_count = view_count;
        view_count = VIEW_MAX;
        view_after_connect = test_vcn_after;
        test_vcn_trace.after_n = 0;
        test_vcn_trace.after_on = NULL;
        view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
        assert(test_vcn_trace.after_n == 1 && test_vcn_trace.after_on == &test_vcn_ships[1]);
        view_connect_attention(x4_component_from_pointer(&test_vcn_other), 1);
        view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 6);
        assert(test_vcn_trace.after_n == 1);
        /* This client's own copy of that ship (an ID of the interface's block, then of the view's): X4's recompute, no
         * discovery; without the local lists the same ID is a shared one. */
        const uint64_t ship_id = test_vcn_ships[1].id;
        const int saved_built = rid_local_built;
        const uint32_t own_ids[] = {0x1f00001u, 0x1e00001u};
        for (unsigned i = 0; i < 2; i++) {
            test_vcn_ships[1].id = own_ids[i];
            rid_local_built = 1;
            test_vcn_trace.logged = 0;
            view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
            assert(test_vcn_trace.logged == 4 && test_vcn_trace.after_n == 1 + i);
            rid_local_built = 0;
            view_connect_attention(x4_component_from_pointer(&test_vcn_ships[1]), 1);
            assert(test_vcn_trace.after_n == 2 + i);
        }
        rid_local_built = saved_built;
        test_vcn_ships[1].id = ship_id;
        view_after_connect = NULL;
        view_count = saved_count;
    }
    /* The site on a synthetic image: X4's call, ours through the stub (jmp [rip+0] -> view_connect_attention), owned and
     * checked with the others, put back by the restore; a foreign value refuses. */
    test_vp_objects();
    test_vp_reset();
    test_vp_write_original_sites();
    view_set_attention_override = NULL;
    {
        unsigned char call[5];
        view_sites_aim();
        memcpy(call, view_connect_call.original, 5);
        memcpy(X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL), call, 5);
    }
    if (!view_page) {
        view_page = view_page_near();
    }
    assert(view_page);
    view_mode = VIEW_PLAYERS;
    assert(view_connect_state() == 0 && view_install_patches() && view_connect_call.installed &&
           view_connect_state() == 1);
    {
        int32_t d;
        memcpy(&d, X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL) + 1, 4);
        assert(X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL)[0] == 0xe8 &&
               X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL) + 5 + d == view_points_sites.stub_page);
        void *target = NULL;
        memcpy(&target, view_points_sites.stub_page + 6, 8);
        assert(view_points_sites.stub_page[0] == 0xff && view_points_sites.stub_page[1] == 0x25 &&
               target == (void *)view_connect_attention);
    }
    test_vp_page_answers();
    view_points_arming.patched = view_installed = 1;
    assert(view_owned());
    X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL + 2)[0] ^= 0x10;
    assert(!view_owned() && view_connect_state() < 0);
    view_restore();
    assert(view_installed && view_connect_call.installed); /* the foreign value stays, nothing restored */
    X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL + 2)[0] ^= 0x10;
    view_restore();
    assert(!view_installed && !view_connect_call.installed && view_connect_state() == 0);
    {
        unsigned char copy[0x200];
        assert(view_as_original(image, X4_RVA_COMPONENT_CONNECT_TO, x4_fn_component_connect_to.size, copy));
    }
    view_mode = VIEW_OBSERVE;
    test_vp_reset();
    view_mode = VIEW_OBSERVE;
    /* Observe mode: the ConnectTo site is not ours. */
    assert(view_install_patches() && !view_connect_call.installed && view_connect_state() == 0);
    view_remove_patches();
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        memset(X4P(x4_attention_universe_loads[i].rva), 0, 7);
    }
    memset(X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL), 0, 6);
    memset(X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL), 0, 6);
    memset(X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL), 0, 5);
    *(void **)(X4P(X4_RVA_UNIVERSE_INSTANCE)) = NULL;
    test_vp_reset();
    VirtualFree(view_page, 0, MEM_RELEASE);
    view_page = NULL;
    VirtualFree(view_points_sites.stub_page, 0, MEM_RELEASE);
    view_points_sites.stub_page = NULL;
    {
        char status[2048];
        view_connect_call.installed = 1;
        view_points_sites.connect_raises = 7;
        view_points_sites.connect_calls = 9;
        assert(view_status(status, sizeof(status)) > 0 && strstr(status, " connect=1/7/9"));
    }
    view_connect_call.installed = 0;
    view_points_sites.connect_raises = view_points_sites.connect_calls = 0;
    view_set_attention_override = NULL;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    printf("view points re-parent raise (slots 1, 2, 3 in a moving carrier, 8, phantoms; site CAS/owned/restore) tests PASS\n");
}
static void test_view_points_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        assert(section.VirtualAddress <= nt.OptionalHeader.SizeOfImage &&
               section.SizeOfRawData <= nt.OptionalHeader.SizeOfImage - section.VirtualAddress);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    unsigned char *saved_page = view_page;
    view_page = NULL;
    assert(view_pins() && view_call_state() == 0 && view_active_call_state() == 0);
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        assert(view_site_state(i) == 0); /* every load is mov r64,[g_Universe] */
    }
    /* ConnectTo: X4's player rule (the live player's +0x70 chain -> SetAttention(new parent, 1) from rbx), then the call
     * this module re-points: SetAttention(object, 1) from rdi. */
    assert(x4_require(view_points_connect_needs, 1, view_points_sites.pin_copy,
                      sizeof(view_points_sites.pin_copy)) &&
           view_connect_state() == 0);
    assert(!memcmp(X4P(0x3d6f80), "\x48\x8d\x05", 3) && !memcmp(X4P(0x3d6f8f), "\x48\x8b\x40\x70", 4) &&
           !memcmp(X4P(0x3d6f98), "\x48\x3b\xf8", 3));
    assert(!memcmp(X4P(0x3d6fa8), "\xba\x01\x00\x00\x00\x48\x8b\xcb\xe8", 9) &&
           !memcmp(X4P(0x3d6fb5), "\xba\x01\x00\x00\x00\x48\x8b\xcf\xe8", 9));
    X4P(X4_RVA_COMPONENT_CONNECT_TO + 0x40)[0] ^= 1;
    assert(!view_pins() && !x4_require(view_points_connect_needs, 1, view_points_sites.pin_copy,
                                       sizeof(view_points_sites.pin_copy)));
    X4P(X4_RVA_COMPONENT_CONNECT_TO + 0x40)[0] ^= 1;
    /* SetAttention calls slot 703 through the object's vtable at the one site. */
    assert(!memcmp(X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL) - 3, "\x48\x8b\x01\xff\x90\xf8\x15\x00\x00",
                   9) &&
           0x15f8 == 703 * 8);
    /* At an equal level it asks slot 689, then slot 688, and ends when the low bytes agree. */
    assert(!memcmp(X4P(0x3d56a5), "\xff\x97\x88\x15\x00\x00", 6) &&
           0x1588 == X4_SLOT_COMPONENT_STORED_ACTIVE * 8 &&
           !memcmp(X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL),
                   "\xff\x97\x80\x15\x00\x00\x3a\xd8\x0f\x84", 10) &&
           0x1580 == X4_SLOT_COMPONENT_ACTIVE_AT * 8);
    /* The loads feed the player object (+0x230) and the camera list (+0x2c0, count +0x3c0, player camera +0x3d0). */
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    assert(!memcmp(X4P(0x6d21c0),"\x48\x8d\xa8\x30\x02\x00\x00",7) && !memcmp(X4P(0x6d2313),"\x48\x81\xc7\xc0\x02\x00\x00",7) &&
           !memcmp(X4P(0x6d2322),"\x48\x8b\x87\x00\x01\x00\x00",7) && !memcmp(X4P(0x6d236d),"\x48\x8b\x88\xd0\x03\x00\x00",7));
    assert(!memcmp(X4P(0x843c82),"\x4c\x8d\xb0\x30\x02\x00\x00",7) && !memcmp(X4P(0x843d8d),"\x48\x81\xc7\xc0\x02\x00\x00",7) &&
           !memcmp(X4P(0x843d94),"\x48\x8b\x87\x00\x01\x00\x00",7) && !memcmp(X4P(0x843dbf),"\x48\x8b\x88\xd0\x03\x00\x00",7));
    assert(!memcmp(X4P(0x3e5104),"\x48\x81\xc3\xc0\x02\x00\x00",7) && !memcmp(X4P(0x3e510e),"\x48\x8b\x83\x00\x01\x00\x00",7) &&
           // clang-format on
           !memcmp(X4P(0x3e5143), "\x48\x8b\x88\xd0\x03\x00\x00", 7));
    /* Tampering anywhere in a pinned function, or a site's opcode, refuses. */
    for (unsigned f = 0; f < VIEW_NEEDS; f++) {
        unsigned at = view_points_needs[f]->rva + view_points_needs[f]->size / 2;
        X4P(at)[0] ^= 1;
        assert(!view_pins());
        X4P(at)[0] ^= 1;
    }
    for (unsigned i = 0; i < VIEW_SITES; i += 5) {
        X4P(x4_attention_universe_loads[i].rva + 2)[0] ^= 8;
        assert(!view_pins() && view_site_state(i) < 0);
        X4P(x4_attention_universe_loads[i].rva + 2)[0] ^= 8;
    }
    assert(view_pins());
    /* Arm/check/restore on the mapped image. */
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    test_vp_reset();
    stats.active = 1;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    boot_mode = 1;
    boot_phase = 0;
    assert(view_arm(VIEW_PLAYERS) && view_installed && view_points_arming.patched && view_active &&
           view_page);
    assert(view_call_state() == 1 && X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL)[0] == 0xff &&
           X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL + 1)[0] == 0x15 && view_active_call_state() == 1);
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        assert(view_site_state(i) == 1);
    }
    int32_t d;
    memcpy(&d, X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL) + 2, 4);
    assert(X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL) + 6 + d == view_page + VIEW_PAGE_CALL);
    void *entry;
    memcpy(&entry, view_page + VIEW_PAGE_CALL, 8);
    assert(entry == (void *)view_attention);
    memcpy(&d, X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL) + 2, 4);
    assert(X4P(X4_RVA_COMPONENT_SET_ATTENTION_ACTIVE_CALL) + 6 + d == view_page + VIEW_PAGE_ACTIVE);
    memcpy(&entry, view_page + VIEW_PAGE_ACTIVE, 8);
    assert(entry == (void *)view_active_answer);
    memcpy(&d, X4P(x4_attention_universe_loads[0].rva) + 3, 4);
    assert(X4P(x4_attention_universe_loads[0].rva) + 7 + d == view_page + VIEW_PAGE_UNIVERSE);
    assert(view_pins() && view_owned() && view_check());
    assert(view_connect_call.installed && view_connect_state() == 1 &&
           x4_require(view_points_connect_needs, 1, view_points_sites.pin_copy,
                      sizeof(view_points_sites.pin_copy)));
    {
        int32_t c;
        memcpy(&c, X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL) + 1, 4);
        assert(X4P(X4_RVA_COMPONENT_CONNECT_TO_SET_ATTENTION_CALL) + 5 + c == view_points_sites.stub_page);
    }
    assert(view_arm(VIEW_PLAYERS) && !view_arm(VIEW_OBSERVE)); /* identical rerun only */
    X4P(view_points_needs[5]->rva + 0x40)[0] ^= 1;
    assert(!view_check() && !strcmp(view_points_arming.stage, "block_changed"));
    X4P(view_points_needs[5]->rva + 0x40)[0] ^= 1;
    view_failures = 0;
    assert(view_check());
    view_restore();
    assert(view_points_arming.restored && !view_installed && view_call_state() == 0 && view_pins() &&
           view_connect_state() == 0 && !view_connect_call.installed);
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        assert(view_site_state(i) == 0);
    }
    test_vp_reset();
    X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL + 1)[0] = 0x15;
    assert(!view_arm(VIEW_PLAYERS) && !strcmp(view_points_arming.stage, "pins"));
    X4P(X4_RVA_COMPONENT_SET_ATTENTION_SLOT_CALL + 1)[0] = 0x90;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    VirtualFree(view_page, 0, MEM_RELEASE);
    view_page = saved_page;
    test_vp_reset();
    if (view_points_sites.stub_page) {
        VirtualFree(view_points_sites.stub_page, 0, MEM_RELEASE);
        view_points_sites.stub_page = NULL;
    } /* it was near this image */
    assert(view_trigger_sites_ok()); /* nine calls to SetAttention: five camera enter/leave handlers, four cutscene shot sites */
    /* native_gate_view_ui's camera scope: 0x97dff0's .pdata entry is exactly 0x97dff0..0x97ee40, its body holds every
     * reference to the CameraLeftEvent (0x2bafca8) and CameraEnteredEvent (0x2bafce0) vtables in .text and its calls of
     * PostEvent 0x99a3f0 (p4-long4's return address 0x97e65d among them), and ~Camera calls it at 0x9794d2. The handler
     * 0x6b8540 that re-evaluated the cockpit tail-calls SetAttention (cmp rdx,rcx; jne; mov edx,1; jmp). */
    assert(view_ui_camera_ok());
    {
        const IMAGE_DATA_DIRECTORY *pd = &nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXCEPTION];
        int found = 0;
        assert(pd->VirtualAddress && pd->Size >= 12);
        for (uint32_t at = pd->VirtualAddress; at + 12 <= pd->VirtualAddress + pd->Size; at += 12) {
            uint32_t begin, end;
            memcpy(&begin, image + at, 4);
            memcpy(&end, image + at + 4, 4); /* the running build's .pdata */
            if (begin <= x4_rva(0x97e65du) && x4_rva(0x97e65du) < end) {
                assert(begin == x4_rva(X4_RVA_CAMERA_POST_EVENTS) &&
                       end == x4_rva(X4_RVA_CAMERA_POST_EVENTS_END - 1u) + 1u);
                found = 1;
            }
        }
        assert(found);
        unsigned leas = 0, posts = 0;
        for (uint32_t at = 0x1000; at + 7 <= 0x1bc070cu; at++) { /* .text */
            const unsigned char *p = X4P(at);
            if ((p[0] == 0x48 || p[0] == 0x4c) && p[1] == 0x8d && (p[2] & 0xc7) == 0x05) {
                int32_t d;
                memcpy(&d, p + 3, 4);
                uint32_t target = X4REL(at + 7, d);
                if (target == 0x2bafca8u || target == 0x2bafce0u) {
                    assert(at >= X4_RVA_CAMERA_POST_EVENTS && at < X4_RVA_CAMERA_POST_EVENTS_END);
                    ++leas;
                }
            }
            if (at >= X4_RVA_CAMERA_POST_EVENTS && at + 5 <= X4_RVA_CAMERA_POST_EVENTS_END && p[0] == 0xe8) {
                int32_t d;
                memcpy(&d, p + 1, 4);
                if (X4REL(at + 5, d) == 0x99a3f0u) {
                    ++posts;
                    if (at + 5 == 0x97e65du) {
                        found = 2;
                    }
                }
            }
        }
        assert(leas == 10 && posts >= 2 && found == 2);
        assert(!memcmp(X4P(0x6b8540), "\x48\x3b\xd1\x75\x0a\xba\x01\x00\x00\x00\xe9", 11));
        int32_t d;
        memcpy(&d, X4P(0x6b854b), 4);
        assert(X4REL(0x6b854fu, d) == X4_RVA_COMPONENT_SET_ATTENTION);
        assert(X4P(0x99c5ad)[0] == 0xff && X4P(0x99c5ae)[0] == 0x50 &&
               X4P(0x99c5af)[0] == 0x20); /* the dispatch: call [rax+0x20] */
    }
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("view points native pins, slot-703 call, universe loads, tamper refusals and arm/restore verified");
}
/* native_gate_view_rows: a row per change of an object's (level, camera) pair, with key, class and vtable. */
static void test_view_rows(void) {
    DWORD saved_ui = ui_thread;
    uint64_t saved_issued = stats.issued;
    int saved_installed = view_installed;
    ui_thread = GetCurrentThreadId();
    view_installed = 0;
    view_rows_armed = 0;
    assert(!view_rows_arm());
    view_installed = 1;
    assert(view_rows_arm() && view_rows_armed && !view_points_rows.count);
    static struct {
        void *vtable;
        uint64_t runtime;
    } a, b;
    a.vtable = X4P(0x2b66080);
    a.runtime = 0x51;
    b.vtable = (void *)1;
    b.runtime = 0;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    boot_mode = 1;
    boot_phase = 2;
    view_row_note(x4_component_from_pointer(&a), 6, -1);
    assert(!view_points_rows.count && !view_points_rows.started); /* loading: not recorded */
    boot_phase = 3;
    stats.issued = 2;
    view_row_note(x4_component_from_pointer(&a), 6, -1);
    view_row_note(x4_component_from_pointer(&a), 6, -1);
    assert(view_points_rows.count == 1 && view_points_rows.started);
    view_row_note(x4_component_from_pointer(&a), 7, -1);
    view_row_note(x4_component_from_pointer(&b), 5, 8);
    assert(view_points_rows.count == 3);
    char row[256];
    assert(view_row(0, row, sizeof(row)) > 0 &&
           !strncmp(row,
                    "index=0 tick=2 key=0000000000000000 klass=2 vtable=02b66080 level=6 camera=-1 trigger=",
                    86));
    assert(view_points_rows.ring[0].trigger == 0xffffffffu &&
           view_points_rows.ring[0].chain[3] == 0xffffffffu); /* the test process has no image frames */
    assert(strstr(row, " trigger=ffffffff chain=ffffffff,ffffffff,ffffffff,ffffffff"));
    assert(view_row(2, row, sizeof(row)) > 0 && strstr(row, " vtable=ffffffff level=5 camera=8"));
    assert(!view_row(3, row, sizeof(row)));
    view_points_rows.count = VIEW_ROW_RING + 4;
    assert(view_row(1, row, sizeof(row)) > 0 && !strcmp(row, "index=1 evicted=1"));
    view_rows_armed = 0;
    view_points_rows.count = 0;
    view_points_rows.started = 0;
    memset(view_points_rows.seen, 0, sizeof(view_points_rows.seen));
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    view_installed = saved_installed;
    ui_thread = saved_ui;
    stats.issued = saved_issued;
    /* Camera-handler and cutscene triggers: matching, block keeps the current level, observe only counts, arming. */
    assert(view_trigger_match(0x7cdde0u) == 0 && view_trigger_match(0x3baabeu) == 4 &&
           view_trigger_match(0x3d597au) == -1 && view_trigger_match(0xffffffffu) == -1);
    assert(view_trigger_match(0x10d5f5bu) == 5 && view_trigger_match(0x10d686bu) == 6 &&
           view_trigger_match(0x10d831au) == 7 && view_trigger_match(0x10e2b00u) == 8);
    static unsigned char obj[0x200];
    memset(obj, 0, sizeof(obj));
    *(int *)(obj + 0x1ec) = 9;
    int kept = -1;
    view_trigger_mode = VIEW_TRIGGER_OFF;
    memset(view_points_filter_counts.trigger_counts, 0, sizeof(view_points_filter_counts.trigger_counts));
    view_trigger_blocked = 0;
    assert(!view_trigger_apply(x4_component_from_pointer(obj), -1, &kept) && kept == -1);
    view_trigger_mode = VIEW_TRIGGER_OBSERVE;
    assert(!view_trigger_apply(x4_component_from_pointer(obj), 1, &kept) &&
           view_points_filter_counts.trigger_counts[1] == 1 && !view_trigger_blocked);
    view_trigger_mode = VIEW_TRIGGER_BLOCK;
    assert(view_trigger_apply(x4_component_from_pointer(obj), 2, &kept) && kept == 9 &&
           view_points_filter_counts.trigger_counts[2] == 1 && view_trigger_blocked == 1);
    kept = -1;
    assert(view_trigger_apply(x4_component_from_pointer(obj), 7, &kept) && kept == 9 &&
           view_points_filter_counts.trigger_counts[7] == 1 &&
           view_trigger_blocked == 2); /* a cutscene shot */
    view_trigger_mode = VIEW_TRIGGER_OFF;
    view_installed = 0;
    assert(!view_triggers_arm(VIEW_TRIGGER_BLOCK));
    view_installed = 1;
    assert(!view_triggers_arm(VIEW_TRIGGER_OFF) && !view_triggers_arm(7));
    assert(!view_triggers_arm(VIEW_TRIGGER_BLOCK) &&
           !strcmp(view_points_arming.stage, "trigger_sites")); /* zero image: no calls at the sites */
    view_trigger_mode = VIEW_TRIGGER_OFF;
    view_points_arming.stage = "idle";
    memset(view_points_filter_counts.trigger_counts, 0, sizeof(view_points_filter_counts.trigger_counts));
    view_trigger_blocked = 0;
    char status[2048];
    view_installed = saved_installed;
    assert(view_status(status, sizeof(status)) > 0 && strstr(status, " triggers=off:0/0/0/0/0 blocked=0"));
    assert(strstr(status, " cutscene=0/0/0/0 callers=- callers_other=0"));
    /* Evaluation callers: sorted (trigger, caller) pairs with counts, a full table counts new pairs apart. */
    view_points_rows.caller_count = 0;
    view_points_rows.caller_other = 0;
    view_caller_add(0x83497cu, 0x7cc9a0u);
    view_caller_add(0x3d6fc2u, 0x5c1000u);
    view_caller_add(0x83497cu, 0x7cc9a0u);
    view_caller_add(0x3d6fc2u, 0x41a4ffu);
    assert(view_points_rows.caller_count == 3 && view_points_rows.callers[0].trigger == 0x3d6fc2u &&
           view_points_rows.callers[0].caller == 0x41a4ffu && view_points_rows.callers[2].count == 2);
    view_rows_armed = 1;
    assert(view_status(status, sizeof(status)) > 0 &&
           strstr(status, " callers=3d6fc2/41a4ff:1,3d6fc2/5c1000:1,83497c/7cc9a0:2 callers_other=0"));
    for (uint32_t t = 0; t < VIEW_CALLERS; t++) {
        view_caller_add(0x100000u + t, 0);
    }
    assert(view_points_rows.caller_count == VIEW_CALLERS && view_points_rows.caller_other == 3 &&
           view_points_rows.callers[0].trigger == 0x100000u);
    char text[34];
    view_callers_text(text, sizeof(text));
    assert(!strcmp(text, "100000/0:1,100001/0:1,100002/0:1")); /* stops before a pair that does not fit */
    view_points_rows.caller_count = 0;
    view_points_rows.caller_other = 0;
    view_rows_armed = 0;
    int saved_boot2 = boot_mode, saved_phase2 = boot_phase;
    boot_mode = 1;
    boot_phase = 2;
    view_caller_note();
    assert(!view_points_rows.caller_count); /* loading */
    boot_phase = 3;
    view_caller_note();
    assert(view_points_rows.caller_count == 1 && view_points_rows.callers[0].trigger == 0xffffffffu &&
           view_points_rows.callers[0].caller == 0xffffffffu);
    view_points_rows.caller_count = 0;
    boot_mode = saved_boot2;
    boot_phase = saved_phase2;
    printf("view rows change/dedupe/format/eviction tests PASS\n");
}
/* native_gate_view_ui: an evaluation inside a client-local scope keeps a shared object's level. */
static uint32_t test_vui_frames[4];
static unsigned test_vui_frame_count, test_vui_native_calls;
static unsigned test_vui_stack(uint32_t *frames, unsigned capacity) {
    unsigned n = test_vui_frame_count < capacity ? test_vui_frame_count : capacity;
    memcpy(frames, test_vui_frames, n * sizeof(*frames));
    return n;
}
static int test_vui_native(void *object) {
    (void)object;
    ++test_vui_native_calls;
    return 7;
}
static int test_vui_refresh_scope = -1;
static void test_vui_set_attention(x4_component handle, int level) {
    void *object = x4_component_pointer(handle);
    (void)object;
    (void)level;
    test_vui_refresh_scope = (int)view_ui_scope();
}
static void test_view_ui(void) {
    DWORD saved_ui = ui_thread;
    uint64_t saved_issued = stats.issued;
    int saved_installed = view_installed, saved_boot = boot_mode, saved_phase = boot_phase;
    int saved_built = rid_local_built;
    ui_thread = GetCurrentThreadId();
    stats.issued = 0;
    view_ui_mode = VIEW_UI_OFF;
    view_ui_stack_override = test_vui_stack;
    test_vui_frame_count = 0;
    /* Arming: view points installed, before the first admitted frame, on the frame thread, the camera range as pinned
     * (0x97dff0's entry, the ret ending its body, ~Camera's call into it); a rerun keeps the mode. */
    view_installed = 0;
    assert(!view_ui_arm(VIEW_UI_BLOCK));
    view_installed = 1;
    assert(!view_ui_arm(VIEW_UI_OFF) && !view_ui_arm(9));
    stats.issued = 3;
    assert(!view_ui_arm(VIEW_UI_BLOCK));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!view_ui_arm(VIEW_UI_BLOCK));
    ui_thread = GetCurrentThreadId();
    view_points_arming.stage = "idle";
    assert(!view_ui_arm(VIEW_UI_BLOCK) && !view_ui_mode &&
           !strcmp(view_points_arming.stage, "ui_camera")); /* zero image */
    memcpy(X4P(X4_RVA_CAMERA_POST_EVENTS), "\x48\x89\x54\x24\x10\x48\x89\x4c\x24\x08", 10);
    X4P(X4_RVA_CAMERA_POST_EVENTS_END - 1)[0] = 0xc3;
    {
        int32_t rel = X4D(X4_RVA_CAMERA_POST_EVENTS, X4_RVA_CAMERA_DESTRUCTOR_POST_CALL + 5);
        X4P(X4_RVA_CAMERA_DESTRUCTOR_POST_CALL)[0] = 0xe8;
        memcpy(X4P(X4_RVA_CAMERA_DESTRUCTOR_POST_CALL) + 1, &rel, 4);
    }
    assert(view_ui_camera_ok());
    X4P(X4_RVA_CAMERA_POST_EVENTS_END - 1)[0] = 0xcc;
    assert(!view_ui_camera_ok());
    X4P(X4_RVA_CAMERA_POST_EVENTS_END - 1)[0] = 0xc3;
    X4P(X4_RVA_CAMERA_DESTRUCTOR_POST_CALL + 1)[0] ^= 1;
    assert(!view_ui_camera_ok());
    X4P(X4_RVA_CAMERA_DESTRUCTOR_POST_CALL + 1)[0] ^= 1;
    X4P(X4_RVA_CAMERA_POST_EVENTS + 4)[0] ^= 1;
    assert(!view_ui_camera_ok());
    X4P(X4_RVA_CAMERA_POST_EVENTS + 4)[0] ^= 1;
    view_points_arming.stage = "idle";
    assert(view_ui_arm(VIEW_UI_BLOCK) && view_ui_mode == VIEW_UI_BLOCK && view_ui_arm(VIEW_UI_BLOCK) &&
           !view_ui_arm(VIEW_UI_OBSERVE));
    stats.issued = 1;
    assert(view_ui_arm(VIEW_UI_BLOCK) && !view_ui_arm(VIEW_UI_OBSERVE));
    stats.issued = 0; /* identical re-arm after a UI reload */
    /* Scopes, in order: presentation scope, a client-only view call, the dispatch of presentation ids, slot 10, then (not
     * in the probe's frame) slot 6 by the UI replay's depth or the stack; another thread or the gate's refresh: none. */
    assert(view_ui_scope() == VIEW_UI_NONE);
    InterlockedExchange(&pres_open, 1);
    assert(view_ui_scope() == VIEW_UI_PRESENT);
    view_points_counts.refreshing = 1;
    assert(view_ui_scope() == VIEW_UI_NONE);
    view_points_counts.refreshing = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(view_ui_scope() == VIEW_UI_NONE);
    ui_thread = GetCurrentThreadId();
    InterlockedExchange(&pres_open, 0);
    rid_scope(1);
    assert(view_ui_scope() == VIEW_UI_VIEW);
    rid_scope(0);
    InterlockedExchange(&uirep_dispatch_depth, 1);
    assert(view_ui_scope() == VIEW_UI_DISPATCH);
    InterlockedExchange(&uirep_dispatch_depth, 0);
    InterlockedExchange(&render_rng_in_slot, 1);
    assert(view_ui_scope() == VIEW_UI_RENDER);
    InterlockedExchange(&render_rng_in_slot, 0);
    InterlockedExchange(&uirep_ui_depth, 1);
    assert(view_ui_scope() == VIEW_UI_SLOT6);
    InterlockedExchange(&rid_probe_frame, 1);
    assert(view_ui_scope() == VIEW_UI_NONE);
    InterlockedExchange(&uirep_ui_depth, 0);
    test_vui_frames[0] = 0x3d6fc2u;
    test_vui_frames[1] = 0xb3bb3cu;
    test_vui_frame_count = 2;
    assert(view_ui_scope() == VIEW_UI_NONE); /* the probe's frame */
    InterlockedExchange(&rid_probe_frame, 0);
    assert(view_ui_scope() == VIEW_UI_SLOT6);
    test_vui_frames[1] = 0xb3bb9eu;
    assert(view_ui_scope() == VIEW_UI_NONE); /* past the body */
    test_vui_frames[1] = 0x121c1f0u;
    assert(view_ui_scope() == VIEW_UI_RENDER);
    test_vui_frames[1] = 0x83497cu;
    assert(view_ui_scope() == VIEW_UI_NONE);
    /* A camera event (p4-long4: ~Camera 0x9794a0 -> 0x97dff0 -> PostEvent -> dispatch 0x99c5b0 -> 0x6b8540's tail call):
     * any return address in 0x97dff0's body, before the probe's-frame exemption and the slot-6/slot-10 search; the flags
     * above still name their own scope; another thread or the gate's refresh: none. */
    test_vui_frames[0] = 0x99c5b0u;
    test_vui_frames[1] = 0x99a4edu;
    test_vui_frames[2] = 0x97e65du;
    test_vui_frames[3] = 0x9794d7u;
    test_vui_frame_count = 4;
    assert(view_ui_scope() == VIEW_UI_CAMERA);
    test_vui_frames[3] = 0xb3bb3cu;
    assert(view_ui_scope() == VIEW_UI_CAMERA); /* inside UI::CUIController::Move */
    InterlockedExchange(&rid_probe_frame, 1);
    assert(view_ui_scope() == VIEW_UI_CAMERA); /* inside the probe's frame */
    InterlockedExchange(&uirep_ui_depth, 1);
    assert(view_ui_scope() == VIEW_UI_CAMERA);
    InterlockedExchange(&uirep_ui_depth, 0);
    InterlockedExchange(&rid_probe_frame, 0);
    InterlockedExchange(&pres_open, 1);
    assert(view_ui_scope() == VIEW_UI_PRESENT);
    InterlockedExchange(&pres_open, 0);
    view_points_counts.refreshing = 1;
    assert(view_ui_scope() == VIEW_UI_NONE);
    view_points_counts.refreshing = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(view_ui_scope() == VIEW_UI_NONE);
    ui_thread = GetCurrentThreadId();
    test_vui_frames[2] = X4_RVA_CAMERA_POST_EVENTS;
    assert(view_ui_scope() == VIEW_UI_CAMERA);
    test_vui_frames[2] = X4_RVA_CAMERA_POST_EVENTS_END - 1;
    assert(view_ui_scope() == VIEW_UI_CAMERA);
    test_vui_frames[2] = X4_RVA_CAMERA_POST_EVENTS_END;
    assert(view_ui_scope() == VIEW_UI_SLOT6); /* the next function; Move's frame remains */
    test_vui_frames[3] = 0x83497cu;
    assert(view_ui_scope() == VIEW_UI_NONE);
    test_vui_frames[2] = X4_RVA_CAMERA_POST_EVENTS - 1;
    assert(view_ui_scope() == VIEW_UI_NONE);
    test_vui_frame_count = 0;
    /* Apply: shared objects keep their level ('block') or are counted ('observe'); the UI's own objects (local lists) evaluate. */
    static unsigned char shared[0x200], own[0x200];
    memset(shared, 0, sizeof(shared));
    memset(own, 0, sizeof(own));
    *(uint64_t *)(shared + 8) = 0x10042;
    *(int *)(shared + 0x1ec) = 6;
    *(uint64_t *)(own + 8) = (3ULL << 25) | 0x1f00001u;
    *(int *)(own + 0x1ec) = 2;
    memset(view_points_filter_counts.ui_counts, 0, sizeof(view_points_filter_counts.ui_counts));
    view_points_filter_counts.ui_blocked = view_points_filter_counts.ui_local = 0;
    rid_local_built = 1;
    int kept = -1;
    assert(!view_ui_apply(x4_component_from_pointer(shared), &kept) && kept == -1 &&
           !view_points_filter_counts.ui_counts[VIEW_UI_PRESENT]); /* no scope */
    InterlockedExchange(&pres_open, 1);
    assert(view_ui_apply(x4_component_from_pointer(shared), &kept) && kept == 6 &&
           view_points_filter_counts.ui_counts[VIEW_UI_PRESENT] == 1 &&
           view_points_filter_counts.ui_blocked == 1);
    kept = -1;
    assert(!view_ui_apply(x4_component_from_pointer(own), &kept) && kept == -1 &&
           view_points_filter_counts.ui_counts[VIEW_UI_PRESENT] == 2 &&
           view_points_filter_counts.ui_local == 1 && view_points_filter_counts.ui_blocked == 1);
    *(uint64_t *)(own + 8) = (3ULL << 25) | 0x1e00001u;
    assert(!view_ui_apply(x4_component_from_pointer(own), &kept) &&
           view_points_filter_counts.ui_local == 2); /* block 30, the view list */
    rid_local_built = 0;
    assert(view_ui_apply(x4_component_from_pointer(own), &kept) && kept == 2 &&
           view_points_filter_counts.ui_blocked == 2); /* no local lists: shared */
    rid_local_built = 1;
    view_ui_mode = VIEW_UI_OBSERVE;
    assert(!view_ui_apply(x4_component_from_pointer(shared), &kept) &&
           view_points_filter_counts.ui_blocked == 2 &&
           view_points_filter_counts.ui_counts[VIEW_UI_PRESENT] == 5);
    InterlockedExchange(&pres_open, 0);
    /* The camera scope alike: the cockpit keeps its level, the HoloMap (local lists) evaluates; 'observe' counts. */
    view_ui_mode = VIEW_UI_BLOCK;
    test_vui_frames[0] = 0x99c5b0u;
    test_vui_frames[1] = 0x97e65du;
    test_vui_frame_count = 2;
    kept = -1;
    assert(view_ui_apply(x4_component_from_pointer(shared), &kept) && kept == 6 &&
           view_points_filter_counts.ui_counts[VIEW_UI_CAMERA] == 1 &&
           view_points_filter_counts.ui_blocked == 3);
    kept = -1;
    assert(!view_ui_apply(x4_component_from_pointer(own), &kept) && kept == -1 &&
           view_points_filter_counts.ui_counts[VIEW_UI_CAMERA] == 2 &&
           view_points_filter_counts.ui_local == 3);
    view_ui_mode = VIEW_UI_OBSERVE;
    assert(!view_ui_apply(x4_component_from_pointer(shared), &kept) && kept == -1 &&
           view_points_filter_counts.ui_counts[VIEW_UI_CAMERA] == 3 &&
           view_points_filter_counts.ui_blocked == 3);
    test_vui_frame_count = 0;
    /* Through the rewritten call: blocked in the scope without running the native evaluation, as stock outside it. */
    if (!view_page) {
        view_page = view_page_near();
    }
    assert(view_page);
    if (!view_lock_ready) {
        InitializeCriticalSection(&view_lock);
        view_lock_ready = 1;
    }
    test_vp_objects();
    test_vp_reset();
    view_installed = 1;
    static void *vtable[704];
    vtable[703] = (void *)test_vui_native;
    *(void ***)shared = vtable;
    *(void ***)own = vtable;
    view_mode = VIEW_PLAYERS;
    view_active = 1;
    view_ui_mode = VIEW_UI_BLOCK;
    boot_mode = 1;
    boot_phase = 3;
    stats.issued = 40;
    test_vui_native_calls = 0;
    memset(view_points_filter_counts.ui_counts, 0, sizeof(view_points_filter_counts.ui_counts));
    view_points_filter_counts.ui_blocked = view_points_filter_counts.ui_local = 0;
    assert(view_attention(x4_component_from_pointer(shared)) == 7 && test_vui_native_calls == 1 &&
           !view_points_filter_counts.ui_blocked);
    InterlockedExchange(&pres_open, 1);
    assert(view_attention(x4_component_from_pointer(shared)) == 6 && test_vui_native_calls == 1 &&
           view_points_filter_counts.ui_blocked == 1 && view_points_counts.calls == 2);
    assert(view_attention(x4_component_from_pointer(own)) == 7 && test_vui_native_calls == 2 &&
           view_points_filter_counts.ui_local == 1);
    InterlockedExchange(&pres_open, 0);
    test_vui_frames[0] = 0x99c5b0u;
    test_vui_frames[1] = 0x97e65du;
    test_vui_frame_count = 2; /* a camera event, no flag */
    assert(view_attention(x4_component_from_pointer(shared)) == 6 && test_vui_native_calls == 2 &&
           view_points_filter_counts.ui_blocked == 2 &&
           view_points_filter_counts.ui_counts[VIEW_UI_CAMERA] == 1);
    test_vui_frame_count = 0;
    assert(view_attention(x4_component_from_pointer(shared)) == 7 && test_vui_native_calls == 3 &&
           view_points_filter_counts.ui_blocked == 2);
    boot_phase = 2;
    InterlockedExchange(&pres_open, 1);
    assert(view_attention(x4_component_from_pointer(shared)) == 7 &&
           view_points_filter_counts.ui_blocked == 2);
    InterlockedExchange(&pres_open, 0); /* loading */
    char status[2048];
    assert(view_status(status, sizeof(status)) > 0 &&
           strstr(status, " ui=block:2/0/0/0/0/1 ui_blocked=2 ui_local=1") &&
           strstr(status, " kept_ends=0/0 owed=-"));
    /* A kept question ends too: X4's second call gets the stored answer again, once, on the thread that asked. */
    {
        const x4_component object = x4_component_from_pointer(shared), other = x4_component_from_pointer(own);
        vtable[X4_SLOT_COMPONENT_ACTIVE_AT] = (void *)test_vp_active_at;
        vtable[X4_SLOT_COMPONENT_STORED_ACTIVE] = (void *)test_vp_stored_active;
        boot_phase = 3;
        test_vp_now = 1;
        test_vp_stored = 0;
        assert(view_attention(object) == 7 && view_active_answer(object, 7, 0) == 1); /* the simulation's */
        InterlockedExchange(&pres_open, 1);
        assert(view_attention(object) == 6 && view_active_answer(other, 6, 0) == 1); /* another object */
        HANDLE thread = CreateThread(NULL, 0, test_vp_foreign_end, shared, 0, NULL);
        DWORD answer = 9;
        assert(thread && WaitForSingleObject(thread, 10000) == WAIT_OBJECT_0 &&
               GetExitCodeThread(thread, &answer) && answer == 1); /* another thread */
        CloseHandle(thread);
        assert(view_active_answer(object, 6, 0) == 0 && view_active_answer(object, 6, 0) == 1);
        assert(view_attention(other) == 7 && view_active_answer(other, 7, 0) == 1); /* the menus' own object */
        assert(view_status(status, sizeof(status)) > 0 && strstr(status, " kept_ends=1/1@40:10042:6 "));
        assert(view_attention(object) == 6);
        InterlockedExchange(&pres_open, 0);
        assert(view_attention(object) == 7 && view_active_answer(object, 7, 0) == 1); /* a new question */
        test_vp_stored = 1;
        InterlockedExchange(&pres_open, 1);
        assert(view_attention(object) == 6 && view_active_answer(object, 6, 0) == 1); /* nothing was owed */
        InterlockedExchange(&pres_open, 0);
        assert(view_status(status, sizeof(status)) > 0 && strstr(status, " kept_ends=2/1@40:10042:6 "));
    }
    /* The gate's own refresh of a viewpoint chain is never a client-local scope. */
    {
        view_set_attention_fn saved_override = view_set_attention_override;
        InterlockedExchange(&pres_open, 1);
        boot_phase = 3;
        shared[0xd1] = 1;
        *(void **)(shared + 0x70) = NULL;
        view_set_attention_override = test_vui_set_attention;
        test_vui_refresh_scope = -1;
        view_refresh_chain(x4_component_from_pointer(shared));
        assert(test_vui_refresh_scope == VIEW_UI_NONE && !view_points_counts.refreshing &&
               view_ui_scope() == VIEW_UI_PRESENT);
        InterlockedExchange(&pres_open, 0);
        shared[0xd1] = 0;
        view_set_attention_override = saved_override;
    }
    view_ui_mode = VIEW_UI_OFF;
    assert(view_status(status, sizeof(status)) > 0 && strstr(status, " ui=off:"));
    test_vp_reset();
    view_ui_stack_override = NULL;
    rid_local_built = saved_built;
    memset(view_points_filter_counts.ui_counts, 0, sizeof(view_points_filter_counts.ui_counts));
    view_points_filter_counts.ui_blocked = view_points_filter_counts.ui_local = 0;
    ui_thread = saved_ui;
    stats.issued = saved_issued;
    view_installed = saved_installed;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    *(void **)(X4P(X4_RVA_UNIVERSE_INSTANCE)) = NULL;
    view_points_arming.stage = "idle";
    memset(X4P(X4_RVA_CAMERA_POST_EVENTS), 0, 10);
    X4P(X4_RVA_CAMERA_POST_EVENTS_END - 1)[0] = 0;
    memset(X4P(X4_RVA_CAMERA_DESTRUCTOR_POST_CALL), 0, 5);
    printf("view ui scopes/camera events/block/observe/local objects tests PASS\n");
}
/* native_gate_view_points_source='ship': the occupied container (first non-null
 * entry of player+0x308..+0x310 that is an ancestor) replaces the player object. */
static void test_view_source(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    int saved_installed = view_installed;
    unsigned saved_pilots = pilot_slot_count;
    test_vp_objects();
    if (!view_lock_ready) {
        InitializeCriticalSection(&view_lock);
        view_lock_ready = 1;
    }
    static __declspec(align(16)) unsigned char player[0x400];
    static void *seats[4];
    memset(player, 0, sizeof(player));
    *(uint64_t *)(player + 8) = 0x4242;
    void *ship = &test_vp_a;
    memcpy(player + 0x70, &ship, 8);
    seats[0] = NULL;
    seats[1] = &test_vp_a;
    seats[2] = &test_vp_b;
    void *begin = seats, *end = seats + 3;
    memcpy(player + 0x308, &begin, 8);
    memcpy(player + 0x310, &end, 8);
    *(void **)(test_vp_universe + 0x230) = player;
    /* Arming: before the first admitted frame, on the MoveWorker; names player and ship only. */
    ui_thread = GetCurrentThreadId();
    stats.issued = 3;
    assert(!view_source_arm("ship"));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!view_source_arm("ship"));
    ui_thread = GetCurrentThreadId();
    assert(!view_source_arm("camera") && !view_source_arm("") && !view_source_arm(NULL));
    assert(view_source_arm("ship") && view_points_source.mode == VIEW_SOURCE_SHIP);
    /* The UI reloads after the snapshot load: an identical re-arm after the first tick is accepted, a change is not. */
    stats.issued = 1;
    assert(view_source_arm("ship") && !view_source_arm("player") &&
           view_points_source.mode == VIEW_SOURCE_SHIP);
    stats.issued = 0;
    view_installed = 1;
    stats.active = 1;
    view_mode = VIEW_OBSERVE;
    pilot_slot_count = 0;
    view_latched = 0;
    view_count = 0;
    /* The seat entry is an ancestor: the ship is the viewpoint. */
    stats.issued = 20;
    assert(view_frame(20) && view_count == 1 && x4_component_pointer(view_points[0]) == &test_vp_a &&
           view_ids[0] == test_vp_a.id && view_points_latched.source == 3 && !view_points_source.ship_misses);
    char status[1280];
    assert(view_status(status, sizeof(status)) > 0 && strstr(status, " source=ship viewpoints=1 ") &&
           strstr(status, " source_mode=ship ship_misses=0"));
    /* Through a room: still found up the +0x70 chain. */
    void *room = &test_vp_inner;
    memcpy(player + 0x70, &room, 8);
    test_vp_inner.parent = &test_vp_a;
    stats.issued = 21;
    assert(view_frame(21) && x4_component_pointer(view_points[0]) == &test_vp_a &&
           view_points_latched.source == 3);
    /* The first non-null entry is not an ancestor: the player object, counted. */
    seats[1] = &test_vp_b;
    stats.issued = 22;
    assert(view_frame(22) && x4_component_pointer(view_points[0]) == player && view_ids[0] == 0x4242 &&
           view_points_latched.source == 2 && view_points_source.ship_misses == 1);
    /* Empty or inverted range: the player object. */
    end = seats;
    memcpy(player + 0x310, &end, 8);
    stats.issued = 23;
    assert(view_frame(23) && x4_component_pointer(view_points[0]) == player &&
           view_points_source.ship_misses == 2);
    begin = seats + 2;
    end = seats;
    memcpy(player + 0x308, &begin, 8);
    memcpy(player + 0x310, &end, 8);
    stats.issued = 24;
    assert(view_frame(24) && view_points_source.ship_misses == 3);
    /* Mode player: the player object, nothing counted. */
    begin = seats;
    end = seats + 3;
    seats[1] = &test_vp_a;
    memcpy(player + 0x308, &begin, 8);
    memcpy(player + 0x310, &end, 8);
    stats.issued = 0;
    assert(view_source_arm("player") && !view_points_source.ship_misses);
    stats.issued = 25;
    assert(view_frame(25) && x4_component_pointer(view_points[0]) == player &&
           view_points_latched.source == 2 && !view_points_source.ship_misses);
    assert(view_status(status, sizeof(status)) > 0 && strstr(status, " source=player ") &&
           strstr(status, " source_mode=player ship_misses=0"));
    view_points_source.mode = VIEW_SOURCE_PLAYER;
    test_vp_inner.parent = NULL;
    test_vp_objects();
    test_vp_reset();
    pilot_slot_count = saved_pilots;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    view_installed = saved_installed;
    *(void **)(X4P(X4_RVA_UNIVERSE_INSTANCE)) = NULL;
    printf("view points ship source tests PASS\n");
}
/* native_gate_view_points_mask: masked slots leave the latched list on every client alike; the
 * live player object's chain is recomputed at the first latch; mask 0 evaluates without a viewer. */
static void test_view_mask(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    unsigned saved_pilots = pilot_slot_count;
    int saved_trigger = view_trigger_mode, saved_ui_mode = view_ui_mode, saved_rows = view_rows_armed;
    view_trigger_mode = VIEW_TRIGGER_OFF;
    view_ui_mode = VIEW_UI_OFF;
    view_rows_armed = 0;
    if (!view_page) {
        view_page = view_page_near();
    }
    assert(view_page);
    if (!view_lock_ready) {
        InitializeCriticalSection(&view_lock);
        view_lock_ready = 1;
    }
    test_vp_objects();
    test_vp_reset();
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    stats.issued = 0;
    test_vp_player.parent = &test_vp_zone2;
    /* Arming: installed, players mode, before the first admitted frame, on the MoveWorker, an integer 0..15. */
    view_mode = VIEW_PLAYERS;
    assert(!view_mask_arm(2));
    view_installed = 1;
    view_mode = VIEW_OBSERVE;
    assert(!view_mask_arm(2));
    view_mode = VIEW_PLAYERS;
    stats.issued = 3;
    assert(!view_mask_arm(2));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!view_mask_arm(2));
    ui_thread = GetCurrentThreadId();
    assert(VIEW_MASK_ALL ==
           0xffu); /* every one of the eight slots (until 29 Nov 0xf: slots 5..8 masked by default) */
    assert(!view_mask_arm(-1) && !view_mask_arm(256) && !view_mask_arm(1.5) && !view_mask_arm(NAN) &&
           view_points_source.slot_mask == VIEW_MASK_ALL);
    assert(view_mask_arm(2) && view_points_source.slot_mask == 2 && !view_points_source.masked);
    /* Slots 1 (a) and 2 (b) resolved, mask 2: only b is a view point; the first latch recomputes the live
     * player object's chain (zone2, which keeps its own attention) before b's (zone). */
    view_active = 1;
    view_set_attention_override = test_vp_set_attention;
    test_vp_refreshed = 0;
    pilot_slot_count = 2;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].resolved = 1;
    pilot_slots[0].object = (unsigned char *)&test_vp_a;
    pilot_slots[0].runtime = test_vp_a.id;
    pilot_slots[1].resolved = 1;
    pilot_slots[1].object = (unsigned char *)&test_vp_b;
    pilot_slots[1].runtime = test_vp_b.id;
    stats.issued = 5;
    assert(view_frame(5) && view_count == 1 && x4_component_pointer(view_points[0]) == &test_vp_b &&
           view_ids[0] == test_vp_b.id && view_points_source.masked == 1);
    assert(test_vp_refreshed == 2 && test_vp_refresh_log[0] == &test_vp_zone2 &&
           test_vp_refresh_log[1] == &test_vp_zone);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 7); /* b's level, never a's 9 */
    stats.issued = 6;
    assert(view_frame(6) && view_count == 1 && view_points_source.masked == 2 &&
           test_vp_refreshed == 2); /* unchanged: no refresh */
    char status[2048];
    assert(view_status(status, sizeof(status)) > 0 && strstr(status, " mask=2 masked=2"));
    /* Mask 0: no view point at all; every evaluation runs without a viewer. */
    view_latched = 0;
    view_count = 0;
    test_vp_refreshed = 0;
    view_points_source.slot_mask = 0;
    stats.issued = 7;
    assert(view_frame(7) && view_count == 0 && view_points_source.masked == 4 && test_vp_refreshed == 1 &&
           test_vp_refresh_log[0] == &test_vp_zone2);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 2);
    /* The refresh held (4 Dec: the scenes' zone slot not ours yet at the first admitted frame's latch): the first latch
     * refreshes nothing and owes it with its own part (mask 0: the player object's chain); the first latch the hold lets
     * through pays it, the scenes' function first, though nothing changed, and only once. */
    {
        const unsigned long long masked = view_points_source.masked;
        view_latched = 0;
        view_count = 0;
        test_vp_refreshed = 0;
        view_points_refresh.owed = 0;
        view_refresh_holds = 0;
        test_vp_scene.calls = 0;
        view_before_refresh = test_vp_before;
        view_refresh_hold = test_vp_hold;
        test_vp_scene.hold_on = 1;
        assert(view_frame(7) && view_latched && !test_vp_refreshed && !test_vp_scene.calls &&
               view_points_refresh.owed == 3u && view_refresh_holds == 1);
        assert(view_frame(7) && !test_vp_refreshed && view_points_refresh.owed == 3u &&
               view_refresh_holds == 2); /* still held */
        test_vp_scene.hold_on = 0;
        assert(view_frame(7) && test_vp_scene.calls == 1 && !test_vp_scene.refreshed &&
               test_vp_refreshed == 1);
        assert(test_vp_refresh_log[0] == &test_vp_zone2 && !view_points_refresh.owed &&
               view_refresh_holds == 2);
        assert(view_frame(7) && test_vp_refreshed == 1 && test_vp_scene.calls == 1); /* paid */
        view_before_refresh = NULL;
        view_refresh_hold = NULL;
        view_points_source.masked = masked;
    }
    /* All slots (the default): both, and no extra refresh of the player object at the first latch. */
    view_latched = 0;
    view_count = 0;
    test_vp_refreshed = 0;
    view_points_source.slot_mask = VIEW_MASK_ALL;
    stats.issued = 8;
    assert(view_frame(8) && view_count == 2 && view_points_source.masked == 4 && test_vp_refreshed == 2 + 1);
    assert(test_vp_refresh_log[0] == &test_vp_a && test_vp_refresh_log[1] == &test_vp_zone);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 9);
    /* Without pilot slots bit 0 is the player object. */
    pilot_slot_count = 0;
    view_latched = 0;
    view_count = 0;
    view_points_source.slot_mask = 0;
    stats.issued = 9;
    assert(view_frame(9) && view_count == 0 && view_points_source.masked == 5);
    view_points_source.slot_mask = 1;
    stats.issued = 10;
    assert(view_frame(10) && view_count == 1 && x4_component_pointer(view_points[0]) == &test_vp_player &&
           view_points_source.masked == 5);
    view_set_attention_override = NULL;
    view_points_source.slot_mask = VIEW_MASK_ALL;
    view_points_source.masked = 0;
    view_active = 0;
    pilot_slot_count = saved_pilots;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    test_vp_player.parent = NULL;
    test_vp_objects();
    test_vp_reset();
    view_trigger_mode = saved_trigger;
    view_ui_mode = saved_ui_mode;
    view_rows_armed = saved_rows;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    *(void **)(X4P(X4_RVA_UNIVERSE_INSTANCE)) = NULL;
    VirtualFree(view_page, 0, MEM_RELEASE);
    view_page = NULL;
    printf("view points mask tests PASS\n");
}
/* native_gate_phantom_players: more view points on routes of saved IDs, a stop per `hop` ticks, staggered per player. */
static uint64_t test_vv_gone[2];
static x4_component test_vv_lookup(uint64_t saved, uint64_t *runtime) {
    test_vp_object *o = saved == 0xa1   ? &test_vp_a
                        : saved == 0xb1 ? &test_vp_b
                        : saved == 0xc1 ? &test_vp_inner
                                        : NULL;
    if (!o || saved == test_vv_gone[0] || saved == test_vv_gone[1]) {
        return x4_component_none();
    }
    *runtime = o->id;
    return x4_component_from_pointer(o);
}
/* native_gate_view_present (synthetic): the rule by slot state (pilot_slot_someone), the latch that leaves a slot nobody
 * is at out and takes it in again, the refreshes that brings, the slot of each index, the status. */
static void test_view_present(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    unsigned saved_pilots = pilot_slot_count, saved_delay = pilot_delay, saved_absent = pilot_absent,
             saved_rejoin = pilot_rejoin, saved_dropped = pilot_dropped;
    uint64_t saved_from[PILOT_SLOTS], saved_until[PILOT_SLOTS], saved_enroll[PILOT_SLOTS],
            saved_drop[PILOT_SLOTS];
    memcpy(saved_from, pilot_from, sizeof(saved_from));
    memcpy(saved_until, pilot_until, sizeof(saved_until));
    memcpy(saved_enroll, pilot_enroll, sizeof(saved_enroll));
    memcpy(saved_drop, pilot_drop_from, sizeof(saved_drop));
    int saved_trigger = view_trigger_mode, saved_ui_mode = view_ui_mode, saved_rows = view_rows_armed;
    view_trigger_mode = VIEW_TRIGGER_OFF;
    view_ui_mode = VIEW_UI_OFF;
    view_rows_armed = 0;
    if (!view_page) {
        view_page = view_page_near();
    }
    assert(view_page);
    if (!view_lock_ready) {
        InitializeCriticalSection(&view_lock);
        view_lock_ready = 1;
    }
    test_vp_objects();
    test_vp_reset();
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    stats.issued = 0;
    /* Arming: installed, players mode, before the first admitted frame, on the MoveWorker, 0 or 1. */
    assert(!pilot_view_present);
    view_mode = VIEW_PLAYERS;
    view_installed = 0;
    assert(!view_present_arm(1));
    view_installed = 1;
    view_mode = VIEW_OBSERVE;
    assert(!view_present_arm(1));
    view_mode = VIEW_PLAYERS;
    stats.issued = 3;
    assert(!view_present_arm(1));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!view_present_arm(1));
    ui_thread = GetCurrentThreadId();
    assert(!view_present_arm(3) && !view_present_arm(-1) && !view_present_arm(0.5) &&
           !view_present_arm(NAN) && !pilot_view_present);
    /* The rule. Off: every slot. */
    pilot_delay = 4;
    pilot_absent = 0;
    pilot_rejoin = 0;
    pilot_dropped = 0;
    memset(pilot_drop_from, 0, sizeof(pilot_drop_from));
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        pilot_from[i] = pilot_enroll[i] = UINT64_MAX;
        pilot_until[i] = UINT64_MAX;
    }
    pilot_absent = 4; /* slot 3 is an open slot */
    assert(pilot_slot_someone(3, 100) && pilot_slot_someone(2, 100) && pilot_slot_someone(1, 100));
    /* 'left' (1): an open slot stays as before, a dropped slot is nobody's from c+delay. */
    assert(view_present_arm(1) && pilot_view_present == 1 && pilot_slot_someone(3, 100));
    pilot_drop_note(2u, 40);
    assert(pilot_slot_someone(2, 43) && !pilot_slot_someone(2, 44));
    pilot_dropped = 0;
    memset(pilot_drop_from, 0, sizeof(pilot_drop_from));
    assert(view_present_arm(0) && !pilot_view_present && view_present_arm(2) && pilot_view_present == 2);
    /* 'all' (2): slot 1 always; a present slot; an open slot not before its handover's lead; nobody after its ABORT; again
     * with the next handover. */
    assert(pilot_slot_someone(1, 100) && pilot_slot_someone(2, 100) && !pilot_slot_someone(3, 100) &&
           pilot_slot_someone(0, 100) && pilot_slot_someone(PILOT_SLOTS + 1, 100));
    assert(pilot_handover_apply(3, 200, 150) && pilot_from[2] == 200);
    assert(!pilot_slot_someone(3, 150) && !pilot_slot_someone(3, 200 - PILOT_HANDOVER_LEAD - 1) &&
           pilot_slot_someone(3, 200 - PILOT_HANDOVER_LEAD) && pilot_slot_someone(3, 200) &&
           pilot_slot_someone(3, 5000));
    assert(pilot_abort_apply(3, 300, 2) && pilot_until[2] == 297 && !pilot_slot_someone(3, 300) &&
           !pilot_slot_someone(3, 250));
    assert(pilot_handover_apply(3, 400, 320) && !pilot_slot_someone(3, 396) && pilot_slot_someone(3, 397));
    /* A dropped slot (the permit's mask with proposal tick c): nobody's from c+delay, slot 1 stays. */
    pilot_drop_note(2u | 1u, 500);
    assert(pilot_slot_someone(2, 503) && !pilot_slot_someone(2, 504) && !pilot_slot_someone(2, 9000) &&
           pilot_slot_someone(1, 9000));
    pilot_dropped = 0;
    memset(pilot_drop_from, 0, sizeof(pilot_drop_from));
    /* The latch. The fixture's levels go by the view point (a: 9, b: 7, another: 4, none: 2). Slots 1 (b), 2 (a) and
     * 3 (the player object as a third ship, in zone2) resolved; slot 3 open and not handed over. */
    pilot_from[2] = pilot_enroll[2] = UINT64_MAX;
    pilot_until[2] = UINT64_MAX;
    view_active = 1;
    view_set_attention_override = test_vp_set_attention;
    test_vp_refreshed = 0;
    view_latched = 0;
    view_count = 0;
    pilot_slot_count = 3;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slots[0].resolved = 1;
    pilot_slots[0].object = (unsigned char *)&test_vp_b;
    pilot_slots[0].runtime = test_vp_b.id;
    pilot_slots[1].resolved = 1;
    pilot_slots[1].object = (unsigned char *)&test_vp_a;
    pilot_slots[1].runtime = test_vp_a.id;
    pilot_slots[2].resolved = 1;
    pilot_slots[2].object = (unsigned char *)&test_vp_player;
    pilot_slots[2].runtime = test_vp_player.id;
    test_vp_player.parent = &test_vp_zone2;
    stats.issued = 10;
    assert(view_frame(10) && view_count == 2 && x4_component_pointer(view_points[0]) == &test_vp_b &&
           x4_component_pointer(view_points[1]) == &test_vp_a);
    assert(view_slots[0] == 1 && view_slots[1] == 2 && view_index_of_slot(1) == 0 &&
           view_index_of_slot(2) == 1 && view_index_of_slot(3) < 0 && view_index_of_slot(0) < 0);
    assert(view_points_source.nobody == 1 && view_points_source.nobody_mask == 4 &&
           view_attention(x4_component_from_pointer(&test_vp_zone2)) == 9);
    char status[2048];
    assert(view_status(status, sizeof(status)) > 0 && strstr(status, " present=2 nobody=4/1"));
    /* Its handover H=20: in the list from H-lead, with the refresh a changed list brings (its zone's chain among it). */
    assert(pilot_handover_apply(3, 20, 12));
    unsigned before = test_vp_refreshed;
    stats.issued = 16;
    assert(view_frame(16) && view_count == 2 && test_vp_refreshed == before &&
           view_points_source.nobody == 2);
    stats.issued = 17;
    assert(view_frame(17) && view_count == 3 && x4_component_pointer(view_points[2]) == &test_vp_player &&
           view_slots[2] == 3 && view_index_of_slot(3) == 2);
    assert(view_points_source.nobody == 2 && !view_points_source.nobody_mask);
    {
        int saw = 0;
        for (unsigned i = before; i < test_vp_refreshed && i < 16; i++) {
            saw |= test_vp_refresh_log[i] == &test_vp_zone2;
        }
        assert(test_vp_refreshed > before && saw);
    }
    /* Slot 2 (a) dropped at c=30 (delay 4): out of the list at 34, slot 3 moves up; a's chain is recomputed as a former
     * view point's, and nothing takes a's level any more (b's 7, never a's 9). */
    pilot_drop_note(2u, 30);
    test_vp_refreshed = 0;
    stats.issued = 33;
    assert(view_frame(33) && view_count == 3 && !test_vp_refreshed &&
           view_attention(x4_component_from_pointer(&test_vp_zone)) == 9);
    stats.issued = 34;
    assert(view_frame(34) && view_count == 2 && x4_component_pointer(view_points[0]) == &test_vp_b &&
           x4_component_pointer(view_points[1]) == &test_vp_player);
    assert(view_slots[0] == 1 && view_slots[1] == 3 && view_index_of_slot(2) < 0 &&
           view_index_of_slot(3) == 1 && view_points_source.nobody_mask == 2);
    {
        int saw = 0;
        for (unsigned i = 0; i < test_vp_refreshed && i < 16; i++) {
            saw |= test_vp_refresh_log[i] == &test_vp_a;
        }
        assert(test_vp_refreshed && saw);
    }
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 7);
    stats.issued = 35;
    before = test_vp_refreshed;
    assert(view_frame(35) && view_count == 2 && test_vp_refreshed == before); /* unchanged: no refresh */
    /* Off again (a session without the option): every resolved slot, as before. */
    pilot_view_present = 0;
    stats.issued = 36;
    assert(view_frame(36) && view_count == 3 && !view_points_source.nobody_mask);
    view_set_attention_override = NULL;
    view_active = 0;
    view_latched = 0;
    view_count = 0;
    view_points_source.nobody = 0;
    view_points_source.nobody_mask = 0;
    memset(view_slots, 0, sizeof(view_slots));
    pilot_slot_count = saved_pilots;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    test_vp_objects();
    test_vp_reset();
    pilot_delay = saved_delay;
    pilot_absent = saved_absent;
    pilot_rejoin = saved_rejoin;
    pilot_dropped = saved_dropped;
    memcpy(pilot_from, saved_from, sizeof(saved_from));
    memcpy(pilot_until, saved_until, sizeof(saved_until));
    memcpy(pilot_enroll, saved_enroll, sizeof(saved_enroll));
    memcpy(pilot_drop_from, saved_drop, sizeof(saved_drop));
    view_trigger_mode = saved_trigger;
    view_ui_mode = saved_ui_mode;
    view_rows_armed = saved_rows;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    *(void **)(X4P(X4_RVA_UNIVERSE_INSTANCE)) = NULL;
    VirtualFree(view_page, 0, MEM_RELEASE);
    view_page = NULL;
    printf("view present tests PASS\n");
}
static void test_view_phantoms(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread;
    uint32_t saved_active = stats.active;
    unsigned saved_pilots = pilot_slot_count;
    int saved_trigger = view_trigger_mode, saved_ui_mode = view_ui_mode, saved_rows = view_rows_armed;
    view_trigger_mode = VIEW_TRIGGER_OFF;
    view_ui_mode = VIEW_UI_OFF;
    view_rows_armed = 0;
    if (!view_page) {
        view_page = view_page_near();
    }
    assert(view_page);
    if (!view_lock_ready) {
        InitializeCriticalSection(&view_lock);
        view_lock_ready = 1;
    }
    test_vp_objects();
    test_vp_reset();
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    stats.issued = 0;
    view_points_phantoms.lookup = test_vv_lookup;
    view_points_phantoms.hop = 0;
    view_points_phantoms.players = view_points_phantom_set.count = 0;
    test_vv_gone[0] = test_vv_gone[1] = 0;
    const uint64_t r1[2] = {0xa1, 0xb1}, r2[1] = {0xc1}, bad[1] = {0};
    /* Arming: installed, players mode, before the first admitted frame, on the MoveWorker, whole tick counts; routes after it. */
    view_mode = VIEW_PLAYERS;
    assert(!view_extra_arm(10, 5));
    view_installed = 1;
    view_mode = VIEW_OBSERVE;
    assert(!view_extra_arm(10, 5));
    view_mode = VIEW_PLAYERS;
    stats.issued = 3;
    assert(!view_extra_arm(10, 5));
    stats.issued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!view_extra_arm(10, 5));
    ui_thread = GetCurrentThreadId();
    assert(!view_extra_arm(0, 0) && !view_extra_arm(1.5, 0) && !view_extra_arm(10, -1) &&
           !view_extra_arm(NAN, 0) && !view_extra_route(r1, 2));
    assert(view_extra_arm(10, 5) && view_extra_route(r1, 2) && view_extra_route(r2, 1) &&
           view_points_phantoms.players == 2);
    assert(!view_extra_route(bad, 1) && !view_extra_route(r1, 0) &&
           !view_extra_route(r1, VIEW_EXTRA_STOPS + 1) && view_points_phantoms.players == 2);
    /* The connected player is the live player object; phantom 1 rides a (stop 0), phantom 2 the one object of its route. */
    view_active = 1;
    view_set_attention_override = test_vp_set_attention;
    test_vp_refreshed = 0;
    pilot_slot_count = 0;
    stats.issued = 5;
    assert(view_frame(5) && view_count == 1 && x4_component_pointer(view_points[0]) == &test_vp_player);
    assert(view_points_phantom_set.count == 2 &&
           x4_component_pointer(view_points_phantom_set.points[0]) == &test_vp_a &&
           view_points_phantom_set.ids[0] == test_vp_a.id &&
           x4_component_pointer(view_points_phantom_set.points[1]) == &test_vp_inner &&
           view_points_phantoms.moves == 1);
    assert(test_vp_refreshed == 2 && test_vp_refresh_log[0] == &test_vp_a &&
           test_vp_refresh_log[1] == &test_vp_zone); /* a's chain; the others keep no own attention */
    uint64_t before = view_points_counts.evaluations;
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 9 &&
           view_points_counts.evaluations == before + 3); /* the player 4, a 9, the third 4 */
    stats.issued = 6;
    assert(view_frame(6) && view_points_phantoms.moves == 1 &&
           test_vp_refreshed == 2); /* same stops: no refresh */
    /* Tick 10: phantom 1 hops to b (stop 1); a's chain and b's are recomputed; phantom 2 (5 ticks ahead, one stop) stays. */
    stats.issued = 10;
    assert(view_frame(10) && view_points_phantom_set.count == 2 &&
           x4_component_pointer(view_points_phantom_set.points[0]) == &test_vp_b &&
           x4_component_pointer(view_points_phantom_set.points[1]) == &test_vp_inner &&
           view_points_phantoms.moves == 2);
    assert(test_vp_refreshed == 2 + 2 + 1 && test_vp_refresh_log[2] == &test_vp_a &&
           test_vp_refresh_log[3] == &test_vp_zone && test_vp_refresh_log[4] == &test_vp_zone);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 7);
    /* A ship that flies into another zone is a change too. */
    test_vp_b.parent = &test_vp_zone2;
    stats.issued = 11;
    assert(view_frame(11) && view_points_phantoms.moves == 3 &&
           x4_component_pointer(view_points_phantoms.zone[0]) == &test_vp_zone2);
    /* b is gone: the route's next stop; the one-stop route gone: one view point less, counted. */
    test_vv_gone[0] = 0xb1;
    stats.issued = 12;
    assert(view_frame(12) && view_points_phantom_set.count == 2 &&
           x4_component_pointer(view_points_phantom_set.points[0]) == &test_vp_a &&
           !view_points_phantoms.gone);
    test_vv_gone[1] = 0xc1;
    stats.issued = 13;
    assert(view_frame(13) && view_points_phantom_set.count == 1 &&
           x4_component_pointer(view_points_phantom_set.points[0]) == &test_vp_a &&
           view_points_phantoms.gone == 1);
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 9);
    /* A view point whose object changed under the latch is not asked. */
    view_points_phantom_set.ids[0] ^= 1;
    assert(view_attention(x4_component_from_pointer(&test_vp_zone)) == 4);
    view_points_phantom_set.ids[0] ^= 1;
    char status[2048];
    assert(view_status(status, sizeof(status)) > 0 && strstr(status, " phantoms=1/2 moves=5 gone=1"));
    view_set_attention_override = NULL;
    view_active = 0;
    view_points_phantoms.lookup = view_extra_engine_lookup;
    view_points_phantoms.hop = view_points_phantoms.stagger = view_points_phantoms.players =
            view_points_phantom_set.count = 0;
    view_points_phantoms.moves = view_points_phantoms.gone = 0;
    memset(view_points_phantoms.routes, 0, sizeof(view_points_phantoms.routes));
    memset(view_points_phantom_set.points, 0, sizeof(view_points_phantom_set.points));
    pilot_slot_count = saved_pilots;
    test_vp_player.parent = NULL;
    test_vp_objects();
    test_vp_reset();
    view_trigger_mode = saved_trigger;
    view_ui_mode = saved_ui_mode;
    view_rows_armed = saved_rows;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    stats.active = saved_active;
    *(void **)(X4P(X4_RVA_UNIVERSE_INSTANCE)) = NULL;
    VirtualFree(view_page, 0, MEM_RELEASE);
    view_page = NULL;
    printf("view points phantom players tests PASS\n");
}

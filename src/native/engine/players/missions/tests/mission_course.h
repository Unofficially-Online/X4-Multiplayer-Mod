{
    uintptr_t was[2];
    memcpy(was, manager + UIMIS_MISSIONS, 16);
    const uintptr_t three[2] = {(uintptr_t)list, (uintptr_t)list + 3 * UIMIS_MISSION_SIZE};
    const uintptr_t two[2] = {(uintptr_t)list, (uintptr_t)list + 2 * UIMIS_MISSION_SIZE};
    for (unsigned i = 0; i < 3; i++) {
        const uint64_t id = 82u + i;
        memcpy(list + i * UIMIS_MISSION_SIZE, &id, 8);
    }
    memcpy(manager + UIMIS_MISSIONS, three, 16);
    const DWORD ui_was = ui_thread;
    script_rng_frame *const current_was = script_rng_current;
    const unsigned scope_was = pstk_scope_slot;
    static script_rng_frame guidance;
    memset(&guidance, 0, sizeof(guidance));
    guidance.id.kind = SCRIPT_RNG_MD;
    strcpy(guidance.id.name, "Guidance.EndGuidance");
    ui_thread = GetCurrentThreadId();
    script_rng_current = NULL;
    pstk_scope_slot = 0;
    pres_open = 0;
    mpp_active_open = 0;
    mpp_a1_open = 0;
    mpp_local_slot_test = tmo_local;
    mpp_mission_owner_test = tmo_course_owner;
    mpp_course_test = tmo_course;
    mpp_active_own_test = NULL;
    memset(mpp_active, 0, sizeof(mpp_active));
    memset(mpp_course, 0, sizeof(mpp_course));
    memset(mpp_course_base, 0, sizeof(mpp_course_base));
    mpp_active_courses = 0;
    mpp_active_refused = mpp_active_repaired = 0;
    assert(mpp_is_course(84) && !mpp_is_course(83) && !mpp_is_course(0));
    /* the continue's first frame, client 1, the saver's course is X4's active mission; the simulation has
     * none, the course is client 1's display */
    tmo_local_slot = 1;
    mpp_a1_known = 0;
    mpp_a1_left = 0;
    TMO_SET(84, 2);
    unsigned c = mpp_a1_enter(1);
    assert(c == MPP_FRAME_A1 && mpp_a1_known && !mpp_active[1] && TMO_ACTIVE(0, 0));
    mpp_a1_leave();
    assert(!mpp_active[1] && mpp_course[1] == 84 && !mpp_course_base[1] && TMO_ACTIVE(84, 2) &&
           mpp_a1_left == 84);
    /* EndGuidance on client 1 alone: the course leaves the vector, X4's value none; slot 1's simulation
     * stays none */
    script_rng_current = &guidance;
    c = mpp_a1_enter(1);
    assert(c && mpp_a1_guidance && TMO_ACTIVE(84, 2));
    memcpy(manager + UIMIS_MISSIONS, two, 16);
    TMO_SET(0, 0);
    mpp_a1_leave();
    assert(!mpp_active[1] && !mpp_course[1] && TMO_ACTIVE(0, 0));
    /* GenericMissions on player 1's sector change: the frame runs on none */
    script_rng_current = NULL;
    c = mpp_a1_enter(1);
    assert(c && TMO_ACTIVE(0, 0));
    mpp_a1_leave();
    assert(!mpp_active[1] && TMO_ACTIVE(0, 0));
    /* client 2, the same first frame learns none, the course is no display there; it never ends there,
     * and slot 1's frames run on none all the same */
    memcpy(manager + UIMIS_MISSIONS, three, 16);
    tmo_local_slot = 2;
    mpp_a1_known = 0;
    mpp_a1_left = 0;
    mpp_course[1] = 0;
    TMO_SET(84, 2);
    c = mpp_a1_enter(1);
    assert(c && !mpp_active[1] && TMO_ACTIVE(0, 0));
    mpp_a1_leave();
    assert(!mpp_active[1] && !mpp_course[1] && TMO_ACTIVE(0, 0));
    c = mpp_a1_enter(1);
    assert(c && TMO_ACTIVE(0, 0));
    mpp_a1_leave();
    assert(!mpp_active[1] && TMO_ACTIVE(0, 0));
    /* a frame leaves the course as X4's active mission (its list's next one): slot 1 keeps 83 while it
     * is a mission */
    tmo_local_slot = 1;
    mpp_active[1] = 83;
    mpp_a1_left = 83;
    TMO_SET(83, 1);
    c = mpp_a1_enter(1);
    assert(c && TMO_ACTIVE(83, 1));
    TMO_SET(84, 2);
    mpp_a1_leave();
    assert(mpp_active[1] == 83 && TMO_ACTIVE(83, 1));
    /* slot 2's simulation scope alike: its own 82 stays */
    mpp_active[2] = 82;
    mpp_active_enter(2, 0);
    assert(mpp_active_open == 2 && TMO_ACTIVE(82, 0));
    TMO_SET(84, 2);
    mpp_active_leave(2, 1);
    assert(mpp_active[2] == 82 && TMO_ACTIVE(83, 1) && !mpp_active_refused);
    /* a continue's mpp_active_set of the course: none for the simulation on every client, client k's
     * display */
    assert(mpp_active_set(1, 84) && !mpp_active[1] && mpp_course[1] == 84 && TMO_ACTIVE(84, 2) &&
           mpp_a1_left == 84);
    tmo_local_slot = 2;
    mpp_course[1] = 0;
    assert(mpp_active_set(1, 84) && !mpp_active[1] && !mpp_course[1] && TMO_ACTIVE(0, 0));
    assert(mpp_active_set(2, 84) && !mpp_active[2] && mpp_course[2] == 84 && !mpp_course_base[2]);
    /* the continue's repair before player 1's first frame: "1:54" on both clients, none for the simulation */
    {
        char out[64];
        mpp_a1_known = 0;
        mpp_active[2] = 0;
        TMO_SET(84, 2);
        assert(mpp_active_repair(out, sizeof(out)) > 0 && !strcmp(out, "1:54") && mpp_a1_known &&
               !mpp_active[1] && TMO_ACTIVE(0, 0));
        tmo_local_slot = 1;
        mpp_a1_known = 0;
        mpp_course[1] = 0;
        TMO_SET(84, 2);
        assert(mpp_active_repair(out, sizeof(out)) > 0 && !strcmp(out, "1:54") && !mpp_active[1] &&
               mpp_course[1] == 84 && TMO_ACTIVE(84, 2));
        assert(mpp_active_repaired == 2);
    }
    {
        char text[4096];
        assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " courses=9"));
    }
    /* Issue #38 Bug 1: U::Mission::NotifyRemoved suppresses another slot's completion/failure/aborted HUD banner. */
    {
        const unsigned depth_was = mpp_depth;
        const uint64_t owned_p2 = 82u, unowned = 84u;
        tmo_local_slot = 1;
        assert(!mpp_remove_notify_keep(&owned_p2)); /* P2's mission suppressed on Client 1 */
        assert(mpp_remove_notify_keep(&unowned)); /* shared unowned mission shown on Client 1 */
        tmo_local_slot = 2;
        assert(mpp_remove_notify_keep(&owned_p2)); /* P2's mission shown on Client 2 */
        assert(mpp_remove_notify_keep(&unowned)); /* shared unowned mission shown on Client 2 */
        /* Fallback to mpp_show_slot() when mission_owner is 0 inside slot 2's owned frame. */
        pstk_scope_slot = 2;
        mpp_depth = 1;
        tmo_local_slot = 1;
        assert(!mpp_remove_notify_keep(&unowned));
        tmo_local_slot = 2;
        assert(mpp_remove_notify_keep(&unowned));
        pstk_scope_slot = 0;
        mpp_depth = depth_was;
    }
    /* Issue #38 Bug 3: Guidance.NearComponent's 3s delayed actions enter via mpp_sched_actions with
     * script_rng_current == NULL. mpp_a1_enter_cue recognizes the static Guidance cue (definition == 0),
     * puts Client 2's course active so RemoveMission fires SetActiveMission, and refreshes the local HUD
     * when X4's activate="previous" picks a foreign mission instead of mpp_display(m, 2). */
    {
        static _Alignas(16) unsigned char fake_near[0x200], fake_script[0x80];
        memset(fake_near, 0, sizeof(fake_near));
        memset(fake_script, 0, sizeof(fake_script));
        {
            const uintptr_t script_ptr = (uintptr_t)fake_script;
            const uint64_t len = 8, cap = 15;
            memcpy(fake_near + UIMIS_DEFINITION_MODULE, &script_ptr, 8); /* definition == 0: static cue */
            memcpy(fake_script + UIMIS_MODULE_NAME, "Guidance", 9);
            memcpy(fake_script + UIMIS_MODULE_NAME + X4_OFF_STD_STRING_SIZE, &len, 8);
            memcpy(fake_script + UIMIS_MODULE_NAME + X4_OFF_STD_STRING_CAPACITY, &cap, 8);
        }
        memcpy(manager + UIMIS_MISSIONS, three, 16);
        script_rng_current = NULL;
        tmo_local_slot = 2;
        mpp_a1_known = 1;
        mpp_active[1] = 83;
        mpp_active[2] = 0;
        mpp_course[2] = 84;
        mpp_course_base[2] = 0;
        mpp_a1_left = 83;
        TMO_SET(83, 1);
        tmo_hud_refreshes = 0;
        mpp_hud_refresh_test = tmo_hud_refresh;
        c = mpp_a1_enter_cue(1, fake_near);
        assert(c == MPP_FRAME_A1 && mpp_a1_guidance && TMO_ACTIVE(84, 2));
        /* RemoveMission removes 84 and activate="previous" picks 83 (foreign/unowned); course_keep refuses or
         * clears 84, and HUD refreshes to Client 2's displayed mission (0). */
        tmo_active_own_slot = 2;
        tmo_active_own_id = 82;
        mpp_active_own_test = tmo_active_own;
        memcpy(manager + UIMIS_MISSIONS, two, 16);
        TMO_SET(83, 1);
        mpp_a1_leave();
        assert(!mpp_course[2] && mpp_active[1] == 83 && TMO_ACTIVE(83, 1) && tmo_hud_refreshes == 1);
        /* When RemoveMission clears active to 0 and Client 2 has no underlying mission (display == 0 == now),
         * X4 already posted SetActiveMission(0) so no redundant refresh is triggered. */
        memcpy(manager + UIMIS_MISSIONS, three, 16);
        mpp_course[2] = 84;
        mpp_course_base[2] = 0;
        tmo_hud_refreshes = 0;
        c = mpp_a1_enter_cue(1, fake_near);
        assert(c == MPP_FRAME_A1 && mpp_a1_guidance && TMO_ACTIVE(84, 2));
        memcpy(manager + UIMIS_MISSIONS, two, 16);
        TMO_SET(0, 0);
        mpp_a1_leave();
        assert(!mpp_course[2] && mpp_active[1] == 83 && TMO_ACTIVE(83, 1) && tmo_hud_refreshes == 0);
        mpp_active_own_test = NULL;
        mpp_hud_refresh_test = NULL;
    }
    /* A course is one client's own: 'gained' and 'lost' the active place, raised in a Guidance frame, reach the Guidance
     * script's cues only. Outside such a frame, and any other event, every listener hears. */
    {
        static _Alignas(16) unsigned char other[0x200], near_cue[0x200], scripts[2][0x80];
        static const char *const names[2] = {"RML_Patrol", "Guidance"};
        unsigned char *const cue[2] = {other, near_cue};
        const LONG64 unheard_was = mpp_course_unheard;
        const int armed_was = mpp_armed;
        mpp_armed = 1;
        memset(scripts, 0, sizeof(scripts));
        for (unsigned i = 0; i < 2; i++) {
            const uintptr_t script_ptr = (uintptr_t)scripts[i];
            memset(cue[i], 0, 0x200);
            memcpy(cue[i] + UIMIS_DEFINITION_MODULE, &script_ptr, 8);
            test_npc_string(scripts[i] + UIMIS_MODULE_NAME, names[i]);
        }
        const uint32_t events[4] = {X4_MD_EVENT_MISSION_ACTIVATED, X4_MD_EVENT_MISSION_DEACTIVATED, 0x633u, 0u};
        mpp_a1_open = 0;
        mpp_a1_guidance = 0;
        for (unsigned frame = 0; frame < 3; frame++) { /* no frame, the Guidance script's, its delayed actions */
            script_rng_current = frame == 1 ? &guidance : NULL;
            mpp_a1_open = mpp_a1_guidance = frame == 2;
            for (unsigned e = 0; e < 4; e++) {
                memcpy(other + 0x18, &events[e], 4);
                memcpy(near_cue + 0x18, &events[e], 4);
                assert(mpp_course_silent(other) == (frame && e < 2));
                assert(!mpp_course_silent(near_cue));
            }
        }
        assert(mpp_course_unheard == unheard_was + 4 && !mpp_course_silent(NULL));
        memcpy(other + 0x18, &events[0], 4);
        mpp_armed = 0;
        assert(!mpp_course_silent(other)); /* off = X4's own */
        mpp_armed = armed_was;
        script_rng_current = NULL;
        mpp_a1_open = mpp_a1_guidance = 0;
    }
    /* The host clicks a mission while their own course runs: the course ends by X4's own script and the click runs on
     * the mission every client has; without a course, or on another client, nothing is told and nothing changes. */
    {
        const int armed_was = mpp_armed;
        const LONG64 ended_was = mpp_course_ended;
        mpp_armed = 1;
        memcpy(manager + UIMIS_MISSIONS, three, 16);
        tmo_local_slot = 1;
        mpp_a1_known = 1;
        mpp_active[1] = 83;
        mpp_course[1] = 84;
        mpp_course_base[1] = 83;
        mpp_a1_left = 84;
        TMO_SET(84, 2);
        tmo_course_raised = 0;
        mpp_course_raise_test = tmo_course_raise;
        mpp_course_end(2); /* player 2's click on client 1 */
        assert(!tmo_course_raised && mpp_course[1] == 84 && TMO_ACTIVE(84, 2));
        mpp_course_end(1);
        assert(tmo_course_raised == 1 && !mpp_course[1] && mpp_active[1] == 83 && TMO_ACTIVE(83, 1) &&
               mpp_a1_left == 83 && mpp_course_ended == ended_was + 1);
        mpp_course_end(1);
        assert(tmo_course_raised == 1 && TMO_ACTIVE(83, 1));
        /* the display is a mission that is no course: nobody is told that it lost a place it never had */
        mpp_course[1] = 82;
        mpp_course_base[1] = 83;
        mpp_a1_left = 82;
        TMO_SET(82, 0);
        mpp_course_end(1);
        assert(tmo_course_raised == 1 && !mpp_course[1] && TMO_ACTIVE(83, 1) && mpp_a1_left == 83);
        /* client 2: the course is the display of slot 2, X4's value is slot 1's all the time */
        tmo_local_slot = 2;
        mpp_active[2] = 82;
        mpp_course[2] = 84;
        mpp_course_base[2] = 82;
        mpp_course_end(1); /* the host's click on client 2 */
        assert(tmo_course_raised == 1 && mpp_course[2] == 84 && TMO_ACTIVE(83, 1));
        mpp_course_end(2);
        assert(tmo_course_raised == 2 && !mpp_course[2] && mpp_active[2] == 82 && TMO_ACTIVE(83, 1));
        mpp_course_raise_test = NULL;
        mpp_armed = armed_was;
    }
    /* The mission under a course goes (completed, failed, aborted): X4 takes the one that was active before it, or
     * none, and the course goes on over that. A mission made in the same frame takes the place from the course. */
    {
        static const struct {
            uint64_t before[3], after[3], picked, shown; /* 83 goes, 84 is the course */
            unsigned left;
        } go[4] = {
                {{82, 83, 84}, {82, 84}, 0, 84, 2}, /* X4 takes none */
                {{81, 83, 84}, {81, 84}, 81, 84, 2}, /* ...the one before it */
                {{83, 84, 0}, {84, 85}, 85, 85, 2}, /* ...a new one */
                {{82, 83, 84}, {82, 83, 84}, 0, 0, 3}, /* 83 stays, only not active: the simulation moved on */
        };
        const int armed_was = mpp_armed;
        mpp_armed = 1;
        mpp_a1_known = 1;
        script_rng_current = NULL;
        for (unsigned i = 0; i < 4; i++) {
            const int goes_on = i < 2;
            uintptr_t missions[2] = {(uintptr_t)list, 0};
            for (unsigned slot = 1; slot < 3; slot++) { /* the host on client 1, player 2 on client 2 */
                const LONG64 kept_was = mpp_course_kept;
                const uint64_t held = slot == 1 ? 84u : 0u; /* X4's value between the frames is client 1's display */
                for (unsigned n = 0; n < 3; n++) {
                    memcpy(list + n * UIMIS_MISSION_SIZE, &go[i].before[n], 8);
                }
                missions[1] = missions[0] + (go[i].before[2] ? 3u : 2u) * UIMIS_MISSION_SIZE;
                memcpy(manager + UIMIS_MISSIONS, missions, 16);
                tmo_local_slot = slot;
                memset(mpp_active, 0, sizeof(mpp_active));
                memset(mpp_course, 0, sizeof(mpp_course));
                mpp_active[slot] = mpp_course_base[slot] = 83;
                mpp_course[slot] = 84;
                mpp_a1_left = held;
                TMO_SET(held, 0);
                if (slot == 1) {
                    assert(mpp_a1_enter(1) == MPP_FRAME_A1);
                } else {
                    mpp_active_enter(2, 0);
                }
                assert(TMO_ACTIVE(83, 1) || i == 2);
                for (unsigned n = 0; n < go[i].left; n++) {
                    memcpy(list + n * UIMIS_MISSION_SIZE, &go[i].after[n], 8);
                }
                missions[1] = missions[0] + go[i].left * UIMIS_MISSION_SIZE;
                memcpy(manager + UIMIS_MISSIONS, missions, 16);
                TMO_SET(go[i].picked, 0);
                if (slot == 1) {
                    mpp_a1_leave();
                } else {
                    mpp_active_leave(2, 1);
                }
                assert(mpp_active[slot] == go[i].picked);
                assert(mpp_course_kept == kept_was + goes_on);
                if (slot == 1) {
                    assert(mpp_a1_left == go[i].shown); /* X4's value between the frames is the host's display */
                } else {
                    mpp_active_enter(2, 1);
                    assert(!memcmp(manager + MPP_MGR_ACTIVE, &go[i].shown, 8)); /* what player 2's screen reads */
                    mpp_active_leave(2, 0);
                }
            }
        }
        /* another client has no course of slot 2's: nothing is kept, nothing is drawn */
        const LONG64 kept_was = mpp_course_kept;
        const uintptr_t all[2] = {(uintptr_t)list, (uintptr_t)list + 3 * UIMIS_MISSION_SIZE};
        memcpy(manager + UIMIS_MISSIONS, all, 16);
        tmo_local_slot = 1;
        memset(mpp_course, 0, sizeof(mpp_course));
        mpp_active[2] = 83;
        mpp_active_enter(2, 0);
        const uint64_t gone = 81;
        memcpy(list + UIMIS_MISSION_SIZE, &gone, 8);
        TMO_SET(0, 0);
        mpp_active_leave(2, 1);
        assert(!mpp_active[2] && mpp_course_kept == kept_was && !mpp_course[2]);
        for (unsigned i = 0; i < 3; i++) {
            const uint64_t id = 82u + i;
            memcpy(list + i * UIMIS_MISSION_SIZE, &id, 8);
        }
        mpp_armed = armed_was;
    }
    /* A Guidance frame leaves the order in which missions were active as it found it (activate="previous" reads it);
     * the course made in it has no number. Any other frame's changes stay. */
    {
        static _Alignas(16) unsigned char course_cue[0x200], script[0x80];
        const uintptr_t script_at = (uintptr_t)script, missions = (uintptr_t)list;
        const uint64_t length = 8, capacity = 15;
        const int armed_was = mpp_armed;
        const LONG64 back_was = mpp_order_back, left_was = mpp_order_left;
        memset(course_cue, 0, sizeof(course_cue));
        memset(script, 0, sizeof(script));
        memcpy(course_cue + UIMIS_DEFINITION_MODULE, &script_at, 8);
        memcpy(script + UIMIS_MODULE_NAME, "Guidance", 9);
        memcpy(script + UIMIS_MODULE_NAME + X4_OFF_STD_STRING_SIZE, &length, 8);
        memcpy(script + UIMIS_MODULE_NAME + X4_OFF_STD_STRING_CAPACITY, &capacity, 8);
#define TMO_NUMBER(i, n) memcpy(list + (i) * UIMIS_MISSION_SIZE + MPP_MISSION_ACTIVE_NUMBER, &(uint32_t){n}, 4)
#define TMO_NUMBER_IS(i, n) \
    (!memcmp(list + (i) * UIMIS_MISSION_SIZE + MPP_MISSION_ACTIVE_NUMBER, &(uint32_t){n}, 4))
#define TMO_NEXT(n) memcpy(manager + MPP_MGR_ACTIVE_NEXT, &(uint32_t){n}, 4)
#define TMO_NEXT_IS(n) (!memcmp(manager + MPP_MGR_ACTIVE_NEXT, &(uint32_t){n}, 4))
#define TMO_COUNT(n) memcpy(manager + UIMIS_MISSIONS + 8, &(uintptr_t){missions + (n) * UIMIS_MISSION_SIZE}, 8)
        mpp_armed = 1;
        script_rng_current = NULL;
        tmo_local_slot = 1;
        memset(mpp_active, 0, sizeof(mpp_active));
        memset(mpp_course, 0, sizeof(mpp_course));
        mpp_a1_known = 1;
        mpp_active[1] = mpp_a1_left = 83;
        memcpy(manager + UIMIS_MISSIONS, &missions, 8);
        TMO_COUNT(2); /* 82 (number 4) and 83 (7), which is active */
        TMO_NUMBER(0, 4);
        TMO_NUMBER(1, 7);
        TMO_NEXT(8);
        TMO_SET(83, 1);
        tmo_active_own_slot = 1; /* 84 has no cue here: it stands for player 1's own course */
        tmo_active_own_id = 84;
        mpp_active_own_test = tmo_active_own;
        /* the course 84 is made and takes the place */
        c = mpp_frame_enter(course_cue);
        assert((c & MPP_FRAME_ORDER) && (c & MPP_FRAME_A1) && mpp_a1_guidance);
        TMO_COUNT(3);
        TMO_NUMBER(2, 8);
        TMO_NEXT(9);
        TMO_SET(84, 2);
        mpp_frame_leave(c);
        assert(mpp_course[1] == 84 && mpp_active[1] == 83);
        assert(TMO_NUMBER_IS(0, 4) && TMO_NUMBER_IS(1, 7) && TMO_NUMBER_IS(2, 0) && TMO_NEXT_IS(8));
        assert(mpp_order_back == back_was + 1);
        /* it ends, nothing is active: X4 writes 0 into every number */
        c = mpp_frame_enter(course_cue);
        assert(c & MPP_FRAME_ORDER);
        TMO_COUNT(2);
        TMO_NUMBER(0, 0);
        TMO_NUMBER(1, 0);
        TMO_SET(0, 0);
        mpp_frame_leave(c);
        assert(TMO_NUMBER_IS(0, 4) && TMO_NUMBER_IS(1, 7) && TMO_NEXT_IS(8) && mpp_active[1] == 83);
        assert(mpp_order_back == back_was + 3 && mpp_order_left == left_was);
        /* another script's frame: its change stays */
        memcpy(script + UIMIS_MODULE_NAME, "Guidelet", 9);
        c = mpp_frame_enter(course_cue);
        assert(!(c & MPP_FRAME_ORDER));
        TMO_NUMBER(0, 8);
        TMO_NEXT(9);
        mpp_frame_leave(c);
        assert(TMO_NUMBER_IS(0, 8) && TMO_NEXT_IS(9) && mpp_order_back == back_was + 3);
        TMO_COUNT(3);
        mpp_active_own_test = NULL;
        mpp_armed = armed_was;
#undef TMO_COUNT
#undef TMO_NEXT_IS
#undef TMO_NEXT
#undef TMO_NUMBER_IS
#undef TMO_NUMBER
    }
    mpp_course_test = NULL;
    mpp_mission_owner_test = NULL;
    mpp_local_slot_test = NULL;
    tmo_local_slot = 1;
    ui_thread = ui_was;
    script_rng_current = current_was;
    pstk_scope_slot = scope_was;
    mpp_active_open = 0;
    memset(mpp_active, 0, sizeof(mpp_active));
    memset(mpp_course, 0, sizeof(mpp_course));
    memset(mpp_course_base, 0, sizeof(mpp_course_base));
    mpp_a1_known = 0;
    mpp_a1_left = 0;
    mpp_active_courses = 0;
    mpp_active_refused = mpp_active_repaired = 0;
    memcpy(manager + UIMIS_MISSIONS, was, 16);
    TMO_SET(82, 0);
}

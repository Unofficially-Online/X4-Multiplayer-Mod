/* presentation/ui/menus/md_presentation.h on synthetic memory: the vtable slots, the owner rule, the refusals and the restore. */
static struct {
    unsigned ran[MDP_ACTIONS];
    unsigned cancels;
    void *cancelled;
} tmdp;
#define TEST_MDP_STOCK(i)                                                 \
    static void test_mdp_stock_##i(void *node, void *exec, void *frame) { \
        (void)node;                                                       \
        (void)exec;                                                       \
        (void)frame;                                                      \
        ++tmdp.ran[i];                                                    \
    }
TEST_MDP_STOCK(0)
TEST_MDP_STOCK(1)
TEST_MDP_STOCK(2)
TEST_MDP_STOCK(3)
TEST_MDP_STOCK(4)
TEST_MDP_STOCK(5)
TEST_MDP_STOCK(6)
TEST_MDP_STOCK(7)
TEST_MDP_STOCK(8)
TEST_MDP_STOCK(9)
TEST_MDP_STOCK(10)
TEST_MDP_STOCK(11)
TEST_MDP_STOCK(12)
TEST_MDP_STOCK(13)
TEST_MDP_STOCK(14)
TEST_MDP_STOCK(15)
TEST_MDP_STOCK(16)
#ifdef X4MP_RUST_MD_PRESENTATION
static char tmdp_marks[96];
static void test_mdp_mark(const char *name) {
    snprintf(tmdp_marks + strlen(tmdp_marks), sizeof(tmdp_marks) - strlen(tmdp_marks), "%s:%u ", name + 6,
             tmdp.ran[16]);
}
#endif
static unsigned char test_mdp_cancel(void *manager, unsigned char force) {
    assert(!force);
    tmdp.cancelled = manager;
    ++tmdp.cancels;
    return 1;
}
static void test_md_presentation(void) {
    static const mdp_fn stock[MDP_ACTIONS] = {
            test_mdp_stock_0,  test_mdp_stock_1,  test_mdp_stock_2,  test_mdp_stock_3,  test_mdp_stock_4,
            test_mdp_stock_5,  test_mdp_stock_6,  test_mdp_stock_7,  test_mdp_stock_8,  test_mdp_stock_9,
            test_mdp_stock_10, test_mdp_stock_11, test_mdp_stock_12, test_mdp_stock_13, test_mdp_stock_14,
            test_mdp_stock_15, test_mdp_stock_16};
    const uint64_t issued_was = stats.issued;
    const DWORD ui_was = ui_thread;
    const uint32_t active_was = stats.active, slot_was = stats.slot;
    const unsigned scope_was = pstk_scope_slot, depth_was = mpp_depth, depth1_was = mpp_depth1;
    void *slot_was_at[MDP_ACTIONS];
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        memcpy(&slot_was_at[i], X4P(mdp_actions[i].vtable) + MDP_SLOT, 8);
        void *stock_at = X4P(mdp_actions[i].execute);
        memcpy(X4P(mdp_actions[i].vtable) + MDP_SLOT, &stock_at, 8);
        for (unsigned j = 0; j < i; j++) {
            assert(mdp_actions[j].vtable != mdp_actions[i].vtable &&
                   mdp_actions[j].execute != mdp_actions[i].execute);
        }
    }
    mdp_armed = 0;
    memset(mdp_installed, 0, sizeof(mdp_installed));
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    stats.slot = 1;
    pstk_scope_slot = 0;
    mpp_depth = 0;
    mpp_depth1 = 0;
    /* Before the first tick, on the frame thread, every slot the stock function: else nothing is swapped. */
    stats.issued = 1;
    assert(!mdp_arm() && !strcmp(mdp_why, "late_or_thread"));
    stats.issued = 0;
    stats.active = 0;
    assert(!mdp_arm() && !strcmp(mdp_why, "not_started"));
    stats.active = 1; /* before the gate's start */
    {
        unsigned char *const found = image;
        image = NULL;
        assert(!mdp_arm() && !strcmp(mdp_why, "not_started"));
        image = found;
    }
    ui_thread = GetCurrentThreadId() + 1;
    assert(!mdp_arm());
    ui_thread = GetCurrentThreadId();
    {
        void *foreign = X4P(1);
        memcpy(X4P(mdp_actions[6].vtable) + MDP_SLOT, &foreign, 8);
        assert(!mdp_arm() && !strcmp(mdp_why, "open_menu") && !mdp_armed);
        for (unsigned i = 0; i < MDP_ACTIONS; i++) {
            void *now;
            memcpy(&now, X4P(mdp_actions[i].vtable) + MDP_SLOT, 8);
            assert(i == 6 || now == X4P(mdp_actions[i].execute));
        }
        void *stock_at = X4P(mdp_actions[6].execute);
        memcpy(X4P(mdp_actions[6].vtable) + MDP_SLOT, &stock_at, 8);
    }
    assert(mdp_arm() && mdp_armed && mdp_arm());
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        void *now;
        memcpy(&now, X4P(mdp_actions[i].vtable) + MDP_SLOT, 8);
        assert(now == (void *)mdp_wrappers[i] && mdp_installed[i] &&
               mdp_original[i] == (mdp_fn)(X4P(mdp_actions[i].execute)));
        mdp_original[i] = stock[i]; /* the test's stand-in for the stock function */
    }
    memset(tmdp.ran, 0, sizeof(tmdp.ran));
    /* Nobody's frame (the session's story, the world): runs on every client. X4 calls every action on its own node; the menu's
     * kind (+8) is read from it before the rules (perf/sector_owner/menus_told.rs). */
    static __attribute__((aligned(16))) unsigned char some_node[16];
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        mdp_wrappers[i](some_node, NULL, NULL);
    }
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        assert(tmdp.ran[i] == 1);
    }
    assert(mdp_runs == MDP_ACTIONS);
    /* An owned frame of slot 2: runs on client 2, not on client 1 or 3. */
    pstk_scope_slot = 2;
    mpp_depth = 1;
    stats.slot = 2;
    mdp_wrappers[0](NULL, NULL, NULL);
    assert(tmdp.ran[0] == 2 && !mdp_skips[0]);
    stats.slot = 1;
    mdp_wrappers[0](NULL, NULL, NULL);
    mdp_wrappers[10](NULL, NULL, NULL);
    assert(tmdp.ran[0] == 2 && tmdp.ran[10] == 1 && mdp_skips[0] == 1 && mdp_skips[10] == 1);
    stats.slot = 3;
    mdp_wrappers[5](NULL, NULL, NULL);
    assert(tmdp.ran[5] == 1 && mdp_skips[5] == 1);
    /* Slot 2's scope without an owned frame: non-notification actions still run (not a cue's presentation),
     * while show_notification (row 5) is isolated to slot 2's client. */
    mpp_depth = 0;
    stats.slot = 1;
    mdp_wrappers[7](NULL, NULL, NULL);
    assert(tmdp.ran[7] == 2 && !mdp_skips[7]);
    mdp_wrappers[5](NULL, NULL, NULL);
    assert(tmdp.ran[5] == 1 && mdp_skips[5] == 2 && mdp_notify_held == 1);
    stats.slot = 2;
    mdp_wrappers[5](NULL, NULL, NULL);
    assert(tmdp.ran[5] == 2 && mdp_skips[5] == 2);
    stats.slot = 1;
    /* Another thread, a stopped session: the stock function. */
    mpp_depth = 1;
    ui_thread = GetCurrentThreadId() + 1;
    mdp_wrappers[1](NULL, NULL, NULL);
    assert(tmdp.ran[1] == 2);
    ui_thread = GetCurrentThreadId();
    stats.active = 0;
    mdp_wrappers[1](NULL, NULL, NULL);
    assert(tmdp.ran[1] == 3 && !mdp_skips[1]);
    stats.active = 1;
    /* A frame of one of slot 1's own cues (no scope: the canonical player): on client 1, not on client 2. */
    pstk_scope_slot = 0;
    mpp_depth = 0;
    mpp_depth1 = 1;
    stats.slot = 1;
    mdp_wrappers[11](NULL, NULL, NULL);
    assert(tmdp.ran[11] == 2 && !mdp_skips[11]);
    stats.slot = 2;
    mdp_wrappers[11](NULL, NULL, NULL);
    assert(tmdp.ran[11] == 2 && mdp_skips[11] == 1);
    mpp_depth1 = 0;
    mdp_wrappers[11](NULL, NULL, NULL);
    assert(tmdp.ran[11] == 3 && mdp_skips[11] == 1); /* nobody's frame again */
    pstk_scope_slot = 2;
    mpp_depth = 1;
    stats.slot = 1;
    {
        char status[512];
        assert(mdp_status(status, sizeof(status)) > 0 && strstr(status, "armed=1 installed=17/17 ") &&
               strstr(status, "skipped=5 menu=0:0:0 ") && strstr(status, " notify=1"));
    }
    /* A script's Lua event runs on every client, also in slot 2's owned frame. With the marks on, ours stand
     * around it in the same queue and name the player asked: the frame's owner, else the open scope, else 0;
     * then the player whose notebook the script writes to: the open scope's, else player 1. */
    assert(!strcmp(mdp_actions[MDP_RAISE].name, "raise_lua_event"));
    mdp_wrappers[MDP_RAISE](NULL, NULL, NULL);
    assert(tmdp.ran[16] == 2 && !mdp_skips[16]);
#ifdef X4MP_RUST_MD_PRESENTATION
    tmdp_marks[0] = 0;
    mdp_mark_test = test_mdp_mark;
    mdp_wrappers[MDP_RAISE](NULL, NULL, NULL);
    assert(!tmdp_marks[0] && mdp_marks(1) && !mdp_marked);
    mdp_wrappers[MDP_RAISE](NULL, NULL, NULL);
    mpp_depth = 0;
    pstk_scope_slot = 3;
    mdp_wrappers[MDP_RAISE](NULL, NULL, NULL);
    pstk_scope_slot = 0;
    mdp_wrappers[MDP_RAISE](NULL, NULL, NULL);
    mpp_shown_slot = 2; /* a frame of nobody's that shows for slot 2 while no scope is open */
    mpp_shown_depth = 1;
    mdp_wrappers[MDP_RAISE](NULL, NULL, NULL);
    mpp_shown_slot = mpp_shown_depth = 0;
    assert(!strcmp(tmdp_marks, "For22:3 Done:4 For33:4 Done:5 For01:5 Done:6 For21:6 Done:7 ") &&
           mdp_marked == 4);
    ui_thread = GetCurrentThreadId() + 1;
    mdp_wrappers[MDP_RAISE](NULL, NULL, NULL);
    ui_thread = GetCurrentThreadId();
    assert(mdp_marked == 4 && tmdp.ran[16] == 8 && !mdp_marks(0));
    mdp_wrappers[MDP_RAISE](NULL, NULL, NULL);
    assert(mdp_marked == 4 && tmdp.ran[16] == 9);
    mdp_mark_test = NULL;
    pstk_scope_slot = 2;
    mpp_depth = 1;
#endif
    /* A live stream of slot 2 (md/cinematiccamera.xml in its owned frame): its banner, the banner's end
     * and the scene change's muffled sound run on client 2 alone; client 1 keeps its own screen and sound. */
    for (unsigned i = 13; i < 16; i++) {
        static const char *const names[] = {"show_overlay_text", "remove_overlay_text", "muffle_sound"};
        assert(!strcmp(mdp_actions[i].name, names[i - 13]));
        stats.slot = 1;
        mdp_wrappers[i](NULL, NULL, NULL);
        assert(tmdp.ran[i] == 1 && mdp_skips[i] == 1);
        stats.slot = 2;
        mdp_wrappers[i](NULL, NULL, NULL);
        assert(tmdp.ran[i] == 2 && mdp_skips[i] == 1);
        mdp_skips[i] = 0; /* the counts below are the earlier rows' */
    }
    stats.slot = 1;
    /* open_menu and a running conversation (the menu rule; the zero image has no pins, so it is switched on by hand): the
     * cancel X4's open_menu makes is decided alike on every client from the conversation's owner and the cue's slot. */
    {
        static __attribute__((aligned(16))) unsigned char node[16], manager[0x200];
        uint64_t set_was, manager_was;
        memcpy(&set_was, X4P(CONV_SET), 8);
        memcpy(&manager_was, X4P(CONV_MANAGER), 8);
        const uint64_t set = 1;
        unsigned char *const m = manager;
        memcpy(X4P(CONV_SET), &set, 8);
        memcpy(X4P(CONV_MANAGER), &m, 8);
        const uint32_t named_menu = 0x123;
        uint32_t type = named_menu;
        memcpy(node + 8, &type, 4);
        unsigned char *const manager_state = manager + 0x1a0;
        int state = 4;
        memcpy(manager_state, &state, 4);
        const int cvo_armed_was = cvo_armed;
        const unsigned cvo_owner_was = cvo_owner;
        cvo_armed = 1;
        cvo_owner = 1;
        mdp_menu_on = 1;
        conv_cancel_override = test_mdp_cancel;
        mdp_menu_kept = mdp_menu_cancelled = 0;
        memset(tmdp.ran, 0, sizeof(tmdp.ran));
        pstk_scope_slot = 2;
        mpp_depth = 1; /* the cue is slot 2's (player 2 docked) */
        stats.slot = 2;
        mdp_wrappers[6](node, NULL, NULL);
        stats.slot = 1;
        mdp_wrappers[6](node, NULL, NULL);
        assert(!tmdp.ran[6] && !tmdp.cancels &&
               mdp_menu_kept == 2); /* player 1's conversation: no client cancels it */
        cvo_owner = 0;
        stats.slot = 2;
        mdp_wrappers[6](node, NULL, NULL);
        assert(!tmdp.ran[6] && mdp_menu_kept == 3); /* nobody's: slot 1's */
        cvo_owner = 2;
        stats.slot = 2;
        mdp_wrappers[6](node, NULL, NULL);
        assert(tmdp.ran[6] == 1 && !tmdp.cancels); /* player 2's: client 2 runs it */
        stats.slot = 1;
        mdp_wrappers[6](node, NULL, NULL);
        assert(tmdp.ran[6] == 1 && tmdp.cancels == 1 && tmdp.cancelled == manager &&
               mdp_menu_cancelled == 1); /* client 1 cancels it as X4 does */
        state = 1;
        memcpy(manager_state, &state, 4);
        cvo_owner = 1;
        stats.slot = 2;
        mdp_wrappers[6](node, NULL, NULL);
        assert(tmdp.ran[6] == 2); /* idle: as before */
        state = 4;
        memcpy(manager_state, &state, 4);
        type = MDP_CONV_MENU;
        memcpy(node + 8, &type, 4);
        mdp_wrappers[6](node, NULL, NULL);
        assert(tmdp.ran[6] == 3 && mdp_menu_kept == 3); /* the conversation's own menu: as before */
        stats.slot = 1;
        mdp_wrappers[6](node, NULL, NULL);
        assert(tmdp.ran[6] == 4 && mdp_menu_kept == 3); /* and on client 1: its manager mark is simulation */
        type = named_menu;
        memcpy(node + 8, &type, 4);
        mpp_depth = 0;
        pstk_scope_slot = 0;
        stats.slot = 1;
        mdp_wrappers[6](node, NULL, NULL);
        assert(tmdp.ran[6] == 5 && mdp_menu_kept == 3 && tmdp.cancels == 1); /* nobody's frame: as before */
        {
            char status[512];
            assert(mdp_status(status, sizeof(status)) > 0 && strstr(status, " menu=1:3:1 "));
        }
        /* A trader menu opened by the conversation event of an unowned frame. */
        {
            const unsigned event_was = cvo_event_slot;
            memset(tmdp.ran, 0, sizeof(tmdp.ran));
            tmdp.cancels = 0;
            mdp_menu_cancelled = 0;
            mdp_menu_talk_held = 0;
            type = named_menu;
            memcpy(node + 8, &type, 4);
            mpp_depth = 0;
            mpp_depth1 = 0;
            pstk_scope_slot = 2;
            cvo_owner = 2;
            cvo_event_slot = 2;
            state = 4;
            memcpy(manager_state, &state, 4); /* Clients 1 and 3 cancel. */
            for (unsigned s = 1; s <= 3; s++) {
                stats.slot = s;
                mdp_wrappers[6](node, NULL, NULL);
            }
            assert(tmdp.ran[6] == 1 && tmdp.cancels == 2 && tmdp.cancelled == manager &&
                   mdp_menu_cancelled == 2 && !mdp_menu_talk_held);
            state = 1;
            memcpy(manager_state, &state, 4); /* nothing running: client 2 alone */
            for (unsigned s = 1; s <= 3; s++) {
                stats.slot = s;
                mdp_wrappers[6](node, NULL, NULL);
            }
            assert(tmdp.ran[6] == 2 && tmdp.cancels == 2 && mdp_menu_talk_held == 2);
            pstk_scope_slot = 0;
            cvo_owner = 1;
            cvo_event_slot = 1; /* slot 1's conversation (no scope): client 1 alone */
            for (unsigned s = 1; s <= 3; s++) {
                stats.slot = s;
                mdp_wrappers[6](node, NULL, NULL);
            }
            assert(tmdp.ran[6] == 3 && mdp_menu_talk_held == 4);
            stats.slot = 8;
            pstk_scope_slot = 8;
            cvo_owner = 8;
            cvo_event_slot = 8;
            mdp_wrappers[6](node, NULL, NULL); /* slot 8 alike */
            stats.slot = 1;
            mdp_wrappers[6](node, NULL, NULL);
            assert(tmdp.ran[6] == 4 && mdp_menu_talk_held == 5);
            state = 4;
            memcpy(manager_state, &state, 4);
            type = MDP_CONV_MENU;
            memcpy(node + 8, &type, 4); /* the conversation's own menu: as before */
            for (unsigned s = 1; s <= 3; s++) {
                stats.slot = s;
                mdp_wrappers[6](node, NULL, NULL);
            }
            assert(tmdp.ran[6] == 7 && mdp_menu_talk_held == 5 && tmdp.cancels == 2);
            type = named_menu;
            memcpy(node + 8, &type, 4);
            cvo_event_slot = 0;
            cvo_owner = 0;
            pstk_scope_slot = 0;
            state = 1;
            memcpy(manager_state, &state, 4);
            for (unsigned s = 1; s <= 3; s++) {
                stats.slot = s;
                mdp_wrappers[6](node, NULL, NULL);
            } /* no delivery: as before */
            assert(tmdp.ran[6] == 10 && mdp_menu_talk_held == 5);
            cvo_armed = 0;
            cvo_event_slot = 2;
            assert(!cvo_event_slot_now());
            cvo_armed = 1;
            assert(cvo_event_slot_now() == 2);
            char status[512];
            assert(mdp_status(status, sizeof(status)) > 0 && strstr(status, " talk=5"));
            cvo_event_slot = event_was;
            mdp_menu_talk_held = 0;
        }
        memcpy(X4P(CONV_SET), &set_was, 8);
        memcpy(X4P(CONV_MANAGER), &manager_was, 8);
        cvo_armed = cvo_armed_was;
        cvo_owner = cvo_owner_was;
        mdp_menu_on = 0;
        conv_cancel_override = NULL;
        mdp_menu_kept = mdp_menu_cancelled = 0;
        tmdp.cancels = 0;
        pstk_scope_slot = 2;
        mpp_depth = 1;
        stats.slot = 1;
    }
    /* The end: every slot holds what it held; a slot somebody else changed stays and is named. */
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        mdp_original[i] = (mdp_fn)(X4P(mdp_actions[i].execute));
    }
    /* The help rule (native_gate_help_per_player): a frame nobody owns runs its help (0..4) on slot 1's client, or on the
     * client of the slot whose call scope is open; its other actions as before; off: every client as before. */
    {
        for (unsigned i = 0; i < MDP_ACTIONS; i++) {
            mdp_original[i] = stock[i];
        }
        memset(tmdp.ran, 0, sizeof(tmdp.ran));
        memset((void *)mdp_skips, 0, sizeof(mdp_skips));
        mpp_depth = 0;
        mpp_depth1 = 0;
        pstk_scope_slot = 0;
        assert(mdp_help(1) && mdp_help_on && !mdp_help_held);
        for (unsigned s = 1; s <= 3; s++) {
            stats.slot = s;
            mdp_wrappers[0](NULL, NULL, NULL);
            mdp_wrappers[1](NULL, NULL, NULL);
            mdp_wrappers[4](NULL, NULL, NULL);
            mdp_wrappers[5](NULL, NULL, NULL);
        }
        assert(tmdp.ran[0] == 1 && tmdp.ran[1] == 1 && tmdp.ran[4] == 1 && tmdp.ran[5] == 3 &&
               mdp_help_held == 6 && mdp_skips[0] == 2);
        pstk_scope_slot = 3; /* player 3's own call, a cue nobody owns: client 3 */
        for (unsigned s = 1; s <= 3; s++) {
            stats.slot = s;
            mdp_wrappers[2](NULL, NULL, NULL);
        }
        assert(tmdp.ran[2] == 1 && mdp_help_held == 8);
        stats.slot = 8;
        pstk_scope_slot = 8;
        mdp_wrappers[3](NULL, NULL, NULL);
        assert(tmdp.ran[3] == 1); /* slot 8 alike */
        /* A fade follows the player whose story call is visible. */
        for (unsigned scope = 0; scope <= 2; scope += 2) {
            pstk_scope_slot = scope;
            for (unsigned s = 1; s <= 3; s++) {
                stats.slot = s;
                mdp_wrappers[MDP_FADE](NULL, NULL, NULL);
            }
            assert(tmdp.ran[MDP_FADE] == 1 + scope / 2);
            assert(mdp_help_held == 10 + scope);
        }
        mdp_help_held = 8;
        pstk_scope_slot = 8;
        stats.slot = 8;
        pstk_scope_slot = 2;
        mpp_depth = 1;
        stats.slot = 1;
        mdp_wrappers[0](NULL, NULL, NULL);
        assert(tmdp.ran[0] == 1); /* owned: the owner rule */
        stats.slot = 2;
        mdp_wrappers[0](NULL, NULL, NULL);
        assert(tmdp.ran[0] == 2);
        mpp_depth = 0;
        pstk_scope_slot = 0;
        assert(mdp_help(0));
        stats.slot = 2;
        mdp_wrappers[0](NULL, NULL, NULL);
        assert(tmdp.ran[0] == 3 && mdp_help_held == 8); /* off: every client */
        char row[256];
        assert(mdp_status(row, sizeof(row)) > 0 && strstr(row, " help=0:8 "));
        stats.slot = 1;
        /* Lower-left notification isolation: personal P1 notifications suppressed on P2, fleet ship AI via
         * mpp_cmd_show_depth isolated both ways, and global galaxy news displayed on both clients. */
        {
            script_rng_frame *const cur_was = script_rng_current;
            script_rng_frame nf;
            memset(&nf, 0, sizeof(nf));
            nf.id.kind = SCRIPT_RNG_MD;
            script_rng_current = &nf;
            mdp_notify_held = 0;
            tmdp.ran[MDP_SHOW_NOTIFICATION] = 0;
            /* Personal P1 cue (TravelModeStarted): shown on client 1 only. */
            strcpy(nf.id.name, "Notifications.Init.TravelModeStarted");
            stats.slot = 1;
            mdp_wrappers[MDP_SHOW_NOTIFICATION](NULL, NULL, NULL);
            stats.slot = 2;
            mdp_wrappers[MDP_SHOW_NOTIFICATION](NULL, NULL, NULL);
            assert(tmdp.ran[MDP_SHOW_NOTIFICATION] == 1 && mdp_notify_held == 1);
            /* As X4 runs it: the action has a frame of its own inside the cue's, without a name. One company:
             * shown to both, as ever. */
            {
                script_rng_frame action;
                memset(&action, 0, sizeof(action));
                action.id.kind = SCRIPT_RNG_MD;
                action.state = SR_SAME;
                action.owner = &nf;
                script_rng_current = &action;
                stats.slot = 1;
                mdp_wrappers[MDP_SHOW_NOTIFICATION](NULL, NULL, NULL);
                stats.slot = 2;
                mdp_wrappers[MDP_SHOW_NOTIFICATION](NULL, NULL, NULL);
                assert(tmdp.ran[MDP_SHOW_NOTIFICATION] == 3 && mdp_notify_held == 1);
                script_rng_current = &nf;
                tmdp.ran[MDP_SHOW_NOTIFICATION] = 1;
                mdp_notify_held = 1;
            }
            /* Global galaxy news: shown on both clients. */
            strcpy(nf.id.name, "GenericMissions.GenericNewsLogbookEntry");
            stats.slot = 1;
            mdp_wrappers[MDP_SHOW_NOTIFICATION](NULL, NULL, NULL);
            stats.slot = 2;
            mdp_wrappers[MDP_SHOW_NOTIFICATION](NULL, NULL, NULL);
            assert(tmdp.ran[MDP_SHOW_NOTIFICATION] == 3 && mdp_notify_held == 1);
            /* Fleet ship AI notification attributed via mpp_cmd_show_depth[2]: shown on client 2 only. */
            nf.id.kind = SCRIPT_RNG_AI;
            strcpy(nf.id.name, "player.interaction.traderesult");
            mpp_cmd_show_depth[2] = 1;
            stats.slot = 1;
            mdp_wrappers[MDP_SHOW_NOTIFICATION](NULL, NULL, NULL);
            stats.slot = 2;
            mdp_wrappers[MDP_SHOW_NOTIFICATION](NULL, NULL, NULL);
            assert(tmdp.ran[MDP_SHOW_NOTIFICATION] == 4 && mdp_notify_held == 2);
            mpp_cmd_show_depth[2] = 0;
            script_rng_current = cur_was;
            mdp_notify_held = 0;
            stats.slot = 1;
        }
        for (unsigned i = 0; i < MDP_ACTIONS; i++) {
            mdp_original[i] = (mdp_fn)(X4P(mdp_actions[i].execute));
        }
    }
    mdp_restore();
    assert(!mdp_armed && !mdp_help(1));
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        void *now;
        memcpy(&now, X4P(mdp_actions[i].vtable) + MDP_SLOT, 8);
        assert(now == X4P(mdp_actions[i].execute) && !mdp_installed[i]);
    }
    assert(mdp_arm());
    {
        void *foreign = X4P(1);
        memcpy(X4P(mdp_actions[2].vtable) + MDP_SLOT, &foreign, 8);
        mdp_restore();
        assert(!mdp_armed && mdp_installed[2] && !strcmp(mdp_why, "restore"));
        void *now;
        memcpy(&now, X4P(mdp_actions[2].vtable) + MDP_SLOT, 8);
        assert(now == foreign);
        mdp_installed[2] = 0;
    }
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        memcpy(X4P(mdp_actions[i].vtable) + MDP_SLOT, &slot_was_at[i], 8);
    }
    mdp_why = "-";
    mdp_runs = 0;
    memset((void *)mdp_skips, 0, sizeof(mdp_skips));
    pstk_scope_slot = scope_was;
    mpp_depth = depth_was;
    mpp_depth1 = depth1_was;
    stats.issued = issued_was;
    ui_thread = ui_was;
    stats.active = active_was;
    stats.slot = slot_was;
    printf("md presentation: slots swapped and restored, an owned frame's actions on its owner's client only, the help of a frame nobody owns on its slot's client, refusals PASS\n");
}
static int test_mdm_pin_answer;
static int test_mdm_pin(void) {
    return test_mdm_pin_answer;
}
static void test_md_menu_state(void) {
    const uint64_t issued_was = stats.issued;
    const DWORD ui_was = ui_thread;
    const uint32_t active_was = stats.active;
    unsigned char site_was[5];
    memcpy(site_was, X4P(MDM_SITE), 5);
    memcpy(X4P(MDM_SITE), mdm_stock, 5);
    mdm_armed = 0;
    mdm_pin = test_mdm_pin;
    test_mdm_pin_answer = 1;
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    stats.issued = 1;
    assert(!mdm_arm() && !strcmp(mdm_why, "late_or_thread"));
    stats.issued = 0;
    /* Before the gate's start: no image, nothing read, nothing written, and the status answers without one. */
    stats.active = 0;
    assert(!mdm_arm() && !strcmp(mdm_why, "not_started"));
    stats.active = 1;
    {
        unsigned char *const found = image;
        char status[64];
        image = NULL;
        assert(!mdm_arm() && !strcmp(mdm_why, "not_started") && mdm_status(status, sizeof(status)) > 0 &&
               !strcmp(status, "armed=0 site=0000 why=not_started"));
        image = found;
    }
    test_mdm_pin_answer = 0;
    assert(!mdm_arm() && !strcmp(mdm_why, "pin") && !memcmp(X4P(MDM_SITE), mdm_stock, 5));
    test_mdm_pin_answer = 1;
    X4P(MDM_SITE + 1)[0] ^= 1;
    assert(!mdm_arm() && !strcmp(mdm_why, "site"));
    X4P(MDM_SITE + 1)[0] ^= 1;
    assert(mdm_arm() && mdm_armed && mdm_arm() && !memcmp(X4P(MDM_SITE), mdm_patched, 5));
    {
        char status[64];
        assert(mdm_status(status, sizeof(status)) > 0 && !strcmp(status, "armed=1 site=31c0 why=-"));
    }
    mdm_restore();
    assert(!mdm_armed && !memcmp(X4P(MDM_SITE), mdm_stock, 5));
    assert(mdm_arm());
    X4P(MDM_SITE + 4)[0] = 0xcc;
    mdm_restore();
    assert(!mdm_armed && !strcmp(mdm_why, "restore") &&
           X4P(MDM_SITE + 4)[0] == 0xcc); /* a foreign byte stays */
    memcpy(X4P(MDM_SITE), site_was, 5);
    mdm_pin = mdm_pin_image;
    mdm_why = "-";
    stats.issued = issued_was;
    ui_thread = ui_was;
    stats.active = active_was;
    printf("md menu state: the property's call replaced and restored, pin, site and timing refusals PASS\n");
}
/* The real image: the site is the property evaluator's call of 0x8cd710, the pin holds, the vtables hold the stock functions. */
#include "x4/md_presentation/test_signal.h"

static void test_md_presentation_native_image(const char *path) {
    unsigned char *prior = image;
    image = test_pmath_map(path);
    assert(mdp_signal_pins());
    assert(mdm_pin_image() && !memcmp(X4P(MDM_SITE), mdm_stock, 5));
    {
        int32_t rel = 0;
        memcpy(&rel, X4P(MDM_SITE) + 1, 4);
        assert(X4REL(MDM_SITE + 5u, rel) == 0x8cd710u);
    }
    for (unsigned i = 0; i < MDP_ACTIONS; i++) {
        void *now = NULL;
        memcpy(&now, X4P(mdp_actions[i].vtable) + MDP_SLOT, 8);
        assert(now == X4P(mdp_actions[i].execute)); /* the map is relocated: the slot points into it */
    }
    assert(x4_build || hash_ok(X4P(mdp_actions[11].execute), 0x180,
                               "eab827dc4650bbcf905ce9a7790a0315ccb5d3dd6a78af9d35005a5df6487ce6"));
    /* 9.00's bytes */ /* play_sound as read */
    /* The menu rule's pins and facts: the cancel branch reads [CONV_SET] and [CONV_MANAGER] and calls the cancel. */
    assert(hash_ok(X4P(0xbf4500u), 0xa5u,
                   "50719254f93854ed58cc683d48d1b6d107daaec95d89d8c4cd797cf6434c5184") &&
           hash_ok(X4P(CONV_CANCEL), 0x39u,
                   "6d038913cf8196f7f29a81d9d48b47383522540c37cf4f13a60a692525a36e62"));
    assert(X4REL(0xbf4583u, *(int32_t *)(X4P(0xbf457eu))) == CONV_SET &&
           X4REL(0xbf458cu, *(int32_t *)(X4P(0xbf4588u))) == CONV_MANAGER);
    assert(X4P(0xbf459cu)[0] == 0xe8 && X4REL(0xbf45a1u, *(int32_t *)(X4P(0xbf459du))) == CONV_CANCEL);
    /* ...and the menu by name (players/slots/pilot_death.h): 0x8c8550 and the 'map' branch of 0x8c85f0 read the same two words
     * and call the same cancel. */
    assert(X4REL(0x8c8567u, *(int32_t *)(X4P(0x8c8562u))) == CONV_SET &&
           X4REL(0x8c8579u, *(int32_t *)(X4P(0x8c8575u))) == CONV_MANAGER);
    assert(X4P(0x8c858eu)[0] == 0xe8 && X4REL(0x8c8593u, *(int32_t *)(X4P(0x8c858fu))) == CONV_CANCEL);
    assert(X4REL(0x8c86c8u, *(int32_t *)(X4P(0x8c86c3u))) == CONV_SET &&
           X4REL(0x8c86d5u, *(int32_t *)(X4P(0x8c86d1u))) == CONV_MANAGER);
    assert(X4P(0x8c86e9u)[0] == 0xe8 && X4REL(0x8c86eeu, *(int32_t *)(X4P(0x8c86eau))) == CONV_CANCEL);
    assert(X4P(0x8c8527u)[0] == 0xe8 && X4REL(0x8c852cu, *(int32_t *)(X4P(0x8c8528u))) ==
                                                0x8c85f0u); /* the seating's menu by name reaches it */
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image md presentation verified (thirteen action vtables, the full-screen menu property's call)\n");
}

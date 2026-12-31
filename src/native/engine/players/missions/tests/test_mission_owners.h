/* Personal missions per player (players/missions/mission_owners.h): planted MD cues (a script's static cue, a mission cue under it,
 * its sub-cue and a sub-sub-cue, another tree, a parent loop), the owner of a frame's cue (the cue or its nearest owned
 * ancestor), the ownership table (claims, a takeover, a full table), and the frame rule without a live slot: an unowned
 * cue runs as it was, an owned one inside its own slot's scope continues, inside another slot's scope is a conflict, and a
 * slot without a player refuses (counted, never a guessed scope). The calls' scope refuses without arming, a slot out of
 * range and a slot without a player. */
static unsigned char *tmo_cue(unsigned char *at, uintptr_t vt, uint64_t id, const void *parent) {
    memset(at, 0, 0x200);
    memcpy(at, &vt, 8);
    memcpy(at + MPP_CUE_ID, &id, 8);
    memcpy(at + MPP_CUE_PARENT, &parent, 8);
    return at;
}
static uint64_t tmo_active_own_id;
static unsigned tmo_active_own_slot =
        2; /* the one mission (and slot) the active mission test lets keep it from its guidance */
static int tmo_active_own(unsigned k, uint64_t id) {
    return k == tmo_active_own_slot && id == tmo_active_own_id;
}
/* The three missions in the manager below are slot 2's mission, an unowned mission and a course. */
static int tmo_course(uint64_t id) {
    return id == 84;
}
static unsigned tmo_course_owner(uint64_t id) {
    return id == 82 ? 2u : 0u;
}
static unsigned tmo_local_slot = 1;
static unsigned tmo_local(void) {
    return tmo_local_slot;
} /* the client the slot 1 frame test plays */
static unsigned tmo_hud_refreshes;
static void tmo_hud_refresh(void) {
    ++tmo_hud_refreshes;
}
static unsigned tmo_course_raised; /* times the course's cue was told that it lost the active place */
static void tmo_course_raise(const unsigned char *cue) {
    (void)cue;
    ++tmo_course_raised;
}
static unsigned tmo_owner_table(uint64_t id) {
    return mpp_owner_of(id);
}
static unsigned tmo_mission_owner(uint64_t id) {
    return id == 0x52 ? 2u : id == 0x54 ? 3u : 0u;
} /* slot 2's 0x52, slot 3's 0x54, the rest nobody's */
static unsigned char *test_mpp_live;
static uint64_t test_mpp_live_id;
static void *test_mpp_find(void *map, uint64_t id, unsigned flags) {
    (void)map;
    (void)flags;
    return id == test_mpp_live_id ? test_mpp_live : NULL;
}
/* The mission's faction (C3): slot k's faction while its outermost mission scope is open, X4's behind it. */
static void *test_mpp_cell_value, *test_mpp_factions[PILOT_SLOTS + 1];
static void *volatile *test_mpp_cell(void) {
    return (void *volatile *)&test_mpp_cell_value;
}
static void *test_mpp_faction_of(unsigned k) {
    return k <= PILOT_SLOTS ? test_mpp_factions[k] : NULL;
}
/* Own companies' AI frames: X4's ships and stations of that test. */
static const unsigned char *test_company_controllables[4];
static int test_company_ship(const unsigned char *component) {
    for (unsigned i = 0; component && i < 4; i++) {
        if (component == test_company_controllables[i]) {
            return 1;
        }
    }
    return 0;
}
/* A faction whose id is `id` (std::string, short: FPRES_F_ID, its size and its capacity behind it). */
static void test_company_faction(unsigned char *faction, const char *id) {
    const uint64_t n = strlen(id), capacity = 15;
    memset(faction, 0, 64);
    memcpy(faction + FPRES_F_ID, id, n);
    memcpy(faction + FPRES_F_ID + 16, &n, 8);
    memcpy(faction + FPRES_F_ID + 24, &capacity, 8);
}
/* X4's getters of a true owner as they stand in the game: a ship's or station's, a person's, any other. */
static const uint64_t test_company_getter[3] = {0xc300000348818b48ull, 0xc3000002c0818b48ull, 0};
/* An object of getter `kind` owned by `owner` under `parent`; at the other kind's place stands no faction. */
static void test_company_put(unsigned char *object, unsigned kind, const unsigned char *owner,
                             const unsigned char *parent) {
    static const void *vtables[3][X4_SLOT_COMPONENT_OWNER + 1u];
    const uintptr_t v = (uintptr_t)vtables[kind], o = (uintptr_t)owner, p = (uintptr_t)parent, none = 1;
    vtables[kind][X4_SLOT_COMPONENT_OWNER] = &test_company_getter[kind];
    memcpy(object, &v, 8);
    memcpy(object + X4_OFF_OBJECT_TRUE_OWNER, kind == 1 ? &none : &o, 8);
    memcpy(object + X4_OFF_ENTITY_OWNER, kind == 0 ? &none : &o, 8);
    memcpy(object + MPP_AI_PARENT, &p, 8);
}
static void test_company_object(unsigned char *object, const unsigned char *owner,
                                const unsigned char *parent) {
    test_company_put(object, 0, owner, parent);
}
/* A pilot, a manager, a marine. */
static void test_company_person(unsigned char *person, const unsigned char *owner,
                                const unsigned char *parent) {
    test_company_put(person, 1, owner, parent);
}
/* X4's pay action from `payer` to `receiver` (a tag and what it holds each), every other byte 0xa5. */
static void test_mpp_pay_action(unsigned char *action, uint32_t payer_tag, const void *payer,
                                uint32_t receiver_tag, const void *receiver) {
    memset(action, 0xa5, MPP_PAY_ACTION_BYTES);
    memcpy(action + MPP_PAY_PAYER, &payer_tag, 4);
    memcpy(action + MPP_PAY_PAYER + 8, &payer, 8);
    memcpy(action + MPP_PAY_RECEIVER, &receiver_tag, 4);
    memcpy(action + MPP_PAY_RECEIVER + 8, &receiver, 8);
}
/* A script's payment: 1 when the open scope renames a constant payer or receiver, then the copy's words. */
static int test_mpp_pay(uint32_t payer_tag, const void *payer, uint32_t receiver_tag, const void *receiver,
                        const void *payer_then, const void *receiver_then) {
    _Alignas(16) unsigned char action[MPP_PAY_ACTION_BYTES], named[MPP_PAY_ACTION_BYTES],
            expected[MPP_PAY_ACTION_BYTES];
    test_mpp_pay_action(action, payer_tag, payer, receiver_tag, receiver);
    test_mpp_pay_action(expected, payer_tag, payer_then, receiver_tag, receiver_then);
    const int changed = mpp_pay_named(action, named);
    assert(!changed || !memcmp(named, expected, sizeof(named)));
    test_mpp_pay_action(expected, payer_tag, payer, receiver_tag, receiver);
    assert(!memcmp(action, expected, sizeof(action))); /* X4's own action is never written */
    return changed;
}
static void test_mission_faction(void) {
    static int player_faction, pool2, pool3, other;
    void *(*const of)(unsigned) = mpp_faction_of;
    void *volatile *(*const cell)(void) = mpp_faction_cell;
    mpp_faction_of = test_mpp_faction_of;
    mpp_faction_cell = test_mpp_cell;
    mpp_faction_open = 0;
    mpp_faction_saved = mpp_faction_put = NULL;
    mpp_faction_swaps = mpp_faction_same = mpp_faction_changed = 0;
    test_mpp_cell_value = &player_faction;
    test_mpp_factions[2] = &pool2;
    test_mpp_factions[3] = &pool3;
    test_mpp_factions[4] = &player_faction;
    test_mpp_factions[5] = NULL;
    const DWORD thread_was = ui_thread;
    ui_thread = GetCurrentThreadId();
    assert(mpp_faction_literal((uintptr_t)&player_faction) == (uintptr_t)&player_faction);
    assert(mpp_faction_enter(2) && test_mpp_cell_value == &pool2 && mpp_faction_open == 2 &&
           mpp_faction_swaps == 1);
    assert(mpp_faction_literal((uintptr_t)&player_faction) == (uintptr_t)&pool2);
    assert(mpp_faction_literal((uintptr_t)&other) == (uintptr_t)&other);
    assert(mpp_faction_literal((uintptr_t)&pool3) == (uintptr_t)&pool3);
    {
        const uint32_t company = MPP_FACTION_VALUE_TAG, expression = 0x5b;
        const void *one = &player_faction, *two = &pool2, *third = &other;
        assert(test_mpp_pay(company, third, company, one, third,
                            two)); /* the constant receiver is the slot's */
        assert(test_mpp_pay(company, one, company, third, two, third)); /* ...and the constant payer */
        assert(!test_mpp_pay(company, third, company, &pool3, NULL, NULL)); /* another company's constant */
        assert(!test_mpp_pay(company, third, expression, one, NULL, NULL)); /* read from a variable: stays */
        mpp_pays = mpp_pay_in = mpp_pay_out = 0;
        mpp_pay_note(500, 1700);
        mpp_pay_note(1700, 1400);
        assert(mpp_pays == 2 && mpp_pay_in == 1200 && mpp_pay_out == 300);
        mpp_pays = mpp_pay_in = mpp_pay_out = 0;
    }
    ui_thread = GetCurrentThreadId() + 1;
    assert(mpp_faction_literal((uintptr_t)&player_faction) == (uintptr_t)&player_faction);
    ui_thread = GetCurrentThreadId();
    assert(!mpp_faction_enter(3) && !mpp_faction_enter(2) && test_mpp_cell_value == &pool2 &&
           mpp_faction_open == 2); /* one at a time: the open one stays */
    mpp_faction_leave(3);
    assert(test_mpp_cell_value == &pool2 && mpp_faction_open == 2); /* not its scope */
    mpp_faction_leave(2);
    assert(test_mpp_cell_value == &player_faction && !mpp_faction_open && !mpp_faction_changed);
    assert(mpp_faction_literal((uintptr_t)&player_faction) == (uintptr_t)&player_faction);
    assert(!test_mpp_pay(MPP_FACTION_VALUE_TAG, &other, MPP_FACTION_VALUE_TAG, &player_faction, NULL,
                         NULL)); /* no scope: X4's own action */
    ui_thread = thread_was;
    mpp_faction_leave(2);
    assert(test_mpp_cell_value == &player_faction); /* nothing open */
    assert(!mpp_faction_enter(4) && test_mpp_cell_value == &player_faction && !mpp_faction_open &&
           mpp_faction_same == 1); /* coop: the same faction */
    assert(!mpp_faction_enter(5) && test_mpp_cell_value == &player_faction &&
           !mpp_faction_open); /* no ship, no faction: as it was */
    assert(mpp_faction_enter(3));
    test_mpp_cell_value = &other; /* something wrote the cell inside */
    mpp_faction_leave(3);
    assert(test_mpp_cell_value == &player_faction && mpp_faction_changed == 1 && mpp_faction_swaps == 2);
    test_mpp_cell_value = NULL;
    assert(!mpp_faction_enter(2) && !test_mpp_cell_value && !mpp_faction_open); /* no player faction yet */
    mpp_faction_of = of;
    mpp_faction_cell = cell;
    mpp_faction_swaps = mpp_faction_same = mpp_faction_changed = 0;
}
/* X4's class question of a component (its vtable +0x11e8): only a ship of these is one. */
static unsigned char tmo_ship_is(void *object, int kind) {
    (void)object;
    return kind == PVEH_SHIP_CLASS;
}
static unsigned char tmo_ship_not(void *object, int kind) {
    (void)object;
    (void)kind;
    return 0;
}
static unsigned char (*tmo_story)[0x200]; /* a story's cues, 0x6670001 the first */
static unsigned char *tmo_story_cue(uint64_t id) {
    return id >= 0x6670001u && id <= 0x6670004u ? tmo_story[id - 0x6670001u] : NULL;
}
static unsigned char *tmo_claim_tree;
static unsigned char *tmo_claim_cue(uint64_t id) {
    return id == 0x900u ? tmo_claim_tree : NULL;
}
#include "x4/mission_owners/test_crew.h"
static void test_mission_owners(void) {
    test_mission_faction();
    mpp_switch_on =
            0; /* the frames below stay in the scope they find (planted scopes without live players); the switch: test_mission_owner_switch */
    _Alignas(16) static unsigned char cues[8][0x200];
    const uintptr_t vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
    unsigned char *script = tmo_cue(cues[0], vt, 0x10, NULL),
                  *mission = tmo_cue(cues[1], vt, 0x1615a0, script),
                  *sub = tmo_cue(cues[2], vt, 0x1615a1, mission),
                  *subsub = tmo_cue(cues[3], vt, 0x1615a2, sub),
                  *other = tmo_cue(cues[4], vt, 0x1615b7, script),
                  *notcue = tmo_cue(cues[5], vt + 8, 0x1615a0, NULL),
                  *loop = tmo_cue(cues[6], vt, 0x1615c0, cues[6]);
    /* the owner of a cue */
    mpp_count = 0;
    mpp_claims = mpp_full = 0;
    assert(!mpp_slot_of(mission) && !mpp_slot_of(NULL));
    assert(mpp_claim_id(2, 0x1615a0));
    assert(mpp_slot_of(mission) == 2 && mpp_slot_of(sub) == 2 &&
           mpp_slot_of(subsub) == 2); /* the cue and its descendants */
    assert(!mpp_slot_of(script) && !mpp_slot_of(other) && !mpp_slot_of(notcue) &&
           !mpp_slot_of(loop)); /* ancestors, others */
    assert(mpp_claim_id(3, 0x1615a2) && mpp_slot_of(subsub) == 3 &&
           mpp_slot_of(sub) == 2); /* the nearest owner */
    /* the table */
    assert(mpp_claim_id(4, 0x1615a0) && mpp_slot_of(sub) == 4 && mpp_count == 2 &&
           mpp_claims == 3); /* a takeover, one entry */
    const uint64_t hash = mpp_owners_hash();
    assert(mpp_claim_id(2, 0x1615a0) && mpp_owners_hash() != hash);
    for (unsigned i = mpp_count; i < MPP_OWNERS; i++) {
        /* a script's made parts leave the last places to missions taken; an offer being made may have them */
        const int made = i < MPP_OWNERS - MPP_OWNERS_KEPT;
        assert(mpp_room_for_made() == made && mpp_full == !made);
        mpp_generating = 2;
        assert(mpp_room_for_made() && mpp_full == !made);
        mpp_generating = 0;
        mpp_full = 0;
        assert(mpp_claim_id(2, 0x900000 + i) && mpp_most >= (long long)i + 1);
    }
    assert(!mpp_claim_id(2, 0x7fffff) && mpp_full == 1 && mpp_count == MPP_OWNERS);
    /* the frame rule (no live slot here: the scope itself is the pilot slots' own tested code) */
    mpp_count = 0;
    mpp_claim_id(2, 0x1615a0);
    const unsigned scope = pstk_scope_slot;
    unsigned char *const player = pslots[2].player;
    mpp_armed = 0;
    assert(!mpp_frame_enter(sub)); /* not armed: nothing */
    mpp_armed = 1;
    mpp_frames = mpp_inside = mpp_conflicts = mpp_refused = mpp_entered = 0;
    assert(!mpp_frame_enter(other) && !mpp_frame_enter(script) && mpp_frames == 0); /* unowned: as it was */
    pstk_scope_slot = 2;
    {
        unsigned c = mpp_frame_enter(subsub);
        assert(c == MPP_FRAME_OWNED && mpp_inside == 1);
        mpp_frame_leave(c);
    } /* already in slot 2's scope */
    pstk_scope_slot = 3;
    assert(!mpp_frame_enter(mission) && mpp_conflicts == 1); /* another slot's scope (no switch here) */
    pstk_scope_slot = 0;
    pslots[2].player = NULL;
    assert(!mpp_frame_enter(sub) && mpp_refused == 1 && mpp_frames == 3 && !mpp_entered);
    /* a player made and not seated yet (take-2, or a late one's enrolment - 2): the same, and no refused entry stops the session */
    {
        static unsigned char made[64];
        const unsigned late[3] = {2, 3, 8};
        const LONG64 fails = pnat_async_failures, refusals = pslot_refusals;
        const int failed = pslot_failed;
        for (unsigned i = 0; i < 3; i++) {
            const unsigned k = late[i], length = pslots[k].length;
            unsigned char *const was = pslots[k].player;
            mpp_claim_id(k, 0x1615a0);
            pslots[k].player = made;
            pslots[k].length = 0;
            assert(!mpp_frame_enter(sub) && mpp_refused == 2 + (LONG64)i && !mpp_entered && !pstk_scope_slot);
            assert(pslot_failed == failed && pslot_refusals == refusals && pnat_async_failures == fails);
            pslots[k].player = was;
            pslots[k].length = length;
        }
        mpp_claim_id(2, 0x1615a0);
        mpp_refused = 1;
        mpp_frames = 3;
    }
    assert(!mpp_frame_enter(notcue) && mpp_frames == 3);
    /* AI frames of a slot's own entities: the player, a child of it (the ship computer); others as before */
    {
        _Alignas(16) static unsigned char contexts[4][0x200], entities[2][0x100], players[2][0x100];
        const uintptr_t avt = (uintptr_t)X4P(SCRIPT_RNG_AI_VT), cvt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
        const unsigned length = pslots[2].length;
        uintptr_t v;
        v = (uintptr_t)players[0];
        memcpy(entities[0] + MPP_AI_PARENT, &v, 8); /* slot 2's computer */
        v = (uintptr_t)players[1];
        memcpy(entities[1] + MPP_AI_PARENT, &v, 8); /* somebody else's (slot 1's) */
        memcpy(contexts[0], &avt, 8);
        v = (uintptr_t)entities[0];
        memcpy(contexts[0] + MPP_AI_ENTITY, &v, 8);
        memcpy(contexts[1], &avt, 8);
        v = (uintptr_t)players[0];
        memcpy(contexts[1] + MPP_AI_ENTITY, &v, 8);
        memcpy(contexts[2], &avt, 8);
        v = (uintptr_t)entities[1];
        memcpy(contexts[2] + MPP_AI_ENTITY, &v, 8);
        memcpy(contexts[3], &cvt, 8);
        v = (uintptr_t)entities[0];
        memcpy(contexts[3] + MPP_AI_ENTITY, &v, 8); /* not an AI context */
        const DWORD ui_was = ui_thread;
        unsigned char *const p1_was = pslot_p1;
        ui_thread = GetCurrentThreadId();
        const int a1_was = mpp_a1_open;
        mpp_a1_open = 1; /* the frame thread now: slot 1's active mission swap is not this test's */
        mpp_ai_frames = mpp_ai_entered = mpp_ai_inside = mpp_ai_conflicts = mpp_ai_refused = 0;
        mpp_ai_show_frames = mpp_ai_show1_frames = 0;
        mpp_ai_on = 1;
        assert(!mpp_ai_slot_of((uintptr_t)contexts[0]) && !mpp_ai_frame_enter((uintptr_t)contexts[0]) &&
               !mpp_ai_frames); /* no slot has a player */
        pslots[2].player = players[0];
        assert(mpp_ai_slot_of((uintptr_t)contexts[0]) == 2 && mpp_ai_slot_of((uintptr_t)contexts[1]) == 2);
        assert(!mpp_ai_slot_of((uintptr_t)contexts[2]) && !mpp_ai_slot_of((uintptr_t)contexts[3]) &&
               !mpp_ai_slot_of(0));
        mpp_ai_on = 0;
        assert(!mpp_ai_frame_enter((uintptr_t)contexts[0]) && !mpp_ai_frames); /* switched off */
        mpp_ai_on = 1;
        mpp_armed = 0;
        assert(!mpp_ai_frame_enter((uintptr_t)contexts[0]) && !mpp_ai_frames);
        mpp_armed = 1; /* not armed */
        {
            const unsigned depth = mpp_depth;
            /* inside its scope: no owned frame, but what it shows is slot 2's (player 1's autopilot) */
            pstk_scope_slot = 2;
            assert(!mpp_show_slot());
            {
                unsigned c = mpp_ai_frame_enter((uintptr_t)contexts[0]);
                assert(c == (MPP_FRAME_AI_SHOW | (2u << MPP_FRAME_AI_SHOW_SHIFT)) && mpp_ai_inside == 1 &&
                       mpp_depth == depth);
                assert(mpp_show_slot() == 2 && mpp_ai_show_depth[2] == 1 && mpp_ai_show_frames == 1);
                mpp_frame_leave(c);
                assert(!mpp_show_slot() && !mpp_ai_show_depth[2]);
            }
            pstk_scope_slot = 3;
            assert(!mpp_ai_frame_enter((uintptr_t)contexts[1]) &&
                   mpp_ai_conflicts == 1); /* another slot's scope */
            pstk_scope_slot = 0;
            pslots[2].length = 0; /* no store to enter: as before, counted */
            assert(!mpp_ai_frame_enter((uintptr_t)contexts[0]) && mpp_ai_refused == 1 && !mpp_ai_entered &&
                   !pstk_scope_slot && mpp_depth == depth);
        }
        assert(!mpp_ai_frame_enter((uintptr_t)contexts[2]) && mpp_ai_frames == 3); /* slot 1's computer */
        /* ...with X4's own player known: slot 1's own AI frame shows on client 1 only (no scope) */
        pslot_p1 = players[1];
        {
            unsigned c = mpp_ai_frame_enter((uintptr_t)contexts[2]);
            assert(c == (MPP_FRAME_AI_SHOW | (1u << MPP_FRAME_AI_SHOW_SHIFT)) && mpp_ai_frames == 3);
            assert(mpp_show_slot() == 1 && mpp_ai_show1_frames == 1);
            pstk_scope_slot = 2;
            assert(!mpp_show_slot());
            pstk_scope_slot = 0; /* another slot's scope inside it: not slot 1's show */
            mpp_frame_leave(c);
            assert(!mpp_show_slot() && !mpp_ai_show_depth[1]);
        }
        pstk_scope_slot = 2;
        assert(!mpp_ai_frame_enter((uintptr_t)contexts[2]) && mpp_ai_show1_frames == 1);
        pstk_scope_slot = 0; /* inside a scope: no */
        {
            const DWORD t = ui_thread;
            ui_thread = t + 1;
            assert(!mpp_ai_frame_enter((uintptr_t)contexts[2]) && mpp_ai_show1_frames == 1);
            ui_thread = t;
        } /* another thread */
        assert(!mpp_ai_frame_enter((uintptr_t)contexts[3]) &&
               mpp_ai_show1_frames == 1); /* not an AI context */
        pslot_p1 = p1_was;
        {
            char text[1024];
            assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " ai=1/3/0/1/1/1/0"));
        }
        /* aboard the ship a slot 2..N sits in (its defence computer: the turret script): that slot's, through the
           entity's room or straight from the ship, for slots 2 and 3; not while that slot walks or is not seated;
           not beyond MPP_AI_ABOARD_DEPTH; player 1's ship (no slot seat) never */
        {
            _Alignas(16) static unsigned char ships[3][0x100], rooms[3][0x100], crew[4][0x100],
                    deep[6][0x100], ctx[4][0x200], p3[0x100];
            unsigned char *const ship2 = pslots[2].ship, *const ship3 = pslots[3].ship,
                                 *const player3 = pslots[3].player;
            const int seated2 = pslots[2].seated, walking2 = pslots[2].walking, seated3 = pslots[3].seated,
                      walking3 = pslots[3].walking;
            v = (uintptr_t)ships[0];
            memcpy(rooms[0] + MPP_AI_PARENT, &v, 8);
            v = (uintptr_t)rooms[0];
            memcpy(crew[0] + MPP_AI_PARENT, &v, 8); /* slot 2's defence computer, in a room of its ship */
            v = (uintptr_t)ships[1];
            memcpy(crew[1] + MPP_AI_PARENT, &v, 8); /* slot 3's, straight under the ship */
            v = (uintptr_t)ships[2];
            memcpy(crew[2] + MPP_AI_PARENT, &v, 8); /* player 1's ship's */
            for (unsigned i = 0; i < 5; i++) {
                v = (uintptr_t)deep[i + 1];
                memcpy(deep[i] + MPP_AI_PARENT, &v, 8);
            }
            v = (uintptr_t)ships[0];
            memcpy(deep[5] + MPP_AI_PARENT, &v, 8);
            v = (uintptr_t)deep[0];
            memcpy(crew[3] + MPP_AI_PARENT, &v, 8); /* six steps below slot 2's ship: too deep */
            for (unsigned i = 0; i < 4; i++) {
                memcpy(ctx[i], &avt, 8);
                v = (uintptr_t)crew[i];
                memcpy(ctx[i] + MPP_AI_ENTITY, &v, 8);
            }
            pslots[2].ship = ships[0];
            pslots[2].seated = 1;
            pslots[2].walking = 0;
            pslots[3].player = p3;
            pslots[3].ship = ships[1];
            pslots[3].seated = 1;
            pslots[3].walking = 0;
            assert(mpp_ai_slot_of((uintptr_t)ctx[0]) == 2 && mpp_ai_slot_of((uintptr_t)ctx[1]) == 3 &&
                   mpp_ai_aboard == 2);
            assert(!mpp_ai_slot_of((uintptr_t)ctx[2]) && !mpp_ai_slot_of((uintptr_t)ctx[3]));
            pslots[2].walking = 1;
            assert(!mpp_ai_slot_of((uintptr_t)ctx[0]));
            pslots[2].walking = 0;
            pslots[3].seated = 0;
            assert(!mpp_ai_slot_of((uintptr_t)ctx[1]));
            pslots[3].seated = 1;
            /* A sold ship at the yard: the order that has it taken apart runs for the slot on foot in it, whoever's ship it
             * was; for the next one when that one is out; for nobody 2..N when all are, nor for one at a seat of their own
             * ship. Any other script of a ship a slot walks in stays nobody's. */
            {
                static void *is_ship[0x11e8 / 8 + 1], *is_none[0x11e8 / 8 + 1];
                static unsigned char scripts[2][0x100], elsewhere[0x100];
                static const char *const names[2] = {"order.build.recycle", "order.move.recon.near"};
                unsigned char *const room2 = pslots[2].room, *const room3 = pslots[3].room,
                                     *const walk2 = pslots[2].walk_room, *const walk3 = pslots[3].walk_room;
                is_ship[0x11e8 / 8] = (void *)tmo_ship_is;
                is_none[0x11e8 / 8] = (void *)tmo_ship_not;
                for (unsigned i = 0; i < 3; i++) {
                    v = (uintptr_t)is_ship;
                    memcpy(ships[i], &v, 8);
                    v = (uintptr_t)is_none;
                    memcpy(rooms[i], &v, 8);
                    memcpy(crew[i], &v, 8);
                }
                memcpy(elsewhere, &v, 8);
                for (unsigned i = 0; i < 2; i++) {
                    const uint64_t size = strlen(names[i]), capacity = 31;
                    v = (uintptr_t)names[i];
                    memcpy(scripts[i] + X4_OFF_AI_SCRIPT_NAME, &v, 8);
                    memcpy(scripts[i] + X4_OFF_AI_SCRIPT_NAME + X4_OFF_STD_STRING_SIZE, &size, 8);
                    memcpy(scripts[i] + X4_OFF_AI_SCRIPT_NAME + X4_OFF_STD_STRING_CAPACITY, &capacity, 8);
                }
                v = (uintptr_t)ships[2];
                memcpy(rooms[2] + MPP_AI_PARENT, &v, 8);
                v = (uintptr_t)scripts[0];
                memcpy(ctx[2] + X4_OFF_AI_SCRIPT_CONTEXT_SCRIPT, &v, 8);
                mpp_ai_scrapped = 0;
                pslots[2].room = rooms[0];
                pslots[2].walk_room = NULL;
                pslots[3].room = rooms[1];
                pslots[3].walk_room = rooms[2];
                assert(!mpp_ai_slot_of((uintptr_t)ctx[2])); /* both at their seats */
                pslots[2].walking = 1;
                assert(!mpp_ai_slot_of((uintptr_t)ctx[2])); /* on foot in another ship */
                pslots[3].walking = 1;
                assert(mpp_ai_slot_of((uintptr_t)ctx[2]) == 3 && mpp_ai_scrapped == 1);
                pslots[2].walk_room = rooms[2];
                assert(mpp_ai_slot_of((uintptr_t)ctx[2]) == 2 &&
                       mpp_ai_scrapped == 2); /* both: one after the other */
                pslots[2].walk_room = elsewhere;
                assert(mpp_ai_slot_of((uintptr_t)ctx[2]) == 3);
                pslots[3].seated = 0;
                assert(!mpp_ai_slot_of((uintptr_t)ctx[2]));
                pslots[3].seated = 1;
                { /* and the frame that is opened for the order finds the same slot */
                    pstk_scope_slot = 3;
                    const unsigned c = mpp_ai_frame_enter((uintptr_t)ctx[2]);
                    assert(c == (MPP_FRAME_AI_SHOW | (3u << MPP_FRAME_AI_SHOW_SHIFT)) && mpp_ai_scrapped == 4);
                    mpp_frame_leave(c);
                    pstk_scope_slot = 0;
                }
                v = (uintptr_t)scripts[1];
                memcpy(ctx[2] + X4_OFF_AI_SCRIPT_CONTEXT_SCRIPT, &v, 8);
                assert(!mpp_ai_slot_of((uintptr_t)ctx[2]) && mpp_ai_scrapped == 4); /* another script of that ship */
                v = 0;
                memcpy(ctx[2] + X4_OFF_AI_SCRIPT_CONTEXT_SCRIPT, &v, 8);
                for (unsigned i = 0; i < 3; i++) {
                    memcpy(ships[i], &v, 8);
                    memcpy(rooms[i], &v, 8);
                    memcpy(crew[i], &v, 8);
                }
                pslots[2].room = room2;
                pslots[2].walk_room = walk2;
                pslots[2].walking = 0;
                pslots[3].room = room3;
                pslots[3].walk_room = walk3;
                pslots[3].walking = 0;
                mpp_ai_scrapped = 0;
            }
            {
                const unsigned depth = mpp_depth;
                mpp_ai_frames = mpp_ai_entered = mpp_ai_inside = mpp_ai_conflicts = mpp_ai_refused = 0;
                pstk_scope_slot = 3;
                {
                    unsigned c = mpp_ai_frame_enter((uintptr_t)ctx[1]);
                    assert(c == (MPP_FRAME_AI_SHOW | (3u << MPP_FRAME_AI_SHOW_SHIFT)) && mpp_ai_inside == 1 &&
                           mpp_depth == depth);
                    assert(mpp_show_slot() == 3);
                    mpp_frame_leave(c);
                    assert(!mpp_show_slot());
                }
                pstk_scope_slot = 2;
                assert(!mpp_ai_frame_enter((uintptr_t)ctx[1]) &&
                       mpp_ai_conflicts == 1); /* slot 3's crew inside slot 2's scope */
                pstk_scope_slot = 0;
            }
#include "x4/mission_owners/test_commands.h"
            pslots[2].ship = ship2;
            pslots[2].seated = seated2;
            pslots[2].walking = walking2;
            pslots[3].player = player3;
            pslots[3].ship = ship3;
            pslots[3].seated = seated3;
            pslots[3].walking = walking3;
            mpp_ai_aboard = 0;
        }
        /* own companies (native_gate_company_ai_frames): a frame whose entity and the ship or station it serves (the
           first ship or station within MPP_AI_ABOARD_DEPTH parent steps) belong to slot 2's own company (a pool
           faction) is slot 2's, and inside its scope X4's player faction is that company; a shared company (every
           slot's is X4's player faction: coop), player 1's ship, an NPC's, slot 2's crew aboard an NPC's ship, a
           controllable too deep, the switch off: as before. The slot seated in the ship still wins. */
        {
            _Alignas(16) static unsigned char fshared[64], fc2[64], fnpc[64], obj[16][1024], cctx[6][512],
                    p3[256];
            unsigned char *const ship2 = obj[0], *const room2 = obj[1], *const pilot2 = obj[2],
                                 *const station2 = obj[3], *const manager2 = obj[4], *const npcship = obj[5],
                                 *const marine2 = obj[6], *const ship1 = obj[7], *const crew1 = obj[8];
            void *(*const of_was)(unsigned) = mpp_faction_of;
            void *volatile *(*const cell_was)(void) = mpp_faction_cell;
            int (*const ship_was)(const unsigned char *) = mpp_cmd_ship_test;
            unsigned char *const player3 = pslots[3].player, *const seat3 = pslots[3].ship;
            const int seated3 = pslots[3].seated, walking3 = pslots[3].walking;
            const uint64_t issued_was = stats.issued;
            test_company_faction(fshared, "player");
            test_company_faction(fc2, "x4lan_player2");
            test_company_faction(fnpc, "argon");
            test_company_object(ship2, fc2, NULL);
            test_company_object(room2, fc2, ship2);
            test_company_person(pilot2, fc2, room2); /* its pilot, in a room of the ship */
            test_company_object(station2, fc2, NULL);
            test_company_person(manager2, fc2, station2); /* its station's manager */
            test_company_object(npcship, fnpc, NULL);
            test_company_person(marine2, fc2, npcship); /* slot 2's marine aboard an NPC's ship */
            test_company_object(ship1, fshared, NULL);
            test_company_person(crew1, fshared, ship1); /* player 1's ship's pilot */
            test_company_object(obj[9], fc2, obj[10]); /* six steps below slot 2's ship: too deep */
            for (unsigned i = 10; i < 14; i++) {
                test_company_object(obj[i], fc2, obj[i + 1]);
            }
            test_company_object(obj[14], fc2, ship2);
            const unsigned char *const entities[6] = {pilot2, manager2, marine2, crew1, obj[9], ship2};
            for (unsigned i = 0; i < 6; i++) {
                const uintptr_t e = (uintptr_t)entities[i];
                memcpy(cctx[i], &avt, 8);
                memcpy(cctx[i] + MPP_AI_ENTITY, &e, 8);
            }
            test_company_controllables[0] = ship2;
            test_company_controllables[1] = station2;
            test_company_controllables[2] = npcship;
            test_company_controllables[3] = ship1;
            mpp_cmd_ship_test = test_company_ship;
            memset(test_mpp_factions, 0, sizeof(test_mpp_factions));
            test_mpp_factions[1] = fshared;
            test_mpp_factions[2] = fc2;
            mpp_faction_of = test_mpp_faction_of;
            mpp_faction_cell = test_mpp_cell;
            test_mpp_cell_value = fshared;
            mpp_ai_company = mpp_ai_company_thread = 0;
            assert(pslots[2].player && !pslots[3].player);
            /* switched off (the default): nothing read */
            assert(!mpp_ai_slot_of((uintptr_t)cctx[0]) && !mpp_ai_company);
            mpp_ai_company_on = 1;
            stats.issued = issued_was + 1; /* the companies are read once a step */
            assert(mpp_ai_slot_of((uintptr_t)cctx[0]) == 2 && mpp_ai_slot_of((uintptr_t)cctx[1]) == 2 &&
                   mpp_ai_company == 2);
            assert(mpp_ai_slot_of((uintptr_t)cctx[5]) == 2 && mpp_ai_company == 3); /* the ship itself */
            test_company_put(pilot2, 2, fc2, room2); /* a class whose getter is another: nobody's */
            assert(!mpp_ai_slot_of((uintptr_t)cctx[0]) && mpp_ai_company == 3);
            test_company_person(pilot2, fc2, room2);
            assert(!mpp_ai_slot_of((uintptr_t)cctx[2]) && !mpp_ai_slot_of((uintptr_t)cctx[3]) &&
                   !mpp_ai_slot_of((uintptr_t)cctx[4]) && mpp_ai_company == 3);
            /* the frame: inside slot 2's scope X4's player faction is slot 2's company, X4's own behind it */
            {
                mpp_ai_frames = mpp_ai_entered = mpp_ai_inside = mpp_ai_conflicts = mpp_ai_refused = 0;
                pstk_scope_slot = 2;
                const unsigned c = mpp_ai_frame_enter((uintptr_t)cctx[0]);
                assert((c & MPP_FRAME_FACTION) && (c & MPP_FRAME_AI_SHOW) &&
                       ((c >> MPP_FRAME_AI_SHOW_SHIFT) & 0xfu) == 2 && !(c & 0xffu) && mpp_ai_inside == 1);
                assert(test_mpp_cell_value == (void *)fc2 && mpp_show_slot() == 2);
                mpp_frame_leave(c);
                assert(test_mpp_cell_value == (void *)fshared && !mpp_show_slot());
                pstk_scope_slot = 3;
                assert(!mpp_ai_frame_enter((uintptr_t)cctx[1]) && mpp_ai_conflicts == 1 &&
                       test_mpp_cell_value == (void *)fshared); /* inside another slot's scope: as it is */
                pstk_scope_slot = 0;
                /* no store: refused, counted */
                assert(!pslots[2].length && !mpp_ai_frame_enter((uintptr_t)cctx[1]) && mpp_ai_refused == 1 &&
                       !pstk_scope_slot && test_mpp_cell_value == (void *)fshared);
                /* player 1's: not counted; the three above were found by company */
                assert(!mpp_ai_frame_enter((uintptr_t)cctx[3]) && mpp_ai_frames == 3 && mpp_ai_company == 6);
            }
            /* slot 3 seated in slot 2's ship: the seat wins */
            pslots[3].player = p3;
            pslots[3].ship = ship2;
            pslots[3].seated = 1;
            pslots[3].walking = 0;
            assert(mpp_ai_slot_of((uintptr_t)cctx[0]) == 3 && mpp_ai_company == 6 && mpp_ai_aboard == 1);
            mpp_ai_aboard = 0;
            pslots[3].player = player3;
            pslots[3].ship = seat3;
            pslots[3].seated = seated3;
            pslots[3].walking = walking3;
            /* read once a step: a change shows at the next step */
            test_mpp_factions[2] = fshared;
            assert(mpp_ai_slot_of((uintptr_t)cctx[0]) == 2);
            stats.issued = issued_was + 2;
            /* a shared company (coop): slot 2's company is X4's player faction: nothing is slot 2's */
            assert(!mpp_ai_slot_of((uintptr_t)cctx[0]) && !mpp_ai_slot_of((uintptr_t)cctx[1]));
            test_company_object(ship2, fshared, NULL);
            test_company_object(room2, fshared, ship2);
            test_company_person(pilot2, fshared, room2);
            stats.issued = issued_was + 3;
            assert(!mpp_ai_slot_of((uintptr_t)cctx[0]) && mpp_ai_company == 7);
            test_mpp_factions[2] = NULL; /* no faction for slot 2 yet */
            stats.issued = issued_was + 4;
            assert(!mpp_ai_slot_of((uintptr_t)cctx[1]) && mpp_ai_company == 7);
            /* on another thread the companies' table is neither read nor written: as before, counted */
            test_mpp_factions[2] = fc2;
            stats.issued = issued_was + 5;
            {
                const DWORD t = ui_thread;
                ui_thread = t + 1;
                assert(!mpp_ai_slot_of((uintptr_t)cctx[1]) && mpp_ai_company == 7 &&
                       mpp_ai_company_thread == 1);
                ui_thread = t;
                /* not written there: the frame thread reads the table itself in the same step (no faction
                 * by now) */
                test_mpp_factions[2] = NULL;
                assert(!mpp_ai_slot_of((uintptr_t)cctx[1]) && mpp_ai_company == 7);
                test_mpp_factions[2] = fc2;
                stats.issued = issued_was + 6;
                assert(mpp_ai_slot_of((uintptr_t)cctx[1]) == 2 && mpp_ai_company == 8 &&
                       mpp_ai_company_thread == 1);
            }
            mpp_ai_company_on = 0;
            stats.issued = issued_was;
            mpp_cmd_ship_test = ship_was;
            mpp_faction_of = of_was;
            mpp_faction_cell = cell_was;
            memset(test_company_controllables, 0, sizeof(test_company_controllables));
            {
                char text[1024];
                assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " company=0/8/1 "));
            }
            mpp_ai_company = mpp_ai_company_thread = 0;
        }
        pslots[2].length = length;
        pslots[2].player = NULL;
        mpp_ai_on = 0;
        ui_thread = ui_was;
        mpp_a1_open = a1_was;
        mpp_ai_frames = mpp_ai_entered = mpp_ai_inside = mpp_ai_conflicts = mpp_ai_refused = 0;
        mpp_ai_show_frames = mpp_ai_show1_frames = 0;
    }
    /* the calls' scope */
    mpp_calls = mpp_call_refused = 0;
    assert(!mpp_call_enter(2) && mpp_call_refused == 1); /* no player */
    assert(!mpp_call_enter(1) && !mpp_call_enter(PILOT_SLOTS + 1) && mpp_call_refused == 3);
    mpp_armed = 0;
    assert(!mpp_call_enter(2) && mpp_call_refused == 4 && !mpp_calls);
    assert(!mpp_claim(2, 0x1615a0)); /* not armed: no claim */
    {
        char out[768];
        mpp_armed = 1;
        assert(mpp_status(out, sizeof(out)) > 0 && strstr(out, "armed=1 owners=1 ") &&
               strstr(out, " refused=1 "));
    }
    /* Slot 1's claim: an owner for the lists and for what its frames show and say, never a scope. */
    {
        mpp_armed = 1;
        mpp_count = 0;
        mpp_claim_id(1, 0x1615a0);
        const LONG64 frames = mpp_frames;
        const unsigned scope = pstk_scope_slot;
        pstk_scope_slot = 0;
        assert(mpp_slot_of(sub) == 1 && !mpp_show_slot());
        {
            const unsigned c = mpp_frame_enter(sub);
            assert(c == MPP_FRAME_OWNED1 && mpp_frames == frames && mpp_depth1 == 1 && mpp_show_slot() == 1 &&
                   !pstk_scope_slot);
            {
                const unsigned inner = mpp_frame_enter(sub);
                assert(inner == MPP_FRAME_OWNED1 && mpp_depth1 == 2);
                mpp_frame_leave(inner);
                assert(mpp_depth1 == 1);
            }
            mpp_frame_leave(c);
            assert(!mpp_depth1 && !mpp_show_slot());
        }
        pstk_scope_slot = 3;
        assert(!mpp_frame_enter(sub) && !mpp_depth1 &&
               !mpp_show_slot()); /* inside another slot's scope: as it is */
        pstk_scope_slot = 2;
        mpp_depth = 1;
        assert(mpp_show_slot() == 2);
        mpp_depth = 0;
        assert(!mpp_show_slot());
        pstk_scope_slot = scope;
        mpp_count = 0;
    }
    /* the claim of a mission's root, some parents above its cue (a continued game's owners) */
    {
        static unsigned char tree[3][0x200];
        uintptr_t vt = (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT));
        for (unsigned i = 0; i < 3; i++) {
            uint64_t id = 0x900u + i;
            uintptr_t up = i < 2 ? (uintptr_t)tree[i + 1] : 0;
            memcpy(tree[i], &vt, 8);
            memcpy(tree[i] + MPP_CUE_ID, &id, 8);
            memcpy(tree[i] + MPP_CUE_PARENT, &up, 8);
        }
        tmo_claim_tree = tree[0];
        mpp_claim_cue = tmo_claim_cue;
        mpp_armed = 1;
        mpp_count = 0;
        const LONG64 gone = mpp_claim_gone;
        assert(mpp_claim_up(8, 0x900, 2) && mpp_count == 1 && mpp_owner_of(0x902) == 8 &&
               mpp_slot_of(tree[0]) == 8 && mpp_slot_of(tree[2]) == 8);
        assert(mpp_claim_up(2, 0x900, 0) && mpp_slot_of(tree[0]) == 2 &&
               mpp_slot_of(tree[1]) == 8); /* the nearest owner */
        assert(!mpp_claim_up(2, 0x900, 3) && !mpp_claim_up(2, 0x999, 0) &&
               mpp_claim_gone == gone + 2); /* past the root; no such cue */
        assert(!mpp_claim_up(0, 0x900, 0) && !mpp_claim_up(PILOT_SLOTS + 1, 0x900, 0) &&
               !mpp_claim_up(2, 0x900, MPP_DEPTH));
        memset(tree[1], 0, 8);
        assert(!mpp_claim_up(3, 0x900, 1) && mpp_count == 2); /* the parent is no cue */
        mpp_armed = 0;
        assert(!mpp_claim_up(2, 0x900, 0));
        mpp_armed = 1;
        mpp_count = 0;
        mpp_claim_cue = NULL;
        mpp_claim_gone = gone;
    }
    /* The active mission per slot: a planted manager with three missions (IDs 0x51, 0x52, 0x53), slot 1's active one 0x52. */
    {
        static _Alignas(16) unsigned char manager[0x400], list[UIMIS_MISSION_SIZE * 3];
        unsigned char *const base = pnat_base;
        uint64_t kept = 0;
        void *m = manager;
        uint64_t v;
        memset(manager, 0, sizeof(manager));
        memset(list, 0, sizeof(list));
        pnat_base = image;
        memcpy(&kept, X4P(UIMIS_MISSION_MANAGER), 8);
        memcpy(X4P(UIMIS_MISSION_MANAGER), &m, 8);
        for (unsigned i = 0; i < 3; i++) {
            v = 0x51u + i;
            memcpy(list + i * UIMIS_MISSION_SIZE, &v, 8);
        }
        {
            uintptr_t range[2] = {(uintptr_t)list, (uintptr_t)list + sizeof(list)};
            memcpy(manager + UIMIS_MISSIONS, range, 16);
        }
        v = 0x52;
        memcpy(manager + MPP_MGR_ACTIVE, &v, 8);
        v = 1;
        memcpy(manager + MPP_MGR_ACTIVE_INDEX, &v, 8);
#define TMO_ACTIVE(id, index)                                 \
    (!memcmp(manager + MPP_MGR_ACTIVE, &(uint64_t){id}, 8) && \
     !memcmp(manager + MPP_MGR_ACTIVE_INDEX, &(uint64_t){index}, 8))
        mpp_armed = 1;
        memset(mpp_active, 0, sizeof(mpp_active));
        mpp_active_open = 0;
        mpp_active_gone = mpp_active_shown = mpp_active_shown_changed = 0;
        mpp_active_enter(1, 0);
        assert(!mpp_active_open && TMO_ACTIVE(0x52, 1)); /* slot 1: the canonical one itself */
        mpp_active_enter(2, 0);
        assert(mpp_active_open == 2 && TMO_ACTIVE(0, 0)); /* slot 2 has none yet */
        mpp_active_enter(3, 0);
        assert(mpp_active_open == 2); /* one scope at a time */
        v = 0x53;
        memcpy(manager + MPP_MGR_ACTIVE, &v, 8);
        v = 2;
        memcpy(manager + MPP_MGR_ACTIVE_INDEX, &v, 8); /* slot 2's SetActiveMission */
        mpp_active_leave(3, 1);
        assert(mpp_active_open == 2);
        mpp_active_leave(2, 1);
        assert(!mpp_active_open && mpp_active[2] == 0x53 && TMO_ACTIVE(0x52, 1));
        /* The vector moved (mission 0x51 ended): the indices are found again by ID. */
        memmove(list, list + UIMIS_MISSION_SIZE, 2 * UIMIS_MISSION_SIZE);
        {
            uintptr_t range[2] = {(uintptr_t)list, (uintptr_t)list + 2 * UIMIS_MISSION_SIZE};
            memcpy(manager + UIMIS_MISSIONS, range, 16);
        }
        v = 0;
        memcpy(manager + MPP_MGR_ACTIVE_INDEX, &v, 8); /* X4's own fix-up of the canonical index */
        mpp_active_enter(2, 0);
        assert(TMO_ACTIVE(0x53, 1));
        mpp_active_leave(2, 1);
        assert(TMO_ACTIVE(0x52, 0) && mpp_active[2] == 0x53);
        /* Client 2's presentation: its own active mission shown, nothing kept; a change there is counted. */
        mpp_active_enter(2, 1);
        assert(TMO_ACTIVE(0x53, 1));
        mpp_active_leave(2, 0);
        assert(TMO_ACTIVE(0x52, 0) && mpp_active[2] == 0x53 && mpp_active_shown == 1 &&
               !mpp_active_shown_changed);
        mpp_active_enter(2, 1);
        v = 0x52;
        memcpy(manager + MPP_MGR_ACTIVE, &v, 8);
        mpp_active_leave(2, 0);
        assert(mpp_active[2] == 0x53 && mpp_active_shown_changed == 1 && TMO_ACTIVE(0x52, 0));
        /* ...but a change made while X4's Guidance script ran in the scope (client 2's own Plot course) is kept on this
         * client as its course: shown by its presentation, never run by the simulation (manual game of 1 Dec, desync at
         * 5891: slot 2's scheduled generic offers read player.hasactivemission from client 2's course). */
#define TMO_SET(id, index)                                 \
    do {                                                   \
        uint64_t tmo_v = (id);                             \
        memcpy(manager + MPP_MGR_ACTIVE, &tmo_v, 8);       \
        tmo_v = (index);                                   \
        memcpy(manager + MPP_MGR_ACTIVE_INDEX, &tmo_v, 8); \
    } while (0)
        {
            const LONG64 md_was = script_rng_guidance_frames;
            mpp_active_guidance = mpp_active_guidance_refused = 0;
            memset(mpp_course, 0, sizeof(mpp_course));
            memset(mpp_course_base, 0, sizeof(mpp_course_base));
            tmo_active_own_id = 0x52;
            mpp_active_own_test = tmo_active_own; /* 0x52 stands for client 2's own course here */
            mpp_active_enter(2, 1);
            assert(TMO_ACTIVE(0x53, 1));
            v = 0x52;
            memcpy(manager + MPP_MGR_ACTIVE, &v, 8);
            script_rng_guidance_frames++;
            mpp_active_leave(2, 0);
            assert(mpp_active[2] == 0x53 && mpp_course[2] == 0x52 && mpp_course_base[2] == 0x53 &&
                   mpp_active_guidance == 1 && TMO_ACTIVE(0x52, 0));
            mpp_active_enter(2, 1);
            assert(TMO_ACTIVE(0x52, 0));
            mpp_active_leave(2, 0);
            assert(mpp_course[2] == 0x52 && mpp_active_guidance == 1);
            /* The simulation's scope of slot 2 runs on slot 2's own active mission, the same on every client, and keeps it. */
            {
                const uint64_t h = mpp_owners_hash();
                char a[64], b[64];
                const int n = mpp_state(a, sizeof(a));
                mpp_active_enter(2, 0);
                assert(mpp_active_open == 2 && !mpp_active_pres && TMO_ACTIVE(0x53, 1));
                mpp_active_leave(2, 1);
                assert(mpp_active[2] == 0x53 && mpp_course[2] == 0x52 && TMO_ACTIVE(0x52, 0));
                /* the hash and the join line are the simulation's alone: the course is this client's */
                mpp_course[2] = 0;
                assert(mpp_owners_hash() == h && n > 0 && mpp_state(b, sizeof(b)) == n &&
                       !memcmp(a, b, (size_t)n));
                mpp_course[2] = 0x52;
            }
            {
                char text[1200];
                assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " course=0/52/0/0"));
            }
            /* ...nor what X4's manager made the active one when that course ended (the two-PC game of 24 Nov: player 1's
             * story): the course is gone, slot 2's simulation mission stays as it was, and so does the canonical one. */
            {
                const uintptr_t range[2] = {(uintptr_t)list + UIMIS_MISSION_SIZE,
                                            (uintptr_t)list + 2 * UIMIS_MISSION_SIZE};
                uintptr_t was[2]; /* 0x52 gone */
                memcpy(was, manager + UIMIS_MISSIONS, 16);
                memcpy(manager + UIMIS_MISSIONS, range, 16);
                mpp_active[2] = 0;
                mpp_course_base[2] = 0;
                /* the scope is open on slot 2's course 0x52; X4 ended it and made 0x53, another player's, the active one */
                mpp_active_open = 2;
                mpp_active_pres = 1;
                mpp_active_presented = 0x52;
                mpp_active_saved = 0x53;
                mpp_active_guidance_at = script_rng_guidance_frames;
                TMO_SET(0x53, 0);
                script_rng_guidance_frames++;
                mpp_active_leave(2, 0);
                assert(!mpp_course[2] && !mpp_active[2] && mpp_active_guidance == 1 &&
                       mpp_active_guidance_refused == 1 && TMO_ACTIVE(0x53, 0) && !mpp_active_pres);
                memcpy(manager + UIMIS_MISSIONS, was, 16);
                TMO_SET(0x52, 0);
                /* While the course is still there, it stays this client's. */
                tmo_active_own_id = 0x99;
                mpp_active[2] = 0x53;
                mpp_course[2] = 0x52;
                mpp_course_base[2] = 0x53;
                mpp_active_enter(2, 1);
                assert(TMO_ACTIVE(0x52, 0));
                TMO_SET(0x53, 1);
                script_rng_guidance_frames++;
                mpp_active_leave(2, 0);
                assert(mpp_course[2] == 0x52 && mpp_active[2] == 0x53 && mpp_active_guidance_refused == 2 &&
                       TMO_ACTIVE(0x52, 0));
                /* None is always slot 2's own (its course removed, no other mission made active): the presentation shows the
                 * simulation's one again. */
                mpp_active_enter(2, 1);
                assert(TMO_ACTIVE(0x52, 0));
                TMO_SET(0, 0);
                script_rng_guidance_frames++;
                mpp_active_leave(2, 0);
                assert(!mpp_course[2] && mpp_active[2] == 0x53 && mpp_active_guidance == 2 &&
                       mpp_active_guidance_refused == 2);
                mpp_active_enter(2, 1);
                assert(TMO_ACTIVE(0x53, 1));
                mpp_active_leave(2, 0);
                assert(TMO_ACTIVE(0x52, 0));
                {
                    char text[1200];
                    assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " guidance=2/2 ") &&
                           strstr(text, " course=0/0/0/0"));
                }
                /* The simulation moved slot 2 on (an accept, a mission's end): the course is not shown any more. */
                mpp_course[2] = 0x52;
                mpp_course_base[2] = 0x53;
                mpp_active[2] = 0;
                mpp_active_enter(2, 1);
                assert(TMO_ACTIVE(0, 0) && !mpp_course[2]);
                mpp_active_leave(2, 0);
                assert(TMO_ACTIVE(0x52, 0));
                /* A continue's mpp_active_set replaces a course too. */
                mpp_active[2] = 0x53;
                mpp_course[2] = 0x52;
                mpp_course_base[2] = 0x53;
                assert(mpp_active_set(2, 0x53) && !mpp_course[2]);
                /* The same for slots 3 and 8 (every player 2..N): its own course kept for its presentation, its simulation
                 * scope on its own active mission (none here). */
                for (unsigned k = 3; k <= PILOT_SLOTS; k += PILOT_SLOTS - 3) {
                    const LONG64 kept_was = mpp_active_guidance;
                    tmo_active_own_slot = k;
                    tmo_active_own_id = 0x52;
                    mpp_active[k] = 0;
                    mpp_active_enter(k, 1);
                    assert(mpp_active_open == k && TMO_ACTIVE(0, 0));
                    TMO_SET(0x52, 0);
                    script_rng_guidance_frames++;
                    mpp_active_leave(k, 0);
                    assert(!mpp_active[k] && mpp_course[k] == 0x52 && mpp_active_guidance == kept_was + 1 &&
                           TMO_ACTIVE(0x52, 0));
                    mpp_active_enter(k, 1);
                    assert(TMO_ACTIVE(0x52, 0));
                    mpp_active_leave(k, 0);
                    mpp_active_enter(k, 0);
                    assert(TMO_ACTIVE(0, 0));
                    mpp_active_leave(k, 1);
                    assert(!mpp_active[k] && mpp_course[k] == 0x52 && TMO_ACTIVE(0x52, 0));
                    mpp_course[k] = 0;
                }
                tmo_active_own_slot = 2;
                TMO_SET(0x52, 0);
            }
            mpp_active_own_test = NULL;
            mpp_active_guidance = mpp_active_guidance_refused = 0;
            memset(mpp_course, 0, sizeof(mpp_course));
            memset(mpp_course_base, 0, sizeof(mpp_course_base));
            mpp_active[2] = 0x53;
            script_rng_guidance_frames = md_was;
        }
        /* Slot 1's active mission in the simulation (header 'active', player 1): every outermost MD or AI frame outside
         * every scope runs on mpp_active[1], X4's value between the frames is client 1's display; a Guidance frame there is
         * the local player's own course. Client 1 plays first, then clients 2, 3 and 8. The vector holds 0x52, 0x53 and
         * 0x54 (a course). */
        {
            const uintptr_t three[2] = {(uintptr_t)list, (uintptr_t)list + 3 * UIMIS_MISSION_SIZE};
            uintptr_t was[2];
            const DWORD ui_was = ui_thread;
            script_rng_frame *const current_was = script_rng_current;
            static script_rng_frame guidance;
            memset(&guidance, 0, sizeof(guidance));
            guidance.id.kind = SCRIPT_RNG_MD;
            strcpy(guidance.id.name, "Guidance.NewTarget");
            memcpy(was, manager + UIMIS_MISSIONS, 16);
            memcpy(manager + UIMIS_MISSIONS, three, 16);
            memcpy(list + 2 * UIMIS_MISSION_SIZE, &(uint64_t){0x54}, 8);
            ui_thread = GetCurrentThreadId();
            script_rng_current = NULL;
            mpp_local_slot_test = tmo_local;
            mpp_active_own_test = tmo_active_own;
            mpp_a1_open = mpp_a1_known = 0;
            mpp_a1_left = 0;
            memset(mpp_course, 0, sizeof(mpp_course));
            memset(mpp_course_base, 0, sizeof(mpp_course_base));
            mpp_active_guidance = mpp_active_guidance_refused = 0;
            mpp_a1_swaps = mpp_a1_outside = mpp_a1_moved = 0;
            /* client 1: player 1 has no active mission yet */
            tmo_local_slot = 1;
            tmo_active_own_slot = 1;
            tmo_active_own_id = 0x54;
            TMO_SET(0, 0);
            unsigned c = mpp_a1_enter(1);
            assert(c == MPP_FRAME_A1 && mpp_a1_known && !mpp_active[1] && mpp_a1_open);
            assert(!mpp_a1_enter(1) && !mpp_a1_enter(0)); /* nested frames: the outer one decides */
            mpp_a1_leave();
            assert(!mpp_a1_open && TMO_ACTIVE(0, 0));
            /* player 1's Plot course: the Guidance frame on client 1 makes 0x54 X4's active mission there */
            script_rng_current = &guidance;
            c = mpp_a1_enter(1);
            assert(c && mpp_a1_guidance && TMO_ACTIVE(0, 0));
            TMO_SET(0x54, 2);
            mpp_a1_leave();
            assert(mpp_course[1] == 0x54 && !mpp_course_base[1] && !mpp_active[1] &&
                   mpp_active_guidance == 1 && TMO_ACTIVE(0x54, 2)); /* the display */
            /* the manager's offers for player 1 (sector change, ten minutes): the simulation's value, none, as on client 2 */
            script_rng_current = NULL;
            c = mpp_a1_enter(1);
            assert(c && !mpp_a1_guidance && TMO_ACTIVE(0, 0) && mpp_a1_swaps == 1);
            mpp_a1_leave();
            assert(TMO_ACTIVE(0x54, 2) && mpp_course[1] == 0x54);
            c = mpp_a1_enter(0);
            assert(c && TMO_ACTIVE(0, 0));
            mpp_a1_leave();
            assert(TMO_ACTIVE(0x54, 2)); /* an AI frame alike */
            /* inside a slot scope, off the frame thread or while client k's presentation is open: nothing */
            pstk_scope_slot = 2;
            assert(!mpp_a1_enter(1));
            pstk_scope_slot = 0;
            pres_open = 1;
            assert(!mpp_a1_enter(1));
            pres_open = 0;
            ui_thread = ui_was == GetCurrentThreadId() ? ui_was + 1 : ui_was;
            assert(!mpp_a1_enter(1));
            ui_thread = GetCurrentThreadId();
            /* a frame of the simulation makes 0x53 slot 1's active mission (an accept): every client's, the course gives way */
            c = mpp_a1_enter(1);
            TMO_SET(0x53, 1);
            mpp_a1_leave();
            assert(mpp_active[1] == 0x53 && !mpp_course[1] && mpp_a1_moved == 1 && TMO_ACTIVE(0x53, 1));
            /* between the frames a replayed SetActiveMission(0x52): the simulation's too */
            TMO_SET(0x52, 0);
            c = mpp_a1_enter(1);
            assert(mpp_active[1] == 0x52 && mpp_a1_outside == 1 && TMO_ACTIVE(0x52, 0));
            mpp_a1_leave();
            assert(TMO_ACTIVE(0x52, 0));
            {
                char text[1200];
                assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " a1=52/"));
            }
            /* clients 2, 3 and 8: X4's value is slot 1's simulation value; the local player's Guidance frame (its own course,
             * outside every scope) runs on that player's display and leaves slot 1's value as it was. */
            for (unsigned k = 2; k <= PILOT_SLOTS; k += k == 3 ? PILOT_SLOTS - 3 : 1) {
                const LONG64 kept_was = mpp_active_guidance, refused_was = mpp_active_guidance_refused;
                tmo_local_slot = k;
                tmo_active_own_slot = k;
                tmo_active_own_id = 0x54;
                mpp_active[k] = 0x53;
                mpp_course[k] = 0;
                memcpy(manager + UIMIS_MISSIONS, three, 16);
                script_rng_current = &guidance;
                c = mpp_a1_enter(1);
                assert(c && TMO_ACTIVE(0x53, 1)); /* slot k's own */
                TMO_SET(0x54, 2);
                mpp_a1_leave();
                assert(mpp_course[k] == 0x54 && mpp_course_base[k] == 0x53 && mpp_active[k] == 0x53 &&
                       mpp_active[1] == 0x52 && mpp_active_guidance == kept_was + 1 && TMO_ACTIVE(0x52, 0));
                script_rng_current = NULL;
                c = mpp_a1_enter(1);
                assert(c && TMO_ACTIVE(0x52, 0));
                mpp_a1_leave(); /* as on client 1 */
                mpp_active_enter(k, 1);
                assert(TMO_ACTIVE(0x54, 2));
                mpp_active_leave(k, 0);
                assert(TMO_ACTIVE(0x52, 0)); /* its HUD */
                mpp_active_enter(k, 0);
                assert(TMO_ACTIVE(0x53, 1));
                mpp_active_leave(k, 1);
                assert(mpp_active[k] == 0x53 && TMO_ACTIVE(0x52, 0));
                /* EndGuidance, unscoped: the course mission removed and X4 makes 0x53 the active one; slot 1's value stays */
                script_rng_current = &guidance;
                c = mpp_a1_enter(1);
                assert(TMO_ACTIVE(0x54, 2));
                memcpy(manager + UIMIS_MISSIONS, was, 16);
                TMO_SET(0x53, 1);
                mpp_a1_leave();
                assert(!mpp_course[k] && mpp_active[k] == 0x53 && mpp_active[1] == 0x52 &&
                       mpp_active_guidance_refused == refused_was + 1 && TMO_ACTIVE(0x52, 0));
                mpp_course[k] = 0;
                mpp_active[k] = 0;
            }
            script_rng_current = current_was;
            ui_thread = ui_was;
            mpp_local_slot_test = NULL;
            mpp_active_own_test = NULL;
            tmo_active_own_slot = 2;
            mpp_a1_open = mpp_a1_known = 0;
            mpp_a1_left = 0;
            mpp_active[1] = 0;
            mpp_active[2] = 0x53;
            memset(mpp_course, 0, sizeof(mpp_course));
            memset(mpp_course_base, 0, sizeof(mpp_course_base));
            mpp_active_guidance = mpp_active_guidance_refused = 0;
            memcpy(manager + UIMIS_MISSIONS, was, 16);
            memcpy(list + 2 * UIMIS_MISSION_SIZE, &(uint64_t){0x53}, 8);
            TMO_SET(0x52, 0);
        }
#undef TMO_SET
        /* Slot 2's active mission ended outside its scope: none at its next scope, counted. */
        {
            uintptr_t range[2] = {(uintptr_t)list, (uintptr_t)list + UIMIS_MISSION_SIZE};
            memcpy(manager + UIMIS_MISSIONS, range, 16);
        }
        mpp_active_enter(2, 0);
        assert(TMO_ACTIVE(0, 0) && mpp_active_gone == 1);
        mpp_active_leave(2, 1);
        assert(!mpp_active[2] && TMO_ACTIVE(0x52, 0));
        /* A continue (mpp_active_set, the probe's claim tick): slot k's saved active mission again, for slots 2, 3 and 8; a
         * mission the vector does not hold, slot 1 and slots out of range are refused, none is always taken. An open scope of
         * that slot holds the new one at once and keeps it at its leave; another slot's open scope is not touched. */
        {
            const uint64_t h = mpp_owners_hash();
            assert(!mpp_active_set(2, 0x53) && !mpp_active[2]); /* 0x53 is no mission of the vector now */
            assert(!mpp_active_set(0, 0x52) && !mpp_active_set(PILOT_SLOTS + 1, 0x52)); /* slot 1: below */
            for (unsigned k = 2; k <= PILOT_SLOTS; k += k == 3 ? PILOT_SLOTS - 3 : 1) {
                assert(mpp_active_set(k, 0x52) && mpp_active[k] == 0x52 && TMO_ACTIVE(0x52, 0) &&
                       mpp_owners_hash() != h);
                mpp_active_enter(k, 0);
                assert(mpp_active_open == k && TMO_ACTIVE(0x52, 0)); /* its scope runs on it */
                mpp_active_leave(k, 1);
                assert(mpp_active[k] == 0x52 && TMO_ACTIVE(0x52, 0));
                assert(mpp_active_set(k, 0) && !mpp_active[k]);
            }
            assert(mpp_owners_hash() == h);
            /* client 3's presentation open: it shows the new one at once, and its leave keeps it */
            mpp_active_enter(3, 1);
            assert(TMO_ACTIVE(0, 0));
            assert(mpp_active_set(3, 0x52) && mpp_active[3] == 0x52 && TMO_ACTIVE(0x52, 0));
            assert(mpp_active_set(2, 0) && !mpp_active[2] &&
                   TMO_ACTIVE(0x52, 0)); /* slot 2: slot 3's scope as it was */
            mpp_active_leave(3, 0);
            assert(mpp_active[3] == 0x52 && TMO_ACTIVE(0x52, 0) && !mpp_active_open);
            /* slot 3's simulation scope open: set to none there, and its leave keeps none */
            mpp_active_enter(3, 0);
            assert(TMO_ACTIVE(0x52, 0));
            assert(mpp_active_set(3, 0) && TMO_ACTIVE(0, 0));
            mpp_active_leave(3, 1);
            assert(!mpp_active[3] && TMO_ACTIVE(0x52, 0) && mpp_owners_hash() == h);
            mpp_armed = 0;
            assert(!mpp_active_set(2, 0x52) && !mpp_active[2]);
            mpp_armed = 1;
        }
        /* Another player's mission is never a slot's active one (mpp_active_keep). When the active mission ends X4's manager
         * makes the next one of its list the active one, whoever's it is (a two-player game of 7 Dec: player 1's
         * guidance ended and player 2's cadet story became player 1's; after a save and a continue player 1's HUD led to
         * player 2's satellite). The vector holds 0x52 (slot 2's), 0x53 (nobody's) and 0x54 (slot 3's). */
#define TMO_SET(id, index)                                 \
    do {                                                   \
        uint64_t tmo_v = (id);                             \
        memcpy(manager + MPP_MGR_ACTIVE, &tmo_v, 8);       \
        tmo_v = (index);                                   \
        memcpy(manager + MPP_MGR_ACTIVE_INDEX, &tmo_v, 8); \
    } while (0)
        {
            uintptr_t was[2];
            memcpy(was, manager + UIMIS_MISSIONS, 16);
            const uintptr_t three[2] = {(uintptr_t)list, (uintptr_t)list + 3 * UIMIS_MISSION_SIZE};
            for (unsigned i = 0; i < 3; i++) {
                memcpy(list + i * UIMIS_MISSION_SIZE, &(uint64_t){0x52u + i}, 8);
            }
            memcpy(manager + UIMIS_MISSIONS, three, 16);
            const DWORD ui_was = ui_thread;
            script_rng_frame *const current_was = script_rng_current;
            const unsigned scope_was = pstk_scope_slot;
            ui_thread = GetCurrentThreadId();
            script_rng_current = NULL;
            pstk_scope_slot = 0;
            pres_open = 0;
            mpp_local_slot_test = tmo_local;
            tmo_local_slot = 1;
            mpp_mission_owner_test = tmo_mission_owner;
            mpp_active_open = 0;
            mpp_active_refused = mpp_active_repaired = 0;
            mpp_a1_open = 0;
            mpp_a1_known = 1;
            memset(mpp_active, 0, sizeof(mpp_active));
            memset(mpp_course, 0, sizeof(mpp_course));
            memset(mpp_course_base, 0, sizeof(mpp_course_base));
            assert(mpp_active_foreign(1, 0x52) && mpp_active_foreign(2, 0x54) &&
                   !mpp_active_foreign(2, 0x52) && !mpp_active_foreign(3, 0x53) && !mpp_active_foreign(1, 0));
            /* Player 1's frame ended its active mission (0x57, gone from the list) and X4 made 0x52 the active one: none. */
            mpp_active[1] = 0x57;
            mpp_a1_left = 0;
            TMO_SET(0, 0);
            unsigned c = mpp_a1_enter(1);
            assert(c == MPP_FRAME_A1 && TMO_ACTIVE(0, 0));
            TMO_SET(0x52, 0);
            mpp_a1_leave();
            assert(!mpp_active[1] && TMO_ACTIVE(0, 0) && mpp_active_refused == 1);
            /* Its own (nobody's) 0x53: kept. Then X4 makes 0x54 (slot 3's) the active one while 0x53 is still a mission: 0x53. */
            c = mpp_a1_enter(1);
            TMO_SET(0x53, 1);
            mpp_a1_leave();
            assert(mpp_active[1] == 0x53 && TMO_ACTIVE(0x53, 1) && mpp_active_refused == 1);
            c = mpp_a1_enter(1);
            TMO_SET(0x54, 2);
            mpp_a1_leave();
            assert(mpp_active[1] == 0x53 && TMO_ACTIVE(0x53, 1) && mpp_active_refused == 2);
            /* Between the frames (a replayed click of player 1 on player 2's mission): refused alike. */
            TMO_SET(0x52, 0);
            c = mpp_a1_enter(1);
            assert(c && mpp_active[1] == 0x53 && TMO_ACTIVE(0x53, 1) && mpp_active_refused == 3);
            mpp_a1_leave();
            /* Slots 2, 3 and 8, the simulation's scopes: another player's mission refused, its own and nobody's kept. */
            for (unsigned k = 2; k <= PILOT_SLOTS; k += k == 3 ? PILOT_SLOTS - 3 : 1) {
                const LONG64 refused = mpp_active_refused;
                const uint64_t other = k == 2 ? 0x54 : 0x52;
                mpp_active[k] = 0x53;
                mpp_active_enter(k, 0);
                assert(mpp_active_open == k && TMO_ACTIVE(0x53, 1));
                TMO_SET(other, other - 0x52);
                mpp_active_leave(k, 1);
                assert(mpp_active[k] == 0x53 && TMO_ACTIVE(0x53, 1) && mpp_active_refused == refused + 1);
                mpp_active[k] = 0x57;
                mpp_active_enter(k, 0);
                assert(TMO_ACTIVE(0, 0)); /* its mission ended outside its scope */
                TMO_SET(other, other - 0x52);
                mpp_active_leave(k, 1);
                assert(!mpp_active[k] && TMO_ACTIVE(0x53, 1) && mpp_active_refused == refused + 2);
                if (k == 3) {
                    mpp_active_enter(3, 0);
                    TMO_SET(0x54, 2);
                    mpp_active_leave(3, 1);
                    assert(mpp_active[3] == 0x54 && mpp_active_refused == refused + 2);
                }
                mpp_active[k] = 0;
            }
            /* A continue's mpp_active_set: slot 1 now too (outside every frame), another player's mission refused for any slot. */
            assert(!mpp_active_set(1, 0x52) && !mpp_active_set(2, 0x54) && !mpp_active_set(8, 0x52) &&
                   mpp_active[1] == 0x53);
            assert(mpp_active_set(1, 0) && !mpp_active[1] && TMO_ACTIVE(0, 0) && !mpp_a1_left);
            assert(mpp_active_set(1, 0x53) && mpp_active[1] == 0x53 && TMO_ACTIVE(0x53, 1) &&
                   mpp_a1_left == 0x53);
            mpp_a1_open = 1;
            assert(!mpp_active_set(1, 0));
            mpp_a1_open = 0;
            /* ...while client 3's presentation holds the manager: its leave puts slot 1's new value back */
            mpp_active[3] = 0x54;
            mpp_active_enter(3, 1);
            assert(TMO_ACTIVE(0x54, 2));
            assert(mpp_active_set(1, 0) && TMO_ACTIVE(0x54, 2));
            mpp_active_leave(3, 0);
            assert(TMO_ACTIVE(0, 0) && !mpp_active[1]);
            /* The continue's repair (a save of a build before the refusal): every slot whose active mission is another slot's
             * has none; its own stays. On client 1 player 1's none is X4's value at once. */
            {
                char out[64];
                mpp_active[1] = 0x52;
                mpp_active[2] = 0x52;
                mpp_active[3] = 0x52;
                mpp_active[8] = 0x53;
                TMO_SET(0x52, 0);
                mpp_a1_left = 0x52;
                assert(mpp_active_repair(out, sizeof(out)) > 0 && !strcmp(out, "1:52,3:52"));
                assert(!mpp_active[1] && mpp_active[2] == 0x52 && !mpp_active[3] && mpp_active[8] == 0x53 &&
                       TMO_ACTIVE(0, 0) && mpp_active_repaired == 2);
                assert(mpp_active_repair(out, sizeof(out)) > 0 && !strcmp(out, "-") &&
                       mpp_active_repaired == 2); /* nothing left */
                /* before player 1's first frame: X4's own value, the save's */
                mpp_a1_known = 0;
                TMO_SET(0x54, 2);
                {
                    uint64_t id = 0;
                    assert(mpp_active_of(1, &id) && id == 0x54);
                }
                assert(mpp_active_repair(out, sizeof(out)) > 0 && !strcmp(out, "1:54") && mpp_a1_known &&
                       TMO_ACTIVE(0, 0));
                mpp_a1_open = 1;
                assert(mpp_active_repair(out, sizeof(out)) > 0 && !strcmp(out, "-"));
                mpp_a1_open = 0;
                {
                    char text[2048];
                    assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " active_refused=9/3"));
                }
                {
                    uint64_t id = 1;
                    assert(!mpp_active_of(0, &id) && !id && mpp_active_of(2, &id) && id == 0x52);
                }
            }
            mpp_mission_owner_test = NULL;
            mpp_local_slot_test = NULL;
            ui_thread = ui_was;
            script_rng_current = current_was;
            pstk_scope_slot = scope_was;
            memset(mpp_active, 0, sizeof(mpp_active));
            mpp_a1_known = 0;
            mpp_a1_left = 0;
            mpp_active_refused = mpp_active_repaired = 0;
            memcpy(manager + UIMIS_MISSIONS, was, 16);
            TMO_SET(0x52, 0);
        }
        /* Two clients continue the same save. Only one of them ends the saved course. */
#include "players/missions/tests/mission_course.h"
        /* An unowned plot mission made active in a frame outside any slot scope. The first and third
         * entries belong to other slots. The second is the local choice and the fourth the new mission. */
        {
            enum {
                second = 82,
                local_pick,
                third,
                plot
            };
            static _Alignas(16) unsigned char missions[4 * UIMIS_MISSION_SIZE];
            const uintptr_t four[2] = {(uintptr_t)missions, (uintptr_t)missions + sizeof(missions)};
            const uintptr_t gone[2] = {four[0], four[1] - UIMIS_MISSION_SIZE};
            uintptr_t was[2];
            memcpy(was, manager + UIMIS_MISSIONS, sizeof(was));
            for (unsigned i = 0; i < 4; i++) {
                const uint64_t id = second + i;
                memcpy(missions + i * UIMIS_MISSION_SIZE, &id, sizeof(id));
            }
            memcpy(manager + UIMIS_MISSIONS, four, sizeof(four));
            const DWORD ui_was = ui_thread;
            script_rng_frame *const current_was = script_rng_current;
            const unsigned scope_was = pstk_scope_slot;
            const uint64_t issued_was = stats.issued;
            ui_thread = GetCurrentThreadId();
            script_rng_current = NULL;
            pstk_scope_slot = pres_open = 0;
            mpp_local_slot_test = tmo_local;
            tmo_local_slot = 1;
            mpp_mission_owner_test = tmo_mission_owner;
            mpp_active_open = mpp_a1_open = 0;
            mpp_a1_known = 1;
            mpp_actor_slot = 0;
            mpp_actor_step = 0;
            mpp_new_kept = mpp_new_refused = mpp_new_given = mpp_actor_noted = 0;
            memset(mpp_active, 0, sizeof(mpp_active));
            memset(mpp_course, 0, sizeof(mpp_course));
            memset(mpp_course_base, 0, sizeof(mpp_course_base));
            stats.issued = 1000;
            assert(!mpp_actor_note(2, "craft") && !mpp_actor_note(0, "research"));
            assert(!mpp_actor_note(PILOT_SLOTS + 1, "research") && !mpp_actor_note(2, NULL));
            assert(!mpp_actor_noted && !mpp_actor_slot);
            mpp_active[1] = mpp_a1_left = local_pick;
            TMO_SET(local_pick, 1);
#define TMO_PLOT()                               \
    do {                                         \
        assert(mpp_a1_enter(1) == MPP_FRAME_A1); \
        TMO_SET(plot, 3);                        \
        mpp_a1_leave();                          \
    } while (0)
            TMO_PLOT();
            assert(mpp_active[1] == local_pick && TMO_ACTIVE(local_pick, 1) && !mpp_active[2]);
            assert(mpp_new_refused == 1 && !mpp_new_given && !mpp_new_kept);
            assert(mpp_actor_note(2, "research") && mpp_actor_slot == 2 && mpp_actor_noted == 1);
            stats.issued = 1014;
            TMO_PLOT();
            assert(mpp_active[1] == local_pick && TMO_ACTIVE(local_pick, 1) && mpp_active[2] == plot);
            assert(mpp_new_given == 1 && mpp_new_refused == 2 && !mpp_actor_slot);
            mpp_active[2] = 0;
            mpp_active[1] = mpp_a1_left = plot;
            TMO_SET(plot, 3);
            assert(mpp_a1_enter(1) == MPP_FRAME_A1);
            TMO_SET(0, 0);
            memcpy(manager + UIMIS_MISSIONS, gone, sizeof(gone));
            mpp_gone_seen = 0;
            mpp_a1_leave();
            memcpy(manager + UIMIS_MISSIONS, four, sizeof(four));
            assert(!mpp_active[1] && TMO_ACTIVE(0, 0) && mpp_gone_seen == 1);
            assert(mpp_gone_recs[0].tick == 1014 && mpp_gone_recs[0].id == plot);
            assert(!strcmp(mpp_gone_recs[0].frame, "-"));
            assert(mpp_actor_note(2, "research_cancel") && mpp_actor_note(2, "research"));
            stats.issued = 1500;
            TMO_PLOT();
            assert(!mpp_active[1] && TMO_ACTIVE(0, 0) && mpp_active[2] == plot);
            mpp_active[2] = 0;
            TMO_PLOT();
            assert(mpp_active[1] == plot && TMO_ACTIVE(plot, 3) && !mpp_active[2] && mpp_new_kept == 1);
            mpp_active[1] = mpp_a1_left = local_pick;
            TMO_SET(local_pick, 1);
            assert(mpp_actor_note(1, "research"));
            TMO_PLOT();
            assert(mpp_active[1] == plot && TMO_ACTIVE(plot, 3));
            assert(mpp_new_given == 3 && mpp_new_refused == 3);
            mpp_active[1] = mpp_a1_left = local_pick;
            TMO_SET(local_pick, 1);
            assert(mpp_actor_note(2, "research"));
            stats.issued += MPP_ACTOR_WINDOW + 1;
            TMO_PLOT();
            assert(mpp_active[1] == local_pick && !mpp_active[2] && mpp_new_refused == 4 && !mpp_actor_slot);
            assert(mpp_actor_note(PILOT_SLOTS, "research"));
            TMO_PLOT();
            assert(mpp_active[1] == local_pick && mpp_active[PILOT_SLOTS] == plot && mpp_new_given == 4);
            const LONG64 refused = mpp_active_refused;
            assert(mpp_actor_note(2, "research"));
            assert(mpp_a1_enter(1) == MPP_FRAME_A1);
            TMO_SET(third, 2);
            mpp_a1_leave();
            assert(mpp_active[1] == local_pick && TMO_ACTIVE(local_pick, 1));
            assert(mpp_active_refused == refused + 1 && !mpp_active[2] && mpp_actor_slot == 2);
            tmo_local_slot = 2;
            mpp_actor_slot = 0;
            mpp_active[2] = mpp_active[PILOT_SLOTS] = 0;
            assert(mpp_actor_note(2, "research"));
            TMO_PLOT();
            assert(mpp_active[1] == local_pick && TMO_ACTIVE(local_pick, 1) && mpp_active[2] == plot);
#undef TMO_PLOT
            char text[2048];
            assert(mpp_status(text, sizeof(text)) > 0);
            assert(strstr(text, " newactive=1/6/5/8 ") && strstr(text, " gone_by=1/1014:55:-"));
            mpp_gone_seen = 0;
            tmo_local_slot = 1;
            mpp_mission_owner_test = NULL;
            mpp_local_slot_test = NULL;
            ui_thread = ui_was;
            script_rng_current = current_was;
            pstk_scope_slot = scope_was;
            stats.issued = issued_was;
            mpp_actor_slot = 0;
            mpp_actor_step = 0;
            mpp_new_kept = mpp_new_refused = mpp_new_given = mpp_actor_noted = 0;
            memset(mpp_active, 0, sizeof(mpp_active));
            memset(mpp_course, 0, sizeof(mpp_course));
            mpp_a1_known = 0;
            mpp_a1_left = 0;
            mpp_active_refused = mpp_active_repaired = 0;
            memcpy(manager + UIMIS_MISSIONS, was, sizeof(was));
            TMO_SET(second, 0);
        }
        /* Slot one, two guests and the last slot each create a boarding mission. Only the
         * initiating player's active mission may change, even when the creation is unscoped. */
        {
            uintptr_t was[2];
            memcpy(was, manager + UIMIS_MISSIONS, 16);
            const uintptr_t three[2] = {(uintptr_t)list, (uintptr_t)list + 3 * UIMIS_MISSION_SIZE};
            for (unsigned i = 0; i < 3; ++i) {
                memcpy(list + i * UIMIS_MISSION_SIZE, &(uint64_t){82u + i}, 8);
            }
            memcpy(manager + UIMIS_MISSIONS, three, 16);
            static _Alignas(16) unsigned char root[512], another[512];
            static script_rng_frame boarding;
            static mpp_owner_rec owners_was[MPP_OWNERS];
            memcpy(owners_was, mpp_owners, sizeof(owners_was));
            const unsigned count_was = mpp_count, once_was = mpp_once_count;
            memset(&boarding, 0, sizeof(boarding));
            boarding.id.kind = SCRIPT_RNG_MD;
            strcpy(boarding.id.name, "Boarding.OperationCreated");
            const DWORD ui_was = ui_thread;
            script_rng_frame *const current_was = script_rng_current;
            const unsigned scope_was = pstk_scope_slot;
            ui_thread = GetCurrentThreadId();
            script_rng_current = NULL;
            pstk_scope_slot = pres_open = mpp_active_open = 0;
            mpp_local_slot_test = tmo_local;
            mpp_mission_owner_test = tmo_owner_table;
            mpp_a1_open = 0;
            mpp_a1_known = 1;
            mpp_active_refused = 0;
            mpp_expect_count = 0;
            mpp_expect_seq = 0;
            mpp_expect_pushed = mpp_expect_claimed = mpp_expect_dropped = 0;
            memset(mpp_course, 0, sizeof(mpp_course));
            memset(mpp_course_base, 0, sizeof(mpp_course_base));
            const char *create = "CreateBoardingOperation";
            const unsigned callers[] = {1, 2, 3, PILOT_SLOTS};
            for (unsigned i = 0; i < 4; ++i) {
                const unsigned k = callers[i], j = k == 2 ? 3u : 2u;
                mpp_count = mpp_once_count = 0;
                tmo_cue(root, vt, 83, NULL);
                memset(mpp_active, 0, sizeof(mpp_active));
                mpp_active[1] = 82;
                mpp_active[j] = 84;
                if (k >= 2) {
                    mpp_active[k] = 84;
                }
                mpp_a1_left = 82;
                TMO_SET(82, 0);
                tmo_local_slot = 1;
                assert(mpp_expect_push(k, create) && mpp_expect_count == 1);
                assert(!mpp_expect_push(k, "StartBoardingOperation") && !mpp_expect_push(k, NULL));
                script_rng_current = &boarding;
                mpp_created_root(root);
                script_rng_current = NULL;
                assert(mpp_owner_of(83) == k && !mpp_expect_count && mpp_expect_claimed == (LONG64)i + 1);
                const LONG64 refused = mpp_active_refused;
                assert(mpp_a1_enter(1) == MPP_FRAME_A1 && TMO_ACTIVE(82, 0));
                TMO_SET(83, 1);
                mpp_a1_leave();
                if (k == 1) {
                    assert(mpp_active[1] == 83 && TMO_ACTIVE(83, 1) && mpp_active_refused == refused);
                } else {
                    assert(mpp_active[1] == 82 && TMO_ACTIVE(82, 0) && mpp_active_refused == refused + 1);
                    mpp_active_enter(k, 0);
                    assert(mpp_active_open == k && TMO_ACTIVE(84, 2));
                    TMO_SET(83, 1);
                    mpp_active_leave(k, 1);
                    assert(mpp_active[k] == 83 && mpp_active[1] == 82 && TMO_ACTIVE(82, 0));
                    mpp_active_enter(k, 1);
                    assert(TMO_ACTIVE(83, 1));
                    mpp_active_leave(k, 0);
                    assert(TMO_ACTIVE(82, 0) && mpp_active[k] == 83);
                }
                mpp_active_enter(j, 0);
                assert(TMO_ACTIVE(84, 2));
                TMO_SET(83, 1);
                mpp_active_leave(j, 1);
                assert(mpp_active[j] == 84 && mpp_active_refused == refused + (k == 1 ? 1 : 2));
                for (unsigned player = 2; player <= PILOT_SLOTS; ++player) {
                    if (player != j && player != k) {
                        assert(!mpp_active[player]);
                    }
                }
            }
            /* The right event consumes the oldest entry, even if its root already has an owner. */
            mpp_count = mpp_once_count = 0;
            tmo_cue(root, vt, 83, NULL);
            tmo_cue(another, vt, 85, NULL);
            const uint64_t t2 = mpp_expect_push(2, create), t8 = mpp_expect_push(8, create);
            assert(t2 && t8 && t2 != t8 && mpp_expect_count == 2);
            mpp_created_root(root);
            assert(!mpp_owner_of(83) && mpp_expect_count == 2);
            script_rng_current = &boarding;
            strcpy(boarding.id.name, "Boarding.OperationCreated.Speak_Helper");
            mpp_created_root(root);
            assert(!mpp_owner_of(83) && mpp_expect_count == 2);
            strcpy(boarding.id.name, "GM_Scan.Start");
            mpp_created_root(root);
            assert(!mpp_owner_of(83) && mpp_expect_count == 2);
            strcpy(boarding.id.name, "Boarding.OperationCreated");
            boarding.id.kind = SCRIPT_RNG_MD + 1;
            mpp_created_root(root);
            assert(!mpp_owner_of(83) && mpp_expect_count == 2);
            boarding.id.kind = SCRIPT_RNG_MD;
            mpp_claim_id(3, 85);
            mpp_created_root(another);
            assert(mpp_owner_of(85) == 3 && mpp_expect_count == 1);
            mpp_created_root(root);
            assert(mpp_owner_of(83) == 8 && !mpp_expect_count);
            const uint64_t first = mpp_expect_push(2, create), second = mpp_expect_push(3, create);
            const LONG64 drops = mpp_expect_dropped;
            mpp_expect_cancel(first);
            assert(mpp_expect_count == 1 && mpp_expect_slots[0] == 3 && mpp_expect_dropped == drops + 1);
            mpp_expect_cancel(first);
            mpp_expect_cancel(0);
            assert(mpp_expect_count == 1 && mpp_expect_dropped == drops + 1);
            mpp_expect_cancel(second);
            assert(!mpp_expect_count);
            mpp_count = 0;
            tmo_cue(root, vt, 83, NULL);
            mpp_created_root(root);
            assert(!mpp_owner_of(83));
            assert(!mpp_expect_push(0, create) && !mpp_expect_push(PILOT_SLOTS + 1, create));
            mpp_armed = 0;
            assert(!mpp_expect_push(2, create));
            mpp_armed = 1;
            for (unsigned i = 0; i < 8; ++i) {
                assert(mpp_expect_push(2, create));
            }
            assert(!mpp_expect_push(2, create) && mpp_expect_dropped == drops + 3);
            static char status[8192];
            assert(mpp_status(status, sizeof(status)) > 0 && strstr(status, " expect=16/5/3/8"));
            mpp_expect_count = 0;
            mpp_expect_seq = 0;
            mpp_expect_pushed = mpp_expect_claimed = mpp_expect_dropped = 0;
            memcpy(mpp_owners, owners_was, sizeof(owners_was));
            mpp_count = count_was;
            mpp_once_count = once_was;
            mpp_mission_owner_test = NULL;
            mpp_local_slot_test = NULL;
            tmo_local_slot = 1;
            ui_thread = ui_was;
            script_rng_current = current_was;
            pstk_scope_slot = scope_was;
            memset(mpp_active, 0, sizeof(mpp_active));
            mpp_a1_known = mpp_a1_left = 0;
            mpp_active_refused = mpp_active_open = 0;
            memcpy(manager + UIMIS_MISSIONS, was, 16);
            TMO_SET(82, 0);
        }
#undef TMO_SET
        /* Not armed: nothing moves. */
        mpp_armed = 0;
        mpp_active[2] = 0x52;
        mpp_active_enter(2, 0);
        assert(!mpp_active_open && TMO_ACTIVE(0x52, 0));
        mpp_active[2] = 0;
#undef TMO_ACTIVE
        memcpy(X4P(UIMIS_MISSION_MANAGER), &kept, 8);
        pnat_base = base;
    }
    /* Offers per slot, and helpers: a root instance made while slot 2's offers are generated, or under a frame of a cue
     * slot 2 owns, is slot 2's from its construction; one made elsewhere, in another scope or off the frame thread is
     * nobody's. The frames' answers keep the depth of owned frames. */
    {
        static _Alignas(16) unsigned char roots[4][0x200], child[0x200];
        const unsigned scope_was = pstk_scope_slot;
        const DWORD thread_was = ui_thread;
        for (unsigned i = 0; i < 4; i++) {
            tmo_cue(roots[i], vt, 0x77700u + i, NULL);
        }
        tmo_cue(child, vt, 0x77710, roots[0]);
        ui_thread = GetCurrentThreadId();
        mpp_armed = 1;
        mpp_count = 0;
        mpp_generating = 0;
        mpp_depth = 0;
        mpp_generations = mpp_generated = mpp_created = 0;
        pstk_scope_slot = 3;
        assert(!mpp_generate(2) && !mpp_generating); /* only inside slot 2's scope */
        pstk_scope_slot = 2;
        assert(!mpp_generate(1) && !mpp_generate(PILOT_SLOTS + 1));
        mpp_created_root(roots[0]);
        assert(!mpp_count && !mpp_created); /* slot 2's scope, but not its own work */
        assert(mpp_generate(2) && mpp_generating == 2 && mpp_generations == 1);
        mpp_created_root(roots[0]);
        assert(mpp_owner_of(0x77700) == 2 && mpp_generated == 1 && mpp_created == 1); /* the generation's */
        mpp_claim_id(3, 0x77702);
        mpp_created_root(roots[2]);
        assert(mpp_owner_of(0x77702) == 3 && mpp_generated == 1); /* owned: kept */
        ui_thread = GetCurrentThreadId() + 1;
        mpp_created_root(roots[1]);
        assert(!mpp_owner_of(0x77701)); /* another thread */
        ui_thread = GetCurrentThreadId();
        assert(mpp_generate(0) && !mpp_generating);
        mpp_created_root(roots[1]);
        assert(!mpp_owner_of(0x77701)); /* the generation is over */
        /* a later frame of the claimed selection: the scope's own work again, by the depth of owned frames */
        unsigned code = mpp_frame_enter(child);
        assert(code == MPP_FRAME_OWNED && mpp_depth == 1);
        mpp_created_root(roots[1]);
        assert(mpp_owner_of(0x77701) == 2 && mpp_generated == 2);
        {
            unsigned inner = mpp_frame_enter(roots[1]);
            assert(inner == MPP_FRAME_OWNED && mpp_depth == 2);
            mpp_frame_leave(inner);
        }
        mpp_frame_leave(code);
        assert(!mpp_depth);
        mpp_frame_leave(MPP_FRAME_OWNED);
        assert(!mpp_depth); /* never below zero */
        mpp_created_root(roots[3]);
        assert(!mpp_owner_of(0x77703));
        /* an instance already linked under an owned tree needs no claim of its own */
        {
            const unsigned count = mpp_count;
            code = mpp_frame_enter(roots[0]);
            mpp_created_root(child);
            assert(mpp_count == count && !mpp_owner_of(0x77710) && mpp_slot_of(child) == 2);
            mpp_frame_leave(code);
        }
        /* Player 1's offers (#57): a frame of the generic missions manager outside every scope and every slot's
         * generation is slot 1's; what it makes is claimed for slot 1. Another script's frame, a frame inside a slot's
         * scope or during slot k's generation is not; the depth never goes below zero. */
        {
            script_rng_frame frame, *const current_was = script_rng_current;
            memset(&frame, 0, sizeof(frame));
            static _Alignas(16) unsigned char made[3][0x200];
            for (unsigned i = 0; i < 3; i++) {
                tmo_cue(made[i], vt, 0x77720u + i, NULL);
            }
            const int notices_was = mpp_notices_on;
            mpp_notices_on = 0;
            snprintf(frame.id.name, sizeof(frame.id.name), "%s",
                     "GenericMissions.Manager.EvaluateSectorMissions");
            script_rng_current = &frame;
            pstk_scope_slot = 0;
            mpp_generating = 0;
            mpp_gen1_frames = mpp_gen1_claims = 0;
            unsigned c = mpp_frame_enter(roots[3]);
            assert(c == (MPP_FRAME_OWNED1 | MPP_FRAME_GEN1) && mpp_gen1_depth == 1 && mpp_depth1 == 1 &&
                   mpp_gen1_frames == 1);
            mpp_created_root(made[0]);
            assert(mpp_owner_of(0x77720) == 1 && mpp_gen1_claims == 1);
            mpp_frame_leave(c);
            assert(!mpp_gen1_depth && !mpp_depth1);
            mpp_created_root(made[1]);
            assert(!mpp_owner_of(0x77721)); /* its frame is over */
            pstk_scope_slot = 2;
            assert(!mpp_frame_enter(roots[3]) && !mpp_gen1_depth); /* slot 2's scope: SlotOffers */
            pstk_scope_slot = 0;
            mpp_generating = 2;
            assert(!mpp_frame_enter(roots[3]) && !mpp_gen1_depth);
            mpp_generating = 0;
            snprintf(frame.id.name, sizeof(frame.id.name), "%s", "GM_Scan.Start");
            assert(!mpp_frame_enter(roots[3]) && mpp_gen1_frames == 1); /* another script */
            mpp_created_root(made[2]);
            assert(!mpp_owner_of(0x77722));
            mpp_frame_leave(MPP_FRAME_GEN1);
            assert(!mpp_gen1_depth);
            {
                char text[1024];
                assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " offers1=1/1"));
            }
            script_rng_current = current_was;
            mpp_notices_on = notices_was;
        }
        /* A start's story: gate.mpp_story(k, path) inside slot k's scope; the next frame of the cue with that path (the script
         * RNG's cue identity of the frame) claims it for slot k, once; another cue's frame, another scope and an owned cue
         * do not answer; the call's end drops an ask nobody answered. */
        {
            script_rng_frame frame, *const current_was = script_rng_current;
            memset(&frame, 0, sizeof(frame));
            const uint64_t key = cue_fnv(CUE_FNV_BASIS, "GS_Terran1.Start", 16);
            assert(!mpp_story(1, "GS_Terran1.Start") && !mpp_story(2, "") && !mpp_story(2, NULL) &&
                   !mpp_story(2, "a b") && !mpp_story(2, "a%20b"));
            pstk_scope_slot = 3;
            assert(!mpp_story(2, "GS_Terran1.Start"));
            pstk_scope_slot = 2;
            assert(mpp_story(0, NULL) == 1); /* nothing asked: nothing lost */
            assert(mpp_story(2, "GS_Terran1.Start") && mpp_story_slot == 2 && mpp_story_key == key &&
                   mpp_story_asked == 1);
            script_rng_current = &frame;
            frame.id.owner = key ^ 1u;
            {
                unsigned c = mpp_frame_enter(roots[3]);
                assert(!c && !mpp_owner_of(0x77703) && mpp_story_slot == 2);
                mpp_frame_leave(c);
            } /* another cue */
            frame.id.owner = key;
            pstk_scope_slot = 3;
            {
                unsigned c = mpp_frame_enter(roots[3]);
                assert(!c && !mpp_owner_of(0x77703) && mpp_story_slot == 2);
                mpp_frame_leave(c);
            } /* another scope */
            pstk_scope_slot = 2;
            script_rng_current = NULL;
            {
                unsigned c = mpp_frame_enter(roots[3]);
                assert(!c && mpp_story_slot == 2);
                mpp_frame_leave(c);
            } /* no frame identity */
            script_rng_current = &frame;
            {
                unsigned c =
                        mpp_frame_enter(roots[3]); /* the cue: claimed, and this very frame is slot 2's */
                assert(c == MPP_FRAME_OWNED && mpp_owner_of(0x77703) == 2 && !mpp_story_slot &&
                       mpp_story_claimed == 1 && mpp_depth == 1);
                mpp_frame_leave(c);
            }
            assert(mpp_story(0, NULL) == 1); /* answered */
            assert(mpp_story(2, "GS_Terran1.Start"));
            {
                unsigned c = mpp_frame_enter(roots[2]);
                assert(mpp_owner_of(0x77702) == 3 && !mpp_story_slot && mpp_story_claimed == 1);
                mpp_frame_leave(c);
            } /* slot 3's stays slot 3's */
            assert(mpp_story(0, NULL) == 0); /* ...and the ask claimed nothing */
            assert(mpp_story(2, "X.Y") && mpp_story(0, NULL) == 0 &&
                   !mpp_story_slot); /* no frame of that cue came */
            assert(mpp_story(0, NULL) == 1);
            script_rng_current = current_was;
            mpp_story_slot = 0;
            mpp_story_key = 0;
            mpp_story_missed = 0;
            mpp_story_asked = mpp_story_claimed = 0;
            for (unsigned i = 0; i < mpp_count; i++) {
                if (mpp_owners[i].cue == 0x77703) {
                    mpp_owners[i] = mpp_owners[--mpp_count];
                    break;
                }
            }
        }
        /* another slot's scope with slot 2's generation left open (a call that failed): nothing */
        mpp_generating = 2;
        pstk_scope_slot = 3;
        mpp_created_root(roots[3]);
        assert(!mpp_owner_of(0x77703));
        pstk_scope_slot = 0;
        mpp_created_root(roots[3]);
        assert(!mpp_owner_of(0x77703));
        mpp_generating = 0;
        ui_thread = thread_was;
        pstk_scope_slot = scope_was;
        mpp_armed = 0;
        mpp_count = 0;
        mpp_generations = mpp_generated = mpp_created = 0;
        mpp_frames = mpp_inside = mpp_conflicts = 0;
    }
    /* A full table drops the claims of cues that are gone (with the engine's map at hand) and takes the new one. */
    {
        static _Alignas(16) unsigned char live[0x200];
        const uirep_fns fns_was = uirep_fn;
        unsigned char *const base = pnat_base;
        uint64_t kept = 0;
        tmo_cue(live, vt, 0x88801, NULL);
        test_mpp_live = live;
        test_mpp_live_id = 0x88801;
        uirep_fn.find = test_mpp_find;
        pnat_base = image;
        memcpy(&kept, X4P(UIREP_MAP), 8);
        {
            void *token = &test_mpp_live;
            memcpy(X4P(UIREP_MAP), &token, 8);
        }
        mpp_armed = 1;
        mpp_count = 0;
        mpp_full = mpp_pruned = 0;
        assert(mpp_claim_id(2, 0x88801));
        for (unsigned i = mpp_count; i < MPP_OWNERS; i++) {
            assert(mpp_claim_id(3, 0x990000 + i));
        }
        /* the gone ones left each time the 512th place was full, the one that lives stayed */
        assert(mpp_claim_id(4, 0x88802) && mpp_count <= MPP_OWNERS_SWEEP && mpp_pruned >= MPP_OWNERS_SWEEP &&
               mpp_pruned % (MPP_OWNERS_SWEEP - 1) == 0 && mpp_count + mpp_pruned == MPP_OWNERS + 1);
        assert(!mpp_full && mpp_owner_of(0x88801) == 2 && mpp_owner_of(0x88802) == 4);
        memcpy(X4P(UIREP_MAP), &kept, 8);
        pnat_base = base;
        uirep_fn = fns_was;
        mpp_armed = 0;
        mpp_count = 0;
        mpp_claims = mpp_pruned = 0;
    }
    /* What a client's guidance may leave as its slot's active mission, on X4's cues (the stand-ins of the UI missions test:
     * IDs 0x9001..0x9003 are cues of the named modules, 0x9100 no cue): none; a Guidance mission nobody owns (the client's
     * own course); a mission the slot owns. Not a mission nobody owns of another script (player 1's start story), not
     * another slot's, not an ID that is no cue or unknown. */
    {
        const uirep_fns fns_was = uirep_fn;
        unsigned char *const base = pnat_base;
        uint64_t kept = 0;
        unsigned char *const token_was = test_uimis_map_token;
        static unsigned char token[16];
        test_uimis_make_cue(0, "Guidance");
        test_uimis_make_cue(1, "GS_Terran1");
        test_uimis_make_cue(2, "Guidance");
        for (unsigned i = 0; i < 3; i++) {
            const uint64_t id = 0x9001u + i;
            memcpy(test_uimis_cues[i] + MPP_CUE_ID, &id, 8);
        }
        test_uimis_map_token = token;
        uirep_fn.find = test_uimis_find;
        pnat_base = image;
        memcpy(&kept, X4P(UIREP_MAP), 8);
        {
            void *map = token;
            memcpy(X4P(UIREP_MAP), &map, 8);
        }
        mpp_armed = 1;
        mpp_count = 0;
        assert(!mpp_first_count && !mpp_active_own_test);
        assert(mpp_active_own(2, 0) && mpp_active_own(2, 0x9001) && !mpp_active_own(2, 0x9002) &&
               !mpp_active_own(2, 0x9100) && !mpp_active_own(2, 0x5555));
        assert(mpp_claim_id(2, 0x9002) && mpp_claim_id(3, 0x9003));
        assert(mpp_active_own(2, 0x9002) && !mpp_active_own(3, 0x9002) && !mpp_active_own(2, 0x9003) &&
               mpp_active_own(3, 0x9003));
        memcpy(X4P(UIREP_MAP), &kept, 8);
        pnat_base = base;
        uirep_fn = fns_was;
        test_uimis_map_token = token_was;
        mpp_armed = 0;
        mpp_count = 0;
        mpp_claims = 0;
    }
    /* The join state: the table and the active missions as one line, a joiner's restore in the same order (the same hash
     * and owners); refusals. */
    {
        static char line[MPP_OWNERS * 24 + 256];
        mpp_armed = 1;
        mpp_count = 0;
        assert(mpp_state(line, sizeof(line)) == 4 && !strcmp(line, "v2||"));
        mpp_claim_id(2, 0x1615a0);
        mpp_claim_id(1, 0x1615b7);
        mpp_claim_id(8, 0xffffffffffffffffULL);
        mpp_active[3] = 0x1615b7;
        mpp_active[8] = 0x77;
        const uint64_t h = mpp_owners_hash();
        assert(mpp_state(line, sizeof(line)) > 0 &&
               !strcmp(line, "v2|2:1615a0,1:1615b7,8:ffffffffffffffff|3:1615b7,8:77"));
        {
            char small[10];
            assert(!mpp_state(small, sizeof(small)));
        }
        assert(!mpp_restore(line, strlen(line))); /* a table already there */
        mpp_count = 0;
        assert(!mpp_restore(line, strlen(line))); /* active missions already there */
        memset(mpp_active, 0, sizeof(mpp_active));
        assert(mpp_restore(line, strlen(line)) && mpp_count == 3 && mpp_active[3] == 0x1615b7 &&
               mpp_active[8] == 0x77 && mpp_owners_hash() == h && mpp_slot_of(sub) == 2);
        static const char *const bad[] = {
                "v1|2:1",      "v2|2:1",   "v2|0:5|",     "v2|9:5|",     "v2|2:0|",
                "v2|2:|",      "v2|2:5,|", "v2|2:5,2:5|", "v2|2:5;3:6|", "v2|2:12345678901234567|",
                "v2|:5|",      "v2|2:5x|", "v2",          "v2|",         "v2||1:5",
                "v2||2:5,2:6", "v2||2:5,", "v2||2:5|"};
        for (unsigned i = 0; i < sizeof(bad) / sizeof(*bad); i++) {
            mpp_count = 0;
            memset(mpp_active, 0, sizeof(mpp_active));
            assert(!mpp_restore(bad[i], strlen(bad[i])) && !mpp_count && !mpp_active[2]);
        }
        mpp_count = 0;
        assert(mpp_restore("v2||", 4) && !mpp_count);
        assert(mpp_restore("v2||2:5", 7) && mpp_active[2] == 5);
        memset(mpp_active, 0, sizeof(mpp_active));
        /* A joiner's admission restores the package's line natively (before step T+1's claims); the probe's restore of the same
         * text afterwards answers 1 once, whatever T+1 claimed (the headless server proof p2, 6 Dec). */
        {
            char *lua_was = join_rx.t.lua;
            const size_t len_was = join_rx.t.lua_len;
            const uint64_t r0 = join_mpp_restored;
            static char lua[128];
            snprintf(lua, sizeof(lua), "chat=x\nmissions_per_player=v2|2:1615a0|3:77\ntraffic=v1|-\n");
            mpp_count = 0;
            join_rx.t.lua = lua;
            join_rx.t.lua_len = strlen(lua);
            join_admit_mpp();
            assert(join_mpp_restored == r0 + 1 && mpp_count == 1 && mpp_active[3] == 0x77);
            mpp_claim_id(2, 0x1615c0); /* a claim of step T+1 */
            assert(mpp_restore("v2|2:1615a0|3:77", 16) && mpp_count == 2 &&
                   !mpp_restore("v2|2:1615a0|3:77", 16));
            join_rx.t.lua = lua_was;
            join_rx.t.lua_len = len_was;
            mpp_count = 0;
            memset(mpp_active, 0, sizeof(mpp_active));
        }
        mpp_armed = 0;
        assert(!mpp_restore("v2||", 4));
    }
    /* a plot the others run as copies is player 1's own: its cues (a static cue, an instance through its static cue) are
     * named by their script; other scripts and an unreadable cue are not */
    {
        static unsigned char script[0x80], other[0x80], cue[0x200], instance[0x200], foreign[0x200];
        const char *name = "Plot_Script", *other_name = "Another";
        uint64_t size = strlen(name), capacity = 15;
        uintptr_t at;
        memcpy(script + CUE_PATH_SCRIPT_NAME, name, size);
        memcpy(script + CUE_PATH_SCRIPT_NAME + 0x10, &size, 8);
        memcpy(script + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
        size = strlen(other_name);
        memcpy(other + CUE_PATH_SCRIPT_NAME, other_name, size);
        memcpy(other + CUE_PATH_SCRIPT_NAME + 0x10, &size, 8);
        memcpy(other + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
        at = (uintptr_t)cue;
        memcpy(cue + CUE_PATH_DEF, &at, 8);
        memcpy(instance + CUE_PATH_DEF, &at, 8);
        at = (uintptr_t)script;
        memcpy(cue + CUE_PATH_SCRIPT, &at, 8);
        at = (uintptr_t)foreign;
        memcpy(foreign + CUE_PATH_DEF, &at, 8);
        at = (uintptr_t)other;
        memcpy(foreign + CUE_PATH_SCRIPT, &at, 8);
        const uintptr_t cue_vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
        const unsigned owners = mpp_count;
        memcpy(cue, &cue_vt, 8);
        memcpy(instance, &cue_vt, 8);
        memcpy(foreign, &cue_vt, 8);
        mpp_count = 0;
        mpp_first_count = 0;
        mpp_first_kept = 0;
        memset(mpp_first_scripts, 0, sizeof(mpp_first_scripts));
        memset(mpp_first_not, 0, sizeof(mpp_first_not));
        assert(!mpp_script_is_first(cue) && !mpp_slot_of(cue)); /* nothing named: nothing kept, nobody's */
        assert(!mpp_first_add("") && !mpp_first_add(NULL) && mpp_first_add("Plot_Script") &&
               mpp_first_add("Plot_Script") && mpp_first_count == 1);
        assert(mpp_script_is_first(cue) && mpp_script_is_first(instance) && !mpp_script_is_first(foreign) &&
               !mpp_script_is_first(NULL) && mpp_first_kept == 2);
        /* ...and its cues are slot 1's: frames, mission lists and listeners ask mpp_slot_of; another script's stay nobody's.
         * The script object is remembered, the other one too (asked again, the same answers) */
        assert(mpp_slot_of(cue) == 1 && mpp_slot_of(instance) == 1 && !mpp_slot_of(foreign) &&
               mpp_first_scripts[0] == (uintptr_t)script);
        assert(mpp_slot_of(cue) == 1 && !mpp_slot_of(foreign) && !mpp_script_is_first(foreign));
        /* a script named after it was seen is asked again */
        assert(mpp_first_add("Another") && mpp_slot_of(foreign) == 1);
        /* a script named for another slot (a continued session's plot copy): its cues are that slot's, one slot per name */
        mpp_first_count = 0;
        mpp_first_kept = 0;
        memset(mpp_first_scripts, 0, sizeof(mpp_first_scripts));
        memset(mpp_first_not, 0, sizeof(mpp_first_not));
        assert(mpp_first_add_slot("Plot_Script", 2) && mpp_first_add_slot("Plot_Script", 2) &&
               !mpp_first_add_slot("Plot_Script", 1) && !mpp_first_add_slot("X", 0) &&
               !mpp_first_add_slot("X", PILOT_SLOTS + 1) && mpp_first_count == 1);
        assert(mpp_script_is_first(cue) == 2 && mpp_slot_of(cue) == 2 && mpp_slot_of(instance) == 2 &&
               !mpp_slot_of(foreign));
        assert(mpp_slot_of(cue) == 2 && mpp_first_scripts[0] == (uintptr_t)script &&
               mpp_first_script_slot[0] == 2); /* remembered with its slot */
        /* ...without the tree flag its frames open no place tree */
        {
            const DWORD thread_was = ui_thread;
            script_rng_frame *const current_was = script_rng_current;
            unsigned char *const player_was = pslots[2].player;
            ui_thread = GetCurrentThreadId() + 1;
            script_rng_current = NULL;
            pslots[2].player = NULL;
            pstk_scope_slot = 0;
            mpp_tree_slot = mpp_tree_roots = 0;
            mpp_armed = 1;
            mpp_first_tree_frames = 0;
            unsigned c = mpp_frame_enter(cue);
            assert(!(c & MPP_FRAME_TREE) && !mpp_tree_slot);
            mpp_frame_leave(c);
            /* A slot's approach relay (gate.mpp_first(name, k, 1)): every frame of it opens a place tree of its slot, so a static
             * cue nobody owns that fires inside it (a DLC prelude's gate scene, signalled from the relay) is that slot's until
             * it waits again; one flag per name. */
            mpp_first_count = 0;
            mpp_first_trees = 0;
            memset(mpp_first_scripts, 0, sizeof(mpp_first_scripts));
            memset(mpp_first_not, 0, sizeof(mpp_first_not));
            assert(mpp_first_add_slot_tree("Plot_Script", 2, 1) &&
                   mpp_first_add_slot_tree("Plot_Script", 2, 1) && !mpp_first_add_slot("Plot_Script", 2) &&
                   mpp_first_trees == 1);
            {
                int tree = 0;
                assert(mpp_script_first(cue, &tree) == 2 && tree == 1);
                tree = 0;
                assert(mpp_script_first(instance, &tree) == 2 && tree == 1); /* remembered */
                assert(mpp_first_script_tree[0] == 1 && !mpp_script_first(foreign, &tree) && !tree);
            }
            const uint64_t fid = 0x6660001;
            memcpy(foreign + MPP_CUE_ID, &fid, 8);
            uint32_t state = MPP_STATE_WAITING;
            memcpy(foreign + MPP_CUE_STATE, &state, 4);
            const LONG64 claims_was = mpp_tree_claims;
            c = mpp_frame_enter(
                    cue); /* no player for slot 2 here: refused its scope, the tree is open all the same */
            assert((c & MPP_FRAME_TREE) && mpp_tree_slot == 2 && mpp_first_tree_frames == 1);
            {
                const unsigned inner = mpp_frame_enter(foreign);
                assert(inner & MPP_FRAME_WATCH); /* nobody's static cue, waiting */
                state = MPP_STATE_ACTIVE;
                memcpy(foreign + MPP_CUE_STATE, &state, 4);
                mpp_frame_leave(inner);
            }
            assert(mpp_owner_of(fid) == 2 && mpp_tree_claims == claims_was + 1 &&
                   mpp_slot_of(foreign) == 2); /* fired: slot 2's */
            mpp_frame_leave(c);
            assert(!mpp_tree_slot && !mpp_tree_roots && !mpp_tree_first);
            /* the approach tree's claim shows its script to slot 2: a frame nobody owns of that script, outside every scope,
             * presents for slot 2 (a prelude's cutscene signalled later by the claimed step); inside a scope it does not */
            {
                static unsigned char sibling[0x200];
                uintptr_t def = (uintptr_t)sibling, scr = (uintptr_t)other;
                const uint64_t sid = 0x6660002;
                memcpy(sibling, &cue_vt, 8);
                memcpy(sibling + CUE_PATH_DEF, &def, 8);
                memcpy(sibling + CUE_PATH_SCRIPT, &scr, 8);
                memcpy(sibling + MPP_CUE_ID, &sid, 8);
                assert(mpp_shown_count == 1 && mpp_shown[0].slot == 2 && mpp_shown[0].id == fid &&
                       !mpp_slot_of(sibling));
                unsigned s1 = mpp_frame_enter(sibling);
                assert((s1 & MPP_FRAME_SHOWN) && mpp_show_slot() == 2 && mpp_shown_depth == 1 &&
                       mpp_shown_frames == 1);
                mpp_frame_leave(s1);
                assert(!mpp_shown_depth && !mpp_shown_slot && !mpp_show_slot());
                pstk_scope_slot = 3;
                s1 = mpp_frame_enter(sibling);
                assert(!(s1 & MPP_FRAME_SHOWN));
                mpp_frame_leave(s1);
                pstk_scope_slot = 0;
#ifdef X4MP_RUST_MISSION_OWNERS
                /* The scene's talk is X4's: a library's cue below the step (another script), and the root instance of a
                 * third script that cue makes, whose lines come in later frames. All of it shows for slot 2. */
                {
                    static unsigned char library[0x200], talk[0x200], line[0x200], stranger[0x200];
                    unsigned char *const all[4] = {library, talk, line, stranger};
                    tmo_cue(library, cue_vt, 0x66600003, sibling);
                    tmo_cue(talk, cue_vt, 0x66600004, NULL);
                    tmo_cue(line, cue_vt, 0x66600005, talk);
                    tmo_cue(stranger, cue_vt, 0x66600006, NULL);
                    for (int i = 0; i < 4; ++i) {
                        const uintptr_t own = (uintptr_t)all[i], third = (uintptr_t)script;
                        memcpy(all[i] + CUE_PATH_DEF, &own, 8);
                        memcpy(all[i] + CUE_PATH_SCRIPT, &third, 8);
                    }
                    /* the test's named script is slot 2's by name: not asked here, only the walk up is */
                    const unsigned firsts = mpp_first_count;
                    mpp_first_count = 0;
                    s1 = mpp_frame_enter(line);
                    assert(!(s1 & MPP_FRAME_SHOWN)); /* the talk is not made yet */
                    mpp_frame_leave(s1);
                    const DWORD elsewhere = ui_thread;
                    ui_thread = GetCurrentThreadId();
                    mpp_created_root(stranger); /* made outside every shown frame */
                    ui_thread = elsewhere;
                    s1 = mpp_frame_enter(library);
                    assert((s1 & MPP_FRAME_SHOWN) && mpp_show_slot() == 2);
                    ui_thread = GetCurrentThreadId();
                    mpp_created_root(talk);
                    ui_thread = elsewhere;
                    mpp_frame_leave(s1);
                    assert(!mpp_show_slot() && !mpp_slot_of(talk) && !mpp_owner_of(0x66600004)); /* no claim */
                    s1 = mpp_frame_enter(line);
                    assert((s1 & MPP_FRAME_SHOWN) && mpp_show_slot() == 2 && !pstk_scope_slot);
                    mpp_frame_leave(s1);
                    s1 = mpp_frame_enter(stranger);
                    assert(!(s1 & MPP_FRAME_SHOWN) && !mpp_show_slot());
                    mpp_frame_leave(s1);
                    pstk_scope_slot = 3;
                    s1 = mpp_frame_enter(line);
                    assert(!(s1 & MPP_FRAME_SHOWN)); /* never inside another player's scope */
                    mpp_frame_leave(s1);
                    pstk_scope_slot = 0;
                    char text[2048];
                    assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " shown_talk=1/2"));
                    mpp_shown_frames = 1; /* as before this part */
                    mpp_first_count = firsts;
                }
#endif
                memset(sibling, 0, sizeof(sibling));
            }
            /* waits again: nobody's (mpp_once_check at its next frame), its script is shown to nobody */
            state = MPP_STATE_WAITING;
            memcpy(foreign + MPP_CUE_STATE, &state, 4);
            c = mpp_frame_enter(foreign);
            assert(!(c & MPP_FRAME_SHOWN));
            mpp_frame_leave(c);
            assert(!mpp_owner_of(fid) && !mpp_shown_count);
            /* our step in a stock story nobody owns (MPP_STORY_STEP), fired by slot 2's relay: the whole story is slot 2's
             * for good, its other chapters too; a claim "once" of a single step below it goes, one outside it stays */
            {
                static unsigned char
                        story[4][0x200]; /* the first cue, our step, a chapter, a cue of another script */
                const uint64_t ids[4] = {0x6670001, 0x6670002, 0x6670003, 0x6670004};
                const char *const step = MPP_STORY_STEP;
                const LONG64 stories = mpp_story_claimed, trees = mpp_tree_claims,
                             frames_was = mpp_first_tree_frames;
                uint64_t n = strlen(step), room = 15;
                assert(n <= room);
                for (unsigned i = 0; i < 4; i++) {
                    uintptr_t def = (uintptr_t)story[i], scr = (uintptr_t)other,
                              up = i == 1 || i == 2 ? (uintptr_t)story[0] : 0;
                    memcpy(story[i], &cue_vt, 8);
                    memcpy(story[i] + CUE_PATH_DEF, &def, 8);
                    memcpy(story[i] + CUE_PATH_SCRIPT, &scr, 8);
                    memcpy(story[i] + MPP_CUE_ID, &ids[i], 8);
                    memcpy(story[i] + MPP_CUE_PARENT, &up, 8);
                    memcpy(story[i] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_WAITING}, 4);
                }
                memcpy(story[1] + CUE_PATH_NAME, step, n);
                memcpy(story[1] + CUE_PATH_NAME + 16, &n, 8);
                memcpy(story[1] + CUE_PATH_NAME + 0x18, &room, 8);
                tmo_story = story;
                mpp_claim_cue = tmo_story_cue;
                mpp_count = mpp_once_count = 0;
                assert(mpp_claim_id(3 | MPP_SLOT_ONCE, ids[2]) && mpp_claim_id(4 | MPP_SLOT_ONCE, ids[3]) &&
                       mpp_once_count == 2 && mpp_slot_of(story[2]) == 3 && !mpp_slot_of(story[0]));
                c = mpp_frame_enter(cue);
                assert(mpp_tree_slot == 2);
                {
                    const unsigned inner = mpp_frame_enter(story[1]);
                    assert(inner & MPP_FRAME_WATCH);
                    memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_COMPLETE}, 4);
                    mpp_frame_leave(inner);
                }
                mpp_frame_leave(c);
                assert(mpp_owner_of(ids[0]) == 2 && !mpp_owner_of(ids[1]) && !mpp_owner_of(ids[2]) &&
                       mpp_owner_of(ids[3]) == 4 && mpp_count == 2 && mpp_once_count == 1);
                assert(mpp_slot_of(story[0]) == 2 && mpp_slot_of(story[1]) == 2 &&
                       mpp_slot_of(story[2]) == 2 && mpp_slot_of(story[3]) == 4);
                assert(mpp_story_claimed == stories + 1 && mpp_tree_claims == trees && !mpp_shown_count);
                /* the step waits again: the story stays slot 2's */
                memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_WAITING}, 4);
                mpp_once_check(story[1]);
                assert(mpp_slot_of(story[1]) == 2 && mpp_count == 2);
                /* a step that did not fire gives nothing */
                mpp_count = mpp_once_count = 0;
                c = mpp_frame_enter(cue);
                mpp_frame_leave(mpp_frame_enter(story[1]));
                mpp_frame_leave(c);
                assert(!mpp_count && mpp_story_claimed == stories + 1);
                /* a talk: slot 2's own scope, no tree open. Our step fired there: the whole story is slot
                 * 2's at once, before the talk's next line; another waiting cue of the story fired there
                 * is nobody's as before */
                pstk_scope_slot = 2;
                for (unsigned i = 2; i >= 1; i--) {
                    const unsigned said = mpp_frame_enter(story[i]);
                    assert(!mpp_tree_slot && (said & MPP_FRAME_WATCH ? 1u : 2u) == i);
                    memcpy(story[i] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_COMPLETE}, 4);
                    mpp_frame_leave(said);
                    assert(mpp_tree_top == 0 && mpp_owner_of(ids[0]) == (i == 1 ? 2u : 0u));
                }
                assert(mpp_story_claimed == stories + 2 && mpp_tree_claims == trees && mpp_count == 1 &&
                       mpp_slot_of(story[2]) == 2 && !mpp_shown_count);
                /* the same outside every scope: nobody's */
                pstk_scope_slot = 0;
                mpp_count = mpp_once_count = 0;
                memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_WAITING}, 4);
                c = mpp_frame_enter(story[1]);
                assert(!(c & MPP_FRAME_WATCH));
                memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_COMPLETE}, 4);
                mpp_frame_leave(c);
                assert(!mpp_count && mpp_story_claimed == stories + 2);
                /* what the talk took is put back for the step that passes a story on */
                mpp_story_claimed = stories + 1;
                for (unsigned i = 1; i <= 2; ++i) {
                    memcpy(story[i] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_WAITING}, 4);
                }
                /* a story player 1 holds (its first cue, and a chapter by a claim of its own): this step
                 * does not take it... */
                const LONG64 passes = mpp_story_passed;
                assert(mpp_claim_id(1, ids[0]) && mpp_claim_id(1, ids[2]) &&
                       mpp_claim_id(4 | MPP_SLOT_ONCE, ids[3]));
                c = mpp_frame_enter(cue);
                {
                    const unsigned inner = mpp_frame_enter(story[1]);
                    assert((inner & MPP_FRAME_OWNED1) && !(inner & MPP_FRAME_WATCH));
                    memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_COMPLETE}, 4);
                    mpp_frame_leave(inner);
                }
                mpp_frame_leave(c);
                assert(mpp_slot_of(story[0]) == 1 && mpp_slot_of(story[2]) == 1 && mpp_count == 3 &&
                       mpp_story_claimed == stories + 1 && mpp_story_passed == passes);
                /* ...the step that passes a held story on does, in a slot's approach tree: whole, its
                 * chapters too */
                const char *const pass = MPP_STORY_PASS;
                n = strlen(pass);
                assert(n <= room);
                memset(story[1] + CUE_PATH_NAME, 0, 16);
                memcpy(story[1] + CUE_PATH_NAME, pass, n);
                memcpy(story[1] + CUE_PATH_NAME + 16, &n, 8);
                memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_WAITING}, 4);
                /* outside a tree, and in a tree that is no slot's own relay: refused */
                assert(!(mpp_frame_enter(story[1]) & MPP_FRAME_WATCH) && mpp_depth1 == 1);
                mpp_frame_leave(MPP_FRAME_OWNED1);
                c = mpp_frame_enter(cue);
                mpp_tree_first = 0;
                {
                    const unsigned inner = mpp_frame_enter(story[1]);
                    assert(!(inner & MPP_FRAME_WATCH));
                    mpp_frame_leave(inner);
                }
                mpp_tree_first = 1;
                {
                    const unsigned inner = mpp_frame_enter(story[1]);
                    assert((inner & MPP_FRAME_WATCH) &&
                           (inner & MPP_FRAME_OWNED1)); /* still player 1's frame */
                    memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_COMPLETE}, 4);
                    mpp_frame_leave(inner);
                }
                mpp_frame_leave(c);
                assert(mpp_slot_of(story[0]) == 2 && mpp_slot_of(story[1]) == 2 &&
                       mpp_slot_of(story[2]) == 2 && mpp_slot_of(story[3]) == 4 && mpp_count == 2 &&
                       mpp_once_count == 1);
                assert(mpp_story_passed == passes + 1 && mpp_story_claimed == stories + 1 &&
                       mpp_tree_claims == trees && !mpp_depth1 && !mpp_tree_slot);
                /* another player's own claim inside it stays that player's; a step that did not fire
                 * passes nothing */
                mpp_count = mpp_once_count = 0;
                memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_WAITING}, 4);
                assert(mpp_claim_id(1, ids[0]) && mpp_claim_id(4, ids[2]));
                c = mpp_frame_enter(cue);
                mpp_frame_leave(mpp_frame_enter(story[1]));
                assert(mpp_slot_of(story[0]) == 1 && mpp_story_passed == passes + 1);
                {
                    const unsigned inner = mpp_frame_enter(story[1]);
                    memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_ACTIVE}, 4);
                    mpp_frame_leave(inner);
                }
                mpp_frame_leave(c);
                assert(mpp_slot_of(story[0]) == 2 && mpp_slot_of(story[2]) == 4 && mpp_count == 2 &&
                       mpp_story_passed == passes + 2);
                /* fired by a player's own work (a talk's scope, no relay): it gives nothing, held or not */
                for (unsigned held = 0; held < 2; ++held) {
                    mpp_count = mpp_once_count = 0;
                    assert(!held || mpp_claim_id(1, ids[0]));
                    memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_WAITING}, 4);
                    pstk_scope_slot = 3;
                    const unsigned inner = mpp_frame_enter(story[1]);
                    assert(!(inner & MPP_FRAME_WATCH));
                    memcpy(story[1] + MPP_CUE_STATE, &(uint32_t){MPP_STATE_COMPLETE}, 4);
                    mpp_frame_leave(inner);
                    pstk_scope_slot = 0;
                    assert(mpp_count == held && mpp_slot_of(story[0]) == held &&
                           mpp_story_passed == passes + 2 && mpp_story_claimed == stories + 1);
                }
                mpp_count = mpp_once_count = 0;
                mpp_story_passed = passes;
                mpp_story_claimed = stories;
                mpp_first_tree_frames = frames_was;
                mpp_claim_cue = NULL;
                tmo_story = NULL;
            }
            /* inside a slot's scope, or inside a tree already open: no tree of its own */
            pstk_scope_slot = 3;
            c = mpp_frame_enter(cue);
            assert(!(c & MPP_FRAME_TREE));
            mpp_frame_leave(c);
            pstk_scope_slot = 0;
            mpp_tree_slot = 3;
            mpp_tree_roots = 1;
            c = mpp_frame_enter(cue);
            assert(!(c & MPP_FRAME_TREE) && mpp_tree_roots == 1);
            mpp_frame_leave(c);
            mpp_tree_slot = mpp_tree_roots = 0;
            {
                char text[2048];
                assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " treescripts=1/1") &&
                       strstr(text, " shownscripts=0/1"));
            }
            mpp_shown_frames = 0;
            /* slot 1's relay (gate.mpp_first('X4LAN_ApproachP1', 1, 1)): a scene player 1 starts is its own, its frame opens
             * slot 1's tree as player k's opens slot k's */
            mpp_first_count = 0;
            mpp_first_trees = 0;
            memset(mpp_first_scripts, 0, sizeof(mpp_first_scripts));
            memset(mpp_first_not, 0, sizeof(mpp_first_not));
            assert(mpp_first_add_slot_tree("Plot_Script", 1, 1) && mpp_first_trees == 1);
            c = mpp_frame_enter(cue);
            assert((c & MPP_FRAME_TREE) && (c & MPP_FRAME_OWNED1) && mpp_tree_slot == 1 &&
                   mpp_tree_first == 1);
            mpp_frame_leave(c);
            assert(!mpp_tree_slot && !mpp_tree_roots && !mpp_tree_first);
            memset(foreign + MPP_CUE_ID, 0, 8);
            memset(foreign + MPP_CUE_STATE, 0, 4);
            mpp_count = 0;
            mpp_first_trees = 0;
            mpp_first_tree_frames = 0;
            ui_thread = thread_was;
            script_rng_current = current_was;
            pslots[2].player = player_was;
        }
        mpp_first_count = 1;
        memset(mpp_first_scripts, 0, sizeof(mpp_first_scripts));
        memset(mpp_first_not, 0, sizeof(mpp_first_not));
        mpp_count = owners;
        for (unsigned i = 0; i < MPP_FIRST - 1; i++) {
            char more[16];
            snprintf(more, sizeof(more), "S%u", i);
            assert(mpp_first_add(more));
        }
        assert(!mpp_first_add("One_Too_Many") && mpp_first_count == MPP_FIRST);
        mpp_first_count = 0;
        mpp_first_kept = 0;
        memset(mpp_first_scripts, 0, sizeof(mpp_first_scripts));
        memset(mpp_first_not, 0, sizeof(mpp_first_not));
    }
    /* A player's own notices: an event frame (SR_CUE) of a cue nobody owns in a notice script, whose event.object is a
     * player's ship or that player, is that player's frame; another script, another kind of frame, another object, an
     * owned cue and the rule switched off are as before. The root instances such a frame makes are its slot's, slot 1's
     * too; player 1's object inside the forward of slot k's event stands for slot k. */
    {
        static _Alignas(16) unsigned char notes[0x80], others[0x80], cue[0x200], foreign[0x200], made[0x200],
                made1[0x200], ship1[0x40], ship2[0x40], p1[0x40], p2[0x40];
        static pilot_slot slots_was[PILOT_SLOTS];
        memcpy(slots_was, pilot_slots, sizeof(pilot_slots));
        unsigned char *const ship_was = pslots[2].ship, *const p1_was = pslot_p1;
        const DWORD thread_was = ui_thread;
        script_rng_frame frame, *const current_was = script_rng_current;
        memset(&frame, 0, sizeof(frame));
        const uintptr_t cue_vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
        uint64_t size, capacity = 15, v;
        uintptr_t at;
        uint32_t kind;
        size = strlen("Notifications");
        memcpy(notes + CUE_PATH_SCRIPT_NAME, "Notifications", size);
        memcpy(notes + CUE_PATH_SCRIPT_NAME + 0x10, &size, 8);
        memcpy(notes + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
        size = strlen("Notifications2");
        memcpy(others + CUE_PATH_SCRIPT_NAME, "Notifications2", size);
        memcpy(others + CUE_PATH_SCRIPT_NAME + 0x10, &size, 8);
        memcpy(others + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
        tmo_cue(cue, cue_vt, 0x5550001, NULL);
        at = (uintptr_t)cue;
        memcpy(cue + CUE_PATH_DEF, &at, 8);
        at = (uintptr_t)notes;
        memcpy(cue + CUE_PATH_SCRIPT, &at, 8);
        tmo_cue(foreign, cue_vt, 0x5550002, NULL);
        at = (uintptr_t)foreign;
        memcpy(foreign + CUE_PATH_DEF, &at, 8);
        at = (uintptr_t)others;
        memcpy(foreign + CUE_PATH_SCRIPT, &at, 8);
        tmo_cue(made, cue_vt, 0x5550003, NULL);
        tmo_cue(made1, cue_vt, 0x5550004, NULL);
        v = 0x7001;
        memcpy(ship1 + 8, &v, 8);
        v = 0x7002;
        memcpy(ship2 + 8, &v, 8);
        v = 0x7011;
        memcpy(p1 + 8, &v, 8);
        v = 0x7012;
        memcpy(p2 + 8, &v, 8);
        memset(pilot_slots, 0, sizeof(pilot_slots));
        pilot_slots[0].resolved = 1;
        pilot_slots[0].runtime = 0x7001;
        pslots[2].ship = ship2;
        pslots[2].player = p2;
        pslot_p1 = p1;
        /* the event: docked, its object player 1's ship */
#define TMO_EVENT(c, id)                                                                  \
    (kind = MPP_VALUE_COMPONENT, memcpy((c) + MPP_EVENT_OBJECT_KIND, &kind, 4), v = (id), \
     memcpy((c) + MPP_EVENT_OBJECT, &v, 8))
        TMO_EVENT(cue, 0x7001);
        TMO_EVENT(foreign, 0x7001);
        assert(mpp_slot_by_id(0x7001) == 1 && mpp_slot_by_id(0x7011) == 1 && mpp_slot_by_id(0x7002) == 2 &&
               mpp_slot_by_id(0x7012) == 2 && !mpp_slot_by_id(0x7003) && !mpp_slot_by_id(0));
        ui_thread = GetCurrentThreadId();
        script_rng_current = &frame;
        frame.source = SR_CUE;
        mpp_armed = 1;
        mpp_count = 0;
        mpp_depth = mpp_depth1 = 0;
        pstk_scope_slot = 0;
        mpp_notices_on = 0;
        mpp_notice_open = mpp_notice_depth = 0;
        mpp_notice_frames = mpp_notice_claims = mpp_notice_forwarded = 0;
        memset(mpp_notice_scripts, 0, sizeof(mpp_notice_scripts));
        memset(mpp_notice_not, 0, sizeof(mpp_notice_not));
        assert(!mpp_frame_enter(cue) && !mpp_notice_frames); /* switched off: nobody's */
        mpp_notices_on = 1;
        assert(mpp_notice_script(cue) && !mpp_notice_script(foreign) &&
               mpp_notice_scripts[0] == (uintptr_t)notes);
        /* md/modes.xml's cues are notices too: player 1's mode (its event object player.entity, player 1) is slot 1's frame,
         * so its cockpit tint and mode sounds show on client 1 only (0.23.0 report, 1 Dec) */
        {
            static _Alignas(16) unsigned char modes[0x80], mcue[0x200];
            size = strlen("Modes");
            memcpy(modes + CUE_PATH_SCRIPT_NAME, "Modes", size);
            memcpy(modes + CUE_PATH_SCRIPT_NAME + 0x10, &size, 8);
            memcpy(modes + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
            tmo_cue(mcue, cue_vt, 0x5550009, NULL);
            at = (uintptr_t)mcue;
            memcpy(mcue + CUE_PATH_DEF, &at, 8);
            at = (uintptr_t)modes;
            memcpy(mcue + CUE_PATH_SCRIPT, &at, 8);
            TMO_EVENT(mcue, 0x7011);
            assert(mpp_notice_script(mcue) && mpp_notice_scripts[2] == (uintptr_t)modes);
            const unsigned c = mpp_frame_enter(mcue);
            assert(c == (MPP_FRAME_OWNED1 | MPP_FRAME_NOTICE) && mpp_show_slot() == 1 && !pstk_scope_slot);
            mpp_frame_leave(c);
            assert(!mpp_depth1 && !mpp_show_slot());
            mpp_notice_frames = 0;
        }
        assert(!mpp_frame_enter(foreign) && !mpp_notice_frames); /* another script */
        frame.source = SR_TIMED;
        assert(!mpp_frame_enter(cue));
        frame.source = SR_CUE; /* not an event frame */
        script_rng_current = NULL;
        assert(!mpp_frame_enter(cue));
        script_rng_current = &frame;
        TMO_EVENT(cue, 0x7003);
        assert(!mpp_frame_enter(cue)); /* nobody's ship */
        kind = 2;
        memcpy(cue + MPP_EVENT_OBJECT_KIND, &kind, 4);
        v = 0x7001;
        memcpy(cue + MPP_EVENT_OBJECT, &v, 8);
        assert(!mpp_frame_enter(cue) && !mpp_notice_frames); /* not a component */
        /* player 1's ship: slot 1's frame, no scope; the instance it makes is slot 1's, and what that instance's frames
         * make is slot 1's as well (the use case the notice signals) */
        TMO_EVENT(cue, 0x7001);
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED1 | MPP_FRAME_NOTICE) && mpp_depth1 == 1 && mpp_show_slot() == 1 &&
                   mpp_notice_open == 1 && mpp_notice_frames == 1 && !pstk_scope_slot);
            mpp_created_root(made);
            assert(mpp_owner_of(0x5550003) == 1 && mpp_notice_claims == 1);
            mpp_frame_leave(c);
            assert(!mpp_depth1 && !mpp_notice_depth && !mpp_notice_open && !mpp_show_slot());
        }
        {
            const unsigned c = mpp_frame_enter(made);
            assert(c == MPP_FRAME_OWNED1 && mpp_depth1 == 1); /* the claimed instance: slot 1's */
            mpp_created_root(made1);
            assert(mpp_owner_of(0x5550004) == 1 && mpp_notice_claims == 1);
            mpp_frame_leave(c);
        }
        mpp_notices_on = 0;
        {
            const unsigned c = mpp_frame_enter(made);
            mpp_created_root(foreign);
            assert(!mpp_owner_of(0x5550002));
            mpp_frame_leave(c);
        }
        mpp_notices_on = 1;
        mpp_created_root(foreign);
        assert(!mpp_owner_of(0x5550002)); /* outside slot 1's frames */
        /* an owned cue keeps its owner, whatever it hears */
        mpp_claim_id(2, 0x5550001);
        pstk_scope_slot = 2;
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == MPP_FRAME_OWNED && !mpp_notice_depth);
            mpp_frame_leave(c);
        }
        pstk_scope_slot = 0;
        mpp_count = 0;
        mpp_refused = 0;
        mpp_frames = mpp_inside = mpp_conflicts = 0;
        /* player 2's ship, or player 2: slot 2's frame, inside its scope; outside it the scope is entered (here none can
         * be: refused and as before); another slot's scope: as it is */
        TMO_EVENT(cue, 0x7002);
        pstk_scope_slot = 2;
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_depth == 1 && mpp_show_slot() == 2 &&
                   mpp_notice_open == 2);
            mpp_created_root(made1);
            assert(mpp_owner_of(0x5550004) == 2 && mpp_notice_claims == 2);
            mpp_frame_leave(c);
            assert(!mpp_depth && !mpp_notice_open);
        }
        TMO_EVENT(cue, 0x7012);
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE));
            mpp_frame_leave(c);
        }
        pstk_scope_slot = 3;
        assert(!mpp_frame_enter(cue) && mpp_conflicts == 1);
        pstk_scope_slot = 0;
        {
            unsigned char *const kept = pslots[2].player;
            pslots[2].player = NULL;
            TMO_EVENT(cue, 0x7002);
            assert(!mpp_frame_enter(cue) && mpp_refused == 1 && !mpp_notice_depth);
            pslots[2].player = kept;
        }
        /* the forward of slot 2's own event: player 1's object as the source stands for slot 2 */
        TMO_EVENT(cue, 0x7011);
        pstk_scope_slot = 2;
        pvehk_forward_slot = 2;
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_notice_forwarded == 1);
            mpp_frame_leave(c);
        }
        pvehk_forward_slot = 0;
        assert(!mpp_frame_enter(cue)); /* player 1's in slot 2's scope: as it is */
        {
            char text[1024];
            assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " notices=1/4/2/1"));
        }
        {
            static char rows[MPP_NOTICE_ROWS * 160 + 16];
            mpp_notice_rows_read = mpp_notice_rows_written > MPP_NOTICE_ROWS
                                           ? mpp_notice_rows_written - MPP_NOTICE_ROWS
                                           : 0u;
            assert(mpp_notice_rows_text(rows, sizeof(rows)) > 0 && strstr(rows, "MPP_NOTICE tick=") &&
                   strstr(rows, " slot=1 scope=0 ") && strstr(rows, " slot=2 scope=2 ") &&
                   strstr(rows, " slot=2 scope=3 ") && !mpp_notice_rows_text(rows, sizeof(rows)));
        }
        /* an event that names no player's ship (no component, or an object of nobody's) inside slot 2's own scope is slot 2's
         * (3 Dec: a player 2's shot at a criminal, the attacked pilot's line to it); outside every scope and in another
         * script as before; one that names player 1 in slot 2's scope (not the forward) stays as it is */
        mpp_notice_scoped = 0;
        kind = 2;
        memcpy(cue + MPP_EVENT_OBJECT_KIND, &kind, 4);
        pstk_scope_slot = 2;
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_show_slot() == 2 &&
                   mpp_notice_open == 2 && mpp_notice_scoped == 1);
            mpp_created_root(made);
            assert(mpp_owner_of(0x5550003) == 2);
            mpp_frame_leave(c);
            assert(!mpp_depth && !mpp_notice_open);
        }
        TMO_EVENT(cue, 0x7003);
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_notice_scoped == 2);
            mpp_frame_leave(c);
        }
        assert(!mpp_frame_enter(foreign) && mpp_notice_scoped == 2);
        TMO_EVENT(cue, 0x7011);
        assert(!mpp_frame_enter(cue) && mpp_notice_scoped == 2);
        pstk_scope_slot = 0;
        kind = 2;
        memcpy(cue + MPP_EVENT_OBJECT_KIND, &kind, 4);
        assert(!mpp_frame_enter(cue) && mpp_notice_scoped == 2);
        pstk_scope_slot = 3;
        TMO_EVENT(cue, 0x7003);
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_show_slot() == 3);
            mpp_frame_leave(c);
        }
        /* the object names nobody and the parameter (the record's next value) a player's ship: that player's (an attack by a
         * player's ship, event_player_owned_attacked_object's attacker); player 1's outside every scope, slot 2's in its
         * scope; a parameter of nobody's or not a component: as before */
        mpp_notice_param = 0;
        {
            uint32_t pk = MPP_VALUE_COMPONENT;
            uint64_t pv = 0x7001;
            memcpy(cue + MPP_EVENT_PARAM_KIND, &pk, 4);
            memcpy(cue + MPP_EVENT_PARAM, &pv, 8);
        }
        pstk_scope_slot = 0;
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED1 | MPP_FRAME_NOTICE) && mpp_show_slot() == 1 &&
                   mpp_notice_param == 1);
            mpp_frame_leave(c);
        }
        {
            uint64_t pv = 0x7012;
            memcpy(cue + MPP_EVENT_PARAM, &pv, 8);
        }
        pstk_scope_slot = 2;
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_show_slot() == 2 &&
                   mpp_notice_param == 2 && mpp_notice_scoped == 3);
            mpp_frame_leave(c);
        }
        {
            uint64_t pv = 0x7003;
            memcpy(cue + MPP_EVENT_PARAM, &pv, 8);
        }
        pstk_scope_slot = 0;
        assert(!mpp_frame_enter(cue) && mpp_notice_param == 2);
        {
            uint32_t pk = 2;
            uint64_t pv = 0x7001;
            memcpy(cue + MPP_EVENT_PARAM_KIND, &pk, 4);
            memcpy(cue + MPP_EVENT_PARAM, &pv, 8);
        }
        assert(!mpp_frame_enter(cue) && mpp_notice_param == 2);
        TMO_EVENT(cue, 0x7002);
        {
            uint32_t pk = MPP_VALUE_COMPONENT;
            memcpy(cue + MPP_EVENT_PARAM_KIND, &pk, 4);
        }
        pstk_scope_slot = 2; /* the object first */
        {
            const unsigned c = mpp_frame_enter(cue);
            assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_notice_param == 2);
            mpp_frame_leave(c);
        }
        /* an event whose parameter is the other side (who attacked, whom the player attacked or killed, a target): that
         * ship's player is not told; player 1's stays nobody's, as with a stranger there; slot 2's in its scope is slot
         * 2's, whoever stands in it; the own ship there, and the attacker of a company's own attack, count as before */
        {
            static const uint32_t others[6] = {
                    X4_MD_EVENT_OBJECT_ATTACKED, X4_MD_EVENT_PLAYER_KILLED_OBJECT, X4_MD_EVENT_PLAYER_OWNED_ATTACKED,
                    X4_MD_EVENT_PLAYER_ATTACKED_OBJECT, X4_MD_EVENT_PLAYER_CHANGED_TARGET,
                    X4_MD_EVENT_AUTOPILOT_TARGET_SET};
            const uint32_t own_attack = 0x4bcu; /* event_player_owned_attacked_object */
            const uint32_t pk = MPP_VALUE_COMPONENT;
            const uint64_t p1_ship = 0x7001, p2_ship = 0x7002;
            const LONG64 scoped_was = mpp_notice_scoped, conflicts_was = mpp_conflicts;
            uint32_t event_was = 0;
            mpp_notice_other = 0;
            memcpy(&event_was, cue + X4_OFF_MD_CUE_EVENT, 4);
            kind = 0;
            memcpy(cue + MPP_EVENT_OBJECT_KIND, &kind, 4);
            memcpy(cue + MPP_EVENT_PARAM_KIND, &pk, 4);
            for (unsigned i = 0; i < 6; i++) {
                memcpy(cue + X4_OFF_MD_CUE_EVENT, &others[i], 4);
                memcpy(cue + MPP_EVENT_PARAM, &p2_ship, 8);
                pstk_scope_slot = 0;
                assert(!mpp_frame_enter(cue) && !mpp_depth && !mpp_notice_open);
                memcpy(cue + MPP_EVENT_PARAM, &p1_ship, 8);
                pstk_scope_slot = 2;
                {
                    const unsigned c = mpp_frame_enter(cue);
                    assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_show_slot() == 2);
                    mpp_frame_leave(c);
                }
            }
            assert(mpp_notice_other == 12 && mpp_notice_param == 2 && mpp_notice_scoped == scoped_was + 6 &&
                   mpp_conflicts == conflicts_was);
            pstk_scope_slot = 0;
            {
                const unsigned c = mpp_frame_enter(cue); /* player 1's own ship: player 1's, as before */
                assert(c == (MPP_FRAME_OWNED1 | MPP_FRAME_NOTICE) && mpp_notice_param == 3);
                mpp_frame_leave(c);
            }
            pstk_scope_slot = 2;
            memcpy(cue + X4_OFF_MD_CUE_EVENT, &own_attack, 4);
            memcpy(cue + MPP_EVENT_PARAM, &p2_ship, 8);
            {
                const unsigned c = mpp_frame_enter(cue);
                assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_notice_param == 4);
                mpp_frame_leave(c);
            }
            {
                char text[4096];
                assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " otherside=12"));
            }
            memcpy(cue + X4_OFF_MD_CUE_EVENT, &event_was, 4);
            mpp_notice_scoped = scoped_was;
            mpp_notice_param = 2;
            mpp_notice_other = 0;
        }
        memset(cue + MPP_EVENT_PARAM_KIND, 0, 0x10);
        {
            char text[2048];
            assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " notices=1/") &&
                   strstr(text, "/3/2 place=") && strstr(text, " placetree="));
        }
        pstk_scope_slot = 0;
        mpp_notice_scoped = mpp_notice_param = 0;
#include "x4/tests/test_collection_notice.h"
        /* groups (native_gate_shared_groups): an event frame of any other script nobody owns whose object is player 2's
         * ship or player 2 is slot 2's (its scope; the instances it makes), with the notices' rule off too; player 1's
         * ship, nobody's ship, a value that is no component, the parameter or the open scope alone, and the switch off
         * are as before; outside every scope the scope is asked for (here refused, counted) */
        {
            const LONG64 refused = mpp_refused;
            mpp_notices_on = 0;
            mpp_groups_on = 1;
            mpp_group_frames = 0;
            mpp_count = 0;
            mpp_depth = 0;
            TMO_EVENT(foreign, 0x7002);
            pstk_scope_slot = 2;
            {
                const unsigned c = mpp_frame_enter(foreign);
                assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_show_slot() == 2 &&
                       mpp_notice_open == 2 && mpp_group_frames == 1 && mpp_depth == 1);
                mpp_created_root(made);
                assert(mpp_owner_of(0x5550003) == 2);
                mpp_frame_leave(c);
                assert(!mpp_depth && !mpp_notice_open);
            }
            {
                const unsigned c = mpp_frame_enter(made);
                assert(c == MPP_FRAME_OWNED && mpp_depth == 1);
                mpp_frame_leave(c);
            } /* the instance: slot 2's */
            TMO_EVENT(foreign, 0x7012);
            {
                const unsigned c = mpp_frame_enter(foreign);
                assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_group_frames == 2);
                mpp_frame_leave(c);
            }
            pstk_scope_slot = 0;
            {
                unsigned char *const kept = pslots[2].player;
                pslots[2].player = NULL;
                TMO_EVENT(foreign, 0x7002);
                assert(!mpp_frame_enter(foreign) && mpp_refused == refused + 1 && mpp_group_frames == 3 &&
                       !mpp_notice_depth);
                pslots[2].player = kept;
            }
            TMO_EVENT(foreign, 0x7001);
            assert(!mpp_frame_enter(foreign) && mpp_group_frames == 3); /* player 1's ship */
            TMO_EVENT(foreign, 0x7003);
            assert(!mpp_frame_enter(foreign) && mpp_group_frames == 3); /* nobody's ship */
            pstk_scope_slot = 2;
            kind = 2;
            memcpy(foreign + MPP_EVENT_OBJECT_KIND, &kind, 4);
            assert(!mpp_frame_enter(foreign) && mpp_group_frames == 3); /* the scope alone */
            {
                uint32_t pk = MPP_VALUE_COMPONENT;
                uint64_t pv = 0x7002;
                memcpy(foreign + MPP_EVENT_PARAM_KIND, &pk, 4);
                memcpy(foreign + MPP_EVENT_PARAM, &pv, 8);
            }
            pstk_scope_slot = 0;
            assert(!mpp_frame_enter(foreign) && mpp_group_frames == 3); /* the parameter alone */
            memset(foreign + MPP_EVENT_PARAM_KIND, 0, 0x10);
            TMO_EVENT(cue, 0x7001);
            assert(!mpp_frame_enter(cue) &&
                   mpp_group_frames == 3); /* a notice script, notices off: player 1's ship */
            TMO_EVENT(cue, 0x7002);
            pstk_scope_slot = 2;
            {
                const unsigned c = mpp_frame_enter(cue);
                assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_group_frames == 4);
                mpp_frame_leave(c);
            } /* ...player 2's: the groups' rule */
            mpp_notices_on = 1;
            {
                const unsigned c = mpp_frame_enter(cue);
                assert(c == (MPP_FRAME_OWNED | MPP_FRAME_NOTICE) && mpp_group_frames == 4);
                mpp_frame_leave(c);
            } /* notices on: theirs */
            {
                char text[4096];
                assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " groups=1/4"));
            }
            mpp_groups_on = 0;
            TMO_EVENT(foreign, 0x7002);
            assert(!mpp_frame_enter(foreign) && mpp_group_frames == 4); /* off */
            mpp_group_frames = 0;
            pstk_scope_slot = 0;
            mpp_count = 0;
            mpp_notices_on = 1;
        }
#include "x4/mission_owners/test_camera.h"
#undef TMO_EVENT
        memcpy(pilot_slots, slots_was, sizeof(pilot_slots));
        pslots[2].ship = ship_was;
        pslot_p1 = p1_was;
        ui_thread = thread_was;
        script_rng_current = current_was;
        mpp_notices_on = 0;
        mpp_count = 0;
        mpp_depth = mpp_depth1 = 0;
        pstk_scope_slot = scope;
        mpp_notice_frames = mpp_notice_claims = mpp_notice_forwarded = 0;
        memset(mpp_notice_scripts, 0, sizeof(mpp_notice_scripts));
        memset(mpp_notice_not, 0, sizeof(mpp_notice_not));
    }
    pstk_scope_slot = scope;
    pslots[2].player = player;
    mpp_armed = 0;
    mpp_count = 0;
    mpp_claims = mpp_claim_gone = mpp_full = mpp_frames = mpp_entered = mpp_inside = mpp_conflicts =
            mpp_refused = mpp_leave_failed = mpp_calls = mpp_call_refused = 0;
    mpp_active_swaps = mpp_active_gone = mpp_active_shown = mpp_active_shown_changed = 0;
    memset(mpp_active, 0, sizeof(mpp_active));
    mpp_active_open = 0;
    mpp_switch_on = 1;
    printf("missions per player: a cue's owner (descendants, nearest, not ancestors, a parent loop), the ownership table "
           "(takeover, full), the frame rule (unowned, inside, conflict, refused), the calls' refusals, slot 1's claims, the active mission per slot, offers per slot and helpers (root instances at their construction, depth, pruning), the join state, a player's own notices PASS\n");
}
/* An owned cue's frame inside another slot's scope runs in its owner's (testmissions tm4, 7 Dec: player 1's Look cues heard
 * player 2's click inside slot 2's scope): slot 1's leaves the scope (the canonical player) and enters it again at its end,
 * slot k's leaves it for slot k's; its own scope as before. Refused (the owner's entry refused, no player of the owner, the
 * switch off, off the frame thread): it runs where it is heard, as before, the scope it found open again. */
static void test_mission_owner_switch(void) {
    _Alignas(16) static unsigned char cues[4][0x200];
    static unsigned char made[64];
    char text[2048];
    const uintptr_t vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
    unsigned char *script = tmo_cue(cues[0], vt, 0x10, NULL), *m1 = tmo_cue(cues[1], vt, 0x7a0001, script),
                  *m2 = tmo_cue(cues[2], vt, 0x7a0002, script), *m8 = tmo_cue(cues[3], vt, 0x7a0008, script);
    int (*const enter_was)(unsigned) = pslot_switch_enter, (*const leave_was)(unsigned) = pslot_switch_leave;
    const unsigned scope_was = pstk_scope_slot, l2 = pslots[2].length, l3 = pslots[3].length,
                   l8 = pslots[8].length;
    const DWORD thread_was = ui_thread;
    unsigned char *const p2 = pslots[2].player, *const p3 = pslots[3].player, *const p8 = pslots[8].player;
    pslot_switch_enter = test_pswitch_enter;
    pslot_switch_leave = test_pswitch_leave;
    ui_thread = GetCurrentThreadId();
    test_pswitch_refuse_enter = 0;
    pslots[2].player = pslots[3].player = pslots[8].player = made;
    pslots[2].length = pslots[3].length = pslots[8].length = 8; /* an open scope's slot has its player */
    mpp_armed = 1;
    mpp_count = 0;
    assert(mpp_claim_id(1, 0x7a0001) && mpp_claim_id(2, 0x7a0002) && mpp_claim_id(8, 0x7a0008));
    mpp_switched = mpp_switch_refused = mpp_switch_back_fails = mpp_conflicts = mpp_refused = mpp_entered = 0;
    mpp_depth = mpp_depth1 = 0;
    /* slot 1's cue heard in slot 2's scope: 2 left, the frame outside every scope, 2 entered again */
    pstk_scope_slot = 2;
    test_pswitch_n = 0;
    {
        const unsigned c = mpp_frame_enter(m1);
        assert((c & MPP_FRAME_OWNED1) && (c & MPP_FRAME_SWITCH) &&
               ((c >> MPP_FRAME_OUTER_SHIFT) & 0xfu) == 2 && !(c & 0xffu) && !pstk_scope_slot &&
               mpp_depth1 == 1);
        mpp_frame_leave(c);
    }
    assert(pstk_scope_slot == 2 && !mpp_depth1 && test_pswitch_n == 2 && test_pswitch_log[0] == 0x22 &&
           test_pswitch_log[1] == 0x12 && mpp_switched == 1);
    /* slot 8's heard in slot 3's scope: 3 left, 8 entered and left, 3 again */
    pstk_scope_slot = 3;
    test_pswitch_n = 0;
    {
        const unsigned c = mpp_frame_enter(m8);
        assert((c & 0xffu) == 8 && (c & MPP_FRAME_OWNED) && (c & MPP_FRAME_SWITCH) &&
               ((c >> MPP_FRAME_OUTER_SHIFT) & 0xfu) == 3 && pstk_scope_slot == 8 && mpp_depth == 1);
        mpp_frame_leave(c);
    }
    assert(pstk_scope_slot == 3 && !mpp_depth && test_pswitch_n == 4 && test_pswitch_log[0] == 0x23 &&
           test_pswitch_log[1] == 0x18 && test_pswitch_log[2] == 0x28 && test_pswitch_log[3] == 0x13 &&
           mpp_switched == 2 && mpp_entered == 1 && !mpp_leave_failed);
    /* in its own scope: as before, nothing switched */
    pstk_scope_slot = 2;
    test_pswitch_n = 0;
    {
        const unsigned c = mpp_frame_enter(m2);
        assert(c == MPP_FRAME_OWNED && !test_pswitch_n);
        mpp_frame_leave(c);
        assert(pstk_scope_slot == 2);
    }
    /* slot 8's entry refused: 3 left, 8 refused, 3 again; the frame runs in 3 as before */
    pstk_scope_slot = 3;
    test_pswitch_n = 0;
    test_pswitch_refuse_enter = 8;
    assert(!mpp_frame_enter(m8) && pstk_scope_slot == 3 && mpp_refused == 1 && test_pswitch_n == 3 &&
           test_pswitch_log[2] == 0x13);
    test_pswitch_refuse_enter = 0;
    /* no player of slot 8, the switch off, off the frame thread: nothing left, a conflict (slot 1: as is) */
    test_pswitch_n = 0;
    pslots[8].player = NULL;
    assert(!mpp_frame_enter(m8) && pstk_scope_slot == 3 && !test_pswitch_n && mpp_conflicts == 1);
    pslots[8].player = made;
    mpp_switch_on = 0;
    assert(!mpp_frame_enter(m8) && !mpp_frame_enter(m1) && pstk_scope_slot == 3 && !test_pswitch_n &&
           mpp_conflicts == 2);
    mpp_switch_on = 1;
    ui_thread = thread_was == GetCurrentThreadId() ? 0 : thread_was;
    assert(!mpp_frame_enter(m1) && pstk_scope_slot == 3 && !test_pswitch_n && mpp_switched == 3 &&
           !mpp_switch_back_fails); /* 3: the refused entry left 3 too */
    assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " switched=3/4/0"));
    {
        static char rows
                [MPP_SWITCH_ROWS * 160 +
                 1]; /* one row each: switched, the owner's entry refused, no owner player, off, off thread */
        assert(mpp_switch_rows_text(rows, sizeof(rows)) > 0 && strstr(rows, "MPP_SWITCH tick=") &&
               strstr(rows, "slot=1 scope=2 result=switched") &&
               strstr(rows, "slot=8 scope=3 result=switched") &&
               strstr(rows, "slot=8 scope=3 result=owner_enter") &&
               strstr(rows, "slot=8 scope=3 result=owner_player") &&
               strstr(rows, "slot=1 scope=3 result=off") && strstr(rows, "slot=1 scope=3 result=thread"));
        assert(!mpp_switch_rows_text(rows, sizeof(rows)));
    } /* read once */
    /* split-company factions: a cross-slot switch suspends the outer slot's faction so slot 1 runs with
     * player_faction and slot 8 enters slot 8's own faction; rollback and leave restore the outer faction. */
    {
        static int player_faction, pool2, pool3, pool8;
        void *(*const of_was)(unsigned) = mpp_faction_of;
        void *volatile *(*const cell_was)(void) = mpp_faction_cell;
        ui_thread = GetCurrentThreadId();
        mpp_faction_of = test_mpp_faction_of;
        mpp_faction_cell = test_mpp_cell;
        mpp_faction_open = 0;
        mpp_faction_saved = mpp_faction_put = NULL;
        test_mpp_cell_value = &player_faction;
        test_mpp_factions[2] = &pool2;
        test_mpp_factions[3] = &pool3;
        test_mpp_factions[8] = &pool8;
        /* slot 1 inside slot 2's open mission faction: slot 2's faction suspended, restored at leave */
        pstk_scope_slot = 2;
        test_pswitch_n = 0;
        assert(mpp_faction_enter(2) && test_mpp_cell_value == &pool2 && mpp_faction_open == 2);
        {
            const unsigned c = mpp_frame_enter(m1);
            assert((c & MPP_FRAME_OWNED1) && (c & MPP_FRAME_SWITCH) && (c & MPP_FRAME_SWITCH_FACTION) &&
                   !pstk_scope_slot && !mpp_faction_open && test_mpp_cell_value == &player_faction);
            mpp_frame_leave(c);
        }
        assert(pstk_scope_slot == 2 && mpp_faction_open == 2 && test_mpp_cell_value == &pool2);
        mpp_faction_leave(2);
        assert(!mpp_faction_open && test_mpp_cell_value == &player_faction);
        /* slot 8 inside slot 3's open mission faction: slot 3's faction suspended, slot 8's entered, then restored */
        pstk_scope_slot = 3;
        test_pswitch_n = 0;
        assert(mpp_faction_enter(3) && test_mpp_cell_value == &pool3 && mpp_faction_open == 3);
        {
            const unsigned c = mpp_frame_enter(m8);
            assert((c & 0xffu) == 8 && (c & MPP_FRAME_SWITCH) && (c & MPP_FRAME_SWITCH_FACTION) &&
                   (c & MPP_FRAME_FACTION) && pstk_scope_slot == 8 && mpp_faction_open == 8 &&
                   test_mpp_cell_value == &pool8);
            mpp_frame_leave(c);
        }
        assert(pstk_scope_slot == 3 && mpp_faction_open == 3 && test_mpp_cell_value == &pool3);
        /* slot 8 entry refused: rollback restores slot 3's scope and slot 3's faction */
        test_pswitch_refuse_enter = 8;
        assert(!mpp_frame_enter(m8) && pstk_scope_slot == 3 && mpp_faction_open == 3 &&
               test_mpp_cell_value == &pool3);
        test_pswitch_refuse_enter = 0;
        mpp_faction_leave(3);
        assert(!mpp_faction_open && test_mpp_cell_value == &player_faction);
        mpp_faction_of = of_was;
        mpp_faction_cell = cell_was;
        test_mpp_factions[2] = test_mpp_factions[3] = test_mpp_factions[8] = NULL;
        test_mpp_cell_value = NULL;
        mpp_faction_swaps = mpp_faction_same = mpp_faction_changed = 0;
        {
            static char drain[MPP_SWITCH_ROWS * 160 + 1];
            (void)mpp_switch_rows_text(drain, sizeof(drain));
        }
    }
    pslot_switch_enter = enter_was;
    pslot_switch_leave = leave_was;
    ui_thread = thread_was;
    pstk_scope_slot = scope_was;
    pslots[2].player = p2;
    pslots[3].player = p3;
    pslots[8].player = p8;
    pslots[2].length = l2;
    pslots[3].length = l3;
    pslots[8].length = l8;
    mpp_armed = 0;
    mpp_count = 0;
    mpp_switched = mpp_switch_refused = mpp_switch_back_fails = mpp_conflicts = mpp_refused = mpp_entered = 0;
    printf("missions per player: an owned cue's frame in another slot's scope runs in its owner's (slot 1 and 8; refusals as before) PASS\n");
}
#include "x4/mission_owners/test_hold.h"
#include "x4/mission_owners/test_ties.h"
#include "x4/mission_owners/test_leaks.h"
#include "x4/mission_owners/test_mods.h"
/* The pinned image: the instance constructor's head and its two calls without a parent (the root instances). */
static void test_mission_owners_native_image(const char *path) {
    unsigned char *prior = image;
    image = test_pmath_map(path);
    assert(mpp_create_pins());
    {
        int32_t rel = 0;
        assert(X4P(MPP_CREATE + 0x65u)[0] == 0xe8);
        memcpy(&rel, X4P(MPP_CREATE) + 0x66u, 4);
        assert(X4REL(MPP_CREATE + 0x6au, rel) == 0xcaab00u);
    } /* its ID */
    /* the other two callers pass a parent instance in r8 (mov r8,rbp / mov r8,rdi): nested instances, not hooked */
    {
        static const unsigned char rbp[3] = {0x4c, 0x8b, 0xc5}, rdi[3] = {0x4c, 0x8b, 0xc7};
        assert(!memcmp(X4P(0x111dc7au), rbp, 3) && X4P(0x111dc84u)[0] == 0xe8 &&
               !memcmp(X4P(0x1114b98u), rdi, 3) && X4P(0x1114ba1u)[0] == 0xe8);
    }
    /* MissionManager::RemoveMission's call to U::Mission::NotifyRemoved (mov rcx, rdi; call NotifyRemoved). */
    {
        static const unsigned char arg[3] = {0x48, 0x8b, 0xcf};
        unsigned char *site = X4P(MPP_REMOVE_NOTIFY_SITE);
        int32_t rel = 0;
        assert(!memcmp(site - 3, arg, 3) && site[0] == 0xe8);
        memcpy(&rel, site + 1, 4);
        assert(X4REL(MPP_REMOVE_NOTIFY_SITE + 5u, rel) == MPP_REMOVE_NOTIFY);
    }
    /* Constant-folded faction.player resolution hooks: Expression_Evaluate literal push and Value_Evaluate copy. */
    {
        static const unsigned char expr_orig[MPP_FACTION_EXPR_BYTES] = {
                0x8b, 0x07, 0x41, 0x89, 0x06, 0x48, 0x8b, 0x4f, 0x08, 0x49, 0x89, 0x4e, 0x08};
        static const unsigned char const_arg[3] = {0x49, 0x8b, 0xc8};
        unsigned char *const_site = X4P(MPP_FACTION_CONST_SITE);
        int32_t rel = 0;
        assert(!memcmp(X4P(MPP_FACTION_EXPR_SITE), expr_orig, sizeof(expr_orig)));
        assert(!memcmp(const_site - 3, const_arg, 3) && const_site[0] == 0xe8);
        memcpy(&rel, const_site + 1, 4);
        assert(X4REL(MPP_FACTION_CONST_SITE + 5u, rel) == MPP_FACTION_CONST_TARGET);
    }
    /* X4's Schedule, which the hold behind a load calls. */
    assert(mpp_hold_set(48) && mpp_hold_until == 48);
    mpp_hold_until = 0;
    test_mission_owner_tie_call();
    /* The pay action's Execute: its payer at +0x28, its receiver at +0x38, each a company by its tag. */
    {
        static const unsigned char payer[4] = {0x4c, 0x8d, 0x69, 0x28},
                                   receiver[4] = {0x4d, 0x8d, 0x7e, 0x38};
        static const unsigned char tag[4] = {0x83, 0x7d, 0xd0, 0x49};
        assert(!memcmp(X4P(0xc0250cu), payer, 4) && !memcmp(X4P(0xc0258cu), receiver, 4) &&
               !memcmp(X4P(0xc02607u), tag, 4));
    }
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image mission owners verified (the cue instance constructor, its two root calls)\n");
}

/* Called inside the presentation of slot two in test_pilot_slots. A paid plot cue and a conversation
 * dispatch both need the slot's simulation scope. An absent player must leave presentation alone. */
static void test_mission_in_presentation(void) {
    _Alignas(16) static unsigned char cues[3][512];
    char text[4096];
    const uintptr_t vt = X4B((uintptr_t)image, SCRIPT_RNG_CUE_VT);
    enum {
        paid_id = 8060930,
        late_id
    };
    unsigned char *root = tmo_cue(cues[0], vt, 16, NULL);
    unsigned char *paid = tmo_cue(cues[1], vt, paid_id, root);
    unsigned char *late = tmo_cue(cues[2], vt, late_id, root);
    const int armed = mpp_armed, switched = mpp_switch_on, failed = pslot_failed;
    const unsigned owners = mpp_count;
    unsigned char *p3 = pslots[3].player;
    const LONG64 refusals = pslot_refusals, fails = pnat_async_failures;
    assert(pres_open && pres_slot == 2 && test_pres_in_scope() && !pstk_scope_slot && !pslot_enter(2));
    mpp_armed = mpp_switch_on = 1;
    mpp_count = 0;
    assert(mpp_claim_id(2, paid_id) && mpp_claim_id(3, late_id));
    mpp_entered = mpp_refused = mpp_call_refused = mpp_depth = 0;
    mpp_pres_paused = mpp_pres_resumed = mpp_pres_resume_failed = 0;
    const unsigned code = mpp_frame_enter(paid);
    assert((code & 255u) == 2 && (code & MPP_FRAME_OWNED) && (code & MPP_FRAME_PRES));
    assert(pstk_scope_slot == 2 && !pres_open && !test_pres_in_scope());
    assert(mpp_show_slot() == 2 && mpp_entered == 1 && !mpp_refused && mpp_pres_paused == 1);
    mpp_frame_leave(code);
    assert(pres_open && test_pres_in_scope() && !pstk_scope_slot && !mpp_depth);
    assert(mpp_pres_resumed == 1 && !mpp_leave_failed);
    assert(mpp_call_enter(2) && pstk_scope_slot == 2 && !pres_open && mpp_pres_paused == 2);
    assert(mpp_call_leave(2) && !pstk_scope_slot && pres_open && test_pres_in_scope());
    assert(mpp_pres_resumed == 2);
    pslots[3].player = NULL;
    assert(!mpp_frame_enter(late) && mpp_refused == 1 && pres_open && test_pres_in_scope());
    assert(mpp_pres_paused == 2 && !mpp_pres_resume_failed && !mpp_call_refused);
    pslots[3].player = p3;
    assert(pslot_refusals == refusals && pnat_async_failures == fails && pslot_failed == failed);
    assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " pres_lent=2/2/0"));
    mpp_armed = armed;
    mpp_switch_on = switched;
    mpp_count = owners;
    mpp_entered = mpp_refused = 0;
    mpp_pres_paused = mpp_pres_resumed = mpp_pres_resume_failed = 0;
}

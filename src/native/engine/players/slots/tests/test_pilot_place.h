/* A slot's player's sector, zone and cluster changes for the scripts nobody owns (players/slots/pilot_death.h pvehk_place,
 * players/missions/mission_owners.h 'a place event's first player'), slots 2, 3 and 8, planted cues and objects:
 *   own   X4's post on P_k: the listeners of player 1's object nobody owns get it once, as player 1's object's (the
 *         object form), inside slot k's scope; the call's frame is slot k's (owned, shown on client k), a root instance
 *         it makes is slot k's, a static cue it makes fire is slot k's until it waits again; a denied script's cue, an
 *         owned cue and another slot's scope get nothing;
 *   body  X4's post on the object P_k is in while P_k is in no children table: the same event on P_k (vtable, the two
 *         IDs), after the forward; not on an object further up, not while P_k is listed;
 *   not   another event, another thread, the rule off, no player 1;
 *   join  a first player's claim rides the join line with its mark and comes back the same. */
#define TPP_P1 0
static unsigned char tpp_entry[0x30];
static unsigned char *tpp_listeners[4];
static unsigned tpp_calls, tpp_call_scope[8], tpp_call_place[8], tpp_call_shown[8];
static void *tpp_call_cue[8], *tpp_call_source[8];
/* the order of X4's post, our post on P_k and the forward's calls, and the event each call was handed */
static unsigned tpp_seq, tpp_call_seq[8], tpp_post_seq, tpp_tell_seq;
static void *tpp_call_event[8];
static unsigned char tpp_call_bytes[8][0x28];
static unsigned char *tpp_fire; /* the cue the listener makes fire (state 1 -> 3) */
static unsigned char *tpp_instance; /* ...or a root instance it makes */
static unsigned char *tpp_instance_cue; /* ...only in this cue's frame (NULL: in every one) */
static unsigned char *
        tpp_nested; /* ...and a static cue the firing one signals instantly (a frame inside its frame), which fires too */
static unsigned tpp_nested_shown, tpp_nested_scope;
static unsigned char *tpp_lookup(void *source, unsigned type) {
    (void)source;
    (void)type;
    return tpp_entry;
}
static unsigned tpp_type(void *event) {
    (void)event;
    return 0x55u;
}
static void tpp_listener(void *cue, void *source, double now, unsigned type, void *event) {
    (void)now;
    (void)type;
    const unsigned code = mpp_frame_enter(cue); /* the script RNG's frame of the cue's event check */
    if (tpp_calls < 8) {
        tpp_call_seq[tpp_calls] = ++tpp_seq;
        tpp_call_event[tpp_calls] = event;
        if (event) {
            memcpy(tpp_call_bytes[tpp_calls], event, 0x28);
        }
        tpp_call_cue[tpp_calls] = cue;
        tpp_call_source[tpp_calls] = source;
        tpp_call_scope[tpp_calls] = pstk_scope_slot;
        tpp_call_place[tpp_calls] = mpp_place_slot;
        tpp_call_shown[tpp_calls] = mpp_show_slot();
    }
    ++tpp_calls;
    if (cue == tpp_fire) {
        const uint32_t complete = MPP_STATE_COMPLETE;
        memcpy((unsigned char *)cue + MPP_CUE_STATE, &complete, 4);
        if (tpp_nested) {
            const unsigned inner = mpp_frame_enter(tpp_nested);
            tpp_nested_shown = mpp_show_slot();
            tpp_nested_scope = pstk_scope_slot;
            const uint32_t active = MPP_STATE_ACTIVE;
            memcpy(tpp_nested + MPP_CUE_STATE, &active, 4);
            mpp_frame_leave(inner);
        }
    }
    if (tpp_instance && (!tpp_instance_cue || cue == tpp_instance_cue)) {
        mpp_created_root(tpp_instance);
    }
    mpp_frame_leave(code);
}
/* X4's own post on player 1's object: its delivery to every listener of player 1's object, owned or not (here the four). */
static unsigned tpp_deliveries, tpp_deliver_open;
static uintptr_t tpp_deliver(void *source, void *event, double time, unsigned char immediate) {
    assert(time == 4.5 && immediate == 1);
    ++tpp_deliveries;
    const unsigned open = pvehk_place1_open;
    tpp_deliver_open = open;
    for (unsigned i = 0; i < 4; i++) {
        tpp_listener(tpp_listeners[i], source, time, 0x55u, event);
    }
    assert(pvehk_place1_open == open);
    return 0x77;
}
static unsigned char *tpp_objects[8];
static unsigned tpp_object_count;
static int tpp_is_object(const unsigned char *c) {
    for (unsigned i = 0; i < tpp_object_count; i++) {
        if (tpp_objects[i] == c) {
            return 1;
        }
    }
    return 0;
}
static int tpp_listed_answer;
static int tpp_listed(const unsigned char *player) {
    (void)player;
    return tpp_listed_answer;
}
static unsigned tpp_posts;
static void *tpp_post_source;
static uintptr_t tpp_post(void *source, void *event, double time, unsigned char immediate) {
    (void)event;
    assert(time == 4.5 && immediate == 1);
    tpp_post_source = source;
    ++tpp_posts;
    tpp_post_seq = ++tpp_seq;
    return 0x77;
}
static unsigned tpp_tells;
static unsigned char *tpp_told_player;
static unsigned char tpp_told[0x28];
static void tpp_tell(unsigned char *player, const unsigned char *event) {
    tpp_told_player = player;
    memcpy(tpp_told, event, 0x28);
    ++tpp_tells;
    tpp_tell_seq = ++tpp_seq;
}
/* A static cue (its definition is itself) of a script with this name, waiting. */
static unsigned char *tpp_cue(unsigned char *at, uint64_t id, unsigned char *script) {
    const uintptr_t vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT), self = (uintptr_t)at;
    const uint32_t waiting = MPP_STATE_WAITING;
    memset(at, 0, 0x200);
    memcpy(at, &vt, 8);
    memcpy(at + MPP_CUE_ID, &id, 8);
    memcpy(at + CUE_PATH_DEF, &self, 8);
    memcpy(at + MPP_CUE_STATE, &waiting, 4);
    memcpy(at + CUE_PATH_SCRIPT, &script, 8);
    return at;
}
static void tpp_script(unsigned char *at, const char *name) {
    const uint64_t size = strlen(name), capacity = 15;
    assert(size <= 15);
    memset(at, 0, 0x80);
    memcpy(at + CUE_PATH_SCRIPT_NAME, name, size);
    memcpy(at + CUE_PATH_SCRIPT_NAME + 0x10, &size, 8);
    memcpy(at + CUE_PATH_SCRIPT_NAME + 0x18, &capacity, 8);
}
static void test_pilot_place(void) {
    _Alignas(16) static unsigned char cues[4][0x200], scripts[2][0x80], players[PILOT_SLOTS + 1][0x100],
            rooms[3][0x100], ships[3][0x100], made[0x200];
    _Alignas(16) static unsigned char event[0x28], other_event[0x28];
    pslot_slot kept[PILOT_SLOTS + 1];
    memcpy(kept, pslots, sizeof(kept));
    unsigned char *const base = pnat_base, *const first = pslot_p1;
    const unsigned scope_was = pstk_scope_slot;
    const DWORD ui_was = ui_thread;
    const int on_was = pvehk_forward_on, more_was = pvehk_events_more, armed_was = mpp_armed;
    void *slot_was = NULL;
    memcpy(&slot_was, X4P(SCRIPT_RNG_CUE_VT) + 0x20, 8);
    pnat_base = image;
    unsigned char *const sector_table = X4P(PVEHK_EVENT_SECTOR);
    ui_thread = GetCurrentThreadId();
    pvehk_forward_on = 1;
    pvehk_place_installed = 1;
    pvehk_events_more = 0;
    mpp_armed = 1;
    mpp_count = 0;
    mpp_once_count = 0;
    mpp_depth = 0;
    mpp_depth1 = 0;
    mpp_first_count = 0;
    mpp_notices_on = 0;
    mpp_generating = 0;
    memset(mpp_active, 0, sizeof(mpp_active));
    mpp_active_open = 0;
    mpp_story_slot = 0;
    memset(mpp_place_scripts_denied, 0, sizeof(mpp_place_scripts_denied));
    memset(mpp_place_scripts_allowed, 0, sizeof(mpp_place_scripts_allowed));
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        memset(&pslots[k], 0, sizeof(pslots[k]));
    }
    pslot_p1 = players[TPP_P1];
    pslots[2].player = players[2];
    pslots[3].player = players[3];
    pslots[8].player = players[8];
    tpp_script(scripts[0], "Story_Plot");
    tpp_script(scripts[1], "Guidance");
    unsigned char *const plot = tpp_cue(cues[0], 0x7100, scripts[0]),
                         *const manager = tpp_cue(cues[1], 0x7101, scripts[1]),
                         *const owned = tpp_cue(cues[2], 0x7102, scripts[0]),
                         *const instancing = tpp_cue(cues[3], 0x7103, scripts[0]);
    {
        const uintptr_t vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
        const uint64_t id = 0x7200;
        memset(made, 0, sizeof(made));
        memcpy(made, &vt, 8);
        memcpy(made + MPP_CUE_ID, &id, 8);
    }
    mpp_claim_id(4, 0x7102); /* a mission slot 4 accepted */
    tpp_listeners[0] = plot;
    tpp_listeners[1] = manager;
    tpp_listeners[2] = owned;
    tpp_listeners[3] = instancing;
    {
        void *b0 = tpp_listeners, *b1 = tpp_listeners + 4;
        memcpy(tpp_entry + 8, &b0, 8);
        memcpy(tpp_entry + 0x10, &b1, 8);
    }
    {
        void *fn = (void *)tpp_listener;
        memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &fn, 8);
    }
    pvehk_forward_lookup_test = tpp_lookup;
    pvehk_forward_owner_test = NULL;
    pvehk_place_post_test = tpp_post;
    {
        void *vt = sector_table;
        const uint64_t was = 0x6001, is = 0x6002;
        memset(event, 0, sizeof(event));
        memcpy(event, &vt, 8);
        memcpy(event + 0x18, &was, 8);
        memcpy(event + 0x20, &is, 8);
    }
    {
        void *vt = sector_table + 0x40;
        memset(other_event, 0, sizeof(other_event));
        memcpy(other_event, &vt, 8);
    }
    /* The forward's event type comes from the event's vtable slot 1 (X4's); a planted one answers 0x55. */
    void *type_was = NULL;
    memcpy(&type_was, sector_table + 8, 8);
    {
        void *fn = (void *)tpp_type;
        memcpy(sector_table + 8, &fn, 8);
    }
    assert(pvehk_place_kind(event) == 1 && !pvehk_place_kind(other_event) && !pvehk_place_kind(NULL));
    {
        unsigned char sample[8], *table = X4P(PVEHK_EVENT_ZONE);
        memcpy(sample, &table, 8);
        assert(pvehk_place_kind(sample) == 2);
        table = X4P(PVEHK_EVENT_CLUSTER);
        memcpy(sample, &table, 8);
        assert(pvehk_place_kind(sample) == 3);
        pnat_base = NULL;
        assert(!pvehk_place_kind(sample));
        pnat_base = image;
    }
    pvehk_place_seen = pvehk_place_own = pvehk_place_body = pvehk_place_forwarded = pvehk_place_unscoped =
            pvehk_place_denied = 0;
    mpp_place_frames = mpp_place_claims = mpp_place_released = mpp_place_denials = 0;
    /* own, slot 2 (its scope open): the plot's cue and the cue that makes an instance are called once each with player 1's
     * object, in slot 2's frame; the client's guidance and slot 4's mission are not; X4's post after it. */
    tpp_calls = 0;
    tpp_posts = 0;
    tpp_fire = plot;
    tpp_instance = NULL;
    pstk_scope_slot = 2;
    assert(pvehk_place_post(players[2], event, 4.5, 1) == 0x77 && tpp_posts == 1 &&
           tpp_post_source == players[2]);
    assert(tpp_calls == 2 && tpp_call_cue[0] == plot && tpp_call_cue[1] == instancing &&
           tpp_call_source[0] == players[TPP_P1] && tpp_call_source[1] == players[TPP_P1]);
    assert(tpp_call_scope[0] == 2 && tpp_call_place[0] == 2 && tpp_call_shown[0] == 2 &&
           tpp_call_shown[1] == 2); /* slot 2's frame: shown on client 2 */
    /* X4's post on P_2 first, then the forward with a copy of X4's event (X4's post frees it): a cue the forward
     * starts that waits for the same event on P_2 (ChangedSpace's cancel) is not handed the event that started it */
    assert(tpp_post_seq < tpp_call_seq[0] && tpp_call_seq[0] < tpp_call_seq[1]);
    assert(tpp_call_event[0] != event && !memcmp(tpp_call_bytes[0], event, 0x28) &&
           !memcmp(tpp_call_bytes[1], event, 0x28));
    assert(!mpp_place_slot && !mpp_place_cue && !mpp_depth && !pvehk_place_mode && pstk_scope_slot == 2);
    assert(pvehk_place_seen == 1 && pvehk_place_own == 1 && pvehk_place_forwarded == 1 &&
           pvehk_place_denied == 1 && mpp_place_frames == 2);
    /* the plot's cue fired: slot 2's until it waits again, with the mark; the one that heard and did not fire stays nobody's */
    assert(mpp_owner_of(0x7100) == 2 && mpp_owners[mpp_count - 1].slot == (2u | MPP_SLOT_ONCE) &&
           mpp_once_count == 1 && mpp_place_claims == 1);
    assert(!mpp_owner_of(0x7103) && !mpp_owner_of(0x7101));
    /* ...so the next one skips it (owned), and a root instance made in slot 3's call is slot 3's */
    tpp_calls = 0;
    tpp_fire = NULL;
    tpp_instance = made;
    pstk_scope_slot = 3;
    pvehk_place_post(players[3], event, 4.5, 1);
    assert(tpp_calls == 1 && tpp_call_cue[0] == instancing && tpp_call_scope[0] == 3 &&
           tpp_post_seq < tpp_call_seq[0] && mpp_owner_of(0x7200) == 3 && mpp_owner_of(0x7100) == 2);
    {
        const uint64_t made_id = 0x7200;
        for (unsigned i = 0; i < mpp_count; i++) {
            if (mpp_owners[i].cue == made_id) {
                assert(mpp_owners[i].slot == 3u);
            }
        }
    } /* an instance: a plain claim */
    tpp_instance = NULL;
    /* slot 8 (its scope open), the same rule */
    tpp_calls = 0;
    pstk_scope_slot = 8;
    pvehk_place_post(players[8], event, 4.5, 1);
    assert(tpp_calls == 1 && tpp_call_scope[0] == 8 && tpp_call_place[0] == 8 &&
           tpp_post_seq < tpp_call_seq[0]);
    /* another slot's scope open: nothing forwarded, X4's post as ever */
    tpp_calls = 0;
    tpp_posts = 0;
    pstk_scope_slot = 3;
    pvehk_place_post(players[2], event, 4.5, 1);
    assert(!tpp_calls && tpp_posts == 1 && pvehk_place_unscoped == 1);
    /* not a place event, another thread, the rule off, no player 1, not installed: X4's post alone */
    {
        const LONG64 seen = pvehk_place_seen;
        tpp_posts = 0;
        pstk_scope_slot = 2;
        pvehk_place_post(players[2], other_event, 4.5, 1);
        ui_thread = GetCurrentThreadId() + 1;
        pvehk_place_post(players[2], event, 4.5, 1);
        ui_thread = GetCurrentThreadId();
        pvehk_forward_on = 0;
        pvehk_place_post(players[2], event, 4.5, 1);
        pvehk_forward_on = 1;
        pslot_p1 = NULL;
        pvehk_place_post(players[2], event, 4.5, 1);
        pslot_p1 = players[TPP_P1];
        pvehk_place_installed = 0;
        pvehk_place_post(players[2], event, 4.5, 1);
        pvehk_place_installed = 1;
        assert(tpp_posts == 5 && !tpp_calls && pvehk_place_seen == seen);
    }
    /* body: slot 3 sits in room 1 of ship 1, which is docked at ship 0 (both objects); P_3 in no children table */
    {
        uintptr_t v = (uintptr_t)rooms[1];
        memcpy(players[3] + 0x70, &v, 8);
        v = (uintptr_t)ships[1];
        memcpy(rooms[1] + 0x70, &v, 8);
        v = (uintptr_t)ships[0];
        memcpy(ships[1] + 0x70, &v, 8);
    }
    tpp_object_count = 0;
    tpp_objects[tpp_object_count++] = ships[0];
    tpp_objects[tpp_object_count++] = ships[1];
    pvehk_place_object_test = tpp_is_object;
    pvehk_place_listed_test = tpp_listed;
    pvehk_place_tell_test = tpp_tell;
    tpp_listed_answer = 0;
    assert(pvehk_place_carrier(players[3]) == ships[1] && !pvehk_place_carrier(players[2]) &&
           !pvehk_place_carrier(NULL));
    {
        unsigned char chain[PVEHK_PLACE_UP + 1][PRES_PARENT + 8];
        unsigned char *next = ships[1];
        for (unsigned i = 0; i <= PVEHK_PLACE_UP; i++) {
            memcpy(chain[i] + PRES_PARENT, &next, 8);
            next = chain[i];
        }
        assert(pvehk_place_carrier(chain[PVEHK_PLACE_UP - 1]) == ships[1]);
        assert(!pvehk_place_carrier(chain[PVEHK_PLACE_UP]));
    }
    tpp_calls = 0;
    tpp_tells = 0;
    tpp_posts = 0;
    pstk_scope_slot = 3;
    pvehk_place_post(ships[1], event, 4.5, 1);
    assert(tpp_tells == 1 && tpp_told_player == players[3] && !memcmp(tpp_told, event, 8) &&
           !memcmp(tpp_told + 0x18, event + 0x18, 16));
    assert(tpp_calls == 1 && tpp_call_scope[0] == 3 && tpp_call_source[0] == players[TPP_P1] &&
           tpp_posts == 1 && tpp_post_source == ships[1] && pvehk_place_body == 1);
    /* our post on P_3, then the forward with a copy of it, then X4's post on the ship */
    assert(tpp_tell_seq < tpp_call_seq[0] && tpp_call_seq[0] < tpp_post_seq &&
           !memcmp(tpp_call_bytes[0], tpp_told, 0x28));
    pvehk_place_post(ships[0], event, 4.5, 1);
    assert(tpp_tells == 1); /* the carrier above: X4's post on ship 1 tells it */
    tpp_listed_answer = 1;
    pvehk_place_post(ships[1], event, 4.5, 1);
    assert(tpp_tells == 1);
    tpp_listed_answer = 0; /* in the tree: X4 posts on P_3 itself */
    pstk_scope_slot = 2;
    tpp_calls = 0;
    pvehk_place_post(ships[1], event, 4.5, 1); /* another scope: told, not forwarded */
    assert(tpp_tells == 2 && !tpp_calls && pvehk_place_unscoped == 2);
    pvehk_place_object_test = NULL;
    pvehk_place_listed_test = NULL;
    pvehk_place_tell_test = NULL;
    /* the first player's claim on the join line: marked, and back the same */
    {
        static char line[MPP_OWNERS * 24 + 256];
        const uint64_t h = mpp_owners_hash();
        assert(mpp_state(line, sizeof(line)) > 0 && strstr(line, "18:7100"));
        const unsigned count = mpp_count;
        mpp_count = 0;
        mpp_once_count = 0;
        assert(mpp_restore(line, strlen(line)) && mpp_count == count && mpp_owners_hash() == h &&
               mpp_once_count == 1 && mpp_owner_of(0x7100) == 2);
        mpp_count = 0;
        assert(!mpp_restore("v2|9:5|", 7) && !mpp_restore("v2|25:5|", 8) && !mpp_restore("v2|16:5|", 8) &&
               !mpp_restore("v2||18:5", 8));
        assert(mpp_restore("v2|24:5|", 8) && mpp_owner_of(5) == 8);
        mpp_count = 0;
        assert(mpp_restore(line, strlen(line)));
    }
    /* the cue waits again (its script reset it): the claim goes at its next frame; a plain claim of a waiting cue stays
     * (no slot has a player here: an owned frame is refused before any scope, as the mission owners' test does it) */
    {
        pstk_scope_slot = 0;
        const uint32_t waiting = MPP_STATE_WAITING;
        for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
            pslots[k].player = NULL;
        }
        assert(!mpp_frame_enter(plot) && mpp_owner_of(0x7100) == 2); /* still complete: kept */
        memcpy(plot + MPP_CUE_STATE, &waiting, 4);
        assert(!mpp_frame_enter(plot) && !mpp_owner_of(0x7100) && !mpp_once_count && mpp_place_released == 1);
        mpp_claim_id(3, 0x7103);
        assert(!mpp_frame_enter(instancing) && mpp_owner_of(0x7103) == 3);
    } /* not a first player's: stays */
    {
        char text[2048];
        const char want[] = " place=1/8/4/2/4/2/4 place1=0";
        assert(pvehk_place_status(text, sizeof(want)) == (int)sizeof(want) - 1 && !strcmp(text, want));
        assert(!pvehk_place_status(text, sizeof(want) - 1) && !text[sizeof(want) - 2]);
        assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " place=5/1/1/4"));
    }
    /* Player 1's own place post (X4's, on player 1's object, outside every scope; 3 Dec, the Hyperion sighting): the frames
     * of the cues nobody owns that its delivery runs are slot 1's (no scope, shown on client 1); the static cue that fires
     * there is slot 1's until it waits again, and so is a static cue nobody owns that fires in a frame such a frame starts
     * (the trigger's instant signal to its sibling). The client's guidance (denied) and slot 4's mission are as before; a
     * cue that heard and did not fire stays nobody's; after the post no tree is open. */
    {
        static _Alignas(16) unsigned char sibs[2][0x200];
        unsigned char *const sibling = tpp_cue(sibs[0], 0x7104, scripts[0]), *const sibling2 =
                                                                                     tpp_cue(sibs[1], 0x7105,
                                                                                             scripts[0]);
        const uint32_t waiting = MPP_STATE_WAITING;
        memcpy(plot + MPP_CUE_STATE, &waiting, 4);
        memcpy(instancing + MPP_CUE_STATE, &waiting, 4);
        mpp_count = 0;
        mpp_once_count = 0;
        mpp_claim_id(4, 0x7102);
        mpp_depth = mpp_depth1 = 0;
        pvehk_place1_posts = 0;
        mpp_place1_frames = mpp_tree_watched = mpp_tree_claims = mpp_tree_full = 0;
        mpp_place_claims = 0;
        pvehk_place_post_test = tpp_deliver;
        tpp_deliveries = 0;
        tpp_calls = 0;
        tpp_fire = plot;
        tpp_nested = sibling;
        tpp_instance = NULL;
        tpp_nested_shown = tpp_nested_scope = 99;
        pstk_scope_slot = 0;
        assert(pvehk_place_post(players[TPP_P1], event, 4.5, 1) == 0x77 && tpp_deliveries == 1 &&
               pvehk_place1_posts == 1 && tpp_deliver_open == 1);
        assert(!pvehk_place1_open && !mpp_tree_slot && !mpp_tree_roots && !mpp_tree_top && !mpp_depth1 &&
               !mpp_depth && !pstk_scope_slot);
        assert(tpp_calls == 4 && tpp_call_cue[0] == plot && tpp_call_cue[1] == manager &&
               tpp_call_cue[2] == owned && tpp_call_cue[3] == instancing);
        assert(tpp_call_shown[0] == 1 && tpp_call_scope[0] == 0 && !tpp_call_shown[1] && !tpp_call_shown[2] &&
               tpp_call_shown[3] == 1);
        assert(tpp_nested_shown == 1 && !tpp_nested_scope);
        assert(mpp_owner_of(0x7100) == 1 && mpp_owner_of(0x7104) == 1 && !mpp_owner_of(0x7103) &&
               !mpp_owner_of(0x7101) && mpp_owner_of(0x7102) == 4);
        for (unsigned i = 0; i < mpp_count; i++) {
            if (mpp_owners[i].cue == 0x7100 || mpp_owners[i].cue == 0x7104) {
                assert(mpp_owners[i].slot == (1u | MPP_SLOT_ONCE));
            }
        }
        assert(mpp_place1_frames == 2 && mpp_tree_watched == 3 && mpp_tree_claims == 2 &&
               mpp_once_count == 2 && !mpp_tree_full && !mpp_place_claims);
        /* not on the frame thread, inside a scope, another event: X4's post alone, nothing is player 1's */
        {
            const LONG64 posts = pvehk_place1_posts;
            memcpy(instancing + MPP_CUE_STATE, &waiting, 4);
            tpp_fire = instancing;
            tpp_nested = NULL;
            ui_thread = GetCurrentThreadId() + 1;
            tpp_calls = 0;
            pvehk_place_post(players[TPP_P1], event, 4.5, 1);
            ui_thread = GetCurrentThreadId();
            assert(pvehk_place1_posts == posts && !mpp_owner_of(0x7103) && tpp_call_shown[3] == 0 &&
                   !tpp_deliver_open);
            memcpy(instancing + MPP_CUE_STATE, &waiting, 4);
            pvehk_place_post_test = tpp_post;
            pstk_scope_slot = 3;
            pvehk_place_post(players[TPP_P1], event, 4.5, 1);
            pvehk_place_post(players[TPP_P1], other_event, 4.5, 1);
            pstk_scope_slot = 0;
            assert(pvehk_place1_posts == posts && !mpp_owner_of(0x7103));
        }
        /* slot 2's forwarded place event: a static cue its root frame signals instantly and that fires is slot 2's too
         * (the root's own cue: mpp_place_fired, as before) */
        pslots[2].player = players[2];
        memcpy(instancing + MPP_CUE_STATE, &waiting, 4);
        pvehk_place_post_test = tpp_post;
        tpp_calls = 0;
        tpp_fire = instancing;
        tpp_nested = sibling2;
        tpp_nested_shown = tpp_nested_scope = 99;
        pstk_scope_slot = 2;
        pvehk_place_post(players[2], event, 4.5, 1);
        assert(tpp_calls == 1 && tpp_call_cue[0] == instancing && tpp_nested_shown == 2 &&
               tpp_nested_scope == 2);
        assert(mpp_owner_of(0x7103) == 2 && mpp_owner_of(0x7105) == 2 && mpp_place_claims == 1 &&
               mpp_tree_claims == 3 && !mpp_tree_slot && !pvehk_place1_open);
        for (unsigned i = 0; i < mpp_count; i++) {
            if (mpp_owners[i].cue == 0x7105) {
                assert(mpp_owners[i].slot == (2u | MPP_SLOT_ONCE));
            }
        }
        /* the sibling waits again: its claim goes at its next frame, as every first player's */
        pstk_scope_slot = 0;
        pslots[2].player = NULL;
        memcpy(sibling + MPP_CUE_STATE, &waiting, 4);
        {
            const LONG64 released = mpp_place_released;
            assert(!mpp_frame_enter(sibling) && !mpp_owner_of(0x7104) && mpp_place_released == released + 1);
        }
        /* player 1's trigger waits again (its script reset it): slot 2's forwarded event lets player 1's claim go before
         * it looks for owners, so the trigger hears player 2 too, and fired it is slot 2's */
        pslots[2].player = players[2];
        memcpy(plot + MPP_CUE_STATE, &waiting, 4);
        pvehk_place_post_test = tpp_post;
        tpp_calls = 0;
        tpp_fire = plot;
        tpp_nested = NULL;
        pstk_scope_slot = 2;
        {
            const LONG64 released = mpp_place_released;
            pvehk_place_post(players[2], event, 4.5, 1);
            assert(tpp_calls == 1 && tpp_call_cue[0] == plot && tpp_call_shown[0] == 2 &&
                   mpp_owner_of(0x7100) == 2 && mpp_place_released == released + 1);
        }
        pstk_scope_slot = 0;
        pslots[2].player = NULL;
        {
            char text[2048];
            assert(pvehk_place_status(text, sizeof(text)) > 0 && strstr(text, " place1=1"));
            assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " placetree=2/4/3/0"));
        }
        tpp_fire = NULL;
        tpp_nested = NULL;
        pvehk_place1_posts = 0;
        mpp_place1_frames = mpp_tree_watched = mpp_tree_claims = mpp_tree_full = 0;
    }
    memcpy(sector_table + 8, &type_was, 8);
    memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &slot_was, 8);
    pvehk_forward_lookup_test = NULL;
    pvehk_place_post_test = NULL;
    pvehk_place_installed = 0;
    pvehk_forward_on = on_was;
    pvehk_events_more = more_was;
    memcpy(pslots, kept, sizeof(kept));
    pnat_base = base;
    pslot_p1 = first;
    pstk_scope_slot = scope_was;
    ui_thread = ui_was;
    mpp_count = 0;
    mpp_once_count = 0;
    mpp_armed = armed_was;
    mpp_depth = 0;
    pvehk_place_seen = pvehk_place_own = pvehk_place_body = pvehk_place_forwarded = pvehk_place_unscoped =
            pvehk_place_denied = 0;
    mpp_place_frames = mpp_place_claims = mpp_place_released = mpp_place_denials = 0;
    printf("pilot place events: slots 2, 3 and 8 heard by the scripts nobody owns in their scopes, the first player's claims, the body post, the join line; tests PASS\n");
}
/* Chains (players/slots/pilot_death.h pvehk_forward_from, native_gate_shared_chains), slots 3 and 8, planted cues: an event of
 * slot k's player that is not a place event, handed to the cues of player 1's object nobody owns inside slot k's scope.
 * Without chains (as before): the frame is in slot k's scope and nothing it starts is anybody's, so a step it starts
 * later binds player 1 (the trigger audit of 4 Dec, gap B). With chains: the call's frame is slot k's (shown on client
 * k), a static cue it makes fire is slot k's until it waits again, a static cue that frame signals instantly and that
 * fires too, and a root instance it makes is slot k's; a denied script's cue (one player space, a client's guidance)
 * still hears the event but what it starts stays nobody's; an owned cue (slot 4's mission, a cue slot 3's chain took)
 * is not handed the event. */
static void test_shared_chains(void) {
    _Alignas(16) static unsigned char cues[5][0x200], scripts[2][0x80], players[PILOT_SLOTS + 1][0x100],
            made[2][0x200], event[0x28];
    pslot_slot kept[PILOT_SLOTS + 1];
    memcpy(kept, pslots, sizeof(kept));
    unsigned char *const base = pnat_base, *const first = pslot_p1;
    const unsigned scope_was = pstk_scope_slot;
    const DWORD ui_was = ui_thread;
    const int on_was = pvehk_forward_on, more_was = pvehk_events_more, armed_was = mpp_armed,
              chains_was = pvehk_chains_on;
    void *slot_was = NULL, *type_was = NULL;
    memcpy(&slot_was, X4P(SCRIPT_RNG_CUE_VT) + 0x20, 8);
    memcpy(&type_was, X4P(PVEHK_EVENT_SECTOR) + 8, 8);
    pnat_base = image;
    ui_thread = GetCurrentThreadId();
    pvehk_forward_on = 1;
    pvehk_events_more = 0;
    pvehk_place_mode = 0;
    pvehk_chains_on = 0;
    mpp_armed = 1;
    mpp_count = 0;
    mpp_once_count = 0;
    mpp_depth = 0;
    mpp_depth1 = 0;
    mpp_first_count = 0;
    mpp_notices_on = 0;
    mpp_generating = 0;
    memset(mpp_active, 0, sizeof(mpp_active));
    mpp_active_open = 0;
    mpp_story_slot = 0;
    memset(mpp_place_scripts_denied, 0, sizeof(mpp_place_scripts_denied));
    memset(mpp_place_scripts_allowed, 0, sizeof(mpp_place_scripts_allowed));
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        memset(&pslots[k], 0, sizeof(pslots[k]));
    }
    pslot_p1 = players[TPP_P1];
    pslots[3].player = players[3];
    pslots[8].player = players[8];
    tpp_script(scripts[0], "Story_Plot");
    tpp_script(scripts[1], "Guidance");
    unsigned char *const plot = tpp_cue(cues[0], 0x7300, scripts[0]),
                         *const manager = tpp_cue(cues[1], 0x7301, scripts[1]),
                         *const owned = tpp_cue(cues[2], 0x7302, scripts[0]),
                         *const instancing = tpp_cue(cues[3], 0x7303, scripts[0]),
                         *const sibling = tpp_cue(cues[4], 0x7304, scripts[0]);
    for (unsigned i = 0; i < 2; i++) {
        const uintptr_t vt = (uintptr_t)X4P(SCRIPT_RNG_CUE_VT);
        const uint64_t id = 0x7400 + i;
        memset(made[i], 0, 0x200);
        memcpy(made[i], &vt, 8);
        memcpy(made[i] + MPP_CUE_ID, &id, 8);
    }
    mpp_claim_id(4, 0x7302); /* a mission slot 4 accepted */
    tpp_listeners[0] = plot;
    tpp_listeners[1] = manager;
    tpp_listeners[2] = owned;
    tpp_listeners[3] = instancing;
    {
        void *b0 = tpp_listeners, *b1 = tpp_listeners + 4;
        memcpy(tpp_entry + 8, &b0, 8);
        memcpy(tpp_entry + 0x10, &b1, 8);
    }
    {
        void *fn = (void *)tpp_listener;
        memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &fn, 8);
    }
    {
        void *fn = (void *)tpp_type;
        memcpy(X4P(PVEHK_EVENT_SECTOR) + 8, &fn, 8);
    }
    pvehk_forward_lookup_test = tpp_lookup;
    pvehk_forward_owner_test = NULL;
    /* an event of the slot's player (a planted one: the forward reads its type from its vtable; not a place event here,
     * pvehk_place_mode is off): both forms, player 1's object and the slot's player, so each cue is called twice */
    {
        void *vt = X4P(PVEHK_EVENT_SECTOR);
        memset(event, 0, sizeof(event));
        memcpy(event, &vt, 8);
    }
    mpp_place_frames = mpp_place_claims = mpp_tree_watched = mpp_tree_claims = mpp_tree_full = 0;
    pvehk_chain_calls = 0;
    const uint32_t waiting = MPP_STATE_WAITING;
    /* without chains, slot 3: heard in slot 3's scope, nothing it starts is slot 3's */
    tpp_calls = 0;
    tpp_fire = plot;
    tpp_nested = sibling;
    tpp_instance = made[0];
    tpp_instance_cue = NULL;
    pstk_scope_slot = 3;
    pvehk_forward(3, event, 4.5);
    assert(tpp_calls == 6 && tpp_call_cue[0] == plot && tpp_call_cue[2] == manager &&
           tpp_call_cue[4] == instancing);
    for (unsigned i = 0; i < 6; i++) {
        assert(tpp_call_scope[i] == 3 && !tpp_call_place[i] && !tpp_call_shown[i]);
    }
    assert(!mpp_owner_of(0x7300) && !mpp_owner_of(0x7304) && !mpp_owner_of(0x7400) && mpp_count == 1 &&
           !pvehk_chain_calls && !mpp_place_frames);
    memcpy(plot + MPP_CUE_STATE, &waiting, 4);
    memcpy(sibling + MPP_CUE_STATE, &waiting, 4);
    /* with chains, slot 3: the plot's and the instancing cue's frames are slot 3's, the guidance's is not */
    pvehk_chains_on = 1;
    tpp_calls = 0;
    pvehk_forward(3, event, 4.5);
    assert(tpp_calls == 6 && pvehk_chain_calls == 2 && !mpp_place_slot && !mpp_place_cue && !mpp_tree_slot &&
           !mpp_tree_top && !mpp_depth && pstk_scope_slot == 3);
    assert(tpp_call_place[0] == 3 && tpp_call_shown[0] == 3 && tpp_call_place[1] == 3 && !tpp_call_place[2] &&
           !tpp_call_shown[2] && !tpp_call_place[3]);
    assert(tpp_call_place[4] == 3 && tpp_call_shown[4] == 3 && tpp_call_place[5] == 3);
    /* the plot fired: slot 3's until it waits again; the sibling it signalled instantly fired: slot 3's too; the instance
     * made in the plot's frame is slot 3's (a plain claim); the instancing cue heard and did not fire: nobody's */
    assert(mpp_owner_of(0x7300) == 3 && mpp_owner_of(0x7304) == 3 && mpp_owner_of(0x7400) == 3 &&
           !mpp_owner_of(0x7303) && !mpp_owner_of(0x7301));
    for (unsigned i = 0; i < mpp_count; i++) {
        if (mpp_owners[i].cue == 0x7300 || mpp_owners[i].cue == 0x7304) {
            assert(mpp_owners[i].slot == (3u | MPP_SLOT_ONCE));
        }
        if (mpp_owners[i].cue == 0x7400) {
            assert(mpp_owners[i].slot == 3u);
        }
    }
    assert(mpp_place_claims == 1 && mpp_tree_claims == 1 && mpp_once_count == 2);
    /* slot 8: the plot is slot 3's now (not handed the event); an instance made in the guidance's frame stays nobody's,
     * one made in the instancing cue's frame is slot 8's */
    tpp_calls = 0;
    tpp_fire = NULL;
    tpp_nested = NULL;
    tpp_instance = made[1];
    tpp_instance_cue = manager;
    pstk_scope_slot = 8;
    pvehk_forward(8, event, 4.5);
    assert(tpp_calls == 4 && tpp_call_cue[0] == manager && tpp_call_cue[2] == instancing &&
           !tpp_call_place[0] && tpp_call_place[2] == 8 && tpp_call_shown[2] == 8);
    assert(!mpp_owner_of(0x7401) && mpp_owner_of(0x7300) == 3);
    tpp_calls = 0;
    tpp_instance_cue = instancing;
    pvehk_forward(8, event, 4.5);
    assert(tpp_calls == 4 && mpp_owner_of(0x7401) == 8 && pvehk_chain_calls == 4);
    {
        char text[2048];
        assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, " chains=1/4"));
    }
    /* another slot's scope open: nothing handed over */
    tpp_calls = 0;
    pstk_scope_slot = 2;
    pvehk_forward(8, event, 4.5);
    assert(!tpp_calls);
    tpp_instance = NULL;
    tpp_instance_cue = NULL;
    tpp_fire = NULL;
    tpp_nested = NULL;
    memcpy(X4P(PVEHK_EVENT_SECTOR) + 8, &type_was, 8);
    memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &slot_was, 8);
    pvehk_forward_lookup_test = NULL;
    pvehk_forward_on = on_was;
    pvehk_events_more = more_was;
    pvehk_chains_on = chains_was;
    pvehk_chain_calls = 0;
    memcpy(pslots, kept, sizeof(kept));
    pnat_base = base;
    pslot_p1 = first;
    pstk_scope_slot = scope_was;
    ui_thread = ui_was;
    mpp_count = 0;
    mpp_once_count = 0;
    mpp_armed = armed_was;
    mpp_depth = 0;
    mpp_place_frames = mpp_place_claims = mpp_place_released = mpp_place_denials = 0;
    mpp_tree_watched = mpp_tree_claims = mpp_tree_full = 0;
    printf("shared chains: what slot 3's and slot 8's forwarded events start in a script nobody owns is theirs (frames, fired "
           "static cues, instances); a denied script's is not; tests PASS\n");
}
/* The kinds X4 posts at once on a slot's player (players/slots/pilot_death.h pvehk_now_queue, native_gate_shared_kinds) and
 * event.object (pvehk_objcond_check), slots 3 and 8, planted cues whose handler does what X4's does (event.object = the
 * source's ID, then the object condition's check): a signal on P_3 inside slot 3's scope goes to the plot nobody owns,
 * object form and player form, before X4's call; in both event.object is P_3 (the object form matched on player 1's
 * object, then its event.object became P_3's); the owned cue is not called. Not handed over: player 1's own post, another
 * kind, another slot's scope (counted), off the frame thread, the hook off. With the condition hook off, the object form
 * keeps player 1's object (the 4 Dec audit's gap 2); a check that failed, or one outside the forward, changes nothing. */
static unsigned char tsk_entry_tag;
static unsigned tsk_queued, tsk_queue_seq, tsk_listen_seq;
static void *tsk_queue_event;
static void tsk_queue(void *source, void *event, void *entry, double time, unsigned char flag) {
    (void)source;
    assert(time == 4.5 && flag == 1 && entry == (void *)&tsk_entry_tag);
    tsk_queue_event = event;
    ++tsk_queued;
    tsk_queue_seq = ++tpp_seq;
}
static unsigned char tsk_check_answer = 1;
static unsigned char tsk_check(void *condition, unsigned char *event, void *values, void *context) {
    (void)condition;
    (void)event;
    (void)values;
    (void)context;
    return tsk_check_answer;
}
static uint64_t tsk_seen[8];
static unsigned tsk_seen_n;
static void tsk_listener(void *cue, void *source, double now, unsigned type, void *event) {
    (void)now;
    (void)type;
    (void)event;
    unsigned char *const at = (unsigned char *)cue + PVEHK_CUE_EVENT;
    const uint32_t component = PVEHK_VALUE_COMPONENT;
    uint64_t id = 0;
    memcpy(&id, (unsigned char *)source + 8, 8);
    memcpy(at + 8, &component, 4);
    memcpy(at + 0x10, &id, 8);
    (void)pvehk_objcond_check(NULL, at, NULL, NULL);
    memcpy(&id, at + 0x10, 8);
    if (tsk_seen_n < 8) {
        tsk_seen[tsk_seen_n] = id;
    }
    ++tsk_seen_n;
    tsk_listen_seq = ++tpp_seq;
}
static void test_shared_kinds(void) {
    _Alignas(16) static unsigned char cues[2][0x200], scripts[1][0x80], players[PILOT_SLOTS + 1][0x100],
            event[0x40], other[0x40];
    pslot_slot kept[PILOT_SLOTS + 1];
    memcpy(kept, pslots, sizeof(kept));
    unsigned char *const base = pnat_base, *const first = pslot_p1;
    const unsigned scope_was = pstk_scope_slot;
    const DWORD ui_was = ui_thread;
    const int on_was = pvehk_forward_on, more_was = pvehk_events_more, armed_was = mpp_armed,
              chains_was = pvehk_chains_on;
    void *slot_was = NULL, *signal_was = NULL, *sector_was = NULL;
    unsigned char *const signal_table = X4P(pvehk_now_kinds[0]), *const sector_table =
                                                                         X4P(PVEHK_EVENT_SECTOR);
    memcpy(&slot_was, X4P(SCRIPT_RNG_CUE_VT) + 0x20, 8);
    memcpy(&signal_was, signal_table + 8, 8);
    memcpy(&sector_was, sector_table + 8, 8);
    pnat_base = image;
    ui_thread = GetCurrentThreadId();
    pvehk_forward_on = 1;
    pvehk_events_more = 0;
    pvehk_place_mode = 0;
    pvehk_chains_on = 0;
    mpp_armed = 1;
    mpp_count = 0;
    mpp_once_count = 0;
    mpp_depth = 0;
    mpp_depth1 = 0;
    mpp_first_count = 0;
    mpp_notices_on = 0;
    mpp_generating = 0;
    memset(mpp_active, 0, sizeof(mpp_active));
    mpp_active_open = 0;
    mpp_story_slot = 0;
    for (unsigned k = 0; k <= PILOT_SLOTS; k++) {
        memset(&pslots[k], 0, sizeof(pslots[k]));
    }
    memset(players, 0, sizeof(players));
    {
        const uint64_t p1 = 0x51, p3 = 0x53, p8 = 0x58;
        memcpy(players[TPP_P1] + 8, &p1, 8);
        memcpy(players[3] + 8, &p3, 8);
        memcpy(players[8] + 8, &p8, 8);
    }
    pslot_p1 = players[TPP_P1];
    pslots[3].player = players[3];
    pslots[8].player = players[8];
    tpp_script(scripts[0], "Story_Plot");
    unsigned char *const plot = tpp_cue(cues[0], 0x7500, scripts[0]), *const owned = tpp_cue(cues[1], 0x7501,
                                                                                             scripts[0]);
    mpp_claim_id(4, 0x7501); /* a mission slot 4 accepted */
    tpp_listeners[0] = plot;
    tpp_listeners[1] = owned;
    {
        void *b0 = tpp_listeners, *b1 = tpp_listeners + 2;
        memcpy(tpp_entry + 8, &b0, 8);
        memcpy(tpp_entry + 0x10, &b1, 8);
    }
    {
        void *fn = (void *)tsk_listener;
        memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &fn, 8);
    }
    {
        void *fn = (void *)tpp_type;
        memcpy(signal_table + 8, &fn, 8);
        memcpy(sector_table + 8, &fn, 8);
    }
    pvehk_forward_lookup_test = tpp_lookup;
    pvehk_forward_owner_test = NULL;
    {
        void *vt = signal_table;
        memset(event, 0, sizeof(event));
        memcpy(event, &vt, 8);
    } /* a signal */
    {
        void *vt = sector_table;
        memset(other, 0, sizeof(other));
        memcpy(other, &vt, 8);
    } /* another kind */
    pvehk_now_installed = 1;
    pvehk_objcond_installed = 1;
    pvehk_now_queue_test = tsk_queue;
    pvehk_objcond_check_test = tsk_check;
    pvehk_now_forwarded = pvehk_now_unscoped = pvehk_object_rewritten = 0;
    pvehk_object_event = NULL;
    void *const entry = &tsk_entry_tag;
    /* All four immediate kinds, including the last table entry. */
    {
        unsigned char candidate[8];
        for (unsigned i = 0; i < PVEHK_NOW_KINDS; i++) {
            unsigned char *table = X4P(pvehk_now_kinds[i]);
            memcpy(candidate, &table, 8);
            assert(pvehk_now_kind(candidate));
        }
        memset(candidate, 0, sizeof(candidate));
        assert(!pvehk_now_kind(NULL) && !pvehk_now_kind(candidate) && !pvehk_now_kind(other));
    }
    /* The pin view reconstructs only the part of the call in the requested interval. */
    {
        unsigned char *site = X4P(PVEHK_NOW_SITE);
        const int32_t rel = (int32_t)(X4P(PVEHK_NOW_QUEUE) - (site + 5));
        unsigned char copy[5] = {1, 2, 3, 4, 5};
        assert(!pvehk_now_overlaps(site - 1, 1) && pvehk_now_overlaps(site + 1, 0));
        assert(pvehk_now_overlaps(site + 4, 1) && !pvehk_now_overlaps(site + 5, 1));
        pvehk_now_unpatch_copy(site + 1, copy + 1, 3);
        assert(copy[0] == 1 && !memcmp(copy + 1, &rel, 3) && copy[4] == 5);
    }
    /* slot 3's signal, its scope open: the plot, both forms, before X4's call; event.object is P_3 in both */
    pstk_scope_slot = 3;
    tsk_seen_n = 0;
    tpp_seq = 0;
    tsk_queued = 0;
    pvehk_now_queue(players[3], event, entry, 4.5, 1);
    assert(tsk_seen_n == 2 && tsk_seen[0] == 0x53 && tsk_seen[1] == 0x53 && tsk_queued == 1 &&
           tsk_queue_event == event && tsk_queue_seq > tsk_listen_seq);
    assert(pvehk_now_forwarded == 1 && pvehk_object_rewritten == 1 && !pvehk_object_event &&
           pstk_scope_slot == 3);
    {
        char text[2048];
        const char want[] = " kinds=1/1/1/0/1";
        assert(mpp_status(text, sizeof(text)) > 0 && strstr(text, want));
        assert(pvehk_kinds_status(text, sizeof(want)) == (int)sizeof(want) - 1 && !strcmp(text, want));
        assert(!pvehk_kinds_status(text, sizeof(want) - 1) && !strncmp(text, want, sizeof(want) - 2) &&
               !text[sizeof(want) - 2]);
    }
    /* the object condition did not pass: event.object stays what X4 stored (player 1's object in the object form) */
    tsk_check_answer = 0;
    tsk_seen_n = 0;
    pvehk_now_queue(players[3], event, entry, 4.5, 1);
    assert(tsk_seen_n == 2 && tsk_seen[0] == 0x51 && tsk_seen[1] == 0x53 && pvehk_object_rewritten == 1);
    tsk_check_answer = 1;
    /* not handed over: player 1's own post (X4 delivers it), another kind, another slot's scope (counted) */
    tsk_seen_n = 0;
    tsk_queued = 0;
    pvehk_now_queue(players[TPP_P1], event, entry, 4.5, 1);
    pvehk_now_queue(players[3], other, entry, 4.5, 1);
    pstk_scope_slot = 2;
    pvehk_now_queue(players[3], event, entry, 4.5, 1);
    assert(!tsk_seen_n && tsk_queued == 3 && pvehk_now_forwarded == 2 && pvehk_now_unscoped == 1);
    /* slot 8 in its scope: P_8 */
    pstk_scope_slot = 8;
    pvehk_now_queue(players[8], event, entry, 4.5, 1);
    assert(tsk_seen_n == 2 && tsk_seen[0] == 0x58 && tsk_seen[1] == 0x58 && pvehk_now_forwarded == 3 &&
           pvehk_object_rewritten == 2);
    /* off the frame thread, or the hook off: X4's call alone */
    tsk_seen_n = 0;
    tsk_queued = 0;
    ui_thread = GetCurrentThreadId() + 1;
    pvehk_now_queue(players[8], event, entry, 4.5, 1);
    ui_thread = GetCurrentThreadId();
    pvehk_now_installed = 0;
    pvehk_now_queue(players[8], event, entry, 4.5, 1);
    pvehk_now_installed = 1;
    pvehk_forward_on = 0;
    pvehk_now_queue(players[8], event, entry, 4.5, 1);
    pvehk_forward_on = 1;
    assert(!tsk_seen_n && tsk_queued == 3 && pvehk_now_forwarded == 3);
    /* the condition hook off: the object form keeps player 1's object (gap 2 of the audit) */
    pvehk_objcond_installed = 0;
    pstk_scope_slot = 3;
    pvehk_now_queue(players[3], event, entry, 4.5, 1);
    assert(tsk_seen_n == 2 && tsk_seen[0] == 0x51 && tsk_seen[1] == 0x53 && pvehk_object_rewritten == 2);
    pvehk_objcond_installed = 1;
    /* a check outside the forward's call: X4's answer, nothing changed */
    {
        _Alignas(16) unsigned char at[0x20];
        const uint32_t component = PVEHK_VALUE_COMPONENT;
        const uint64_t p1 = 0x51;
        uint64_t id = 0;
        memset(at, 0, sizeof(at));
        memcpy(at + 8, &component, 4);
        memcpy(at + 0x10, &p1, 8);
        assert(pvehk_objcond_check(NULL, at, NULL, NULL) == 1);
        memcpy(&id, at + 0x10, 8);
        assert(id == 0x51 && pvehk_object_rewritten == 2);
    }
    pvehk_now_installed = 0;
    pvehk_objcond_installed = 0;
    /* Refuse a foreign slot without changing its contents and clear the pending event on teardown. */
    {
        unsigned char *slot = X4P(PVEHK_OBJCOND_VT) + 8 * PVEHK_OBJCOND_SLOT;
        unsigned char *saved = NULL, *current = NULL;
        const char *why = pvehk_kinds_why;
        memcpy(&saved, slot, 8);
        assert(pvehk_objcond_swap(saved, event));
        assert(!pvehk_objcond_swap(other, saved));
        memcpy(&current, slot, 8);
        assert(current == event && pvehk_objcond_swap(event, saved));
        pvehk_object_event = event;
        pvehk_objcond_restore();
        assert(!pvehk_object_event);
        pvehk_forward_on = 0;
        assert(!pvehk_kinds_arm() && !strcmp(pvehk_kinds_why, "forward"));
        pvehk_kinds_why = why;
    }
    pvehk_now_queue_test = NULL;
    pvehk_objcond_check_test = NULL;
    pvehk_now_forwarded = pvehk_now_unscoped = pvehk_object_rewritten = 0;
    memcpy(sector_table + 8, &sector_was, 8);
    memcpy(signal_table + 8, &signal_was, 8);
    memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &slot_was, 8);
    pvehk_forward_lookup_test = NULL;
    pvehk_forward_on = on_was;
    pvehk_events_more = more_was;
    pvehk_chains_on = chains_was;
    memcpy(pslots, kept, sizeof(kept));
    pnat_base = base;
    pslot_p1 = first;
    pstk_scope_slot = scope_was;
    ui_thread = ui_was;
    mpp_count = 0;
    mpp_once_count = 0;
    mpp_armed = armed_was;
    mpp_depth = 0;
    printf("shared kinds: a signal of slot 3's and slot 8's player reaches the plot nobody owns in their scopes before X4's "
           "call, event.object theirs in both forms; player 1's, another kind, another scope, another thread: not; tests PASS\n");
}
/* Validate the scan entry and the ordered post calls against the untouched image. */
static void test_pilot_scan_tables(void) {
    assert(!memcmp(X4P(PVEHK_SCAN), pvehk_scan_head, sizeof(pvehk_scan_head)));
    /* The posts, then the screen test's call of the projection (scan_view.rs; before the posts): X4's
     * call in the body, none sharing bytes; the projection's crosses a 16-byte block, its stub one cell. */
    for (unsigned i = 0; i <= PVEHK_SCAN_POSTS; ++i) {
        const int view = i == PVEHK_SCAN_POSTS;
        const unsigned site = view ? PVEHK_SCAN_VIEW_SITE : pvehk_scan_post_sites[i];
        const unsigned target = view ? PVEHK_SCAN_VIEW_PROJECT : PVEHK_EVENT_POST_NOW;
        assert(site >= PVEHK_SCAN_BODY && site <= PVEHK_SCAN_BODY + PVEHK_SCAN_BODY_SIZE - 5u);
        assert(!i || view || pvehk_scan_post_sites[i - 1] + 5u <= site);
        for (unsigned j = 0; view && j < PVEHK_SCAN_POSTS; ++j) {
            assert(pvehk_scan_post_sites[j] + 5u <= site || site + 5u <= pvehk_scan_post_sites[j]);
        }
        assert(!view || ((site & 15u) > 11u && (PVEHK_SCAN_VIEW_STUB & 31u) == 0));
        const unsigned char *call = X4P(site);
        int32_t rel;
        memcpy(&rel, call + 1, sizeof(rel));
        assert(*call == 0xe8 && X4REL(site + 5u, rel) == target);
    }
    /* Each notice owns one aligned cell on the slots' page. */
    for (unsigned i = 0; i < PVEHK_DID_SITES; ++i) {
        assert((pvehk_did_sites[i].stub & 31u) == 0);
    }
}

/* The pinned image: PostEvent's immediate path ends in the call that is answered (one block, the immediate flag just
 * before it), the four kinds' and the condition's vtables are theirs, the condition's slot 3 is its check, and a cue's
 * signal handler stores event.object as the check reads it; installed and taken back on a copy of the image. */
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
uint32_t x4perf_pipe_events_image_test(int on);
uint32_t x4perf_fight_move_image_test(int on);
#endif
static void test_shared_kinds_native_image(const char *path) {
    unsigned char *const prior = image, *const base = pnat_base, *const page = pslot_page;
    const int on = pvehk_forward_on;
    image = test_pmath_map(path);
    pnat_base = image;
    test_pilot_scan_tables();
    unsigned char *const post_now = X4P(PVEHK_EVENT_POST_NOW);
    const unsigned char *const now_site = X4P(PVEHK_NOW_SITE);
    /* Each immediate event builder must pass its pin on a clean image. A failed immediate pin still
     * permits deferred posts. Change only this test's mapped copy. */
    {
        const int deferred = pvehk_events_on, immediate = pvehk_events_more;
        pvehk_events_on = pvehk_events_more = 0;
        pvehk_events_pins();
        assert(pvehk_events_on && pvehk_events_more);
        post_now[0] ^= 1;
        pvehk_events_pins();
        post_now[0] ^= 1;
        assert(pvehk_events_on && !pvehk_events_more);
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
        /* Our own event queues stand in both functions' entries from the first step on (perf/pipe_events). The poster
         * is armed after them: it must know those jumps as ours. The pins of the shared kinds as well. */
        {
            const unsigned in = x4perf_pipe_events_image_test(1);
            if (in) {
                printf("pipe events on the image: check %u FAILED\n", in);
            }
            assert(!in);
            pvehk_events_on = pvehk_events_more = 0;
            pvehk_events_pins();
            const int posts = pvehk_events_on, at_once = pvehk_events_more;
            const int kinds = hash_ok(X4P(PVEHK_NOW_PIN), PVEHK_NOW_PIN_SIZE, PVEHK_NOW_PIN_SHA);
            /* A foreign write beside our jump stays a refusal. */
            post_now[0] ^= 1;
            pvehk_events_pins();
            post_now[0] ^= 1;
            const int foreign = pvehk_events_more;
            const unsigned out = x4perf_pipe_events_image_test(0);
            assert(posts && at_once && kinds && !foreign && !out);
            puts("MD's events of players 2..N beside our event queues: poster armed, 16 jumps in and out PASS");
        }
        /* The ships' helpers (perf/fight_move) stand in the entries of an attack, a gun's Move and the making of a
         * component: who compares those whole after the first step finds X4's bytes, and a foreign byte beside ours. */
        {
            static const struct {
                unsigned rva, size;
                const char *sha;
            } under[] = {{0x51ff10u, 0x262u, "0bfb19c54e1ced3b5b4bb7ad3de337a7fc8768973700ebeefe816b8734d1a223"},
                         {0x8132d0u, 5713u, "0b79f8f9b390ea52241a6c13375953a9f07f0603febc82958d4213fdea7fe80f"},
                         {0x8e0250u, 10656u, "9b7b76642404e75a04ada6f4178e68447c6e7b60f7ed4078428db1ad0d1804c5"}};
            const unsigned in = x4perf_fight_move_image_test(1);
            if (in) {
                printf("fight move on the image: check %u FAILED\n", in);
            }
            assert(!in);
            for (unsigned i = 0; i < sizeof(under) / sizeof(*under); i++) {
                unsigned char *const entry = X4P(under[i].rva);
                assert(entry[0] == 0xe9 && hash_ok(entry, under[i].size, under[i].sha));
                entry[under[i].size - 1] ^= 1;
                assert(!hash_ok(entry, under[i].size, under[i].sha));
                entry[under[i].size - 1] ^= 1;
            }
            assert(!x4perf_fight_move_image_test(0));
            puts("Pins over the ships' entries beside our jumps: X4's bytes seen, a foreign byte refused PASS");
        }
#endif
        pvehk_events_on = deferred;
        pvehk_events_more = immediate;
    }
    assert(hash_ok(X4P(PVEHK_NOW_PIN), PVEHK_NOW_PIN_SIZE, PVEHK_NOW_PIN_SHA) &&
           hash_ok(X4P(PVEHK_OBJCOND_CHECK), PVEHK_OBJCOND_CHECK_SIZE, PVEHK_OBJCOND_CHECK_SHA));
    {
        int32_t rel;
        memcpy(&rel, now_site + 1, 4);
        assert(now_site[0] == 0xe8 && X4REL(PVEHK_NOW_SITE + 5u, rel) == PVEHK_NOW_QUEUE &&
               ((PVEHK_NOW_SITE + 4u) & ~15u) == (PVEHK_NOW_SITE & ~15u) && PVEHK_NOW_SITE >= PVEHK_NOW_PIN &&
               PVEHK_NOW_SITE + 5u <= PVEHK_NOW_PIN + PVEHK_NOW_PIN_SIZE);
    }
    assert(!memcmp(X4P(0x99a506u), "\xc6\x44\x24\x20\x01",
                   5)); /* mov byte [rsp+0x20],1: the immediate flag of that call */
    {
        static const char *const names[PVEHK_NOW_KINDS + 1] = {
                ".?AVObjectSignalledEvent@U@@",       ".?AVInventoryWaresAddedEvent@U@@",
                ".?AVInventoryWaresRemovedEvent@U@@", ".?AVRelationChangedEvent@U@@",
                ".?AVPlayerInteractionEvent@U@@",     ".?AVObjectEventCondition@Scripts@@"};
        for (unsigned i = 0; i <= PVEHK_NOW_KINDS; i++) {
            const unsigned vt = i < PVEHK_NOW_KINDS ? pvehk_now_kinds[i] : PVEHK_OBJCOND_VT;
            unsigned char *col = NULL;
            memcpy(&col, X4P(vt) - 8, 8);
            uint32_t td = 0;
            memcpy(&td, col + 12, 4);
            assert(!strcmp((const char *)X4P(td) + 16, names[i]));
        }
    }
    {
        void *fn = NULL;
        memcpy(&fn, X4P(PVEHK_OBJCOND_VT) + 8u * PVEHK_OBJCOND_SLOT, 8);
        assert(fn == (void *)X4P(PVEHK_OBJCOND_CHECK));
    }
    /* a signal's handler (cue vtable +0xbb0, 0xcb7590): event.object's ID at the cue's +0x28 (rsi = the source's +8), type 0xa at +0x20 */
    {
        void *fn = NULL;
        memcpy(&fn, X4P(SCRIPT_RNG_CUE_VT) + 0xbb0, 8);
        assert(fn == (void *)X4P(0xcb7590u));
        assert(!memcmp(X4P(0xcb760au), "\x48\x8b\x76\x08", 4) &&
               !memcmp(X4P(0xcb761cu), "\x48\x89\x77\x28", 4) &&
               !memcmp(X4P(0xcb7620u), "\xb8\x0a\x00\x00\x00", 5) &&
               !memcmp(X4P(0xcb763au), "\x89\x47\x20", 3));
    }
    pvehk_now_installed = 0;
    pvehk_objcond_installed = 0;
    pvehk_forward_on = 1;
    pslot_page = pslot_alloc_page();
    assert(pslot_page);
    unsigned char before[PVEHK_NOW_PIN_SIZE];
    memcpy(before, X4P(PVEHK_NOW_PIN), sizeof(before));
    pvehk_now_install();
    assert(pvehk_now_installed);
    /* another module's pin over PostEvent (the view events', the events') reads X4's bytes while the call is ours */
    assert(now_site[0] == 0xe8 && pvehk_now_overlaps(now_site, 1) &&
           !pvehk_now_overlaps(X4P(PVEHK_NOW_SITE + 5u), 8));
    assert(hash_ok(X4P(VEV_POST), VEV_POST_SIZE, VEV_POST_SHA) &&
           hash_ok(post_now, PVEHK_EVENT_POST_NOW_SIZE, PVEHK_EVENT_POST_NOW_SHA));
    {
        unsigned char copy[16];
        memcpy(copy, X4P(PVEHK_NOW_SITE - 4u), 16);
        fp_patch_view(X4P(PVEHK_NOW_SITE - 4u), copy, 16);
        int32_t rel;
        memcpy(&rel, copy + 5, 4);
        assert(copy[4] == 0xe8 && X4REL(PVEHK_NOW_SITE + 5u, rel) == PVEHK_NOW_QUEUE);
    }
    {
        int32_t rel;
        memcpy(&rel, now_site + 1, 4);
        assert(now_site + 5 + rel == pslot_page + PVEHK_NOW_STUB);
    }
    {
        void *to = NULL;
        memcpy(&to, pslot_page + PVEHK_NOW_STUB + 6, 8);
        assert(to == (void *)pvehk_now_queue);
    }
    pvehk_objcond_install();
    assert(pvehk_objcond_installed);
    {
        void *fn = NULL;
        memcpy(&fn, X4P(PVEHK_OBJCOND_VT) + 8u * PVEHK_OBJCOND_SLOT, 8);
        assert(fn == (void *)pvehk_objcond_check);
    }
    pvehk_now_restore();
    pvehk_objcond_restore();
    assert(!pvehk_now_installed && !pvehk_objcond_installed &&
           !memcmp(before, X4P(PVEHK_NOW_PIN), sizeof(before)));
    {
        void *fn = NULL;
        memcpy(&fn, X4P(PVEHK_OBJCOND_VT) + 8u * PVEHK_OBJCOND_SLOT, 8);
        assert(fn == (void *)X4P(PVEHK_OBJCOND_CHECK));
    }
    X4P(PVEHK_OBJCOND_CHECK + 0x10)[0] ^= 1;
    pvehk_objcond_install();
    assert(!pvehk_objcond_installed);
    X4P(PVEHK_OBJCOND_CHECK + 0x10)[0] ^= 1; /* another build */
    VirtualFree(pslot_page, 0, MEM_RELEASE);
    pslot_page = page;
    pvehk_forward_on = on;
    pnat_base = base;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    printf("pinned native image shared kinds verified (the immediate path's call, the four kinds, the condition's check; installed and back)\n");
}
/* The pinned image: the eight posts are PostEvent calls in one block each, behind the three events' builders; the
 * vtables are the three events'; installed and taken back on a copy of the image. */
static void test_pilot_place_native_image(const char *path) {
    unsigned char *const prior = image, *const base = pnat_base, *const page = pslot_page;
    const int on = pvehk_forward_on;
    image = test_pmath_map(path);
    pnat_base = image;
    assert(hash_ok(X4P(PVEHK_PLACE_PIN), PVEHK_PLACE_PIN_SIZE, PVEHK_PLACE_PIN_SHA));
    for (unsigned i = 0; i < PVEHK_PLACE_SITES; i++) {
        const unsigned s = pvehk_place_sites[i];
        int32_t rel;
        memcpy(&rel, X4P(s) + 1, 4);
        assert(X4P(s)[0] == 0xe8 && X4REL(s + 5u, rel) == PVEHK_EVENT_POST_NOW &&
               ((s + 4u) & ~15u) == (s & ~15u) && s >= PVEHK_PLACE_PIN &&
               s + 5u <= PVEHK_PLACE_PIN + PVEHK_PLACE_PIN_SIZE);
    }
    /* each post's event: built from the event's vtable (lea rax/rcx, its vtable) in the lines before it */
    {
        static const unsigned vt_at[PVEHK_PLACE_SITES] = {0x6cf12eu, 0x6cf1bdu, 0x6cf26cu, 0x6cef2eu,
                                                          0x6cefbdu, 0x6cf06cu, 0x6cedb8u, 0x6cee80u};
        static const unsigned vt_is[PVEHK_PLACE_SITES] = {
                PVEHK_EVENT_CLUSTER, PVEHK_EVENT_SECTOR, PVEHK_EVENT_ZONE,   PVEHK_EVENT_CLUSTER,
                PVEHK_EVENT_SECTOR,  PVEHK_EVENT_ZONE,   PVEHK_EVENT_SECTOR, PVEHK_EVENT_ZONE};
        for (unsigned i = 0; i < PVEHK_PLACE_SITES; i++) {
            int32_t rel;
            assert(X4P(vt_at[i])[0] == 0x48 && X4P(vt_at[i] + 1)[0] == 0x8d);
            memcpy(&rel, X4P(vt_at[i]) + 3, 4);
            assert(X4REL(vt_at[i] + 7u, rel) == vt_is[i] && vt_at[i] < pvehk_place_sites[i] &&
                   pvehk_place_sites[i] - vt_at[i] < 0x80u);
        }
    }
    {
        static const char *const names[3] = {".?AVChangedSectorEvent@U@@", ".?AVChangedZoneEvent@U@@",
                                             ".?AVChangedClusterEvent@U@@"};
        static const unsigned vts[3] = {PVEHK_EVENT_SECTOR, PVEHK_EVENT_ZONE, PVEHK_EVENT_CLUSTER};
        for (unsigned i = 0; i < 3; i++) {
            unsigned char *col = NULL;
            memcpy(&col, X4P(vts[i]) - 8, 8);
            uint32_t td = 0;
            memcpy(&td, col + 12, 4);
            assert(!strcmp((const char *)X4P(td) + 16, names[i]));
        }
    }
    assert(!pvehk_place_installed);
    pvehk_forward_on = 1;
    pslot_page = pslot_alloc_page();
    assert(pslot_page);
    unsigned char before[PVEHK_PLACE_PIN_SIZE];
    memcpy(before, X4P(PVEHK_PLACE_PIN), sizeof(before));
    pvehk_place_install();
    assert(pvehk_place_installed);
    for (unsigned i = 0; i < PVEHK_PLACE_SITES; i++) {
        int32_t rel;
        memcpy(&rel, X4P(pvehk_place_sites[i]) + 1, 4);
        assert(X4P(pvehk_place_sites[i]) + 5 + rel == pslot_page + PVEHK_PLACE_STUB);
    }
    {
        void *to = NULL;
        memcpy(&to, pslot_page + PVEHK_PLACE_STUB + 6, 8);
        assert(to == (void *)pvehk_place_post);
    }
    pvehk_place_restore();
    assert(!pvehk_place_installed && !memcmp(before, X4P(PVEHK_PLACE_PIN), sizeof(before)));
    X4P(PVEHK_PLACE_PIN + 0x10)[0] ^= 1;
    pvehk_place_install();
    assert(!pvehk_place_installed);
    X4P(PVEHK_PLACE_PIN + 0x10)[0] ^= 1; /* another build: X4's posts */
    VirtualFree(pslot_page, 0, MEM_RELEASE);
    pslot_page = page;
    pvehk_forward_on = on;
    pnat_base = base;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    printf("pinned native image place events verified (the eight posts and their events, installed and back)\n");
}

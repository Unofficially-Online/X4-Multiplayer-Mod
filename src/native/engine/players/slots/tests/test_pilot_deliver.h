/* A due event of a slot's player (players/slots/pilot_death.h): what the delivery answers for the scope,
 * and that an event delivered while the slot's scope is open already is forwarded to the cues nobody owns
 * like any other. */
static struct {
    unsigned calls;
    unsigned owner;
    unsigned type;
} test_pdl = {0, 0, 77u};
#define test_pdl_calls test_pdl.calls
static void *test_pdl_sources[4];
static unsigned char test_pdl_entry[0x18];
static unsigned test_pdl_type(void *event) {
    (void)event;
    return test_pdl.type;
}
static void test_pdl_listener(void *cue, void *source, double now, unsigned type, void *event) {
    (void)cue;
    (void)now;
    (void)event;
    assert(type == test_pdl.type);
    if (test_pdl_calls < 4) {
        test_pdl_sources[test_pdl_calls] = source;
    }
    ++test_pdl_calls;
}
static unsigned char *test_pdl_lookup(void *source, unsigned type) {
    (void)source;
    assert(type == test_pdl.type);
    return test_pdl_entry;
}
static unsigned test_pdl_owner(const unsigned char *cue) {
    (void)cue;
    return test_pdl.owner;
}
/* The listeners of player 1's object and of the slot's player, as the due pass asks for them. */
static unsigned char *test_pdl_first, *test_pdl_first_entry, *test_pdl_own_entry;
static unsigned char *test_pdl_lookup_due(void *source, unsigned type) {
    (void)type;
    return source == test_pdl_first ? test_pdl_first_entry : test_pdl_own_entry;
}
/* TradeCompletedEvent post-delivery tests (co-op fan-out, split-company isolation, continue/hot-join). */
static int test_pdl_coop_flag;
static int test_pdl_trade_coop(unsigned k) {
    return k == 2 ? test_pdl_coop_flag : 0;
}
static unsigned char *test_pdl_trade_p1, *test_pdl_trade_p2;
static unsigned char *test_pdl_trade_p1_entry, *test_pdl_trade_p2_entry;
static unsigned char *test_pdl_trade_lookup(void *source, unsigned type) {
    if (type != test_pdl.type) {
        return NULL;
    }
    if (source == test_pdl_trade_p1) {
        return test_pdl_trade_p1_entry;
    }
    if (source == test_pdl_trade_p2) {
        return test_pdl_trade_p2_entry;
    }
    return NULL;
}
static void *test_pdl_trade_cue1, *test_pdl_trade_cue2, *test_pdl_trade_cue0;
static unsigned test_pdl_trade_owner(const unsigned char *cue) {
    if (cue == test_pdl_trade_cue1) {
        return 1u;
    }
    if (cue == test_pdl_trade_cue2) {
        return 2u;
    }
    return 0u;
}
static void *test_pdl_trade_cues_hit[8];
static unsigned test_pdl_trade_hits;
static void test_pdl_trade_listener(void *cue, void *source, double now, unsigned type, void *event) {
    (void)now;
    (void)event;
    assert(type == test_pdl.type);
    if (test_pdl_trade_hits < 8) {
        test_pdl_trade_cues_hit[test_pdl_trade_hits] = cue;
        if (test_pdl_trade_hits < 4) {
            test_pdl_sources[test_pdl_trade_hits] = source;
        }
    }
    ++test_pdl_trade_hits;
}
static void test_pilot_deliver(void) {
    static unsigned char p1[0x40], p2[0x40], other[0x40];
    static void *event_vt[2], *event[4], *cue[6], *listeners[PVEHK_FWD_MAX + 1];
    const pslot_slot kept = pslots[2];
    unsigned char *const base = pnat_base, *const first = pslot_p1;
    const unsigned scope_was = pstk_scope_slot;
    const int more = pvehk_events_more, on = pvehk_forward_on;
    void *slot_was = NULL;
    memcpy(&slot_was, X4P(SCRIPT_RNG_CUE_VT) + 0x20, 8);
    const LONG64 inside = pvehk_delivered_inside, unseated = pvehk_delivered_unseated;
    pnat_base = image;
    pslot_p1 = p1;
    memset(&pslots[2], 0, sizeof(pslots[2]));
    pslots[2].player = p2;
    pvehk_events_more = 1;
    pstk_scope_slot = 0;
    /* No image clears both pin groups. An unarmed event pass refuses lookup before a page is needed. */
    {
        const int was_on = pvehk_events_on, installed = pvehk_due_installed;
        const char *why = pvehk_due_why;
        const LONG armed = InterlockedExchange(&event_order_armed, 0);
        pnat_base = NULL;
        pvehk_events_on = 1;
        pvehk_events_pins();
        assert(!pvehk_events_on && !pvehk_events_more && !pvehk_deliver_enter(p2));
        pvehk_due_installed = 0;
        pvehk_due_install();
        assert(!pvehk_due_installed && !strcmp(pvehk_due_why, "event_order"));
        InterlockedExchange(&event_order_armed, armed);
        pvehk_due_installed = installed;
        pvehk_due_why = why;
        pvehk_events_more = 1;
        pvehk_events_on = was_on;
        pnat_base = image;
    }
    /* Nobody's player; a slot that is not in its seat: no scope, nothing forwarded. */
    assert(!pvehk_deliver_enter(other) && !pvehk_deliver_enter(NULL) && pvehk_delivered_unseated == unseated);
    assert(!pvehk_deliver_enter(p2) && pvehk_delivered_unseated == unseated + 1);
    /* Its scope is open already: minus the slot, and there is nothing to leave. */
    pslots[2].seated = 1;
    {
        const LONG64 plain = pvehk_delivered_plain, refused = pslots[2].refused;
        assert(!pvehk_deliver_enter(p2) && pvehk_delivered_plain == plain + 1);
        assert(pslots[2].refused == refused + 1 && !pstk_scope_slot);
        InterlockedExchange64(&pvehk_delivered_plain, plain);
    }
    pstk_scope_slot = 2;
    assert(pvehk_deliver_enter(p2) == -2 && pvehk_delivered_inside == inside + 1);
    pvehk_deliver_leave(-2);
    assert(pstk_scope_slot == 2);
    /* Forwarded with that answer: the cue nobody owns is called for player 1's object and for the slot's
     * player. */
    event_vt[1] = (void *)test_pdl_type;
    event[0] = event_vt;
    cue[0] = X4P(SCRIPT_RNG_CUE_VT);
    {
        void *fn = (void *)test_pdl_listener;
        memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &fn, 8);
    }
    listeners[0] = cue;
    {
        void *begin = listeners, *end = listeners + 1;
        memcpy(test_pdl_entry + 8, &begin, 8);
        memcpy(test_pdl_entry + 0x10, &end, 8);
    }
    pvehk_forward_lookup_test = test_pdl_lookup;
    pvehk_forward_owner_test = test_pdl_owner;
    pvehk_forward_on = 1;
    test_pdl_calls = 0;
    pvehk_deliver_forward(-2, event, 1.0);
    assert(test_pdl_calls == 2 && test_pdl_sources[0] == p1 && test_pdl_sources[1] == p2);
    pvehk_deliver_forward(2, event, 1.0);
    assert(test_pdl_calls == 4);
    pvehk_deliver_forward(0, event, 1.0);
    pvehk_deliver_forward(-1, event, 1.0);
    assert(test_pdl_calls == 4);
    /* SignalUnlock{Failed,Finished,Impossible,Started} (0x1b0..0x1b3): MD's handlers ignore source,
     * so forwarding delivers once (own player only), never twice on the same tick (Issue #38 Bug 2). */
    for (unsigned kind = 0x1b0u; kind <= 0x1b3u; kind++) {
        test_pdl.type = kind;
        test_pdl_calls = 0;
        pvehk_forward(2, (unsigned char *)event, 1.0);
        assert(test_pdl_calls == 1 && test_pdl_sources[0] == p2);
    }
    test_pdl.type = 77u;
    test_pdl_calls = 4;
    /* Count a full snapshot only once. Null listeners count toward its limit without dispatching. */
    {
        const LONG64 over = pvehk_forward_over, events = pvehk_forward_events, calls = pvehk_forward_calls;
        const unsigned outer = pvehk_forward_slot;
        unsigned char *end = NULL;
        memcpy(&end, test_pdl_entry + 16, 8);
        listeners[PVEHK_FWD_MAX - 1] = cue;
        listeners[PVEHK_FWD_MAX] = cue;
        pvehk_forward_slot = 3;
        test_pdl_calls = 0;
        for (unsigned extra = 0; extra < 2; extra++) {
            const uintptr_t until = (uintptr_t)(listeners + PVEHK_FWD_MAX + extra);
            memcpy(test_pdl_entry + 16, &until, 8);
            pvehk_deliver_forward(-2, event, 1.0);
            assert(test_pdl_calls == 4 * (extra + 1) && pvehk_forward_over == over + extra);
            assert(pvehk_forward_events == events + extra + 1 && pvehk_forward_slot == 3);
        }
        assert(pvehk_forward_calls == calls + 4);
        listeners[PVEHK_FWD_MAX - 1] = listeners[PVEHK_FWD_MAX] = NULL;
        memcpy(test_pdl_entry + 16, &end, 8);
        pvehk_forward_slot = outer;
        InterlockedExchange64(&pvehk_forward_over, over);
        InterlockedExchange64(&pvehk_forward_events, events);
        InterlockedExchange64(&pvehk_forward_calls, calls);
        test_pdl_calls = 4;
    }
    /* A missing explicit twin uses the slot's player only for the first player's own event. */
    {
        const int installed = pvehk_objcond_installed;
        unsigned char *const outer_event = pvehk_object_event;
        const uint64_t from = pvehk_object_from, to = pvehk_object_to;
        const uint64_t one = 401, two = 402;
        unsigned char record[PVEHK_CUE_EVENT + 8] = {0};
        pvehk_objcond_installed = 1;
        memcpy(p1 + 8, &one, 8);
        memcpy(p2 + 8, &two, 8);
        pvehk_object_aim(2, record, p1, NULL);
        assert(pvehk_object_event == record + PVEHK_CUE_EVENT && pvehk_object_from == one &&
               pvehk_object_to == two);
        pvehk_object_aim(2, record, other, NULL);
        assert(!pvehk_object_event && !pvehk_object_from && !pvehk_object_to);
        pvehk_object_aim(2, record, p2, p1);
        assert(pvehk_object_from == two && pvehk_object_to == one);
        pvehk_object_aim(2, record, p1, p1);
        assert(!pvehk_object_event && !pvehk_object_from && !pvehk_object_to);
        memset(p1 + 8, 0, 8);
        memset(p2 + 8, 0, 8);
        pvehk_objcond_installed = installed;
        pvehk_object_event = outer_event;
        pvehk_object_from = from;
        pvehk_object_to = to;
    }
    /* A UI event (by its class) is handed to the cue once, as the slot's player's. */
    {
        static void *ui_event[4];
        void *ui_vt = X4P(PVEHK_FWD_UI_EVENT), *type_was = NULL;
        memcpy(&type_was, X4P(PVEHK_FWD_UI_EVENT) + 8, 8);
        {
            void *fn = (void *)test_pdl_type;
            memcpy(X4P(PVEHK_FWD_UI_EVENT) + 8, &fn, 8);
        }
        ui_event[0] = ui_vt;
        test_pdl_calls = 0;
        pvehk_deliver_forward(2, ui_event, 1.0);
        assert(test_pdl_calls == 1 && test_pdl_sources[0] == p2);
        memcpy(X4P(PVEHK_FWD_UI_EVENT) + 8, &type_was, 8);
        test_pdl_calls = 4;
    }
    /* So is a player-owned object's attack (its MD handler names no source either). */
    {
        static void *owned_event[6];
        void *owned_vt = X4P(PVEHK_FWD_OWNED_ATTACK_EVENT), *type_was = NULL;
        memcpy(&type_was, X4P(PVEHK_FWD_OWNED_ATTACK_EVENT) + 8, 8);
        {
            void *fn = (void *)test_pdl_type;
            memcpy(X4P(PVEHK_FWD_OWNED_ATTACK_EVENT) + 8, &fn, 8);
        }
        owned_event[0] = owned_vt;
        test_pdl_calls = 0;
        pvehk_deliver_forward(2, owned_event, 1.0);
        assert(test_pdl_calls == 1 && test_pdl_sources[0] == p2);
        memcpy(X4P(PVEHK_FWD_OWNED_ATTACK_EVENT) + 8, &type_was, 8);
        test_pdl_calls = 4;
    }
#include "x4/pilot_death/test_answer.h"
    /* The due pass's question about a slot's player: nobody on it listens and player 1's object has
     * listeners of the type: an entry that is not empty, with nothing behind it; counted. Everything else
     * is X4's answer. */
    {
        static unsigned char own[0x30], empty[0x30];
        const LONG64 batched = pvehk_due_batched;
        void *a = own, *b = own + 8, *behind = (void *)0x1234;
        memset(own, 0, sizeof(own));
        memcpy(own + 8, &a, 8);
        memcpy(own + 0x10, &b, 8); /* one listener */
        memset(empty, 0, sizeof(empty));
        memcpy(empty + 0x20, &behind, 8); /* none, something behind */
        pvehk_forward_lookup_test = test_pdl_lookup_due;
        test_pdl_first = p1;
        test_pdl_first_entry = test_pdl_entry;
        test_pdl_own_entry = NULL;
        assert(sizeof(pvehk_due_fake) == 0x30 && ((uintptr_t)pvehk_due_fake & 15u) == 0);
        memset(pvehk_due_fake, 1, sizeof(pvehk_due_fake));
        unsigned char *got = pvehk_due_lookup(p2, 77u, 0);
        unsigned char *begin = NULL, *end = NULL;
        assert(got == pvehk_due_fake);
        memcpy(&begin, got + 8, 8);
        memcpy(&end, got + 16, 8);
        assert(begin == pvehk_due_fake && end == begin + 8 && !got[0] && !got[sizeof(pvehk_due_fake) - 1]);
        assert(got == pvehk_due_fake && pvehk_due_batched == batched + 1 && !pvehk_due_none(got) &&
               !*(void **)(got + 0x20));
        test_pdl_own_entry = empty;
        got = pvehk_due_lookup(p2, 77u, 0);
        assert(got == pvehk_due_fake && pvehk_due_batched == batched + 2 && *(void **)(got + 0x20) == behind);
        test_pdl_own_entry = own;
        assert(pvehk_due_lookup(p2, 77u, 0) == own &&
               pvehk_due_batched == batched + 2); /* it listens itself */
        test_pdl_own_entry = NULL;
        test_pdl_first_entry = NULL;
        assert(!pvehk_due_lookup(p2, 77u, 0));
        test_pdl_first_entry = empty;
        assert(!pvehk_due_lookup(p2, 77u, 0)); /* nobody to hear it */
        test_pdl_first_entry = test_pdl_entry;
        pslots[2].seated = 0;
        assert(!pvehk_due_lookup(p2, 77u, 0));
        pslots[2].seated = 1; /* not in its seat */
        assert(!pvehk_due_lookup(other, 77u, 0) &&
               pvehk_due_lookup(p1, 77u, 0) == test_pdl_entry); /* not a slot's player */
        pvehk_forward_on = 0;
        assert(!pvehk_due_lookup(p2, 77u, 0));
        pvehk_forward_on = 1;
        assert(pvehk_due_batched == batched + 2);
        InterlockedExchange64(&pvehk_due_batched, batched);
    }
    /* TradeCompletedEvent (0x1f2) post-delivery: co-op fan-out, split-company isolation, and save/continue
     * recovery. */
    {
        static unsigned char p1_ent[0x30], p2_ent[0x30];
        static void *cue0[6], *cue1[6], *cue2[6], *p1_list[3], *p2_list[2];
        const unsigned type_was = test_pdl.type;
        void *fn = (void *)test_pdl_trade_listener;
        memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &fn, 8);
        cue0[0] = cue1[0] = cue2[0] = X4P(SCRIPT_RNG_CUE_VT);
        test_pdl_trade_cue0 = cue0;
        test_pdl_trade_cue1 = cue1;
        test_pdl_trade_cue2 = cue2;
        test_pdl_trade_p1 = p1;
        test_pdl_trade_p2 = p2;
        p1_list[0] = cue0; /* unowned (e.g. notifications.xml) */
        p1_list[1] = cue1; /* slot 1 owned (RML_LargeSupply) */
        p2_list[0] = cue2; /* slot 2 owned (RML_LargeSupply on P_2) */
        memset(p1_ent, 0, sizeof(p1_ent));
        memset(p2_ent, 0, sizeof(p2_ent));
        {
            void *b1 = p1_list, *e1 = p1_list + 2, *b2 = p2_list, *e2 = p2_list + 1;
            memcpy(p1_ent + 8, &b1, 8);
            memcpy(p1_ent + 0x10, &e1, 8);
            memcpy(p2_ent + 8, &b2, 8);
            memcpy(p2_ent + 0x10, &e2, 8);
        }
        test_pdl_trade_p1_entry = p1_ent;
        test_pdl_trade_p2_entry = p2_ent;
        pvehk_forward_lookup_test = test_pdl_trade_lookup;
        pvehk_forward_owner_test = test_pdl_trade_owner;
        pvehk_trade_coop_test = test_pdl_trade_coop;
        pvehk_forward_on = 1;
        pslots[2].seated = 1;
        test_pdl.type = 0x1f2u;

        /* Co-op: P1 / subordinate freighter trade (source=p1) fans out to P2's listener on p2. */
        test_pdl_coop_flag = 1;
        test_pdl_trade_hits = 0;
        pvehk_deliver_after(p1, event, 2.0);
        assert(test_pdl_trade_hits == 1 && test_pdl_trade_cues_hit[0] == cue2 && test_pdl_sources[0] == p2);

        /* Co-op: P2's piloted ship trade (source=p2) fans out to slot 1's owned cue (cue1), NOT unowned
         * cue0. */
        test_pdl_trade_hits = 0;
        pvehk_deliver_after(p2, event, 2.0);
        assert(test_pdl_trade_hits == 1 && test_pdl_trade_cues_hit[0] == cue1 && test_pdl_sources[0] == p1);

        /* A shared company's library notices (research unlocked, production started, finished, cancelled,
         * blueprint added) go the same way: player 1 is told, player 2's own step hears it as player 2. */
        for (unsigned i = 0; i < RSCH_NOTICES; i++) {
            const LONG64 b = pvehk_due_batched;
            test_pdl.type = rsch_notices[i].type;
            test_pdl_trade_hits = 0;
            pvehk_deliver_after(p1, event, 2.0);
            assert(test_pdl_trade_hits == 1 && test_pdl_trade_cues_hit[0] == cue2 &&
                   test_pdl_sources[0] == p2);
            test_pdl_trade_p1_entry =
                    NULL; /* nobody of player 1's waits for it: X4 must deliver it all the same */
            assert(pvehk_due_lookup(p1, rsch_notices[i].type, 0) == pvehk_due_fake &&
                   pvehk_due_batched == b + 1);
            test_pdl_trade_p1_entry = p1_ent;
            test_pdl_coop_flag = 0; /* a company each: player 1's research is player 1's */
            test_pdl_trade_hits = 0;
            pvehk_deliver_after(p1, event, 2.0);
            assert(test_pdl_trade_hits == 0 && pvehk_due_lookup(p1, rsch_notices[i].type, 0) == p1_ent);
            test_pdl_coop_flag = 1;
            InterlockedExchange64(&pvehk_due_batched, b);
        }
        test_pdl.type = 0x1f2u;

        /* Split-company: P1 trade (source=p1) does NOT credit P2; P2 trade (source=p2) does NOT credit P1. */
        test_pdl_coop_flag = 0;
        test_pdl_trade_hits = 0;
        pvehk_deliver_after(p1, event, 2.0);
        assert(test_pdl_trade_hits == 0);
        pvehk_deliver_after(p2, event, 2.0);
        assert(test_pdl_trade_hits == 0);

        /* Split-company continue/hot-join: P2's owned cue (cue2) left on p1 (not on p2) still fires ONCE
         * for P2, while slot 1's cue1 is untouched. */
        p1_list[0] = cue1;
        p1_list[1] = cue2;
        test_pdl_trade_p2_entry = NULL;
        test_pdl_trade_hits = 0;
        pvehk_deliver_after(p2, event, 2.0);
        assert(test_pdl_trade_hits == 1 && test_pdl_trade_cues_hit[0] == cue2 && test_pdl_sources[0] == p2);

        /* Co-op due lookup: p1 has no TradeCompletedEvent listeners, seated co-op p2 does -> batch fake. */
        {
            const LONG64 b = pvehk_due_batched;
            test_pdl_coop_flag = 1;
            test_pdl_trade_p1_entry = NULL;
            test_pdl_trade_p2_entry = p2_ent;
            assert(pvehk_due_lookup(p1, 0x1f2u, 0) == pvehk_due_fake && pvehk_due_batched == b + 1);
            test_pdl_coop_flag = 0;
            assert(!pvehk_due_lookup(p1, 0x1f2u, 0));
            InterlockedExchange64(&pvehk_due_batched, b);
        }

        /* Non-trade event is a no-op. */
        test_pdl_coop_flag = 1;
        test_pdl.type = 77u;
        test_pdl_trade_hits = 0;
        pvehk_deliver_after(p1, event, 2.0);
        assert(test_pdl_trade_hits == 0);

        pvehk_trade_coop_test = NULL;
        test_pdl.type = type_was;
        fn = (void *)test_pdl_listener;
        memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &fn, 8);
    }
    {
        const int chains = pvehk_chains_on;
        const LONG64 calls = pvehk_chain_calls;
        pnat_base = NULL;
        assert(!pvehk_forward_arm() && !pvehk_forward_on);
        assert(!pvehk_chains_arm() && pvehk_chains_on == chains && pvehk_chain_calls == calls);
        pnat_base = image;
    }
    pvehk_forward_lookup_test = NULL;
    pvehk_forward_owner_test = NULL;
    pvehk_forward_on = on;
    pvehk_events_more = more;
    memcpy(X4P(SCRIPT_RNG_CUE_VT) + 0x20, &slot_was, 8);
    pslots[2] = kept;
    pnat_base = base;
    pslot_p1 = first;
    pstk_scope_slot = scope_was;
    InterlockedExchange64(&pvehk_delivered_inside, inside);
    InterlockedExchange64(&pvehk_delivered_unseated, unseated);
    printf("pilot deliver scope answers, forward and due lookup tests PASS\n");
}

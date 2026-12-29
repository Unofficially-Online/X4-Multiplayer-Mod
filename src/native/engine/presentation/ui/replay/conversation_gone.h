/* Conversation gone: the talk of a player who left the game ends.
 * X4 has one conversation for the world (presentation/ui/replay/conversation_owner.h). When it waits for a
 * choice or for the menu it opened and its player is gone, it waited for ever, and nobody else could talk to
 * anybody. It is cancelled as the player's own Escape does, at the same step on every PC.
 * Turn off: native_gate_conversation_gone=false (default on).
 * History: docs/native/history/conversation_owner.md, "The talk of a player who left" */

/* Entry points (UI thread, the probe's frame):
 *   cgone_frame(tick)    lua_conversation_gone_frame, before conversation_owner's frame: the slot whose talk
 *                        was cancelled now, else 0
 *   cgone_status()       lua_conversation_gone_status: CONVERSATION_GONE */

#define CGONE_CANCEL 0x1179b10u /* ConversationManager::CancelConversation(manager, force) */
#define CGONE_ESCAPE 0x1a7      /* the manager's byte: its player may leave the talk (a script's word) */
#define CGONE_CHOICE 5          /* the manager's states that only the player ends: a choice, */
#define CGONE_MENU 6            /* or the menu the conversation opened */
#define CGONE_AGAIN 30u         /* steps until the next try, when X4 goes on to another choice */
typedef unsigned char (*cgone_cancel_fn)(void *manager, unsigned char force);

static uint64_t cgone_next; /* no try before this step */
static unsigned cgone_last; /* the slot of the last one */
static volatile LONG64 cgone_ended, cgone_refused, cgone_forbade;
/* Tests replace them. */
static int (*cgone_state)(int *, int *) = uimis_conv_state;
static cgone_cancel_fn cgone_cancel_test;
static unsigned char *cgone_manager_test;

/* Whose talk it is: its owner's, without one player 1's (a script started it). Rows of a player who is gone
 * end at one step on every PC (players/input/pilot_inputs/presence.h). */
static unsigned cgone_whose(uint64_t tick) {
    const unsigned owner = cvo_owner_now(), slot = owner ? owner : 1u;
    return pilot_slot_silent(slot, tick, pilot_delay) ? slot : 0;
}
/* In its player's scope, as its own Escape; without one the events still reach their scripts as that player's
 * (conversation_owner's dispatch). A story forbids some talks the Escape: X4 has no way out of them then, and a
 * forced cancel sends the choice made last once more, with all the story gives or takes for it. Nobody is there
 * any more, so the Escape is allowed first, as the scripts' own action does it; X4 leaves by its cancel section. */
static int cgone_cancel(unsigned slot) {
    unsigned char *manager =
            cgone_manager_test ? cgone_manager_test : uimis_manager(UIMIS_CONVERSATION_MANAGER);
    if (!manager || (!cgone_cancel_test && !image)) {
        return 0;
    }
    if (!manager[CGONE_ESCAPE]) {
        manager[CGONE_ESCAPE] = 1;
        InterlockedIncrement64(&cgone_forbade);
    }
    const cgone_cancel_fn cancel =
            cgone_cancel_test ? cgone_cancel_test : (cgone_cancel_fn)(void *)X4P(CGONE_CANCEL);
    const int scoped = slot >= 2 && mpp_call_enter(slot), done = cancel(manager, 1);
    return (!scoped || mpp_call_leave(slot)) && done;
}
static unsigned cgone_frame(uint64_t tick) {
    int state = -1, current = 0;
    if (tick < cgone_next && cgone_next - tick <= CGONE_AGAIN) {
        return 0;
    }
    if (!cgone_state(&state, &current) || !current || (state != CGONE_CHOICE && state != CGONE_MENU)) {
        return 0;
    }
    const unsigned slot = cgone_whose(tick);
    if (!slot) {
        return 0;
    }
    cgone_next = tick + CGONE_AGAIN;
    cgone_last = slot;
    InterlockedIncrement64(cgone_cancel(slot) ? &cgone_ended : &cgone_refused);
    return slot;
}
static int cgone_status(char *out, size_t cap) {
    status_row row = status_begin(out, cap);
    status_i64(&row, "ended", cgone_ended);
    status_i64(&row, "refused", cgone_refused);
    status_i64(&row, "forbade", cgone_forbade);
    status_uint(&row, "last", cgone_last);
    return status_end(&row);
}

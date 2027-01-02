/* A conversation's owner slot (presentation/ui/replay/conversation_owner.h) on stand-ins: taking (idle and free only), who may answer,
 * the release (idle again after it left idle, or the grace when the start never took), the dispatch wrapper (no owner
 * and slot 1: X4's own; an owner inside its own scope: the generation opened and closed; an owner without a scope to
 * enter: X4's own, counted), the four vtable slots swapped on a private region and put back, the join state. On the
 * pinned image: the four vtables' type and dispatch entries. */
static int tcvo_state_value = 1, tcvo_current_value;
static int tcvo_state(int *state, int *current) {
    *state = tcvo_state_value;
    *current = tcvo_current_value;
    return 1;
}
static unsigned tcvo_calls, tcvo_generating_seen, tcvo_scope_seen, tcvo_event_seen;
static uint64_t tcvo_original(void *e, void *l, void *s, double t) {
    (void)e;
    (void)l;
    (void)s;
    ++tcvo_calls;
    tcvo_generating_seen = mpp_generating;
    tcvo_scope_seen = pstk_scope_slot;
    tcvo_event_seen = cvo_event_slot_now();
    return (uint64_t)t + 7u;
}
/* A manager whose request vector grows only when the stand-in action queues a start. */
static struct {
    unsigned char data[512];
    int queue;
} tcvo_requests;

static unsigned char *tcvo_manager(void) {
    return tcvo_requests.data;
}

static uint64_t tcvo_execute(void *action, void *state, void *frame) {
    (void)action;
    (void)state;
    (void)frame;
    if (tcvo_requests.queue) {
        const uintptr_t end = cvo_queue_end(tcvo_manager()) + 64;
        memcpy(tcvo_manager() + CVO_START_QUEUE + sizeof(end), &end, sizeof(end));
    }
    return 99;
}

static void tcvo_queue_frame(unsigned k, unsigned expected) {
    pstk_scope_slot = k >= 2 ? k : 0;
    mpp_depth = k >= 2;
    mpp_depth1 = k == 1;
    assert(cvo_start_execute(NULL, NULL, NULL) == 99 && cvo_md_pending == expected);
    pstk_scope_slot = mpp_depth = mpp_depth1 = 0;
}

static void tcvo_queued_starts(void) {
    cvo_execute_fn original = cvo_start_original;
    unsigned char *(*manager)(void) = cvo_manager;
    const LONG64 queued = cvo_md_queued, md = cvo_md_taken;
    char text[1024], want[64];
    cvo_start_original = tcvo_execute;
    cvo_manager = tcvo_manager;
    memset(&tcvo_requests, 0, sizeof(tcvo_requests));
    cvo_md_pending = 0;
    tcvo_queue_frame(2, 0);
    assert(cvo_md_queued == queued);
    tcvo_requests.queue = 1;
    tcvo_queue_frame(2, 2);
    assert(cvo_md_pending_tick == 4242 && cvo_md_queued == queued + 1);
    stats.issued = 4242 + CVO_MD_PENDING;
    assert(cvo_wrappers[1](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner && cvo_md_pending == 2);
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && cvo_owner == 2 && !cvo_md_pending);
    assert(cvo_md_taken == md + 1 && cvo_may(2) && !cvo_may(1));
    cvo_owner = 0;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner);
    stats.issued = 5000;
    tcvo_queue_frame(3, 3);
    tcvo_queue_frame(1, 0);
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner);
    tcvo_queue_frame(3, 3);
    tcvo_queue_frame(0, 0);
    tcvo_queue_frame(3, 3);
    stats.issued = 5000 + CVO_MD_PENDING + 1;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner);
    stats.issued = 5001;
    cvo_owner = 4;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && cvo_owner == 4);
    cvo_owner = cvo_armed = cvo_md_pending = 0;
    tcvo_queue_frame(2, 0);
    cvo_armed = 1;
    cvo_manager = NULL;
    tcvo_queue_frame(2, 0);
    snprintf(want, sizeof(want), " md=%lld/%lld", (long long)(md + 1), (long long)(queued + 4));
    cvo_start_installed = 1;
    assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, want));
    cvo_start_installed = 0;
    assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, "/-"));
    cvo_start_original = original;
    cvo_manager = manager;
    cvo_md_pending = tcvo_requests.queue = 0;
}

/* X4MP_TALK_WAITS: a line of waiting talks as X4 keeps it, the next one first. */
static struct {
    uint64_t line[CVO_WAIT_LINE][CVO_WAIT_STRIDE / 8u];
    unsigned count, person;
    int first; /* the new talk goes before the others */
} tcvo_line;

static void tcvo_line_set(void) {
    const uintptr_t span[2] = {(uintptr_t)tcvo_line.line, (uintptr_t)tcvo_line.line[tcvo_line.count]};
    memcpy(tcvo_manager() + CVO_START_QUEUE, span, sizeof(span));
}
static uint64_t tcvo_line_execute(void *action, void *state, void *frame) {
    (void)action;
    (void)state;
    (void)frame;
    const unsigned at = tcvo_line.first ? 0 : tcvo_line.count;
    memmove(tcvo_line.line[at + 1u], tcvo_line.line[at], (tcvo_line.count - at) * sizeof(tcvo_line.line[0]));
    memset(tcvo_line.line[at], (int)(++tcvo_line.count), sizeof(tcvo_line.line[0]));
    const uint64_t who[3] = {17, tcvo_line.person, 0};
    memcpy((unsigned char *)tcvo_line.line[at] + CVO_WAIT_PERSON, who, sizeof(who));
    tcvo_line_set();
    return 99;
}
/* Player k's script (0 nobody's) asks for a talk with `person`. */
static void tcvo_line_ask(unsigned k, unsigned person) {
    tcvo_line.person = person;
    pstk_scope_slot = k >= 2 ? k : 0;
    mpp_depth = k >= 2;
    mpp_depth1 = k == 1;
    assert(cvo_start_execute(NULL, NULL, NULL) == 99);
    pstk_scope_slot = mpp_depth = mpp_depth1 = 0;
}
/* A talk that was told to every PC goes into the line, player k's (perf/sector_owner/talks.rs). */
static void tcvo_line_tell(unsigned k, unsigned person) {
    cvo_start_told();
    tcvo_line.person = person;
    assert(tcvo_line_execute(NULL, NULL, NULL) == 99);
    cvo_start_queued(k);
}
/* X4 takes the first out of the line and begins it: whose it is then. */
static unsigned tcvo_line_begin(void) {
    memmove(tcvo_line.line[0], tcvo_line.line[1], --tcvo_line.count * sizeof(tcvo_line.line[0]));
    tcvo_line_set();
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8);
    return cvo_owner;
}
static void tcvo_talk_waits(void) {
    cvo_execute_fn original = cvo_start_original;
    unsigned char *(*manager)(void) = cvo_manager;
    const uint64_t issued = stats.issued;
    const int state = tcvo_state_value;
    char text[1024];
    cvo_start_original = tcvo_line_execute;
    cvo_manager = tcvo_manager;
    memset(&tcvo_requests, 0, sizeof(tcvo_requests));
    memset(&tcvo_line, 0, sizeof(tcvo_line));
    tcvo_line_set();
    cvo_waits_on = 1;
    stats.issued = 6000;
    /* one person, called by player 1's story and three steps later by player 2's */
    tcvo_line_ask(1, 5);
    stats.issued = 6003;
    tcvo_line_ask(2, 5);
    assert(cvo_waits_count == 2 && cvo_waits_queued == 2 && cvo_mode_slot() == 1);
    /* who waits behind somebody else's talk: nobody's talk is player 1's */
    cvo_owner = 1;
    assert(cvo_waits_other() == 2);
    cvo_owner = 2;
    assert(cvo_waits_other() == 1);
    cvo_owner = 0;
    assert(cvo_waits_other() == 2);
    assert(tcvo_line_begin() == 1 && cvo_may(1) && !cvo_may(2) && cvo_waits_first == 1);
    assert(cvo_waits_mended == 1 && !cvo_waits_late); /* the one mark was player 2's by then */
    tcvo_state_value = 3; /* a set-up inside the talk (another speaker) */
    assert(cvo_mode_slot() == 1);
    tcvo_state_value = 1;
    /* player 1 takes their time: the second is still player 2's */
    stats.issued = 6500;
    cvo_owner = 0;
    assert(cvo_mode_slot() == 2 && tcvo_line_begin() == 2 && cvo_may(2) && !cvo_may(1));
    assert(cvo_waits_late == 1 && cvo_waits_mended == 2 && cvo_waits_begun == 2 && !cvo_waits_count);
    assert(!cvo_waits_other());
    cvo_owner = 0;
    /* a later talk of a higher rank goes first; nobody's stays nobody's in another player's frame */
    tcvo_line_ask(2, 6);
    tcvo_line.first = 1;
    tcvo_line_ask(0, 7);
    tcvo_line.first = 0;
    assert(!cvo_mode_slot());
    pstk_scope_slot = 3;
    mpp_depth = 1;
    assert(!tcvo_line_begin());
    /* a talk that no script of ours queued is the running frame's, and takes nobody's place in the list */
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && cvo_owner == 3 && cvo_waits_count == 1);
    pstk_scope_slot = mpp_depth = 0;
    cvo_owner = 0;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner && cvo_waits_count == 1);
    /* X4 begins the next one before a look has seen the holder's over: the set-up from idle and the start are its own
     * player's, a set-up inside the holder's talk is the holder's */
    cvo_owner = 4;
    cvo_owner_left_idle = 1;
    cvo_talk_alone = 1;
    tcvo_state_value = 5;
    assert(cvo_mode_slot() == 4);
    tcvo_state_value = 1;
    assert(cvo_mode_slot() == 2 && tcvo_line_begin() == 2 && cvo_waits_held == 1 && !cvo_waits_count);
    assert(cvo_waits_followed == 1 && !cvo_owner_left_idle && !cvo_talk_alone && cvo_owner_tick == stats.issued);
    /* the holder's own next one changes nothing; nobody's behind it is nobody's */
    cvo_owner_left_idle = 1;
    tcvo_line_ask(2, 6);
    tcvo_line_ask(0, 7);
    assert(cvo_mode_slot() == 2 && tcvo_line_begin() == 2 && cvo_waits_followed == 1 && cvo_owner_left_idle);
    assert(!cvo_mode_slot() && !tcvo_line_begin() && cvo_waits_followed == 2 && !cvo_waits_count);
    cvo_owner = cvo_owner_left_idle = 0;
    /* one that leaves the line without a beginning is dropped as soon as no talk runs */
    tcvo_line_ask(2, 8);
    tcvo_line.count = 0;
    tcvo_line_set();
    tcvo_state_value = 5;
    cvo_frame(6501);
    assert(cvo_waits_count == 1 && !cvo_waits_lost);
    tcvo_state_value = 1;
    cvo_frame(6502);
    assert(!cvo_waits_count && cvo_waits_lost == 1);
    /* no room: the talk is left to the running frame, never to another player */
    for (unsigned i = 0; i < 17; ++i) {
        tcvo_line_ask(2, 20u + i);
    }
    assert(cvo_waits_count == 16 && cvo_waits_lost == 2);
    assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, " waits=1/24/6:1:5:1/2/3:0:2/16 "));
    /* a line we do not believe */
    const uintptr_t end = (uintptr_t)tcvo_line.line + 8u;
    memcpy(tcvo_manager() + CVO_START_QUEUE + sizeof(end), &end, sizeof(end));
    assert(!cvo_mode_slot() && cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner && cvo_waits_count == 16);
    /* player 2 has clicked and nothing runs yet: player 1's story begins its talk, which is player 1's, and player 2's
     * own stays in the line as player 2's */
    tcvo_line.count = cvo_waits_count = 0;
    tcvo_line_set();
    tcvo_state_value = 1;
    cvo_owner = 0;
    const LONG64 held = cvo_waits_held;
    assert(cvo_take(2, stats.issued));
    tcvo_line_ask(1, 5);
    tcvo_line_ask(2, 6);
    assert(cvo_mode_slot() == 1 && tcvo_line_begin() == 1 && cvo_may(1) && !cvo_may(2));
    assert(cvo_waits_handed == 1 && cvo_waits_held == held + 1 && cvo_waits_count == 1);
    cvo_owner = 0;
    assert(cvo_mode_slot() == 2 && tcvo_line_begin() == 2 && cvo_waits_handed == 1);
    /* begun, and nobody has looked at X4's state since: it is the holder's to the end, whoever waits behind it */
    cvo_owner = 0;
    assert(cvo_take(2, stats.issued));
    tcvo_line_ask(2, 5);
    tcvo_line_ask(1, 6);
    assert(cvo_mode_slot() == 2 && tcvo_line_begin() == 2 && !cvo_owner_left_idle);
    tcvo_state_value = 3;
    assert(cvo_mode_slot() == 2 && cvo_waits_handed == 1);
    tcvo_state_value = 1;
    assert(cvo_mode_slot() == 1); /* over already */
    cvo_owner = 0;
    assert(cvo_mode_slot() == 1 && tcvo_line_begin() == 1);
    /* the holder's own talk is the holder's; player 1's click is queued in nobody's frame and waits as player 1's */
    cvo_owner = 0;
    assert(cvo_take(1, stats.issued));
    tcvo_line.first = 1;
    tcvo_line_ask(0, 7);
    tcvo_line.first = 0;
    tcvo_line_ask(3, 8);
    assert(cvo_mode_slot() == 1 && tcvo_line_begin() == 1 && cvo_waits_handed == 1);
    /* nobody's talk in player 3's hold stays player 3's, as before */
    cvo_owner = 0;
    assert(tcvo_line_begin() == 3);
    cvo_owner = 0;
    tcvo_line_ask(0, 9);
    assert(cvo_take(3, stats.issued) && cvo_mode_slot() == 3 && tcvo_line_begin() == 3 && cvo_waits_handed == 1);
    cvo_owner = 0;
    /* shared sectors: a told talk waits under its player's name too, however late it begins; one X4 dropped leaves nothing */
    cvo_start_told();
    tcvo_line_tell(2, 11);
    tcvo_line_ask(3, 12);
    stats.issued += CVO_MD_PENDING + 1;
    assert(cvo_waits_count == 2 && tcvo_line_begin() == 2);
    cvo_owner = 0;
    assert(tcvo_line_begin() == 3 && !cvo_waits_count);
    cvo_owner = 0;
    cvo_waits_on = 0;
    cvo_waits_count = 0;
    cvo_waits_handed = cvo_waits_followed = 0;
    cvo_waits_queued = cvo_waits_begun = cvo_waits_late = cvo_waits_mended = cvo_waits_first = cvo_waits_lost =
            cvo_waits_held = 0;
    memset(&tcvo_requests, 0, sizeof(tcvo_requests));
    cvo_md_pending = 0;
    cvo_start_original = original;
    cvo_manager = manager;
    tcvo_state_value = state;
    stats.issued = issued;
}

#include "x4/conversation_owner/test_start.h"

/* X4 delivers its started event inside the running MD frame. Only an unowned start can take a slot. */
static void tcvo_md_starts(void) {
    const unsigned depth = mpp_depth, depth1 = mpp_depth1, calls = tcvo_calls;
    const LONG64 md = cvo_md_taken;
    const uint64_t issued = stats.issued;
    char text[1024];
    stats.issued = 4242;
    cvo_owner = pstk_scope_slot = mpp_depth = mpp_depth1 = 0;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner && cvo_md_taken == md);
    mpp_depth1 = 1;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner && cvo_md_taken == md);
    mpp_depth1 = 0;
    pstk_scope_slot = 2;
    mpp_depth = 1;
    assert(cvo_wrappers[1](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner && cvo_md_taken == md);
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && cvo_owner == 2 && cvo_owner_tick == 4242);
    assert(cvo_md_taken == md + 1 && cvo_owner_grace == CVO_GRACE && !cvo_owner_left_idle);
    assert(cvo_may(2) && !cvo_may(1) && tcvo_scope_seen == 2 && !mpp_generating);
    cvo_owner = 0;
    pstk_scope_slot = PILOT_SLOTS;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && cvo_owner == PILOT_SLOTS && cvo_md_taken == md + 2);
    cvo_owner = 3;
    pstk_scope_slot = 2;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && cvo_owner == 3 && cvo_md_taken == md + 2);
    assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, " md="));
    cvo_armed = cvo_owner = 0;
    assert(cvo_wrappers[0](NULL, NULL, NULL, 1.0) == 8 && !cvo_owner);
    cvo_armed = 1;
    tcvo_queued_starts();
    tcvo_talk_waits();
    pstk_scope_slot = 0;
    mpp_depth = depth;
    mpp_depth1 = depth1;
    stats.issued = issued;
    tcvo_calls = calls;
    cvo_dispatches = 6;
    cvo_inside = cvo_unscoped = 2;
    cvo_scoped = 0;
}

static unsigned tcvo_dialogs;
static double tcvo_dialog_time;
static void tcvo_dialog(void *l, void *s, double t) {
    (void)l;
    (void)s;
    ++tcvo_dialogs;
    tcvo_dialog_time = t;
}
/* The stand-in clears the active scope, or player one if no scope is active. */
static struct {
    unsigned char controllers[4][640], players[4];
    unsigned calls, scope;
    unsigned char *manager;
} tcvo_look;
static void tcvo_plant(unsigned k, uint64_t target) {
    memset(tcvo_look.controllers[k], 0, sizeof(tcvo_look.controllers[k]));
    memcpy(tcvo_look.controllers[k] + CVO_LOOK_TARGET, &target, 8);
    tcvo_look.controllers[k][CVO_LOOK_TARGET - 32] = 1;
}
static uint64_t tcvo_target(unsigned k) {
    uint64_t t;
    memcpy(&t, tcvo_look.controllers[k] + CVO_LOOK_TARGET, 8);
    return t;
}
static void tcvo_end(unsigned char *manager) {
    const unsigned k = pstk_scope_slot ? pstk_scope_slot : 1;
    ++tcvo_look.calls;
    tcvo_look.scope = pstk_scope_slot;
    tcvo_look.manager = manager;
    if (k < 4) {
        memset(tcvo_look.controllers[k] + CVO_LOOK_TARGET, 0, 8);
        tcvo_look.controllers[k][CVO_LOOK_TARGET + 8] = 0;
        tcvo_look.controllers[k][CVO_LOOK_TARGET - 32] = 0;
    }
}
static unsigned char *tcvo_fpc_of(unsigned char *player) {
    for (unsigned k = 1; k < 4; ++k) {
        if (player == &tcvo_look.players[k]) {
            return tcvo_look.controllers[k];
        }
    }
    return NULL;
}
static void tcvo_clear_at_end(unsigned char *manager) {
    cvo_mode_owner = 0;
    pstk_scope_slot = 0;
    tcvo_look.calls = 0;
    cvo_end_look(manager);
    assert(tcvo_look.calls == 1 && tcvo_look.manager == manager && !tcvo_look.scope && !tcvo_target(1) &&
           tcvo_target(2) == 4098u);
    assert(cvo_end_calls == 1 && !cvo_end_scoped && !cvo_end_inside && !cvo_end_unscoped);
    cvo_mode_owner = 2;
    pstk_scope_slot = 2;
    cvo_end_look(manager);
    assert(tcvo_look.calls == 2 && tcvo_look.scope == 2 && !tcvo_target(2) && tcvo_target(3) == 4099u &&
           cvo_end_inside == 1 && pstk_scope_slot == 2);
    tcvo_plant(2, 8194u);
    pstk_scope_slot = 3;
    cvo_end_look(manager);
    assert(tcvo_look.calls == 3 && tcvo_look.scope == 3 && cvo_end_unscoped == 1 && tcvo_target(2) == 8194u);
    pstk_scope_slot = 0;
    pslots[2].player = NULL;
    cvo_end_look(manager);
    assert(tcvo_look.calls == 4 && !tcvo_look.scope && cvo_end_unscoped == 2 && !cvo_end_scoped &&
           !pstk_scope_slot);
    pslots[2].player = &tcvo_look.players[2];
    ui_thread = GetCurrentThreadId() + 1;
    cvo_end_look(manager);
    assert(tcvo_look.calls == 5 && cvo_end_unscoped == 2 && cvo_end_calls == 5);
    ui_thread = GetCurrentThreadId();
}
static void tcvo_idle_targets(void) {
    tcvo_plant(1, 12289u);
    tcvo_plant(2, 12290u);
    tcvo_plant(3, 0);
    tcvo_state_value = CVO_IDLE;
    tcvo_current_value = 0;
    cvo_look_guard();
    assert(cvo_look_stale == 1 && cvo_look_slot == 2 && tcvo_target(2) == 12290u && tcvo_target(1) == 12289u);
    tcvo_plant(3, 12291u);
    cvo_look_guard();
    assert(cvo_look_stale == 3 && cvo_look_slot == 3);
    tcvo_state_value = 4;
    tcvo_current_value = 1;
    cvo_look_guard();
    assert(cvo_look_stale == 3);
    tcvo_state_value = CVO_IDLE;
    tcvo_current_value = 0;
    cvo_armed = 0;
    cvo_look_guard();
    assert(cvo_look_stale == 3);
    cvo_armed = 1;
    char text[1024];
    assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, " end=-") && strstr(text, " look=3/3"));
    assert(!cvo_end_installed[0] && !cvo_end_installed[1] && cvo_end_intact());
}
static void test_conversation_end_look(void) {
    const DWORD ui_was = ui_thread;
    const unsigned scope_was = pstk_scope_slot, mode_owner_was = cvo_mode_owner;
    const int armed_was = cvo_armed;
    int (*const state_was)(int *, int *) = cvo_state;
    unsigned char *players_was[4];
    unsigned char manager[512] = {0};
    for (unsigned k = 1; k < 4; ++k) {
        players_was[k] = pslots[k].player;
    }
    ui_thread = GetCurrentThreadId();
    cvo_armed = 1;
    cvo_state = tcvo_state;
    cvo_end_original = tcvo_end;
    cvo_fpc_of = tcvo_fpc_of;
    cvo_end_reset();
    for (unsigned k = 1; k < 4; ++k) {
        pslots[k].player = &tcvo_look.players[k];
        tcvo_plant(k, 4096u + k);
    }
    tcvo_clear_at_end(manager);
    tcvo_idle_targets();
    tcvo_state_value = 1;
    tcvo_current_value = 0;
    for (unsigned k = 1; k < 4; ++k) {
        pslots[k].player = players_was[k];
    }
    cvo_end_original = NULL;
    cvo_fpc_of = pfslot_fpc_of;
    cvo_state = state_was;
    cvo_armed = armed_was;
    cvo_mode_owner = mode_owner_was;
    pstk_scope_slot = scope_was;
    ui_thread = ui_was;
    cvo_end_reset();
}
/* A talk's kind and the partner's turn are the talker's, never those of this PC's camera (six players' reports). */
static struct {
    unsigned char *player;
    uint64_t ship, rooms[2]; /* the controlled ship; the partner's room, the player's */
    int x4_kind, person, can_turn, camera_calls;
    unsigned char partner[0x200], players[3];
    void *table[(CVO_CAN_TURN / 8) + 1];
} tcvo_kind;
static int tcvo_kind_x4(unsigned char *manager) {
    (void)manager;
    return tcvo_kind.x4_kind;
}
static uint64_t *tcvo_kind_controlled(void *unused, uint64_t *out) {
    (void)unused;
    *out = tcvo_kind.ship;
    return out;
}
static uint64_t *tcvo_kind_room(unsigned char *positional, uint64_t *out, unsigned char flag) {
    assert(flag == 1);
    *out = tcvo_kind.rooms[positional != tcvo_kind.partner];
    return out;
}
static unsigned char *tcvo_kind_player(void) {
    return tcvo_kind.player;
}
static char tcvo_kind_class(unsigned char *object, unsigned class_id) {
    assert(object == tcvo_kind.partner);
    return class_id == CVO_CLASS_PERSON && tcvo_kind.person;
}
static char tcvo_kind_can_turn(unsigned char *object, unsigned state, unsigned flag) {
    assert(object == tcvo_kind.partner && state == 77 && !flag);
    return (char)tcvo_kind.can_turn;
}
static void tcvo_kind_place(void *component, float *inout, double time, void *space, unsigned char flag) {
    (void)time;
    (void)space;
    assert(!flag);
    inout[0] = (float)((unsigned char *)component - tcvo_kind.players) + 1.0f;
    inout[2] = 5.0f;
}
static void tcvo_kind_offset(void *camera, float *out, double time, void *space) {
    (void)camera;
    (void)time;
    (void)space;
    ++tcvo_kind.camera_calls;
    out[0] = 99.0f;
}
static float tcvo_kind_turn(unsigned slot) {
    float out[16] = {0};
    int room = 0;
    cvo_turn_slot = slot;
    cvo_turn_offset(NULL, out, 0.0, &room);
    cvo_turn_slot = 0;
    return out[0];
}
static void test_conversation_talk_kind(void) {
    const DWORD ui_was = ui_thread;
    const int armed_was = cvo_armed;
    unsigned char *const guest_was = pslots[2].player;
    unsigned char manager[512] = {0}, *const partner = tcvo_kind.partner;
    void **const table = tcvo_kind.table;
    const unsigned state = 77;
    memset(&tcvo_kind, 0, sizeof(tcvo_kind));
    table[CVO_IS_CLASS / 8] = (void *)tcvo_kind_class;
    table[CVO_CAN_TURN / 8] = (void *)tcvo_kind_can_turn;
    memcpy(partner, &table, sizeof(table));
    memcpy(partner + CVO_ACTOR_STATE, &state, sizeof(state));
    memcpy(manager + CVO_ACTOR_FIELD, &partner, sizeof(partner));
    tcvo_kind.player = &tcvo_kind.players[1];
    tcvo_kind.person = tcvo_kind.can_turn = 1;
    tcvo_kind.rooms[0] = tcvo_kind.rooms[1] = 4711;
    cvo_kind.x4 = tcvo_kind_x4;
    cvo_kind.controlled = tcvo_kind_controlled;
    cvo_kind.room = tcvo_kind_room;
    cvo_kind.player = tcvo_kind_player;
    cvo_turn.gtr = tcvo_kind_place;
    cvo_turn.offset = tcvo_kind_offset;
    ui_thread = GetCurrentThreadId();
    cvo_armed = 1;
    cvo_mode_reset();
    /* X4's own answer stands but for the camera's */
    for (int kind = 1; kind <= 3; ++kind) {
        tcvo_kind.x4_kind = kind;
        assert(cvo_choose(manager) == kind && !cvo_kind_camera);
    }
    /* this PC's camera shows something else: the talker stands in the partner's room, so the partner turns */
    tcvo_kind.x4_kind = CVO_KIND_CAMERA;
    assert(cvo_choose(manager) == CVO_KIND_ROOM && cvo_kind_camera == 1);
    /* X4's other tests keep their say */
    tcvo_kind.rooms[1] = 4712;
    assert(cvo_choose(manager) == CVO_KIND_CAMERA);
    tcvo_kind.rooms[1] = 4711;
    tcvo_kind.ship = 9;
    assert(cvo_choose(manager) == CVO_KIND_CAMERA);
    tcvo_kind.ship = 0;
    tcvo_kind.person = 0;
    assert(cvo_choose(manager) == CVO_KIND_CAMERA);
    tcvo_kind.person = 1;
    tcvo_kind.can_turn = 0;
    assert(cvo_choose(manager) == CVO_KIND_CAMERA);
    tcvo_kind.can_turn = 1;
    tcvo_kind.player = NULL;
    assert(cvo_choose(manager) == CVO_KIND_CAMERA);
    tcvo_kind.player = &tcvo_kind.players[1];
    /* outside a session X4's answer is nobody else's business */
    cvo_armed = 0;
    assert(cvo_choose(manager) == CVO_KIND_CAMERA && cvo_kind_camera == 1);
    /* the turn: X4's camera outside a session, else the talker's own place, player 1's too */
    assert(tcvo_kind_turn(0) == 99.0f && tcvo_kind.camera_calls == 1 && cvo_turn_x4 == 1);
    cvo_armed = 1;
    pslots[2].player = &tcvo_kind.players[2];
    assert(tcvo_kind_turn(0) == 2.0f && tcvo_kind_turn(1) == 2.0f && tcvo_kind_turn(2) == 3.0f);
    assert(tcvo_kind.camera_calls == 1 && cvo_turn_ours == 3 && !cvo_turn_failed);
    pslots[2].player = guest_was;
    cvo_mode_reset();
    memset(&cvo_kind, 0, sizeof(cvo_kind));
    cvo_turn.gtr = NULL;
    cvo_turn.offset = NULL;
    cvo_armed = armed_was;
    ui_thread = ui_was;
}
/* Corrupt either call in the private region. An intact peer cannot excuse a bad call. */
static void tcvo_check_pair(unsigned char *region, const unsigned sites[2], unsigned target) {
    unsigned char *saved = image;
    cvo_call_pair pair = {0};
    image = region;
    for (unsigned i = 0; i < 2; ++i) {
        cvo_rel_call(sites[i], target, pair.patched[i]);
        pair.installed[i] = 1;
        memcpy(X4B(region, sites[i]), pair.patched[i], 5);
    }
    assert(cvo_pair_pins(sites, target) && cvo_pair_intact(&pair, sites));
    for (unsigned i = 0; i < 2; ++i) {
        unsigned char *site = X4B(region, sites[i]);
        for (unsigned b = 0; b < 5; ++b) {
            site[b] ^= 1;
            assert(!cvo_pair_pins(sites, target) && !cvo_pair_intact(&pair, sites));
            site[b] ^= 1;
        }
    }
    assert(cvo_pair_pins(sites, target) && cvo_pair_intact(&pair, sites));
    image = saved;
}
static int tcvo_stand_orig_calls, tcvo_stand_up_calls;
static unsigned char tcvo_stand_may_val = 1, tcvo_stand_up_a, tcvo_stand_up_b;
static void *tcvo_stand_up_self;
static void tcvo_stand_orig_stub(void *self, void *source) {
    (void)self;
    (void)source;
    ++tcvo_stand_orig_calls;
}
static unsigned char tcvo_stand_may_stub(void *self) {
    (void)self;
    return tcvo_stand_may_val;
}
static void tcvo_stand_up_stub(void *self, unsigned char a, unsigned char b) {
    ++tcvo_stand_up_calls;
    tcvo_stand_up_self = self;
    tcvo_stand_up_a = a;
    tcvo_stand_up_b = b;
}
static void tcvo_stand_hook_test(unsigned char *region) {
    const int talk_was = cvo_talk_local_test;
    cvo_talk_local_test = 0; /* sector loading off, but where a test below says so */
    const int armed_was = cvo_armed;
    const unsigned owner_was = cvo_owner;
    const int state_was = tcvo_state_value, cur_was = tcvo_current_value;
    int (*const reader_was)(int *, int *) = cvo_state;
    void **slot = cvo_stand_slot(region);
    void *const orig_ptr = (void *)X4B(region, CVO_GET_UP_FN);
    *slot = orig_ptr;
    cvo_stand_installed = 0;
    cvo_stand_original = NULL;
    assert(cvo_stand_install_at(region) && cvo_stand_installed && cvo_stand_intact_at(region));
    assert(*slot == (void *)cvo_get_up_event && (void *)cvo_stand_original == orig_ptr);
    *slot = orig_ptr;
    assert(!cvo_stand_intact_at(region));
    *slot = (void *)cvo_get_up_event;
    assert(cvo_stand_intact_at(region));

    /* Test cvo_blocks_stand + cvo_get_up_event across states and owners. */
    cvo_state = tcvo_state;
    cvo_stand_may_fn = tcvo_stand_may_stub;
    cvo_stand_up_fn_ptr = tcvo_stand_up_stub;
    cvo_stand_original = tcvo_stand_orig_stub;
    tcvo_stand_orig_calls = tcvo_stand_up_calls = 0;
    tcvo_stand_may_val = 1;
    void *p1 = (void *)(uintptr_t)0x1111;
    void *other = (void *)(uintptr_t)0x2222;

    /* Unarmed: forwards directly to original. */
    cvo_armed = 0;
    cvo_get_up_event(p1, p1);
    assert(tcvo_stand_orig_calls == 1 && tcvo_stand_up_calls == 0);

    /* Armed: idle never blocks any slot. */
    cvo_armed = 1;
    cvo_owner = 2;
    tcvo_state_value = CVO_IDLE;
    tcvo_current_value = 0;
    assert(!cvo_blocks_stand(1) && !cvo_blocks_stand(2));
    cvo_get_up_event(p1, p1);
    assert(tcvo_stand_up_calls == 1 && tcvo_stand_up_self == p1 && tcvo_stand_up_a == 1 &&
           tcvo_stand_up_b == 0);

    /* Slot 2 owns conversation (state 4 speech and state 6 suspended Faction Rep menu):
     * Slot 1 is NOT blocked; Slot 2 IS blocked. */
    tcvo_state_value = 4;
    tcvo_current_value = 1;
    assert(!cvo_blocks_stand(1) && cvo_blocks_stand(2) && !cvo_blocks_stand(3));
    cvo_get_up_event(p1, p1);
    assert(tcvo_stand_up_calls == 2);
    tcvo_state_value = 6;
    assert(!cvo_blocks_stand(1) && cvo_blocks_stand(2) && !cvo_blocks_stand(3));
    cvo_get_up_event(p1, p1);
    assert(tcvo_stand_up_calls == 3);

    /* Slot 1 owns conversation (state 5 and state 6): Slot 1 IS blocked; Slot 2 is NOT blocked. */
    cvo_owner = 1;
    tcvo_state_value = 5;
    assert(cvo_blocks_stand(1) && !cvo_blocks_stand(2));
    cvo_get_up_event(p1, p1);
    assert(tcvo_stand_up_calls == 3);
    tcvo_state_value = 6;
    assert(cvo_blocks_stand(1) && !cvo_blocks_stand(2));
    cvo_get_up_event(p1, p1);
    assert(tcvo_stand_up_calls == 3);

    /* A remark a person makes by itself has no owner. Every PC hears it: it keeps every player, when the key is carried
     * out. Sector loading on, one PC hears it: carried out, the key stands the player up on both; the PC of the player
     * who presses asks before it records the key. */
    {
        const LONG64 kept = cvo_keys_kept;
        cvo_owner = 0;
        tcvo_state_value = 4;
        cvo_talk_local_test = 0;
        assert(cvo_blocks_stand(1) && cvo_blocks_stand(2) && !cvo_key_kept(1, PFOOT_GET_UP));
        cvo_get_up_event(p1, p1);
        assert(tcvo_stand_up_calls == 3);
        cvo_talk_local_test = 1;
        assert(!cvo_blocks_stand(1) && !cvo_blocks_stand(2));
        cvo_get_up_event(p1, p1);
        assert(tcvo_stand_up_calls == 4);
        assert(cvo_key_kept(1, PFOOT_GET_UP) && cvo_key_kept(2, PFOOT_GET_UP) && !cvo_key_kept(1, 0xd3u) &&
               cvo_keys_kept == kept + 2);
        const unsigned foot_was = pfoot_state; /* on foot the undock key, the way to the ship, too */
        const int foot_armed_was = pfoot_armed;
        pfoot_armed = 1;
        pfoot_state = PFOOT_DOCKED; /* in its docked ship's seat it is the ship's key */
        assert(!cvo_key_kept(1, 0xd3u));
        pfoot_state = PFOOT_WALKING;
        assert(cvo_key_kept(1, 0xd3u) && cvo_keys_kept == kept + 3);
        pfoot_state = foot_was;
        pfoot_armed = foot_armed_was;
        cvo_owner = 2; /* a conversation of player 2's keeps player 2 only */
        assert(!cvo_key_kept(1, PFOOT_GET_UP) && cvo_key_kept(2, PFOOT_GET_UP));
        tcvo_state_value = CVO_IDLE;
        assert(!cvo_key_kept(2, PFOOT_GET_UP) && cvo_keys_kept == kept + 4);
        cvo_talk_local_test = 0;
    }

    /* source != self and may_stand == 0 both prevent stand_up even when idle. */
    tcvo_state_value = CVO_IDLE;
    cvo_get_up_event(p1, other);
    assert(tcvo_stand_up_calls == 4);
    tcvo_stand_may_val = 0;
    cvo_get_up_event(p1, p1);
    assert(tcvo_stand_up_calls == 4);

    /* Restore cleanly puts original pointer back into vtable slot 537. */
    cvo_stand_original = (cvo_get_up_fn)orig_ptr;
    cvo_stand_restore_at(region);
    assert(!cvo_stand_installed && *slot == orig_ptr);
    cvo_stand_may_fn = NULL;
    cvo_stand_up_fn_ptr = NULL;
    cvo_stand_original = NULL;
    cvo_talk_local_test = talk_was;
    cvo_armed = armed_was;
    cvo_owner = owner_was;
    cvo_state = reader_was;
    tcvo_state_value = state_was;
    tcvo_current_value = cur_was;
}
/* The question before a click for the conversation, and a talk with a person whom not every PC has. Armed, the manager
 * idle, nobody the owner; left like that. */
static void tcvo_clicks(void) {
    const LONG64 taken = cvo_taken, busy = cvo_busy, again = cvo_again;
    cvo_clicks_reset();
    cvo_armed = 0;
    assert(!cvo_free() && !cvo_alone(0) && !cvo_clicked_since(0));
    cvo_armed = 1;
    assert(cvo_free() && !cvo_clicked_since(0));
    /* marked by the answers: the next take is a talk of one PC, once; no question is free until X4 has started it */
    cvo_next_alone(2);
    assert(cvo_take(2, 100) && cvo_alone(2) && !cvo_alone(3) && !cvo_free());
    assert(cvo_clicked_since(99) == 2 && !cvo_clicked_since(100));
    assert(cvo_take(2, 101) && !cvo_alone(2));
    /* a busy take counts as the click, and takes the mark with it */
    cvo_next_alone(3);
    assert(!cvo_take(3, 102) && cvo_clicked_since(101) == 3 && !cvo_alone_slot && !cvo_alone(2));
    /* another slot's mark is not this one's */
    cvo_owner = 0;
    cvo_next_alone(3);
    assert(cvo_take(2, 103) && !cvo_alone(2) && !cvo_alone_slot);
    /* the person is not here: the click counts, nothing is taken */
    cvo_owner = 0;
    cvo_next_alone(2);
    assert(cvo_click(2, 104) && !cvo_click(2, 105) && !cvo_owner && cvo_free() &&
           cvo_clicked_since(104) == 2);
    /* a conversation a script holds */
    tcvo_current_value = 1;
    assert(!cvo_free());
    tcvo_current_value = 0;
    /* a new session in a running X4 has seen no click, however late the last one's was */
    cvo_next_alone(2);
    assert(cvo_take(2, 20000) && cvo_alone(2));
    cvo_owner = 0;
    cvo_clicks_reset();
    assert(!cvo_clicked_since(0) && !cvo_talk_alone && !cvo_alone_slot);
    cvo_taken = taken;
    cvo_busy = busy;
    cvo_again = again;
}
static void test_conversation_owner(void) {
    const int armed = cvo_armed, installed = cvo_installed, mpp = mpp_armed;
    const unsigned owner = cvo_owner, scope = pstk_scope_slot, generating = mpp_generating;
    int (*const state)(int *, int *) = cvo_state;
    cvo_dispatch_fn originals[CVO_EVENTS];
    memcpy(originals, cvo_original, sizeof(originals));
    cvo_state = tcvo_state;
    cvo_owner = 0;
    cvo_owner_left_idle = 0;
    cvo_installed = 0;
    cvo_taken = cvo_busy = cvo_released = cvo_expired = cvo_dispatches = cvo_scoped = cvo_inside =
            cvo_unscoped = cvo_leave_failed = cvo_refused = 0;
    /* not armed: slot 1 alone may, nothing is taken */
    cvo_armed = 0;
    assert(cvo_may(1) && !cvo_may(2) && !cvo_take(2, 10) && !cvo_frame(10) && !cvo_refused);
    cvo_armed = 1;
    tcvo_state_value = 1;
    tcvo_current_value = 0;
    {
        const unsigned pending = cvo_md_pending;
        const uint64_t queued = cvo_md_pending_tick, issued = stats.issued;
        cvo_owner = 3;
        cvo_md_pending = 2;
        cvo_md_pending_tick = issued;
        assert(cvo_mode_slot() == 3);
        cvo_owner = 0;
        stats.issued = issued + CVO_MD_PENDING;
        assert(cvo_mode_slot() == 2);
        ++stats.issued;
        assert(!cvo_mode_slot());
        stats.issued = issued;
        cvo_md_pending = 0;
        assert(!cvo_mode_slot());
        cvo_armed = 0;
        cvo_owner = 4;
        assert(!cvo_mode_slot());
        cvo_armed = 1;
        cvo_owner = 0;
        assert(!cvo_mode_pins() && !cvo_mode_installed[0] && !cvo_mode_installed[1] && cvo_mode_intact());
        assert(!cvo_turn_owner(2, 0, 3) && cvo_turn_owner(2, 1, 0) == 2 && cvo_turn_owner(2, 0, 2) == 2);
        char text[768];
        assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, " mode=- turn=-"));
        cvo_md_pending = pending;
        cvo_md_pending_tick = queued;
    }
    tcvo_clicks();
    /* nobody owns it: slot 1 as before, the others not */
    assert(cvo_may(1) && !cvo_may(2) && cvo_refused == 1);
    /* a take: idle and free only */
    assert(!cvo_take(0, 100) && !cvo_take(PILOT_SLOTS + 1, 100));
    assert(cvo_take(2, 100) && cvo_owner == 2 && cvo_taken == 1 && cvo_may(2) && !cvo_may(1) && !cvo_may(3));
    assert(!cvo_take(3, 101) && cvo_busy == 1); /* somebody owns it */
    /* its own again while nothing started (header, again): taken from that tick, not busy */
    {
        const LONG64 again = cvo_again;
        assert(cvo_take(2, 101) && cvo_owner == 2 && cvo_owner_tick == 101 && cvo_busy == 1 &&
               cvo_again == again + 1 && cvo_taken == 1);
    }
    assert(!cvo_take(3, 101) && cvo_busy == 2);
    /* the start takes: the manager leaves idle, the owner stays; idle again: released */
    assert(cvo_frame(101) == 2);
    tcvo_state_value = 4;
    tcvo_current_value = 1;
    assert(cvo_frame(102) == 2 && cvo_owner_left_idle &&
           cvo_frame(500) == 2); /* a long conversation stays its owner's */
    assert(!cvo_own_choices(2) && cvo_own_speaking(2) && !cvo_own_speaking(1) && cvo_other_speaking(1) &&
           !cvo_other_speaking(2));
    tcvo_state_value = 3;
    assert(cvo_own_speaking(2) && !cvo_own_speaking(1) && cvo_other_speaking(3) && !cvo_other_speaking(2));
    tcvo_state_value = 1;
    assert(!cvo_own_speaking(2) && !cvo_other_speaking(3));
    tcvo_state_value = 5;
    assert(cvo_own_choices(2) && !cvo_own_choices(1) && !cvo_own_choices(3));
    assert(cvo_own_speaking(2) && !cvo_own_speaking(1) && cvo_other_speaking(1));
    { /* X4 takes a hold on the walking keys for a talk on foot only: none from a seat (1), none beside a view (4) */
        const int mode = cvo_mode_last;
        const LONG64 unheld = cvo_talks_unheld;
        for (int kind = 1; kind <= 4; kind++) {
            cvo_mode_last = kind;
            for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
                assert(cvo_other_speaking(k) == (k != 2 && (kind == 2 || kind == 3)));
            }
            assert(cvo_own_speaking(2) && cvo_own_choices(2));
        }
        assert(cvo_talks_unheld == unheld + 2 * (PILOT_SLOTS - 1));
        cvo_mode_last = mode;
    }
    tcvo_current_value = 0;
    assert(!cvo_own_choices(2) && !cvo_own_speaking(2) && !cvo_other_speaking(1));
    tcvo_state_value = 1;
    tcvo_current_value = 0;
    assert(cvo_frame(501) == 0 && !cvo_owner && cvo_released == 1);
    /* a conversation of nobody's (MD started it): belongs to slot 1, no take while the manager is busy */
    tcvo_state_value = 5;
    tcvo_current_value = 1;
    assert(!cvo_take(2, 600) && cvo_busy == 3 && cvo_may(1) && !cvo_may(2) && cvo_own_choices(1) &&
           cvo_own_speaking(1) && !cvo_own_choices(2) && !cvo_own_speaking(2));
    tcvo_state_value = 4;
    assert(!cvo_own_choices(1) && cvo_own_speaking(1) && !cvo_own_speaking(2));
    tcvo_state_value = 1;
    tcvo_current_value = 1;
    assert(!cvo_take(2, 601)); /* state idle but a conversation held */
    tcvo_current_value = 0;
    /* a start that never took: the grace */
    assert(cvo_take(3, 700) && cvo_frame(700 + CVO_GRACE) == 3 && cvo_frame(701 + CVO_GRACE) == 0 &&
           cvo_expired == 1);
    /* an answer (header, answer): its short hold; the owner's own answer again renews it; nobody else's in that time */
    {
        const LONG64 expired = cvo_expired;
        assert(cvo_take_for(2, 800, CVO_ANSWER_GRACE) && cvo_owner_grace == CVO_ANSWER_GRACE &&
               cvo_frame(800 + CVO_ANSWER_GRACE) == 2);
        assert(!cvo_take(3, 800 + CVO_ANSWER_GRACE) && cvo_take_for(2, 810, CVO_ANSWER_GRACE) &&
               cvo_frame(810 + CVO_ANSWER_GRACE) == 2);
        assert(cvo_frame(811 + CVO_ANSWER_GRACE) == 0 && cvo_expired == expired + 1);
        /* an answer whose conversation starts: kept until the manager is idle again, as a start */
        assert(cvo_take_for(3, 850, CVO_ANSWER_GRACE));
        tcvo_state_value = 4;
        tcvo_current_value = 1;
        assert(cvo_frame(851) == 3 && cvo_frame(851 + 3 * CVO_ANSWER_GRACE) == 3);
        tcvo_state_value = 1;
        tcvo_current_value = 0;
        assert(cvo_frame(852 + 3 * CVO_ANSWER_GRACE) == 0 && cvo_expired == expired + 1);
        /* a start after an answer: the start's hold again */
        assert(cvo_take_for(2, 860, CVO_ANSWER_GRACE) && cvo_take(2, 861) && cvo_owner_grace == CVO_GRACE &&
               cvo_frame(861 + CVO_ANSWER_GRACE + 1) == 2);
        cvo_owner = 0;
    }
    assert(cvo_take(1, 900) && cvo_may(1) && !cvo_may(2)); /* slot 1 takes too */
    /* the join state */
    {
        char text[64];
        int n = cvo_join_state(text, sizeof(text));
        assert(n > 0 && !strcmp(text, "v3|1:900:0:0:0:150"));
        cvo_owner_grace = CVO_ANSWER_GRACE;
        assert(cvo_join_restore("v3|2:5:0:0:0:30", 15) && cvo_owner == 2 &&
               cvo_owner_grace == CVO_ANSWER_GRACE);
        assert(!cvo_join_restore("v3|2:5:0:0:0:31", 15) && cvo_join_restore("v2|2:5:0:0:0", 12) &&
               cvo_owner_grace == CVO_GRACE);
        cvo_owner = 0;
        assert(cvo_join_restore(text, (size_t)n) && cvo_owner == 1 && cvo_owner_tick == 900 &&
               !cvo_owner_left_idle);
        assert(cvo_join_restore("v1|2:1234:1", 11) && cvo_owner == 2 && cvo_owner_tick == 1234 &&
               cvo_owner_left_idle == 1);
        assert(!cvo_join_restore("v2|2:1:1", 8) && !cvo_join_restore("v1|9:1:0", 8) &&
               !cvo_join_restore("v1|2:1:2", 8) && !cvo_join_restore("v1|2:1:0x", 9) &&
               !cvo_join_restore("v1|", 3) && cvo_owner == 2);
        assert(cvo_join_restore("v1|0:0:0", 8) && !cvo_owner);
    }
    /* the dispatch */
    for (unsigned i = 0; i < CVO_EVENTS; i++) {
        cvo_original[i] = tcvo_original;
    }
    tcvo_calls = 0;
    pstk_scope_slot = 0;
    mpp_generating = 0;
    mpp_armed = 1;
    assert(cvo_wrappers[0]((void *)1, (void *)2, (void *)3, 5.0) == 12 && tcvo_calls == 1 &&
           !tcvo_generating_seen && !cvo_scoped && !cvo_inside && !cvo_unscoped); /* nobody's */
    assert(!tcvo_event_seen);
    cvo_owner = 1;
    assert(cvo_wrappers[1]((void *)1, (void *)2, (void *)3, 6.0) == 13 && tcvo_calls == 2 &&
           !tcvo_generating_seen && !cvo_unscoped); /* slot 1's */
    assert(tcvo_event_seen == 1 && !cvo_event_slot);
    cvo_event_slot = 1; /* Nested delivery restores the outer slot. */
    cvo_owner = 2;
    pstk_scope_slot = 2; /* slot 2's, inside its scope: the generation, opened and closed */
    assert(cvo_wrappers[2]((void *)1, (void *)2, (void *)3, 7.0) == 14 && tcvo_calls == 3 &&
           tcvo_generating_seen == 2 && tcvo_scope_seen == 2 && cvo_inside == 1 && !mpp_generating);
    assert(tcvo_event_seen == 2 && cvo_event_slot == 1);
    cvo_event_slot = 0;
    mpp_generating = 2;
    assert(cvo_wrappers[3]((void *)1, (void *)2, (void *)3, 8.0) == 15 && tcvo_generating_seen == 2 &&
           mpp_generating == 2 && cvo_inside == 2); /* open already: left open */
    mpp_generating = 0;
    pstk_scope_slot = 3; /* inside another slot's scope: as it is */
    assert(cvo_wrappers[0]((void *)1, (void *)2, (void *)3, 9.0) == 16 && !tcvo_generating_seen &&
           tcvo_scope_seen == 3 && cvo_unscoped == 1);
    {
        unsigned char *const player = pslots[2].player;
        pslots[2].player = NULL;
        pstk_scope_slot = 0; /* no scope to enter (no live slot here): X4's own, counted */
        assert(cvo_wrappers[1]((void *)1, (void *)2, (void *)3, 10.0) == 17 && tcvo_calls == 6 &&
               cvo_unscoped == 2 && !cvo_scoped && !pstk_scope_slot);
        pslots[2].player = player;
    }
    assert(cvo_dispatches == 6 && !cvo_leave_failed);
    tcvo_md_starts();
    /* the four slots on a private region */
    {
        static unsigned char *region;
        if (!region) {
            region = VirtualAlloc(NULL, 0x2c10000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        }
        assert(region);
        tcvo_start_slot(region);
        tcvo_stand_hook_test(region);
        tcvo_check_pair(region, cvo_mode_sites, CVO_SETUP);
        tcvo_check_pair(region, cvo_end_sites, CVO_END_LOOK);
        for (unsigned i = 0; i < CVO_EVENTS; i++) {
            uintptr_t slots[3] = {0, (uintptr_t)region + cvo_events[i].type,
                                  (uintptr_t)region + cvo_events[i].dispatch};
            memcpy(region + cvo_events[i].vtable, slots, sizeof(slots));
        }
        assert(cvo_pins(region, (uintptr_t)region) && !cvo_intact_at(region));
        cvo_installed = 0;
        assert(cvo_install_at(region) && cvo_installed && cvo_intact_at(region));
        for (unsigned i = 0; i < CVO_EVENTS; i++) {
            assert(*cvo_slot(region, i) == (void *)cvo_wrappers[i] &&
                   (uintptr_t)cvo_original[i] == (uintptr_t)region + cvo_events[i].dispatch);
        }
        {
            void **slot = cvo_slot(region, 2);
            void *keep = *slot;
            *slot = (void *)tcvo_original;
            assert(!cvo_intact_at(region));
            *slot = keep;
        }
        cvo_owner = 2;
        cvo_restore_at(region);
        assert(!cvo_installed && !cvo_owner && cvo_pins(region, (uintptr_t)region));
        {
            uintptr_t bad = 1;
            memcpy(region + cvo_events[3].vtable + 8, &bad, 8);
            assert(!cvo_pins(region, (uintptr_t)region));
        }
    }
    {
        char text[768];
        cvo_owner = 2;
        cvo_owner_tick = 77;
        assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, "armed=1") &&
               strstr(text, "owner=2 since=77") && strstr(text, "dispatches=6"));
    }
    /* ends (native_gate_conversation_ends): X4 delivers the finished event as a due event, after the frame's release;
     * in the CVO_ENDED ticks after it that event is the ended owner's (here inside slot 3's scope: its generation), before
     * a new owner's; another event, a later tick and the switch off as before; the join state carries it */
    {
        const uint64_t issued = stats.issued;
        for (unsigned i = 0; i < CVO_EVENTS; i++) {
            cvo_original[i] = tcvo_original; /* the region's install above left its fake slots */
        }
        cvo_owner = 0;
        cvo_owner_left_idle = 0;
        cvo_ends_on = 0;
        cvo_ended = 0;
        cvo_ended_dispatches = 0;
        tcvo_state_value = 1;
        tcvo_current_value = 0;
        assert(cvo_take(2, 1000));
        tcvo_state_value = 4;
        tcvo_current_value = 1;
        assert(cvo_frame(1001) == 2);
        tcvo_state_value = 1;
        tcvo_current_value = 0;
        assert(cvo_frame(1050) == 0 && !cvo_ended); /* off: nothing kept */
        assert(cvo_ends_arm() && cvo_ends_on);
        assert(cvo_take(3, 1100));
        tcvo_state_value = 4;
        tcvo_current_value = 1;
        assert(cvo_frame(1101) == 3 && !cvo_ended);
        tcvo_state_value = 1;
        tcvo_current_value = 0;
        assert(cvo_frame(1150) == 0 && cvo_ended == 3 && cvo_ended_tick == 1150);
        mpp_generating = 0;
        pstk_scope_slot = 3;
        stats.issued = 1151;
        assert(cvo_wrappers[CVO_FINISHED]((void *)1, (void *)2, (void *)3, 8.0) == 15 &&
               tcvo_generating_seen == 3 && cvo_ended_dispatches == 1 && !mpp_generating);
        assert(tcvo_event_seen == 3 && !cvo_event_slot);
        assert(cvo_wrappers[1]((void *)1, (void *)2, (void *)3, 8.0) == 15 && !tcvo_generating_seen &&
               cvo_ended_dispatches == 1); /* next_section: nobody's */
        cvo_owner = 2; /* a new owner already: still the ended one's */
        assert(cvo_wrappers[CVO_FINISHED]((void *)1, (void *)2, (void *)3, 8.0) == 15 &&
               tcvo_generating_seen == 3 && cvo_ended_dispatches == 2);
        cvo_owner = 0;
        stats.issued = 1150 + CVO_ENDED + 1; /* too late: X4's own */
        assert(cvo_wrappers[CVO_FINISHED]((void *)1, (void *)2, (void *)3, 8.0) == 15 &&
               !tcvo_generating_seen && cvo_ended_dispatches == 2);
        cvo_ends_on = 0;
        stats.issued = 1151;
        assert(cvo_wrappers[CVO_FINISHED]((void *)1, (void *)2, (void *)3, 8.0) == 15 &&
               !tcvo_generating_seen && cvo_ended_dispatches == 2);
        cvo_ends_on = 1;
        pstk_scope_slot = 0;
        {
            char text[64];
            int n = cvo_join_state(text, sizeof(text));
            assert(n > 0 && !strcmp(text, "v3|0:1100:0:3:1150:150"));
            cvo_ended = 0;
            cvo_ended_tick = 0;
            assert(cvo_join_restore(text, (size_t)n) && cvo_ended == 3 && cvo_ended_tick == 1150 &&
                   !cvo_owner);
            assert(!cvo_join_restore("v2|0:0:0:9:1", 12) && !cvo_join_restore("v2|0:0:0:1", 10) &&
                   !cvo_join_restore("v2|0:0:0:1:5x", 13) && cvo_ended == 3);
            {
                char st[768];
                assert(cvo_status(st, sizeof(st)) > 0 && strstr(st, " ends=1/3/1150/2"));
            }
            assert(cvo_join_restore("v1|0:0:0", 8) && !cvo_ended && !cvo_ended_tick);
        }
        cvo_ends_on = 0;
        cvo_ended = 0;
        cvo_ended_dispatches = 0;
        stats.issued = issued;
        tcvo_state_value = 1;
        tcvo_current_value = 0;
    }
    /* the event check the capture (gate.ui_missions_push) and the apply ask: slot 2's start passes with owners armed, not
     * without (the first live run, crew --conversations of 19 Nov, was refused at the push: it asked for slot 1 alone);
     * the answer to a ship's question too, with owners (it takes the conversation that follows for its slot), not without */
    {
        const unsigned families = uirep_families;
        const char *why = "-";
        uirep_families |= UIREP_FAMILY_CONVERSATION;
        const unsigned char start[2] = {UIMIS_C_START, 0},
                            answer[11] = {UIMIS_C_ANSWER, 1, 3, 0, 0, 0, 0, 0, 0, 0xf0, 0x3f};
        cvo_armed = 1;
        assert(uimis_event_ok(2, UIMIS_OP_CONVERSATION, start, 2, &why) &&
               uimis_event_ok(1, UIMIS_OP_CONVERSATION, answer, 11, &why));
        assert(uimis_event_ok(2, UIMIS_OP_CONVERSATION, answer, 11, &why));
        cvo_armed = 0;
        assert(!uimis_event_ok(2, UIMIS_OP_CONVERSATION, start, 2, &why) &&
               uimis_event_ok(1, UIMIS_OP_CONVERSATION, start, 2, &why));
        assert(!uimis_event_ok(2, UIMIS_OP_CONVERSATION, answer, 11, &why) &&
               uimis_event_ok(1, UIMIS_OP_CONVERSATION, answer, 11, &why));
        uirep_families = families;
    }
    /* the owner's screen: the dialog and the conversation branch's menu are held back on a client of another slot */
    {
        const unsigned own = stats.slot;
        cvo_dialog_fn dialog = cvo_dialog_original;
        cvo_dialog_original = tcvo_dialog;
        tcvo_dialogs = 0;
        cvo_dialogs_shown = cvo_dialogs_hidden = 0;
        cvo_armed = 1;
        stats.slot = 1;
        cvo_owner = 0;
        assert(!cvo_foreign());
        cvo_dialog_start(NULL, NULL, 1.5);
        assert(tcvo_dialogs == 1 && tcvo_dialog_time == 1.5); /* nobody's: shown */
        cvo_owner = 1;
        assert(!cvo_foreign());
        cvo_dialog_start(NULL, NULL, 2.0);
        assert(tcvo_dialogs == 2); /* its own */
        cvo_owner = 2;
        assert(cvo_foreign());
        cvo_dialog_start(NULL, NULL, 3.0);
        assert(tcvo_dialogs == 2 && cvo_dialogs_hidden == 1 && cvo_dialogs_shown == 2);
        assert(cvo_menu_hide((uintptr_t)X4P(CVO_MENU_RET)) &&
               !cvo_menu_hide((uintptr_t)X4P(CVO_MENU_RET) + 1) && !cvo_menu_hide((uintptr_t)X4P(0xbf4600u)));
        stats.slot = 2;
        assert(!cvo_foreign() && !cvo_menu_hide((uintptr_t)X4P(CVO_MENU_RET)));
        cvo_dialog_start(NULL, NULL, 4.0);
        assert(tcvo_dialogs == 3);
        cvo_armed = 0;
        stats.slot = 1;
        assert(!cvo_foreign() && !cvo_menu_hide((uintptr_t)X4P(CVO_MENU_RET))); /* not armed: as X4 */
        stats.slot = own;
        cvo_dialog_original = dialog;
        cvo_owner = 0;
        cvo_dialogs_shown = cvo_dialogs_hidden = 0;
    }
    // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    /* the screen pins on a private region: the call site, the holder's reference, the dialog listener's slot */
    {static unsigned char *region;if(!region) region=VirtualAlloc(NULL,0x3900000,MEM_RESERVE|MEM_COMMIT,PAGE_READWRITE);
     assert(region);memset(region+0xbf4540u,0xcc,0x40);
     const unsigned char mov[3]={0x48,0x8b,0x0d},call[6]={0xff,0x90,0xd8,0x01,0x00,0x00};int32_t rel=(int32_t)(CVO_MENU_HOLDER-0xbf4556u);
     memcpy(region+0xbf454fu,mov,3);memcpy(region+0xbf4552u,&rel,4);memcpy(region+CVO_MENU_CALL,call,6);
        // clang-format on
        uintptr_t fn = (uintptr_t)region + CVO_DIALOG_FN;
        memcpy(region + CVO_DIALOG_VTABLE + 8u * CVO_DIALOG_SLOT, &fn, 8);
        assert(cvo_screen_pins(region, (uintptr_t)region));
        region[CVO_MENU_CALL + 2] ^= 1;
        assert(!cvo_screen_pins(region, (uintptr_t)region));
        region[CVO_MENU_CALL + 2] ^= 1;
        rel += 8;
        memcpy(region + 0xbf4552u, &rel, 4);
        assert(!cvo_screen_pins(region, (uintptr_t)region));
        rel -= 8;
        memcpy(region + 0xbf4552u, &rel, 4);
        fn += 16;
        memcpy(region + CVO_DIALOG_VTABLE + 8u * CVO_DIALOG_SLOT, &fn, 8);
        assert(!cvo_screen_pins(region, (uintptr_t)region));
        fn -= 16;
        memcpy(region + CVO_DIALOG_VTABLE + 8u * CVO_DIALOG_SLOT, &fn, 8);
        assert(cvo_screen_pins(region, (uintptr_t)region));
    }
    test_conversation_end_look();
    test_conversation_talk_kind();
    cvo_armed = armed;
    cvo_installed = installed;
    cvo_owner = owner;
    cvo_owner_left_idle = 0;
    cvo_state = state;
    memcpy(cvo_original, originals, sizeof(originals));
    pstk_scope_slot = scope;
    mpp_generating = generating;
    mpp_armed = mpp;
    cvo_taken = cvo_busy = cvo_released = cvo_expired = cvo_dispatches = cvo_scoped = cvo_inside =
            cvo_unscoped = cvo_leave_failed = cvo_refused = 0;
    printf("conversation owner: take, may, release, grace, join state, the dispatch (nobody, slot 1, inside, another scope, no scope), the four slots PASS\n");
}
static void test_conversation_owner_native_image(const char *path) {
    unsigned char *mapped = test_pmath_map(path);
    assert(cvo_start_pins(mapped, (uintptr_t)mapped));
    assert(cvo_pins(mapped, (uintptr_t)mapped));
    {
        unsigned char copy[8];
        memcpy(copy, X4B(mapped, cvo_events[0].vtable) + 16, 8);
        X4B(mapped, cvo_events[0].vtable)[16] ^= 1;
        assert(!cvo_pins(mapped, (uintptr_t)mapped));
        memcpy(X4B(mapped, cvo_events[0].vtable) + 16, copy, 8);
    }
    assert(cvo_pins(mapped, (uintptr_t)mapped));
    assert(cvo_screen_pins(
            mapped,
            (uintptr_t)
                    mapped)); /* the conversation branch's menu call, the holder, the dialog listener's slot */
    {
        unsigned char keep = X4B(mapped, CVO_MENU_CALL)[2];
        X4B(mapped, CVO_MENU_CALL)[2] ^= 1;
        assert(!cvo_screen_pins(mapped, (uintptr_t)mapped));
        X4B(mapped, CVO_MENU_CALL)[2] = keep;
    }
    for (unsigned i = 0; i < 2; ++i) {
        const unsigned char *setup = X4B(mapped, cvo_mode_sites[i]);
        const unsigned char *end = X4B(mapped, cvo_end_sites[i]);
        int32_t rel;
        memcpy(&rel, setup + 1, sizeof(rel));
        assert(setup[0] == CVO_CALL && setup + 5 + rel == X4B(mapped, CVO_SETUP));
        memcpy(&rel, end + 1, sizeof(rel));
        assert(end[0] == CVO_CALL && end + 5 + rel == X4B(mapped, CVO_END_LOOK));
    }
    VirtualFree(mapped, 0, MEM_RELEASE);
    printf("pinned native image conversation owner verified (the four conversation events' vtables: type and dispatch; the owner's screen: the dialog listener's slot, the menu call)\n");
}

/* presentation/ui/replay/conversation_cancel.h: a menu open's cancel of the conversation of now, decided from its owner and this
 * client's slot; any other caller is X4's own. */
static unsigned test_cvc_calls;
static void *test_cvc_manager;
static unsigned char test_cvc_original(void *manager, unsigned char force) {
    assert(!force);
    test_cvc_manager = manager;
    ++test_cvc_calls;
    return 1;
}
/* Interact, transporter and hack panel all use the same owner rule.
 * With capture available the owner sends the zero-argument cancel event. */
static void test_cvc_owner_menu(unsigned char *manager) {
    assert(cvc_dispatch(cvc_sites[5], manager, 0) == 0 && cvc_refused == 2 && !test_cvc_calls);
    stats.slot = 2;
    assert(cvc_rule(cvc_sites[5]) == 1);
    stats.slot = 1;
    assert(cvc_rule(cvc_sites[6]) == 0 && cvc_rule(cvc_sites[7]) == 0);

    stats.slot = 2;
    assert(cvc_rule(cvc_sites[6]) == 1 && cvc_rule(cvc_sites[7]) == 1);
    stats.slot = 1;
    assert(cvc_rule(cvc_sites[6] - 5u) == -1 && cvc_rule(cvc_sites[7] - 5u) == -1);

    {
        const int rep_was = uirep_armed, capturing_was = pstk_capturing, mis_was = uimis_armed;
        const unsigned families_was = uirep_families, capture_was = pstk_capture_slot;
        const uint64_t start_was = pstk_capture_start, stop_was = pilot_stop, issued_was = stats.issued;
        const unsigned head_was = uirep_queue_head, count_was = uirep_queue_count;
        const LONG64 conv_was = uimis_conv_captured[UIMIS_C_CANCEL];
        uirep_queue_head = uirep_queue_count = 0;
        uirep_armed = 1;
        pstk_capturing = 1;
        pstk_capture_start = 10;
        pilot_stop = 1000;
        stats.issued = 100;
        pstk_capture_slot = 1;
        uirep_families = UIREP_FAMILY_CONVERSATION;
        uimis_armed = 0;
        assert(cvc_dispatch(cvc_sites[5], manager, 0) == 0 && cvc_refused == 3 && !uirep_queue_count);

        uimis_armed = 1;
        assert(cvc_dispatch(cvc_sites[5], manager, 0) == 1 && cvc_sent == 1 && cvc_refused == 3 &&
               !test_cvc_calls && uirep_queue_count == 1);
        {
            unsigned char op = 0, data[UIREP_EVENT_MAX];
            assert(test_uimis_queued(0, &op, data) == 2 && op == UIMIS_OP_CONVERSATION &&
                   data[0] == UIMIS_C_CANCEL && !data[1]);
        }
        assert(uimis_conv_captured[UIMIS_C_CANCEL] == conv_was + 1);
        assert(cvc_dispatch(cvc_sites[0], manager, 0) == 1 && cvc_sent == 2 && uirep_queue_count == 2);

        /* the talk asks for its own page: the menu that closes for it ends no talk, for two steps; every other end is sent */
        cvo_menu_pass((uintptr_t)X4P(CVO_MENU_RET) + 1);
        assert(!cvc_page_until);
        cvo_menu_pass((uintptr_t)X4P(CVO_MENU_RET));
        assert(cvc_page_until == 102 && cvc_dispatch(cvc_sites[0], manager, 0) == 1 && cvc_page_kept == 1 && cvc_sent == 2);
        assert(cvc_dispatch(cvc_sites[1], manager, 0) == 1 && cvc_page_kept == 1 && cvc_sent == 3);
        stats.issued = 102;
        assert(cvc_dispatch(cvc_sites[0], manager, 0) == 1 && cvc_page_kept == 2 && cvc_sent == 3 && uirep_queue_count == 3);
        stats.issued = 103;
        assert(cvc_dispatch(cvc_sites[0], manager, 0) == 1 && cvc_page_kept == 2 && cvc_sent == 4 && uirep_queue_count == 4);
        assert(!test_cvc_calls);
        cvc_page_until = 0;
        cvc_page_kept = 0;
        cvo_menus_shown = 0;

        stats.issued = 2000;
        assert(cvc_dispatch(cvc_sites[0], manager, 0) == 0 && cvc_refused == 4 && uirep_queue_count == 4);

        uirep_families = families_was;
        uimis_armed = mis_was;
        uirep_armed = rep_was;
        pstk_capturing = capturing_was;
        pstk_capture_slot = capture_was;
        pstk_capture_start = start_was;
        pilot_stop = stop_was;
        stats.issued = issued_was;
        uirep_queue_head = head_was;
        uirep_queue_count = count_was;
        uimis_conv_captured[UIMIS_C_CANCEL] = conv_was;
        uimis_row_head = uimis_row_tail = 0;
        cvc_refused = 2;
        cvc_sent = 0;
    }
}

static void test_conversation_cancel(void) {
    const int mis_was = uimis_armed;
    uimis_armed = 0;
    const uint32_t active_was = stats.active, slot_was = stats.slot;
    const DWORD ui_was = ui_thread;
    const int armed_was = cvo_armed;
    const unsigned owner_was = cvo_owner;
    unsigned char manager[0x200] = {0};
    stats.active = 1;
    ui_thread = GetCurrentThreadId();
    cvo_armed = 1;
    cvc_original_test = test_cvc_original;
    cvc_kept = cvc_refused = cvc_passed = cvc_sent = 0;
    /* player 1 talks; player 2's client opens the map (Lua OpenMenu) or a menu by name: the menu opens, nothing cancelled */
    cvo_owner = 1;
    stats.slot = 2;
    for (unsigned i = 0; i < CVC_SITES; i++) {
        assert(cvc_rule(cvc_sites[i]) == 1 && cvc_dispatch(cvc_sites[i], manager, 0) == 1);
    }
    assert(cvc_kept == CVC_SITES && !test_cvc_calls);
    /* ...player 1's own client: refused, nothing cancelled, the menu not opened */
    stats.slot = 1;
    assert(cvc_dispatch(0x2d4863u, manager, 0) == 0 && cvc_refused == 1 && !test_cvc_calls && !cvc_sent);
    test_cvc_owner_menu(manager);
    /* nobody's conversation (MD's): slot 1's */
    cvo_owner = 0;
    assert(cvc_rule(0x8c8593u) == 0);
    stats.slot = 3;
    assert(cvc_rule(0x8c8593u) == 1);
    cvo_owner = 3;
    assert(cvc_rule(0x8c86eeu) == 0); /* slot 3's own */
    /* any other caller, another thread, a stopped session: X4's own cancel */
    assert(cvc_dispatch(0xbf45a1u, manager, 0) == 1 && test_cvc_calls == 1 && test_cvc_manager == manager &&
           cvc_passed == 1); /* MD open_menu */
    assert(cvc_rule(0x2d4864u) == -1 && cvc_rule(0x2d4862u) == -1);
    ui_thread = GetCurrentThreadId() + 1;
    assert(cvc_rule(0x2d4863u) == -1);
    ui_thread = GetCurrentThreadId();
    stats.active = 0;
    assert(cvc_rule(0x2d4863u) == -1);
    stats.active = 1;
    /* the synthetic image: no pins, nothing installed, the status says so */
    assert(!cvc_installed && !cvc_install() && !strcmp(cvc_why, "pins") && cvc_intact());
    {
        char text[768];
        assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, " cancel=0/8/2/1/0:pins"));
    }
    cvc_original_test = NULL;
    cvc_kept = cvc_refused = cvc_passed = cvc_sent = 0;
    test_cvc_calls = 0;
    cvc_why = "off";
    uimis_armed = mis_was;
    stats.active = active_was;
    stats.slot = slot_was;
    ui_thread = ui_was;
    cvo_armed = armed_was;
    cvo_owner = owner_was;
    puts("Conversation cancel preserves other players and replays the owner action PASS");
}
/* Each simulated client has its own current line. Back and close end it, skip advances it. */
static struct {
    int talking[3], client, first;
    unsigned calls;
} test_cvc_input;

static int test_cvc_current(void) {
    return test_cvc_input.talking[test_cvc_input.client];
}
static void test_cvc_handler(int id) {
    if (!test_cvc_input.calls++) {
        test_cvc_input.first = id;
    }
    test_cvc_input.talking[test_cvc_input.client] = id == CVC_ID_SKIPLINE ? 2 : 0;
}
static void test_cvc_other(int id) {
    (void)id;
    ++test_cvc_input.calls;
}
static unsigned char test_cvc_cancel_ends(void *manager, unsigned char force) {
    (void)manager;
    (void)force;
    test_cvc_input.talking[test_cvc_input.client] = 0;
    return 1;
}

static void test_cvc_key(int id) {
    pstk_call((void *)test_cvc_handler, PSTK_ACTION, id, 0);
}

static void test_cvc_remote_input(unsigned char *manager) {
    test_cvc_input.client = stats.slot = pstk_capture_slot = 1;
    uirep_dispatch_depth = 1;
    test_cvc_key(CVC_ID_BACK);
    test_cvc_key(CVC_ID_CLOSE);
    test_cvc_key(CVC_ID_SKIPLINE);
    assert(!test_cvc_input.calls && !uirep_queue_count && test_cvc_current() == 1);
    for (unsigned k = 0; k < CVC_DIALOG_KEYS; k++) {
        assert(CVC_COUNT(k, CVC_O_KEPT) == 1);
        assert(!CVC_COUNT(k, CVC_O_SENT) && !CVC_COUNT(k, CVC_O_REFUSED));
    }
    pstk_call((void *)test_cvc_other, PSTK_ACTION, CVC_ID_BACK, 0);
    test_cvc_key(16);
    assert(test_cvc_input.calls == 2 && !test_cvc_current());
    test_cvc_input.talking[1] = 1;
    test_cvc_input.calls = 0;
    assert(cvc_rule(291) == 1 && cvc_dispatch(291, manager, 0) == 1);
    assert(cvc_kept == 1 && cvc_phase_hits[0] == 1);
    uirep_dispatch_depth = 0;
    uirep_ui_depth = 1;
    assert(cvc_dispatch(291, manager, 0) == 1 && cvc_phase_hits[1] == 1 && test_cvc_current() == 1);
    uirep_ui_depth = 0;
    assert(cvc_dispatch(cvc_sites[0], manager, 0) == 1 && cvc_site_hits[0] == 1);
    uirep_dispatch_depth = uirep_replaying = 1;
    assert(cvc_rule(291) == -1);
    uirep_replaying = 0;
    rid_probe_frame = 1;
    assert(cvc_rule(291) == 1);
    uirep_dispatch_depth = 0;
    uirep_ui_depth = 1;
    assert(cvc_rule(291) == -1 && !cvc_dialog_key((void *)test_cvc_handler, CVC_ID_CLOSE));
    rid_probe_frame = uirep_ui_depth = 0;
    assert(cvc_rule(291) == -1);
    assert(test_cvc_input.talking[1] == 1 && test_cvc_input.talking[2] == 1);
}

static void test_cvc_owner_input(unsigned char *manager) {
    unsigned char op = 0, data[UIREP_EVENT_MAX];
    const unsigned char bad[] = {UIMIS_C_SKIPLINE, 0, 0}, arg[] = {UIMIS_C_SKIPLINE, 1};
    const char *why = NULL;
    test_cvc_input.client = stats.slot = pstk_capture_slot = 2;
    uirep_dispatch_depth = 1;
    test_cvc_key(CVC_ID_SKIPLINE);
    assert(!test_cvc_input.calls && test_cvc_current() == 1 && uirep_queue_count == 1);
    assert(CVC_COUNT(CVC_D_SKIP, CVC_O_SENT) == 1);
    assert(test_uimis_queued(0, &op, data) == 2 && op == UIMIS_OP_CONVERSATION &&
           data[0] == UIMIS_C_SKIPLINE);
    assert(!data[1] && uimis_event_ok(2, op, data, 2, &why));
    assert(!uimis_event_ok(2, op, bad, 3, &why) && !uimis_event_ok(2, op, arg, 2, &why));
    uirep_dispatch_depth = 0;
    uirep_replaying = 1;
    for (int c = 1; c <= 2; c++) {
        test_cvc_input.client = c;
        assert(cvc_skipline_apply() == 1 && test_cvc_current() == 2);
    }
    assert(test_cvc_input.calls == 2 && test_cvc_input.first == CVC_ID_SKIPLINE && cvc_skip_applied == 2);
    uirep_replaying = 0;
    uirep_dispatch_depth = 1;
    test_cvc_input.calls = 0;
    test_cvc_key(CVC_ID_BACK);
    test_cvc_key(CVC_ID_CLOSE);
    assert(!test_cvc_input.calls && test_cvc_current() == 2 && uirep_queue_count == 3);
    assert(test_uimis_queued(1, &op, data) == 2 && data[0] == UIMIS_C_BACK);
    assert(test_uimis_queued(2, &op, data) == 2 && data[0] == UIMIS_C_CANCEL);
    assert(cvc_dispatch(291, manager, 0) == 1 && cvc_sent == 1);
    assert(uirep_queue_count == 4 && test_cvc_current() == 2);
    uirep_dispatch_depth = 0;
    uirep_replaying = 1;
    for (int c = 1; c <= 2; c++) {
        test_cvc_input.client = c;
        stats.slot = (uint32_t)c;
        assert(cvc_dispatch(1234, manager, 0) == 1 && !test_cvc_current());
    }
    uirep_replaying = 0;
    uirep_dispatch_depth = 1;
}

static void test_cvc_expired_input(void) {
    char text[1024];
    test_cvc_input.client = stats.slot = 1;
    test_cvc_key(CVC_ID_CLOSE);
    assert(test_cvc_input.calls == 1 && CVC_COUNT(CVC_D_CLOSE, CVC_O_PASSED) == 1);
    assert(!cvc_skipline_apply() && cvc_skip_refused == 1);
    test_cvc_input.client = stats.slot = 2;
    test_cvc_input.talking[2] = 1;
    stats.issued = 200000;
    test_cvc_key(CVC_ID_SKIPLINE);
    assert(test_cvc_input.calls == 1 && CVC_COUNT(CVC_D_SKIP, CVC_O_REFUSED) == 1);
    assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, " cancel_by=1/0/0/0/0/0/0/0/"));
    assert(strstr(text, "/2/1/0/0 dialog=1/1/0/0,1/1/0/1,1/1/1/0 skip=2/1"));
    cvc_dialog_ptr = NULL;
    assert(cvo_status(text, sizeof(text)) > 0 && strstr(text, " dialog=- skip="));
    cvc_dialog_ptr = test_cvc_handler;
    cvo_armed = 0;
    assert(!cvc_dialog_key((void *)test_cvc_handler, CVC_ID_CLOSE));
    cvo_armed = 1;
    stats.active = 0;
    assert(!cvc_dialog_key((void *)test_cvc_handler, CVC_ID_CLOSE));
}

static void test_conversation_cancel_input(void) {
    const uint32_t active = stats.active, slot = stats.slot;
    const DWORD thread = ui_thread;
    const int armed = cvo_armed, stopped = uirep_stopped, rep = uirep_armed;
    const int capturing = pstk_capturing, mis = uimis_armed;
    const unsigned owner = cvo_owner, families = uirep_families, capture = pstk_capture_slot;
    const LONG depth = uirep_dispatch_depth, ui = uirep_ui_depth;
    const LONG replaying = uirep_replaying, probe = rid_probe_frame;
    const uint64_t start = pstk_capture_start, stop = pilot_stop, issued = stats.issued;
    const unsigned head = uirep_queue_head, count = uirep_queue_count;
    unsigned char manager[512] = {0};
    stats.active = cvo_armed = 1;
    ui_thread = GetCurrentThreadId();
    uirep_stopped = uirep_replaying = rid_probe_frame = uirep_ui_depth = 0;
    cvc_original_test = test_cvc_cancel_ends;
    cvc_kept = cvc_refused = cvc_passed = cvc_sent = 0;
    cvc_counts_reset();
    cvc_dialog_ptr = test_cvc_handler;
    cvc_conv_current_test = test_cvc_current;
    test_cvc_input.calls = uirep_queue_head = uirep_queue_count = 0;
    uirep_armed = pstk_capturing = uimis_armed = 1;
    pstk_capture_start = 10;
    pilot_stop = 100000;
    stats.issued = 42238;
    uirep_families = UIREP_FAMILY_CONVERSATION;
    cvo_owner = 2;
    test_cvc_input.talking[1] = test_cvc_input.talking[2] = 1;
    test_cvc_remote_input(manager);
    test_cvc_owner_input(manager);
    test_cvc_expired_input();
    cvc_original_test = NULL;
    cvc_dialog_ptr = NULL;
    cvc_conv_current_test = NULL;
    cvc_kept = cvc_refused = cvc_passed = cvc_sent = 0;
    cvc_counts_reset();
    uimis_row_head = uimis_row_tail = 0;
    uirep_queue_head = head;
    uirep_queue_count = count;
    uirep_armed = rep;
    uirep_families = families;
    pstk_capturing = capturing;
    pstk_capture_slot = capture;
    pstk_capture_start = start;
    pilot_stop = stop;
    stats.issued = issued;
    uimis_armed = mis;
    uirep_dispatch_depth = depth;
    uirep_ui_depth = ui;
    uirep_replaying = replaying;
    rid_probe_frame = probe;
    uirep_stopped = stopped;
    stats.active = active;
    stats.slot = slot;
    ui_thread = thread;
    cvo_armed = armed;
    cvo_owner = owner;
    printf("owner queues back, close and skip for replay on both clients PASS\n");
}

#include "x4/conversation_cancel/test_dialog.h"

/* The real image: the entry's pin, each site a call of the entry; installed on the mapped image, the entry runs through
 * the trampoline (a manager that is not idle, no force, nothing to end: X4 answers 0 at once) and is restored. */
static void test_conversation_cancel_native_image(const char *path) {
    unsigned char *const prior = image;
    const uint32_t active_was = stats.active;
    image = test_pmath_map(path);
    assert(cvc_pins());
    for (unsigned i = 0; i < CVC_SITES; i++) {
        X4P(cvc_sites[i] - 5u)[0] ^= 1;
        assert(!cvc_pins());
        X4P(cvc_sites[i] - 5u)[0] ^= 1;
    }
    assert(cvc_pins() && cvc_install() && cvc_installed && cvc_intact() && X4P(CVC_ENTRY)[0] == 0xe9);
    test_cvc_dialog_image();
    {
        static unsigned char manager[0x200];
        int state = 4;
        memcpy(manager + 0x1a0, &state, 4);
        manager[0x1a7] = 0;
        stats.active = 0;
        cvc_passed = 0;
        assert(((cvc_fn)(void *)X4P(CVC_ENTRY))(manager, 0) == 0 &&
               cvc_passed == 1); /* stub, our rule (not a site), trampoline, X4 */
        stats.active = active_was;
    }
    X4P(CVC_ENTRY + 1)[0] ^= 1;
    assert(!cvc_intact());
    X4P(CVC_ENTRY + 1)[0] ^= 1;
    cvc_restore();
    assert(!cvc_dialog_ptr);
    assert(!cvc_installed && !memcmp(X4P(CVC_ENTRY), cvc_head, CVC_HEAD) && cvc_pins());
    cvc_passed = 0;
    cvc_why = "off";
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
    puts("Conversation cancel entry, eight menu callers, trampoline and restore PASS");
}

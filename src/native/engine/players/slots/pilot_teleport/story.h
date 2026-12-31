/* Pilot teleport, part: a story that moves a player 2..N into a room, or out of their seat (C only). */

/* ---- X4's two script actions ---- */

/* X4's scripts put the player into a ship's room with add_actor_to_room (0xbe9550: for a player a bare connect, 0x55b840)
 * and say leave_control_position (0x11336b0) before it where the player may sit. A story that slot k's player owns runs in
 * their scope, so both reached P_k: connected, P_k was X4's (stop 222 or 185); stood up by X4, its seat's records were
 * wrong. X4's own player has neither.
 *
 * On foot P_k moves at once, as player 1 does (a script may begin a talk right behind its move): X4's own connect in
 * the slot's scope inside the bodies' guard (ptele_enter_room), the room's events as for player 1, no teleport event. From
 * a seat both are only noted: at the head of the next step, the same one on every client, whether its PC is there or not,
 * out of the seat as the key does it (pfslot_owner_pass, nothing asked, as X4's move asks nothing), then the move. A
 * stand-up needs the bodies off the tree, and they are taken off between two steps only. A player in a suit boards
 * (board.h). A move that cannot be done yet (dead, dying, leaving the suit) waits PTELE_STORY_WAIT steps, then it is given
 * up: the story goes on without them, as the session does. Nobody else's move is touched.
 * Status story=installed/asked/moved/boarded/left: 1/0/0/0/0 where no such story ran, 2/... where leave_control_position's
 * entry is held by the pathing pass beside the scripts, which asks ours (x4ppath_leave_over). A late joiner whose save falls
 * between the note and the move does not know of it: not covered. The Linux gate has none of this. */
#define PTELE_STORY_MOVE 0xbe9550u /* Scripts::AddActorToRoomAction, its Execute */
#define PTELE_STORY_CALL 0xbe9ab2u /* there: the call for an actor that is no NPC */
#define PTELE_STORY_CONNECT 0x55b840u /* (actor, room, place or NULL): 1 done */
#define PTELE_STORY_LEAVE 0x11336b0u /* MD::LeaveControlPositionAction, its Execute (action, state, frame) */
#define PTELE_STORY_LEAVE_ENTRY 0x2c74d20u /* its vtable 0x2c74d08, slot 3 */
#define PTELE_STORY_WAIT 200u /* steps: three to eight seconds */
typedef void (*ptele_story_leave_fn)(void *action, void *state, void *frame);
typedef struct {
    int due;
    unsigned char *room;
    uint64_t id, tick;
    __attribute__((aligned(16))) float place[16];
} ptele_story_move;
static ptele_story_move ptele_story[PILOT_SLOTS + 1]; /* the simulation thread: noted by a script, taken by the pass */
static int ptele_story_on, ptele_story_installed;
static unsigned char *ptele_story_page, ptele_story_patched[5];
static ptele_story_leave_fn ptele_story_leave_original; /* tests: in place of X4's */
static volatile LONG64 ptele_story_asked, ptele_story_moved, ptele_story_boarded, ptele_story_left;

/* Slots 2..N by their player, 0: anybody else. */
static unsigned ptele_story_slot(const void *actor) {
    for (unsigned k = 2; actor && k <= PILOT_SLOTS; k++) {
        if (pslots[k].player == (const unsigned char *)actor) {
            return k;
        }
    }
    return 0;
}
/* Out of its seat at the head of the next step; a suit is no seat. */
static void ptele_story_rise(unsigned k) {
    const pslot_slot *s = &pslots[k];
    if (s->seated && !s->walking && !(pdeath_armed && pdeath_slots[k - 1].out)) {
        InterlockedExchangePointer(&pfslot_story_due[k], s->ship);
    }
}
static void ptele_story_do(unsigned k);
/* The call at PTELE_STORY_CALL. */
static uint64_t ptele_story_connect(void *actor, void *room, void *place) {
    static const float identity[16] = {0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    const unsigned k = ptele_story_slot(actor);
    if (!k) {
        return ptele_connect(actor, room, place);
    }
    ptele_story_move *m = &ptele_story[k];
    m->room = room;
    m->id = 0;
    (void)read_local(m->room + 8, &m->id, 8);
    m->tick = stats.issued;
    memcpy(m->place, place ? place : identity, sizeof(m->place));
    m->due = 1; /* the last one of a step counts */
    ptele_story_rise(k);
    InterlockedIncrement64(&ptele_story_asked);
    if (pslots[k].walking && pstk_scope_slot == k && pslot_frame_thread()) {
        ptele_story_do(k);
    }
    return 1;
}
/* leave_control_position: X4 asks whether its player may stand up, then stands them up. */
static void ptele_story_leave(void *action, void *state, void *frame) {
    const unsigned k = ptele_story_slot(pnat_player());
    if (!k) {
        ptele_story_leave_original(action, state, frame);
        return;
    }
    if (pfslot_fn.may_stand(pslots[k].player)) {
        ptele_story_rise(k);
    }
}

/* ---- The move ---- */

/* One due move: NULL done, else why not yet. */
static const char *ptele_story_apply(unsigned k, ptele_story_move *m) {
    double now = 0;
    if (pdeath_armed && pdeath_slots[k - 1].out == 2 && ptele_board_on()) {
        const char *held = ptele_board_note(k, m->room, m->place, 0, 1, 0); /* boarded by the death module's next pass */
        InterlockedAdd64(&ptele_story_boarded, !held);
        return held;
    }
    if (!pnat_fn.time(&now)) {
        return "time";
    }
    const int outer = ptele_connect_only; /* the room's events can start a script that moves a player again */
    ptele_connect_only = 1;
    const char *held = ptele_apply(k, now, m->room, m->place, 0, 1, 0);
    ptele_connect_only = outer;
    InterlockedAdd64(&ptele_story_moved, !held);
    return held;
}
/* A due move: done, left, or still due. In slot k's scope or outside every one. */
static void ptele_story_do(unsigned k) {
    ptele_story_move *m = &ptele_story[k];
    unsigned char *old = NULL;
    uint64_t id = 0;
    char what[48];
    (void)read_local(pslots[k].player + 0x70, &old, 8);
    const int gone = !read_local(m->room + 8, &id, 8) || !id || id != m->id;
    const char *held = gone ? "gone" : ptele_story_apply(k, m);
    if (ptele_failed) {
        return;
    }
    if (held && !gone && stats.issued - m->tick < PTELE_STORY_WAIT) {
        ptele_story_rise(k); /* seated all the same: out of the seat in the next step */
        return;
    }
    m->due = 0;
    InterlockedAdd64(&ptele_story_left, held != NULL);
    snprintf(what, sizeof(what), "story:%s", held ? held : "done");
    ptele_row(k, gone ? NULL : m->room, old, m->place, 0, 1, 0, what);
}
/* Every step behind pfslot_owner_pass (pilot_native/pass.h), outside every scope: 0 stops the game, as any failed move. */
static int ptele_story_pass(void) {
    for (unsigned k = 2; ptele_armed && k <= PILOT_SLOTS; k++) {
        if (ptele_story[k].due) {
            ptele_story_do(k);
        }
    }
    return !ptele_armed || !ptele_failed;
}

/* ---- Its install ---- */

static int ptele_story_pinned(void) {
    static const struct {
        unsigned rva, size;
        const char *sha;
    } pins[] = {{PTELE_STORY_MOVE, 0x882, "e13c8897e24572ea6d15df892a81ea5b02d7dfd9e07bba6a2a5cd1a98eed14e5"},
                {PTELE_STORY_CONNECT, 0xe5, "26425f1d82fdf691d292ff9c665fc76432c12ad57b297b16f21916b7485e83ee"},
                {PTELE_STORY_LEAVE, 0x58, "d65bac88d971a46d82bb0f1216db47cb6eb17bd83de6342aecc510af24e59ef3"}};
    for (unsigned i = 0; i < sizeof(pins) / sizeof(*pins); i++) {
        if (!hash_ok(X4P(pins[i].rva), pins[i].size, pins[i].sha)) {
            pin_failed_rva = pins[i].rva;
            return 0;
        }
    }
    return 1;
}
/* The call re-pointed through a near page of its own (the slots' is full), and back. */
static int ptele_story_call(int on) {
    int32_t rel = (int32_t)((intptr_t)(X4P(PTELE_STORY_CONNECT)) - (intptr_t)(X4P(PTELE_STORY_CALL) + 5));
    unsigned char original[5] = {0xe8, 0, 0, 0, 0};
    DWORD old, ignored;
    memcpy(original + 1, &rel, 4);
    if (!on) {
        return pview_cas(PTELE_STORY_CALL, ptele_story_patched, original, 5);
    }
    if ((!ptele_story_page && !(ptele_story_page = pslot_alloc_page())) ||
        !VirtualProtect(ptele_story_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    pview_abs_jump(ptele_story_page, (void *)ptele_story_connect);
    if (!VirtualProtect(ptele_story_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), ptele_story_page, PVIEW_PAGE);
    rel = (int32_t)((intptr_t)ptele_story_page - (intptr_t)(X4P(PTELE_STORY_CALL) + 5));
    ptele_story_patched[0] = 0xe8;
    memcpy(ptele_story_patched + 1, &rel, 4);
    return pview_cas(PTELE_STORY_CALL, original, ptele_story_patched, 5);
}
/* leave_control_position's entry ours, or X4's again: 0 not done, 1 changed here, 2 the pathing pass holds it and asks ours. */
static int ptele_story_entry(int on) {
    void *const own = (void *)ptele_story_leave, *const x4 = (void *)(X4P(PTELE_STORY_LEAVE));
    ptele_story_leave_original = (ptele_story_leave_fn)x4;
    if (x4ppath_leave_over(on ? own : NULL)) {
        return 2;
    }
    if (script_rng_slot_swap(PTELE_STORY_LEAVE_ENTRY, on ? x4 : own, on ? own : x4)) {
        return 1;
    }
    (void)x4ppath_leave_over(on ? NULL : own);
    return 0;
}
/* With the teleport's entry (ptele_install): both or none. */
static int ptele_story_install(int on) {
    if (!on == !ptele_story_installed || (on && !ptele_story_on)) {
        return 1;
    }
    const int entry = ptele_story_entry(on);
    if (!entry) {
        return 0;
    }
    if (!ptele_story_call(on)) {
        (void)ptele_story_entry(!on);
        return 0;
    }
    ptele_story_installed = on ? entry : 0;
    return 1;
}
/* gate.pilot_teleport's, before its entry is installed. */
static void ptele_story_arm(void) {
    memset(ptele_story, 0, sizeof(ptele_story));
    ptele_story_asked = ptele_story_moved = ptele_story_boarded = ptele_story_left = 0;
    ptele_connect = (uint64_t (*)(void *, void *, void *))(X4P(PTELE_STORY_CONNECT));
    ptele_story_on = 1;
}

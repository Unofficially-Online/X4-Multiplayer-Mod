/* presentation/render/head_own.h: whose cockpit head the camera keeps (synthetic: the universe, the camera, its links, X4's head maker
 * and unlink are substituted; the entries, the trampoline's source bytes, the walk's slots and the callers are checked
 * against the image below). */
static unsigned char test_hown_universe[0x400], test_hown_camera[0x900];
static unsigned char *test_hown_at; /* the universe pointer */
static void *test_hown_head_vt[64], *test_hown_other_vt[64];
static unsigned char test_hown_links[256][0x100];
static unsigned test_hown_used, test_hown_made, test_hown_unlinked;
static unsigned char test_hown_isa_head(void *link, int cls) {
    (void)link;
    return cls == HOWN_HEAD_CLASS;
}
static unsigned char test_hown_isa_other(void *link, int cls) {
    (void)link;
    (void)cls;
    return 0;
}
static void *test_hown_next(void *link) {
    void *next;
    memcpy(&next, (unsigned char *)link + PWCAM_NEXT, 8);
    return next;
}
static unsigned char *test_hown_link(void *const *vt, const void *owner, unsigned char *next) {
    unsigned char *l = test_hown_links[test_hown_used++];
    assert(test_hown_used <= 256);
    memset(l, 0, 0x100);
    memcpy(l, &vt, 8);
    memcpy(l + HOWN_OWNER, &owner, 8);
    memcpy(l + PWCAM_NEXT, &next, 8);
    return l;
}
static unsigned char *test_hown_first(void) {
    unsigned char *l;
    memcpy(&l, test_hown_camera + HOWN_CHAIN, 8);
    return l;
}
/* X4's d895a0 as far as the camera goes: a head for the controller in front of the chain, when the chain holds none. */
/* The thread's dice in this test; X4's head draws one number for each axis it sways about, also in place of a head
 * that is there already. */
static uint64_t test_hown_dice;
static uint64_t *test_hown_word(void) {
    return &test_hown_dice;
}
static void test_hown_original(void *controller) {
    test_hown_dice += 2;
    for (unsigned char *l = test_hown_first(); l; l = test_hown_next(l)) {
        if (*(void **)(void *)l == (void *)test_hown_head_vt) {
            return;
        }
    }
    unsigned char *const head = test_hown_link(test_hown_head_vt, controller, test_hown_first());
    memcpy(test_hown_camera + HOWN_CHAIN, &head, 8);
    ++test_hown_made;
}
static void *test_hown_unlink(void *camera, void *link) {
    unsigned char *prev = NULL;
    assert(camera == (void *)test_hown_camera);
    for (unsigned char *l = test_hown_first(); l; prev = l, l = test_hown_next(l)) {
        if (l == link) {
            unsigned char *const next = test_hown_next(l);
            if (prev) {
                memcpy(prev + PWCAM_NEXT, &next, 8);
            } else {
                memcpy(test_hown_camera + HOWN_CHAIN, &next, 8);
            }
            ++test_hown_unlinked;
            return next;
        }
    }
    assert(0);
    return NULL;
}
/* The slot whose head is first on the camera (0: none). */
static const void *test_hown_owner(void) {
    for (unsigned char *l = test_hown_first(); l; l = test_hown_next(l)) {
        if (*(void **)(void *)l == (void *)test_hown_head_vt) {
            void *o;
            memcpy(&o, l + HOWN_OWNER, 8);
            return o;
        }
    }
    return NULL;
}
static unsigned test_hown_heads(void) {
    unsigned n = 0;
    for (unsigned char *l = test_hown_first(); l; l = test_hown_next(l)) {
        n += *(void **)(void *)l == (void *)test_hown_head_vt;
    }
    return n;
}
static void test_hown_end(void *controller) {
    pslot_ending = controller;
    pslot_ending_thread = GetCurrentThreadId();
    hown_drop();
    pslot_ending = NULL;
    pslot_ending_thread = 0;
}
/* A link of `owner`'s head (or a shake, owner NULL) in front of the camera's chain, as X4 puts a new one. */
static unsigned char *test_hown_push(const void *owner) {
    unsigned char *const link =
            test_hown_link(owner ? test_hown_head_vt : test_hown_other_vt, owner, test_hown_first());
    memcpy(test_hown_camera + HOWN_CHAIN, &link, 8);
    return link;
}
/* A players' game on 0.29.4 (26 Dec): the end of a controller behind a long fight's shakes, on every client's camera: its head
 * goes. Called with the anchor link alone on the camera, as the tests behind it. */
static void test_head_own_long_fight(unsigned char *c1, unsigned char *c2) {
    unsigned char *const anchor = test_hown_first();
    static const unsigned shakes[] = {0, 1, 62, 63, 64, 65, 170, 240};
    hown_mode = HOWN_ON;
    for (unsigned own = 1; own <= 2; own++) {
        unsigned char *const mine = own == 1 ? c1 : c2, *const other = own == 1 ? c2 : c1;
        hown_own_test = own;
        for (unsigned i = 0; i < sizeof(shakes) / sizeof(shakes[0]); i++) {
            const LONG64 dropped = hown_dropped, kept = hown_kept, cut = hown_cut;
            test_hown_used = 1;
            (void)test_hown_push(mine);
            for (unsigned n = 0; n < shakes[i]; n++) {
                (void)test_hown_push(NULL);
            }
            test_hown_end(other);
            assert(test_hown_heads() == 1 && hown_kept == kept + 1 && hown_dropped == dropped);
            test_hown_end(mine);
            assert(!test_hown_heads() && hown_dropped == dropped + 1 && hown_cut == cut);
            assert(hown_links >= (LONG64)shakes[i] + 2); /* the anchor too, at the first end */
            memcpy(test_hown_camera + HOWN_CHAIN, &anchor, 8);
        }
    }
    /* Two heads of one controller: both go. */
    test_hown_used = 1;
    (void)test_hown_push(c2);
    (void)test_hown_push(NULL);
    (void)test_hown_push(c2);
    test_hown_end(c2);
    assert(!test_hown_heads() && test_hown_first() && test_hown_first() != anchor);
    memcpy(test_hown_camera + HOWN_CHAIN, &anchor, 8);
}
/* A controller's pathing state: there while it lives, 0 from its end on. */
static void test_hown_state(unsigned char *controller, uintptr_t state) {
    memcpy(controller + HOWN_CONTROLLER_STATE, &state, 8);
}
static void *test_hown_owner_of(const unsigned char *link) {
    void *owner;
    memcpy(&owner, link + HOWN_OWNER, 8);
    return owner;
}
/* X4's pose of a head: it reads through the controller, so a head has a living one or none. */
static unsigned test_hown_posed;
static void *test_hown_pose(void *link, float *out, double time, unsigned char replace) {
    const unsigned char *const owner = test_hown_owner_of(link);
    uintptr_t vt = 0, state = 0;
    (void)out;
    (void)time;
    (void)replace;
    if (owner) {
        memcpy(&vt, owner, 8);
        memcpy(&state, owner + HOWN_CONTROLLER_STATE, 8);
        assert(state && vt == hown_controller_vtable);
    }
    ++test_hown_posed;
    return link;
}
/* Another part of that game: inside slot k's scope X4 hangs the camera with player 1 lent to it as the universe's
 * player, and asks for a head for player 1's controller. Not on client k. A slot's own new controller, in no
 * record yet, gets its head. */
static void test_head_own_lent_player(unsigned char *c1) {
    static unsigned char player1[16], player_k[16], fresh[0x100];
    unsigned char *const saved_p1 = pslot_p1, *const anchor = test_hown_first();
    void *const lent = player1, *const slot_player = player_k;
    pslot_p1 = player1;
    test_hown_state(fresh, 0x5000);
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const LONG64 skipped = hown_skipped;
        hown_own_test = pstk_scope_slot = k;
        test_hown_used = 1;
        memcpy(test_hown_universe + HOWN_UNIVERSE_PLAYER, &lent, 8);
        hown_make(c1);
        assert(!test_hown_heads() && hown_skipped == skipped + 1);
        memcpy(test_hown_universe + HOWN_UNIVERSE_PLAYER, &slot_player, 8);
        hown_make(fresh);
        assert(test_hown_owner() == fresh && hown_skipped == skipped + 1);
        memcpy(test_hown_camera + HOWN_CHAIN, &anchor, 8);
    }
    /* On player 1's own client the same call makes its head. */
    hown_own_test = 1;
    test_hown_used = 1;
    memcpy(test_hown_universe + HOWN_UNIVERSE_PLAYER, &lent, 8);
    hown_make(c1);
    assert(test_hown_owner() == c1);
    memcpy(test_hown_camera + HOWN_CHAIN, &anchor, 8);
    memset(test_hown_universe + HOWN_UNIVERSE_PLAYER, 0, 8);
    pstk_scope_slot = 0;
    pslot_p1 = saved_p1;
}
/* The frame's own call sweeps (the gate's tick never runs on the frame thread): another slot's head, and one whose
 * controller is gone; the walk's length is told. */
static void test_head_own_frame(unsigned char *c1, unsigned char *c2) {
    static unsigned char gone[0x100], ship2[0x400];
    unsigned char *const anchor = test_hown_first(), *c = c2;
    pslot_slot *const s = &pslots[2];
    const int installed = hown_installed;
    const uint64_t issued = stats.issued;
    const LONG64 swept = hown_swept, dead = hown_dead, sweeps = hown_sweeps, cut = hown_cut;
    hown_installed = 1;
    stats.issued = 0;
    hown_own_test = 2;
    test_hown_used = 1;
    (void)test_hown_push(c1);
    (void)test_hown_push(gone);
    (void)test_hown_push(c2);
    for (unsigned n = 0; n < 100; n++) {
        (void)test_hown_push(NULL);
    }
    hown_frame();
    assert(test_hown_heads() == 1 && test_hown_owner() == c2 && hown_swept == swept + 1 &&
           hown_dead == dead + 1 && hown_sweeps == sweeps + 1 && hown_links >= 104 && hown_cut == cut);
    /* Player 2 in player 1's last ship, its new controller in no record yet: its own head stays. */
    unsigned char *const ship1 = pilot_slots[0].object;
    memcpy(ship2 + HOWN_SHIP_CONTROLLER, &c, 8);
    pilot_slots[0].object = s->ship = ship2;
    s->controller = NULL;
    s->seated = 1;
    s->walking = s->at_post = 0;
    hown_frame();
    assert(hown_slot_of(c2) == 2 && test_hown_heads() == 1 && hown_swept == swept + 1);
    /* Up from that seat, player 1 sits down there: player 1's. */
    s->walking = 1;
    hown_frame();
    assert(hown_slot_of(c2) == 1 && !test_hown_heads() && hown_swept == swept + 2);
    pilot_slots[0].object = ship1;
    s->controller = c2;
    s->ship = NULL;
    s->seated = s->walking = 0;
    hown_installed = installed;
    stats.issued = issued;
    memcpy(test_hown_camera + HOWN_CHAIN, &anchor, 8);
}
/* A head whose controller is gone is posed without one, whoever left it there; and one that the walk camera has
 * taken off the camera for a scope loses its controller at the end. */
static void test_head_own_pose(unsigned char *c1) {
    static void *stock_vt[1], *base_vt[1];
    static unsigned char gone[0x100];
    unsigned char *const anchor = test_hown_first(), *const saved = pwcam_saved;
    void *vt = stock_vt;
    const fpcb_pose_fn pose = fpcb_pose_of[0];
    const int open = pwcam_open;
    const LONG64 asked = hown_posed, guarded = hown_gone, dead = hown_dead;
    float out[16] = {0};
    fpcb_pose_of[0] = test_hown_pose;
    test_hown_posed = 0;
    hown_controller_vtable = (uintptr_t)stock_vt;
    memcpy(c1, &vt, 8);
    memcpy(gone, &vt, 8);
    test_hown_used = 1;
    unsigned char *link = test_hown_push(c1);
    (void)fpcb_head_pose(link, out, 1.0, 0);
    assert(test_hown_owner_of(link) == c1 && hown_gone == guarded);
    /* its state is cleared; then: only its table is the base class's (the memory in another's hands) */
    link = test_hown_push(gone);
    (void)fpcb_head_pose(link, out, 1.0, 0);
    assert(!test_hown_owner_of(link) && hown_gone == guarded + 1);
    (void)fpcb_head_pose(link, out, 1.0, 0);
    vt = base_vt;
    memcpy(gone, &vt, 8);
    test_hown_state(gone, 0x5000);
    link = test_hown_push(gone);
    (void)fpcb_head_pose(link, out, 1.0, 0);
    assert(!test_hown_owner_of(link) && hown_gone == guarded + 2 && hown_posed == asked + 4 &&
           test_hown_posed == 4);
    fpcb_pose_of[0] = pose;
    /* Behind the walk camera. */
    hown_own_test = 1;
    memcpy(test_hown_camera + HOWN_CHAIN, &anchor, 8);
    test_hown_used = 1;
    link = test_hown_push(c1);
    memcpy(test_hown_camera + HOWN_CHAIN, &anchor, 8);
    pwcam_saved = link;
    pwcam_open = 1;
    test_hown_end(c1);
    assert(!test_hown_owner_of(link) && hown_dead == dead + 1);
    pwcam_open = open;
    pwcam_saved = saved;
    memcpy(test_hown_camera + HOWN_CHAIN, &link, 8);
    hown_sweep();
    assert(test_hown_first() == anchor && hown_dead == dead + 2);
    hown_controller_vtable = 0;
}
static void test_head_own(void) {
    static unsigned char c1[0x100], c2[0x100], c3[0x100], ship1[0x400];
    static pslot_slot saved_slots[PILOT_SLOTS + 1];
    unsigned char *const saved_ship = pilot_slots[0].object, *none = NULL;
    const unsigned saved_count = pilot_slot_count, saved_scope = pstk_scope_slot;
    const DWORD saved_ui = ui_thread;
    const int saved_mode = hown_mode;
    memcpy(saved_slots, pslots, sizeof(pslots));
    for (unsigned i = 0; i < 64; i++) {
        test_hown_head_vt[i] = test_hown_other_vt[i] = NULL;
    }
    test_hown_head_vt[HOWN_ISA_SLOT] = (void *)test_hown_isa_head;
    test_hown_head_vt[HOWN_NEXT_SLOT] = (void *)test_hown_next;
    test_hown_other_vt[HOWN_ISA_SLOT] = (void *)test_hown_isa_other;
    test_hown_other_vt[HOWN_NEXT_SLOT] = (void *)test_hown_next;
    memset(test_hown_universe, 0, sizeof(test_hown_universe));
    memset(test_hown_camera, 0, sizeof(test_hown_camera));
    {
        unsigned char *c = test_hown_camera;
        memcpy(test_hown_universe + HOWN_CAMERA, &c, 8);
    }
    test_hown_at = test_hown_universe;
    hown_universe = (unsigned char *const volatile *)&test_hown_at;
    hown_head_vtable = (uintptr_t)test_hown_head_vt;
    hown_make_original = test_hown_original;
    hown_unlink = test_hown_unlink;
    {
        unsigned char *c = c1;
        memcpy(ship1 + HOWN_SHIP_CONTROLLER, &c, 8);
    }
    pilot_slots[0].object = ship1;
    if (pilot_slot_count < 1) {
        pilot_slot_count = 1;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pslots[k].controller = NULL;
    }
    pslots[2].controller = c2;
    pslots[3].controller = c3;
    test_hown_state(c1, 0x5000);
    test_hown_state(c2, 0x5000);
    test_hown_state(c3, 0x5000);
    test_hown_state(ship1, 0x5000);
    ui_thread = GetCurrentThreadId();
    pstk_scope_slot = 0;
    hown_asked = hown_made = hown_skipped = hown_dropped = hown_kept = hown_plain = hown_foreign =
            hown_swept = hown_dice = 0;
    test_hown_dice = 0x1234;
    hown_word_test = test_hown_word;
    test_hown_used = test_hown_made = test_hown_unlinked = 0;
    /* The seat's UI anchor link: the chain X4 keeps behind the head. */
    {
        unsigned char *const anchor = test_hown_link(test_hown_other_vt, NULL, NULL);
        memcpy(test_hown_camera + HOWN_CHAIN, &anchor, 8);
    }
    assert(hown_slot_of(c1) == 1 && hown_slot_of(c2) == 2 && hown_slot_of(c3) == 3 && !hown_slot_of(ship1) &&
           !hown_slot_of(NULL));
    /* Client 1 (its own slot 1), on: X4's own player's take of control makes its head, as stock. */
    hown_own_test = 1;
    hown_mode = HOWN_ON;
    hown_make(c1);
    assert(test_hown_made == 1 && test_hown_owner() == c1 && hown_made == 1 && !hown_skipped);
    assert(test_hown_dice == 0x1234 && hown_dice == 1); /* no other client draws them: the word is as it was */
    /* The 7 Dec case: slot 2's stand-up (its controller's end) dropped player 1's head; now player 1 keeps it. */
    test_hown_end(c2);
    assert(test_hown_owner() == c1 && !test_hown_unlinked && hown_kept == 1 && !hown_dropped);
    /* ...and slot 2's next seat (its take of control in its scope) makes none here. Nor slot 3's (players 2..N). */
    pstk_scope_slot = 2;
    hown_make(c2);
    pstk_scope_slot = 3;
    hown_make(c3);
    pstk_scope_slot = 0;
    assert(test_hown_made == 1 && hown_skipped == 2 && test_hown_owner() == c1);
    /* With player 1 off its seat (its head dropped at its own stand-up), slot 2 sits: no head made for C_2 ... */
    test_hown_end(c1);
    assert(!test_hown_owner() && hown_dropped == 1 && test_hown_unlinked == 1 && test_hown_first());
    pstk_scope_slot = 2;
    hown_make(c2);
    pstk_scope_slot = 0;
    assert(!test_hown_owner() && hown_skipped == 3);
    /* ... so player 1's own sit-down makes player 1's. */
    hown_make(c1);
    assert(test_hown_owner() == c1 && test_hown_made == 2);
    /* Another slot's controller outside its scope (a camera change through 9fc550 there): none. Another thread's scope: the controller decides. */
    hown_make(c3);
    assert(hown_skipped == 4 && test_hown_made == 2);
    pstk_scope_slot = 2;
    ui_thread = GetCurrentThreadId() + 1;
    hown_make(c1);
    ui_thread = GetCurrentThreadId();
    pstk_scope_slot = 0;
    assert(hown_skipped == 4 && hown_made == 3 &&
           test_hown_made == 2); /* passed on to X4's: it had one already */
    /* A camera's making (no controller's end known): X4's rule, the first head off. */
    hown_drop();
    assert(!test_hown_owner() && hown_plain == 1 && test_hown_unlinked == 2);
    {
        char row[2048];
        assert(hown_status(row, sizeof(row)) && strstr(row, " mode=on asked=") &&
               strstr(row, " head=0 foreign=0 own=1 "));
    }
    /* Client 2 (its own slot 2): its own slot's sit-down in its scope makes its head; slot 3's in its scope none, nor X4's
     * own player's (slot 1's) outside every scope; slot 3's end keeps it, slot 2's end drops it. */
    hown_own_test = 2;
    pstk_scope_slot = 3;
    hown_make(c3);
    pstk_scope_slot = 2;
    hown_make(c2);
    pstk_scope_slot = 0;
    assert(test_hown_owner() == c2 && test_hown_made == 3 && hown_skipped == 5);
    hown_make(c1);
    assert(test_hown_owner() == c2 && test_hown_heads() == 1 && hown_skipped == 6);
    {
        char row[2048];
        assert(hown_status(row, sizeof(row)) && strstr(row, " head=2 foreign=0 own=2 "));
    }
    test_hown_end(c3);
    assert(test_hown_owner() == c2 && hown_kept == 2);
    test_hown_end(c2);
    assert(!test_hown_owner() && hown_dropped == 2);
    /* Client 3: slot 2's scope none, its own slot 3's made. */
    hown_own_test = 3;
    pstk_scope_slot = 2;
    hown_make(c2);
    pstk_scope_slot = 3;
    hown_make(c3);
    pstk_scope_slot = 0;
    assert(test_hown_owner() == c3 && test_hown_heads() == 1 && hown_skipped == 7);
    /* Heads on client 3's camera made before the hooks: slot 2's and X4's own player's (the load's). The row names them,
     * counted foreign; the sweep (outside every scope) takes both off and keeps its own and one of no known controller. */
    {
        unsigned char *const other = test_hown_link(test_hown_head_vt, c2, test_hown_first());
        memcpy(test_hown_camera + HOWN_CHAIN, &other, 8);
        unsigned char *const load = test_hown_link(test_hown_head_vt, c1, test_hown_first());
        memcpy(test_hown_camera + HOWN_CHAIN, &load, 8);
        unsigned char *const odd = test_hown_link(test_hown_head_vt, ship1, test_hown_first());
        memcpy(test_hown_camera + HOWN_CHAIN, &odd, 8);
        char row[2048];
        assert(hown_status(row, sizeof(row)) && strstr(row, " swept=0 dice=5 head=?+1+2+3 foreign=1 own=3 "));
        pstk_scope_slot = 3;
        hown_sweep();
        pstk_scope_slot = 0;
        assert(test_hown_heads() == 4 && !hown_swept);
        InterlockedExchange(&pres_open, 1);
        hown_sweep();
        InterlockedExchange(&pres_open, 0);
        assert(test_hown_heads() == 4 && !hown_swept);
        ui_thread = GetCurrentThreadId() + 1;
        hown_sweep();
        ui_thread = GetCurrentThreadId();
        assert(test_hown_heads() == 4 && !hown_swept);
        hown_sweep();
        assert(test_hown_heads() == 2 && hown_swept == 2 && test_hown_owner() == ship1);
        test_hown_unlink(test_hown_camera, odd);
        assert(test_hown_owner() == c3);
        assert(hown_status(row, sizeof(row)) && strstr(row, " swept=2 dice=5 head=3 foreign=1 own=3 "));
    }
    test_hown_end(c3);
    assert(!test_hown_heads());
    /* Observe: counted, X4 does as it does: slot 2's seat makes a head on client 1, slot 2's end drops player 1's. */
    hown_own_test = 1;
    hown_mode = HOWN_OBSERVE;
    assert(test_hown_dice == 0x1234 && hown_dice == 5);
    pstk_scope_slot = 2;
    hown_make(c2);
    pstk_scope_slot = 0;
    assert(test_hown_owner() == c2 && hown_skipped == 8);
    assert(test_hown_dice == 0x1236 && hown_dice == 5); /* observe: X4's draws stay */
    hown_sweep();
    assert(test_hown_owner() == c2 && hown_swept == 2); /* observe: no sweep */
    test_hown_end(c2);
    assert(!test_hown_heads());
    hown_make(c1);
    assert(test_hown_owner() == c1);
    test_hown_end(c3);
    assert(!test_hown_heads() && hown_kept == 3); /* observe: dropped as X4 does, counted as kept */
    test_head_own_long_fight(c1, c2);
    test_head_own_lent_player(c1);
    test_head_own_frame(c1, c2);
    test_head_own_pose(c1);
    hown_own_test = 1;
    /* No universe, no camera: nothing. */
    test_hown_at = NULL;
    hown_mode = HOWN_ON;
    test_hown_end(c1);
    hown_drop();
    {
        char row[2048];
        assert(hown_status(row, sizeof(row)) && strstr(row, " head=- "));
    }
    test_hown_at = test_hown_universe;
    /* A link with a zeroed vtable on the camera chain stops hown_heads safely instead of faulting. */
    {
        unsigned char dead_link[0xa0];
        memset(dead_link, 0, sizeof(dead_link));
        unsigned char *dead_ptr = dead_link;
        memcpy(test_hown_camera + HOWN_CHAIN, &dead_ptr, 8);
        hown_mode = HOWN_ON;
        test_hown_end(c1);
        hown_drop();
        memset(test_hown_camera + HOWN_CHAIN, 0, 8);
    }
    /* Arming refuses an unknown mode and a late call. */
    {
        const int installed = hown_installed;
        hown_installed = 0;
        assert(!hown_arm(3));
        const uint64_t issued = stats.issued;
        stats.issued = 5;
        assert(!hown_arm(HOWN_ON));
        stats.issued = issued;
        hown_installed = installed;
    }
    pilot_slots[0].object = saved_ship;
    pilot_slot_count = saved_count;
    pstk_scope_slot = saved_scope;
    ui_thread = saved_ui;
    hown_mode = saved_mode;
    memcpy(pslots, saved_slots, sizeof(pslots));
    hown_own_test = 0;
    hown_universe = NULL;
    hown_head_vtable = 0;
    hown_make_original = NULL;
    hown_unlink = NULL;
    hown_asked = hown_made = hown_skipped = hown_dropped = hown_kept = hown_plain = hown_foreign =
            hown_swept = hown_dice = 0;
    hown_word_test = NULL;
    (void)none;
    puts("head own: on client 1 another slot's end keeps player 1's head and its seat makes none (slots 2 and 3), player 1's own "
         "end drops its head and its seat makes it; on client 2 and 3 their own slot's seat makes theirs and another slot's or X4's "
         "player's none; a camera's making drops the first head as X4 does; the row names the heads and counts another slot's, "
         "the sweep takes them off outside every scope and in every frame; a controller's end finds its head behind 240 shakes; a head whose controller is gone is posed with none; "
         "player 1 lent to X4 in a slot's scope makes none there; observe lets "
         "X4 do it; arming refuses another mode and a late call PASS");
}
#include "x4/head_own/test_camera_image.h"

/* On X4 9.00's own image: the pins, the two entries' first instructions, the walk's slots in 0xd89840, the head's callers
 * (a take of control's two) and the destructor's call, and the pins of other modules through the hooks. */
static void test_head_own_native_image(const char *path) {
    unsigned char *const m = test_pmath_map(path);
    assert(hash_ok(X4B(m, HOWN_MAKE), HOWN_MAKE_PIN, HOWN_MAKE_SHA) &&
           !memcmp(X4B(m, HOWN_MAKE), hown_make_head, 5));
    assert(hash_ok(X4B(m, HOWN_DROP), HOWN_DROP_SIZE, HOWN_DROP_SHA) &&
           !memcmp(X4B(m, HOWN_DROP), hown_drop_head, 5));
    assert(hash_ok(X4B(m, HOWN_UNLINK), HOWN_UNLINK_SIZE, HOWN_UNLINK_SHA));
    /* 0xd89840: the universe's camera +0x3d0, its +0x20, IsOfClass (+0x18) with 7, the next link (+0xa0), then 0x9828a0 */
    assert(!memcmp(X4B(m, HOWN_DROP) + 0x15, "\x48\x8b\xb8\xd0\x03\x00\x00", 7) &&
           !memcmp(X4B(m, HOWN_DROP) + 0x26, "\x48\x8b\x5f\x20", 4));
    assert(!memcmp(X4B(m, HOWN_DROP) + 0x33, "\xba\x07\x00\x00\x00\x48\x8b\xcb\xff\x50\x18", 11) &&
           !memcmp(X4B(m, HOWN_DROP) + 0x48, "\xff\x90\xa0\x00\x00\x00", 6));
    {
        int32_t rel;
        const unsigned call = HOWN_DROP + 0x6bu;
        assert(X4B(m, call)[0] == 0xe8);
        memcpy(&rel, X4B(m, call) + 1, 4);
        assert(X4REL(call + 5u, rel) == HOWN_UNLINK);
    }
    /* the class 7 head: its IsOfClass and its owner, the controller d895a0 stores at +0x90 */
    {
        void *const *const vt = (void *const *)(void *)(X4B(m, PWCAM_HEAD_VTABLE));
        assert(vt[HOWN_ISA_SLOT] == (void *)(X4B(m, 0x9778e0u)));
    }
    /* callers: the destructor's and the camera making's drop, a take of control's two makes (0xd83550, 0xd83ae0), the camera making's */
    static const uint32_t calls[5][2] = {{0xd849e3u, HOWN_DROP},
                                         {0x71a769u, HOWN_DROP},
                                         {0xd8383fu, HOWN_MAKE},
                                         {0xd83dbbu, HOWN_MAKE},
                                         {0x71a792u, HOWN_MAKE}};
    for (unsigned i = 0; i < 5; i++) {
        int32_t rel;
        assert(X4B(m, calls[i][0])[0] == 0xe8);
        memcpy(&rel, X4B(m, calls[i][0]) + 1, 4);
        assert(X4REL(calls[i][0] + 5u, rel) == calls[i][1]);
    }
    /* With the hooks in, the walk and seat cameras' pin of 0xd89840 still sees X4's bytes. */
    {
        unsigned char *const base = pnat_base;
        const int installed = hown_installed;
        unsigned char head[2][5];
        int seen = 0;
        static const unsigned char jump[5] = {0xe9, 0x11, 0x22, 0x33, 0x44};
        memcpy(head[0], X4B(m, HOWN_MAKE), 5);
        memcpy(head[1], X4B(m, HOWN_DROP), 5);
        memcpy(X4B(m, HOWN_MAKE), jump, 5);
        memcpy(X4B(m, HOWN_DROP), jump, 5);
        pnat_base = m;
        hown_installed = 1;
        assert(!hash_ok(X4B(m, HOWN_DROP), HOWN_DROP_SIZE, HOWN_DROP_SHA) &&
               fpcb_pin_hash(m, HOWN_DROP, HOWN_DROP_SIZE, HOWN_DROP_SHA));
        assert(fpcb_pin_hash(m, HOWN_MAKE, HOWN_MAKE_PIN, HOWN_MAKE_SHA) &&
               !fpcb_pin_hash(m, HOWN_DROP, HOWN_DROP_SIZE, HOWN_MAKE_SHA));
        assert(fpcb_pin_hash(m, HOWN_UNLINK, HOWN_UNLINK_SIZE, HOWN_UNLINK_SHA) &&
               !hown_pin_view(m, HOWN_UNLINK, HOWN_UNLINK_SIZE, HOWN_UNLINK_SHA, &seen));
        hown_installed = 0;
        assert(!fpcb_pin_hash(m, HOWN_DROP, HOWN_DROP_SIZE, HOWN_DROP_SHA));
        memcpy(X4B(m, HOWN_MAKE), head[0], 5);
        memcpy(X4B(m, HOWN_DROP), head[1], 5);
        pnat_base = base;
        hown_installed = installed;
    }
    test_hown_camera_image(m);
    test_hown_tele_image(m);
    VirtualFree(m, 0, MEM_RELEASE);
    puts("head own native image: the pins and the two entries' first instructions, 0xd89840's walk and unlink, the head's IsOfClass, "
         "the destructor's call and the two takes of control, the walk and seat cameras' pin through the hooks PASS");
}

#include "x4/head_own/test_camera_moves.h"

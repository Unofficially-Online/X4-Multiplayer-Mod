/* Pilot join modules, part: the walking controllers at the join save T, on foot or not.
 * X4's save writes the walking controller (U::FirstPersonController) in a few numbers as text and leaves the rest out; a
 * load begins with a new one. So a joiner stood 1e-6 m beside the session's player 1, without the speed, and made the
 * walking body, which takes two object numbers, in the first step it played.
 * Two halves:
 * - after T, before the save, every playing client ends player 1's walking body as X4 does with the
 *   controller (0xd7cc30), on foot and in the suit: X4 keeps a body it once made, a joiner makes it in T+1.
 *   In a ship's seat it stays, with floor and posture: a joiner's load ends with one, and T+1 makes none.
 *   The bodies players 2..8 keep in their seats go: a joiner has none until they stand up.
 *   Player 1 is told that the posture is over, as X4's update does at a change. X4 makes the body anew in the next
 *   update (0xd7cf00) and begins the posture: in step T+1 on every client, the joiner too.
 *   The floor under its feet goes the same way, by X4's own setter (0xd7df10) as X4 itself takes it off before a new
 *   place (0xd7ddf0): place, speed and view turn back from the floor's frame into the room's, a hold on the component is
 *   given back. The update of T+1 asks the new body what it stands on and sets the floor again, from the same numbers.
 * - the controller's numbers go with b1 (hands.h): what X4's own copy of one copies (0xd66e30), without its addresses.
 *   The joiner takes them twice: at its admission, before any step (pjoin_walk_early: X4 answers from them
 *   where player 1 is, and the scripts of T+1 ask before the slots' pass), and in that pass with the rest.
 * Row JOIN_WALK_AGAIN, every client behind T+1: whether player 1 has a body again; alike on every PC.
 * Row JOIN_WALK, every playing client at T: what player 1 does (pfoot_state), whether X4 has them sitting,
 * whether a body and a floor ended (0:0 in a ship's seat), how many bodies of players 2..8, the posture, and
 * apart=, on the PC that made the package: its bytes that are not the controller's by then (0; -1: none made).
 * Row JOIN_FEET, the joiner at its admission: the bytes that differed, the load's place, the session's.
 * A third use: a player on foot whom one PC alone moved is everybody's again (pilot_foot_body/told_place.h). There every PC
 * begins with the same controller, at the place that PC told (pjoin_walk_anew).
 * History: docs/native/history/pilot_join.md, 24, 25 and 27 Dec */

#define PJOIN_WALK_READY 0x80u    /* its first update ran */
#define PJOIN_WALK_MADE 0x81u     /* the body was made */
#define PJOIN_WALK_BUSY 0x82u     /* its update is under way */
#define PJOIN_WALK_CROUCHED 0xf0u /* read when a body is made; X4's save asks the body first */
#define PJOIN_WALK_GROUND 0x220u  /* it stands on the ground */
#define PJOIN_WALK_BODY 0x270u    /* the body: its object +0, crouched +0x14 */
#define PJOIN_WALK_EYES 0x290u    /* the eyes' height over X4's own, a float: the update moves it on, bit by bit */
#define PJOIN_WALK_SEATED 0x2e0u  /* it sits: X4 lets the pose glide into the seat */
#define PJOIN_WALK_FLOOR 0x380u   /* the component it stands on, counted; its part; what it stood on last: 0x20 bytes */
#define PJOIN_WALK_POSTURE 0x3a0u /* the posture the player was told of, 0 none yet */
#define PJOIN_WALK_FREE 0x14dbee0u /* X4's free, as the destructor calls it (session/join/join/pins.h) */
#define PJOIN_WALK_FLOOR_SET 0xd7df10u /* X4's own setter: the controller, the component, its part */
#define PJOIN_WALK_END 0x3b8u     /* the class it shares begins here */
/* The controller's numbers: [from, to). */
static const uint32_t pjoin_walk_parts[][2] = {
        {0x20u, 0x68u},   {0x80u, 0x81u},   {0x82u, 0x83u},   {0x88u, 0xa8u},   {0xb0u, 0xe4u},
        {0xe8u, 0xf1u},   {0x100u, 0x221u}, {0x230u, 0x241u}, {0x250u, 0x260u}, {0x280u, 0x294u},
        {0x2a0u, 0x2e1u}, {0x2f8u, 0x2fcu}, {0x300u, 0x380u}};
#define PJOIN_WALK_PARTS (sizeof(pjoin_walk_parts) / sizeof(*pjoin_walk_parts))
#define PJOIN_WALK_BYTES 706u
/* What stays the joiner's own, each with its reason (the test holds the two lists together). */
typedef struct {
    uint32_t from, to;
    const char *why;
} pjoin_walk_part;
__attribute__((unused)) static const pjoin_walk_part pjoin_walk_left[] = {
        {0x0u, 0x20u, "its table, its listener's ID: addresses and IDs of this process"},
        {0x68u, 0x80u, "the object it moves and the controller below it: addresses"},
        {0x81u, 0x82u, "the walking body, made anew in T+1"},
        {0x83u, 0x88u, "nothing (between two members)"},
        {0xa8u, 0xb0u, "nothing"},
        {0xe4u, 0xe8u, "nothing"},
        {0xf1u, 0x100u, "nothing"},
        {0x221u, 0x230u, "nothing"},
        {0x241u, 0x250u, "nothing"},
        {0x260u, 0x270u, "the object of a pose and whether there is one: X4's save has both"},
        {0x270u, 0x280u, "the walking body, made anew in T+1"},
        {0x294u, 0x2a0u, "nothing"},
        {0x2e1u, 0x2f8u, "nothing, then the table of a curve"},
        {0x2fcu, 0x300u, "nothing"},
        {0x380u, 0x3a0u, "the floor and the last one: taken off at T on every client, found again in T+1"},
        {0x3a0u, 0x3b8u, "the posture: over on every client, begun anew in T+1"}};
#define PJOIN_WALK_LEFT (sizeof(pjoin_walk_left) / sizeof(*pjoin_walk_left))
/* What the update calls on the player when a posture is over (0xd7f8d0): walking, standing, crouching. */
static const uint32_t pjoin_walk_over[][2] = {{0x3du, 0x1dc0u}, {0x3eu, 0x1e18u}, {0x3fu, 0x1e70u}};

static void pjoin_walk_free_native(void *block) {
    ((void (*)(void *))(void *)(X4P(PJOIN_WALK_FREE)))(block);
}
static void (*pjoin_walk_free)(void *) = pjoin_walk_free_native; /* tests replace it */
static void pjoin_walk_floor_native(void *controller, void *component, void *part) {
    ((void (*)(void *, void *, void *))(void *)(X4P(PJOIN_WALK_FLOOR_SET)))(controller, component, part);
}
static void (*pjoin_walk_floor)(void *, void *, void *) = pjoin_walk_floor_native; /* tests replace it */

static unsigned char *pjoin_b1_player(void);
/* The walking controller of X4's player 1, NULL when it has another one or X4's globals are a slot's now. */
static unsigned char *pjoin_walk_of_player(unsigned char **player) {
    unsigned char *c = NULL;
    void *vtable = NULL;
    *player = NULL;
    if (!pfoot_armed || !pnat_base || pres_open || pstk_scope_slot) {
        return NULL;
    }
    *player = pjoin_b1_player();
    return *player && read_local(*player + 0x200, &c, 8) && c && read_local(c, &vtable, 8) &&
                           vtable == (void *)(X4B(pnat_base, PFOOT_FPC_VTABLE))
                   ? c
                   : NULL;
}
/* The same, NULL when player 1 does not walk by this module's word. */
static unsigned char *pjoin_walk_controller(unsigned char **player) {
    *player = NULL;
    return pfoot_state == PFOOT_WALKING ? pjoin_walk_of_player(player) : NULL;
}
/* The walking body ends as in X4's destructor of the controller; 1: there was one. */
static int pjoin_walk_body_over(unsigned char *c) {
    void **body = NULL;
    c[PJOIN_WALK_MADE] = 0;
    if (!read_local(c + PJOIN_WALK_BODY, &body, 8) || !body) {
        return 0;
    }
    c[PJOIN_WALK_CROUCHED] = ((unsigned char *)body)[0x14];
    if (*body) {
        void **object = *body;
        ((void (*)(void *, int))(**(void ***)object))(object, 1);
        *body = NULL;
    }
    pjoin_walk_free(body);
    memset(c + PJOIN_WALK_BODY, 0, 8);
    return 1;
}
/* It stands on nothing from here on, and on nothing before; 1: there was a floor. */
static int pjoin_walk_floor_over(unsigned char *c) {
    void *floor = NULL;
    if (!read_local(c + PJOIN_WALK_FLOOR, &floor, 8)) {
        return 0;
    }
    if (floor) {
        pjoin_walk_floor(c, NULL, NULL);
    }
    memset(c + PJOIN_WALK_FLOOR + 8, 0, 0x18);
    return floor != NULL;
}
static int pjoin_walk_told(uint64_t t, const unsigned char *c);
/* Player 1 sits in a ship. X4 has them sitting in the suit too, and there a joiner makes the body in T+1. */
static int pjoin_walk_sits(const unsigned char *c) {
    return pfoot_state != PFOOT_WALKING && c[PFSLOT_FPC_SEAT] && !pveh_in_suit;
}
/* What player 1 was told of its posture is over, by X4's own calls. */
static void pjoin_walk_posture_over(unsigned char *c, unsigned char *player, uint32_t posture) {
    for (unsigned i = 0; i < sizeof(pjoin_walk_over) / sizeof(*pjoin_walk_over); i++) {
        if (posture == pjoin_walk_over[i][0]) {
            ((void (*)(void *))((*(void ***)player)[pjoin_walk_over[i][1] / 8u]))(player);
        }
    }
    memset(c + PJOIN_WALK_POSTURE, 0, 4);
}
/* As X4 puts a walker down (0xd7ddf0): no floor, the pose three times (now, and the two it draws between), no speed. And what
 * that leaves as it was and the next update (0xd7f8d0) goes on from: the body, which it makes anew, the wish to walk
 * (+0x280), the eyes' height and whether the player crouches (`stance`, pjoin_walk_stance), and the two frames it works out
 * before it looks at them, but for the making of a body. So whatever each PC had before, X4 goes on from the same numbers on
 * all of them. In the player's scope. */
static void pjoin_walk_anew(unsigned char *player, unsigned char *c, const float *pose, uint64_t stance, double now) {
    static const float middle[16] = {[4] = 1, [9] = 1, [14] = 1};
    static const uint32_t zeros[][2] = {{0x90u, 0xa8u}, {0xb0u, 0xe4u}, {0x180u, 0x1a0u}, {0x280u, 0x290u}};
    static const uint32_t poses[] = {0x20u, 0x1a0u, 0x1e0u}, frames[] = {0x100u, 0x140u};
    static const uint32_t times[] = {0x60u, 0x88u}; /* when this movement began, and the last update */
    const uint32_t eyes = (uint32_t)(stance >> 32);
    uint32_t posture = 0;
    (void)pjoin_walk_body_over(c);
    if (read_local(c + PJOIN_WALK_POSTURE, &posture, 4) && posture) {
        pjoin_walk_posture_over(c, player, posture);
    }
    (void)pjoin_walk_floor_over(c);
    for (unsigned i = 0; i < sizeof(zeros) / sizeof(*zeros); i++) {
        memset(c + zeros[i][0], 0, zeros[i][1] - zeros[i][0]);
    }
    for (unsigned i = 0; i < sizeof(poses) / sizeof(*poses); i++) {
        memcpy(c + poses[i], pose, 64);
    }
    for (unsigned i = 0; i < sizeof(frames) / sizeof(*frames); i++) {
        memcpy(c + frames[i], middle, 64);
        memcpy(c + times[i], &now, 8);
    }
    memcpy(c + PJOIN_WALK_EYES, &eyes, 4);
    c[PJOIN_WALK_CROUCHED] = (unsigned char)(stance >> 8 & 1u);
    c[PJOIN_WALK_GROUND] = 0; /* as 0xd7df10 leaves it */
    c[PJOIN_WALK_SEATED] = 0;
    c[PJOIN_WALK_READY] = 1; /* else the next pose asked would lay the camera's place over this one (0xd7cdb0) */
    c[PJOIN_WALK_BUSY] = 0;
}
/* How this controller's player stands: the eyes' height (a float) in the upper half, 0x100: crouched. */
static uint64_t pjoin_walk_stance(const unsigned char *c) {
    const unsigned char *body = NULL;
    unsigned char crouched = 0;
    uint32_t eyes = 0;
    if (!read_local(c + PJOIN_WALK_EYES, &eyes, 4) || !read_local(c + PJOIN_WALK_BODY, &body, 8) ||
        !read_local(body ? body + 0x14 : c + PJOIN_WALK_CROUCHED, &crouched, 1)) {
        return 0;
    }
    return (uint64_t)eyes << 32 | (crouched ? 0x100u : 0u);
}
/* Players 2..8 in their seats: their controller stays, with a body once they have walked. While one of them
 * walks there is no save. */
static unsigned pjoin_walk_slots_over(void) {
    unsigned ended = 0;
    for (unsigned k = 2; pfslot_armed && !pres_open && !pstk_scope_slot && k <= PILOT_SLOTS; k++) {
        unsigned char *const c =
                pslots[k].player && !pfslots[k].walking ? pfslot_fpc_of(pslots[k].player) : NULL;
        ended += c && pjoin_walk_body_over(c);
    }
    return ended;
}
static void pjoin_walk_row(const char *row, int n, int size) {
    if (n > 0 && n < size) {
        crash_note_write(row, n);
    }
}
/* After step T, before the save, on every playing client (session/join/join/saver.h). */
static void pjoin_walk_over_at(uint64_t t) {
    unsigned char *player = NULL, *const c = pjoin_walk_of_player(&player);
    const unsigned slots = pjoin_walk_slots_over();
    uint32_t posture = 0;
    char row[192];
    if (!c || !read_local(c + PJOIN_WALK_POSTURE, &posture, 4)) {
        return;
    }
    int body = 0, floor = 0;
    if (!pjoin_walk_sits(c)) {
        body = pjoin_walk_body_over(c);
        pjoin_walk_posture_over(c, player, posture);
        floor = pjoin_walk_floor_over(c);
    }
    pjoin_walk_row(row,
                   snprintf(row, sizeof(row),
                            "[X4LAN] NATIVE_GATE JOIN_WALK tick=%llu state=%d seat=%d body=%d floor=%d slots=%u "
                            "posture=%x apart=%d\r\n",
                            (unsigned long long)t, (int)pfoot_state, c[PFSLOT_FPC_SEAT], body, floor, slots,
                            posture, pjoin_walk_told(t, c)),
                   (int)sizeof(row));
}
/* Behind step T+1, on every client. */
static void pjoin_walk_again(uint64_t completed) {
    unsigned char *player = NULL, *const c = pjoin_walk_of_player(&player);
    char row[128];
    pjoin_walk_row(row,
                   snprintf(row, sizeof(row),
                            "[X4LAN] NATIVE_GATE JOIN_WALK_AGAIN tick=%llu state=%d seat=%d body=%d\r\n",
                            (unsigned long long)completed, (int)pfoot_state, c ? c[PFSLOT_FPC_SEAT] : -1,
                            c ? c[PJOIN_WALK_MADE] : -1),
                   (int)sizeof(row));
}
/* Player 1 stands on a floor still: its place counts from there, and the package has no word for a floor. Never so behind
 * pjoin_walk_over_at; the save says it by name if it is (walker_floor). */
static int pjoin_walk_stands(void) {
    unsigned char *player = NULL, *const c = pjoin_walk_controller(&player), *floor = NULL;
    return c && (!read_local(c + PJOIN_WALK_FLOOR, &floor, 8) || floor);
}

/* The numbers of a controller, or of its copy, into `out`. */
static uint32_t pjoin_walk_numbers(unsigned char *out, const unsigned char *c) {
    unsigned n = 0;
    for (unsigned p = 0; p < PJOIN_WALK_PARTS; p++) {
        const uint32_t size = pjoin_walk_parts[p][1] - pjoin_walk_parts[p][0];
        if (!read_local(c + pjoin_walk_parts[p][0], out + n, size)) {
            return 0;
        }
        n += size;
    }
    return n == PJOIN_WALK_BYTES;
}
/* The numbers into `out` as they are behind pjoin_walk_over_at, which runs after the package is made: until
 * 27 Dec they counted from the floor and the joiner took them for the room's. 0: player 1 does not walk. */
static uint32_t pjoin_walk_pack(unsigned char *out) {
    _Alignas(16) unsigned char copy[WFLOOR_BYTES];
    unsigned char *player = NULL, *const c = pjoin_walk_controller(&player);
    return c && wfloor_without(copy, c, pjoin_walk_floor) ? pjoin_walk_numbers(out, copy) : 0;
}
/* The joiner: the numbers into its own controller `c`; how many bytes differed, -1: it has none. */
static int pjoin_walk_apply(unsigned char *c, const unsigned char *in) {
    int differed = 0;
    unsigned n = 0;
    if (!c) {
        return -1;
    }
    (void)pjoin_walk_body_over(c); /* none is expected: the load makes no body, and finds no floor */
    (void)pjoin_walk_floor_over(c);
    for (unsigned p = 0; p < PJOIN_WALK_PARTS; p++) {
        for (uint32_t at = pjoin_walk_parts[p][0]; at < pjoin_walk_parts[p][1]; at++, n++) {
            differed += c[at] != in[n];
            c[at] = in[n];
        }
    }
    return differed;
}

/* Pilot join modules, part: player 1 on foot at the join save T.
 * X4's save writes the walking controller (U::FirstPersonController) in a few numbers as text and leaves the rest out; a
 * load begins with a new one. So a joiner stood 1e-6 m beside the session's player 1, without the speed, and made the
 * walking body, which takes two object numbers, in the first step it played.
 * Two halves:
 * - after T, before the save, every playing client ends player 1's walking body as X4 does with the controller (0xd7cc30)
 *   and tells the player that the posture is over, as X4's update does at a change. X4 makes the body anew in the next
 *   update (0xd7cf00) and begins the posture: in step T+1 on every client, the joiner too.
 *   The floor under its feet goes the same way, by X4's own setter (0xd7df10) as X4 itself takes it off before a new
 *   place (0xd7ddf0): place, speed and view turn back from the floor's frame into the room's, a hold on the component is
 *   given back. The update of T+1 asks the new body what it stands on and sets the floor again, from the same numbers.
 * - the controller's numbers go with b1 (hands.h): what X4's own copy of one copies (0xd66e30), without its addresses.
 * Row JOIN_WALK, every playing client at T: whether there was a body and a floor, and the posture that ended.
 * History: docs/native/history/pilot_join.md, 24 and 25 Dec */

#define PJOIN_WALK_MADE 0x81u     /* the body was made */
#define PJOIN_WALK_CROUCHED 0xf0u /* read when a body is made; X4's save asks the body first */
#define PJOIN_WALK_BODY 0x270u    /* the body: its object +0, crouched +0x14 */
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
/* Player 1's walking controller, NULL when it does not walk or X4's globals are another slot's now. */
static unsigned char *pjoin_walk_controller(unsigned char **player) {
    unsigned char *c = NULL;
    void *vtable = NULL;
    *player = NULL;
    if (!pfoot_armed || pfoot_state != PFOOT_WALKING || !pnat_base || pres_open || pstk_scope_slot) {
        return NULL;
    }
    *player = pjoin_b1_player();
    return *player && read_local(*player + 0x200, &c, 8) && c && read_local(c, &vtable, 8) &&
                           vtable == (void *)(X4B(pnat_base, PFOOT_FPC_VTABLE))
                   ? c
                   : NULL;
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
/* After step T, before the save, on every playing client (session/join/join/saver.h). */
static void pjoin_walk_over_at(uint64_t t) {
    unsigned char *player = NULL, *const c = pjoin_walk_controller(&player);
    uint32_t posture = 0;
    char row[160];
    if (!c || !read_local(c + PJOIN_WALK_POSTURE, &posture, 4)) {
        return;
    }
    const int body = pjoin_walk_body_over(c);
    for (unsigned i = 0; i < sizeof(pjoin_walk_over) / sizeof(*pjoin_walk_over); i++) {
        if (posture == pjoin_walk_over[i][0]) {
            ((void (*)(void *))((*(void ***)player)[pjoin_walk_over[i][1] / 8u]))(player);
        }
    }
    memset(c + PJOIN_WALK_POSTURE, 0, 4);
    const int floor = pjoin_walk_floor_over(c);
    const int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_WALK tick=%llu body=%d floor=%d posture=%x\r\n",
                           (unsigned long long)t, body, floor, posture);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* Player 1 stands on a floor still: its place counts from there, and the package has no word for a floor. Never so behind
 * pjoin_walk_over_at; the save says it by name if it is (walker_floor). */
static int pjoin_walk_stands(void) {
    unsigned char *player = NULL, *const c = pjoin_walk_controller(&player), *floor = NULL;
    return c && (!read_local(c + PJOIN_WALK_FLOOR, &floor, 8) || floor);
}

/* The numbers into `out`; 0: player 1 does not walk. */
static uint32_t pjoin_walk_pack(unsigned char *out) {
    unsigned char *player = NULL, *const c = pjoin_walk_controller(&player);
    unsigned n = 0;
    for (unsigned p = 0; c && p < PJOIN_WALK_PARTS; p++) {
        const uint32_t size = pjoin_walk_parts[p][1] - pjoin_walk_parts[p][0];
        if (!read_local(c + pjoin_walk_parts[p][0], out + n, size)) {
            return 0;
        }
        n += size;
    }
    return n == PJOIN_WALK_BYTES;
}
/* The joiner: the numbers into its own controller; how many bytes differed, -1: it has none. */
static int pjoin_walk_apply(const unsigned char *in) {
    unsigned char *player = NULL, *const c = pjoin_walk_controller(&player);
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

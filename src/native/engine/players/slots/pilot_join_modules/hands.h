/* Pilot join modules, part: b1, what player 1's hands hold at the join save T.
 * X4 keeps the stick, the keys, the throttle and their timers between two inputs in a bank of globals. Slots 2..8
 * have that bank in a store of ours, which travels (store<k>); player 1's lies in the globals, and a load starts it at
 * zero. So a joiner flew player 1's ship with the stick let go until each axis moved again.
 * With it go the numbers of that ship's PlayerController that no other entry carries, by one rule and not by a list:
 * every word but an address, outside the parts named in pjoin_b1_left. On foot: its FIRST_PERSON context (pfoot_on, which
 * is in the check of every step) and the numbers of its walking controller (walk.h).
 * The log's row JOIN_HANDS (both sides) counts what went over and what differed on the joiner before it.
 * History: docs/native/history/pilot_join.md, 24 Dec */

/* The controller's parts that go over: between them lie the parts of pjoin_b1_left. */
static const uint32_t pjoin_b1_parts[][2] = {
        {0x58u, 0x2a0u}, {0x320u, 0x3b0u}, {0x19310u, 0x19390u}, {0x19398u, 0x19510u}};
#define PJOIN_B1_PARTS (sizeof(pjoin_b1_parts) / sizeof(*pjoin_b1_parts))
#define PJOIN_B1_WORDS ((0x248u + 0x90u + 0x80u + 0x178u) / 8u)
#define PJOIN_B1_CONTROLLER 0x19520u /* its bytes, as X4 allocates it (0x4500a0, 0xd67970) */
/* The controller's parts that stay the joiner's own, each with its reason (the test holds the two lists together). */
typedef struct {
    uint32_t from, to;
    const char *why;
} pjoin_b1_part;
__attribute__((unused)) static const pjoin_b1_part pjoin_b1_left[] = {
        {0x0u, 0x58u, "its table, its listener's ID, the ship and the owners: addresses and IDs of this process"},
        {0x2a0u, 0x320u, "two containers on the heap with their counts and their pools"},
        {0x3b0u, 0x19310u, "the motion solver: PCSV carries every byte of it (session/join/join_world/solver.h)"},
        {0x19390u, 0x19398u, "the object the ship is held in: JOIN_FRAMES names it by its ID (frames.h)"},
        {0x19510u, 0x19520u, "the base class it shares at its end, with an ID of this process"}};
#define PJOIN_B1_LEFT (sizeof(pjoin_b1_left) / sizeof(*pjoin_b1_left))
/* A word that is an address on either side: the joiner keeps its own. Known by its size, so only where the heap lies
 * above 4 GB: under Wine it lies below, and a word known to be an address has to stand in a list instead. */
#define PJOIN_B1_OWN 0x8000000000000007ull
#define PJOIN_B1_ADDRESS(q) ((q) >= 0x100000000ull && (q) < 0x800000000000ull && !((q) & 7u))
#define PJOIN_B1_ASSIST 0x6aacu /* the player's flight assist: on, suspended, overridden, by which axis */
#define PJOIN_B1_ASSIST_BYTES 8u /* its activity (scan, travel, SETA) at +0x6ab4 is the save's */
typedef struct {
    uint64_t tick, ship; /* T; the runtime ID of the ship its controller steers, 0 without a controller */
    uint32_t bank_bytes, walks, assisted, foot_on, feet, reserved; /* feet: `foot` is filled */
    unsigned char bank[VPL_BLOCK_MAX], assist[PJOIN_B1_ASSIST_BYTES];
    unsigned char walk[(PFOOT_BANK_SIZE + 7u) & ~7u], foot[(PJOIN_WALK_BYTES + 7u) & ~7u];
    uint64_t words[PJOIN_B1_WORDS];
} pjoin_b1;
typedef struct {
    unsigned bank, words, own, assist, walk; /* bytes, words, words left alone, bytes, bytes */
    int feet;                                /* bytes; -1: no walking controller, -2: X4's context was not taken */
} pjoin_b1_count;
static pjoin_b1 pjoin_b1_tx, pjoin_b1_rx;
static int pjoin_b1_seen;

/* The bank's part that is player 1's: what the simulation reads and what the devices last said, as in a slot's store.
 * Not the zone's address (a load finds the zone itself), nor what is this PC's own: its menus' locks, its settings and
 * the mouse steering it saved when its last menu opened (pilot_stock/c_kept_space.h). */
#define PJOIN_B1_STEERING_SAVED 0x38f4db5u
static int pjoin_b1_region(const vpl_region *r) {
    return r->base == VPL_BASE_IMAGE && (r->cls == VPL_SIM || r->cls == VPL_DEVICE) && !r->pointer &&
           r->offset != PJOIN_B1_STEERING_SAVED;
}
/* The walking bank's bytes but this PC's own request and count (as players/on_foot/pilot_foot_slots swaps them). */
static int pjoin_b1_walk_byte(unsigned i) {
    return i != PFOOT_FP_REQUESTED - PFOOT_BANK &&
           !(i >= PFOOT_COUNTER - PFOOT_BANK && i < PFOOT_COUNTER - PFOOT_BANK + 4u);
}
/* The live bank into `bank`, or with `write` from it: the bytes, 0 when one is not readable. */
static unsigned pjoin_b1_bank(unsigned char *bank, int write, unsigned *differed) {
    unsigned char own[VPL_BLOCK_MAX];
    unsigned n = 0;
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (!pjoin_b1_region(r)) {
            continue;
        }
        if (n + r->size > sizeof(own) || !read_local(X4B(pnat_base, r->offset), own + n, r->size)) {
            return 0;
        }
        n += r->size;
    }
    for (unsigned i = 0, at = 0; write && i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (!pjoin_b1_region(r)) {
            continue;
        }
        for (unsigned b = 0; b < r->size; b++) {
            *differed += own[at + b] != bank[at + b];
        }
        memcpy(X4B(pnat_base, r->offset), bank + at, r->size);
        at += r->size;
    }
    if (!write) {
        memcpy(bank, own, n);
    }
    return n;
}
/* Player 1's controller and the ship it steers; NULL without both. */
static unsigned char *pjoin_b1_controller(uint64_t *ship) {
    unsigned char *c = pnat_controller, *object = NULL;
    *ship = 0;
    return c && read_local(c + 0x28, &object, 8) && object && read_local(object + 8, ship, 8) && *ship ? c : NULL;
}
static unsigned char *pjoin_b1_player(void) {
    unsigned char *universe = NULL, *player = NULL;
    if (!read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !read_local(universe + VPS_SINGLETON, &player, 8)) {
        return NULL;
    }
    return player;
}
static void pjoin_b1_row(const char *side, const pjoin_b1 *b, const pjoin_b1_count *c) {
    char row[320];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_HANDS tick=%llu side=%s ship=%llx bank=%u walks=%u words=%u "
                           "own=%u differed=%u:%u:%u:%u foot_on=%u feet=%u:%d\r\n",
                           (unsigned long long)b->tick, side, (unsigned long long)b->ship, b->bank_bytes, b->walks,
                           b->ship ? (unsigned)PJOIN_B1_WORDS - c->own : 0u, c->own, c->bank, c->words, c->assist,
                           c->walk, b->foot_on, b->feet, c->feet);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}

/* ---- The saver ---- */

/* Outside every scope X4's globals are player 1's. In one they are not: then nothing is carried (tick 0). */
static void pjoin_b1_pack(uint64_t t) {
    pjoin_b1 *b = &pjoin_b1_tx;
    pjoin_b1_count count = {0};
    unsigned char *player = NULL;
    memset(b, 0, sizeof(*b));
    if (!pnat_base || pres_open || pstk_scope_slot) {
        return;
    }
    b->tick = t;
    b->bank_bytes = pjoin_b1_bank(b->bank, 0, &count.bank);
    b->walks = pfoot_armed && pfoot_state == PFOOT_WALKING &&
               read_local(X4B(pnat_base, PFOOT_BANK), b->walk, PFOOT_BANK_SIZE);
    b->foot_on = b->walks && pfoot_on;
    b->feet = b->walks && pjoin_walk_pack(b->foot);
    player = pjoin_b1_player();
    b->assisted = player && read_local(player + PJOIN_B1_ASSIST, b->assist, PJOIN_B1_ASSIST_BYTES);
    const unsigned char *c = pjoin_b1_controller(&b->ship);
    unsigned n = 0;
    for (unsigned p = 0; b->ship && p < PJOIN_B1_PARTS; p++) {
        for (uint32_t at = pjoin_b1_parts[p][0]; b->ship && at < pjoin_b1_parts[p][1]; at += 8, n++) {
            if (!read_local(c + at, &b->words[n], 8)) {
                b->ship = 0;
            } else if (PJOIN_B1_ADDRESS(b->words[n])) {
                b->words[n] = PJOIN_B1_OWN;
                ++count.own;
            }
        }
    }
    if (!b->ship) {
        memset(b->words, 0, sizeof(b->words));
    }
    pjoin_b1_row("session", b, &count);
}
/* Behind pjoin_walk_over_at: the package's bytes that are not the controller's; -1: none packed at T here. */
static int pjoin_walk_told(uint64_t t, const unsigned char *c) {
    unsigned char now[PJOIN_WALK_BYTES];
    int apart = 0;
    if (pjoin_b1_tx.tick != t || !pjoin_b1_tx.feet || !pjoin_walk_numbers(now, c)) {
        return -1;
    }
    for (unsigned i = 0; i < PJOIN_WALK_BYTES; i++) {
        apart += now[i] != pjoin_b1_tx.foot[i];
    }
    return apart;
}

/* ---- The joiner ---- */

static int pjoin_m5_get(const char *name, size_t length, const char *value, size_t chars);
/* The entry b1 of a pilot_state line of `chars` letters into pjoin_b1_rx; 0: none, or not whole. */
static int pjoin_b1_find(const char *state, size_t chars) {
    static const char name[] = "|b1=";
    const size_t length = sizeof(name) - 1;
    for (size_t at = 0; state && at + length < chars; at++) {
        if (!memcmp(state + at, name, length)) {
            const char *value = state + at + length, *end = memchr(value, '|', chars - at - length);
            const size_t letters = end ? (size_t)(end - value) : chars - at - length;
            const int taken = pjoin_m5_get("b1", 2, value, letters);
            pjoin_b1_seen = 0; /* the whole line is parsed in T+1 */
            return taken == 1;
        }
    }
    return 0;
}
/* At the admission, before the joiner's first step: player 1's walking numbers alone (walk.h).
 * Until 27 Dec they came in the slots' pass of T+1 only. The scripts of that step ran before it and asked
 * where player 1 is; the load's place was another, and the one that keeps his figure beside him
 * (md.X4LAN_UiReplay.AvatarStep) put it there on this PC alone. */
static void pjoin_walk_early(uint64_t t, const char *state, size_t chars) {
    unsigned char *player = NULL, *const c = pjoin_walk_of_player(&player);
    float was[3] = {0}, now[3] = {0};
    char row[240];
    if (!pjoin_b1_find(state, chars) || pjoin_b1_rx.tick != t || !pjoin_b1_rx.feet) {
        return;
    }
    if (c) {
        memcpy(was, c + pjoin_walk_parts[0][0], sizeof(was));
    }
    const int differed = pjoin_walk_apply(c, pjoin_b1_rx.foot);
    memcpy(now, pjoin_b1_rx.foot, sizeof(now));
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_FEET tick=%llu differed=%d was=%.7g,%.7g,%.7g "
                           "at=%.7g,%.7g,%.7g\r\n",
                           (unsigned long long)t, differed, was[0], was[1], was[2], now[0], now[1], now[2]);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* After R3 made X4's controller player 1's again and wrote the words of the older lists. */
static void pjoin_b1_apply(void) {
    pjoin_b1 *b = &pjoin_b1_rx;
    pjoin_b1_count count = {0};
    unsigned char *player = NULL, *c = NULL;
    uint64_t ship = 0;
    if (!pjoin_b1_seen || !b->tick || !pnat_base) {
        return;
    }
    if (b->bank_bytes) {
        b->bank_bytes = pjoin_b1_bank(b->bank, 1, &count.bank);
    }
    if (b->walks && !pfoot_installed) {
        /* The first pass of this step would take X4's context over and begin the bank anew by pfoot_on: before it. */
        pfoot_on = b->foot_on != 0;
        count.feet = pfoot_install() ? 0 : -2;
    }
    if (b->feet && !count.feet) {
        count.feet = pjoin_walk_apply(pjoin_walk_controller(&player), b->foot);
    }
    for (unsigned i = 0; b->walks && i < PFOOT_BANK_SIZE; i++) {
        unsigned char *at = X4B(pnat_base, PFOOT_BANK) + i;
        if (pjoin_b1_walk_byte(i)) {
            count.walk += *at != b->walk[i];
            *at = b->walk[i];
        }
    }
    if (b->assisted && (player = pjoin_b1_player())) {
        for (unsigned i = 0; i < PJOIN_B1_ASSIST_BYTES; i++) {
            count.assist += player[PJOIN_B1_ASSIST + i] != b->assist[i];
            player[PJOIN_B1_ASSIST + i] = b->assist[i];
        }
    }
    c = pjoin_b1_controller(&ship);
    if (!c || ship != b->ship) {
        b->ship = 0; /* another ship's numbers are not this one's */
    }
    for (unsigned p = 0, n = 0; b->ship && p < PJOIN_B1_PARTS; p++) {
        for (uint32_t at = pjoin_b1_parts[p][0]; at < pjoin_b1_parts[p][1]; at += 8, n++) {
            uint64_t own = 0;
            memcpy(&own, c + at, 8);
            if (b->words[n] == PJOIN_B1_OWN || PJOIN_B1_ADDRESS(own)) {
                ++count.own;
            } else if (own != b->words[n]) {
                memcpy(c + at, &b->words[n], 8);
                ++count.words;
            }
        }
    }
    pjoin_b1_row("joiner", b, &count);
}

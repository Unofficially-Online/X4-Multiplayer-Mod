/* Pilot join modules, part: fr, the frame each player's ship is held in at the join save T.
 * A ship that comes in to a dock is held in the frame of a station or a ship: X4 (0xd9b3a0) keeps that object in the
 * ship's PlayerController, and the controller's place, speed and turn are relative to it from then on. A load leaves no
 * such object, so a joiner took the relative numbers for absolute ones and that ship parted in step T+1.
 * What goes over is the object's runtime ID, its place and motion as the controller holds them, and X4's flag for it.
 * The joiner takes the object as X4 does, with a count; without it the join is refused before R1 (frame_object). X4's
 * order to the path side is not given again: the ship's route carries it (native_gate_join_forced_ref).
 * The log's row JOIN_FRAMES (both sides) names each player's object, 0 for a ship held in none.
 * History: docs/native/history/pilot_join.md, 24 Dec */

#define PJOIN_FR_OBJECT 0x19390u
#define PJOIN_FR_FROM 0x193a0u /* the object's place and turn, its speed and turn rate */
#define PJOIN_FR_WORDS 12u
#define PJOIN_FR_FLAG 0x19400u /* one byte; the seven behind it are as the memory came */
#define PJOIN_FR_NAMELESS (~0ull) /* held in an object whose ID the saver cannot read: no joiner finds it */
typedef struct {
    uint64_t ship, object, flag; /* runtime IDs: the ship its controller steers (0: none), the object (0: none) */
    uint64_t words[PJOIN_FR_WORDS];
} pjoin_fr_slot;
typedef struct {
    uint64_t tick; /* T; 0: the saver stood in a slot's scope and nothing went over */
    pjoin_fr_slot slots[PILOT_SLOTS];
} pjoin_fr;
static pjoin_fr pjoin_fr_tx, pjoin_fr_rx;
static int pjoin_fr_seen;

static int join_view_parent_set(unsigned char *slot, unsigned char *want); /* session/join/join_world/poses.h */

/* Slot k's controller and the ship it steers; NULL without both. */
static unsigned char *pjoin_fr_controller(unsigned k, uint64_t *ship) {
    unsigned char *c = k == 1 ? pnat_controller : pslots[k].controller, *object = NULL;
    *ship = 0;
    return c && read_local(c + 0x28, &object, 8) && object && read_local(object + 8, ship, 8) && *ship ? c : NULL;
}
static void pjoin_fr_row(const char *side, const pjoin_fr *f, unsigned differed) {
    char row[400];
    int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_FRAMES tick=%llu side=%s differed=%u objects=",
                     (unsigned long long)f->tick, side, differed);
    for (unsigned k = 1; k <= PILOT_SLOTS && n > 0 && n < (int)sizeof(row); k++) {
        n += snprintf(row + n, sizeof(row) - (size_t)n, "%s%llx", k == 1 ? "" : ",",
                      (unsigned long long)f->slots[k - 1].object);
    }
    if (n > 0 && n + 2 < (int)sizeof(row)) {
        memcpy(row + n, "\r\n", 3);
        crash_note_write(row, n + 2);
    }
}

/* ---- The saver ---- */

static void pjoin_fr_pack(uint64_t t) {
    pjoin_fr *f = &pjoin_fr_tx;
    memset(f, 0, sizeof(*f));
    if (!pnat_base || pres_open || pstk_scope_slot) {
        return;
    }
    f->tick = t;
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        pjoin_fr_slot *s = &f->slots[k - 1];
        unsigned char *object = NULL, flag = 0;
        const unsigned char *c = pjoin_fr_controller(k, &s->ship);
        if (!c || !read_local(c + PJOIN_FR_OBJECT, &object, 8) || !object) {
            continue;
        }
        if (!read_local(object + 8, &s->object, 8) || !s->object ||
            !read_local(c + PJOIN_FR_FROM, s->words, sizeof(s->words)) ||
            !read_local(c + PJOIN_FR_FLAG, &flag, 1)) {
            s->object = PJOIN_FR_NAMELESS;
        }
        s->flag = flag;
    }
    pjoin_fr_row("session", f, 0);
}

/* ---- The joiner ---- */

/* The session's object by its runtime ID (the joiner's objects sit at the session's IDs, native_gate_join_ids). */
static unsigned char *pjoin_fr_find(uint64_t id) {
    unsigned char *object = pdeath_find ? pdeath_find(pdeath_map, id, 4) : NULL;
    uint64_t at = 0;
    return object && read_local(object + 8, &at, 8) && at == id ? object : NULL;
}
/* Before R1: 0 when a player's ship is held in an object this joiner has not. */
static int pjoin_fr_check(void) {
    for (unsigned k = 1; pjoin_fr_rx.tick && k <= PILOT_SLOTS; k++) {
        const uint64_t id = pjoin_fr_rx.slots[k - 1].object;
        if (id && !pjoin_fr_find(id)) {
            return 0;
        }
    }
    return 1;
}
/* After R4 wrote the controllers' relative numbers. Another ship's frame is not this one's. */
static void pjoin_fr_apply(void) {
    const pjoin_fr *f = &pjoin_fr_rx;
    unsigned differed = 0;
    if (!pjoin_fr_seen || !f->tick || !pnat_base) {
        return;
    }
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        const pjoin_fr_slot *s = &f->slots[k - 1];
        uint64_t ship = 0;
        unsigned char *c = s->ship ? pjoin_fr_controller(k, &ship) : NULL;
        if (!c || ship != s->ship) {
            continue;
        }
        differed += (unsigned)join_view_parent_set(c + PJOIN_FR_OBJECT, s->object ? pjoin_fr_find(s->object) : NULL);
        c[PJOIN_FR_FLAG] = (unsigned char)s->flag;
        if (s->object) {
            memcpy(c + PJOIN_FR_FROM, s->words, sizeof(s->words));
        }
    }
    pjoin_fr_row("joiner", f, differed);
}

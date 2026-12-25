/* Join part: the people in the rooms' crowds, taken out and put back alike on every client.
 * Included by session/join/join.h only. */

/* A person near a player is an agent of X4's crowd (Detour) in its room's nav helper (walkers.h). No save and no package
 * holds the agents, and a joiner builds its helpers in its first steps (nav_mesh's window, T .. T+10): the session's
 * walkers went on at T+1, the joiner's stood still.
 *
 * With native_gate_join_shape_hold every playing client empties every crowd after step T, and for JOIN_CROWD_STEPS steps
 * X4's lookup of a room's helper answers none on every client, as in a room not built yet. Nobody gets an agent then. A
 * walker stands and keeps its goal: that is in its controller, and the save holds it. A walk that starts there ends at
 * its goal at once, X4's own way without a helper (0x6c1fb0). After step T + JOIN_CROWD_STEPS the lookup is X4's again
 * and every client puts the people back: X4's own loops over each room, then all once more by their runtime IDs, since
 * the place among the agents orders the crowd's step. X4 asks for the walkers' ways again by itself (0x5732d0).
 * The lookup also answers X4's check of a dock's places for people, which begins by dropping the old ones; so every
 * client has every dock checked again then.
 * What a crowd keeps beside its agents starts alike too: the time of its last step and its path queue.
 * Nobody walks on over a join: with the people back, every client ends each of their walks by X4's own call, in the
 * order of the runtime IDs, and X4 tells the script that the walk is over in the next step. A walk's end hangs on what no
 * save has: whether its way was asked for (+0x8a of the walk) and how far the person's animation is. The stand of the
 * hold alone makes a walk of more than five seconds look stuck to X4, and it ended on one client alone.
 * So the save no longer waits for walkers: path_questions.h counts none after this.
 * Crash note JOIN_CROWD: out=1 after T, out=0 when the people are back, with the docks checked, the people's number
 * and their order, and the walks ended. */
#define JOIN_CROWD_STEPS 12u
#define JOIN_CROWD_ROOMS 8192u
#define JOIN_CROWD_PEOPLE 4096u
#define JOIN_CROWD_PERSON 0x200u      /* an agent's person: runtime ID */
#define JOIN_CROWD_INDEX 0x420u       /* a person's agent: its place, -1 none */
#define JOIN_CROWD_HELPER_TIME 0x18u  /* a helper: the game time of its crowd's last step */
#define JOIN_CROWD_HELPER_LOCK 0x20u
#define JOIN_CROWD_QUEUE 0x20u        /* a crowd's path queue: 8 of 0x48 bytes; the handle 0 is a free one */
#define JOIN_CROWD_QUEUE_STRIDE 0x48u
#define JOIN_CROWD_QUEUE_STATUS 0x34u /* and its age at +4 */
#define JOIN_CROWD_QUEUE_HANDLE 0x260u /* the next handle, and at +8 the queue's head */
#define JOIN_CROWD_FLOOR 0x90u        /* the walk controller: the floor and its part (both of its last step) */
#define JOIN_CROWD_GOAL_ROOM 0x140u
#define JOIN_CROWD_READY 0xe30u       /* a room's vtable: what it does when its helper is built */
#define JOIN_CROWD_ASKED 0x8au        /* the walk controller: its way was asked for; X4 tells of no other walk's end */
#define JOIN_CROWD_WALK_END 0x1d40u   /* a person's vtable: the walk ends (the person, tell, in the walk's last pose) */

/* X4's calls; a test has its own. */
typedef struct {
    unsigned char *(*find)(uint64_t id);
    void (*take)(unsigned char *person, unsigned char *room);
    void (*add)(unsigned char *person);
    int (*fill)(unsigned char *room); /* every person of the room added, in the room's order; 1: a dock */
    int (*hide)(int on);               /* the lookup answers none; 1 done */
    int (*end)(unsigned char *person); /* the person's walk ended and told; 0: they do not walk */
} join_crowd_calls;

static unsigned char *join_crowd_x4_find(uint64_t id) {
    void *map = NULL;
    return id && join_read(X4P(0x6cf1500), &map, 8) && map
                   ? ((unsigned char *(*)(void *, uint64_t, int))(X4P(0xced70)))(map, id, 4)
                   : NULL;
}
/* As X4 takes a person out that leaves a room, but the walk's controller stays; the references that only its last step
 * set are dropped by X4's own call: a joiner's controller has none. */
static void join_crowd_x4_take(unsigned char *person, unsigned char *room) {
    ((void (*)(void *, void *, char, char, char))(X4P(X4_RVA_ENTITY_REMOVE_CROWD_AGENT)))(person, room, 1, 0, 0);
    unsigned char *walk = ((unsigned char *(*)(void *))(X4P(0x5a3d50)))(person);
    if (walk) {
        void (*const drop)(void *) = (void (*)(void *))(X4P(0x598b30));
        drop(walk + JOIN_CROWD_FLOOR);
        memset(walk + JOIN_CROWD_FLOOR + 8, 0, 8);
        drop(walk + JOIN_CROWD_GOAL_ROOM);
    }
}
static void join_crowd_x4_add(unsigned char *person) {
    ((void (*)(void *, char))(X4P(X4_RVA_ENTITY_ADD_CROWD_AGENT)))(person, 0);
}
/* The loops X4 runs when a room's helper is built, without the event that asks for new people. On a dock (1) by X4's
 * own call for a moved fence: it also checks the places for people again. A helper built while the lookup is hidden
 * left the joiner's docks without any. */
static int join_crowd_x4_fill(unsigned char *room) {
    unsigned char *vt = NULL, *ready = NULL;
    if (!join_read(room, &vt, 8) || !join_read(vt + JOIN_CROWD_READY, &ready, 8)) {
        return 0;
    }
    if (ready == X4P(0x6b8550)) { /* U::NavContext */
        ((void (*)(void *))(X4P(0x6b8850)))(room);
    } else if (ready == X4P(0x80e7a0)) { /* U::WalkableModule */
        ((void (*)(void *, void *))(X4P(0x80e7d0)))(room, room);
        return 1;
    } else if (ready == X4P(0x773970) || ready == X4P(0x44b960)) { /* U::Room; U::Container: its rooms */
        ((void (*)(void *, void *))(void *)ready)(room, room);
    }
    return 0;
}
/* The lookup's first instruction (5 bytes, inside one 16-byte block: one write) against xor eax,eax; ret. */
static int join_crowd_x4_hide(int on) {
    static const unsigned char head[5] = {0x48, 0x89, 0x5c, 0x24, 0x08}, none[5] = {0x31, 0xc0, 0xc3, 0xcc, 0xcc};
    static const x4_site lookup = {.rva = X4_RVA_NAV_MESH_CACHE_WALKABLE_NAV_HELPER,
                                   .length = 5u,
                                   .original = head,
                                   .within = &x4_fn_nav_mesh_cache_walkable_nav_helper,
                                   .kind = X4_SITE_ENTRY};
    static x4_patch_site site;
    if (!on) {
        return !site.installed || x4_patch_restore(&site);
    }
    if (!x4_patch_aim_span(&site, &lookup, "join_crowd_hold", X4_SITE_ENTRY, 5u, 0u)) {
        return 0;
    }
    memcpy(site.original, head, 5);
    memcpy(site.ours, none, 5);
    site.aimed = 1;
    return x4_patch_owned(&site) || (x4_patch_state(&site) == X4_PATCH_X4 && x4_patch_install(&site));
}
/* As X4's walk ends itself on a floor that is gone (0x5732d0): told, and in the pose of the walk's end. By the person's
 * own table as there: a room's people are not all of U::NPC, and the call of a U::NPC writes where a U::Player has
 * other things. */
static int join_crowd_walk_end(unsigned char *person, unsigned char *walk) {
    unsigned char *vt = NULL, *end = NULL;
    if (!walk || !join_read(person, &vt, 8) || !vt || !join_read(vt + JOIN_CROWD_WALK_END, &end, 8) || !end) {
        return 0;
    }
    walk[JOIN_CROWD_ASKED] = 1;
    ((void (*)(void *, char, char))(void *)end)(person, 1, 1);
    return 1;
}
static int join_crowd_x4_end(unsigned char *person) {
    return join_crowd_walk_end(person, ((unsigned char *(*)(void *))(X4P(0x5a3d50)))(person));
}
static const join_crowd_calls join_crowd_x4 = {join_crowd_x4_find, join_crowd_x4_take, join_crowd_x4_add,
                                               join_crowd_x4_fill, join_crowd_x4_hide, join_crowd_x4_end};
static const join_crowd_calls *join_crowd = &join_crowd_x4;
static uint64_t join_crowd_until; /* the step after which the people go back; 0: not out */
static struct {
    uint64_t id;
    unsigned char *helper;
} join_crowd_rooms[JOIN_CROWD_ROOMS];

/* The calls' first bytes are the ones read in both builds. */
static int join_crowd_known(void) {
    static const struct {
        uint32_t rva;
        unsigned char head[8];
    } calls[] = {
            {X4_RVA_ENTITY_REMOVE_CROWD_AGENT, {0x48, 0x89, 0x5c, 0x24, 0x10, 0x48, 0x89, 0x6c}},
            {X4_RVA_ENTITY_ADD_CROWD_AGENT, {0x48, 0x8b, 0xc4, 0x88, 0x50, 0x10, 0x55, 0x53}},
            {0x5a3d50, {0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b}},
            {0x598b30, {0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b}},
            {0x6b8850, {0x48, 0x83, 0xec, 0x68, 0x48, 0x8b, 0x91, 0xb0}},
            {0x6b3360, {0x48, 0x83, 0xec, 0x68, 0x48, 0x8b, 0x91, 0xb0}},
            {0x80e7d0, {0x48, 0x3b, 0xd1, 0x75, 0x1c, 0x53, 0x48, 0x83}},
            {0x6b2c60, {0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x18, 0x88}},
            {0x773970, {0x48, 0x3b, 0xd1, 0x0f, 0x84, 0xd7, 0xb2, 0xff}},
            {0x44b960, {0x48, 0x3b, 0xd1, 0x0f, 0x84, 0xf7, 0x77, 0x00}},
    };
    if (join_crowd != &join_crowd_x4) {
        return 1;
    }
    for (unsigned i = 0; i < sizeof(calls) / sizeof(calls[0]); i++) {
        unsigned char now[8];
        if (!join_read(X4P(calls[i].rva), now, 8) || memcmp(now, calls[i].head, 8)) {
            return 0;
        }
    }
    return 1;
}
/* Every room with a helper, by its runtime ID (X4's tree in order). */
static unsigned join_crowd_list(void) {
    const unsigned char *cache = join_walker_cache_test, *stack[128], *node = NULL;
    unsigned depth = 0, n = 0;
    if (!cache && (!join_read(X4P(X4_RVA_NAV_MESH_CACHE_INSTANCE), &cache, 8) || !cache)) {
        return 0;
    }
    CRITICAL_SECTION *lock =
            join_walker_cache_test ? NULL : (CRITICAL_SECTION *)(void *)(cache + JOIN_WALKER_CACHE_LOCK);
    if (lock) {
        EnterCriticalSection(lock);
    }
    if (!join_read(cache + JOIN_WALKER_CACHE_MAP + 8, &node, 8)) {
        node = NULL;
    }
    while ((node || depth) && n < JOIN_CROWD_ROOMS) {
        if (node) {
            if (depth == sizeof(stack) / sizeof(stack[0])) {
                break;
            }
            stack[depth++] = node;
            if (!join_read(node + 8, &node, 8)) {
                break;
            }
            continue;
        }
        node = stack[--depth];
        if (!join_read(node + 0x20, &join_crowd_rooms[n], 16)) {
            break;
        }
        n += join_crowd_rooms[n].helper != NULL;
        if (!join_read(node + 0x10, &node, 8)) {
            break;
        }
    }
    if (lock) {
        LeaveCriticalSection(lock);
    }
    return n;
}
/* A helper's crowd and its agents; the number of places, 0 none. */
static int32_t join_crowd_agents(const unsigned char *helper, unsigned char **crowd, unsigned char **agents) {
    int32_t count = 0;
    return join_read(helper + JOIN_WALKER_HELPER_CROWD, crowd, 8) && *crowd && join_read(*crowd, &count, 4) &&
                           join_read(*crowd + 8, agents, 8) && *agents && count > 0 && count <= JOIN_WALKER_AGENTS_MAX
                   ? count
                   : 0;
}
/* Everybody out of one room's crowd: their number, their runtime IDs into ids. An agent whose person is gone or has
 * another place is freed as X4 does it. */
static unsigned join_crowd_empty(unsigned i, uint64_t *ids, unsigned *stale) {
    unsigned char *crowd = NULL, *agents = NULL, *room = join_crowd->find(join_crowd_rooms[i].id);
    const int32_t places = join_crowd_agents(join_crowd_rooms[i].helper, &crowd, &agents);
    unsigned n = 0;
    for (int32_t k = 0; k < places; k++) {
        unsigned char *agent = agents + (size_t)k * JOIN_WALKER_AGENT_SIZE;
        uint64_t id = 0;
        int32_t at = -1;
        if (!*agent) {
            continue;
        }
        memcpy(&id, agent + JOIN_CROWD_PERSON, 8);
        unsigned char *person = join_crowd->find(id);
        if (person && join_read(person + JOIN_CROWD_INDEX, &at, 4) && at == k) {
            join_crowd->take(person, room);
            if (n < JOIN_CROWD_PEOPLE) {
                ids[n++] = id;
            }
        } else {
            ++*stale;
        }
        *agent = 0;
    }
    return n;
}
static uint64_t join_crowd_ids[JOIN_CROWD_PEOPLE];
/* After step T on every client that plays, and on a joiner before its first step: everybody out, the lookup hidden. */
static void join_crowd_out(uint64_t tick) {
    char row[160];
    int n;
    if (!join_shape_hold_on) {
        return;
    }
    if (!join_crowd_known()) { /* another build's code: X4's crowds stay as they are, and the note says so */
        n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_CROWD tick=%llu known=0\r\n",
                     (unsigned long long)tick);
        if (n > 0) {
            crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
        }
        return;
    }
    const unsigned rooms = join_crowd_until ? 0 : join_crowd_list();
    unsigned people = 0, stale = 0;
    for (unsigned i = 0; i < rooms; i++) {
        people += join_crowd_empty(i, join_crowd_ids, &stale);
    }
    const int hidden = join_crowd->hide(1);
    join_crowd_until = tick + JOIN_CROWD_STEPS;
    n = snprintf(row, sizeof(row),
                 "[X4LAN] NATIVE_GATE JOIN_CROWD tick=%llu out=1 rooms=%u people=%u stale=%u hidden=%d\r\n",
                 (unsigned long long)tick, rooms, people, stale, hidden);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
/* What a crowd keeps beside its agents, as in a new one whose last step was this one. */
static void join_crowd_fresh(unsigned char *helper, double now) {
    unsigned char *crowd = NULL, *agents = NULL;
    if (!join_crowd_agents(helper, &crowd, &agents)) {
        return;
    }
    CRITICAL_SECTION *lock =
            join_walker_cache_test ? NULL : (CRITICAL_SECTION *)(void *)(helper + JOIN_CROWD_HELPER_LOCK);
    if (lock) {
        EnterCriticalSection(lock);
    }
    memcpy(helper + JOIN_CROWD_HELPER_TIME, &now, 8);
    for (unsigned q = 0; q < 8; q++) {
        unsigned char *query = crowd + JOIN_CROWD_QUEUE + q * JOIN_CROWD_QUEUE_STRIDE;
        memset(query, 0, 4);
        memset(query + JOIN_CROWD_QUEUE_STATUS, 0, 8);
    }
    const uint32_t first = 1, head = 0;
    memcpy(crowd + JOIN_CROWD_QUEUE_HANDLE, &first, 4);
    memcpy(crowd + JOIN_CROWD_QUEUE_HANDLE + 8, &head, 4);
    if (lock) {
        LeaveCriticalSection(lock);
    }
}
static int join_crowd_by_id(const void *a, const void *b) {
    const uint64_t x = *(const uint64_t *)a, y = *(const uint64_t *)b;
    return (x > y) - (x < y);
}
/* X4's lookup back: at a new round's first step and at the gate's stop. */
static void join_crowd_restore(void) {
    if (join_crowd_until) {
        join_crowd->hide(0);
        join_crowd_until = 0;
    }
}
/* After step T + JOIN_CROWD_STEPS on every client: everybody back, in one order. now: the game time after the step. */
static void join_crowd_back(uint64_t tick, double now) {
    if (!join_crowd_until || tick < join_crowd_until) {
        return;
    }
    join_crowd_restore();
    const unsigned rooms = join_crowd_list();
    unsigned people = 0, stale = 0, full = 0, docks = 0, ended = 0;
    uint64_t order = 0xcbf29ce484222325ull;
    for (unsigned i = 0; i < rooms; i++) {
        join_crowd_fresh(join_crowd_rooms[i].helper, now);
    }
    for (unsigned i = 0; i < rooms; i++) {
        unsigned char *room = join_crowd->find(join_crowd_rooms[i].id);
        if (room) {
            docks += join_crowd->fill(room) != 0;
        }
    }
    for (unsigned i = 0; i < rooms; i++) {
        unsigned char *crowd = NULL, *agents = NULL;
        const unsigned n = join_crowd_empty(i, join_crowd_ids, &stale);
        qsort(join_crowd_ids, n, sizeof(join_crowd_ids[0]), join_crowd_by_id);
        for (unsigned k = 0; k < n; k++) {
            unsigned char *person = join_crowd->find(join_crowd_ids[k]);
            if (person) {
                join_crowd->add(person);
                ended += join_crowd->end(person) != 0;
            }
            order = (order ^ join_crowd_rooms[i].id) * 0x100000001b3ull;
            order = (order ^ join_crowd_ids[k]) * 0x100000001b3ull;
        }
        people += n;
        full += n && (int32_t)n >= join_crowd_agents(join_crowd_rooms[i].helper, &crowd, &agents);
    }
    char row[200];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_CROWD tick=%llu out=0 rooms=%u docks=%u people=%u stale=%u "
                           "full=%u order=%016llx ended=%u\r\n",
                           (unsigned long long)tick, rooms, docks, people, stale, full,
                           (unsigned long long)order, ended);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}

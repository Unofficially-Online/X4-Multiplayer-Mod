/* Join part: what the solver took and gave for every two bodies that touch in step T+1, for the log. Included by
 * session/join/join.h only. */

/* join/moved.h says which ships are apart after a join's first step; these rows say why. Compare them by the names.
 *   JOIN_PAIR    a touch: the two bodies by their owners' keys and records, the two parts that touch, the normal, the
 *                points, and the pushes the solve found. Points apart: the cast saw other shapes or poses. Points equal
 *                everywhere and pushes apart: other masses, or another order of the solve.
 *   JOIN_SHAPE   a body in such a touch: its mass, inertia, damping, friction and bounce, its place, and the shape's
 *                centre with its parts' places, a hash per 16 parts
 *   JOIN_PILOT   a player's ship's PlayerController between step T and T+1, word by word; `p`: an address
 *   JOIN_PILOT_BLOCKS  the rest of it, its motion solver: a hash per 0x40 bytes, addresses left out; `0`: all zero
 *   JOIN_STICK   player 1's controls at the same moment, as they stand between two inputs: every region of X4's that
 *                players/slots/virtual_players calls the simulation's or a device's (held axes, key ramps, timers:
 *                every client runs X4's handlers on the recorded inputs), byte by byte; steering_saved is each PC's
 *                own. Then the player object's words of the simulation, and those that a rebuilt player starts at -1
 * A joiner writes the last three twice under the same step: as the load left them, and after its resume has put the
 * session's in (players/slots/pilot_join_modules.h). The later one counts.
 * Read only, a join's one step. Jolt's layout is the one join/contacts.h and determinism/physics/shape_order use. */
#define JOIN_PAIR_PLACE 0x7fffffu /* a BodyID's bits that are the body's place in the list */
#define JOIN_PAIR_NORMAL 0x18u    /* a touch: its two BodyIDs with their parts at +0, the normal, three floats */
#define JOIN_PAIR_IN_ROW 8u
#define JOIN_PAIR_MAX 2400u /* our bounds: touches, bodies in a touch */
#define JOIN_SHAPE_MAX 160u
#define JOIN_SHAPE_KIDS 0x28u /* a compound's part: its shape's address, place, turn, number */
#define JOIN_SHAPE_KIDS_MAX 4096u
#define JOIN_SHAPE_KIDS_IN_HASH 16u
#define JOIN_SHAPE_COMPOUND 1u /* Jolt's EShapeType, the byte at +0x18 */
#define JOIN_PILOT_IN_ROW 16u
#define JOIN_PILOT_SOLVER 0x840u /* the solver's part that JOIN_PILOT does not write */
#define JOIN_PILOT_SOLVER_END 0x19310u
#define JOIN_PILOT_BLOCK 0x40u
#define JOIN_PILOT_BLOCKS_IN_ROW 40u
#define JOIN_STICK_BYTES 0x200u /* our bound for a region */
#define JOIN_PILOT_ADDRESS(q) ((q) >= 0x100000000ull && (q) < 0x800000000000ull && !((q) & 7u))
typedef struct {
    uint32_t touches, unread, bodies, parts;
} join_pair_counts;
static join_pair_counts join_pairs; /* the last call's */

/* A body's owner by key and which of the owner's records it is (9: none of the first four). */
static unsigned long long join_pair_name(const unsigned char *body, unsigned *which) {
    unsigned char *record = NULL, *owner = NULL, *records[4] = {NULL};
    uint64_t runtime = 0;
    unsigned klass = 0;
    *which = 9u;
    if (!join_read(body + 0x50, &record, 8) || !record || !join_read(record, &owner, 8) || !owner ||
        !join_read(owner + 8, &runtime, 8) || !runtime) {
        return 0;
    }
    if (join_read(owner + 0x260, records, sizeof(records))) {
        for (unsigned k = 4; k--;) {
            *which = records[k] == record ? k : *which;
        }
    }
    return join_key(runtime, &klass);
}
/* A body of the scene by its BodyID, NULL when there is none. */
static unsigned char *join_pair_body(const unsigned char *system, uint32_t id) {
    unsigned char **list = NULL, *body = NULL;
    uint64_t slots = 0;
    if (!join_read(system + 0x10, &slots, 8) || (id & JOIN_PAIR_PLACE) >= slots ||
        !join_read(system + 0x20, &list, 8) || !list || !join_read(list + (id & JOIN_PAIR_PLACE), &body, 8) ||
        ((uintptr_t)body & 1u)) {
        return NULL;
    }
    return body;
}
static void join_shape_row(uint64_t tick, const unsigned char *body) {
    unsigned char place[0x20], motion[0x78] = {0}, head[0x68], *moving = NULL, *shape = NULL, *kids = NULL;
    uint32_t feel[2] = {0}, tail[8] = {0}, mass = 0;
    uint64_t count = 0;
    unsigned which;
    char row[900];
    const unsigned long long key = join_pair_name(body, &which);
    if (!join_read(body, place, sizeof(place)) || !join_read(body + 0x40, &shape, 8) || !shape ||
        !join_read(shape, head, sizeof(head)) || !join_read(body + 0x48, &moving, 8) ||
        !join_read(body + 0x68, feel, 8)) {
        ++join_pairs.unread;
        return;
    }
    if (moving && join_read(moving, motion, sizeof(motion))) {
        memcpy(&mass, motion + 0x58, 4);
        memcpy(tail, motion + 0x5c, 0x1c);
    }
    shape = join_parts_compound(shape); /* inside the shapes around it */
    if (shape && join_read(shape, head, sizeof(head))) {
        memcpy(&count, head + 0x50, 8);
        memcpy(&kids, head + 0x60, 8);
        count = kids && count <= JOIN_SHAPE_KIDS_MAX ? count : 0;
    }
    memset(place + 12, 0, 4); /* three floats, then the turn */
    int n = snprintf(row, sizeof(row),
                     "[X4LAN] NATIVE_GATE JOIN_SHAPE tick=%llu joiner=%d body=%llx.%u mass=%08x inertia=%08x "
                     "rest=%08x:%08x:%08x:%08x:%08x:%08x:%08x feel=%08x:%08x place=%08x kind=%u.%u centre=%08x "
                     "parts=%llu:",
                     (unsigned long long)tick, join_shape_joiner, key, which, mass,
                     join_moved_hash(motion + 0x20, 0x20), tail[0], tail[1], tail[2], tail[3], tail[4], tail[5],
                     tail[6], feel[0], feel[1], join_moved_hash(place, sizeof(place)), (unsigned)head[0x18],
                     (unsigned)head[0x19], join_moved_hash(head + 0x20, 12), (unsigned long long)count);
    uint32_t h = 0;
    for (uint64_t k = 0; k < count; k++) {
        unsigned char part[JOIN_SHAPE_KIDS];
        if (!join_read(kids + k * JOIN_SHAPE_KIDS, part, sizeof(part))) {
            ++join_pairs.unread;
            break;
        }
        ++join_pairs.parts;
        h = h * 0x1000193u ^ join_moved_hash(part + 8, 0x1c);
        if ((k + 1 == count || k % JOIN_SHAPE_KIDS_IN_HASH == JOIN_SHAPE_KIDS_IN_HASH - 1u) && n > 0 &&
            n < (int)sizeof(row) - 14) {
            n += snprintf(row + n, sizeof(row) - (size_t)n, "%08x,", h);
            h = 0;
        }
    }
    join_moved_write(row, n, (int)sizeof(row));
}
static void join_pair_scene(uint64_t tick, unsigned char *system) {
    static uint32_t seen[JOIN_SHAPE_MAX]; /* the bodies whose JOIN_SHAPE row stands already */
    const unsigned char *manager = system + JOIN_CONTACT_MANAGER, *cache;
    unsigned char **block = NULL, *base = NULL, *list = NULL;
    uint32_t write = 0, buckets = 0, bodies = 0, in_row = 0;
    char row[1100];
    int n = 0;
    if (!join_read(manager + JOIN_CONTACT_WRITE, &write, 4) || write > 1u) {
        return;
    }
    cache = manager + (write ^ 1u) * JOIN_CONTACT_CACHE;
    if (!join_read(cache + JOIN_CONTACT_TOUCHES, &block, 8) || !block || !join_read(block, &base, 8) || !base ||
        !join_contact_list(cache + JOIN_CONTACT_TOUCHES + 8, &list, &buckets)) {
        return;
    }
    for (uint32_t b = 0; b < buckets; b++) {
        uint32_t at = JOIN_CONTACT_NONE;
        if (!join_read(list + 4ull * b, &at, 4)) {
            ++join_pairs.unread;
            break;
        }
        while (at != JOIN_CONTACT_NONE && join_pairs.touches < JOIN_PAIR_MAX) {
            unsigned char touch[JOIN_CONTACT_POINT + 4u * JOIN_CONTACT_STRIDE], where[4u * JOIN_CONTACT_PUSH] = {0};
            unsigned char push[4u * 12u] = {0};
            uint32_t id[4];
            uint16_t points = 0;
            unsigned which[2] = {9u, 9u};
            unsigned long long key[2] = {0, 0};
            if (!join_read(base + at, touch, JOIN_CONTACT_POINT)) {
                ++join_pairs.unread;
                break;
            }
            memcpy(id, touch, 16);
            memcpy(&points, touch + JOIN_CONTACT_POINTS, 2);
            if (points > 4u || !join_read(base + at + JOIN_CONTACT_POINT, touch + JOIN_CONTACT_POINT,
                                          points * JOIN_CONTACT_STRIDE)) {
                ++join_pairs.unread;
                break;
            }
            memcpy(&at, touch + JOIN_CONTACT_NEXT, 4);
            ++join_pairs.touches;
            for (unsigned p = 0; p < points; p++) {
                const unsigned char *point = touch + JOIN_CONTACT_POINT + p * JOIN_CONTACT_STRIDE;
                memcpy(where + p * JOIN_CONTACT_PUSH, point, JOIN_CONTACT_PUSH);
                memcpy(push + p * 12u, point + JOIN_CONTACT_PUSH, 12);
            }
            for (unsigned k = 0; k < 2; k++) {
                const unsigned char *body = join_pair_body(system, id[2u * k]);
                uint32_t s = 0;
                if (!body) {
                    continue;
                }
                key[k] = join_pair_name(body, &which[k]);
                while (s < bodies && seen[s] != id[2u * k]) {
                    ++s;
                }
                if (s == bodies && bodies < JOIN_SHAPE_MAX) {
                    seen[bodies++] = id[2u * k];
                }
            }
            if (!in_row) {
                n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_PAIR tick=%llu joiner=%d",
                             (unsigned long long)tick, join_shape_joiner);
            }
            if (n > 0 && n < (int)sizeof(row) - 120) {
                n += snprintf(row + n, sizeof(row) - (size_t)n, " %llx.%u:%x:%llx.%u:%x:%08x:%u:%08x:%08x", key[0],
                              which[0], id[1], key[1], which[1], id[3],
                              join_moved_hash(touch + JOIN_PAIR_NORMAL, 12), (unsigned)points,
                              join_moved_hash(where, sizeof(where)), join_moved_hash(push, sizeof(push)));
            }
            if (++in_row == JOIN_PAIR_IN_ROW) {
                join_moved_write(row, n, (int)sizeof(row));
                in_row = 0;
            }
        }
    }
    if (in_row) {
        join_moved_write(row, n, (int)sizeof(row));
    }
    join_pairs.bodies += bodies;
    for (uint32_t s = 0; s < bodies; s++) {
        const unsigned char *body = join_pair_body(system, seen[s]);
        if (body) {
            join_shape_row(tick, body);
        }
    }
}
/* After step T+1, on every playing client. */
static void join_pairs_rows(uint64_t tick) {
    char row[160];
    memset(&join_pairs, 0, sizeof(join_pairs));
    if (!join_shape_hold_on) {
        return;
    }
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        unsigned char *system = join_contact_system(s);
        if (system) {
            join_pair_scene(tick, system);
        }
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_PAIRS tick=%llu joiner=%d touches=%u bodies=%u parts=%u unread=%u",
                           (unsigned long long)tick, join_shape_joiner, join_pairs.touches, join_pairs.bodies,
                           join_pairs.parts, join_pairs.unread);
    join_moved_write(row, n, (int)sizeof(row));
}
/* A block of the solver: 0 when it is all zero. An address says nothing between two clients: that there is one does. */
static uint32_t join_pilot_block(uint64_t *w) {
    uint64_t any = 0;
    for (unsigned k = 0; k < JOIN_PILOT_BLOCK / 8u; k++) {
        any |= w[k];
        w[k] = JOIN_PILOT_ADDRESS(w[k]) ? 1u : w[k];
    }
    const uint32_t hash = join_moved_hash((const unsigned char *)w, JOIN_PILOT_BLOCK);
    return any ? hash | !hash : 0;
}
static void join_pilot_blocks(uint64_t tick, unsigned long long key, const unsigned char *controller) {
    const uint32_t whole = JOIN_PILOT_BLOCK * JOIN_PILOT_BLOCKS_IN_ROW;
    for (uint32_t at = JOIN_PILOT_SOLVER; at < JOIN_PILOT_SOLVER_END; at += whole) {
        char row[480];
        int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_PILOT_BLOCKS tick=%llu joiner=%d ship=%llx at=%x",
                         (unsigned long long)tick, join_shape_joiner, key, at);
        for (uint32_t b = at; b < at + whole && b < JOIN_PILOT_SOLVER_END && n > 0; b += JOIN_PILOT_BLOCK) {
            const uint32_t left = JOIN_PILOT_SOLVER_END - b;
            uint64_t w[JOIN_PILOT_BLOCK / 8u] = {0};
            n += join_read(controller + b, w, left < sizeof(w) ? left : sizeof(w))
                         ? snprintf(row + n, sizeof(row) - (size_t)n, " %x", (unsigned)join_pilot_block(w))
                         : snprintf(row + n, sizeof(row) - (size_t)n, " -");
        }
        join_moved_write(row, n, (int)sizeof(row));
    }
}
static uint32_t join_stick_row(uint64_t tick, const char *name, const unsigned char *at, uint32_t size) {
    unsigned char bytes[JOIN_STICK_BYTES];
    char row[2u * JOIN_STICK_BYTES + 160u];
    if (size > sizeof(bytes) || !join_read(at, bytes, size)) {
        return 0;
    }
    int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_STICK tick=%llu joiner=%d %s=",
                     (unsigned long long)tick, join_shape_joiner, name);
    for (uint32_t k = 0; k < size && n > 0; k++) {
        n += snprintf(row + n, sizeof(row) - (size_t)n, "%02x", bytes[k]);
    }
    join_moved_write(row, n, (int)sizeof(row));
    return 1;
}
static uint32_t join_stick_rows(uint64_t tick) {
    unsigned char *universe = NULL, *player = NULL;
    uint32_t rows = 0;
    if (!join_read(X4P(VPL_UNIVERSE), &universe, 8) || !universe || !join_read(universe + VPS_SINGLETON, &player, 8)) {
        player = NULL;
    }
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->pointer) {
            continue;
        }
        if (r->base == VPL_BASE_IMAGE && (r->cls == VPL_SIM || r->cls == VPL_DEVICE)) {
            rows += join_stick_row(tick, r->name, X4P(r->offset), r->size);
        } else if (r->base == VPL_BASE_PLAYER && r->cls == VPL_SIM && player) {
            rows += join_stick_row(tick, r->name, player + r->offset, r->size);
        }
    }
    if (player) { /* players/slots/pilot_join/words.h carries these for the other slots */
        rows += join_stick_row(tick, "player_flag", player + 0x6a08, 8);
        rows += join_stick_row(tick, "player_times", player + 0x6e48, 16);
    }
    return rows;
}
/* One PlayerController, that of the ship `key`. */
static void join_pilot_rows(uint64_t tick, unsigned long long key, unsigned char *controller) {
    static const uint32_t part[2][2] = {{0x40u, JOIN_PILOT_SOLVER}, {JOIN_PILOT_SOLVER_END, 0x19510u}};
    for (unsigned p = 0; p < 2; p++) {
        for (uint32_t at = part[p][0]; at < part[p][1]; at += 8u * JOIN_PILOT_IN_ROW) {
            uint64_t w[JOIN_PILOT_IN_ROW];
            char row[420];
            if (!join_read(controller + at, w, sizeof(w))) {
                continue;
            }
            int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE JOIN_PILOT tick=%llu joiner=%d ship=%llx at=%x",
                             (unsigned long long)tick, join_shape_joiner, key, at);
            for (unsigned k = 0; k < JOIN_PILOT_IN_ROW && n > 0; k++) {
                n += JOIN_PILOT_ADDRESS(w[k]) ? snprintf(row + n, sizeof(row) - (size_t)n, " p")
                                              : snprintf(row + n, sizeof(row) - (size_t)n, " %llx",
                                                         (unsigned long long)w[k]);
            }
            join_moved_write(row, n, (int)sizeof(row));
        }
    }
    join_pilot_blocks(tick, key, controller);
}
/* `each` for the PlayerController of every player's ship, found from the bodies of the scenes. */
static void join_pilots_each(uint64_t tick, void (*each)(uint64_t, unsigned long long, unsigned char *)) {
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        unsigned char *system = join_contact_system(s);
        uint64_t slots = 0;
        if (!system || !join_read(system + 0x10, &slots, 8) || slots > JOIN_PAIR_PLACE) {
            continue;
        }
        for (uint32_t i = 0; i < slots; i++) {
            const unsigned char *body = join_pair_body(system, i);
            unsigned char *record = NULL, *owner = NULL, *controller;
            unsigned which;
            if (!body || !join_read(body + 0x50, &record, 8) || !record || !join_read(record, &owner, 8) || !owner) {
                continue;
            }
            const unsigned long long key = join_pair_name(body, &which);
            controller = key && !which ? join_pcsv_controller(owner) : NULL;
            if (controller) {
                each(tick, key, controller);
            }
        }
    }
}
/* Before step T+1, on every playing client. */
static void join_pilots_rows(uint64_t tick) {
    if (join_shape_hold_on) {
        join_pilots_each(tick, join_pilot_rows);
        (void)join_stick_rows(tick);
    }
}

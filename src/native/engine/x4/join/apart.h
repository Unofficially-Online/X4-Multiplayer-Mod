/* Which bodies X4 keeps apart, and which of them sleep: for a late join parted by a touch only one PC has.
 * Before two bodies touch, X4 asks whether their groups may meet, then looks for their owners' numbers in a
 * list of pairs (a ship and what it is docked at, a missile and who shot it). A number there has no age: the
 * pair of an object that is gone stays, a save leaves it out, and the next object with that number inherits
 * it on the session's PCs alone. Two bodies that sleep touch nothing new either.
 * Rows with X4MP_JOIN_LOOK: JOIN_APART behind the join and whenever a list changed, whole=0 not read to its
 * end, gone= pairs with an object that is no more, sum= of the others; JOIN_APART_ROW behind the join, every
 * pair by name. JOIN_LOOK_BODY ends with group.owner.groups it may meet: w awake, z asleep, - cannot move.
 * Reads only. Included by session/join/join_parts.h only. History: docs/native/history/join.md */
#define JOIN_APART_LISTS 2u
#define JOIN_APART_MOST 262144u /* owners in a list, others of an owner; our bound */
#define JOIN_APART_DEEP 64u     /* a tree's depth */
#define JOIN_APART_NUMBER 0x1ffffffu
#define JOIN_APART_ASLEEP 0xffffffffu

/* A node of X4's list: an object's number and those it does not touch, up to two of them in the node. */
typedef struct {
    const unsigned char *up, *left, *right;
    uint64_t colour;
    uint32_t number, pad;
    const uint32_t *others;
    uint64_t room, count;
} join_apart_node;
_Static_assert(sizeof(join_apart_node) == 0x40, "X4's node of a list of pairs");
typedef struct {
    uint64_t sum;
    uint32_t pairs, gone, unnamed, whole;
} join_apart_list;
/* What a body goes by when X4 asks whether it may touch another. */
typedef struct {
    uint64_t may;
    uint32_t group, number, awake, pad;
} join_apart_state;
static join_apart_list join_apart_was[JOIN_APART_LISTS];
static struct {
    char text[900];
    int n;
} join_apart_text;

/* The object that has this number now, by its portable name. there: 0, nobody has it. */
static uint64_t join_apart_name(uint32_t number, int *there) {
    unsigned char *const map = rid_map();
    unsigned klass = 0;
    *there = map && number && rid_slot(map, number) && rid_slot_used(map, number);
    return *there ? join_key((uint64_t)rid_slot_generation(map, number) << 25 | number, &klass) : 0;
}
static void join_apart_end_row(void) {
    join_moved_write(join_apart_text.text, join_apart_text.n, (int)sizeof(join_apart_text.text));
    join_apart_text.n = 0;
}
static void join_apart_pair(join_apart_list *is, uint64_t tick, unsigned list, const uint32_t number[2]) {
    uint64_t name[2], mixed = 0;
    int there[2];
    for (unsigned k = 0; k < 2u; k++) {
        name[k] = join_apart_name(number[k], &there[k]);
        mixed += (name[k] ^ 0x5bd1e995u) * 0x9e3779b97f4a7c15ull;
    }
    ++is->pairs;
    if (!there[0] || !there[1]) {
        ++is->gone; /* a joiner has none of these: not in the sum */
    } else {
        is->unnamed += !name[0] || !name[1];
        is->sum += (mixed ^ mixed >> 29) * 0xbf58476d1ce4e5b9ull; /* whichever has the lower number */
    }
    if (!tick) {
        return;
    }
    const unsigned low = there[1] && (!there[0] || name[1] < name[0]);
    if (!join_apart_text.n) {
        join_apart_text.n = snprintf(join_apart_text.text, sizeof(join_apart_text.text),
                                     "[X4LAN] NATIVE_GATE JOIN_APART_ROW tick=%llu joiner=%d list=%u",
                                     (unsigned long long)tick, join_shape_joiner, list);
    }
    for (unsigned k = 0; k < 2u; k++) {
        const unsigned one = k ? !low : low;
        join_apart_text.n += snprintf(join_apart_text.text + join_apart_text.n, 40, "%s%s%llx", k ? "-" : " ",
                                      there[one] ? "" : "gone:",
                                      (unsigned long long)(there[one] ? name[one] : number[one]));
    }
    if (join_apart_text.n > (int)sizeof(join_apart_text.text) - 90) {
        join_apart_end_row();
    }
}
/* The node behind this one: the leftmost on its right, else the first above that has it on its left. The
 * list's head has the whole tree on its left, so it is the last. NULL: not to be read. */
static const unsigned char *join_apart_next(const unsigned char *at, const join_apart_node *n) {
    const unsigned char *to = n->right ? n->right : n->up;
    for (unsigned i = 0; i < JOIN_APART_DEEP; i++) {
        const unsigned char *way[3]; /* up, left, right */
        if (!join_read(to, way, sizeof(way))) {
            return NULL;
        }
        if (n->right ? !way[1] : way[1] == at) {
            return to;
        }
        at = to;
        to = n->right ? way[1] : way[0];
    }
    return NULL;
}
/* One of the two lists; tick: also a row with every pair, 0: the sum alone. */
static join_apart_list join_apart_take(unsigned list, uint64_t tick) {
    const unsigned char *settings = NULL, *head, *at = NULL;
    join_apart_list is;
    memset(&is, 0, sizeof(is));
    if (!join_read(X4P(X4_RVA_IGNORE_COLLISION_MAP_INSTANCE), &settings, 8) || !settings) {
        return is;
    }
    head = settings + (list ? X4_OFF_IGNORE_COLLISION_MAP_PAIRS_2 : X4_OFF_IGNORE_COLLISION_MAP_PAIRS);
    if (!join_read(head + X4_OFF_IGNORE_COLLISION_MAP_FIRST, &at, 8)) {
        return is;
    }
    for (uint32_t i = 0; at && at != head && i < JOIN_APART_MOST; i++) {
        join_apart_node n;
        if (!join_read(at, &n, sizeof(n))) {
            break;
        }
        const uint32_t *const others =
                n.room == 2u ? (const uint32_t *)(at + offsetof(join_apart_node, others)) : n.others;
        for (uint32_t k = 0; k < n.count && k < JOIN_APART_MOST; k++) {
            uint32_t pair[2] = {n.number, 0};
            if (!join_read(others + k, &pair[1], 4)) {
                break;
            }
            join_apart_pair(&is, tick, list, pair);
        }
        at = join_apart_next(at, &n);
    }
    is.whole = at == head;
    if (join_apart_text.n) {
        join_apart_end_row();
    }
    return is;
}
/* After a step whose rows are wanted; first: the one behind the join. */
static void join_apart_rows(uint64_t tick, int first) {
    for (unsigned list = 0; list < JOIN_APART_LISTS; list++) {
        const join_apart_list is = join_apart_take(list, first ? tick : 0);
        char row[200];
        if (!first && !memcmp(&is, &join_apart_was[list], sizeof(is))) {
            continue;
        }
        join_apart_was[list] = is;
        const int n = snprintf(row, sizeof(row),
                               "[X4LAN] NATIVE_GATE JOIN_APART tick=%llu joiner=%d list=%u whole=%u pairs=%u "
                               "gone=%u unnamed=%u sum=%016llx",
                               (unsigned long long)tick, join_shape_joiner, list, is.whole, is.pairs, is.gone,
                               is.unnamed, (unsigned long long)is.sum);
        join_moved_write(row, n, (int)sizeof(row));
    }
}
static join_apart_state join_apart_body(const unsigned char *body) {
    join_apart_state s;
    struct {
        const unsigned char *filter;
        uint32_t group, number;
    } of;
    const unsigned char *motion = NULL;
    uint32_t active = 0;
    memset(&s, 0, sizeof(s));
    if (join_read(body + X4_OFF_JOLT_BODY_COLLISION_GROUP, &of, sizeof(of))) {
        s.group = of.group;
        s.number = of.number & JOIN_APART_NUMBER;
        if (of.filter && !join_read(of.filter + X4_OFF_COLLISION_GROUP_FILTER_MAY_MEET, &s.may, 8)) {
            s.may = 0;
        }
    }
    s.awake = '-';
    if (join_read(body + X4_OFF_JOLT_BODY_MOTION_PROPERTIES, &motion, 8) && motion &&
        join_read(motion + X4_OFF_JOLT_MOTION_PROPERTIES_JOLT_MOTION_ACTIVE_INDEX, &active, 4)) {
        s.awake = active == JOIN_APART_ASLEEP ? 'z' : 'w';
    }
    return s;
}
/* The end of a body's piece in JOIN_LOOK_BODY. */
static int join_apart_state_text(char *out, size_t size, const join_apart_state *s) {
    int there;
    const uint64_t name = join_apart_name(s->number, &there);
    return snprintf(out, size, ":%x.%llx.%llx:%c", s->group, (unsigned long long)name,
                    (unsigned long long)s->may, (int)s->awake);
}

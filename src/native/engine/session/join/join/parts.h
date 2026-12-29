/* Join part: the parts of every collision shape in one order at T. Included by session/join/join.h only. */

/* A body's shape is a Jolt compound of its owner's parts, in the order X4 added them: the order of the owner's lists
 * of children when the body was made, a part that was lost taken out and a later one put at the end. Jolt goes through
 * two shapes part by part and joins touches of nearly one direction as they come, so the same two big ships with their
 * parts in another order get other sums, and with them another order of the whole island's touches
 * (determinism/physics/island_order.h) and other pushes.
 *
 * A ship made in the session was built in the order of its construction; the joiner builds its shape in the load, from
 * the save's order, and only later puts the lists right (join_world: KIDS). So of six capital ships that touched at T
 * none was pushed alike in step T+1 (24 Dec).
 *
 * With native_gate_join_shape_hold every playing client puts the parts of every shape in one order after step T, the
 * joiner in its admission: by the portable ID of the component a part belongs to, its kind, its place, its turn. The ID
 * comes first, so a place that differs in its last bit moves no part of another component. Both have refreshed the parts
 * to the poses of T (join/shape_hold.h). X4 finds a part by the ID in its shape, never by its number, and changes the
 * order itself when a part goes. The touches of T keep the old numbers: in step T+1 Jolt reports each as new and then
 * the old one as ended, so X4's count of a touch never falls to 0 (0xb7230, 0xb7270). After T+1 both clients add and
 * take away the same parts, so the order stays one.
 *
 * Not covered: a body the joiner makes only after its admission has its shape from its lists, unsorted (the JOIN status
 * field body=, its last number, is 0 when there is none). */
#define JOIN_PARTS_ENTRY 0x28u /* a part: its shape's address, place, turn, a number, 'not turned' */
#define JOIN_PARTS_POSE 8u
#define JOIN_PARTS_POSE_BYTES 0x18u
#define JOIN_PARTS_MAX 4096u /* our bound; a bigger shape stays as it is, counted */
#define JOIN_PARTS_KIND 0x18u /* a shape: EShapeType, then EShapeSubType */
#define JOIN_PARTS_INNER 0x20u /* a decorated shape: the one inside */
#define JOIN_PARTS_OWNER 0x28u /* X4's own kind of part: the component's runtime ID */
#define JOIN_PARTS_COMPOUND 0x0801u /* a compound whose parts may change */
#define JOIN_PARTS_DECORATED 2u
#define JOIN_PARTS_X4 0x10u
typedef struct {
    unsigned char raw[JOIN_PARTS_ENTRY];
    unsigned long long key;
    uint32_t kind, at; /* the kinds of the part and of the shape inside; its number before */
} join_part;
typedef struct {
    uint32_t shapes, turned, parts, moved, ties, over, unread;
    uint64_t names, places; /* a sum over the shapes: the parts' IDs and kinds in their new order; their poses */
} join_parts_counts;
static join_parts_counts join_parts; /* the last call's */
static join_part join_parts_list[JOIN_PARTS_MAX];
static void join_parts_bounds_native(void *compound, uint32_t from, uint32_t number) {
    ((sorder_bounds_fn)(void *)(X4P(SORDER_BOUNDS)))(compound, from, number);
}
static sorder_bounds_fn join_parts_bounds = join_parts_bounds_native; /* tests replace it */

/* Which parts stand elsewhere, when `places` is not the same (25 Dec): a shape's sums by its first component, and of the
 * shapes with many parts (a capital ship's turrets move) every part's place and turn, as far as the bound goes. */
#define JOIN_PARTS_TOLD 600u /* our bound: parts told one by one */
typedef struct {
    char row[1000];
    int n;
} join_parts_line;
static join_parts_line join_parts_sums, join_parts_poses_told;
static uint64_t join_parts_tick;
static uint32_t join_parts_told, join_parts_many = 40u; /* tests set it lower */
static void join_parts_flush(join_parts_line *l) {
    join_moved_write(l->row, l->n, (int)sizeof(l->row));
    l->n = 0;
}
static void join_parts_say(join_parts_line *l, const char *kind, const char *text) {
    const int size = (int)strlen(text);
    if (l->n && l->n + size > (int)sizeof(l->row) - 4) {
        join_parts_flush(l);
    }
    if (!l->n) {
        l->n = snprintf(l->row, sizeof(l->row), "[X4LAN] NATIVE_GATE %s tick=%llu joiner=%d", kind,
                        (unsigned long long)join_parts_tick, join_shape_joiner);
    }
    if (l->n > 0 && l->n + size < (int)sizeof(l->row) - 3) {
        memcpy(l->row + l->n, text, (size_t)size + 1u);
        l->n += size;
    }
}
/* One shape, its parts in their new order. */
static void join_parts_tell(uint32_t count, uint64_t names, uint64_t places) {
    unsigned long long first = 0;
    char text[120];
    for (uint32_t i = 0; i < count && !first; i++) {
        first = join_parts_list[i].key;
    }
    snprintf(text, sizeof(text), " %llx:%u:%08x:%08x", first, count, (unsigned)(names ^ names >> 32),
             (unsigned)(places ^ places >> 32));
    join_parts_say(&join_parts_sums, "JOIN_PARTS_SHAPE", text);
    for (uint32_t i = 0; count >= join_parts_many && i < count && join_parts_told < JOIN_PARTS_TOLD; i++) {
        uint32_t at[JOIN_PARTS_POSE_BYTES / 4];
        memcpy(at, join_parts_list[i].raw + JOIN_PARTS_POSE, sizeof(at));
        snprintf(text, sizeof(text), " %llx:%x:%08x,%08x,%08x:%08x,%08x,%08x", join_parts_list[i].key,
                 join_parts_list[i].kind, at[0], at[1], at[2], at[3], at[4], at[5]);
        join_parts_say(&join_parts_poses_told, "JOIN_PARTS_POSE", text);
        ++join_parts_told;
    }
}

/* By value, not by byte. A last bit can still swap two parts of one component that share the numbers before it. */
static int join_parts_poses(const join_part *a, const join_part *b) {
    float x[JOIN_PARTS_POSE_BYTES / 4], y[JOIN_PARTS_POSE_BYTES / 4];
    memcpy(x, a->raw + JOIN_PARTS_POSE, sizeof(x));
    memcpy(y, b->raw + JOIN_PARTS_POSE, sizeof(y));
    for (unsigned k = 0; k < JOIN_PARTS_POSE_BYTES / 4; k++) {
        if (x[k] < y[k] || x[k] > y[k]) {
            return x[k] < y[k] ? -1 : 1;
        }
    }
    return 0;
}
static int join_parts_differ(const join_part *a, const join_part *b) {
    if (a->key != b->key) {
        return a->key < b->key ? -1 : 1;
    }
    if (a->kind != b->kind) {
        return a->kind < b->kind ? -1 : 1;
    }
    return join_parts_poses(a, b);
}
static int join_parts_compare(const void *x, const void *y) {
    const join_part *a = x, *b = y;
    const int differ = join_parts_differ(a, b);
    return differ ? differ : a->at < b->at ? -1 : a->at > b->at;
}
/* The compound of a body's shape, through the shapes around it; NULL when it is none whose parts may change. */
static unsigned char *join_parts_compound(unsigned char *shape) {
    for (unsigned depth = 0; shape && depth < 8; depth++) {
        uint16_t kind = 0;
        if (!join_read(shape + JOIN_PARTS_KIND, &kind, 2)) {
            return NULL;
        }
        if (kind == JOIN_PARTS_COMPOUND) {
            return shape;
        }
        if ((kind & 0xffu) != JOIN_PARTS_DECORATED || !join_read(shape + JOIN_PARTS_INNER, &shape, 8)) {
            return NULL;
        }
    }
    return NULL;
}
static int join_parts_read(const unsigned char *entry, uint32_t at, join_part *p) {
    unsigned char *shape = NULL, *inner = NULL;
    uint16_t kind = 0, inside = 0;
    uint64_t owner = 0;
    unsigned klass = 0;
    if (!join_read(entry, p->raw, JOIN_PARTS_ENTRY)) {
        return 0;
    }
    memcpy(&shape, p->raw, 8);
    if (!shape || !join_read(shape + JOIN_PARTS_KIND, &kind, 2)) {
        return 0;
    }
    if ((kind >> 8) == JOIN_PARTS_X4 &&
        (!join_read(shape + JOIN_PARTS_OWNER, &owner, 8) || !join_read(shape + JOIN_PARTS_INNER, &inner, 8) ||
         !inner || !join_read(inner + JOIN_PARTS_KIND, &inside, 2))) {
        return 0;
    }
    p->key = owner ? join_key(owner, &klass) : 0;
    p->kind = (uint32_t)kind << 16 | inside;
    p->at = at;
    return 1;
}
static void join_parts_one(unsigned char *compound) {
    unsigned char *entries = NULL;
    uint64_t count = 0;
    uint32_t moved = 0;
    if (!join_read(compound + 0x50, &count, 8) || !join_read(compound + 0x60, &entries, 8)) {
        ++join_parts.unread;
        return;
    }
    if (count < 2 || !entries) {
        return;
    }
    if (count > JOIN_PARTS_MAX) {
        ++join_parts.over;
        return;
    }
    for (uint32_t i = 0; i < count; i++) {
        if (!join_parts_read(entries + (size_t)i * JOIN_PARTS_ENTRY, i, &join_parts_list[i])) {
            ++join_parts.unread; /* a shape we do not know stays as it is */
            return;
        }
    }
    uint64_t names = 14695981039346656037ull, places = names;
    ++join_parts.shapes;
    join_parts.parts += (uint32_t)count;
    qsort(join_parts_list, (size_t)count, sizeof(*join_parts_list), join_parts_compare);
    for (uint32_t i = 0; i < count; i++) {
        moved += join_parts_list[i].at != i;
        join_parts.ties += i && !join_parts_differ(&join_parts_list[i - 1], &join_parts_list[i]);
        names = ((names ^ join_parts_list[i].key) * 1099511628211ull ^ join_parts_list[i].kind) * 1099511628211ull;
        for (unsigned k = JOIN_PARTS_POSE; k < JOIN_PARTS_POSE + JOIN_PARTS_POSE_BYTES; k++) {
            places = (places ^ join_parts_list[i].raw[k]) * 1099511628211ull;
        }
    }
    join_parts.names += names; /* a sum: the bodies stand in another order on every client */
    join_parts.places += places;
    join_parts_tell((uint32_t)count, names, places);
    if (!moved) {
        return;
    }
    for (uint32_t i = 0; i < count; i++) {
        memcpy(entries + (size_t)i * JOIN_PARTS_ENTRY, join_parts_list[i].raw, JOIN_PARTS_ENTRY);
    }
    join_parts_bounds(compound, 0, (uint32_t)count);
    ++join_parts.turned;
    join_parts.moved += moved;
}
/* Crash note JOIN_PARTS: shapes=, parts=, names= and places= the same on every client (names= alone the same: a part
 * stands elsewhere, so the poses of T differ); turned= the shapes put in another order; ties=
 * parts of one owner, kind, place and turn, whose order stays each client's own: 0, or that shape is not cured;
 * over=, unread= 0. JOIN_PARTS_SHAPE and JOIN_PARTS_POSE say which. */
static void join_parts_order(uint64_t tick) {
    char row[300];
    memset(&join_parts, 0, sizeof(join_parts));
    if (!join_shape_hold_on) {
        return;
    }
    join_parts_tick = tick;
    join_parts_told = 0;
    for (unsigned s = 0; s < JOIN_SCENES; s++) {
        unsigned char *system = join_contact_system(s), **list = NULL;
        uint64_t slots = 0;
        if (!system || !join_read(system + 0x10, &slots, 8) || slots > 0x800000u ||
            !join_read(system + 0x20, &list, 8) || !list) {
            continue;
        }
        for (uint64_t i = 0; i < slots; i++) {
            unsigned char *body = NULL, *shape = NULL;
            if (!join_read(list + i, &body, 8) || !body || ((uintptr_t)body & 1u) ||
                !join_read(body + 0x40, &shape, 8) || !(shape = join_parts_compound(shape))) {
                continue;
            }
            join_parts_one(shape);
        }
    }
    join_parts_flush(&join_parts_sums);
    join_parts_flush(&join_parts_poses_told);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_PARTS tick=%llu joiner=%d shapes=%u parts=%u turned=%u moved=%u "
                           "ties=%u over=%u unread=%u names=%016llx places=%016llx",
                           (unsigned long long)tick, join_shape_joiner, join_parts.shapes, join_parts.parts,
                           join_parts.turned, join_parts.moved, join_parts.ties, join_parts.over, join_parts.unread,
                           (unsigned long long)join_parts.names, (unsigned long long)join_parts.places);
    join_moved_write(row, n, (int)sizeof(row));
}

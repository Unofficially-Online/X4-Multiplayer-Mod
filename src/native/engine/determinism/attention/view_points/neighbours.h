/* View points, part: the zones beside the one a player comes into.
 * X4 shows the ships of a neighbouring zone only from level 7 on; below it a ship has no body and its fight is
 * worked out by numbers. A zone above level 5 asks again for its level by itself in every step, one at 5 or below
 * never does. What lifts it then is X4's OnCameraEntered (slot 366) of the zone the camera comes into: it asks
 * every zone linked to it. A camera is one PC's own, so filters.h answers those questions with the old level, and
 * whoever came back from far away within one sector, or arrived where another player already was, could have
 * neighbours that stayed far off for good.
 * Here the latch calls that handler itself for each zone a view point comes into, in the same step on every PC.
 * The handler only names the zones: each question of it is answered with the old level and noted. Then they are
 * asked in the order of their runtime IDs, for the order of a zone's links is not promised to be alike on two PCs.
 * Status: neighbours=entered/asked/raised/left[@step:zone:from:to] (the last zone raised). */
#ifndef X4MP_RUST_VIEW_POINTS

/* X4's OnCameraEntered of a zone: the zone, and the object the camera came into (the zone, or it does nothing). */
typedef void (*view_camera_entered_fn)(x4_component zone, x4_component entered);

typedef struct {
    uint64_t id;
    x4_component zone;
} view_neighbour_t;
static struct {
    int naming; /* X4's handler runs for us */
    unsigned count;
    view_neighbour_t named[VIEW_NEIGHBOURS_MAX];
    uint64_t entered, asked, raised, left; /* zones come into; neighbours asked, lifted, past the table */
    uint64_t last_tick, last_id; /* the last zone raised */
    int last_from, last_to;
} view_neighbours;

/* 1 when the question is one of X4's handler while it runs for us: the zone is noted and keeps its level. */
static int view_neighbour_note(x4_component object, int *result) {
    if (!view_neighbours.naming) {
        return 0;
    }
    const x4_i32 level = x4_component_attention(object);
    if (!level.ok) {
        return 0;
    }
    if (view_neighbours.count < VIEW_NEIGHBOURS_MAX) {
        const x4_u64 id = x4_component_runtime_id(object);
        view_neighbours.named[view_neighbours.count].id = id.ok ? id.value : 0;
        view_neighbours.named[view_neighbours.count++].zone = object;
    } else {
        ++view_neighbours.left;
    }
    *result = level.value;
    return 1;
}
static int view_neighbour_order(const void *a, const void *b) {
    const uint64_t x = ((const view_neighbour_t *)a)->id, y = ((const view_neighbour_t *)b)->id;
    return (x > y) - (x < y);
}
/* X4's handler names the zones linked to each of `zones`; sorted by their runtime IDs. */
static void view_neighbours_name(const x4_component *zones, unsigned count) {
    view_neighbours.count = 0;
    for (unsigned i = 0; i < count; i++) {
        void **vtable = NULL;
        view_camera_entered_fn entered = NULL;
        if (x4_is_null(zones[i]) || !read_local((const void *)zones[i].raw, &vtable, 8) || !vtable ||
            !read_local(vtable + X4_SLOT_COMPONENT_CAMERA_ENTERED, &entered, 8) || !entered) {
            continue;
        }
        ++view_neighbours.entered;
        view_neighbours.naming = 1;
        entered(zones[i], zones[i]);
        view_neighbours.naming = 0;
    }
    qsort(view_neighbours.named, view_neighbours.count, sizeof(*view_neighbours.named), view_neighbour_order);
}

/* ---- The status row's field ---- */

/* Appends neighbours= behind the row's first n characters, whole or not at all; the row's new length. */
static int view_neighbours_text(char *out, size_t capacity, int n) {
    int more = snprintf(out + n, capacity - (size_t)n, " neighbours=%llu/%llu/%llu/%llu",
                        (unsigned long long)view_neighbours.entered, (unsigned long long)view_neighbours.asked,
                        (unsigned long long)view_neighbours.raised, (unsigned long long)view_neighbours.left);
    if (view_neighbours.raised && more > 0 && (size_t)(n + more) < capacity) {
        more += snprintf(out + n + more, capacity - (size_t)(n + more), "@%llu:%llx:%d:%d",
                         (unsigned long long)view_neighbours.last_tick,
                         (unsigned long long)view_neighbours.last_id, view_neighbours.last_from,
                         view_neighbours.last_to);
    }
    if (more > 0 && (size_t)(n + more) < capacity) {
        return n + more;
    }
    out[n] = 0;
    return n;
}
#endif

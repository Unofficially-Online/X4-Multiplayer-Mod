#ifndef OWN_SNAP_BOXES_OF_H
#define OWN_SNAP_BOXES_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- How much room a station of an owned sector takes up ----
 * X4 keeps five boxes of a station and six lengths behind them. It adds them up from the station's parts, one after the other,
 * and does so anew when a part comes, goes, breaks or is mended (0x8013f0, 0x801ce0; READING). In an owned sector that happens
 * at the owner alone, and the same parts in another order, or with what stood there before, give other last digits. The late
 * join found it first (BNDS, session/join/join_world: 819 of 855 stations a hair or more apart), and carries the same words.
 * THE FAULT (rows 186 and 198): a ship that comes near enough to be seen is pushed out of what is in its way, up to the edge of
 * the box. MEASURED (loop3-0565-launch, 7249e in 2,846, and loop3-0563-newborn, 6fc1b in 6,149): in a sector that had been one
 * PC's own its ship stood 23 and 37 mm off from then on, exactly along the push's direction. That it was a station's box is an
 * INFERENCE: `sown_bx_unlike` says whether they are unlike.
 * So they go with a turn that closes the sector, among the records of the engines (drives_of.h), six for a station. They are
 * put when all parts of the turn are in and what is gone has gone: X4 adds them up once more for that.
 * AND OF WHAT IS AS BIG AS WHAT HANGS IN IT: a nav context, which a big ship is as big as, and a module that can be walked in, from
 * which X4 adds up a station's boxes the next time. Four boxes each; their counters and the switch are in hung_sizes.rs, which
 * has the measurements. They are put as a station's are, and nobody is told.
 * Included by drives_of.h. */

/* In the place of an engine's record (own_snap_drive_rec). */
#define OWN_SNAP_BOX_WORDS 9u /* a middle and half a size, four numbers each, and the radius */
typedef struct {
    uint64_t key;
    uint32_t words[OWN_SNAP_BOX_WORDS]; /* a box; or the six lengths */
    uint32_t nothing[2];
    uint32_t mark;  /* OWN_SNAP_BOX_MARK: no other record has that there */
    uint32_t which; /* the box, in the late join's order; X4_STATION_BOUNDS_STRUCTS: the lengths */
    uint32_t nothing_more;
} own_snap_box_rec;
#define OWN_SNAP_BOX_MARK 7u
#define OWN_SNAP_BOXES (X4_STATION_BOUNDS_STRUCTS + 1u) /* of one station */
_Static_assert(sizeof(own_snap_box_rec) == sizeof(own_snap_drive_rec) &&
                       offsetof(own_snap_box_rec, mark) == offsetof(own_snap_drive_rec, on) &&
                       OWN_SNAP_BOX_WORDS * 4u == X4_STATION_BOUNDS_SIZE,
               "own_snap_box_rec: the same place in a piece, and known by its mark");
#define OWN_SNAP_BOX_GETTER 0x14b0u /* X4's question for the size of a thing, in its table; a station has its own */
#define OWN_SNAP_BOX_LENGTHS 6u
/* Of a nav context and a module: `which` is 16 and 32 and the box's number. */
#define OWN_SNAP_HUNG_BOXES 4u
#define OWN_SNAP_HUNG_BOX_BYTES 48u
#define OWN_SNAP_HUNG_KIND 16u
#define OWN_SNAP_HUNG_KINDS 2u
#define OWN_SNAP_NO_BOXES UINT32_MAX

/* The boxes of a turn whose last part is not here yet. */
typedef struct {
    own_snap_box_rec *records;
    uint32_t n, room;
} own_snap_boxes_list;
static own_snap_boxes_list own_snap_boxes_kept[9]; /* by the slot they come from */
static own_snap_boxes_list *own_snap_boxes_now;    /* those of the turn that is taken in now; NULL: none is */

/* Where box `which` stands in its thing, and how many numbers it has; 0: there is no such box. */
static uint32_t own_snap_box_at(uint32_t which, uint32_t *words) {
    static const uint32_t first[OWN_SNAP_HUNG_KINDS] = {X4_OFF_NAV_CONTEXT_BOXES,
                                                        X4_OFF_WALKABLE_MODULE_BOXES};
    const uint32_t kind = which / OWN_SNAP_HUNG_KIND, box = which % OWN_SNAP_HUNG_KIND;
    if (kind) {
        *words = OWN_SNAP_BOX_WORDS;
        return kind <= OWN_SNAP_HUNG_KINDS && box < OWN_SNAP_HUNG_BOXES
                       ? first[kind - 1u] + box * OWN_SNAP_HUNG_BOX_BYTES
                       : 0u;
    }
    *words = which < X4_STATION_BOUNDS_STRUCTS ? OWN_SNAP_BOX_WORDS : OWN_SNAP_BOX_LENGTHS;
    return which < X4_STATION_BOUNDS_STRUCTS    ? x4_station_bounds_structs[which]
           : which == X4_STATION_BOUNDS_STRUCTS ? X4_OFF_STATION_BOUNDS_TAIL
                                                : 0u;
}
/* What keeps its boxes as `object` does, for X4 asks each of them for its size in a way of its own: 0 a station, 1 a nav context,
 * 2 a module that can be walked in, OWN_SNAP_NO_BOXES any other thing. */
static uint32_t own_snap_box_kind(const unsigned char *object) {
    uintptr_t table = 0, getter = 0;
    if (!object || !join_read(object, &table, 8) || !table ||
        !join_read((const void *)(table + OWN_SNAP_BOX_GETTER), &getter, 8)) {
        return OWN_SNAP_NO_BOXES;
    }
    return getter == (uintptr_t)X4P(X4_RVA_STATION_GET_BOUNDS)           ? 0u
           : getter == (uintptr_t)X4P(X4_RVA_NAV_CONTEXT_GET_BOUNDS)     ? 1u
           : getter == (uintptr_t)X4P(X4_RVA_WALKABLE_MODULE_GET_BOUNDS) ? 2u
                                                                         : OWN_SNAP_NO_BOXES;
}
/* The boxes of `object`, with the key `key`, into `out` (room for OWN_SNAP_BOXES); how many, 0: it has none. */
static uint32_t own_snap_boxes_of(uint64_t key, const unsigned char *object, own_snap_box_rec *out) {
    const uint32_t kind = key ? own_snap_box_kind(object) : OWN_SNAP_NO_BOXES;
    const uint32_t n = kind == OWN_SNAP_NO_BOXES ? 0u : kind ? OWN_SNAP_HUNG_BOXES : OWN_SNAP_BOXES;
    memset(out, 0, OWN_SNAP_BOXES * sizeof(*out));
    for (uint32_t i = 0; i < n; i++) {
        uint32_t words;
        const uint32_t which = kind * OWN_SNAP_HUNG_KIND + i, at = own_snap_box_at(which, &words);
        out[i].key = key;
        out[i].mark = OWN_SNAP_BOX_MARK;
        out[i].which = which;
        if (!join_read(object + at, out[i].words, words * 4u)) {
            return 0;
        }
    }
    return n;
}
/* The fourth number of a middle and of a size is what stood there before, each PC's own: it goes along, and counts nowhere. */
static int own_snap_box_counts(uint32_t which, uint32_t word) {
    return which == X4_STATION_BOUNDS_STRUCTS || (word != 3u && word != 7u);
}
/* By how many millionths of a metre two boxes are apart in the number that is most so; 0: they are alike. */
static uint64_t own_snap_box_apart(const own_snap_box_rec *one, const own_snap_box_rec *other) {
    uint64_t most = 0;
    for (uint32_t i = 0; i < OWN_SNAP_BOX_WORDS; i++) {
        if (one->words[i] != other->words[i] && own_snap_box_counts(one->which, i)) {
            float a, b;
            memcpy(&a, &one->words[i], 4);
            memcpy(&b, &other->words[i], 4);
            const double by = a > b ? (double)a - b : (double)b - a;
            const uint64_t apart = by < 1e9 ? (uint64_t)(by * 1e6) + 1u : UINT64_MAX; /* also what is no number */
            most = apart > most ? apart : most;
        }
    }
    return most;
}

/* Those among the `n` records at `bytes` (at any address) wait until the turn is in. */
static void own_snap_boxes_keep(const void *bytes, uint32_t n) {
    own_snap_boxes_list *const list = own_snap_boxes_now;
    for (uint32_t i = 0; list && i < n; i++) {
        own_snap_box_rec r;
        memcpy(&r, (const unsigned char *)bytes + (size_t)i * sizeof(r), sizeof(r));
        if (r.mark != OWN_SNAP_BOX_MARK) {
            continue;
        }
        if (list->n == list->room) {
            const uint32_t room = list->room ? list->room * 2u : 64u;
            own_snap_box_rec *grown = realloc(list->records, (size_t)room * sizeof(*grown));
            if (!grown) {
                return; /* the look behind the opening sees it */
            }
            list->records = grown;
            list->room = room;
        }
        list->records[list->n++] = r;
    }
}
/* `object` has the box that `r` tells. 1: it had another one, *apart says how far; 0: the same; -1: it has no such box. */
static int own_snap_box_put(unsigned char *object, const own_snap_box_rec *r, uint64_t *apart, int is_put) {
    own_snap_box_rec own = {0};
    uint32_t words;
    const uint32_t at = own_snap_box_at(r->which, &words);
    if (!at || own_snap_box_kind(object) != r->which / OWN_SNAP_HUNG_KIND ||
        !join_read(object + at, own.words, words * 4u)) {
        return -1;
    }
    own.which = r->which;
    *apart = own_snap_box_apart(&own, r);
    if (is_put) {
        join_poke((uintptr_t)(object + at), r->words, words * 4u);
    }
    return *apart != 0;
}
/* All of the turn that is in now, for what is in `sector`: [0] the stations, [1] the nav contexts and modules. */
static void own_snap_boxes_put(own_snap_boxes_list *list, const unsigned char *sector) {
    uint64_t told[2] = {0}, unlike[2] = {0}, none[2] = {0}, last[2] = {0}, most[2] = {0};
    const int is_on[2] = {1, x4sown_sizes_on()};
    for (uint32_t i = 0; i < list->n; i++) {
        const own_snap_box_rec *r = &list->records[i];
        const uint64_t runtime = own_snap_runtime(r->key);
        unsigned char *const object = runtime ? join_object(runtime) : NULL;
        const uint32_t of = r->which >= OWN_SNAP_HUNG_KIND;
        const int is_in = object && sector && own_snap_within(object, (uintptr_t)sector);
        uint64_t apart = 0;
        const int is_new = is_in ? own_snap_box_put(object, r, &apart, is_on[of]) : -1;
        told[of]++;
        none[of] += is_new < 0;
        unlike[of] += is_new > 0;
        last[of] = is_new > 0 ? r->key : last[of];
        most[of] = apart > most[of] ? apart : most[of];
    }
    x4sown_boxes_put(told[0], unlike[0], none[0], last[0], most[0]);
    x4sown_sizes_put(told[1], unlike[1], none[1], last[1], most[1]);
    list->n = 0;
}

/* One number for the boxes of all stations of `t`: in the step a sector opens every PC has the same. */
static uint64_t own_snap_boxes_sum(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        own_snap_box_rec boxes[OWN_SNAP_BOXES];
        if (own_snap_boxes_of(t->ids[i].portable, join_object(t->ids[i].runtime), boxes) == OWN_SNAP_BOXES) {
            for (uint32_t which = 0; which < X4_STATION_BOUNDS_STRUCTS; which++) {
                boxes[which].words[3] = boxes[which].words[7] = 0; /* own_snap_box_counts */
            }
            sum += own_snap_bytes(boxes, sizeof(boxes), OWN_SNAP_DRIVES_SEED);
        }
    }
    return sum;
}
#endif
#endif

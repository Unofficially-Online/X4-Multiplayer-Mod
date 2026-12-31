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
 * Not covered: the boxes of a station's own parts, from which X4 adds up the next ones.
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

/* The boxes of a turn whose last part is not here yet. */
typedef struct {
    own_snap_box_rec *records;
    uint32_t n, room;
} own_snap_boxes_list;
static own_snap_boxes_list own_snap_boxes_kept[9]; /* by the slot they come from */
static own_snap_boxes_list *own_snap_boxes_now;    /* those of the turn that is taken in now; NULL: none is */

/* Where box `which` of a station stands, and how many numbers it has; 0: there is no such box. */
static uint32_t own_snap_box_at(uint32_t which, uint32_t *words) {
    *words = which < X4_STATION_BOUNDS_STRUCTS ? OWN_SNAP_BOX_WORDS : OWN_SNAP_BOX_LENGTHS;
    return which < X4_STATION_BOUNDS_STRUCTS    ? x4_station_bounds_structs[which]
           : which == X4_STATION_BOUNDS_STRUCTS ? X4_OFF_STATION_BOUNDS_TAIL
                                                : 0u;
}
/* `object` is a station: X4 asks it for its size as it asks no other thing. */
static int own_snap_has_boxes(const unsigned char *object) {
    uintptr_t table = 0, getter = 0;
    return object && join_read(object, &table, 8) && table &&
           join_read((const void *)(table + OWN_SNAP_BOX_GETTER), &getter, 8) &&
           getter == (uintptr_t)X4P(X4_RVA_STATION_GET_BOUNDS);
}
/* The boxes of `object`, with the key `key`, into `out` (OWN_SNAP_BOXES of them); 0: it is no station. */
static int own_snap_boxes_of(uint64_t key, const unsigned char *object, own_snap_box_rec *out) {
    int is_read = key && own_snap_has_boxes(object);
    memset(out, 0, OWN_SNAP_BOXES * sizeof(*out));
    for (uint32_t which = 0; is_read && which < OWN_SNAP_BOXES; which++) {
        uint32_t words;
        const uint32_t at = own_snap_box_at(which, &words);
        out[which].key = key;
        out[which].mark = OWN_SNAP_BOX_MARK;
        out[which].which = which;
        is_read = join_read(object + at, out[which].words, words * 4u);
    }
    return is_read;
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
/* `object` has the box that `r` tells. 1: it had another one, *apart says how far; 0: the same; -1: it is no station. */
static int own_snap_box_put(unsigned char *object, const own_snap_box_rec *r, uint64_t *apart) {
    own_snap_box_rec own = {0};
    uint32_t words;
    const uint32_t at = own_snap_box_at(r->which, &words);
    if (!at || !own_snap_has_boxes(object) || !join_read(object + at, own.words, words * 4u)) {
        return -1;
    }
    own.which = r->which;
    *apart = own_snap_box_apart(&own, r);
    join_poke((uintptr_t)(object + at), r->words, words * 4u);
    return *apart != 0;
}
/* All of the turn that is in now, for the stations that are in `sector`. */
static void own_snap_boxes_put(own_snap_boxes_list *list, const unsigned char *sector) {
    uint64_t unlike = 0, none = 0, last = 0, most = 0;
    for (uint32_t i = 0; i < list->n; i++) {
        const own_snap_box_rec *r = &list->records[i];
        const uint64_t runtime = own_snap_runtime(r->key);
        unsigned char *const object = runtime ? join_object(runtime) : NULL;
        uint64_t apart = 0;
        const int is_new = object && sector && own_snap_within(object, (uintptr_t)sector) ? own_snap_box_put(object, r, &apart) : -1;
        none += is_new < 0;
        unlike += is_new > 0;
        last = is_new > 0 ? r->key : last;
        most = apart > most ? apart : most;
    }
    x4sown_boxes_put(list->n, unlike, none, last, most);
    list->n = 0;
}

/* One number for the boxes of all stations of `t`: in the step a sector opens every PC has the same. */
static uint64_t own_snap_boxes_sum(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        own_snap_box_rec boxes[OWN_SNAP_BOXES];
        if (own_snap_boxes_of(t->ids[i].portable, join_object(t->ids[i].runtime), boxes)) {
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

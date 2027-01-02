#ifdef X4_RUST_BRIDGE
/* ---- A piece's way to the other PCs (perf/sector_owner/pieces.rs) ----
 * Over the lane for big player data (core/net/bulk_lane.h): cut in parts, each a record of the lane with own_snap_part in
 * front. The lane says when every PC has a part; only then does the message leave that names the piece, so a piece is
 * looked up and never waited for. A test on one PC may send pieces as files in a folder both X4 reach.
 * Included by own_snap.h. */

/* What stands in front of a part. */
typedef struct {
    char mark[4];
    uint32_t slot; /* whose piece */
    uint64_t number; /* and which */
    uint32_t part, parts;
} own_snap_part;
static const char own_snap_part_mark[4] = {'X', '4', 'P', 'C'}; /* tools/dev/native_gate_bulk_lane.py knows it, too */

#define OWN_SNAP_PART (512u * 1024u) /* bytes of a piece in one record */
#define OWN_SNAP_PARTS 33u /* pieces.rs ROOM, and one more; a bit each in own_snap_way_rec.held */
/* A piece this short goes before the others that wait: records and answers wait for it. */
#define OWN_SNAP_SHORT 4096u
/* A number with this bit is made of what the piece is about, and no record names it (pieces.rs NAMED): one PC waits for it. */
#define OWN_SNAP_NAMED (1ull << 63)
/* Pieces of this PC on their way at most; from half of them on none is begun (own_snap_way_most). MEASURED in a resync
 * of the busy save: a piece takes seven steps to everybody and back, and with 32 on their way the line had room for
 * twice as much. */
#define OWN_SNAP_WAY 128u

/* This PC's pieces that go over the lane. */
typedef struct {
    uint64_t number; /* 0: free */
    size_t bytes;
    uint64_t held; /* bit i: part i is with every PC; noted, for the lane may drop such a record */
    uint32_t parts;
    unsigned char id[OWN_SNAP_PARTS][BLANE_ID];
} own_snap_way_rec;
static own_snap_way_rec own_snap_way[OWN_SNAP_WAY];
static uint64_t own_snap_way_last; /* the number of the last piece that went */
static uint32_t own_snap_way_from; /* bit slot - 1: a piece of this player went or was read in this session */

static void own_snap_way_is_from(uint32_t slot) {
    own_snap_way_from |= slot - 1u < 32u ? 1u << (slot - 1u) : 0u;
}
/* So many of this PC's on their way, and none is begun: all players' together leave half of the lane's records to those
 * that have come and wait for their step. */
static unsigned own_snap_way_most(void) {
    const unsigned players = (unsigned)__builtin_popcount(own_snap_way_from);
    const unsigned each = BLANE_RECORDS / 2u / (players ? players : 1u);
    return each < OWN_SNAP_WAY / 2u ? each : OWN_SNAP_WAY / 2u;
}

/* Every PC has all of it. */
static int own_snap_way_held(own_snap_way_rec *w) {
    for (uint32_t i = 0; i < w->parts; i++) {
        if (!(w->held >> i & 1u) && blane_ok(w->id[i])) {
            w->held |= 1ull << i;
        }
    }
    return w->held == (1ull << w->parts) - 1u;
}
static int32_t own_snap_lane_send(uint32_t slot, uint64_t number, const unsigned char *bytes, size_t length) {
    own_snap_way_rec *w = NULL;
    for (unsigned i = 0; i < OWN_SNAP_WAY && !w; i++) {
        w = own_snap_way_held(&own_snap_way[i]) ? &own_snap_way[i] : NULL;
    }
    const size_t parts = (length + OWN_SNAP_PART - 1u) / OWN_SNAP_PART;
    unsigned char *record = w && parts && parts <= OWN_SNAP_PARTS ? malloc(sizeof(own_snap_part) + OWN_SNAP_PART) : NULL;
    if (!record) {
        return 0;
    }
    memset(w, 0, sizeof(*w));
    own_snap_part head = {{0}, slot, number, 0, (uint32_t)parts};
    memcpy(head.mark, own_snap_part_mark, sizeof(head.mark));
    int ok = 1;
    for (; ok && head.part < head.parts; head.part++) {
        const size_t at = (size_t)head.part * OWN_SNAP_PART;
        const size_t n = length - at < OWN_SNAP_PART ? length - at : OWN_SNAP_PART;
        memcpy(record, &head, sizeof(head));
        memcpy(record + sizeof(head), bytes + at, n);
        const int goes_first = length <= OWN_SNAP_SHORT || (number & OWN_SNAP_NAMED);
        ok = (goes_first ? blane_put : blane_put_behind)(record, (unsigned)(sizeof(head) + n), w->id[head.part]) != 0;
    }
    free(record);
    if (ok) {
        w->number = number;
        w->bytes = length;
        w->parts = head.parts;
        own_snap_way_last = number & OWN_SNAP_NAMED ? own_snap_way_last : number;
        own_snap_way_is_from(slot);
    }
    return ok;
}
static int32_t own_snap_lane_held(uint64_t number) {
    for (unsigned i = 0; i < OWN_SNAP_WAY; i++) {
        if (number && own_snap_way[i].number == number) {
            return own_snap_way_held(&own_snap_way[i]);
        }
    }
    return number && number <= own_snap_way_last ? 1 : -1; /* its place went to a later one: every PC had it */
}
/* Asked in every step: notes what every PC has by now. */
static int64_t own_snap_lane_on_way(void) {
    unsigned pieces = 0;
    int64_t bytes = 0;
    for (unsigned i = 0; i < OWN_SNAP_WAY; i++) {
        if (!own_snap_way_held(&own_snap_way[i])) {
            pieces++;
            bytes += (int64_t)own_snap_way[i].bytes;
        }
    }
    return blane_armed() && pieces < own_snap_way_most() ? bytes : -1;
}
static int64_t own_snap_lane_fills(void) {
    return (int64_t)blane_fills();
}
static void own_snap_lane_hurry(int32_t on) {
    blane_hurry(on);
}
/* `r` is a part of a piece: what stands in front of it. */
static int own_snap_part_of(const blane_record *r, own_snap_part *head) {
    if (!r->used || !r->whole || r->length <= sizeof(*head)) {
        return 0;
    }
    memcpy(head, r->bytes, sizeof(*head));
    return !memcmp(head->mark, own_snap_part_mark, sizeof(head->mark)) && head->parts <= OWN_SNAP_PARTS &&
           head->part < head->parts;
}
/* -2: a part of it is not here, and none will come. A piece is read once: its records go first when the lane needs room. */
static int64_t own_snap_lane_find(uint32_t slot, uint64_t number, unsigned char *out, size_t room) {
    blane_record *part[OWN_SNAP_PARTS] = {NULL};
    uint32_t parts = 0, here = 0;
    size_t size = 0;
    AcquireSRWLockExclusive(&blane.lock);
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        own_snap_part head;
        if (blane.records[i].piece == number && own_snap_part_of(&blane.records[i], &head) && head.slot == slot &&
            head.number == number) {
            part[head.part] = &blane.records[i];
            parts = head.parts;
        }
    }
    while (here < parts && part[here]) {
        size += part[here++]->length - sizeof(own_snap_part);
    }
    const int ok = parts && here == parts && size <= room;
    for (uint32_t i = 0; ok && i < parts; i++) {
        const size_t n = part[i]->length - sizeof(own_snap_part);
        memcpy(out, part[i]->bytes + sizeof(own_snap_part), n);
        out += n;
        part[i]->order = 0;
    }
    if (ok) {
        blane_read_piece(slot, number);
    }
    ReleaseSRWLockExclusive(&blane.lock);
    if (ok) {
        own_snap_way_is_from(slot);
    }
    return ok ? (int64_t)size : -2;
}
/* A session begins: no piece of one before it counts. */
static void own_snap_lane_begin(void) {
    AcquireSRWLockExclusive(&blane.lock);
    for (unsigned i = 0; i < BLANE_RECORDS; i++) {
        own_snap_part head;
        if (own_snap_part_of(&blane.records[i], &head)) {
            blane_free(&blane.records[i]);
        }
    }
    memset(blane.read_to, 0, sizeof(blane.read_to));
    ReleaseSRWLockExclusive(&blane.lock);
    memset(own_snap_way, 0, sizeof(own_snap_way));
    own_snap_way_last = 0;
    own_snap_way_from = 0;
}

/* The folder. */
static char own_snap_piece_place[MAX_PATH - 64]; /* op 20: the path every piece's name begins with */

static void own_snap_piece_path(uint32_t slot, uint64_t number, char *out, size_t size) {
    snprintf(out, size, "%s%u-%llu.bin", own_snap_piece_place, slot, (unsigned long long)number);
}
static int32_t own_snap_piece_send(uint32_t slot, uint64_t number, const unsigned char *bytes, size_t length) {
    char path[MAX_PATH];
    own_snap_piece_path(slot, number, path, sizeof(path));
    return own_snap_write(path, bytes, length);
}
static int64_t own_snap_piece_find(uint32_t slot, uint64_t number, unsigned char *out, size_t room) {
    char path[MAX_PATH];
    own_snap_piece_path(slot, number, path, sizeof(path));
    FILE *file = fopen(path, "rb");
    if (!file) {
        return -1;
    }
    const size_t size = fread(out, 1, room, file);
    fclose(file);
    return (int64_t)size;
}
static int32_t own_snap_piece_held(uint64_t number) {
    (void)number;
    return 1; /* a file is there for all at once */
}
static int64_t own_snap_piece_on_way(void) {
    return 0;
}
static int64_t own_snap_piece_fills(void) {
    return 0; /* a folder has no line */
}
static void own_snap_piece_hurry(int32_t on) {
    (void)on;
}

/* Op 20: pieces go to `place`, the beginning of a path every client reaches, or over the "lane". */
static int own_snap_pieces_at(const char *place) {
    static const own_snap_piece_doors folder = {own_snap_ship_under, own_snap_ship_state, own_snap_ship_set,
                                                own_snap_ship_mark,  own_snap_piece_send, own_snap_piece_find,
                                                own_snap_piece_held, own_snap_piece_on_way, own_snap_piece_fills,
                                                own_snap_aboard_who, own_snap_aboard_are, own_snap_ship_steers,
                                                own_snap_zone_into,  own_snap_ship_moors, own_snap_ship_tows,
                                                own_snap_agent_anew, own_snap_ship_ends, own_snap_ship_leaves_scene,
                                                own_snap_ship_powers, own_snap_piece_hurry,
                                                own_snap_guns_number, own_snap_guns_state, own_snap_guns_set,
                                                own_snap_rests, own_snap_aboard_anew, own_snap_ship_load_anew};
    static const own_snap_piece_doors lane = {own_snap_ship_under, own_snap_ship_state, own_snap_ship_set,
                                              own_snap_ship_mark,  own_snap_lane_send,  own_snap_lane_find,
                                              own_snap_lane_held,  own_snap_lane_on_way, own_snap_lane_fills,
                                              own_snap_aboard_who, own_snap_aboard_are, own_snap_ship_steers,
                                              own_snap_zone_into,  own_snap_ship_moors, own_snap_ship_tows,
                                              own_snap_agent_anew, own_snap_ship_ends, own_snap_ship_leaves_scene,
                                              own_snap_ship_powers, own_snap_lane_hurry,
                                              own_snap_guns_number, own_snap_guns_state, own_snap_guns_set,
                                              own_snap_rests, own_snap_aboard_anew, own_snap_ship_load_anew};
    if (!place[0] || strlen(place) >= sizeof(own_snap_piece_place)) {
        return 0;
    }
    const int by_lane = !strcmp(place, "lane");
    if (by_lane) {
        own_snap_lane_begin();
    } else {
        snprintf(own_snap_piece_place, sizeof(own_snap_piece_place), "%s", place);
    }
    x4sown_pieces_by(by_lane ? &lane : &folder);
    return 1;
}
#endif

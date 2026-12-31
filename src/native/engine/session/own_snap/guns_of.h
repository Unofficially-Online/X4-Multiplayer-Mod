#ifndef OWN_SNAP_GUNS_OF_H
#define OWN_SNAP_GUNS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- The guns of a station by themselves ----
 * What drives_of.h and aims_of.h tell of the guns of a ship and a sector, for a list of objects alone: a station, or
 * whatever else has guns and is no ship, and its guns. perf/sector_owner/forts.rs makes the list and says when and why.
 * Included by own_snap.h. */

/* The objects with these runtime IDs into `t`, those that have a name on every PC. 0: no memory, and `t` is freed. */
static int own_snap_guns_ids(join_tables *t, const uint64_t *runtimes, size_t count) {
    uint32_t room = 0;
    int ok = 1;
    memset(t, 0, sizeof(*t));
    for (size_t i = 0; ok && i < count; i++) {
        unsigned klass = 0;
        const uint64_t key = join_object(runtimes[i]) ? join_key(runtimes[i], &klass) : 0;
        if (key) {
            const join_id_rec r = {runtimes[i], key, 0, 0};
            ok = JOIN_PUSH(t->ids, t->nids, room, r);
        }
    }
    if (!ok) {
        join_tables_free(t);
    }
    return ok;
}

/* One number of the guns among these objects, of what they aim with and may shoot at and when each is updated next, never 0;
 * and two bits of it, and of those times, into `marks`, in the places own_snap_ships_sum has them. 0: it could not be read. */
static uint32_t own_snap_guns_number(const uint64_t *runtimes, size_t count, uint64_t *marks) {
    join_tables t;
    uint64_t next = 0;
    *marks = 0;
    if (!own_snap_guns_ids(&t, runtimes, count)) {
        return 0;
    }
    const uint64_t guns = own_snap_fold(own_snap_guns_sum(&t));
    for (uint32_t i = 0; i < t.nids; i++) {
        own_snap_drive_rec r;
        if (own_snap_drive_of(t.ids[i].portable, join_object(t.ids[i].runtime), &r) == OWN_SNAP_GUNS) {
            uint64_t due[2] = {r.key, 0};
            memcpy(&due[1], &r.start, 8);
            next += own_snap_bytes(due, sizeof(due), OWN_SNAP_DRIVES_SEED);
        }
    }
    join_tables_free(&t);
    next = own_snap_fold(next);
    *marks = (guns & 3u) << 2u * OWN_SNAP_PART_GUNS | (next & 3u) << 2u * (OWN_SNAP_PART_JOIN + OWN_SNAP_AT_turt);
    const uint64_t sum = own_snap_fold(guns ^ next);
    const uint32_t half = (uint32_t)(sum ^ sum >> 32);
    return half ? half : 1u;
}

/* The same as records, as they are after step `tick`, into `out`: the bytes, -1: no room. */
static int64_t own_snap_guns_state(const uint64_t *runtimes, size_t count, uint64_t tick, unsigned char *out,
                                   size_t room) {
    join_tables t;
    size_t size = 0;
    if (!own_snap_guns_ids(&t, runtimes, count)) {
        return -1;
    }
    const uint32_t aims = own_snap_aims_tell(&t, NULL, 0, NULL, 0);
    own_snap_drive_rec *const records = malloc(((size_t)t.nids * 2u + aims + 1u) * sizeof(*records));
    uint32_t n = records ? own_snap_drives_tell(&t, NULL, t.nids, OWN_SNAP_GUNS, records) : 0;
    n += records ? own_snap_drives_tell(&t, NULL, t.nids, OWN_SNAP_HEATS, records + n) : 0;
    n += records ? own_snap_aims_tell(&t, NULL, 0, records + n, aims) : 0;
    unsigned char *const all =
            n && n <= OWN_SNAP_DRIVES_MAX
                    ? own_snap_trailer_append(out, 0, records, sizeof(*records), n, tick, OWN_SNAP_DRIVES_MAGIC, &size)
                    : NULL;
    const int ok = all && size <= room;
    if (ok) {
        memcpy(out, all, size);
    }
    free(all);
    free(records);
    join_tables_free(&t);
    return ok ? (int64_t)size : -1;
}

/* What such records say is so here: how many of the guns are not here, -1: they are none. */
static int64_t own_snap_guns_set(const unsigned char *bytes, size_t length) {
    size_t left = length;
    const int fits = length && own_snap_drives_from(bytes, &left) && !left;
    return fits ? (int64_t)own_snap_dr.absent : -1;
}
#endif
#endif

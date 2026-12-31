#ifdef X4_RUST_BRIDGE
/* ---- A few things in front of their sector's turn (perf/sector_owner/quick.rs) ----
 * In a place that has an owner and a player in it the others are a turn behind, and what they do there by one record, a click
 * or a script, finds things as they were. So the owner tells the few things it is about by themselves, as they are after this
 * step, in a piece of the same kind as a turn, and the others take that in as they take a turn. Its lists: the keys of all
 * that is told, sorted, with their count, then what own_snap_turn_put reads.
 * NOT HERE: a ship's motion solver (100 KB each), what is gone, and what only a turn that closes the sector tells (guns, the
 * last attacker, what keeps a ship from travelling, what it tows): the turn brings these. Nor a thing in a zone that no turn has
 * told yet: its place is told in that zone, and the others would have it as far off as that lies from the zone they have it in.
 * And nothing of how a ship flies that a player steers by hand (solvers_of.h): no turn brings that either.
 * WHAT THE TURNS MAKE OF IT. Its record may go by the parts of a turn that still wait. So nobody knows whether the others have
 * a thing as this piece told it or as the turn did, and the turn that is being read may have read it before. Where the two are
 * not the same the thing's sum is made one that nothing has, and the next turn tells it again. And a turn whose first
 * part has come before such a piece was read before it, too: what its later parts say of these things stays out, as far as this
 * told it (own_snap_is_newer), or a ship would have the place it had in one zone and be in another. */

/* Objects one such piece tells of at most, the nearest to what was named first: 13 microseconds each. */
#define OWN_SNAP_QUICK_OBJECTS 512u
/* Things it is asked for (quick.rs KEYS). */
#define OWN_SNAP_QUICK_KEYS 16u

/* The `n` things at `roots` and what is in them go to `t`, but for the ships that lie in their docks, which are told when they
 * are named. `*left`: something had no room. 0: a table refused, no memory. */
static int own_snap_quick_ids(join_tables *t, const unsigned char *const *roots, unsigned n, uint32_t *left) {
    own_snap_nodes level = {0}, next = {0};
    uint32_t room = 0;
    int ok = 1;
    for (unsigned i = 0; ok && i < n; i++) {
        ok = own_snap_nodes_push(&level, roots[i]);
    }
    while (ok && level.n) {
        next.n = 0;
        for (uint32_t i = 0; ok && i < level.n; i++) {
            uint64_t runtime = 0;
            const uint64_t key = join_read(level.p[i] + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8) && runtime
                                         ? world_identity_portable(runtime)
                                         : 0;
            if (key && t->nids == OWN_SNAP_QUICK_OBJECTS) {
                ++*left;
                next.n = 0;
                break;
            }
            if (key) {
                const join_id_rec r = {runtime, key, key & CREATED_BIT ? WORLD_KEY_CREATED : WORLD_KEY_SAVED, 0};
                ok = JOIN_PUSH(t->ids, t->nids, room, r);
            }
            ok = ok && own_snap_kids(level.p[i], &next);
        }
        level.n = 0;
        for (uint32_t i = 0; ok && i < next.n; i++) {
            if (!own_snap_is_ship(next.p[i])) {
                ok = own_snap_nodes_push(&level, next.p[i]);
            }
        }
    }
    free(level.p);
    free(next.p);
    if (ok && t->nids > 1) {
        qsort(t->ids, t->nids, sizeof(*t->ids), own_snap_id_cmp);
    }
    own_snap_ids_once(t); /* a thing and what it is in may both be named */
    return ok;
}

/* The others have of the objects of `now` (`count`, sorted) either what stands there or what `sums` (`n`, in any order) say. */
static void own_snap_quick_unsure(own_snap_ix *sums, uint32_t n, const own_snap_ix *now, uint32_t count) {
    for (uint32_t i = 0; i < n; i++) {
        const own_snap_ix *own = own_snap_sum_of(now, count, sums[i].key);
        if (own && own->hash != sums[i].hash) {
            sums[i].hash = lockstep_mix(sums[i].hash ^ lockstep_mix(own->hash));
        }
    }
}

/* What is told of the objects of `t` with the sums `now` goes to `piece`; own_snap_turn is free for it. 0: it failed. */
static int own_snap_quick_write(join_tables *t, const own_snap_ix *now, uint32_t count, join_buf *piece) {
    own_snap_diff d;
    join_buf package = {0};
    int ok = own_snap_compare(t, now, count, NULL, 0, 0, &d); /* the others have nothing: all is told */
    t->nsolver = 0;
    ok = ok && own_snap_cut_add(&own_snap_turn.changed, t, &d) && own_snap_turn_zones(t, d.w, d.nw) &&
         own_snap_turn_drives(t, d.w, d.nw, OWN_SNAP_DRIVES | OWN_SNAP_DRIFTS | OWN_SNAP_SHIPS) &&
         own_snap_turn_drives(t, d.w, d.nw, OWN_SNAP_GLIDES) &&
         own_snap_cut_build(&own_snap_turn.changed, &package);
    if (ok) {
        const own_snap_turn_lists l = {.package = &package,
                                       .zones = own_snap_turn.zones,
                                       .nzones = own_snap_turn.nzones,
                                       .drives = own_snap_turn.drives,
                                       .ndrives = own_snap_turn.ndrives};
        own_snap_add(piece, &d.nw, 4);
        own_snap_add(piece, d.w, (size_t)d.nw * sizeof(*d.w));
        ok = own_snap_turn_write(&l, piece);
    }
    free(package.data);
    free(d.w);
    return ok;
}

/* The zone `object` is in is one the others do not have. */
static int own_snap_quick_is_untold(uint64_t sector, const unsigned char *object) {
    const own_snap_told *const told = own_snap_told_at(sector);
    unsigned char *zone = NULL;
    uint64_t runtime = 0;
    if (!join_read(object + OWN_SNAP_PARENT_OFFSET, &zone, 8) || !own_snap_zone_class(zone, X4_ZONE_CLASS_ZONE)) {
        return 0; /* in a dock, or a part of something */
    }
    const uint64_t key =
            join_read(zone + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8) && runtime ? world_identity_portable(runtime) : 0;
    return !told || !key || own_snap_is_untold(told, key);
}

/* The owner of `sector`: the piece of the things `keys` (`n`) of it as they are after step `tick` into `out`. Its bytes, -1:
 * it failed. `*left`: so many of them, or some of what is in them, are not in it. */
static int64_t own_snap_quick_read(uint64_t sector, const uint64_t *keys, size_t n, uint64_t tick, unsigned char *out,
                                   size_t room, uint32_t *left) {
    static __typeof__(own_snap_turn) other; /* the sector that is read for its turn */
    const unsigned char *const root = own_snap_anywhere(sector), *roots[OWN_SNAP_QUICK_KEYS];
    unsigned here = 0;
    join_tables t;
    join_buf piece = {0};
    uint32_t count = 0;
    uint64_t records = 0;
    memset(&t, 0, sizeof(t));
    *left = 0;
    for (size_t i = 0; i < n; i++) {
        const unsigned char *const object = here < OWN_SNAP_QUICK_KEYS ? own_snap_anywhere(keys[i]) : NULL;
        if (root && object && own_snap_within(object, (uintptr_t)root) && !own_snap_quick_is_untold(sector, object)) {
            roots[here++] = object;
        } else {
            ++*left;
        }
    }
    memcpy(&other, &own_snap_turn, sizeof(other));
    memset(&own_snap_turn, 0, sizeof(own_snap_turn));
    own_snap_turn.sector = sector;
    int ok = here && own_snap_quick_ids(&t, roots, here, left) && t.nids;
    if (ok) {
        own_snap_orders_first(&t, 0, sector);
        ok = own_snap_turn_state(&t, tick);
    }
    for (uint32_t i = 0; ok && i < t.nids; i++) {
        x4sown_told_read(sector, (size_t)join_object(t.ids[i].runtime));
    }
    own_snap_ix *now = ok ? own_snap_index_of(&t, &count, &records) : NULL;
    if (now) {
        own_snap_drives_sum(&t, now, count);
    }
    ok = now && own_snap_quick_write(&t, now, count, &piece) && piece.size <= room;
    own_snap_turn_end();
    memcpy(&own_snap_turn, &other, sizeof(other));
    memset(&other, 0, sizeof(other));
    if (ok) {
        memcpy(out, piece.data, piece.size);
        own_snap_told *told = own_snap_told_at(sector);
        if (told) {
            own_snap_quick_unsure(told->sums, told->count, now, count);
        }
        if (own_snap_turn.sector == sector) {
            own_snap_quick_unsure(own_snap_turn.sums, own_snap_turn.count, now, count);
        }
    }
    const int64_t size = ok ? (int64_t)piece.size : -1;
    free(piece.data);
    free(now);
    join_tables_free(&t);
    return size;
}

/* The objects of a piece in the middle of the turn that `slot` tells in parts: its later parts leave them as they are now. */
static void own_snap_quick_note(uint32_t slot, const unsigned char *keys, uint32_t n) {
    own_snap_newer_list *const own = &own_snap_newer[slot < 9u ? slot : 0];
    if (!own->is_open || !n) {
        return;
    }
    uint64_t *grown = realloc(own->keys, ((size_t)own->n + n) * sizeof(*grown));
    if (!grown) {
        return; /* these are set back to what the turn says, and the next one tells them again */
    }
    memcpy(grown + own->n, keys, (size_t)n * sizeof(*grown));
    own->keys = grown;
    own->n += n;
    qsort(grown, own->n, sizeof(*grown), own_snap_u64_order);
}
/* Every PC but the owner, which has the `slot`: take the piece in. How many of its objects are not here or otherwise, -1: it
 * is none. What the log says of the turns is as before. */
static int64_t own_snap_quick_put(uint64_t sector, const unsigned char *bytes, size_t length, uint32_t slot) {
    static own_snap_turn_had had;
    static char not_taken[sizeof(own_snap_not_taken)];
    const unsigned char *at = bytes, *keys = NULL;
    size_t left = length;
    uint32_t n = 0;
    if (!own_snap_next_count(&at, &left, OWN_SNAP_QUICK_OBJECTS, &n) ||
        !(keys = own_snap_next(&at, &left, (size_t)n * sizeof(uint64_t)))) {
        return -1;
    }
    had = own_snap_turn_in;
    memcpy(not_taken, own_snap_not_taken, sizeof(not_taken));
    memset(&own_snap_turn_in, 0, sizeof(own_snap_turn_in));
    own_snap_not_taken[0] = 0;
    const int64_t apart = own_snap_turn_put(sector, at, left, 0);
    if (apart >= 0) {
        own_snap_quick_note(slot, keys, n);
    }
    if (apart > 0) { /* for the log alone: which kind, and who */
        const uint32_t absent = own_snap_named_nlacks + own_snap_named_over;
        const uint32_t astray = own_snap_turn_in.astray, undriven = own_snap_dr.lost;
        const int64_t rest = apart - absent - astray - undriven;
        x4sown_quick_apart(own_snap_named_lacks, own_snap_named_nlacks, own_snap_named_over, astray, undriven,
                           rest > 0 ? (uint32_t)rest : 0u);
        x4sown_quick_rest((const unsigned char *)own_snap_not_taken, strlen(own_snap_not_taken));
    }
    own_snap_turn_in = had;
    memcpy(own_snap_not_taken, not_taken, sizeof(own_snap_not_taken));
    return apart;
}

/* At the session's arm (op 20). */
static void own_snap_quick_by(void) {
    static const own_snap_quick_doors doors = {own_snap_quick_read, own_snap_quick_put};
    for (unsigned i = 0; i < sizeof(own_snap_newer) / sizeof(own_snap_newer[0]); i++) {
        free(own_snap_newer[i].keys);
    }
    memset(own_snap_newer, 0, sizeof(own_snap_newer));
    own_snap_newer_now = NULL;
    x4sown_quick_by(&doors);
}
#endif

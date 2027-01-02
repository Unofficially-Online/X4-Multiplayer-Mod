#ifndef OWN_SNAP_ZONE_OF_H
#define OWN_SNAP_ZONE_OF_H
/* ---- Which zone an object of an owned sector sits in, or which dock ----
 * A place is told in the frame of the object's zone, and X4 changes a ship's zone in the sector's own step, which only the
 * owner works out. So the zone belongs to an object's sum, and with every object that is told goes the key of its zone. The
 * others move it there before its place is written: else the same numbers in another zone put a ship 136 km away. A zone that
 * is empty then goes by X4's own check, once a minute. A docked ship sits in its dock instead: that is told in the same way,
 * and first all ships let go that are told elsewhere, then the others dock (docks_of.h), in the order the owner told them,
 * which is every PC's. In a carry the list rides behind the zones to make; in a turn it is the piece's last part
 * (own_snap/turn.h). A pod that sticks to a hull is told in that ship or station (hulls_of.h).
 * Included by own_snap.h. */
typedef struct {
    uint64_t key, zone; /* the object; its zone, or a ship's dock */
} own_snap_zone_rec;
#define OWN_SNAP_ZONES_MAGIC 0x3130454e4f5a534full /* "OSZONE01" */
#define OWN_SNAP_ZONES_MAX 65536u
#define OWN_SNAP_ZONES_SEED (OWN_SNAP_SECTIONS + 1u) /* the sections' sums have 1 .. OWN_SNAP_SECTIONS */

/* On from the arm of a session whose sectors have owners (op 20). */
static int own_snap_zones_on;
/* Of the last list taken in: objects told, in their zone already, moved; not here, their zone not here, inside another
 * object here, in another sector here, a player's ship, not moved for another reason. */
static struct {
    uint32_t told, in, moved, absent, no_zone, docked, elsewhere, own, unmoved;
    uint32_t highway; /* of those moved: out of a highway or into one, which X4 has as a kind of zone */
    uint32_t out, dock, room; /* let go of their docks; put into one; let go because another ship docks there, */
    uint32_t hull; /* put onto a hull */
    uint64_t room_dock, room_ship; /* the last of these: the dock, and the ship, 0: only this PC has it */
    uint64_t elsewhere_key; /* the first one that is in another sector here */
    uint32_t beyond; /* told in another sector than the one the list is of: left where they are */
    uint64_t beyond_key; /* the first of these */
} own_snap_zn;
/* The first ones moved, for the log: object:from>to, by their keys. */
static char own_snap_zn_where[160];
/* Since the start: objects told whose zone or dock here has no key, so that nobody is told it. */
static uint64_t own_snap_zn_nameless;
/* X4's classes and X4's re-parent, as the test replaces them. */
static int (*own_snap_zone_class)(const unsigned char *, unsigned) = own_snap_is_class;
static int (*own_snap_zone_move)(unsigned char *, unsigned char *) = own_snap_move_into;

/* `object` is a ship and `up`, where it sits, is a dock. */
static int own_snap_is_docked(const unsigned char *object, const unsigned char *up) {
    return own_snap_zone_class(up, OWN_SNAP_DOCK_CLASS) && own_snap_zone_class(object, OWN_SNAP_SHIP_CLASS);
}

/* `object` is one of the smallest ships, and `up`, where it sits, a ship or a station: no dock is one. */
static int own_snap_is_on_hull(const unsigned char *object, const unsigned char *up) {
    return own_snap_zone_class(up, OWN_SNAP_SHIP_CLASS) && own_snap_zone_class(object, X4_CLASS_ID_SHIP_XS);
}

/* The key of the zone `object` sits in directly, or by a highway's scene (scene_of.h), or of the dock it lies in, or of the
 * hull it sticks to; 0: in none, or (`*nameless` 1) in one without a key. */
static uint64_t own_snap_zone_of(const unsigned char *object, int *nameless) {
    unsigned char *up = NULL;
    uint64_t runtime = 0;
    const int is_read = object && join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8);
    (void)own_snap_scene_out_of(&up);
    const int in = is_read &&
                   (own_snap_zone_class(up, X4_ZONE_CLASS_ZONE) || own_snap_is_docked(object, up) ||
                    own_snap_is_on_hull(object, up)) &&
                   join_read(up + 8, &runtime, 8);
    const uint64_t key = in ? world_identity_portable(runtime) : 0;
    *nameless = in && !key;
    return key;
}

/* The zone of every object of `t` into its sum in `e` (`n`, sorted by key). An object without a sum gets none. */
static void own_snap_zones_sum(const join_tables *t, own_snap_ix *e, uint32_t n) {
    for (uint32_t i = 0; own_snap_zones_on && n && i < t->nids; i++) {
        const own_snap_ix wanted = {t->ids[i].portable, 0, 0};
        own_snap_ix *own = bsearch(&wanted, e, n, sizeof(*e), own_snap_ix_cmp);
        int nameless = 0;
        const uint64_t zone = own ? own_snap_zone_of(join_object(t->ids[i].runtime), &nameless) : 0;
        if (zone) {
            own->hash += own_snap_bytes(&zone, sizeof(zone), OWN_SNAP_ZONES_SEED);
        }
    }
}

/* The zones of the objects of `t` whose keys are among `w` (`nw`, sorted) into `out`, which has room for `nw`; how many. */
static uint32_t own_snap_zones_tell(const join_tables *t, const uint64_t *w, uint32_t nw, own_snap_zone_rec *out) {
    uint32_t n = 0;
    for (uint32_t i = 0; own_snap_zones_on && i < t->nids && n < nw; i++) {
        const uint64_t key = t->ids[i].portable;
        int nameless = 0;
        const uint64_t zone =
                own_snap_has(w, nw, key) ? own_snap_zone_of(join_object(t->ids[i].runtime), &nameless) : 0;
        own_snap_zn_nameless += (uint64_t)nameless;
        if (zone) {
            out[n++] = (own_snap_zone_rec){key, zone};
        }
    }
    return n;
}

/* An object that was told, and where it was told to sit; NULL: this PC has it not. */
typedef struct {
    unsigned char *object, *place;
    int beyond; /* that place lies in another sector than the one the list is of */
} own_snap_zone_who;

static own_snap_zone_who own_snap_zone_find(const own_snap_zone_rec *r) {
    const uint64_t keys[2] = {r->key, r->zone};
    uint64_t rt[2];
    own_snap_runtimes(keys, 2, rt);
    return (own_snap_zone_who){rt[0] ? join_object(rt[0]) : NULL, rt[1] ? join_object(rt[1]) : NULL, 0};
}

/* `ship` may go into `place` or come from there: both are in one sector, and no player is in it. */
static int own_snap_dock_may(const unsigned char *ship, const unsigned char *place) {
    if (own_snap_sector_walk(ship) != own_snap_sector_walk(place)) {
        own_snap_zn.elsewhere++;
        return 0;
    }
    const int own = own_snap_has_player(ship);
    own_snap_zn.own += (uint32_t)own;
    return !own;
}

/* A ship in a dock here that was told elsewhere lets go, before any other docks. */
static void own_snap_zone_leave(const own_snap_zone_rec *r, const own_snap_zone_who *w) {
    unsigned char *up = NULL;
    if (w->object && w->place && join_read(w->object + OWN_SNAP_PARENT_OFFSET, &up, 8) && up != w->place &&
        own_snap_is_docked(w->object, up) && own_snap_sector_walk(up) == own_snap_sector_walk(w->place) &&
        !own_snap_has_player(w->object)) {
        own_snap_zn.out += (uint32_t)own_snap_dock_lets(up, w->object, r->key);
    }
}

/* `ship` is not whole: a yard builds it, or it is a wreck. */
static int own_snap_is_unfinished(const unsigned char *ship) {
    uint32_t mode = 0;
    return !join_read(ship + X4_OFF_COMPONENT_CREATION_MODE, &mode, 4) || mode;
}

/* A ship into the dock it was told in. Whoever nobody told of and has that dock here lets go of it, but not a ship that is
 * being built: a record made it there since the owner told this, and the next turn says who is where. */
static void own_snap_dock_ship_in(const own_snap_zone_rec *r, const own_snap_zone_who *w) {
    unsigned char *other = NULL;
    if (!own_snap_dock_may(w->object, w->place)) {
        return;
    }
    if (own_snap_within(w->place, (uintptr_t)w->object)) { /* a dock of its own */
        own_snap_zn.unmoved++;
        return;
    }
    other = own_snap_dock_other(w->place, w->object);
    if (other) {
        uint64_t runtime = 0;
        if (own_snap_has_player(other)) {
            own_snap_zn.own++;
            return;
        }
        if (own_snap_is_unfinished(other)) {
            own_snap_zn.unmoved++;
            return;
        }
        own_snap_zn.room_dock = r->zone;
        own_snap_zn.room_ship = join_read(other + 8, &runtime, 8) ? world_identity_portable(runtime) : 0;
        own_snap_zn.room += (uint32_t)own_snap_dock_lets(w->place, other, r->zone);
    }
    if (own_snap_scene_leaves(w->object, OWN_SNAP_SCENE_MOVED) && own_snap_dock_enter(w->place, w->object, r->key)) {
        own_snap_zn.dock++;
    } else {
        own_snap_zn.unmoved++;
    }
}

/* A pod onto the hull it was told on: out of the zone it hangs in here. */
static void own_snap_hull_pod_on(const own_snap_zone_rec *r, const own_snap_zone_who *w,
                                 const unsigned char *up) {
    const int may = own_snap_dock_may(w->object, w->place);
    const int is_on = may && own_snap_zone_class(up, X4_ZONE_CLASS_ZONE) &&
                      !own_snap_within(w->place, (uintptr_t)w->object) && !own_snap_is_unfinished(w->object) &&
                      own_snap_scene_leaves(w->object, OWN_SNAP_SCENE_MOVED) &&
                      own_snap_hull_enter(w->place, w->object, r->key);
    own_snap_zn.hull += (uint32_t)is_on;
    own_snap_zn.unmoved += (uint32_t)(may && !is_on);
    own_snap_hull_did(is_on);
}

/* The object of `r` goes from the zone `from` into its own. */
static void own_snap_zone_name(const own_snap_zone_rec *r, const unsigned char *from) {
    const size_t used = strlen(own_snap_zn_where);
    uint64_t runtime = 0;
    if (used + 54u <= sizeof(own_snap_zn_where)) { /* what stands between them, three keys, the end */
        (void)join_read(from + 8, &runtime, 8);
        snprintf(own_snap_zn_where + used, sizeof(own_snap_zn_where) - used, "%s%llx:%llx>%llx", used ? "/" : "",
                 (unsigned long long)r->key, (unsigned long long)world_identity_portable(runtime),
                 (unsigned long long)r->zone);
    }
}
/* One object into the zone or the dock it was told in, or onto its hull. */
/* The keys of those that hang in a zone here, or lie in a dock and are not whole, and were told in another place, by any list
 * since the last state was taken in: how such a one moves is told in the frame of that place (glides_of.h). More than fit:
 * anybody may be one. */
#define OWN_SNAP_ASTRAY 64u
static uint64_t own_snap_astray[OWN_SNAP_ASTRAY];
static uint32_t own_snap_astrays;
static void own_snap_astray_note(const own_snap_zone_rec *r, const own_snap_zone_who *w) {
    const unsigned char *up = NULL;
    if (w->object && join_read(w->object + OWN_SNAP_PARENT_OFFSET, &up, 8) && up && up != w->place &&
        (own_snap_zone_class(up, X4_ZONE_CLASS_ZONE) ||
         (own_snap_is_docked(w->object, up) && own_snap_is_unfinished(w->object)))) {
        if (own_snap_astrays < OWN_SNAP_ASTRAY) {
            own_snap_astray[own_snap_astrays] = r->key;
        }
        own_snap_astrays++;
    }
}

static void own_snap_zone_put(const own_snap_zone_rec *r, const own_snap_zone_who *w, uintptr_t mine) {
    unsigned char *const object = w->object, *const zone = w->place;
    unsigned char *up = NULL, *from = NULL, *to = NULL;
    const int is_here = object && join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8);
    (void)own_snap_scene_out_of(&up);
    if (!is_here) {
        own_snap_zn.absent++;
    } else if (zone && up == zone) {
        own_snap_zn.in++;
    } else if (own_snap_is_docked(object, zone)) {
        own_snap_dock_ship_in(r, w);
    } else if (own_snap_is_on_hull(object, zone)) {
        own_snap_hull_pod_on(r, w, up);
    } else if (!own_snap_zone_class(zone, X4_ZONE_CLASS_ZONE)) {
        own_snap_zn.no_zone++;
    } else if (!own_snap_zone_class(up, X4_ZONE_CLASS_ZONE)) {
        own_snap_zn.docked++;
    } else if (!join_read(up + OWN_SNAP_PARENT_OFFSET, &from, 8) ||
               !join_read(zone + OWN_SNAP_PARENT_OFFSET, &to, 8) || !to || from != to) {
        own_snap_zn.elsewhere++;
    } else if (mine && own_snap_within(object, mine)) {
        own_snap_zn.own++;
    } else if (own_snap_scene_leaves(object, OWN_SNAP_SCENE_MOVED) && own_snap_zone_move(zone, object)) {
        own_snap_zn.moved++;
        own_snap_zone_name(r, up);
        own_snap_zn.highway += own_snap_zone_class(zone, X4_CLASS_ID_HIGHWAY) ||
                               own_snap_zone_class(up, X4_CLASS_ID_HIGHWAY);
    } else {
        own_snap_zn.unmoved++;
    }
}

/* The object of `r` was told in a place of another sector than `sector`, which the list is of (0: any). */
static int own_snap_zone_is_beyond(const own_snap_zone_rec *r, const own_snap_zone_who *w, uint64_t sector) {
    if (!sector || !w->place || own_snap_sector_walk(w->place) == sector) {
        return 0;
    }
    if (!own_snap_zn.beyond++) {
        own_snap_zn.beyond_key = r->key;
    }
    return 1;
}

/* The `n` records at `bytes` (at any address) taken in, before the places of these objects are written.
 * `root`: they are of the turn of this sector; NULL: of a carry, or of one object.
 * WHO LEFT THE SECTOR WHILE ITS TURN WAS MADE is told in the zone he crossed into: a turn lists its objects
 * over some steps, and reads the zone of each behind that, as it is then. His crossing says where he is, to
 * every PC in one step, and the turn comes behind it. MEASURED (tbr-stand-0540-c, kit 0540): ship a300a
 * crossed from a2373 into 98fcb, which all PCs work out, in 1,872; X4 moved it from zone 9900b on into 9d0fc
 * in 1,879, on both PCs; in 1,891 the turn of a2373 moved it back into 9900b, on the PC that does not own
 * a2373, until 1,903. In 1,948 it was the one ship of 339 that was otherwise, 43 m further along its way.
 * So a turn moves nobody into a place that is not in its own sector. */
static void own_snap_zones_put_of(const unsigned char *bytes, uint32_t n, const unsigned char *root) {
    const uintptr_t mine =
            own_snap_guard_on ? own_snap_ship_of((const unsigned char *)x4_component_pointer(view_points[0])) : 0;
    const uint64_t sector = root ? own_snap_sector_walk(root) : 0;
    own_snap_zone_who *who = n ? malloc((size_t)n * sizeof(*who)) : NULL;
    memset(&own_snap_zn, 0, sizeof(own_snap_zn));
    own_snap_zn_where[0] = 0;
    own_snap_zn.told = n;
    if (!who) {
        own_snap_zn.unmoved = n;
        return;
    }
    for (int docks = 0; docks < 2; docks++) {
        for (uint32_t i = 0; i < n; i++) {
            own_snap_zone_rec r;
            memcpy(&r, bytes + (size_t)i * sizeof(r), sizeof(r));
            if (docks && who[i].beyond) {
                own_snap_astray_note(&r, &who[i]);
                continue;
            }
            if (docks) {
                own_snap_zone_put(&r, &who[i], mine);
                own_snap_astray_note(&r, &who[i]);
                if (own_snap_zn.elsewhere && !own_snap_zn.elsewhere_key) {
                    own_snap_zn.elsewhere_key = r.key;
                }
            } else {
                who[i] = own_snap_zone_find(&r);
                who[i].beyond = own_snap_zone_is_beyond(&r, &who[i], sector);
                if (!who[i].beyond) {
                    own_snap_zone_leave(&r, &who[i]);
                }
            }
        }
    }
    free(who);
}
static void own_snap_zones_put(const void *bytes, uint32_t n) {
    own_snap_zones_put_of(bytes, n, NULL);
}
#ifdef X4_RUST_BRIDGE
/* The object `key` into the zone or the dock `place`, between two lists: what the rows say of the last one stays. 1: it was
 * elsewhere here, 0: it is there, -1: it can not go there. */
static int32_t own_snap_zone_into(uint64_t key, uint64_t place) {
    const own_snap_zone_rec r = {key, place};
    unsigned char row[sizeof(own_snap_zn)];
    char where[sizeof(own_snap_zn_where)];
    memcpy(row, &own_snap_zn, sizeof(row));
    memcpy(where, own_snap_zn_where, sizeof(where));
    own_snap_zones_put(&r, 1);
    const int32_t did = own_snap_zn.in ? 0 : own_snap_zn.moved || own_snap_zn.dock || own_snap_zn.hull ? 1 : -1;
    memcpy(&own_snap_zn, row, sizeof(row));
    memcpy(own_snap_zn_where, where, sizeof(where));
    return did;
}
/* The ship `key`, which a player is in and which its owner told has landed or started (sector_owner/moors.rs): out of the dock
 * it lies in here, and into the dock or the zone `place`. No turn and no piece does that to a player's ship, for they may be
 * older than what its own PC knows. As above; -1 also where a dock is another player's, or something is built there. */
static int32_t own_snap_ship_moors(uint64_t key, uint64_t place) {
    const own_snap_zone_rec r = {key, place};
    const own_snap_zone_who w = own_snap_zone_find(&r);
    unsigned char *up = NULL, *other = NULL;
    if (!w.object || !w.place || !join_read(w.object + OWN_SNAP_PARENT_OFFSET, &up, 8) ||
        own_snap_is_unfinished(w.object) || own_snap_within(w.place, (uintptr_t)w.object) ||
        own_snap_sector_walk(w.object) != own_snap_sector_walk(w.place)) {
        return -1;
    }
    if (up == w.place) {
        return 0;
    }
    const int docks = own_snap_is_docked(w.object, w.place);
    if (docks) {
        other = own_snap_dock_other(w.place, w.object);
        if (other && (own_snap_has_player(other) || own_snap_is_unfinished(other))) {
            return -1;
        }
    }
    if (own_snap_is_docked(w.object, up) && !own_snap_dock_lets(up, w.object, key)) {
        return -1;
    }
    if (docks) {
        if (other) {
            (void)own_snap_dock_lets(w.place, other, place);
        }
        return own_snap_dock_enter(w.place, w.object, key) ? 1 : -1;
    }
    return own_snap_sits_in(w.object, w.place) ||
                           (own_snap_zone_class(w.place, X4_ZONE_CLASS_ZONE) &&
                            own_snap_zone_move(w.place, w.object))
                   ? 1
                   : -1;
}
#endif
/* The list behind the package of a carry, kept until own_snap_zones_take: 1 found (`*size` cut before it), 0 none, -1 one
 * that does not fit. */
static struct {
    void *records;
    uint32_t n;
} own_snap_zn_list;
static int own_snap_zones_strip(const unsigned char *data, size_t *size, uint64_t tick) {
    free(own_snap_zn_list.records);
    own_snap_zn_list.n = 0;
    own_snap_zn_list.records = malloc(*size ? *size : 1u);
    return own_snap_zn_list.records
                   ? own_snap_trailer_strip(data, size, tick, OWN_SNAP_ZONES_MAGIC, sizeof(own_snap_zone_rec),
                                            OWN_SNAP_ZONES_MAX, own_snap_zn_list.records, &own_snap_zn_list.n)
                   : -1;
}
static void own_snap_zones_take(void) {
    own_snap_zones_put(own_snap_zn_list.records, own_snap_zn_list.n);
    free(own_snap_zn_list.records);
    own_snap_zn_list.records = NULL;
    own_snap_zn_list.n = 0;
}
/* The package `data` (`size` bytes) with the zones of the objects `w` behind it: malloc'd (*out bytes). NULL: no zone
 * to tell, or (*ok 0) no memory. */
static unsigned char *own_snap_zones_append(const unsigned char *data, size_t size, const join_tables *t,
                                            const uint64_t *w, uint32_t nw, uint64_t tick, size_t *out, int *ok) {
    if (!own_snap_zones_on || !nw) {
        return NULL;
    }
    own_snap_zone_rec *records = malloc((size_t)nw * sizeof(*records));
    const uint32_t n = records ? own_snap_zones_tell(t, w, nw, records) : 0;
    unsigned char *with = n && n <= OWN_SNAP_ZONES_MAX
                                  ? own_snap_trailer_append(data, size, records, sizeof(*records), n, tick,
                                                            OWN_SNAP_ZONES_MAGIC, out)
                                  : NULL;
    *ok = records && (with || !n);
    free(records);
    return with;
}
#ifdef X4_RUST_BRIDGE
static unsigned char *own_snap_anywhere(uint64_t key); /* turn.h */
/* What X4 has told the autopilots of the objects of `t` and not carried out yet is carried out now, and is gone from its list
 * (perf/sector_owner/carried.rs): before their state is read, which is that of the objects `t->ids`, or (`told`) before the
 * records of `t` are written. A ship that was just hung into its zone has two such orders, and the second one would lay the
 * place it had here over the one it is told. For objects of an owned sector, or where every PC does it in the same step: X4
 * would do it late in the next one, and until then such a ship answers where it is from another place. `sector`: the list is
 * older than this step, so only for those that are still in the sector with this key; 0: for all of them. */
static void own_snap_orders_first(const join_tables *t, int told, uint64_t sector) {
    unsigned char *manager = NULL, *end = NULL, *node = NULL;
    const size_t n = told ? (size_t)t->nnav + t->nagent : t->nids;
    if (!n || !join_read(X4P(JOIN_PORD_MANAGER), &manager, 8) || !manager ||
        !join_read(manager + JOIN_PORD_LIST, &end, 8) || !end || !join_read(end, &node, 8) || node == end) {
        return; /* nothing waits */
    }
    const uintptr_t within = sector ? (uintptr_t)own_snap_anywhere(sector) : 0;
    if (sector && !within) {
        return; /* it is gone, and nothing is in it */
    }
    uint64_t *runtimes = malloc(n * sizeof(*runtimes)); /* without memory: they wait on */
    for (size_t i = 0; runtimes && i < n; i++) {
        runtimes[i] = !told          ? t->ids[i].runtime
                      : i < t->nnav ? own_snap_runtime(t->nav[i].portable)
                                    : own_snap_runtime(t->agent[i - t->nnav].portable);
    }
    if (runtimes) {
        x4sown_orders_first(runtimes, n, told, within);
    }
    free(runtimes);
}
#endif
/* How many of the last list are in another place here than where they were told. */
static uint32_t own_snap_zones_apart(void) {
    return own_snap_zn.no_zone + own_snap_zn.docked + own_snap_zn.unmoved;
}
static void own_snap_zones_row(char *text, size_t size) {
    const size_t used = strlen(text);
    snprintf(text + used, size - used,
             " zn_told=%u zn_in=%u zn_moved=%u zn_absent=%u zn_no_zone=%u zn_docked=%u zn_elsewhere=%u zn_own=%u"
             " zn_unmoved=%u zn_apart=%u zn_highway=%u zn_out=%u zn_dock=%u zn_room=%u zn_room_dock=%llx"
             " zn_room_ship=%llx zn_hull=%u",
             own_snap_zn.told, own_snap_zn.in, own_snap_zn.moved, own_snap_zn.absent, own_snap_zn.no_zone,
             own_snap_zn.docked, own_snap_zn.elsewhere, own_snap_zn.own, own_snap_zn.unmoved,
             own_snap_zones_apart(), own_snap_zn.highway, own_snap_zn.out, own_snap_zn.dock, own_snap_zn.room,
             (unsigned long long)own_snap_zn.room_dock, (unsigned long long)own_snap_zn.room_ship, own_snap_zn.hull);
}
#endif

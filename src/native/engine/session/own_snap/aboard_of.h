#ifndef OWN_SNAP_ABOARD_OF_H
#define OWN_SNAP_ABOARD_OF_H
/* ---- Who is aboard a ship that crosses the border of an owned sector ----
 * A miner's drone flies out, or lands, by its owner's work alone; the others hear of it at the sector's next turn. A
 * ship that crosses before that took those along that were aboard on each PC: the drone that was out at its owner went
 * along on the others, and the one that had landed stayed behind (MEASURED: a game stopped, for the owner had told no
 * orders of one that was aboard elsewhere).
 * So the ships aboard go with the ship's state, each with its dock. In the step of the crossing, while all is in the old
 * sector still, every PC puts them there (zone_of.h), and whoever is aboard and was not told lets go of its dock and
 * stays in the old sector: its next turn says where it is. The owner does the same, for what flew out or landed since it
 * wrote the state is as if it had not. It is done before the pilots' orders are made anew. The books of all these docks
 * are closed in the same step on every PC (sector_owner/books.rs, `leaves`), so nothing X4 raises here is left.
 * What the ship tows crosses with it (tows_of.h), and X4 works out its new place from the zone it is in. So that is told in the
 * same list, and every PC puts it there first.
 * Not covered: one aboard that is not here at all is counted, and so is one X4 does not let go; one with a player in it
 * stays as it is.
 * The ship itself is the first of the list, with the zone it hangs in at its owner, and every PC puts it there before all
 * else. It may lie in a dock elsewhere still, for only a turn tells that a ship has left one: it lets go of it, and gets a
 * controller that steers before its state goes in (steers_of.h). MEASURED at two crossings of 0468: lay= says whether it lay
 * in one, and sits= what a ship was in that did not steer right behind that. Or it hangs in another zone: hung= says so. A
 * quarter of the crossings do not say where the ship comes out, and then X4 turns the place its controller keeps, which is
 * the told one (speed_of.h), from the zone the ship hangs in to the new one. From another zone it came out elsewhere until
 * the next step's pathing, and its new pilot looked around from there (READING; MEASURED in five games: at 282 of 5,950
 * crossings one PC alone had the ship in another zone and no place was given; in three of them that were looked at the
 * distances the pilot asked for were others). What X4 orders its autopilot at such a move is done before the state goes in
 * (steers_of.h).
 * X4 goes through the ships in a dock in the order they came into it, and asks for the first of them. Who was put there in the
 * step of the crossing came last, on this PC alone (MEASURED in two games that stopped: twelve ships aboard one that crossed,
 * and five aboard another, stood in another order on each PC from then on). So in that step every PC, the owner too, puts the
 * ships of each of its docks into one order, that of their keys.
 * A ship that is told once more where it stays (sector_owner/again.rs) may lie in a dock at its owner. Then the dock is
 * named, and the ship stays in it.
 * BETWEEN TWO SECTORS OF ONE OWNER a ship goes without its state, and who is aboard is told alone (sector_owner/aboard.rs,
 * `write`).
 * Included by own_snap.h, after zone_of.h. */
#define OWN_SNAP_ABOARD_MAGIC 0x313044524241534full /* "OSABRD01" */
#define OWN_SNAP_ABOARD_OBJECTS 16384u /* in one ship, at most, as in sector_owner/pieces.rs */

/* Of the last crossing: ships told aboard; let go, for nobody told them; put into their docks; not here; not where they
 * were told, or aboard still. The key of the last one that was not as told. The ship that crosses itself: 1 it lay in a dock
 * and let go of it, 2 it lies there still; the class (its X4 address) of what it is in when it does not fly; and 1 it was
 * in another place than its owner told and is there now, -1 it could not go there.
 * And the first ship nobody told of that lies in its dock still, with that dock: `why` 1 a player is in it, 2 it is not
 * whole, 3 X4 did not let it go; its `state` (being built, or a wreck) and its `life` (its end has come). */
static struct {
    uint32_t told, out, in, absent, apart;
    struct {
        uint64_t key, dock;
        uint32_t why, state;
        unsigned char life;
    } stays;
    uint64_t last;
    uint32_t lay, sits;
    uint32_t lay_why; /* why it lies there still, as `why` above */
    /* of those not as told: their dock is not here; in another object; X4 did not put them there; in another sector; a player's */
    uint32_t how[5];
    int32_t hung;
    uint32_t turned; /* ships that had another place in their dock's list here than by their keys */
} own_snap_ab;
/* Since the start: those that had another place. */
static uint64_t own_snap_ab_turned;
/* Since the start: ships that crossed, or were told once more, and were in another place here; and those that stayed there. */
static uint64_t own_snap_hung, own_snap_hung_not;

static const unsigned char *own_snap_tow_along(const unsigned char *ship); /* tows_of.h */
/* The state of the ship `runtime` at `out` (`size` bytes of `room`) with the ship itself, all ships docked in it and what
 * it tows behind it, `t` its objects: its bytes, -1: no room. */
static int64_t own_snap_aboard_behind(const join_tables *t, uint64_t runtime, uint64_t tick, unsigned char *out,
                                      int64_t size, size_t room) {
    own_snap_zone_rec *records = size < 0 ? NULL : malloc(((size_t)t->nids + 1u) * sizeof(*records));
    const unsigned char *const ship = join_object(runtime), *const along = ship ? own_snap_tow_along(ship) : NULL;
    uint32_t n = 0;
    if (!records) {
        return -1;
    }
    int nameless = 0;
    records[n++] = (own_snap_zone_rec){world_identity_portable(runtime), own_snap_zone_of(ship, &nameless)};
    own_snap_zn_nameless += (uint64_t)nameless;
    for (uint32_t i = 0; i < t->nids; i++) {
        const unsigned char *const object = join_object(t->ids[i].runtime), *up = NULL;
        nameless = 0;
        const int is_docked = object && t->ids[i].runtime != runtime &&
                              join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) && own_snap_is_docked(object, up);
        const uint64_t place = is_docked || (object && object == along) ? own_snap_zone_of(object, &nameless) : 0;
        own_snap_zn_nameless += (uint64_t)nameless; /* the others are not told where it is */
        if (place) {
            records[n++] = (own_snap_zone_rec){t->ids[i].portable, place};
        }
    }
    size_t with = 0;
    unsigned char *all = own_snap_trailer_append(out, (size_t)size, records, sizeof(*records), n, tick,
                                                 OWN_SNAP_ABOARD_MAGIC, &with);
    const int ok = all && n <= OWN_SNAP_ZONES_MAX && with <= room;
    if (ok) {
        memcpy(out + size, all + size, with - (size_t)size);
    }
    free(all);
    free(records);
    return ok ? (int64_t)with : -1;
}

static int own_snap_is_told(const own_snap_zone_rec *r, uint32_t n, uint64_t key) {
    for (uint32_t i = 0; i < n; i++) {
        if (r[i].key == key) {
            return 1;
        }
    }
    return 0;
}

/* The runtime ID of the ship that crosses now, from the moment it has left its scene until its state is in; 0: none. */
static uint64_t own_snap_scene_crosses;
/* The ship that crosses, and what it tows, were hung where their owner told them: out of the scene X4 put them into then (scene_of.h). */
static void own_snap_scene_again(void) {
    unsigned char *const ship = own_snap_scene_crosses ? join_object(own_snap_scene_crosses) : NULL;
    if (ship) {
        (void)own_snap_scene_leaves((unsigned char *)own_snap_tow_along(ship), OWN_SNAP_SCENE_AGAIN);
        (void)own_snap_scene_leaves(ship, OWN_SNAP_SCENE_AGAIN);
    }
}
/* Why `ship` keeps `dock`, as `own_snap_ab.stays` has it; 0: it has let go. */
static uint32_t own_snap_ab_keeps(unsigned char *dock, unsigned char *ship, uint64_t key) {
    return own_snap_has_player(ship)              ? 1u
           : own_snap_is_unfinished(ship)         ? 2u
           : !own_snap_dock_lets(dock, ship, key) ? 3u
                                                  : 0u;
}
/* The `ship` of `r`, which crosses, is in no dock any longer but the one it was told in, and hangs in the zone it was told
 * in; 0: nobody told one that has a key. */
static void own_snap_aboard_flies(unsigned char *ship, const own_snap_zone_rec *r) {
    unsigned char *up = NULL;
    uintptr_t vtable = 0;
    if (!ship || !join_read(ship + OWN_SNAP_PARENT_OFFSET, &up, 8)) {
        return;
    }
    if (own_snap_is_docked(ship, up) && !(r->zone && up == own_snap_zone_find(r).place)) {
        own_snap_ab.lay_why = own_snap_ab_keeps(up, ship, r->key);
        own_snap_ab.lay = own_snap_ab.lay_why ? 2u : 1u;
    }
    if (r->zone && own_snap_ab.lay != 2u) {
        own_snap_ab.hung = own_snap_zone_into(r->key, r->zone);
        own_snap_hung += own_snap_ab.hung > 0;
        own_snap_hung_not += own_snap_ab.hung < 0;
        own_snap_scene_again();
    } else if (!r->zone) {
        const own_snap_zone_who who = {ship, NULL, 0}; /* where it is at its owner has no key */
        own_snap_astray_note(r, &who);
    }
    if (!join_nav_agent(ship) && join_read(ship + OWN_SNAP_PARENT_OFFSET, &up, 8) && up && join_read(up, &vtable, 8)) {
        own_snap_ab.sits = X4R(vtable);
    }
}

/* A component's words of what the picture has to take over anew, one per picture and its own, and "its children" in them: X4 sets
 * it in all three when somebody comes or goes. */
#define OWN_SNAP_KIDS_CHANGED 2u
static const uint32_t own_snap_kids_flags[3] = {0x11cu, 0x19cu, 0x1e4u};
typedef struct {
    uint64_t key;
    const unsigned char *ship;
    int is_here; /* in the bucket that is being looked at */
} own_snap_ab_kid;
static int own_snap_ab_by_key(const void *a, const void *b) {
    const own_snap_ab_kid *x = a, *y = b;
    return x->key < y->key ? -1 : x->key > y->key;
}
static own_snap_ab_kid *own_snap_ab_kid_of(own_snap_ab_kid *kids, uint32_t n, const unsigned char *ship) {
    for (uint32_t i = 0; ship && i < n; i++) {
        if (kids[i].ship == ship) {
            return &kids[i];
        }
    }
    return NULL;
}
/* Of the `n` children at `at` those among `kids` (`count`, by key) stand in the order of their keys, at the places they have
 * together; how many moved. A place X4 has emptied stays as it is. */
static uint32_t own_snap_ab_lay_out(unsigned char *at, uint32_t n, own_snap_ab_kid *kids, uint32_t count) {
    const unsigned char **have = malloc((size_t)n * sizeof(*have));
    uint32_t next = 0, moved = 0;
    if (!have || !join_read(at, have, (size_t)n * sizeof(*have))) {
        free(have);
        return 0;
    }
    for (uint32_t k = 0; k < count; k++) {
        kids[k].is_here = 0;
    }
    for (uint32_t i = 0; i < n; i++) {
        own_snap_ab_kid *const kid = own_snap_ab_kid_of(kids, count, have[i]);
        if (kid) {
            kid->is_here = 1;
        }
    }
    for (uint32_t i = 0; i < n; i++) {
        if (!own_snap_ab_kid_of(kids, count, have[i])) {
            continue;
        }
        while (next < count && !kids[next].is_here) {
            next++;
        }
        if (next < count && kids[next].ship != have[i]) {
            moved += (uint32_t)(join_poke((uintptr_t)(at + (size_t)i * 8u), &kids[next].ship, 8) != 0);
        }
        next++;
    }
    free(have);
    return moved;
}
/* The ships `kids` in `dock`, by key, in every bucket of its children (own_snap_kids). */
static uint32_t own_snap_ab_turn(unsigned char *dock, own_snap_ab_kid *kids, uint32_t count) {
    unsigned char *table = NULL, *begin = NULL, *end = NULL;
    uint32_t moved = 0;
    if (!join_read(dock + OWN_SNAP_KIDS_TABLE, &table, 8) || !table || !join_read(table + 8, &begin, 8) ||
        !join_read(table + 0x10, &end, 8) || !begin || end < begin || (size_t)(end - begin) % 0x20u ||
        (size_t)(end - begin) / 0x20u > OWN_SNAP_KIDS_BUCKETS) {
        return 0;
    }
    for (unsigned char *b = begin; b < end; b += 0x20) {
        unsigned char *at = NULL, *last = NULL;
        if (join_read(b, &at, 8) && join_read(b + 8, &last, 8) && at && last > at && !((size_t)(last - at) % 8u) &&
            (size_t)(last - at) / 8u <= OWN_SNAP_KIDS_PER_BUCKET) {
            moved += own_snap_ab_lay_out(at, (uint32_t)((size_t)(last - at) / 8u), kids, count);
        }
    }
    for (unsigned i = 0; moved && i < 3u; i++) {
        uint32_t flags = 0;
        if (join_read(dock + own_snap_kids_flags[i], &flags, 4)) {
            flags |= OWN_SNAP_KIDS_CHANGED;
            (void)join_poke((uintptr_t)(dock + own_snap_kids_flags[i]), &flags, 4);
        }
    }
    return moved;
}
/* Every dock with more than one of the `n` ships told has them in one order on every PC. */
static void own_snap_aboard_order(const own_snap_zone_rec *told, uint32_t n) {
    own_snap_ab_kid *const kids = n > 1u ? malloc((size_t)n * sizeof(*kids)) : NULL;
    for (uint32_t i = 0; kids && i < n; i++) {
        uint32_t first = 0, count = 0;
        while (told[first].zone != told[i].zone) {
            first++;
        }
        const own_snap_zone_who who = own_snap_zone_find(&told[i]);
        if (first != i || !who.place || !who.object || !own_snap_is_docked(who.object, who.place)) {
            continue; /* this dock had its turn; or it is no dock, but the zone of what the ship tows */
        }
        for (uint32_t k = i; k < n; k++) {
            unsigned char *const ship = told[k].zone == told[i].zone ? own_snap_zone_find(&told[k]).object : NULL;
            if (ship && own_snap_sits_in(ship, who.place)) {
                kids[count++] = (own_snap_ab_kid){told[k].key, ship, 0};
            }
        }
        if (count > 1u) {
            qsort(kids, count, sizeof(*kids), own_snap_ab_by_key);
            own_snap_ab.turned += own_snap_ab_turn(who.place, kids, count);
        }
    }
    own_snap_ab_turned += own_snap_ab.turned;
    free(kids);
}

/* The ship `object` with the key `key`, which nobody told of, stays in `dock`: see `own_snap_ab.stays`. */
static void own_snap_ab_stays(const unsigned char *object, uint64_t key, const unsigned char *dock, uint32_t why) {
    uint64_t runtime = 0;
    own_snap_ab.apart++;
    if (own_snap_ab.stays.why) {
        return;
    }
    own_snap_ab.stays.key = key;
    own_snap_ab.stays.why = why;
    own_snap_ab.stays.dock = join_read(dock + 8, &runtime, 8) ? world_identity_portable(runtime) : 0;
    (void)join_read(object + X4_OFF_COMPONENT_CREATION_MODE, &own_snap_ab.stays.state, 4);
    (void)join_read(object + X4_OFF_COMPONENT_LIFECYCLE, &own_snap_ab.stays.life, 1);
}

/* The ship `r[0]` has the `n` - 1 ships behind it aboard, in their docks, and no others; or one of them is what it tows, with
 * its zone. */
static void own_snap_aboard_put(const own_snap_zone_rec *r, uint32_t n) {
    unsigned char *const ship = join_object(own_snap_runtime(r[0].key));
    uint64_t *const under = malloc(OWN_SNAP_ABOARD_OBJECTS * sizeof(*under));
    const int64_t count = ship && under ? own_snap_runtimes_under(ship, under, OWN_SNAP_ABOARD_OBJECTS) : -1;
    const own_snap_zone_rec *const told = r + 1;
    own_snap_ab.told = n - 1u;
    if (count < 0) { /* who is aboard here is not known: nobody lets go */
        own_snap_ab.apart++;
        own_snap_ab.last = r[0].key;
    }
    for (int64_t i = 0; i < count && i < (int64_t)OWN_SNAP_ABOARD_OBJECTS; i++) {
        unsigned char *const object = join_object(under[i]), *up = NULL;
        /* what is in one that has let go went with it */
        if (!object || object == ship || !join_read(object + OWN_SNAP_PARENT_OFFSET, &up, 8) ||
            !own_snap_is_docked(object, up) || !own_snap_within(object, (uintptr_t)ship)) {
            continue;
        }
        const uint64_t key = world_identity_portable(under[i]);
        if (own_snap_is_told(told, n - 1u, key)) {
            continue;
        }
        own_snap_ab.last = key;
        const uint32_t why = own_snap_ab_keeps(up, object, key);
        if (why) {
            own_snap_ab_stays(object, key, up, why);
        } else {
            own_snap_ab.out++;
        }
    }
    free(under);
    own_snap_zones_put(told, n - 1u);
    own_snap_aboard_order(told, n - 1u);
    own_snap_ab.in = own_snap_zn.dock;
    own_snap_ab.absent = own_snap_zn.absent;
    own_snap_ab.apart += own_snap_zones_apart() + own_snap_zn.elsewhere + own_snap_zn.own;
    const uint32_t how[5] = {own_snap_zn.no_zone, own_snap_zn.docked, own_snap_zn.unmoved, own_snap_zn.elsewhere,
                             own_snap_zn.own};
    memcpy(own_snap_ab.how, how, sizeof(how));
    for (uint32_t i = 0; own_snap_ab.absent + own_snap_ab.apart && i < n - 1u; i++) {
        const own_snap_zone_who who = own_snap_zone_find(&told[i]);
        if (!who.object || !own_snap_sits_in(who.object, who.place)) {
            own_snap_ab.last = told[i].key;
        }
    }
}

/* The list behind the state of a ship is taken in; *size: the bytes of the state before it. 0: it does not fit. A state
 * without one, as a test's, says nothing of who is aboard. */
static int own_snap_aboard_from(const unsigned char *bytes, size_t *size) {
    own_snap_zone_rec *records = malloc(*size ? *size : 1u);
    uint64_t tick = 0;
    uint32_t n = 0;
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    if (*size >= 24u) {
        memcpy(&tick, bytes + *size - 16u, 8); /* the piece has its own step in its record */
    }
    const int found = records ? own_snap_trailer_strip(bytes, size, tick, OWN_SNAP_ABOARD_MAGIC, sizeof(*records),
                                                       OWN_SNAP_ZONES_MAX, records, &n)
                              : -1;
    if (found > 0) {
        own_snap_aboard_flies(join_object(own_snap_runtime(records[0].key)), &records[0]);
        own_snap_aboard_put(records, n);
        own_snap_scene_again(); /* what it tows is hung there, too */
    }
    free(records);
    return found >= 0;
}

/* ---- and one that dies ----
 * X4's kill goes through all that hangs on an object, the ships in its docks too (perf/sector_owner/aboard.rs). */
/* The ships in the docks of the object `runtime`: each one's runtime ID and its dock's into `out`, which has room for `room`
 * pairs; how many, -1: more, or X4 keeps its objects otherwise. */
static int64_t own_snap_aboard_who(uint64_t runtime, uint64_t *out, size_t room) {
    const unsigned char *const object = join_object(runtime);
    uint64_t *const under = object ? malloc(OWN_SNAP_ABOARD_OBJECTS * sizeof(*under)) : NULL;
    const int64_t count = under ? own_snap_runtimes_under(object, under, OWN_SNAP_ABOARD_OBJECTS) : -1;
    int ok = count >= 0 && count <= (int64_t)OWN_SNAP_ABOARD_OBJECTS;
    size_t n = 0;
    for (int64_t i = 0; ok && i < count; i++) {
        const unsigned char *const ship = join_object(under[i]), *up = NULL;
        uint64_t dock = 0;
        if (!ship || ship == object || !join_read(ship + OWN_SNAP_PARENT_OFFSET, &up, 8) ||
            !own_snap_is_docked(ship, up)) {
            continue;
        }
        ok = n < room && join_read(up + 8, &dock, 8);
        if (ok) {
            out[2 * n] = under[i];
            out[2 * n + 1] = dock;
            n++;
        }
    }
    free(under);
    return ok ? (int64_t)n : -1;
}

/* The ship with the key `key` lies in its dock like one that was put there just now, whatever it was about to do: it lets go
 * of the dock and is put into it again. 1: it lies there; 0: it lies in none, is a player's or not whole, or X4 did not
 * do it. */
static int32_t own_snap_aboard_anew(uint64_t key) {
    unsigned char *const ship = join_object(own_snap_runtime(key)), *up = NULL;
    if (!ship || !join_read(ship + OWN_SNAP_PARENT_OFFSET, &up, 8) || !own_snap_is_docked(ship, up) ||
        own_snap_has_player(ship) || own_snap_is_unfinished(ship)) {
        return 0;
    }
    return own_snap_dock_lets(up, ship, key) && own_snap_dock_enter(up, ship, key);
}

/* Aboard the object with the key `key` are the `count` ships at `told`, each with its dock, both by key, and no others.
 * `did`: let go, put into their docks, not here, not as told, and what `lay` says. The object itself stays where it is, or
 * (`goes`) it is a ship that is about to cross, and lets go of the dock it lies in here. */
static void own_snap_aboard_are(uint64_t key, const uint64_t *told, size_t count, int32_t goes, uint32_t *did) {
    own_snap_zone_rec *const records = malloc((count + 1u) * sizeof(*records));
    memset(&own_snap_ab, 0, sizeof(own_snap_ab));
    if (records) {
        records[0] = (own_snap_zone_rec){key, 0};
        for (size_t i = 0; i < count; i++) {
            records[i + 1u] = (own_snap_zone_rec){told[2 * i], told[2 * i + 1]};
        }
        if (goes) {
            own_snap_aboard_flies(join_object(own_snap_runtime(key)), &records[0]);
        }
        own_snap_aboard_put(records, (uint32_t)count + 1u);
    } else {
        own_snap_ab.apart = (uint32_t)count;
    }
    free(records);
    const uint32_t all[5] = {own_snap_ab.out, own_snap_ab.in, own_snap_ab.absent, own_snap_ab.apart, own_snap_ab.lay};
    memcpy(did, all, sizeof(all));
}

/* For the log, when somebody was not aboard as told: " aboard=told/out/in/absent/apart last=key", " lay=" and " sits=" when
 * the ship itself did not fly here (" lay_why=" when it lies in its dock still, as `stays.why`), and " hung=" when it was in
 * another place, with how many were since the start and how many stayed there; " turned=" when ships in one dock stood in
 * another order than by their keys, with how many since the start; " stays=ship:dock:why/state/life" for one nobody told of
 * that lies in its dock still; " how=" of those apart (`own_snap_ab.how`); to the end of `text`. */
static void own_snap_aboard_row(char *text, size_t room) {
    size_t used = strlen(text);
    if (own_snap_ab.hung) {
        snprintf(text + used, room - used, " hung=%d/%llu/%llu", own_snap_ab.hung, (unsigned long long)own_snap_hung,
                 (unsigned long long)own_snap_hung_not);
        used = strlen(text);
    }
    if (own_snap_ab.lay | own_snap_ab.sits) {
        snprintf(text + used, room - used, " lay=%u sits=%x", own_snap_ab.lay, own_snap_ab.sits);
        used = strlen(text);
        if (own_snap_ab.lay_why) {
            snprintf(text + used, room - used, " lay_why=%u", own_snap_ab.lay_why);
            used = strlen(text);
        }
    }
    if (own_snap_ab.turned) {
        snprintf(text + used, room - used, " turned=%u/%llu", own_snap_ab.turned, (unsigned long long)own_snap_ab_turned);
        used = strlen(text);
    }
    if (own_snap_ab.out + own_snap_ab.in + own_snap_ab.absent + own_snap_ab.apart) {
        snprintf(text + used, room - used, " aboard=%u/%u/%u/%u/%u last=%llx", own_snap_ab.told, own_snap_ab.out,
                 own_snap_ab.in, own_snap_ab.absent, own_snap_ab.apart, (unsigned long long)own_snap_ab.last);
        used = strlen(text);
    }
    if (own_snap_ab.stays.why) {
        snprintf(text + used, room - used, " stays=%llx:%llx:%u/%u/%u", (unsigned long long)own_snap_ab.stays.key,
                 (unsigned long long)own_snap_ab.stays.dock, own_snap_ab.stays.why, own_snap_ab.stays.state,
                 (unsigned)own_snap_ab.stays.life);
        used = strlen(text);
    }
    if (own_snap_ab.apart) {
        const uint32_t *const how = own_snap_ab.how;
        snprintf(text + used, room - used, " how=%u/%u/%u/%u/%u", how[0], how[1], how[2], how[3], how[4]);
    }
}
#endif

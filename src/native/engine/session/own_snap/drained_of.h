#ifndef OWN_SNAP_DRAINED_OF_H
#define OWN_SNAP_DRAINED_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- Shields whose generators are all shot down ----
 * X4 keeps the shields of a ship in groups: how much one has and since when, and what its generators add up to. When the last
 * generator stops working the group has room for nothing, and keeps the rest it had and the time of its last hit (READING,
 * 0x79ddb0, 0x791440). No object need point to it, so neither a turn nor a put tells it, and each PC keeps what it had when the
 * shots fell. A look saw the ship otherwise after every put and the sector opened as it was. MEASURED: shipped49f-b (58bce, four
 * rounds, 6,740) and board50-ways (a freighter that is boarded, eight looks), in the shield groups alone. That it was such a
 * group is an INFERENCE of the reading: sown_dz_put says so in the game.
 * So a ship that crosses or is put once more has nothing in such a group from then on, on every PC, its owner's too. That is less
 * than X4 leaves it: what was left would have taken a little of the next hit. And a look counts a group with nothing in it as
 * none, for X4 makes one only when somebody asks. Not a player's ship. Included by own_snap.h, after ways_of.h.
 * THE FAULT: until 31 Dec none of this ever ran. It went through the ids of the state, and the table a state is taken in with has
 * none (own_snap_narrow): sown_dz_put was 0 in every game. It goes by the records of the hulls now.
 * A GROUP NO PART OF ITS SHIP POINTS TO is in the same case with a generator that works: all it covered is gone, or cannot be hit
 * (X4 gives such a part no group, 0x51f240, READING). MEASURED (try6-long-0594): 2b6eb, a destroyer, was unlike in the shield
 * groups alone through a put and a whole turn, 12,080 to 12,408, and 2ab43 opened loud. Every part with a group has its value in
 * `health`, which was alike, so no part had this one (by that rule, not seen in the log). Nobody can hit it any more, so it fills
 * up. A put writes it down as full, as X4 does, on every PC, for a player's ship as well: nothing shows it.
 * A PART WITHOUT A NAME FOR ALL PCs has no record. If one points to such a group it can be hit, and a put fills it all the same:
 * nobody tells its value, so each PC would go on with its own. That is a gift to whoever flies the ship, the same on every PC.
 * MEASURED (volley438b-0595v-touch0): of 10 and 9 groups filled the last was in player 1's own ship; whether there are such
 * parts no log said. sown_dz_untold counts them (x4sown_shield_looks); above 0 the value has to be told under the group's
 * name (share-audit).
 * FULL WHATEVER THIS PC HAD IN IT: until 1 January one that nothing recharges was written down as empty where it was worn and stayed
 * full where it was full, so the put itself left it unlike. MEASURED (aimed526-0595w9, lines r and ', six looks from 3,411 to
 * 3,622): of player 1's own ship 92dab two groups had 0 of 31,200 and 0 of 24,000 on PC 1 and were full on PC 2, nothing else of it
 * was unlike, and 98fcb opened loud; the put had written down four such groups on PC 1 and one on PC 2. What PC 1 had in the two
 * before it no log says (INFERENCE).
 * X4MP_LOOSE_SHIELDS=0 (unset: 1): such a group stays as it is, for a counter-proof. Every client needs the same. */

/* The shield groups of one container, at most: as the join reads them. */
#define OWN_SNAP_SHIELDS_MAX 4096u
/* X4's getters take a shield of less than this for none. */
#define OWN_SNAP_DRAINED_LEAST 1e-7
/* The parts of a state that have a group: which, by its place. */
typedef struct {
    uintptr_t *of;
    uint32_t n;
} own_snap_groups;
static int own_snap_loose_want = -1;

/* The shield groups of the container `object`: where X4 has the list of them, into `all`. 0: it is none, or has none. */
static int own_snap_shield_list(const unsigned char *object, uintptr_t all[2]) {
    uint32_t kind = 0;
    return object && join_need_is(object, &kind) && join_read(object + JOIN_SHGR_LIST, all, 16) && all[0] < all[1] &&
           !((all[1] - all[0]) % 8u) && (all[1] - all[0]) / 8u <= OWN_SNAP_SHIELDS_MAX;
}

/* A group that may have `most` (X4's double) at most has room for nothing. */
static int own_snap_is_drained(uint64_t most) {
    double room = 0.0;
    memcpy(&room, &most, 8);
    return room < OWN_SNAP_DRAINED_LEAST && room > -OWN_SNAP_DRAINED_LEAST;
}

/* What `group`, which may have `most`, has when it is full, as X4 works it out (shield_full_at); 0: it has room for nothing. */
static uint64_t own_snap_group_full(const unsigned char *group, uint64_t most) {
    const unsigned char *modifiers = NULL;
    float more = 1.0f;
    double room = 0.0;
    uint64_t is = 0;
    if (!join_read(group + JOIN_SHIELD_MODS, &modifiers, 8) || (modifiers && !join_read(modifiers + 0x18, &more, 4))) {
        return 0;
    }
    memcpy(&room, &most, 8);
    room = (double)more * room;
    memcpy(&is, &room, 8);
    return own_snap_is_drained(is) ? 0 : is;
}

/* No part of the state points to `group`, nor does one of its own generators, which may have no name. */
static int own_snap_is_loose(const unsigned char *group, const own_snap_groups *held) {
    uintptr_t generators[2] = {0, 0};
    for (uint32_t i = 0; i < held->n; i++) {
        if (held->of[i] == (uintptr_t)group) {
            return 0;
        }
    }
    if (!join_read(group + JOIN_SHIELD_BEGIN, generators, 16)) {
        return 0;
    }
    for (uintptr_t at = generators[0]; at < generators[1]; at += 8u) {
        uint64_t runtime = 0;
        uintptr_t its = 0;
        const unsigned char *const own = join_read((const void *)at, &runtime, 8) ? join_object(runtime) : NULL;
        if (own && join_read(own + JOIN_SHIELD_GROUP, &its, 8) && its == (uintptr_t)group) {
            return 0;
        }
    }
    return 1;
}

/* Of the list from `first` to `end`, which `ship` has: nothing is in a group without a generator that works, but if it is a
 * player's ship and a part still points to it; and one that is loose is full, whatever it had and whether anything comes back. How
 * many were otherwise: the first of `put` those without a generator, the second the others. */
static void own_snap_drains(const unsigned char *ship, uintptr_t first, uintptr_t end, const own_snap_groups *held, int is_players,
                            uint64_t put[2]) {
    const double some_day = 1e300;
    for (uintptr_t at = first; at < end; at += 8u) {
        unsigned char *group = NULL;
        uint64_t to[2] = {0, 0}, has[2] = {0, 0}, most = 0;
        uint32_t count = 0;
        int full = 0;
        /* it reads the group whose address stands so far behind what it is given: here that is the place in the list */
        if (!join_shield_read((const unsigned char *)(at - JOIN_SHIELD_GROUP), &group, &to[0], &to[1], &most, &count, &some_day,
                              &full) ||
            !group || !join_read(group + JOIN_SHIELD_VALUE, &has[0], 8) ||
            !join_read(group + JOIN_SHIELD_CHANGED, &has[1], 8)) {
            continue;
        }
        const int is_drained = own_snap_is_drained(most);
        if (!full) {
            to[0] = is_drained ? 0 : own_snap_group_full(group, most);
            to[1] = 0;
        }
        if (has[0] == to[0] && has[1] == to[1]) {
            continue;
        }
        const int is_loose =
            own_snap_env_flag("X4MP_LOOSE_SHIELDS", &own_snap_loose_want, 1) && own_snap_is_loose(group, held);
        if (is_loose) {
            x4sown_shield_looks((uintptr_t)ship, (uintptr_t)group);
        }
        if ((is_drained && !is_players) || is_loose) {
            memcpy(group + JOIN_SHIELD_VALUE, &to[0], 8);
            memcpy(group + JOIN_SHIELD_CHANGED, &to[1], 8);
            put[!is_drained]++;
        }
    }
}

/* What has the key `portable` here. */
static const unsigned char *own_snap_here(uint64_t portable) {
    const uint64_t runtime = own_snap_runtime(portable);
    return runtime ? join_object(runtime) : NULL;
}

/* The ships of `t`, which cross or are put once more, with all that hangs on them: every one has a record of its hull. */
static void own_snap_drained_rest(const join_tables *t) {
    uint64_t put[2] = {0, 0}, last = 0;
    own_snap_groups held = {NULL, 0};
    if (own_snap_zones_on && t->nhealth) {
        held.of = malloc((size_t)t->nhealth * sizeof(*held.of));
    }
    for (uint32_t i = 0; held.of && i < t->nhealth; i++) {
        const unsigned char *const object = own_snap_here(t->health[i].portable);
        uintptr_t group = 0;
        if (object && join_read(object + JOIN_SHIELD_GROUP, &group, 8) && group) {
            held.of[held.n++] = group;
        }
    }
    for (uint32_t i = 0; held.of && i < t->nhealth; i++) {
        const unsigned char *const object = own_snap_here(t->health[i].portable);
        uintptr_t all[2] = {0, 0};
        if (own_snap_shield_list(object, all)) {
            const uint64_t before = put[0] + put[1];
            own_snap_drains(object, all[0], all[1], &held, own_snap_is_players(object), put);
            last = put[0] + put[1] > before ? t->health[i].portable : last;
        }
    }
    free(held.of);
    x4sown_drained_put(put[0], put[1], last);
}
#endif
#endif

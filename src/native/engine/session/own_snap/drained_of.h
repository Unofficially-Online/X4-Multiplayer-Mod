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
 * none, for X4 makes one only when somebody asks. Not a player's ship. Included by own_snap.h, after ways_of.h. */

/* The shield groups of one container, at most: as the join reads them. */
#define OWN_SNAP_SHIELDS_MAX 4096u
/* X4's getters take a shield of less than this for none. */
#define OWN_SNAP_DRAINED_LEAST 1e-7
/* Since the start: groups emptied here. */
static uint64_t own_snap_drained_put;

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

/* Nothing is in any such group of the list from `first` to `end`. How many had something. */
static uint64_t own_snap_drains(uintptr_t first, uintptr_t end) {
    uint64_t put = 0;
    for (uintptr_t at = first; at < end; at += 8u) {
        unsigned char *group = NULL;
        uint64_t value = 0, changed = 0, most = 0;
        uint32_t count = 0;
        int full = 0;
        /* it reads the group whose address stands so far behind what it is given: here that is the place in the list */
        if (join_shield_read((const unsigned char *)(at - JOIN_SHIELD_GROUP), &group, &value, &changed, &most, &count, NULL,
                             &full) &&
            group && own_snap_is_drained(most) && (value || changed)) {
            memset(group + JOIN_SHIELD_VALUE, 0, 8);
            memset(group + JOIN_SHIELD_CHANGED, 0, 8);
            put++;
        }
    }
    return put;
}

/* The ships of `t`, which cross or are put once more. */
static void own_snap_drained_rest(const join_tables *t) {
    uint64_t put = 0, last = 0;
    for (uint32_t i = 0; own_snap_zones_on && i < t->nids; i++) {
        const uint64_t runtime = own_snap_runtime(t->ids[i].portable);
        const unsigned char *const object = runtime ? join_object(runtime) : NULL;
        uintptr_t all[2] = {0, 0};
        if (own_snap_shield_list(object, all) && !own_snap_is_players(object)) {
            const uint64_t had = own_snap_drains(all[0], all[1]);
            put += had;
            last = had ? t->ids[i].portable : last;
        }
    }
    own_snap_drained_put += put;
    x4sown_drained_put(put, last);
}
#endif
#endif

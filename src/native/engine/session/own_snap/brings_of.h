#ifndef OWN_SNAP_BRINGS_OF_H
#define OWN_SNAP_BRINGS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- The zones a ship that leaves its sector needs ----
 * X4 makes zones where ships fly. One made in an owned sector is its owner's alone until a turn tells it. A ship that leaves
 * another sector may be on its way to it: its way names a zone the others do not have, so they took in nothing of the way,
 * and the ship flew on along its old one (MEASURED: one crossing of some 200 of a game; 45 steps later the ship was the one
 * thing that was not the same). No turn comes in time for that.
 * So the state of a ship that leaves has behind it every zone its records name that was made in this session in one of its
 * owner's sectors: the zone's key, its sector, its place and how many hold it. Every PC makes those it does not have before
 * it takes the state in, and at once in their sector, for X4's event that puts a zone there would wait in a sector that
 * stands still here. X4 keeps such a zone while somebody holds it, as this ship's way does. It is not one its owner told
 * (perf/sector_owner/zones.rs): his turn says what is gone only of what a turn told, and the turn that tells of this zone
 * finds it here.
 * A SECTOR'S TURN names such zones as well: a ship in it is on its way through another of the owner's sectors, whose own turn
 * came before the zone or was read before it. MEASURED (hl12-loop, 5,938): zone made in step 2,642, its sector told in 2,653
 * and then in 4,338; in the turns of 3,733 to 4,029 the ways of four ships named it, and none of the four was taken in. Their
 * sums stayed unlike, and one of them was the first ship the PCs had at two places. So the first part of a turn has these zones
 * with those the others have to make (`own_snap_turn_brings`, turn.h). They are known by their sector, which is not the turn's.
 * A ZONE OF ANOTHER PC'S SECTOR THAT ITS OWNER HAS ENDED. X4 keeps a zone while a way leads through it. The ship is in a sector of
 * this PC's, so only here a way holds the zone, or something is in it still; its owner saw it empty and let it go. MEASURED
 * (r143-gate-hand-0562, 6,127): a ship crossed whose way named such a zone, ended by its owner in 4,844 and here in 10,632.
 * That PC took nothing of the way in, and the ship flew on there along its old one (route_unmapped, the only one of 3,860
 * crossings). It came into a sector of that PC's, so nothing parted; in one that is everybody's it would (READING).
 * So those zones are named, too, whoever works their sector out, whether they are known to be gone there or not, for a turn says
 * so only some hundred steps later. Every PC that does not have one makes it, also its owner: then it has the zone X4 would have
 * kept, with only its own holders, so it goes there when the ship is through, and its next turn tells it as any new one.
 * `sown_zb_back` counts those made again on their owner's PC. `sown_zb_lost`, ways of a crossing that were not taken in for
 * something they name is not here, and `sown_zb_late`, the same in a turn: goal 0. All three are each PC's own.
 * WHEN THAT SECTOR IS HANDED OVER its owner ends what its last turn did not tell, and the one here would stay on this PC alone
 * (READING). So one that was made since that turn is read is not told (`own_snap_is_not_alls`), and none is made once the
 * sector stands behind its hand-over (`own_snap_is_welcome`). What stood before goes: that turn tells it anyway. MEASURED
 * (s5-0562-27-meet, 9,447): a ship crossed whose way named a zone of 9,272 in a sector its owner had begun to hand over. It
 * was not told, and nothing of the way was taken in. The sector's turn came six steps later, and three zones were made of it.
 * `sown_zb_given` counts those told out of such a sector, `sown_zb_behind` those left out: each PC's own.
 * Not covered: a zone that is not in its sector yet at its owner, one X4 is taking away there in that moment, one of the save, which
 * cannot be made again by its key, one of the turn's own sector that was made behind its list, and one made since the last turn
 * of its sector is read. The row of a crossing or a turn has the key of what a way names and is not here (none=).
 * Included by own_snap.h. */

/* Of the last crossing, for the log: the zones that came with it, and those of them that were made here. */
static uint32_t own_snap_brings, own_snap_brings_made;
/* What a test has its own of: whether another PC may not have the zone with this key, for it was made in this session in a
 * `sector` that one PC works out, this one or another, */
static int own_snap_is_not_alls(uint64_t key, const unsigned char *sector) {
    return (key & CREATED_BIT) && x4sown_zone_tells(key, (uintptr_t)sector);
}
static int (*own_snap_brings_is)(uint64_t, const unsigned char *) = own_snap_is_not_alls;
static uint64_t own_snap_brings_only = CREATED_BIT; /* what is of the save all have: such a key is not looked at; */
/* whether one that was told may be made here now: 2, or 1: in a sector this PC works out itself; */
static int own_snap_is_welcome(const own_snap_make_rec *r) {
    const uint64_t sector = own_snap_runtime(r->sector);
    return sector ? x4sown_zone_ahead((uintptr_t)join_object(sector)) : 0;
}
static int (*own_snap_brings_fits)(const own_snap_make_rec *) = own_snap_is_welcome;
/* and X4's code: what a zone's record says of the zone, and the zones made. */
static void (*own_snap_brings_head)(unsigned char *, uint64_t, unsigned char *, uint64_t,
                                    own_snap_make_rec *) = own_snap_make_head;
static void (*own_snap_brings_makes)(const own_snap_make_rec *, uint32_t) = own_snap_make;

/* The zones another PC may not have that the records of `t` name go behind the `n` that are in `out` (OWN_SNAP_MAKE_MAX fit),
 * each once, and none of the sector `but` (0: of any). How many there are now. */
static uint32_t own_snap_brings_tell(const join_tables *t, uint64_t but, own_snap_make_rec *out, uint32_t n) {
    join_tables named;
    memset(&named, 0, sizeof(named));
    own_snap_named = t;
    own_snap_named_only = own_snap_brings_only;
    const int ok = own_snap_named_ids(&named);
    own_snap_named_only = 0;
    own_snap_named = NULL;
    uint32_t over = 0;
    for (uint32_t i = 0; ok && i < named.nids; i++) {
        const uint64_t key = named.ids[i].portable;
        unsigned char *const zone = join_object(named.ids[i].runtime);
        unsigned char *sector = NULL;
        uint64_t runtime = 0;
        unsigned klass = WORLD_KEY_NONE;
        if (!own_snap_zone_class(zone, X4_ZONE_CLASS_ZONE) || !join_read(zone + OWN_SNAP_PARENT_OFFSET, &sector, 8) ||
            !own_snap_zone_class(sector, X4_CLASS_SECTOR) || !own_snap_brings_is(key, sector) ||
            !join_read(sector + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8)) {
            continue;
        }
        const uint64_t in = join_key(runtime, &klass);
        uint32_t at = 0;
        while (at < n && out[at].key != key) {
            at++;
        }
        if (in && in != but && at == n) {
            if (n < OWN_SNAP_MAKE_MAX) {
                own_snap_brings_head(zone, key, sector, in, &out[n++]);
            } else {
                over++;
            }
        }
    }
    free(named.ids);
    if (over) {
        x4sown_zone_brings(0, 0, 0, over);
    }
    return n;
}
/* Of the `n` zones `make`, those of `sector` (0: none) stay, and of the others those that may be made here now; how many. One of
 * this PC's own sectors has nobody here who holds it but the way that comes now. */
static uint32_t own_snap_brings_sift(uint64_t sector, own_snap_make_rec *make, uint32_t n) {
    uint32_t left = 0, back = 0;
    for (uint32_t i = 0; i < n; i++) {
        const int fits = sector && make[i].sector == sector ? 2 : own_snap_brings_fits(&make[i]);
        if (!fits) {
            continue;
        }
        if (left != i) {
            make[left] = make[i];
        }
        if (fits == 1) {
            make[left].zref_has = 0;
            back += !own_snap_runtime(make[left].key);
        }
        left++;
    }
    if (back) {
        x4sown_zone_back(back);
    }
    return left;
}
/* So many of the `n` zones `make` that are not of `sector` are not here. */
static uint32_t own_snap_brings_lack(uint64_t sector, const own_snap_make_rec *make, uint32_t n) {
    uint32_t lack = 0;
    for (uint32_t i = 0; i < n; i++) {
        lack += make[i].sector != sector && !own_snap_runtime(make[i].key);
    }
    return lack;
}
/* They go behind the state of a ship, `size` bytes at `out`, which has room for `room`; the bytes with them, -1: no room. */
static int64_t own_snap_brings_behind(const join_tables *t, uint64_t tick, unsigned char *out, int64_t size,
                                      size_t room) {
    static own_snap_make_rec make[OWN_SNAP_MAKE_MAX];
    const uint32_t n = size < 0 ? 0 : own_snap_brings_tell(t, 0, make, 0);
    if (!n) {
        return size;
    }
    size_t with = 0;
    unsigned char *const all =
            own_snap_trailer_append(out, (size_t)size, make, sizeof(*make), n, tick, OWN_SNAP_MAKE_MAGIC, &with);
    const int ok = all && with <= room;
    if (ok) {
        memcpy(out + size, all + size, with - (size_t)size);
    }
    free(all);
    return ok ? (int64_t)with : -1;
}
/* The zones behind the state of a ship are made where they are not here; *size: the bytes before them. 0: they do not fit. */
static int own_snap_brings_from(const unsigned char *bytes, size_t *size) {
    static own_snap_make_rec make[OWN_SNAP_MAKE_MAX];
    uint64_t tick = 0;
    own_snap_brings = own_snap_brings_made = 0;
    if (*size >= 24u) {
        memcpy(&tick, bytes + *size - 16u, 8); /* the piece has its own step in its record */
    }
    const int found = own_snap_trailer_strip(bytes, size, tick, OWN_SNAP_MAKE_MAGIC, sizeof(*make), OWN_SNAP_MAKE_MAX,
                                             make, &own_snap_brings);
    if (found <= 0) {
        return !found;
    }
    const uint32_t told = own_snap_brings;
    own_snap_brings = own_snap_brings_sift(0, make, told);
    const uint32_t lack = own_snap_brings_lack(0, make, own_snap_brings);
    if (own_snap_cr.nrefs + own_snap_brings > OWN_SNAP_MAKE_MAX) {
        own_snap_make_release(); /* no more fit: what was made before has its ships or not */
    }
    own_snap_make_at_once = 1;
    own_snap_brings_makes(make, own_snap_brings);
    own_snap_make_at_once = 0;
    own_snap_brings_made = lack - own_snap_brings_lack(0, make, own_snap_brings);
    x4sown_zone_brings(told, own_snap_brings_made, told - own_snap_brings, 0);
    return 1;
}
/* The zone `key` of the sector `sector`, told by a record of its own (perf/sector_owner/open_zones.rs), is made `at` that
 * place, at once in its sector, unless it is here. It is one its owner told, so it stays while he has it. 0: it is not here. */
static int own_snap_zone_now(uint64_t key, uint64_t sector, const float *at) {
    static own_snap_make_rec make;
    if (!own_snap_runtime(key)) {
        memset(&make, 0, sizeof(make));
        make.key = key;
        make.sector = sector;
        memcpy(make.pos, at, 12);
        if (own_snap_cr.nrefs + 1u > OWN_SNAP_MAKE_MAX) {
            own_snap_make_release();
        }
        own_snap_make_at_once = 1;
        own_snap_brings_makes(&make, 1);
        own_snap_make_at_once = 0;
    }
    const uint64_t runtime = own_snap_runtime(key);
    x4sown_zone_told(runtime);
    return runtime != 0;
}
#endif
#endif

#ifndef OWN_SNAP_HITS_OF_H
#define OWN_SNAP_HITS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- Who attacked an object of an owned sector last, and when ----
 * X4 writes at everything that can be destroyed, and at what it is a part of, who hit it last, with what, and when: at all,
 * from a ship, and on purpose (0x51fd80). For a second it tells nobody of the same attacker's next hit, and scripts ask for
 * the time an hour later. In an owned sector all of that happens at the owner alone, and no section has it: in the two saves
 * of s69-fly 330 ships and stations, 61 shields, 55 turrets and 34 modules had another one (MEASURED).
 * So it goes, among the records of the engines (drives_of.h), with a turn that closes the sector, for everything in it that
 * ever was attacked, and with a ship that crosses. Between those a script that runs on every PC is told of it
 * (perf/sector_owner/struck.rs). The late join carries the same fields (session/join/join_world, ATTK).
 * Who it was goes by the name all PCs know; one that is no more, or that this PC does not have, is nobody.
 * What was attacked here and never at its owner goes when the sector opens (perf/sector_owner/hit_here.rs).
 * Included by drives_of.h. */

/* In the place of an engine's record (own_snap_drive_rec). */
typedef struct {
    uint64_t key;
    uint64_t attacker, ship; /* who, and which ship; 0: nobody */
    double times[3];         /* when: at all, from a ship, on purpose; -1: never */
    uint32_t method, mark;   /* with what; OWN_SNAP_HIT_MARK: no other record has that there */
    uint64_t nothing;
} own_snap_hit_rec;
#define OWN_SNAP_HIT_MARK 2u
/* The runtime ID of the ship, beside the fields the join carries (JOIN_ATTK_*). */
#define OWN_SNAP_HIT_SHIP 0x2a0u
_Static_assert(sizeof(own_snap_hit_rec) == sizeof(own_snap_drive_rec) &&
                       offsetof(own_snap_hit_rec, mark) == offsetof(own_snap_drive_rec, on) &&
                       offsetof(own_snap_hit_rec, mark) == offsetof(own_snap_drift_rec, turns),
               "own_snap_hit_rec: the same place in a piece, and known by its mark");
/* Since the start: objects whose last attack was another one here than at their owner. */
static uint64_t own_snap_hits_taken;

/* The name all PCs know of the living object with the runtime ID at `at`; 0: none. */
static uint64_t own_snap_hit_by(const unsigned char *at) {
    uint64_t runtime = 0;
    unsigned klass;
    return join_read(at, &runtime, 8) && runtime && join_object(runtime) ? join_key(runtime, &klass) : 0;
}

/* The last attack on `object`, with the key `key`; 0: it never was attacked, or cannot be. */
static int own_snap_hit_of(uint64_t key, unsigned char *object, own_snap_hit_rec *r) {
    join_attk_rec own;
    memset(r, 0, sizeof(*r));
    if (!key || !join_attk_read(object, &own)) {
        return 0;
    }
    memcpy(r->times, own.times, sizeof(r->times));
    r->key = key;
    r->method = own.method;
    r->mark = OWN_SNAP_HIT_MARK;
    if (!(r->times[0] > 0.0 || r->times[1] > 0.0 || r->times[2] > 0.0)) {
        return 0;
    }
    r->attacker = own_snap_hit_by(object + JOIN_ATTK_ATTACKER);
    r->ship = own_snap_hit_by(object + OWN_SNAP_HIT_SHIP);
    return 1;
}

/* Those of the objects of `t` whose keys are among `w` (`nw`, sorted; NULL: of all) into `out`, which has room for `nw`; how
 * many. */
static uint32_t own_snap_hits_tell(const join_tables *t, const uint64_t *w, uint32_t nw,
                                   own_snap_drive_rec *out) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < t->nids && n < nw; i++) {
        const uint64_t key = t->ids[i].portable;
        own_snap_hit_rec r;
        if ((!w || own_snap_has(w, nw, key)) && own_snap_hit_of(key, join_object(t->ids[i].runtime), &r)) {
            memcpy(&out[n++], &r, sizeof(r));
        }
    }
    return n;
}

/* `object` was attacked last as `told` says; 0: it cannot be. */
static int own_snap_hit_put(unsigned char *object, const own_snap_drive_rec *told) {
    own_snap_hit_rec r;
    join_attk_rec own;
    memcpy(&r, told, sizeof(r));
    if (!join_attk_read(object, &own)) {
        return 0;
    }
    const uint64_t attacker = r.attacker ? own_snap_runtime(r.attacker) : 0;
    const uint64_t ship = r.ship ? own_snap_runtime(r.ship) : 0;
    int is_new = join_poke((uintptr_t)(object + JOIN_ATTK_TIMES), r.times, sizeof(r.times));
    is_new |= join_poke((uintptr_t)(object + JOIN_ATTK_ATTACKER), &attacker, 8);
    is_new |= join_poke((uintptr_t)(object + OWN_SNAP_HIT_SHIP), &ship, 8);
    is_new |= join_poke((uintptr_t)(object + JOIN_ATTK_METHOD), &r.method, 4);
    own_snap_hits_taken += is_new != 0;
    return 1;
}

/* One number for when the objects of `t` were attacked last, and one in `foes` for who it was, with what, and when it was on
 * purpose: in the step a sector opens every PC has the same times, but for the last, which a player's bars alone go by, and where
 * a PC's own was another one nobody is named (perf/sector_owner/fought.rs). What was attacked on purpose alone is therefore in
 * `foes` and not in the number: in volley3-0594 `hits` was unlike from an opening to the end while all told times were alike. */
static uint64_t own_snap_hits_sum(const join_tables *t, uint64_t *foes) {
    uint64_t sum = 0;
    *foes = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        own_snap_hit_rec r;
        if (own_snap_hit_of(t->ids[i].portable, join_object(t->ids[i].runtime), &r)) {
            own_snap_hit_rec who = r;
            memset(who.times, 0, sizeof(who.times) - 8);
            if (who.attacker || who.ship || who.method || who.times[2] > 0.0) {
                *foes += own_snap_bytes(&who, sizeof(who), OWN_SNAP_DRIVES_SEED);
            }
            r.times[2] = 0.0;
            r.attacker = r.ship = r.method = 0;
            if (r.times[0] > 0.0 || r.times[1] > 0.0) {
                sum += own_snap_bytes(&r, sizeof(r), OWN_SNAP_DRIVES_SEED);
            }
        }
    }
    return sum;
}

/* One number for how hard the ships of `t` are to hit and when that ran down last (perf/sector_owner/how_hard.rs). */
static uint64_t own_snap_hard_sum(const join_tables *t) {
    uint64_t sum = 0;
    for (uint32_t i = 0; i < t->nids; i++) {
        join_attk_rec own;
        if (join_evade_read(join_object(t->ids[i].runtime), &own)) {
            const uint64_t ship[] = {t->ids[i].portable, own.times[0], own.times[1]};
            sum += own_snap_bytes(ship, sizeof(ship), OWN_SNAP_DRIVES_SEED);
        }
    }
    return sum;
}
#endif
#endif

#ifndef OWN_SNAP_HEATS_OF_H
#define OWN_SNAP_HEATS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- How hot the guns of an owned sector are ----
 * Each shot makes a gun hotter. One that is too hot does not shoot until it has cooled, which X4 tells it with an event of its
 * own, and the guns of its ship begin to load again then (0x81b340). X4 has the heat only near a player (it goes with the
 * gun's attention, 0x81b620), so while a sector has an owner his PC alone may have it. READING: where another player comes
 * into a fight the guns there are hot at the owner's and cold on the new one's PC, and shoot at other times from the opening
 * on. MEASURED (gate30-df-b, 1,622): one such event waited on one PC alone as the sector opened; that this made the game part
 * 178 steps later is not shown.
 * So a warm gun has a record of its own among those of the engines (drives_of.h), with a turn that closes the sector, with a
 * ship that crosses and with a station's guns. A gun's own record says whether it is warm (OWN_SNAP_GUN_WARM): one that is not,
 * and is so here, gets cold (not with X4MP_SECTOR_AIMS=0, aims_of.h).
 * No sum has the heat, and no opening looks at it: a PC where the gun has none (yet) would never be found equal. ` heats=` in
 * the row of the turns: warm guns told by this PC / that were hotter or colder here / that were warm here alone / that have no
 * heat here. Where the last one is not 0 while the sector opens this does not suffice.
 * Included by drives_of.h. */

/* In the place of an engine's record (own_snap_drive_rec). */
typedef struct {
    uint64_t key;
    double since, until; /* since when it is that hot, and until when it is too hot, -1: it is not */
    double cools;        /* when X4 tells it that it has cooled, -1: it does not */
    uint64_t fires;      /* X4's second byte beside whether it fires */
    uint64_t nothing;
    uint32_t value, mark; /* how hot; OWN_SNAP_HEAT_MARK: no other record has that there */
    uint64_t nothing_more;
} own_snap_heat_rec;
#define OWN_SNAP_HEAT_MARK 6u
_Static_assert(sizeof(own_snap_heat_rec) == sizeof(own_snap_drive_rec) &&
                       offsetof(own_snap_heat_rec, mark) == offsetof(own_snap_drive_rec, on),
               "own_snap_heat_rec: the same place in a piece, and known by its mark");
#define OWN_SNAP_COOLED 0x2b8a4f0u /* U::CooldownFinishedEvent */
/* Since the start: warm guns told; those that were otherwise here; that were warm here alone; that have no heat here. */
static uint64_t own_snap_heats_told, own_snap_heats_taken, own_snap_heats_cooled, own_snap_heats_none;

static void own_snap_due_put(unsigned char *object, uint32_t vtable, double due); /* drives_of.h */

/* How hot the weapon `gun` with the key `key` is; 0: it is cold, or has no heat here. */
static int own_snap_heat_of(uint64_t key, const unsigned char *gun, own_snap_heat_rec *r) {
    const unsigned char *heat = NULL;
    unsigned char fires = 0;
    memset(r, 0, sizeof(*r));
    if (!key || !gun || !join_shoot_rva(gun, join_shoot_weapon_vt, 5u) || !join_read(gun + X4_OFF_WEAPON_HEAT, &heat, 8) ||
        !heat || !join_read(heat + X4_OFF_WEAPON_HEAT_VALUE, &r->value, 4) ||
        !join_read(heat + X4_OFF_WEAPON_HEAT_SINCE, &r->since, 8) ||
        !join_read(heat + X4_OFF_WEAPON_HEAT_UNTIL, &r->until, 8) || !join_read(gun + X4_OFF_WEAPON_FIRES_MARK, &fires, 1)) {
        return 0;
    }
    r->key = key;
    r->mark = OWN_SNAP_HEAT_MARK;
    r->fires = fires;
    r->cools = own_snap_due_of(gun, OWN_SNAP_COOLED);
    return r->value || r->until >= 0.0 || r->cools >= 0.0;
}

/* Those of the guns of `t` whose keys are among `w` (`nw`, sorted; NULL: of all) into `out`, which has room for `nw`; how
 * many. */
static uint32_t own_snap_heats_tell(const join_tables *t, const uint64_t *w, uint32_t nw, own_snap_drive_rec *out) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < t->nids && n < nw; i++) {
        const uint64_t key = t->ids[i].portable;
        own_snap_heat_rec r;
        if ((!w || own_snap_has(w, nw, key)) && own_snap_heat_of(key, join_object(t->ids[i].runtime), &r)) {
            memcpy(&out[n++], &r, sizeof(r));
        }
    }
    own_snap_heats_told += n;
    return n;
}

/* The heat `heat` of `gun` is as `r` says. 1: it was another one. */
static int own_snap_heat_set(unsigned char *gun, unsigned char *heat, const own_snap_heat_rec *r) {
    const unsigned char fires = (unsigned char)r->fires;
    const double due = own_snap_due_of(gun, OWN_SNAP_COOLED);
    int is_new = join_poke((uintptr_t)(heat + X4_OFF_WEAPON_HEAT_VALUE), &r->value, 4);
    is_new |= join_poke((uintptr_t)(heat + X4_OFF_WEAPON_HEAT_SINCE), &r->since, 8);
    is_new |= join_poke((uintptr_t)(heat + X4_OFF_WEAPON_HEAT_UNTIL), &r->until, 8);
    is_new |= join_poke((uintptr_t)(gun + X4_OFF_WEAPON_FIRES_MARK), &fires, 1);
    if (due < r->cools || r->cools < due) {
        own_snap_due_put(gun, OWN_SNAP_COOLED, r->cools);
        is_new = 1;
    }
    return is_new != 0;
}

/* The weapon `gun` is as hot as `told` says; 0: it is no weapon. */
static int own_snap_heat_put(unsigned char *gun, const own_snap_drive_rec *told) {
    unsigned char *heat = NULL;
    own_snap_heat_rec r;
    memcpy(&r, told, sizeof(r));
    if (!gun || !join_shoot_rva(gun, join_shoot_weapon_vt, 5u)) {
        return 0;
    }
    if (!join_read(gun + X4_OFF_WEAPON_HEAT, &heat, 8) || !heat) {
        own_snap_heats_none++;
        return 1;
    }
    own_snap_heats_taken += (uint64_t)own_snap_heat_set(gun, heat, &r);
    return 1;
}

/* The weapon `gun` is cold at its owner. */
static void own_snap_heat_ends(unsigned char *gun) {
    unsigned char *heat = NULL;
    own_snap_heat_rec r;
    if (own_snap_heat_of(1, gun, &r) && join_read(gun + X4_OFF_WEAPON_HEAT, &heat, 8) && heat) {
        r.value = 0;
        r.until = r.cools = -1.0;
        own_snap_heats_cooled += (uint64_t)own_snap_heat_set(gun, heat, &r);
    }
}
#endif
#endif

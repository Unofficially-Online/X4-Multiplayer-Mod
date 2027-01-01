#ifndef OWN_SNAP_BODIES_OF_H
#define OWN_SNAP_BODIES_OF_H
/* ---- What the physics itself has for the things of a sector ----
 * X4 makes a thing's bodies when somebody comes near and takes them away when nobody is. No section of a piece has them.
 * By the rule `far` that is right: a sector with an owner is near nobody, so behind an opening every PC makes them, all
 * alike. By `near` the owner's PC has had them for as long as its player was there, and the others make theirs when
 * the sector is handed over (READING). A body keeps what a thing does not say: its place in the scene, whose middle is a
 * player's zone, how fast it moves, and how hard it is to turn, which X4 works out once, from where its parts stand in
 * that moment. MEASURED for a late join (docs/native/history/join_body.md): that last one was about 1% apart, and wrecks lay
 * some units in the last place elsewhere; a late join carries all of it.
 * So the row about a sector says whether the bodies there are the same on every PC. It only says so: nothing is taken
 * out of the step check or put anywhere for it. Included by sums.h. */

/* What a sum is made of. */
enum {
    OWN_SNAP_BODY_SCENE, /* the zone its scene has its middle in */
    OWN_SNAP_BODY_PLACE, /* where it is in that scene */
    OWN_SNAP_BODY_SPEED, /* how it moves and turns, and what pushes it */
    OWN_SNAP_BODY_MASS,  /* how hard it is to move and to turn */
    OWN_SNAP_BODY_STEP,  /* where the last step found it and how far it came */
    OWN_SNAP_BODY_PIECES
};
enum { OWN_SNAP_BODY_MARKS = 64, OWN_SNAP_BODY_RESTS = 24 };
typedef struct {
    uint64_t sums[OWN_SNAP_BODY_PIECES];
    uint64_t marks[OWN_SNAP_BODY_MARKS]; /* of all but the scene, by the rest of the thing's key */
    uint32_t all, moving;
    /* THE BODY THAT KEEPS A SPEED OR A PUSH. MEASURED (row 484; tells94-0594, find470-94-w): from an opening
     * on `bodv` alone was unlike, for thousands of steps, one or two bodies of 480, and no row named them. So
     * marks of how they move and what pushes them alone, by the rest of the key and by the rest of a 64th of
     * it: two rests name the thing. */
    uint64_t speeds[2][OWN_SNAP_BODY_MARKS];
    /* And by name those that came nowhere in the last step and have a speed or a push all the same: how many,
     * and the first ones. In the row " bodr=<how many>", then for each ",<key>.<which of its bodies>", "m" if
     * it is one that moves, ":<a number of its speeds>:<one of its pushes>". */
    uint32_t rests;
    struct {
        uint64_t key;
        uint32_t which, moves, speed, push;
    } rest[OWN_SNAP_BODY_RESTS];
} own_snap_body_sums;

/* A number for `n` words, three of four; 0: each is a zero, whatever its sign. */
static uint32_t own_snap_body_words(const uint32_t *words, unsigned n, unsigned step) {
    uint64_t sum = 0;
    uint32_t any = 0;
    for (unsigned i = 0; i < n; i++) {
        if (step != 4u || i % 4u != 3u) {
            any |= words[i] << 1;
            sum = sum * 1099511628211ull + (words[i] << 1 ? words[i] : 0u) + 1u;
        }
    }
    return any ? (uint32_t)own_snap_fold(sum) | 1u : 0u;
}

/* The words of a body's motion (session/join/join/records.h): two speeds, the two that say how hard it is to turn, two
 * pushes of three words, and its mass. */
enum { OWN_SNAP_BODY_TURNS_AT = 8, OWN_SNAP_BODY_PUSHED_AT = 16, OWN_SNAP_BODY_WEIGHS_AT = 22 };
_Static_assert(sizeof(((join_body_rec *)0)->motion) == (OWN_SNAP_BODY_WEIGHS_AT + 1) * 4u, "a body's motion: 23 words");

/* `r` and the zone its scene stands on, to `out`. Of three numbers the physics keeps four, and the last says nothing. */
static void own_snap_body_add(const join_body_rec *r, uint64_t zone, own_snap_body_sums *out) {
    join_body_rec b = *r;
    b.pose[3] = b.pre[3] = b.delta[3] = 0;
    b.motion[3] = b.motion[7] = b.motion[OWN_SNAP_BODY_TURNS_AT + 3] = 0;
    const uint64_t whose = b.portable ^ (uint64_t)(b.which + 1u) << 56;
    const uint64_t pieces[OWN_SNAP_BODY_PIECES] = {
            [OWN_SNAP_BODY_SCENE] = own_snap_bytes(&zone, sizeof(zone), whose),
            [OWN_SNAP_BODY_PLACE] = own_snap_bytes(b.pose, sizeof(b.pose), whose),
            [OWN_SNAP_BODY_SPEED] = own_snap_bytes(b.motion, OWN_SNAP_BODY_TURNS_AT * 4u, whose) ^
                                    own_snap_bytes(b.motion + OWN_SNAP_BODY_PUSHED_AT,
                                                   (OWN_SNAP_BODY_WEIGHS_AT - OWN_SNAP_BODY_PUSHED_AT) * 4u, whose + 1u),
            [OWN_SNAP_BODY_MASS] = own_snap_bytes(b.motion + OWN_SNAP_BODY_TURNS_AT,
                                                  (OWN_SNAP_BODY_PUSHED_AT - OWN_SNAP_BODY_TURNS_AT) * 4u, whose) ^
                                   own_snap_bytes(b.motion + OWN_SNAP_BODY_WEIGHS_AT, 4u, whose + 1u),
            [OWN_SNAP_BODY_STEP] = own_snap_bytes(b.pre, sizeof(b.pre), whose) ^
                                   own_snap_bytes(b.delta, sizeof(b.delta), whose + 1u)};
    for (unsigned i = 0; i < OWN_SNAP_BODY_PIECES; i++) {
        out->sums[i] += pieces[i];
        out->marks[b.portable % OWN_SNAP_BODY_MARKS] += i == OWN_SNAP_BODY_SCENE ? 0 : pieces[i] * (2u * i + 1u);
    }
    out->all++;
    out->moving += b.pad != 0;
    out->speeds[0][b.portable % OWN_SNAP_BODY_MARKS] += pieces[OWN_SNAP_BODY_SPEED];
    out->speeds[1][b.portable / OWN_SNAP_BODY_MARKS % OWN_SNAP_BODY_MARKS] += pieces[OWN_SNAP_BODY_SPEED];
    const uint32_t speed = own_snap_body_words(b.motion, OWN_SNAP_BODY_TURNS_AT, 4),
                   push = own_snap_body_words(b.motion + OWN_SNAP_BODY_PUSHED_AT,
                                              OWN_SNAP_BODY_WEIGHS_AT - OWN_SNAP_BODY_PUSHED_AT, 1);
    if ((speed || push) && !own_snap_body_words(b.delta, 3, 4)) {
        const uint32_t n = out->rests++;
        if (n < OWN_SNAP_BODY_RESTS) {
            out->rest[n].key = b.portable;
            out->rest[n].which = b.which;
            out->rest[n].moves = b.pad != 0;
            out->rest[n].speed = speed;
            out->rest[n].push = push;
        }
    }
}

/* The key of the zone in the middle of the scene that holds the body `which` of `object`; 0: none, or no shared key. */
static uint64_t own_snap_body_zone(const unsigned char *object, uint32_t which) {
    const unsigned char *record = NULL, *scene = NULL, *zone = NULL;
    uint64_t runtime = 0;
    return join_read(object + JOIN_BODY_RECORD + which * 8u, &record, 8) && record &&
                           join_read(record + X4_OFF_PHYSICS_BODY_RECORD_SCENE, &scene, 8) && scene &&
                           x4_physics_scene_read_anchor_at(scene, &zone, 8) && zone &&
                           join_read(zone + OWN_SNAP_RUNTIME_OFFSET, &runtime, 8)
                   ? world_identity_portable(runtime)
                   : 0;
}

/* The bodies of the objects of `t`. 0: no memory. */
static int own_snap_bodies_of(const join_tables *t, own_snap_body_sums *out) {
    join_tables own;
    uint32_t room = 0;
    int ok = 1;
    memset(&own, 0, sizeof(own));
    memset(out, 0, sizeof(*out));
    for (uint32_t i = 0; ok && i < t->nids; i++) {
        unsigned char *const object = join_object(t->ids[i].runtime);
        const uint32_t from = own.nbody;
        if (!object || !own_snap_is_class(object, X4_CLASS_ID_DESTRUCTIBLE)) {
            continue;
        }
        ok = join_capture_body(&own, object, t->ids[i].portable, &room);
        for (uint32_t k = from; ok && k < own.nbody; k++) {
            own_snap_body_add(&own.body[k], own_snap_body_zone(object, own.body[k].which), out);
        }
    }
    join_tables_free(&own);
    return ok;
}

/* " bodies=<all>/<moving> bodz= bodp= bodv= bodi= bodt=<sums> bods=<a digit for each rest>", " bodw0= bodw1="
 * with three digits of the speeds alone, and " bodr=" those that came nowhere, to the end of `row`. */
static void own_snap_bodies_put(const join_tables *t, char *row, size_t size) {
    static const char *const names[OWN_SNAP_BODY_PIECES] = {"bodz", "bodp", "bodv", "bodi", "bodt"};
    own_snap_body_sums all;
    size_t used = strlen(row);
    if (!own_snap_bodies_of(t, &all)) {
        return;
    }
    snprintf(row + used, size - used, " bodies=%u/%u", all.all, all.moving);
    for (unsigned i = 0; i < OWN_SNAP_BODY_PIECES; i++) {
        own_snap_sum_put(row, size, names[i], all.sums[i]);
    }
    used = strlen(row);
    snprintf(row + used, size - used, " bods=");
    for (unsigned i = 0; i < OWN_SNAP_BODY_MARKS; i++) {
        used = strlen(row);
        snprintf(row + used, size - used, "%x", (unsigned)(own_snap_fold(all.marks[i]) & 15u));
    }
    for (unsigned by = 0; by < 2u; by++) { /* three digits for each rest */
        used = strlen(row);
        snprintf(row + used, size - used, " bodw%u=", by);
        for (unsigned i = 0; i < OWN_SNAP_BODY_MARKS; i++) {
            used = strlen(row);
            snprintf(row + used, size - used, "%03x", (unsigned)(own_snap_fold(all.speeds[by][i]) & 0xfffu));
        }
    }
    used = strlen(row);
    snprintf(row + used, size - used, " bodr=%u", all.rests);
    for (uint32_t i = 0; i < all.rests && i < OWN_SNAP_BODY_RESTS; i++) {
        used = strlen(row);
        snprintf(row + used, size - used, ",%llx.%u%s:%x:%x", (unsigned long long)all.rest[i].key,
                 all.rest[i].which, all.rest[i].moves ? "m" : "", all.rest[i].speed, all.rest[i].push);
    }
}
#endif

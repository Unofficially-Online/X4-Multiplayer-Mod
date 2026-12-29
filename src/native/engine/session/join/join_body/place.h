/* Join body: the places alone, before the shapes are refreshed. C in both builds. Included by
 * session/join/join_world/capture/bodies_agents.h after session/join/join_body.h. */

/* A body has a box in the world, and the scene's tree finds by it who may touch it and what a shot may hit. X4 makes the
 * box when it sets a body's place and when its shape has changed (0x14061e0), not when we write the place. So the
 * session's places are written here first: the forced refresh of every shape that follows (join_shape_hold_admit) then
 * makes the boxes where the session has them, and join_admit_body, last, writes what the refresh moved. Before 25 Dec the
 * boxes of step T+1 stood where the joiner's load had put the bodies.
 * A gate's trigger, the thin disc that takes a ship through, is a body beside these three. X4 makes it where it makes the
 * gate's own (0x64fd10) and never moves it, so it goes with the gate: a disc that stood exactly where the gate stood stands
 * there afterwards. Any other body beside them stays.
 * Crash note JOIN_BODY_PLACE: by record number (0, 1, 2) the bodies found, those that stood elsewhere, and the farthest
 * in metres; discs: the triggers that went with their gates.
 * JOIN_BODY_FAR, up to JOIN_BODY_FAR_ROWS: who was a metre or more off, where it stood and where it was put,
 * what it is in here (its parent, a ship's zone) and its attention here. */
#define JOIN_BODY_FAR_ROWS 8u
#define JOIN_BODY_TRIGGER 0x410u /* U::TriggerObject: its trigger's record */
static unsigned join_body_discs; /* the last call's */
/* The body of an object's trigger, in the scene of the record given; NULL when there is none. join_body_locate's checks. */
static unsigned char *join_body_disc(unsigned char *object, const unsigned char *record) {
    unsigned char *r, *own, *scene, *there, *system, *locks, *manager, **bodies, *b, *back;
    uint32_t id, actual;
    uint64_t count;
    if (!join_read(object + JOIN_BODY_TRIGGER, &r, 8) || !r || !join_read(r, &own, 8) || own != object ||
        !join_read(r + 0x18, &scene, 8) || !scene || !join_read(record + 0x18, &there, 8) || scene != there ||
        !join_read(r + 0x10, &own, 8) || !own || !join_read(own + 8, &id, 4) || id == 0xffffffffu ||
        !join_read(scene + 0x20, &system, 8) || !system || !join_read(system + 0x1b8, &locks, 8) || !locks ||
        !join_read(locks + 8, &manager, 8) || !manager || !join_read(manager, &count, 8) || count > 0x800000u ||
        (id & 0x7fffffu) >= count || !join_read(manager + 0x10, &bodies, 8) || !bodies ||
        !join_read(bodies + (id & 0x7fffffu), &b, 8) || !b || ((uintptr_t)b & 1u) || !join_read(b + 0x70, &actual, 4) ||
        actual != id || !join_read(b + 0x50, &back, 8) || back != r) {
        return NULL;
    }
    return b;
}
static float join_body_place_one(unsigned char *object, const join_body_rec *r) {
    unsigned char *record, *body, *motion, *disc, stood[32], beside[32];
    float was[4], to[4];
    if (!object || !join_body_locate(object, r->which, &record, &body, &motion) || !motion != !r->pad ||
        !join_read(body, stood, sizeof(stood))) {
        return -1.0f;
    }
    if (!r->which && memcmp(stood, r->pose, 32) != 0 && (disc = join_body_disc(object, record)) != NULL &&
        join_read(disc, beside, sizeof(beside)) && !memcmp(beside, stood, 12) && !memcmp(beside + 16, stood + 16, 16)) {
        memcpy(disc, r->pose, 32);
        ++join_body_discs;
    }
    memcpy(was, stood, sizeof(was));
    memcpy(to, r->pose, sizeof(to));
    memcpy(body, r->pose, 32);
    const float x = to[0] - was[0], y = to[1] - was[1], z = to[2] - was[2];
    return sqrtf(x * x + y * y + z * z);
}
/* Where a body stands now; 0: it has none. */
static int join_body_stands(unsigned char *object, uint32_t which, float *at) {
    unsigned char *record, *body, *motion;
    return object && join_body_locate(object, which, &record, &body, &motion) && join_read(body, at, 12);
}
static void join_body_far(uint64_t tick, const join_body_rec *r, unsigned char *object, const float *was,
                          float d) {
    unsigned char *parent = NULL;
    uint64_t runtime = 0;
    unsigned klass = 0;
    uint32_t level = 0;
    float to[3];
    char row[260];
    memcpy(to, r->pose, sizeof(to));
    if (join_read(object + JOIN_PARENT, &parent, 8) && parent) {
        (void)join_read(parent + 8, &runtime, 8);
    }
    (void)join_read(object + JOIN_ATTENTION, &level, 4);
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_BODY_FAR tick=%llu body=%llx.%u metres=%.3f "
                           "was=%.3f,%.3f,%.3f put=%.3f,%.3f,%.3f in=%llx level=%u\r\n",
                           (unsigned long long)tick, (unsigned long long)r->portable, r->which, (double)d,
                           (double)was[0], (double)was[1], (double)was[2], (double)to[0], (double)to[1],
                           (double)to[2], (unsigned long long)(runtime ? join_key(runtime, &klass) : 0),
                           level);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
static void join_body_place(const join_tables *s, const join_tables *mine) {
    unsigned found[JOIN_BODY_RECORDS] = {0}, moved[JOIN_BODY_RECORDS] = {0};
    float most[JOIN_BODY_RECORDS] = {0};
    char row[260];
    unsigned told = 0;
    join_body_discs = 0;
    for (uint32_t i = 0; i < s->nbody; i++) {
        const join_body_rec *r = &s->body[i];
        unsigned char *object = join_object(join_runtime_of(mine, r->portable));
        float was[3] = {0};
        const int stood = r->which < JOIN_BODY_RECORDS && join_body_stands(object, r->which, was);
        const float d = r->which < JOIN_BODY_RECORDS ? join_body_place_one(object, r) : -1.0f;
        if (stood && d >= 1.0f && told < JOIN_BODY_FAR_ROWS) {
            ++told;
            join_body_far(s->gate.tick, r, object, was, d);
        }
        if (d >= 0.0f) {
            ++found[r->which];
            moved[r->which] += d > 0.0f;
            most[r->which] = d > most[r->which] ? d : most[r->which];
        }
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_BODY_PLACE tick=%llu found=%u:%u:%u moved=%u:%u:%u "
                           "far=%.6f:%.6f:%.6f discs=%u\r\n",
                           (unsigned long long)s->gate.tick, found[0], found[1], found[2], moved[0], moved[1],
                           moved[2], (double)most[0], (double)most[1], (double)most[2],
                           join_body_discs);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}

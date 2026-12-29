/* Join body: the session's physics bodies of destructible objects, written onto a joiner's bodies.
 * A body the joiner's load made sits where the object was at the load, not where the session moved it.
 * The saver records each body's pose, motion, step transforms and sensor bit; the joiner writes what differs.
 * Turn on: always with a hot join (package version 13). native_gate_join_body_make is a join default.
 * Limits: a body the joiner lacks keeps X4's own state, its sensor bit too.
 * History: docs/native/history/join_body.md */

#ifndef X4MP_RUST_JOIN_BODY /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each U::Destructible with an XPhys record gives one BODY record per record (0, 1, 2), sorted by portable ID.
 * The body is found by the same chain as determinism/physics/body.h body_state, its ID and user data checked.
 * The admission finds each body the same way on the joiner and writes pose, motion and transforms where they
 * differ. A body the joiner has not made yet gets its object named for the ID allocator instead. */

/* Entry points.
 *   join_capture_body(t, object, id, cap)   session/join/join_world.h, the saver's world walk: an object's
 *                                           records
 *   join_body_sort(t)                       session/join/join_world.h, after the walk
 *   join_admit_body(s, mine)                session/join/join_world.h join_admit_world, last: the joiner's
 *                                           admission, main thread, no physics step running
 *   join_body_place(s, mine)                join_body/place.h, before the shapes are refreshed: the places alone
 *   join_body_make_on                       session/join/join_lua.h gate.join_body_make(on) */

/* Switches and status (join defaults: tools/dev/native_gate_join_overlays.py JOIN_DEFAULT_ON).
 *   native_gate_join_body_make   on with joinable slots: name a missing body's object for the ID allocator
 *   Status: the JOIN status fields body=written:equal:pose:motion:record:missing:shape, body_cap=,
 *   body_sensor= (sensor bits written) and body_make= (session/join/join.h). */

#include "session/join/join_body/types.h"
#include "session/join/join_body/c_shared.h"

/* ---- State (main thread: the saver's walk and the joiner's admission) ---- */

/* The admission's counts. */
static uint64_t join_body_written, join_body_equal, join_body_pose, join_body_motion, join_body_record,
        join_body_missing, join_body_shape, join_body_sensor;
static uint32_t join_body_cap; /* records the saver captured */

/* ---- Finding a body ---- */

/* The Jolt body of an object's record `which`: 1 with the record, the body and its motion properties (NULL: a static body); 0 no
 * record (or none valid). */
static int join_body_locate(unsigned char *object, unsigned which, unsigned char **record,
                            unsigned char **body, unsigned char **motion) {
    unsigned char *r, *xbody, *scene, *system, *iface, *manager, *bodies, *b, *m;
    void *owner, *userdata;
    uint32_t id, actual;
    uint64_t count;
    if (which >= JOIN_BODY_RECORDS || !join_read(object + JOIN_BODY_RECORD + which * 8u, &r, 8) || !r) {
        return 0;
    }
    if (!join_read(r, &owner, 8) || owner != object || !join_read(r + 0x10, &xbody, 8) || !xbody ||
        !join_read(xbody + 8, &id, 4) || id == 0xffffffffu || !join_read(r + 0x18, &scene, 8) || !scene ||
        !join_read(scene + 0x20, &system, 8) || !system || !join_read(system + 0x1b8, &iface, 8) || !iface ||
        !join_read(iface + 8, &manager, 8) || !manager || !join_read(manager, &count, 8) ||
        (id & 0x7fffffu) >= count || count > 0x800000u || !join_read(manager + 0x10, &bodies, 8) || !bodies ||
        !join_read(bodies + (id & 0x7fffffu) * 8u, &b, 8) || !b || ((uintptr_t)b & 1u) ||
        !join_read(b + 0x70, &actual, 4) || actual != id || !join_read(b + 0x50, &userdata, 8) ||
        userdata != (void *)r || !join_read(b + 0x48, &m, 8)) {
        return 0;
    }
    *record = r;
    *body = b;
    *motion = m;
    return 1;
}

/* ---- Saver ---- */

/* One record: the pose, the first motion bytes (not the process-local indices after them), the transforms. */
static int join_body_read(unsigned char *object, unsigned which, uint64_t portable, join_body_rec *out) {
    unsigned char *record, *body, *motion, kind;
    if (!join_body_locate(object, which, &record, &body, &motion)) {
        return 0;
    }
    memset(out, 0, sizeof(*out));
    out->portable = portable;
    out->which = which;
    if (!join_read(record + 0x38, &out->flags, 4) || !join_read(body + X4_OFF_JOLT_BODY_FLAGS, &kind, 1)) {
        return 0;
    }
    out->flags = (out->flags & (JOIN_BODY_SENSOR - 1u)) | (kind & 1u) * JOIN_BODY_SENSOR;
    if (!join_read(body, out->pose, 32) ||
        !join_read(record + 0x40, out->pre, 32) || !join_read(record + 0x60, out->delta, 32)) {
        return 0;
    }
    if (motion && !join_read(motion, out->motion, JOIN_BODY_MOTION_BYTES)) {
        return 0;
    }
    out->pad = motion ? 1u : 0u; /* 1: a moving body (the motion properties were read) */
    return 1;
}
static int join_body_cmp(const void *a, const void *b) {
    const join_body_rec *x = a, *y = b;
    return x->portable != y->portable ? (x->portable < y->portable ? -1 : 1)
           : x->which != y->which     ? (x->which < y->which ? -1 : 1)
                                      : 0;
}
/* Capture, inside the world loop: an object with a hull (U::Destructible). */
static int join_capture_body(join_tables *t, unsigned char *object, uint64_t portable, uint32_t *cap) {
    for (unsigned which = 0; which < JOIN_BODY_RECORDS; which++) {
        join_body_rec r;
        if (!join_body_read(object, which, portable, &r)) {
            continue;
        }
        if (!JOIN_PUSH(t->body, t->nbody, *cap, r)) {
            return join_note("memory");
        }
    }
    return 1;
}
static int join_body_sort(join_tables *t) {
    if (t->nbody) {
        qsort(t->body, t->nbody, sizeof(*t->body), join_body_cmp);
    }
    for (uint32_t i = 1; i < t->nbody; i++) {
        if (!join_body_cmp(&t->body[i], &t->body[i - 1])) {
            return join_note("body_duplicate,id=%llx", (unsigned long long)t->body[i].portable);
        }
    }
    join_body_cap = t->nbody;
    return 1;
}

/* ---- Bodies not made yet ---- */

/* X4 makes the bodies later, in the joiner's first step: their IDs then go off the shared route
 * (determinism/creation/runtime_ids.h rid_body_route). Calling X4's maker at the admission makes nothing. */
static int join_body_make_on;
static uint64_t join_body_named; /* objects named for the allocator at the last admission */
static void join_body_make(unsigned char *object) {
    if (join_body_make_on && object && rid_body_add(object)) {
        ++join_body_named;
    }
}

/* ---- Joiner ---- */

/* A ship that docks touches others without an answer (order.dock.xml: disable_collision_response): Jolt's sensor
 * bit, in no save. 1: `body` had it otherwise than the session's. */
static int join_body_touch(unsigned char *body, uint32_t own, uint32_t session) {
    if (!((own ^ session) & JOIN_BODY_SENSOR)) {
        return 0;
    }
    body[X4_OFF_JOLT_BODY_FLAGS] ^= 1u;
    ++join_body_sensor;
    return 1;
}

/* Admission: the session's body states on the joiner's bodies. */
static void join_admit_body(const join_tables *s, const join_tables *mine) {
    unsigned rows = 0;
    join_body_named = 0;
    rid_body_clear();
    for (uint32_t i = 0; i < s->nbody; i++) {
        const join_body_rec *r = &s->body[i];
        unsigned char *object = join_object(join_runtime_of(mine, r->portable));
        unsigned char *record, *body, *motion;
        if (!object || !join_body_locate(object, r->which, &record, &body, &motion)) {
            ++join_body_missing;
            if (r->which < JOIN_BODY_MADE) {
                join_body_make(object);
            }
            join_world_row(&rows, "body side=session id=%016llx which=%u why=missing",
                           (unsigned long long)r->portable, r->which);
            continue;
        }
        if (!motion != !r->pad) {
            ++join_body_shape;
            join_world_row(&rows, "body side=joiner id=%016llx which=%u why=motion joiner=%d session=%u",
                           (unsigned long long)r->portable, r->which, motion != NULL, r->pad);
            continue;
        }
        join_body_rec own;
        if (!join_body_read(object, r->which, r->portable, &own)) {
            ++join_body_missing;
            continue;
        }
        int changed = join_body_touch(body, own.flags, r->flags);
        if (memcmp(own.pose, r->pose, 32)) {
            memcpy(body, r->pose, 32);
            ++join_body_pose;
            changed = 1;
        }
        if (motion && memcmp(own.motion, r->motion, JOIN_BODY_MOTION_BYTES)) {
            memcpy(motion, r->motion, JOIN_BODY_MOTION_BYTES);
            ++join_body_motion;
            changed = 1;
        }
        if (memcmp(own.pre, r->pre, 32) || memcmp(own.delta, r->delta, 32)) {
            memcpy(record + 0x40, r->pre, 32);
            memcpy(record + 0x60, r->delta, 32);
            ++join_body_record;
            changed = 1;
        }
        if (changed) {
            ++join_body_written;
            join_world_row(&rows,
                           "body side=joiner id=%016llx which=%u why=written pose=%d motion=%d record=%d "
                           "sensor=%d",
                           (unsigned long long)r->portable, r->which, memcmp(own.pose, r->pose, 32) != 0,
                           motion && memcmp(own.motion, r->motion, JOIN_BODY_MOTION_BYTES),
                           memcmp(own.pre, r->pre, 32) || memcmp(own.delta, r->delta, 32),
                           ((own.flags ^ r->flags) & JOIN_BODY_SENSOR) != 0);
        } else {
            ++join_body_equal;
        }
    }
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "session/join/join_body/rust_check.h"
#endif
#else
#include "session/join/join_body/rust.h"
#endif

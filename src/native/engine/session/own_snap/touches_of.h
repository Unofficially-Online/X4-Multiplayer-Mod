#ifndef OWN_SNAP_TOUCHES_OF_H
#define OWN_SNAP_TOUCHES_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What the physics keeps of ships that touch, behind a hand-over ----
 * session/join/join/contacts.h says what that is: how hard each two bodies pushed in the last step, how each two lay to each
 * other, and X4's own record of every two ships that touch, with an end time past which it puts one of the two elsewhere. The
 * PC that worked a sector out has all that of its ships, and no other PC has. What to do about it, and when, stands in
 * perf/sector_owner/touches.rs. Included by own_snap.h. */

/* perf/sector_owner/touches.rs Touch: a record as it was before it was forgotten */
typedef struct {
    uint64_t ship[2]; /* the runtime IDs, in X4's order */
    double left; /* the seconds it had still to go */
} own_snap_touch;
/* and Forgot: */
typedef struct {
    uint64_t pushes; /* so many points were pushed */
    uint64_t touches; /* records of these ships, those without room in `to` too */
    uint64_t odd; /* something is not as we know it. Must stay 0 */
    uint64_t ours; /* bodies that touched in the scenes that are ours */
} own_snap_forgot;
/* and Doors: what it does stands there */
typedef struct {
    uint32_t (*forget)(const uint64_t *runtimes, size_t count, own_snap_touch *to, uint32_t room,
                       own_snap_forgot *forgot);
} own_snap_touch_doors;
extern void x4sown_touches_by(const own_snap_touch_doors *doors);

static int own_snap_touch_is_of(uint64_t id, const uint64_t *runtimes, size_t count) {
    for (size_t i = 0; i < count; i++) {
        if (runtimes[i] == id) {
            return 1;
        }
    }
    return 0;
}
/* X4's three physics scenes, and behind them ours: every sector with another player in it lies in one of those
 * (determinism/attention/view_scenes.h). */
enum { OWN_SNAP_TOUCH_X4S = 3, OWN_SNAP_TOUCH_SCENES = OWN_SNAP_TOUCH_X4S + VSC_EXTRA };
/* The physics of scene `s`; null: there is none. */
static unsigned char *own_snap_touch_system(unsigned s) {
    unsigned char *scene, *system = NULL;
    if (s < OWN_SNAP_TOUCH_X4S) {
        return join_contact_system(s);
    }
    scene = vsc_extra[s - OWN_SNAP_TOUCH_X4S];
    return scene && join_read(scene + X4_OFF_PHYSICS_SCENE_SYSTEM, &system, 8) ? system : NULL;
}
/* Between two steps, every PC in the same one: all pushes and all pairs' poses go, in every place, and of X4's records those of
 * the `count` objects with these `runtimes`. How many of the records stand in `to`. */
static uint32_t own_snap_touches_forget(const uint64_t *runtimes, size_t count, own_snap_touch *to, uint32_t room,
                                        own_snap_forgot *forgot) {
    join_contact_counts c = {0};
    uint32_t named = 0;
    uint64_t touches = 0, ours = 0;
    for (unsigned s = 0; s < OWN_SNAP_TOUCH_SCENES; s++) {
        unsigned char *const system = own_snap_touch_system(s);
        const uint32_t before = c.touches;
        join_stuck_walk w;
        if (!system) {
            continue;
        }
        join_contact_scene(system, &c);
        ours += s < OWN_SNAP_TOUCH_X4S ? 0 : c.touches - before;
        if (!join_stuck_begin(&w, system)) {
            ++c.odd;
            continue;
        }
        while (join_stuck_next(&w)) {
            own_snap_touch own;
            own.left = join_stuck_of(&w, own.ship);
            if (!own_snap_touch_is_of(own.ship[0], runtimes, count) &&
                !own_snap_touch_is_of(own.ship[1], runtimes, count)) {
                continue;
            }
            join_stuck_anew(&w);
            ++touches;
            if (named < room) {
                to[named++] = own;
            }
        }
        c.odd += w.seen != w.count;
    }
    forgot->pushes = c.pushes;
    forgot->touches = touches;
    forgot->odd = c.odd;
    forgot->ours = ours;
    return named;
}
#endif
#endif

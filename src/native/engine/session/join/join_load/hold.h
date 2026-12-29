/* Join part: what X4's load and loading frames change near the host on a joiner alone, left out until the
 * admission. Included by session/join/join.h only. */

/* A load brings the attention of the player's sector up anew, and X4's loading frames step the world around
 * the one camera. For the session both lie far behind. MEASURED with the host at a station's dock
 * (late-walk-0295z and late-dockseat-0295z, 27 Dec), on the joiner alone:
 *
 * Four advertising signs. A highway that comes to level 5 puts up its signs when it has none. The session's
 * highways there had none and stayed so; those it has are in the save. The call is left out from the load to
 * the admission: every client puts up signs alike from T+1 on.
 *
 * Three asteroids of 166 out of the world, and 157 without their resource area. In the player's sector alone
 * the import puts every saved object of a region into its field's list, and destroys the one whose place no
 * cell of the store holds. A load makes the cells around player 1 alone, only as wide as objects are made;
 * the session keeps an object farther out, and near every player. An object in a list has its field already,
 * so the package's field and area (SPWN) were not written to it. This pass is left out: the player's sector
 * comes in as every other one does, its objects in the world and in no list, and the admission gives the
 * lists, the fields and the areas from the package (FOBJ, SPWN). A region's step takes objects out as well,
 * by the camera and the levels of the loading frames, so no region steps before the admission
 * (determinism/random/region_rng/hold.h).
 *
 * The mining nodes of the asteroids beside player 1, which the session has taken off for the join: none is
 * made before the admission (x4/physics/mining_nodes.h).
 *
 * With native_gate_join_shape_hold, as the holds every client has. Crash note JOIN_LOAD_HOLD at the end: the
 * regions' steps left out, the objects the session's regions had waiting; signs=1, objects=1: X4's call was
 * left out; nodes: how often an asteroid was told that nobody pilots. */
typedef struct {
    x4_patch_site signs, objects;
} join_load_state;
static join_load_state *join_load_held(void) {
    static join_load_state state;
    return &state;
}
static void join_load_skip(x4_patch_site *site, const x4_site *call) {
    x4_patch_aim_no_call(site, call, "join_load");
    if (site->aimed && x4_patch_state(site) == X4_PATCH_X4) {
        x4_patch_install(site);
    }
}
/* The package is read and X4's load comes next. */
static void join_load_hold(void) {
    static const x4_site signs = {.rva = X4_RVA_HIGHWAY_ATTENTION_MAKE_SIGNS_CALL,
                                  .target = X4_RVA_HIGHWAY_MAKE_SIGNS,
                                  .kind = X4_SITE_CALL};
    static const x4_site objects = {.rva = X4_RVA_REGION_IMPORT_OBJECTS_CALL,
                                    .target = X4_RVA_REGION_IMPORT_OBJECTS,
                                    .kind = X4_SITE_CALL};
    if (join_shape_hold_on) {
        InterlockedExchange64(&region_rest()->steps, 0);
        InterlockedExchange(&region_rest()->on, 1);
        join_load_skip(&join_load_held()->signs, &signs);
        join_load_skip(&join_load_held()->objects, &objects);
        (void)mnode_arm();
    }
}
/* X4's own again: at the gate's stop, and at the admission behind the last level it writes. */
static void join_load_release(void) {
    join_load_state *held = join_load_held();
    InterlockedExchange(&region_rest()->on, 0);
    if (held->signs.installed) {
        x4_patch_restore(&held->signs);
    }
    if (held->objects.installed) {
        x4_patch_restore(&held->objects);
    }
}
static void join_load_admit(uint64_t tick) {
    join_load_state *held = join_load_held();
    char row[200];
    unsigned waiting = 0;
    if (!InterlockedCompareExchange(&region_rest()->on, 0, 0)) {
        return;
    }
    const int signs = held->signs.installed, objects = held->objects.installed;
    join_load_release();
    for (uint32_t i = 0; i < join_rx.t.nfobj; i++) {
        waiting += join_rx.t.fobj[i].field == JOIN_FOBJ_WAITING;
    }
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_LOAD_HOLD tick=%llu regions=%lld waiting=%u signs=%d "
                           "objects=%d back=%d nodes=%lld\r\n",
                           (unsigned long long)tick, (long long)region_rest()->steps, waiting, signs, objects,
                           !held->signs.installed && !held->objects.installed, (long long)mnode_self()->held);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}

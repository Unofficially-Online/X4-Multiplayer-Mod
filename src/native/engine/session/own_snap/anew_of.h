#ifndef OWN_SNAP_ANEW_OF_H
#define OWN_SNAP_ANEW_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- A way around others, worked out before, goes ----
 * A ship flown by X4's steering model may have a short way around what is near it, worked out beside the step. No turn and no
 * record tells it, and the looks do not see it: at the opening of a sector, at a crossing and at one ship put once more each
 * PC would fly by its own (READING; no game has shown it). A late join has the same hole and fills it (join_world/avoidance.h,
 * SJOB): a way that is ready is given back unread. The same is done here (sector_owner/anew.rs, which has the rest of what an
 * autopilot keeps of those around it).
 * The model's list of them is not touched: the radars begin anew in the same step with a last look at -1, and X4 keeps a list
 * whose time is the same as the radar's (0xeaf89d).
 * A long way that a ship on a spline has asked X4's calculator for is called back: a sector's last turn is written by its owner
 * alone, whose own question was then answered behind the hand-over on that PC and on no other (bends_of.h has it for a ship that
 * crosses or is put once more). MEASURED in docks09-land2: sown_an_asks 1 | 0 at a hand-over. The ship flies the way it has
 * meanwhile; when the sector opens the pilots begin anew and ask again.
 * Included by own_snap.h, after bends_of.h. */

/* What was found for one autopilot (sector_owner/anew.rs): a way was given back; one is there still, for it was not ready; it
 * asked for a long one, which is not answered yet; that was called back. */
enum { OWN_SNAP_ANEW_BACK = 1, OWN_SNAP_ANEW_LEFT = 2, OWN_SNAP_ANEW_ASKS = 4, OWN_SNAP_ANEW_CALLED = 8 };

/* What `model` has asked is called back; 0: this is not X4's function for it. */
static int own_snap_anew_call_back_x4(unsigned char *model) {
    unsigned char *const call_back = X4P(OWN_SNAP_BENDS_CALL_BACK);
    uint64_t is[3];
    if (!join_read(call_back, is, sizeof(is)) || memcmp(is, own_snap_bends_begin[1], sizeof(is))) {
        return 0;
    }
    ((own_snap_bends_fn)(void *)call_back)(model);
    return 1;
}
/* As a test replaces it. */
static int (*own_snap_anew_call_back)(unsigned char *) = own_snap_anew_call_back_x4;

static uint32_t own_snap_agent_anew(uintptr_t at) {
    unsigned char *const agent = (unsigned char *)at, *model = NULL;
    const uint64_t ways = join_sjob_dropped;
    uintptr_t way = 0;
    uint64_t asks = 0;
    if (!join_avdc_model(agent, 2, NULL) || !join_read(agent + JOIN_AGENT_MODEL, &model, 8)) {
        return 0;
    }
    const int steers = own_snap_model_here(agent) == JOIN_STEER_VTABLE;
    const int left = steers && join_read(model + JOIN_SJOB_AT, &way, 8) && way;
    const int waits = !steers && join_read(model + JOIN_QUESTION_COUNT, &asks, 8) && asks;
    const int called = waits && own_snap_anew_call_back(model);
    return (join_sjob_dropped != ways ? OWN_SNAP_ANEW_BACK : 0u) | (left ? OWN_SNAP_ANEW_LEFT : 0u) |
           (waits ? OWN_SNAP_ANEW_ASKS : 0u) | (called ? OWN_SNAP_ANEW_CALLED : 0u);
}
#endif
#endif

#ifndef OWN_SNAP_POWERS_OF_H
#define OWN_SNAP_POWERS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- What a ship can fly, worked out once more behind its crossing ----
 * X4 works out what a ship can fly (what its engines give it at its speed, and how far it takes to stop) every 8 to 10 s, and
 * whenever it comes into another space. At a crossing that is in the middle of the change: the ship says its speed from what its
 * controller keeps until X4 has carried out what it told the autopilot (perf/sector_owner/carried.rs), and that is each
 * PC's own: the controller may just have been made, for a ship that lay in a dock here still, or be a player's. MEASURED (kits
 * 0510 to 0512, 55,703 crossings), engines, place and speed alike on both PCs right behind the crossing: five ships could not
 * get any faster, each on one PC alone, 98c00 in line-late-0511, step 2,689, among them, and four of the five had lain in a dock
 * there; b4c3d, out of a dock there too, had other accelerations in three games; and player 1's ship, 92dab, was worked out at
 * another speed in near11-meet-2, step 2,203, and took another way to stop for more than 130 steps, until X4 did it anew. That
 * what the controllers keep is the reason is READ in X4 and not seen in a game.
 * So when nothing waits for the ship any longer every PC has X4's own function do it once more, in the same step, and the three
 * places the autopilot has it in are that. The thread's random word is as before.
 * Included by own_snap.h, after solvers_of.h. */
#define OWN_SNAP_POWERS X4_RVA_NAVIGATION_CONTROLLER_UPDATE_ENGINE_PARAMETERS
typedef void (*own_snap_powers_fn)(void *controller, void *slot, char of_the_engines_alone);

static int own_snap_powers_x4(unsigned char *controller, unsigned char *slot) {
    static const unsigned char begins[15] = {0x48, 0x8b, 0xc4, 0x55, 0x53, 0x56, 0x57, 0x41,
                                             0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57};
    unsigned char code[sizeof(begins)];
    uint64_t *const word = own_snap_thread_word();
    /* its middle has stubs of ours (determinism/float), so only how it begins is looked at */
    if (!word || !join_read(X4P(OWN_SNAP_POWERS), code, sizeof(code)) || memcmp(code, begins, sizeof(code))) {
        return 0;
    }
    const uint64_t before = *word;
    ((own_snap_powers_fn)(void *)X4P(OWN_SNAP_POWERS))(controller, slot, 0);
    *word = before;
    return 1;
}
static int (*own_snap_powers_make)(unsigned char *, unsigned char *) = own_snap_powers_x4; /* a test has its own */

/* For the row of the crossing: the ship, and which 16 bytes of what its autopilot goes by became others, a bit each. */
static struct {
    uint64_t key;
    uint32_t others;
} own_snap_powers_were;

/* What the autopilot `agent` of the ship `key` goes by; 0: it cannot be read. */
static int own_snap_powers_of(const unsigned char *agent, uint64_t key, join_param_rec *out) {
    uint32_t cap = 0;
    join_tables t;
    memset(&t, 0, sizeof(t));
    const int ok = join_capture_param(&t, agent, key, &cap) && t.nparam == 1;
    if (ok) {
        *out = t.param[0];
    }
    join_tables_free(&t);
    return ok;
}
/* The ship `runtime` has crossed and nothing waits for it any longer: what it can fly is worked out once more, and `sums` are a
 * number of it before and one now. 1: it was something else here, 0: the same, -1: nothing here steers it, -2: X4 has it
 * otherwise. */
static int32_t own_snap_ship_powers(uint64_t runtime, uint64_t *sums) {
    unsigned char *const ship = join_object(runtime), *controller = NULL;
    unsigned char *const agent = ship ? join_nav_agent(ship) : NULL;
    const uint64_t key = world_identity_portable(runtime);
    uint32_t reads = 2, writes = 2;
    unsigned char slot[JOIN_PARAM_SPAN];
    join_param_rec was, is;
    memset(&own_snap_powers_were, 0, sizeof(own_snap_powers_were));
    sums[0] = sums[1] = 0;
    if (!agent) {
        return -1;
    }
    if (!join_read(ship + JOIN_CONTROLLER, &controller, 8) || !controller ||
        !join_read(X4P(JOIN_PARAM_READ_INDEX), &reads, 4) || !join_read(X4P(JOIN_PARAM_WRITE_INDEX), &writes, 4) ||
        reads > 1u || writes > 1u || reads == writes || !own_snap_powers_of(agent, key, &was) ||
        !own_snap_powers_make(controller, agent + writes * JOIN_PARAM_STRIDE) ||
        !join_read(agent + writes * JOIN_PARAM_STRIDE, slot, sizeof(slot))) {
        return -2;
    }
    /* it says whether they were others, not whether they are written: each place is put, whatever the first was */
    join_poke((uintptr_t)agent + reads * JOIN_PARAM_STRIDE, slot, sizeof(slot));
    join_poke((uintptr_t)agent + JOIN_PARAM_OWN, slot, sizeof(slot));
    if (!own_snap_powers_of(agent, key, &is)) {
        return -2;
    }
    /* the third is what the autopilot goes by in this step; when it was worked out is no difference */
    memcpy(was.slot[2] + JOIN_PARAMB_TIME, is.slot[2] + JOIN_PARAMB_TIME, 8);
    for (unsigned i = 0; i < JOIN_PARAM_SLOT / 16u; i++) {
        own_snap_powers_were.others |= (uint32_t)(memcmp(was.slot[2] + 16u * i, is.slot[2] + 16u * i, 16) != 0) << i;
    }
    own_snap_powers_were.key = key;
    sums[0] = own_snap_bytes(was.slot[2], JOIN_PARAM_SLOT, key);
    sums[1] = own_snap_bytes(is.slot[2], JOIN_PARAM_SLOT, key);
    return own_snap_powers_were.others != 0;
}
/* Into the ship's row: " anew=" and which became others. */
static void own_snap_powers_row(uint64_t key, char *text, size_t room) {
    if (own_snap_powers_were.others && own_snap_powers_were.key == key) {
        const size_t used = strlen(text);
        snprintf(text + used, room - used, " anew=%06x", own_snap_powers_were.others);
    }
}
#endif
#endif

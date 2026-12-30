/* Pilot slots, part: the whole state of the slots, in the C build's order of definition (C in both builds:
 * about 20 modules, the naked thunks and the tests read pslots / pslot_* by name; the Rust parts reach it
 * through their imports), and where P_k is by its upward pointer. */

static pslot_fns pslot_fn;
/* Where P_k is by its upward pointer: its seat's room, or the room a walking slot went to. */
static unsigned char *pslot_at(const pslot_slot *s) {
    return s->walk_room ? s->walk_room : s->room;
}

/* ---- The slots ---- */

/* [k] for slot k = 2..N (frame thread; counters Interlocked; vt read by X4 on any thread). */
static pslot_slot pslots[PILOT_SLOTS + 1];
/* Slot k (2..N) sits at the controls of `ship`: not on foot, not at another post. World state, the same on every
 * client at a step. */
static int pslot_at_helm(unsigned k, const unsigned char *ship) {
    return ship && k >= 2 && k <= PILOT_SLOTS && pslots[k].seated && !pslots[k].walking && !pslots[k].at_post &&
           pslots[k].ship == ship;
}
/* Slot k (2..N) has left the controls of the ship it flew last: on foot, or at another post (world state). */
static int pslot_off_helm(unsigned k) {
    return k >= 2 && k <= PILOT_SLOTS && pslots[k].seated && (pslots[k].walking || pslots[k].at_post);
}
/* The slots' life (frame thread; arming on the UI thread before tick 1). */
static int pslot_armed, pslot_hook_installed, pslot_pins_checked;
static unsigned pslot_mask; /* slots 2..N (bit s-1), as pstk_slot_mask */
static const char *pslot_stage = "off", *pslot_why = "-";
static unsigned char *pslot_page, *pslot_p1; /* our near page; slot 1's player, the canonical one */
static unsigned char pslot_site_original[5], pslot_site_patched[5]; /* the call site's bytes */
static uint64_t pslot_update_tick, pslot_scope_hash; /* the last update's tick; the block's hash at entry */
static unsigned char pslot_g1; /* the canonical controller's predicate while a scope is open */
static volatile LONG64 pslot_updates, pslot_hook_calls;
static volatile LONG64 pslot_canonical_gone; /* entries while the latched canonical controller was gone */
/* Read and written by the naked thunks and routes: plain globals with fixed names. */
__attribute__((used)) static volatile LONG pslot_in_scope;
__attribute__((used)) static volatile LONG64 pslot_route_hits[3], pslot_getter_in[PSLOT_VT_SLOTS],
        pslot_getter_out[PSLOT_VT_SLOTS], pslot_getter_render[PSLOT_VT_SLOTS];
/* Who calls a stock entry outside the scope while simulating: a ring of (return address, slot)
 * written by the thunks, drained into a table every pass (PILOT_STOCK_CALLERS). */
__attribute__((used)) static struct {
    uint64_t address, slot;
} pslot_caller_ring[PSLOT_CALLER_RING];
__attribute__((used)) static volatile LONG pslot_caller_head;
static unsigned pslot_caller_tail, pslot_callers;
static struct {
    unsigned slot, rva;
    uint64_t count;
} pslot_caller_table[PSLOT_CALLER_TABLE];
static uint64_t pslot_caller_dropped;
/* X4's entries behind the thunks, and where the PlayerController branches go on (both read by the asm). */
__attribute__((used)) static void *pslot_getter_orig[PSLOT_VT_SLOTS];
__attribute__((used)) static void *pslot_player_resume[3];
static const unsigned pslot_routed[3] = {6, 7, 10}; /* the slots with a route */

/* ---- The runtime IDs each step that builds P_k took: how many, then each in its order (join_ranges.h) ---- */
static uint64_t pjoin_took[PILOT_SLOTS + 1][PJOIN_STEPS][1 + PJOIN_TOOK_MAX];
/* A joiner's loaded ship has the PlayerController X4's loader made: the seat adopts it (pilot_join). */
static int pslot_adopt;
static unsigned pjoin_adopted; /* bit k-1: slot k's seat adopted the loaded controller */

/* ---- The ship's pilot post: slot k's entry while its scope is open (pilot_post.h) ---- */
static struct {
    int post_on, vector_on;
    volatile LONG64 restored;
    unsigned pq_state[PILOT_SLOTS + 1], pq_miss[PILOT_SLOTS + 1];
    volatile LONG64 pq_checks[PILOT_SLOTS + 1];
} pslot_pilot;
#define pslot_pq_state pslot_pilot.pq_state
#define pslot_pq_miss pslot_pilot.pq_miss
#define pslot_pq_checks pslot_pilot.pq_checks
#define pslot_vector_on pslot_pilot.vector_on
#define pslot_vector_restored pslot_pilot.restored
#define pslot_post_on pslot_pilot.post_on /* native_gate_pilot_slots_post: 0 off, 1 in the scope, 2 'held' */
static unsigned char *volatile *pslot_post_cell[PILOT_SLOTS + 1]; /* the entry slot k wrote; NULL none */
static unsigned char *pslot_post_saved[PILOT_SLOTS + 1]; /* what the entry held before */
static volatile LONG64 pslot_post_swaps, pslot_post_same, pslot_post_taken, pslot_post_unreadable,
        pslot_post_lost;
/* Absent/recycled slot whose ship was destroyed before enroll_late: bit k-1 hands it to pilot_death's respawn
 * instead of stopping with 161 (absent_ship_lost) when pilot_death respawn is armed. */
static int pslot_respawn_armed;
static unsigned pslot_absent_lost_mask;
static volatile LONG64 pslot_post_held, pslot_post_dropped;

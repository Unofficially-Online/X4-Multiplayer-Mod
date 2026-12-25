/* Pilot slots, part: the slot scope's state (C in both builds: the status row, the hooks, the lifecycle and
 * the tests read it by name): the failed leave's check and its named whys, the walking bank's arming and
 * hash, the first stores, the take's input byte; the other modules' scope entries. The failure names' and
 * enter / leave's code: scope_store.h (C twin, C build only; Rust: scope.rs). */

/* ---- Failures ---- */

/* Which check the last pslot_leave failed (NULL: it passed); for the parent check, the parent's runtime ID
 * and the one the seat expects (pslot_at). A why that ends in "_leave" is named with it
 * ("drive_leave:parent"). The texts are kept for the session (the whys point at them). */
static const char *pslot_leave_last;
static uint64_t pslot_leave_parent_id, pslot_leave_at_id;
static unsigned pslot_leave_slot;
static volatile LONG64 pslot_leave_fails;
static volatile LONG64 pslot_leave_seatless; /* leaves of a P_k without a seat: none of the seat's checks */
#define PSLOT_LEAVE_NAMES 24u
static struct {
    const char *why, *check;
    char text[64];
} pslot_leave_names[PSLOT_LEAVE_NAMES];
static void (*pslot_moved_note)(unsigned k); /* pilot_teleport: the parent check failed, did X4 take P_k? */

/* ---- The store's state ---- */

/* Slot k's walking bank (pilot_foot_slots, native_gate_pilot_foot_slots): swapped with the scope too. */
static int pfslot_armed;
static void pfslot_bank_exchange(unsigned k);
static uint64_t pfslot_bank_hash_live(void);
static uint64_t pslot_bank_hash;

/* native_gate_pilot_first_stores: every client takes an absent slot's first store from the same canonical
 * block at the take (pslot_seat_all), and the saver carries every first store to a joiner. */
static int pslot_first_stores;
static LONG64 pslot_first_absent, pslot_take_flags;
/* A take holds the flight control byte the bank reset reads from this client's own input object at the slot's
 * own value, and puts it back after the take (pslot_seat_ship: with that option, and at every later seat). */
#define PSLOT_TAKE_INPUT 0x6cf1560u
#define PSLOT_TAKE_FLIGHT_FLAG 0xce0u

/* ---- The other modules' scope entries ---- */

static void mpp_active_enter(unsigned k, int presentation);
static void mpp_active_leave(unsigned k, int keep); /* players/missions/mission_owners.h */
static void rsch_slot_enter(unsigned k);
static void rsch_slot_leave(unsigned k); /* players/factions/research_owner.h */

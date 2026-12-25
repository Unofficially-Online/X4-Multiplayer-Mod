/* Pilot slots, part: the construction's state, C in both builds (pilot_foot_body sets pslot_unplace by name;
 * the status row and the tests read the counter), and the other modules' calls at a seat's start and end. */

/* Other modules at a seat's start and end. */
static void (*pslot_unplace)(unsigned char *player); /* pilot_foot_body: a parked body's mark off */
static void pfslot_chair_seat(unsigned k); /* pilot_foot_slots: the chair X4's seat activates */
static void phelm_seat(unsigned k);
/* determinism/navigation/highway_players.h: around the take of a ship that may ride a highway */
static int hwp_take_begin(unsigned k, unsigned char *ship);
static void hwp_take_end(void);
static int
phelm_flush(unsigned k); /* players/slots/pilot_helm.h: the ship's NPC pilot (native_gate_pilot_helm) */
/* A seat's end that kept P_k's parent: X4 lists it in the parent's child table (construct.h). */
static volatile LONG64 pslot_unseat_kept;

/* Pilot slots, part: a seat's state (C in both builds: other modules set the untaken seat and the saved
 * starts, the status row and the tests read the counters by name): the untaken seat, the control posts'
 * table, a continued session's saved posts and starts, the counters, the late seat's option. The seat's
 * code: construct.h (C twin, C build only; Rust: seat.rs). */

/* ---- Control posts ---- */

/* The next seat without a take (set by its caller, cleared here): no controller, as the docked seat has it.
 * The suit's way into a ship seats a slot so and stands it up at once, as X4 puts its own player on foot
 * there. */
static int pslot_seat_untaken;
/* The control positions by name: X4's table at 0x6cf1600, a vector at +0x40..+0x48 of 32-byte strings; a
 * position is its index (X4 reads names[player +0x6ab8]). Read only. */
#define PSLOT_POST_NAMES 0x6cf1600u
#define PSLOT_POST_NAME_MAX 40u

/* ---- Saved starts ---- */

/* A continued session's slot saved at a secondary post (gate.pilot_slot_start_post): its first seat is at
 * that post, untaken, as its sit-down there leaves it. Used once. */
static char pslot_start_post[PILOT_SLOTS + 1][PSLOT_POST_NAME_MAX + 1];
/* How far the throttle of a continued session's slot 2..N was open at the save
 * (gate.pilot_slot_start_throttle; X4 writes only its own player's): its seat at the take opens it as far
 * again. Used once. */
static float pslot_start_throttle[PILOT_SLOTS + 1];
static unsigned char pslot_start_throttled[PILOT_SLOTS + 1];
static volatile LONG64 pslot_start_throttles;
/* A continued session's slot 2..N saved on foot or out in its suit (pilot_start): where it starts. id: the
 * saved ID of its room, or of the ship its suit left (0: none); place: x, y, z there, then the x and z of its
 * forward axis (from the config: no client computes them). Used once. */
enum {
    PSTART_NONE,
    PSTART_FOOT,
    PSTART_SUIT,
    PSTART_TRAVEL /* at its helm in travel mode: nothing but the kind */
};
typedef struct {
    uint32_t kind;
    uint64_t id;
    float place[5];
    char post[PSLOT_POST_NAME_MAX + 1];
} pstart_slot; /* post: on foot, then at that post of the ship there */
static pstart_slot pstart[PILOT_SLOTS + 1];
static int phelm_board; /* players/slots/pilot_helm.h: a seat that is stood up at once */
static volatile LONG64 pslot_start_posts;
static volatile LONG64 pslot_untaken_seats;

/* Every seat of a slot in a ship that is docked or stored is the docked seat: no take (X4 makes no controller
 * for a docked ship's take), the controls taken at its undocking (pilot_foot_slots). Status docked_seats=. */
static int pfslot_armed;
static int pfslot_seat_docked(unsigned char *ship); /* players/on_foot/pilot_foot_slots.h */
static volatile LONG64 pslot_docked_seats;

/* ---- Late seats ---- */

/* native_gate_pilot_seat_live_pose (diagnostic, off): a late seat clears both view parents of the slot's ship
 * around the take, so every client reads the ship's live pose, not a view cache a joiner does not have. The
 * seat runs at the main pass boundary: the pathing workers are not released yet. */
#define PSLOT_VIEW_SLOTS 0xe0u
static int pslot_seat_live_pose;
static volatile LONG64 pslot_seat_live_seats, pslot_seat_live_cleared;
static volatile LONG64 pslot_late_lost; /* late seats whose ship was gone or a wreck: a new one instead */

/* the ship's movement controller (a NavigationController while no player flies it) */
#define PSLOT_NAV_CONTROLLER X4_OFF_POSITIONAL_MOVEMENT_CONTROLLER
#define PSLOT_NAV_STAMP X4_OFF_NAVIGATION_CONTROLLER_REFRESH_TIME /* double: the last refresh's thread time */
/* uint32: the pathing bank it was refreshed from */
#define PSLOT_NAV_CURSOR X4_OFF_NAVIGATION_CONTROLLER_REFRESHED_BANK
static int pslot_seat_settle; /* gate.pilot_seat_settle (pilot_slots_lua.h) */
static volatile LONG64 pslot_settled, pslot_settle_restamped, pslot_settle_left;
typedef void (*pslot_nav_refresh_fn)(void *controller);

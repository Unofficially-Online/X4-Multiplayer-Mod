/* Highway players, part: what only the kept C part (c_kept.h) writes and the tests read; it stays C's in
 * both builds (included by highway_players.h in the C build, by rust.h in the Rust build). */

static const char *hwp_why = "-";
static unsigned char *hwp_page;
static unsigned char hwp_patched[HWP_SITES][5];
/* The hand-over's site (c_kept.h hwp_hand). */
static unsigned char hwp_hand_patched[5];
static int hwp_hand_installed;
static int hwp_parking;              /* a player leaves the tree, their seat goes on (frame thread) */
static unsigned char *(*hwp_aboard_ship)(unsigned k); /* tests; NULL: the ship player k is aboard */
static volatile LONG64 hwp_kept_out; /* ships X4 would have given to a highway's traffic, a player aboard */
static volatile LONG64 hwp_given;    /* and those given behind it, as the last player left for good */
static hwp_leave_fn hwp_hand_native; /* X4's own hand-over (set at the pins), or a test's */

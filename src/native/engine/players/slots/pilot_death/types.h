/* Pilot death, part: the numbers X4 and the parts share, the slot states and one slot's death record
 * (types and numbers only; both builds). */

#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PDEATH_STOP_REASON 163u
#define PDEATH_LIFECYCLE 0xd3u /* Component+0xd3: 1 dying, 2 dead (KillRecursive) */
#define PDEATH_SEAT_LAG 15u /* past the identity's FOLD_LAG (10): the MD answer is back by then */
#define PDEATH_GAME_OVER 0x5c3660u
#define PVEHK_PLACE_SITES 8u /* the place sites (place.h); a Rust state array's length */
#define PVEHK_SCAN_POSTS 5u /* the scan's post sites (scan.h); a Rust state array's length */
#define PDEATH_GAME_OVER_CALL 0x70498au /* in U::Player::vfunc9 */
#define PDEATH_STUB 0x80u /* on the slots' near page, after the presentation's */
#define PDEATH_PLAYER_KILLED_SLOT 9u
#define PDEATH_SUIT_LAG 5u /* the MD answer came in MD's own frame in the respawn runs */
#define PDEATH_ARRIVE_WAIT 1200u /* past the seat tick: slot 1's player not in its new ship by then is a stop */
#define PDEATH_SUIT_STAY 4 /* the suit rule's stay bit: a dead player lives on in its suit where it died */
#define PDEATH_KILL_SLOT (0x1548u / 8u) /* component vtable: Kill */
#define PDEATH_KILL_REMOVED 13u /* what vfunc76 kills the player's old suit with */
enum {
    PDEATH_ALIVE,
    PDEATH_DEAD,
    PDEATH_CREATING
};
#endif
/* One slot's death state: written by the pass, and by the probe's calls for suit, ship and range (both on
 * X4's UI thread). */
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: the shell defines it from the Rust layout */
typedef struct {
    unsigned state, deaths, respawns;
    uint64_t dead_tick, create_tick, seat_tick, ship, suit_tick, suit;
    int in_suit;
    int lost;
    unsigned losses; /* the ship went while the slot was off its seat (an asset's loss, not a death) */
    unsigned out; /* through the airlock: 1 leaving (the suit asked for), 2 in its suit */
    uint64_t home; /* ...the ship it left */
    unsigned ask, ranged; /* ask: a guest in a ship that was shot down (home: that ship): 1 noted, 2 its suit
                             asked for; ranged: range holds a distance */
    double range; /* in its suit: the probe's distance to the home ship */
    uint64_t dock_tick; /* in its suit: its last dock key or dock request, given to X4's handler */
    unsigned arrive;
    unsigned char *arrive_room; /* in its suit: X4 asked to put its player into a ship (this room, or none) */
    unsigned stays;      /* deaths it lived on from in its suit where it died (the suit rule's stay bit) */
    unsigned gone;       /* out in its suit, its ship destroyed: the home cleared */
    uint64_t suit_die_tick;   /* scheduled suit death or /respawn tick (0: none), identical on every client */
    unsigned no_stay;         /* skip spacesuit stay on this death: go straight to ship respawn */
    unsigned suit_die_method; /* X4 kill method for scheduled suit death (15: suffocated; 0: default) */
    unsigned suit_die_fast;   /* 1: /respawn (prompt create_tick = tick); 0: normal delay */
} pdeath_slot;
#endif
/* The last kill of a slot's ship as X4's KillEvent named it (the cause's part; the chat's death lines). */
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: the shell defines it from the Rust layout */
typedef struct {
    uint64_t tick, ship, killer;
    unsigned method, count;
} pdeath_cause_t;
#endif

/* The suit map and the list the probe asks for. */
#define PSUIT_WARES 32u
#define PSUIT_ID 64u
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: the shell defines it from the Rust layout */
typedef struct {
    unsigned char storage[0x20];
    uint64_t capacity, count;
} psuit_map; /* X4's ware map, as the eject keeps L1 */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: the shell defines them from the Rust layouts (suit_wares.rs) */
typedef struct {
    const void *ware;
    uint32_t count;
    char id[PSUIT_ID];
} psuit_ware;
typedef struct {
    unsigned n;
    const char *why;
    char macro[PSUIT_ID];
    psuit_ware w[PSUIT_WARES];
} psuit_list;
#endif

/* X4's functions the suit's equipment and start use (loaded at the arming; C tests fill fakes). */
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: the shell defines them from the Rust layouts (C views of their pointers) */
typedef struct {
    void (*place)(void *ship, float *pose, float *velocity, float push, void *zone, double time);
    void (*velocity)(void *component, float *out, double time, void *space, unsigned char a, unsigned char b,
                     void *c);
    void *(*linear)(void *memory, const float *pose, const float *velocity, double time, int flag);
    void *(*allocate)(size_t size, uintptr_t a, uintptr_t b, uintptr_t c, unsigned alignment);
} pvehk_launch_fns;
/* ...and the eject's later steps (the suit's path, the ship's suit hatch) and their counts (pvehk_exit) */
typedef struct {
    unsigned char *(*path_of)(unsigned char *object, unsigned char one);
    void (*assist)(unsigned char *object, unsigned char on);
    void (*reference)(unsigned char *path, uint64_t component);
    unsigned char *(*filter)(unsigned char *object, const uint32_t *cls, unsigned char a, unsigned char b,
                             uint64_t c, unsigned char d, unsigned char e, unsigned char f, unsigned char g,
                             unsigned char h, unsigned char i, unsigned char j, unsigned char l,
                             unsigned char m, uint64_t n);
    void (*first)(unsigned char *object, unsigned char **out, unsigned char *filter);
    void (*admit)(unsigned char *hatch, unsigned char *suit);
    void (*open)(unsigned char *hatch);
    const uint32_t *hatch_class;
    uint64_t counts[3]; /* given, hatches opened, ships without one */
} pvehk_exit_state;
typedef struct {
    void (*install)(void *ship, void **weapon,
                    void *description); /* 4d08a0: the ship's weapon of the macro, or none */
    void (*group)(void *ship, void *weapon, unsigned group, unsigned char primary); /* 4e54c0 */
    void (*activate)(void *ship, unsigned group, unsigned char primary); /* 4e4a70 */
    unsigned char *(*macro_data)(void *macro); /* 59bdb0 */
    void (*description_end)(void *description); /* 11ded0 */
} pvehk_functions;

typedef struct {
    void *(*character)(void *macro); /* 7ab730 */
    void *(*suit_macro)(void *properties); /* 55fb00 */
    void **(*built_in)(void *macro, unsigned char flag); /* a2c820: {begin, end} of macro pointers */
    unsigned char *(*component)(void *macro); /* 490430 */
    void (*fill)(void *inventory, psuit_map *map, void *filter, unsigned char add); /* 8eff70 */
    void *(*tag_filter)(uint32_t tag, unsigned char flag); /* 8ee1d0 */
    void *(*ammo)(void *weapon, psuit_map *map, void *ware); /* 81e0d0 */
    void *(*first)(void *walk, void *list, void *unused, const unsigned char *mask); /* 5b2450 */
    void (*next)(void *walk); /* 126410 */
    void (*release)(void *memory, size_t bytes, unsigned alignment); /* 174f74c */
    void *filter;
    const uint32_t *bomb_tag;
    unsigned char **empty;
    const unsigned char *mask; /* the eject's operands */
} psuit_functions;
#endif

/* A suit's first second after its exit: its velocity row (suitv) and its movement controller as set. */
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: the shell defines it from the Rust layout */
typedef struct {
    unsigned char *suit;
    uint64_t id, until;
    void *movement;
} pvehk_watch_slot;
#endif

#define PVEHK_MENU_UNDOCK X4_RVA_PLAYER_HANDLE_ACTION_WHOLE
#define PVEHK_MENU_UNDOCK_END (PVEHK_MENU_UNDOCK + x4_pin_player_handle_action_whole.size)
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: the shell defines it from the Rust layout */
typedef struct {
    /* the call, what it calls, the pinned 0x100 bytes, the stub on the slots' near page, the event's vtable
     * and size */
    unsigned site, target, block, stub, vtable, size;
    const char *sha;
    int installed;
    unsigned char patched[5];
    volatile LONG64 told, seen; /* seen: notices of this kind that came by, anybody's */
} pvehk_did_site;
#endif

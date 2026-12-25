/* Pilot slots, part: X4's player controller as the slots use it, the slot's record, X4's functions the slots
 * call, the caller table's sizes and the join ranges' steps (types and numbers only; both builds). */

/* ---- X4's player controller ---- */
#define PSLOT_STOP_REASON 161u
#define PSLOT_CALL_SITE 0x9fe2d7u           /* call d95180 in U::UniverseFrameUpdate */
#define PSLOT_UPDATE_RVA 0xd95180u          /* the PlayerController update */
#define PSLOT_VTABLE 0x2c39488u             /* U::PlayerController */
#define PSLOT_VT_SLOTS 71u                  /* slots of the PlayerController vtable */
#define PSLOT_TAKE 1074u                    /* ship vtable: take control (Defensible::vfunc1074) */
#define PSLOT_RELEASE 1075u                 /* ship vtable: release control (Ship::vfunc1075) */
#define PSLOT_TAKE_RVA 0x4ed040u
#define PSLOT_RELEASE_RVA 0x7e1f10u
#define PSLOT_IS_CLASS 573u                 /* component vtable +0x11e8 */
#define PSLOT_ROOM 0x410u                   /* the ship's cockpit room (716670) */
#define PSLOT_ROOM_CLASS 0x19
#define PSLOT_CONTROLLER_CLASS 0x2f
#define PSLOT_POST 0x38f4de8u /* pilot post definition (runtime): its +0x1b0 is the vector index */
#define PSLOT_PILOT_POSITION 0x395cdb0u /* pilot control position (runtime) */
#define PSLOT_VEC_MAX 64u /* entries of a seat's controlled-object vector */
#define PSLOT_POSTS 0x418u /* the ship's post table: 16-byte entries by post index, the entity at +8 */
/* The player block's classes a scope exchanges (players/slots/virtual_players.h). */
#define PSLOT_CLASSES ((1u << VPL_SIM) | (1u << VPL_DEVICE) | (1u << VPL_LOCAL))
#define PSLOT_RETIRED 8u /* controllers kept per slot after their ships died */
/* A parent's child table: its offset, the reads' bounds (construct.h). */
#define PSLOT_KIDS_TABLE 0xa8u
#define PSLOT_KIDS_BUCKETS 256u
#define PSLOT_KIDS_PER_BUCKET 4096u

/* ---- The slot ---- */

/* C_k's vtable copy: the routes of slots 6/7/10 (read at vptr-0x28..-0x18), a spare word, X4's object
 * locator, then the slots. */
typedef struct {
    void *route[3];
    void *spare;
    void *col;
    void *slots[PSLOT_VT_SLOTS];
} pslot_vt;
typedef struct {
    /* P_k, its seated ship, the room it sits in, and C_k (NULL while it has none). */
    unsigned char *player, *ship, *room, *controller;
    uint64_t runtime; /* the seated ship's ID (pilot_death asks the registry about it) */
    /* P_k's own controlled-object vector while seated; the seat's, ship k at the pilot post's index. */
    void *saved_vector[3], *vector[PSLOT_VEC_MAX];
    unsigned post, length; /* the pilot post's index; the store's length */
    unsigned char store[VPL_BLOCK_MAX]; /* slot k's player block while outside its scope */
    unsigned char authority; /* the global part of d8dd50 at the last scope exit */
    unsigned char assist[2], agent_mode, no_highway; /* slots 49 (0 and 1), 50 and 23 at the last exit */
    float throttle; /* slot 14: the smoothed throttle at the last scope exit */
    int seated, released, roomless; /* roomless: P_k's parent is the ship itself */
    int walking; /* on foot (pilot_foot_slots): seated for the scope, no controller */
    unsigned char *walk_room; /* on foot in another room than its seat's: P_k's parent there */
    int docked, dock_checked; /* in its seat of a docked ship: no controller; checked by the next pass */
    int at_post; /* at a secondary post of its ship: its control position, with docked set; 0 none */
    unsigned char *aboard; /* at_post on another ship of its faction (another player's); NULL its own */
    /* The first seat's store: every later seat starts from it (a suit, the way home, a respawn). */
    unsigned char first[VPL_BLOCK_MAX];
    unsigned first_length;
    unsigned auth_parts; /* the global parts at the last exit: 1 autopilot, 2 flight, 4 assist, 8 highway */
    /* Controllers that stayed with their dying ships under this vtable copy (pilot_death). */
    void *retired[PSLOT_RETIRED];
    unsigned retired_next;
    pslot_vt vt;
    /* Counters for the status row. */
    volatile LONG64 scopes, updates, upkeep, environment, owner, replays, refused;
} pslot_slot;
/* X4's functions the slots call (set by pslot_use_image). */
typedef struct {
    void (*update)(void *, double); /* d95180 */
    void (*upkeep)(void *, double); /* vfunc33 d97e80 */
    void (*environment)(void *, void *, void *); /* vfunc34 d98e50 */
    void (*owner)(void *, void *, void *, void *); /* vfunc35 d9cdb0 */
    void (*change)(void *, void *, void *, char); /* vfunc36 d98de0 */
    void (*take)(void *), (*release)(void *); /* ship vtable 1074/1075: 4ed040, 7e1f10 */
    void *original[3], *agent[3], *player[3]; /* vfunc 6/7/10 */
} pslot_fns;
/* Who calls a stock entry outside the scope while simulating (the caller ring and table, c_shared.h). */
#define PSLOT_CALLER_RING 1024u
#define PSLOT_CALLER_TABLE 256u

/* ---- Join ranges ---- */

enum { /* the steps: construct (take-2), seat and body connect (take-1) */
    PJOIN_CONSTRUCT,
    PJOIN_SEAT,
    PJOIN_CONNECT,
    PJOIN_STEPS
};
#define PJOIN_TOOK_MAX 32u /* runtime IDs of one step at most */

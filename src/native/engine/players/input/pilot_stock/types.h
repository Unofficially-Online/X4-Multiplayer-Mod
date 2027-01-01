/* Pilot stock, types part: the record's format, X4's aim site and the module's numbers, the kinds and
 * verdicts, the records and X4's function types (included first; C neighbours and tests use them). */

#include "players/input/input_times.h" /* where an input's time goes (INPUT_TIMES): before the types */

/* ---- The record ---- */

#define PSTK_STOP_REASON 155u
/* 5: the camera pick and the stall mark; 4: the aim assist bit sent with the manual bit (history). */
#define PSTK_VERSION 5u
#define PSTK_HEAD 43u
#define PSTK_EVENT 6u
#define PSTK_EVENTS_MAX 31u
/* 229: the section fits a 240-byte blob alone */
#define PSTK_BYTES_MAX (PSTK_HEAD + PSTK_EVENT * PSTK_EVENTS_MAX)
#define PSTK_FLAG_ACTIVE 1u   /* this tick ended with the capturing client's SPACE context active */
#define PSTK_FLAG_CURSOR 2u   /* the cursor values are X4's cursor steering outputs of this frame */
#define PSTK_FLAG_AIM 4u      /* the aim point (ship frame) and mouse steering flag of this frame */
#define PSTK_FLAG_VIEW 8u     /* the view of this frame: cockpit/floating bits, FOV factor, soft target */
/* primary fire held (only with native_gate_pilot_fire, players/slots/pilot_fire.h) */
#define PSTK_FLAG_FIRE 16u
/* secondary fire held (missiles: pilot fire and the UI replay's missile family) */
#define PSTK_FLAG_FIRE2 32u
/* the capturing player's camera pick, after the events: its bomb launcher aims by it (pilot_bomb) */
#define PSTK_FLAG_PICK 64u
/* the stall mark: PSTK_HITCH_MS or more since this client's last capture, no save between (cancels SETA) */
#define PSTK_FLAG_HITCH 128u
#define PSTK_FLAGS_KNOWN                                                                     \
    (PSTK_FLAG_ACTIVE | PSTK_FLAG_CURSOR | PSTK_FLAG_AIM | PSTK_FLAG_VIEW | PSTK_FLAG_FIRE | \
     PSTK_FLAG_FIRE2 | PSTK_FLAG_PICK | PSTK_FLAG_HITCH)   /* every bit of the flags byte */
/* the pick: the component's portable ID (8), the point (16), the vector (16), the distance (4) */
#define PSTK_PICK 44u
/* 23: a record with its pick stays in its blob */
#define PSTK_PICK_EVENTS_MAX ((PSTK_BYTES_MAX - PSTK_HEAD - PSTK_PICK) / PSTK_EVENT)
#define PSTK_HITCH_MS 1000u /* the relay's own stall report bound (native_gate_relay.py --stall-report-ms) */
#define PSTK_RING 64u
#define PSTK_DOMAIN 0x5053544f434b3156ULL /* "PSTOCK1V" */

/* ---- X4's aim site ---- */

#define PSTK_SHOOT_VTABLE 0x2b7d1a8u /* U::PlayerShootController */
#define PSTK_AIM_SLOT 21u
#define PSTK_AIM_RVA 0x7e8650u /* PlayerShootController::vfunc21 */
#define PSTK_AIM_ZONE_CLASS 0x6d
#define PSTK_AIM_NEUTRAL 1000.0f /* straight ahead (+z of the ship) [I] */

/* ---- Types ---- */

enum {
    PSTK_ACTION = 0,
    PSTK_STATE = 1,
    PSTK_RANGE = 2,
    PSTK_SPACE = 3,
    PSTK_KINDS = 4
};
/* In the value of a SPACE edge (id 8) of slots 2..N, beside 0|1: its player's own PC says that the hands stay on the
 * controls (the menu hold, c_kept_space.h). */
#define PSTK_SPACE_HELD 2u
enum {
    PSTK_LOCAL = 0,
    PSTK_REPLAY = 1,
    PSTK_REFUSE = 2
};
typedef struct {
    unsigned char kind;
    uint16_t id;
    uint32_t value;
} pstk_event; /* state/space 0|1 (PSTK_SPACE_HELD beside it), range float bits, action 0 */
typedef struct {
    unsigned char flags;
    uint16_t capture16;
    float cursor[3];
    float aim[3];
    unsigned char steer, view;
    float fov;
    uint64_t target;
    unsigned count;
    pstk_event events[PSTK_EVENTS_MAX];
    uint64_t pick;
    float pick_point[4], pick_vector[4], pick_distance; /* PSTK_FLAG_PICK */
    unsigned char has_ledger;
    unsigned char fly; /* the player's own flight options (PSTK_FLY_*) */
    uint32_t ledger;
} pstk_record; /* players/input/pilot_early.h */
typedef struct {
    uint64_t tick;
    unsigned length, present;
    unsigned char bytes[PSTK_BYTES_MAX];
} pstk_staged;
typedef struct {
    uint64_t capture, apply;
    unsigned length, used;
    unsigned char bytes[PSTK_BYTES_MAX];
} pstk_local;
/* X4's functions this module calls; pnat_use_image fills pstk_fn. */
typedef void (*pstk_handoff_fn)(void *, char); /* the controller takes the ship (controller, authority) */
typedef void (*pstk_release_fn)(void *); /* the controller lets the ship go */
typedef void (*pstk_event_fn)(void *); /* the player's Flight Started / Stopped events */
typedef float (*pstk_curve_fn)(void *, float); /* the mouse response curve */
/* PlayerShootController's aim, vtable slot PSTK_AIM_SLOT */
typedef unsigned char (*pstk_aim_fn)(void *, float *, float *, void *, void *, void *, float, float,
                                     unsigned char, unsigned char, unsigned char, unsigned char,
                                     unsigned char);
/* from's transform in to's frame (position, three axes) */
typedef void (*pstk_transform_fn)(void *, float *, void *, uint64_t);
typedef void **(*pstk_ship_fn)(void *, void **); /* the player's ship */
/* the camera's cursor ray point relative to a component */
typedef void (*pstk_ray_fn)(void *, float *, void *, uint64_t);
typedef struct {
    pstk_handoff_fn handoff;
    pstk_release_fn release;
    pstk_event_fn started, stopped;
    pstk_curve_fn curve;
    unsigned char (*authority)(void *); /* X4's authority predicate */
    pstk_aim_fn aim;
    pstk_transform_fn transform;
    pstk_ship_fn ship;
    pstk_ray_fn ray;
    /* the player's first PSTK_AIM_ZONE_CLASS ancestor */
    unsigned char *(*zone)(unsigned char *);
} pstk_fns;

/* Slots 2..N: a slot's record of this tick (pstk_slot_frames). */
typedef struct {
    uint64_t tick, hash;
    pstk_record r;
    unsigned flight, flight_known;
} pstk_slot_frame;

/* Each slot's camera pick of the replayed tick (pstk_picks). */
typedef struct {
    uint64_t tick, pick;
    float point[4], vector[4], distance;
} pstk_pick_state;

/* Gun aim per player (players/input/pilot_aim.h): the steering byte's bits for manual aim and aim assist. */
#define PAIM_STEER_MANUAL 2u
#define PAIM_STEER_ASSIST 4u
/* Each player's own flight options (c_kept_flight.h): the steering byte's bits from PSTK_FLY_SHIFT up. 0: as
 * every ship was flown before them, X4's defaults but for the menus: a ship flies on under them. */
#define PSTK_FLY_SHIFT 3u
#define PSTK_FLY_NO_ROLL 1u /* "Auto roll" is off */
#define PSTK_KEY_AUTO_ROLL 0x14a /* X4's key for it: OnInputAction 0x122c070 turns the option's byte */
#define PSTK_KEY_AIM_ASSIST 0x14b /* the same for the aim assist: it turns the option's mode word */
#define PSTK_FLY_NO_AVOID 2u /* "Collision Avoidance" is off */
#define PSTK_FLY_BOOST_TOGGLE 4u /* "Boost Toggle" is on: a press starts and ends it, a release nothing */
#define PSTK_FLY_MENU_STOPS 8u /* "Maintain Speed in Menus" is off: a menu stops the ship */
#define PSTK_FLY_KNOWN (PSTK_FLY_NO_ROLL | PSTK_FLY_NO_AVOID | PSTK_FLY_BOOST_TOGGLE | PSTK_FLY_MENU_STOPS)

/* ---- The module's other numbers ---- */

#define PSTK_COUNT(a) (sizeof(a) / sizeof(*(a)))

/* the lengths of the replay id lists (verdict.h) and of the stock handlers (verdict.h): asserted there */
#define PSTK_REPLAY_STATES ((size_t)26)
#define PSTK_REPLAY_RANGES ((size_t)7)
#define PSTK_HANDLERS ((size_t)6)

/* X4's SETA key; with a value its player's own PC ends the SETA (session/seta.h) */
#define PSTK_ACTION_SETA 0xe1u
#define PSTK_SETA_REASONS 31 /* that value: X4's reason, 1 to this */
#define PSTK_ACTION_STOP 0x7bu /* X4's STOP action: a released slot's last event (held.h) */

/* the held control settings (settings.h): options, input fields, configuration fields; asserted there */
enum {
    PSTK_HELD = 27
};

#define PSTK_LOCAL_KEYS 8u
typedef struct {
    uint64_t tick;
    uint16_t id;
    unsigned char kind, scripted;
} pstk_local_key;

#define PSTK_AXIS_PRIMARY 0x15
#define PSTK_AXIS_SECONDARY 0x16
#define PSTK_AXIS_YAW 1u
#define PSTK_AXIS_ROLL 3u
#define PSTK_STEER_MODE 0x2f4b787u
#define PSTK_STEER_TOGGLE 0x6ab0u /* U::Player */
/* the input object: the set of inverted ranges (nodes: left +8, right +0x10, id +0x1c) */
#define PSTK_STEER_INVERTED 0x6340u

#define PSTK_LOCAL_QUEUE 8u /* scripted local keys (scripted.h) */
typedef struct {
    unsigned kind, id;
    uint32_t value;
} pstk_local_queued_key;

/* every slot with every part armed: about 400 bytes with eight slots */
#define PSTK_FRAME_TEXT 1024u

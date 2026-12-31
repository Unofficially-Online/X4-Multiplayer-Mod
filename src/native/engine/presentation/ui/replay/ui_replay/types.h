/* UI replay, part: the module's types and constants; it defines no variable and no function.
 * Included first by ui_replay.h. */

/* ---- Wire format and limits ---- */

#define UIREP_STOP_REASON 164u
#define UIREP_VERSION 1u
#define UIREP_HEAD 4u
#define UIREP_SECTION_MAX 236u /* INPUT_MUX_MAX less the container and this section's header */
#define UIREP_EVENT_MAX 200u
/* The longest event this client queues: a tick's blob (240 bytes) first holds the stock record, and a longer
 * event would never fit. 160 leaves room for four changed keys. Staging takes up to UIREP_EVENT_MAX. */
#define UIREP_EVENT_FIT 160u
_Static_assert(UIREP_EVENT_FIT <= UIREP_EVENT_MAX &&
                       2u + (2u + 43u) + 2u + UIREP_HEAD + 2u + UIREP_EVENT_FIT <= 240u,
               "an event of that length fits a tick's blob beside the stock section");
#define UIREP_EVENTS_MAX 32u
/* A build part of the long form with index 0 and count 0 is a reference to a record of the bulk lane
 * (ui_build types.h UIBUILD_LANE_REF: seq, 0, 0, the record's name, its length): the take holds it until
 * every client has the record. */
#define UIREP_LANE_REF 25u
/* Pending local input can span many ticks. Section and staging limits stay unchanged. */
#define UIREP_QUEUE 8192u
#define UIREP_RING 64u
#define UIREP_REF 12u
#define UIREP_OFFSET 16u
#define UIREP_DOMAIN 0x5549524550315631ULL /* "UIREP1V1" */
#define UIREP_ACTIVITY_TRAVEL 1
#define UIREP_ACTIVITY_MAX 4
#define UIREP_ACTIVITY_SETA 4
#define UIREP_PLAYER_ACTIVITY 0x6ab4u
#define UIREP_PLAYER_LAST_SHIP 0x6a30u /* last controlled ship's runtime ID: 0x710ed0 stops travel on it */
#define UIREP_LAST_TARGET 0x38f0a88u /* cycling hint of the target actions, UI only; 0x3e73f0 writes it too */
#define UIREP_MAP 0x6cf1500u
#define UIREP_ASSOCIATION 0x48u /* Component: UI::ICom::UIAssociation, slots 4 and 5 are the two functions */
#define UIREP_ELEMENT_OFFSET 0x20u /* UI target element: offset in the target, +0x6e30 of the player */
#define UIREP_ELEMENT_FLAG 0x31u /* UI target element: +0x6e20 of the player */
#define UIREP_ID 8u /* Component: its runtime ID */
#define UIREP_DRIVE_ACTIVE 0x340u /* the travel drive of 0x6d6d80: charging or active (0xea7650) */
#define UIREP_SHIP_CAN_TRAVEL 1008u /* Ship vtable: CanStartTravelMode's call (+0x1f80) */
#define UIREP_PAGE 0x2000u /* two pages since 19 Dec: 75 hooks and the 3 sites take 78 strides */
#define UIREP_STRIDE 0x40u
#define UIREP_STUB 0x20u /* in a hook's stride: the jump the entry patch targets */
enum {
    UIREP_OP_ACTIVITY_START = 1,
    UIREP_OP_ACTIVITY_STOP = 2,
    UIREP_OP_TARGET_SET = 3,
    UIREP_OP_TARGET_CLEAR = 4,
    UIREP_OP_CALL = 5,
    UIPEV_OP = 10, /* construction map UI event */
    UIREP_OP_LUA_FIRST = 0x40,
    UIREP_OP_ORDERS_CLEAR = 0x41,
    UIREP_OP_ORDERS_CLEAR2 = 0x42,
    UIREP_OP_LUA_CALL = 0x43,
    UIREP_OP_QUEUE = 0x44,
    UIREP_OP_QUEUE_PARAM = 0x45,
    UIREP_OP_QUEUE_LIST = 0x46,
    UIREP_OP_LUA_GLOBAL = 0x47,
    UIREP_OP_MISSION = 0x48,
    UIREP_OP_CONVERSATION = 0x49
}; /* players/missions/ui_missions.h */
/* The events family (P3, slot 1 only): Lua C globals the Lua core wraps by name and replays, numbered 1.. on
 * the wire (native_gate_ui_replay_core.lua K.GLOBALS: AddUITriggeredEvent, SignalObject). */
#define UIREP_LUA_GLOBALS 2u

/* ---- Other families' ops on the wire (their modules are included at the end) ---- */

/* Component slot player actions (presentation/ui/menus/ui_compslot.h): its native op. */
#define UICS_OP 0x08u
/* The trade family (presentation/ui/menus/ui_trade.h): its two Lua-run ops. */
#define UITRADE_OP_LUA 0x58u
#define UITRADE_OP_FFI 0x59u
/* The inventory family (tools/dev/native_gate_ui_inventory_core.lua, all Lua): one click of a stock inventory
 * button as one Lua-run event of the slot: its kind (1..UIINV_KINDS), then the codec's arguments. It runs
 * inside the slot's scope, where "the player" is the slot's own; slots 2..N need missions per player armed
 * for that scope. */
#define UIINV_OP_CLICK 0x90u
/* native_gate_ui_inventory_core.lua K.KIND; 3: the menu's Drop, captured natively
 * (players/inventory/ui_inventory.h) */
#define UIINV_KINDS 15u /* 12 player alert, 13 pilot assignment, 14 leading wares of a drop, 15 diplomacy */
/* The build and assets families (presentation/ui/menus/ui_build.h): their parts of a batch. */
#define UIBUILD_OP_PART 0x50u
/* Orders for a selection as one batch (presentation/ui/menus/ui_bulk.h): its parts (Lua-run). */
#define UIBULK_OP_PART 0x4bu
/* The faction family (players/factions/ui_faction.h): a part of one claimed call's record (Lua-run). */
#define UIFAC_OP_PART 0x5au

/* ---- The hooks ---- */

enum {
    UIREP_H_UI = 0,
    UIREP_H_START,
    UIREP_H_STOP,
    UIREP_H_CLEAR,
    UIREP_H_CLEAR2,
    UIREP_H_CREATE3,
    UIREP_H_ENABLE,
    UIREP_H_ADJUST,
    UIREP_H_REMOVE2,
    UIREP_H_RESET,
    UIREP_H_PLANNED_ENABLE,
    UIREP_H_PLANNED_REMOVE,
    UIREP_H_DEPLOY,
    UIREP_H_AP_START,
    UIREP_H_AP_STOP,
    UIREP_H_QUICKDOCK,
    UIREP_H_DOCKAT,
    UIREP_H_DOCKREASON,
    UIREP_H_UNDOCK,
    UIREP_H_WGROUP_ACTIVE,
    UIREP_H_WGROUP_SET,
    UIREP_H_WMODE,
    UIREP_H_LOOP,
    UIREP_H_LOOP_CURRENT,
    UIREP_H_FASSIST,
    UIREP_H_TURRET_MODE,
    UIREP_H_TURRET_MISSILE,
    UIREP_H_DRONES,
    UIREP_H_DRONE_MODE,
    UIREP_H_LAUNCH_LASERTOWER,
    UIREP_H_LAUNCH_MINE,
    UIREP_H_LAUNCH_NAVBEACON,
    UIREP_H_LAUNCH_PROBE,
    UIREP_H_LAUNCH_SATELLITE,
    UIREP_H_WEAPON_ARMED,
    UIREP_H_WEAPON_AMMO,
    UIREP_H_TGROUP_MODE,
    UIREP_H_TGROUP_ARMED,
    UIREP_H_TURRETS_MODE,
    UIREP_H_TURRETS_ARMED,
    UIREP_H_MTURRETS_MODE,
    UIREP_H_MTURRETS_ARMED,
    UIREP_H_NTURRETS_MODE,
    UIREP_H_NTURRETS_ARMED,
    UIREP_H_DRONE_SET_MODE,
    UIREP_H_DRONE_TYPE_ARMED,
    UIREP_H_DRONES_ARMED,
    UIREP_H_ACTIVATE,
    UIREP_H_SELF_DESTRUCT,
    UIREP_H_DROP_CARGO,
    UIREP_H_CS_SINGLE,
    UIREP_H_CS_MULTI,
    UIREP_H_SCAN_START,
    UIREP_H_RESET_LOOP,
    UIREP_H_COVER_FACTION,
    UIREP_H_COVER_LAST,
    UIREP_H_STANCE,
    UIREP_H_CINE_ACTIVATE,
    UIREP_H_CINE_LIVESTREAM,
    UIREP_H_CINE_TARGET,
    UIREP_H_CINE_LOCATION,
    UIREP_H_CINE_DEACTIVATE,
    UIREP_H_FAILURE_REMOVE,
    UIREP_H_FAILURE_DEFAULT,
    UIREP_H_CONSOLE_LIGHT,
    UIREP_H_POINT_SET,
    UIREP_H_POINT_REMOVE,
    UIREP_H_POINT_RELEASE,
    UIREP_H_POINT_RELEASE_ORDER,
    UIREP_H_POINT_AUTO,
    UIREP_H_POINT_AUTO_ORDER,
    UIREP_H_POINT_COUNT, /* the menus' questions about coordination points: this client's own, nothing is captured */
    UIREP_H_POINT_AUTO_READ,
    UIREP_H_POINT_INFO,
    UIREP_H_POINT_PICKED,
    UIREP_HOOKS
};
#define UIREP_ARGS 8u
#define UIREP_STRING_MAX 48u
#define UIREP_AUTOPILOT 0x2f4b7d8u /* the input bank's autopilot target (SIM, per slot) */
#define UIREP_GROUP_PRIMARY 0x668u /* Defensible: active primary weapon group, +0x66c the secondary */
/* the player's flight assist on (0x710d50; IsFlightAssistActive reads it) */
#define UIREP_PLAYER_ASSIST 0x6aacu
#define UIREP_SHIP_DRONES 0x6a4u /* Defensible: drones armed, types 2, 1, 3 (ToggleDrones reads them) */
enum {
    UIREP_S_TARGET_CLEAR = 0,
    UIREP_S_TARGET_SET = 1,
    UIREP_S_POINT_LABEL = 2, /* the map's name of a coordination point */
    UIREP_SITES = 3
};
_Static_assert((UIREP_HOOKS + UIREP_SITES) * UIREP_STRIDE <= UIREP_PAGE,
               "the hooks' and sites' strides fit the page");
typedef void (*uirep_activity_fn)(void *, int, unsigned char);
typedef uint64_t (*uirep_forward_fn)(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t,
                                     uint64_t);
typedef struct {
    float x, y, z, yaw, pitch, roll;
} uirep_posrot; /* X4's UIPosRot */
typedef struct {
    void (*ui_move)(void *);
    uirep_activity_fn start, stop; /* 0x9fd120, 0x9fd330 */
    void (*set_activity)(void *, int); /* 0x710ed0(player, activity) */
    unsigned char (*can_travel)(void *); /* the ship's vtable slot 1008 */
    void **(*drive)(void *, void **); /* 0x6d6d80(ship, out): its travel drive */
    void (*target_set)(void *, const void *, unsigned char); /* 0x3e73f0(component+0x48, offset, flag) */
    void (*target_clear)(void *); /* 0x3e7560(component+0x48) */
    void *(*find)(void *, uint64_t, unsigned); /* 0xced70 */
    int (*enter)(unsigned); /* pslot_enter */
    int (*leave)(unsigned); /* pslot_leave */
    uint64_t (*portable)(uint64_t); /* world_identity_portable */
    const char *(*class_of)(uint64_t); /* X4's export GetComponentClass(id) */
    uint64_t (*context)(uint64_t, const char *,
                        unsigned char); /* GetContextByClass(id, class, include self) */
    uirep_posrot (*position)(uint64_t,
                             uint64_t); /* GetPositionalOffset(id, space): its place in that space's frame */
    uirep_forward_fn forward[UIREP_HOOKS]; /* the trampolines of the call hooks */
} uirep_fns;
typedef struct {
    unsigned char op, length;
    unsigned char data[UIREP_EVENT_MAX];
} uirep_event;
typedef struct {
    uint64_t tick;
    unsigned present, length;
    unsigned char bytes[UIREP_SECTION_MAX];
} uirep_staged;
#define UIREP_DETAIL 120u
typedef struct {
    uint64_t tick;
    const char *what, *why;
    char detail[UIREP_DETAIL];
} uirep_refusal;
#define UIREP_REFUSALS 32u

/* ---- Call specs: the generic calls and the queue editor ---- */

/* A captured call's argument spec and what it returns (uirep_call_specs, sites.h). */
enum {
    UIREP_RET_ONE = 0,
    UIREP_RET_PREDICT = 1
};
typedef struct {
    unsigned hook;
    const char *spec;
    unsigned char returns;
} uirep_call_spec;
#define UIREP_CALL_SPECS (sizeof(uirep_call_specs) / sizeof(*uirep_call_specs))
/* What a queue editor call returns besides those (uirep_queue_specs, sites.h). */
enum {
    UIREP_RET_ORDER = 2,
    UIREP_RET_VOID = 3
};

/* ---- X4 code: the soft target sites, MD's soft target actions ---- */

/* The stock error path behind the soft target's clear block (uirep_sites, sites.h). */
#define UIREP_CLEAR_ERROR 0xaecfcbu
/* MD's two soft target actions (MD::SetPlayerTargetAction / ClearPlayerTargetAction, vtable slot 3): the
 * return addresses of their calls toward 0xaecb60 name the simulation's own route (uirep_target_route). */
#define UIREP_MD_SET_FN 0x1135bc0u
#define UIREP_MD_SET_VTABLE 0x2c74740u
/* behind call [rax+0x240] at 0x1135ea0: UI::CUIController vfunc 72 0xb3f7c0 -> 0xaeb150 */
#define UIREP_MD_SET_RETURN 0x1135ea6u
#define UIREP_MD_CLEAR_FN 0x1135f20u
#define UIREP_MD_CLEAR_VTABLE 0x2c747b8u
#define UIREP_MD_CLEAR_RETURN 0x1135f3bu /* behind call 0xae8080 at 0x1135f36: -> 0xaebef0 -> 0xae8460 */
#define UIREP_PIN_COUNT (sizeof(uirep_pin_table) / sizeof(*uirep_pin_table))

/* ---- Travel: the activity diagnostics, the activity event ---- */

/* One diagnostics row: an activity start or stop and its callers (uirep_act_rows, travel.h). */
#define UIREP_ACT_FRAMES 8u
#define UIREP_ACT_ROWS 4u
typedef struct {
    uint64_t tick;
    unsigned what, scope, count;
    char kind;
    uint32_t frames[UIREP_ACT_FRAMES];
} uirep_act_row;
/* The event the setter's activity change sends to slot k's scripts (uirep_activity_tell, travel.h). */
#define UIREP_ACTIVITY_EVENT 0x2b48d60u /* U::ChangedPlayerActivityEvent's vtable */

/* ---- Soft target: the route walk ---- */

/* How far the route walk looks, and what a block's call becomes (uirep_target_route, target.h). */
#define UIREP_ROUTE_DEPTH 12u /* image frames looked at above 0xaecb60 */
#define UIREP_ROUTE_SHOWN 6u /* of the last UI route, in the status */
#define UIREP_ROUTE_OWN 8u /* our frames between the walk and the stride */
enum {
    UIREP_ROUTE_STOCK,
    UIREP_ROUTE_CAPTURE,
    UIREP_ROUTE_REFUSE
};

/* ---- The queue editor ---- */

/* Aliases of predicted order indices, and creates in flight (queue.h). */
#define UIREP_Q_ALIASES 32u
#define UIREP_Q_PENDING 32u
typedef struct {
    unsigned slot;
    uint64_t ctl;
    uint32_t predicted, real, seq;
    uint64_t name; /* of the order X4 made: x4sown_order_name; 0: it goes by its place */
} uirep_q_alias;

/* ---- The receipt: the soft target trace ---- */

/* One row of slot 1's soft target trace (uirep_target_trace, frame.h). */
typedef struct {
    uint64_t tick, raw;
    unsigned char found, alive;
} uirep_target_trace_t;

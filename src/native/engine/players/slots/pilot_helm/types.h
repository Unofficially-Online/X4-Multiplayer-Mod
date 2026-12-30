/* Pilot helm, types: the X4 code it calls and reads, the function table, the due signals and the per-slot
 * counters, shared by the C module and its Rust shell (players/slots/pilot_helm.h). Needs the gate's Windows
 * types (LONG64).
 * History: docs/native/history/pilot_helm.md */

#ifndef LOCKSTEP_PILOT_HELM_TYPES_H
#define LOCKSTEP_PILOT_HELM_TYPES_H

/* ---- X4 code ---- */

#define PHELM_STOP_REASON 225u
/* (ship, &out, connection type) -> the entity in that control position's seat */
#define PHELM_OCCUPANT 0x456160u
/* (room, &out, connection type) -> the same for a room's seat (a bridge) */
#define PHELM_ROOM_OCCUPANT 0x771600u
#define PHELM_ROOM_CLASS 0x54
#define PHELM_AIPILOT 0x44f380u /* (ship, &out) -> the aipilot post's entity (class 0x2c), 716e20's lookup */
#define PHELM_AT_WORK 0x44f2d0u /* (ship) -> an aipilot control entity at work (the teleport's test) */
/* (ship) -> a control entity at the post 0x38f4df8 (the click's refusal) */
#define PHELM_OTHER_POST 0x44f710u
#define PHELM_PARAM 0x622980u /* (table, &category, &name) -> where the parameter's value lies, NULL none */
#define PHELM_VALUE 0xd199b0u /* (out, value) -> a copy of a script value */
#define PHELM_SIGNAL 0x9cb6f0u /* U::ObjectSignalledEvent's constructor (event, &param, &param2, &param3) */
#define PHELM_ALLOCATE 0x14b7140u /* SMem::Allocate(size, -, -, -, alignment) */
#define PHELM_POST 0x99a3f0u /* EventSource::PostEvent(target, event, time, immediate) */
#define PHELM_CLICK 0x35b8a0u /* U::ControlPositionAction's execute: the occupant, the refusal, the signal */
#define PHELM_STAND 0x716e20u /* the stand-up: the return signal */
#define PHELM_CONFIG 0x6cf1538u /* the game's configuration (pointer): +0x5300 the script parameters */
#define PHELM_PARAMS 0x5300u
#define PHELM_EVENT_SIZE 0x30u
#define PHELM_PILOT_TYPE 7 /* 8d3f60 of the pilot position */
#define PHELM_NPC_CLASS 0x48
#define PHELM_SHIP_CLASS 0x75
#define PHELM_ORDERS 0x4b0u /* ship: its orders (begin, end), +0x4e0 the current one's index */
#define PHELM_ORDER_NOW 0x4e0u
#define PHELM_ORDER_CRITICAL 6
#define PHELM_DOMAIN 0x5048454c4d5355ULL /* "PHELMSU" */
enum {
    PHELM_LEAVE = 1,
    PHELM_RETURN = 2
};
/* A pilot's seat as one PC's world has it: free, its NPC in it, or the click refused. 0: not asked. */
enum {
    PHELM_FREE = 1,
    PHELM_TAKEN = 2,
    PHELM_REFUSES = 3
};
typedef struct {
    void **(*occupant)(void *, void **, int); /* 456160 */
    void **(*room_occupant)(void *, void **, int); /* 771600 */
    void **(*aipilot)(void *, void **); /* 44f380 */
    unsigned char (*at_work)(void *); /* 44f2d0 */
    unsigned char (*other_post)(void *); /* 44f710 */
    void **(*param)(void *, const void *, const void *); /* 622980 */
    void **(*value)(void **, const void *); /* d199b0 */
    void *(*signal)(void *, void **, void **, void **); /* 9cb6f0 */
    void *(*allocate)(size_t, uintptr_t, uintptr_t, uintptr_t, unsigned); /* 14b7140 */
    void (*post)(void *, void *, double, unsigned char); /* 99a3f0 */
} phelm_fns;
typedef struct {
    unsigned char *npc;
    uint64_t id;
    int kind;
} phelm_due_entry;
/* One slot's counters and due signals. phelms[1]: player 1, whose click is X4's own; only `first` is kept there
 * (presentation/ui/menus/ui_compslot/c_kept_seat.h). */
typedef struct {
    volatile LONG64 left, returned, first, refused, kept, held;
    phelm_due_entry due[2];
    unsigned dues;
} phelm_slot;

#endif /* LOCKSTEP_PILOT_HELM_TYPES_H */

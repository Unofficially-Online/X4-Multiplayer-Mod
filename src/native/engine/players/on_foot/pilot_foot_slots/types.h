/* Pilot foot slots, part: the module's types and constants (no variable, no function). */

/* ---- X4 facts ---- */

#define PFSLOT_MAY_STAND 0x716d80u
#define PFSLOT_FPC_MAKE 0x70eee0u
#define PFSLOT_FPC_UPDATE 0xd7f8d0u
#define PFSLOT_FPC_POSE 0xd81ec0u
#define PFSLOT_PLACE 0x717c30u
#define PFSLOT_CONN_TYPE 0x8d3f60u
#define PFSLOT_SHIP_CONN 0x455f90u
#define PFSLOT_DOCK_CONN 0x771430u
#define PFSLOT_PLACE_TAGGED 0x7176f0u     /* (player, target, the record's +0x128, flag) */
#define PFSLOT_SHIP_RECORD 0x455f20u      /* (ship, type) -> the connection's record */
#define PFSLOT_DOCK_RECORD 0x7713c0u
#define PFSLOT_TAG_HAS 0xcb170u           /* (tags, &tag) */
#define PFSLOT_GETUP_TAG 0x395cac8u       /* image: the tag 716e20 asks the record for (runtime value) */
#define PFSLOT_RECORD_TAGS 0x100u
#define PFSLOT_RECORD_NAME 0x128u
#define PFSLOT_CALL_SITE 0x9fe604u        /* call d7f8d0 in UniverseFrameUpdate (9fc670's answer in rcx) */
#define PFSLOT_STUB 0xa0u /* on the slots' near page: d95180 0, refill 0x40, pick 0x60, game over 0x80 */
#define PFSLOT_POSITION_NONE 0x6d113d0u /* the control position 716e20 writes when the player stands */
#define PFSLOT_CONVERSATION 0x38ee230u /* the conversation manager (pointer): +0x1a0 == 1 idle (706cc0) */
#define PFSLOT_POSITION 0x6ab8u /* Player: control position */
#define PFSLOT_FPC_READY 0x80u /* FPC: its first update ran (d81ec0 -> d7cdb0 otherwise) */
#define PFSLOT_FPC_UPDATED 0x88u /* FPC: the game time of its last update (double) */
#define PFSLOT_FPC_SINCE 0x60u /* FPC: since when it goes to its seat (double); a second later it is there */
#define PFSLOT_ZONE_CLASS 0x6d /* U::Zone */
#define PFSLOT_ZONE_PHYSICS 0x1d78u /* Zone vfunc: its physics scene, NULL none */
#define PFSLOT_FPC_SEAT 0x2e0u /* FPC: in its seat (the pose held at +0x2b0..0x2d0) */
#define PFSLOT_FPC_CLASS 0x16
#define PFSLOT_SHIP_CLASS 0x70
#define PFSLOT_DOCK_CLASS 0x54
#define PFSLOT_TARGET_CLASS 0x4d /* vtable +0x11e0 (716e20) */
#define PFSLOT_CONN_NONE 0xa
#define PFSLOT_DOMAIN 0x50464f4f54534cULL /* "PFOOTSL" */
typedef void *pfslot_pair[2]; /* a seat lookup's {target, connection} */
typedef struct {
    unsigned char (*may_stand)(void *); /* 716d80 */
    void (*make_fpc)(void *); /* 70eee0 */
    void (*update)(void *); /* d7f8d0 */
    void (*pose)(void *, float *, double, unsigned char); /* d81ec0 */
    void (*place)(void *, void *, unsigned char); /* 717c30 */
    int (*conn_type)(int); /* 8d3f60 */
    unsigned char (*ship_conn)(void *, void *, int); /* 455f90 */
    unsigned char (*dock_conn)(void *, void *, int); /* 771430 */
    void (*place_tagged)(void *, void *, void *, unsigned char); /* 7176f0 */
    void *(*ship_record)(void *, int); /* 455f20 */
    void *(*dock_record)(void *, int); /* 7713c0 */
    unsigned char (*tag_has)(void *, const int *); /* cb170 */
    unsigned char (*seat_pose)(void *, float *, void *, const int *); /* 75d110, optional (pfslot_seed) */
} pfslot_fns;
typedef struct {
    unsigned char bank[PFOOT_BANK_SIZE]; /* slot k's walking bank while no scope of it is open */
    unsigned char *fpc;
    int walking;
    uint64_t stood_tick, frame_hash, frame_bank,
            frame_pose; /* the receipt's hash; its two halves for the status (fw=) */
    unsigned char frame_state;
    volatile LONG64 getups, kept, stood, sat, ignored, updates, placed, unplaced, lost, tagged;
    unsigned char *reseat;
    uint64_t reseat_id; /* a sit-down in another ship, due in the pass (pfslot_reseat) */
} pfslot_slot;

/* ---- Pins ---- */

#define PFSLOT_PIN_COUNT (sizeof(pfslot_pin_table) / sizeof(*pfslot_pin_table))

/* ---- The pilot chair of slots 2..N ---- */

#define PCHAIR_STOP_REASON 226u
#define PCHAIR_ALLOCATE 0x14b7140u /* SMem::Allocate(size, -, -, -, alignment) */
/* TriggerAnimationEvent's constructor (event, trigger, name, instant, instant) */
#define PCHAIR_EVENT 0x9a1830u
#define PCHAIR_POST 0x99a3f0u /* EventSource::PostEvent(source, event, time, immediate) */
#define PCHAIR_CHARACTER 0x5a3e40u /* (macro) -> the character's properties: +0x368 the chair config */
#define PCHAIR_TRIGGER_ID 0x3148d0u /* (-, &{text, length}) -> the trigger id of that name, 0 none */
#define PCHAIR_EVENT_SIZE 0x48u
#define PCHAIR_EVENT_VTABLE 0x2bab1f0u
#define PCHAIR_MACRO 0x60u /* Player: its macro (7173f0: [player+0x60]) */
#define PCHAIR_CONFIG 0x368u /* the character's chair config, NULL: none */
/* ...its name (a std::string: text or buffer, length +0x10, capacity +0x18) */
#define PCHAIR_CONFIG_NAME 0x300u
#define PCHAIR_CONFIG_DEFAULT 0x11 /* chairconfig_default */
#define PCHAIR_ACTIVATE 6 /* activate_chair */
#define PCHAIR_DEACTIVATE 0x25 /* deactivate_chair (7176f0) */
#define PCHAIR_TARGET_SLOT 0x11e8u /* 7173f0's class test of the target (716e20's is +0x11e0) */
#define PCHAIR_DOMAIN 0x50434841495255ULL /* "PCHAIRU" */
typedef struct {
    void *(*allocate)(size_t, uintptr_t, uintptr_t, uintptr_t, unsigned); /* 14b7140 */
    void *(*event)(void *, int, void *, unsigned char, unsigned char); /* 9a1830 */
    void (*post)(void *, void *, double, unsigned char); /* 99a3f0 */
    unsigned char *(*character)(void *); /* 5a3e40 */
    int (*trigger_id)(uintptr_t, const void *); /* 3148d0 */
} pchair_fns;
typedef struct {
    volatile LONG64 posted, untagged, skipped, instant;
    unsigned seats;
    int config;
} pchair_slot;
#define PCHAIR_PIN_COUNT (sizeof(pchair_pin_table) / sizeof(*pchair_pin_table))

/* ---- The stand-up's base pose (seed) ---- */

#define PFSLOT_SEAT_POSE 0x75d110u /* (component, out PosRot, relative to, &control position) -> found */
#define PFSLOT_FPC_BASE 0x2a0u /* FPC: its base pose (d83220's copy, read by d81ec0) */

/* ---- The stand-up's own pose (settle, a stopgap) ---- */

#define PFSLOT_FPC_OWN 0x20u /* FPC: its MovementController pose (translation, then the three rows) */

/* UI build, part: the batch format, the claim type, the stock UI's struct layouts and the
 * module's types and sizes, gathered from their sections in order; it defines no variable and no
 * function. */

/* ---- The batch format (ours) ---- */

/* UIBUILD_OP_PART (0x50, a Lua-run op) is defined in presentation/ui/replay/ui_replay.h, whose section check
 * names it. */
#define UIBUILD_PART_HEAD 3u /* seq, index, count */
/* A part is an event the queue takes (presentation/ui/replay/ui_replay.h). */
#define UIBUILD_PART_DATA (UIREP_EVENT_FIT - UIBUILD_PART_HEAD)
#define UIBUILD_PARTS_MAX 48u /* of UIREP_QUEUE: room for the slot's other events */
#define UIBUILD_BATCH_MAX (UIBUILD_PARTS_MAX * UIBUILD_PART_DATA)
#define UIBUILD_VERSION 1u
#define UIBUILD_HEAD 2u
#define UIBUILD_RECORD_HEAD 5u
/* Long transfers use a checked stream with a 16-bit index and part count. The short format keeps
 * its original record, string and byte limits. Both formats share the storage below. */
#define UIBUILD_LONG_HEAD 5u
#define UIBUILD_LONG_DATA (UIREP_EVENT_FIT - UIBUILD_LONG_HEAD)
#define UIBUILD_LONG_CHECK 12u
#define UIBUILD_LONG_RECORD_HEAD 7u                        /* kind, id, flags, length u32 */
#define UIBUILD_BATCH_CAP (512u * 1024u)
#define UIBUILD_LONG_PARTS_MAX \
    ((UIBUILD_BATCH_CAP + UIBUILD_LONG_CHECK + UIBUILD_LONG_DATA - 1u) / UIBUILD_LONG_DATA)
/* A long batch in the bulk lane (core/net/bulk_lane.h): one event in its parts' place, the long head with
 * index 0 and count 0, then the record's name (BLANE_ID bytes) and its length (u32): what every client holds
 * already. */
#define UIBUILD_LANE_REF (UIBUILD_LONG_HEAD + 16u + 4u)
_Static_assert(UIBUILD_LANE_REF == UIREP_LANE_REF && BLANE_ID == 16u,
               "the replay's take knows the reference");
#define UIBUILD_LANE_PARTS 3u /* a batch of this many parts or more goes into the lane when it is on */
#define UIBUILD_RECORDS_CAP 255u                           /* the batch's record count is a byte */
#define UIBUILD_STRINGS_CAP 16384u
#define UIBUILD_STR_WIDE 253u                             /* long: a u16 index follows */
#define UIBUILD_RX_STALL 900u
_Static_assert(UIBUILD_LONG_PARTS_MAX <= UINT16_MAX && UIBUILD_LONG_PARTS_MAX <= UIREP_QUEUE / 2u,
               "a long batch's parts fit their head and half the queue");
_Static_assert(UIBUILD_BATCH_MAX <= UIBUILD_BATCH_CAP, "the short batch fits the buffers");
#define UIBUILD_RECORDS_MAX 32u
#define UIBUILD_PAYMENT 10u /* a ship order's payment: its order (tag, record) and the money (u64) */
#define UIBUILD_STRINGS_MAX 250u
#define UIBUILD_STRING_MAX 255u
#define UIBUILD_ARRAY_MAX 255u
#define UIBUILD_ARGS 12u
#define UIBUILD_RING 32u
#define UIBUILD_LUA_MAX 4u /* Lua records 1..4: native_gate_ui_build_core.lua K.LUA */
#define UIBUILD_KIND_PLOT 'P' /* HoloMap BuildPlotPlacementMapBehavior::apply_build_plot_placement */
#define UIBUILD_PLOT_BOX_BYTES 48u   /* +0x1100..+0x112f: half-extents, center offset, radius (3 x vec4) */
#define UIBUILD_PLOT_XFORM_BYTES 64u /* +0x1140..+0x117f: sector-relative transform (4 x vec4) */
#define UIBUILD_TOKEN 0x5842554c44000000ULL /* predicted build task IDs: | batch sequence << 8 | record */
#define UIBUILD_STR_NEW 0xffu
#define UIBUILD_STR_NULL 0xfeu
#define UIBUILD_FLAG_AFTER 1u /* 'N': runs only if the record before answered nonzero */
#define UIBUILD_FLAG_SCOPED 2u /* 'L': made inside a construction scope (factions: the slot's scope) */
#define UIBUILD_FLAG_REACH 4u /* 'N', a plot's resize: its sizes are to be reached, not added (plot.h) */
/* A component argument's tag: zero, a runtime ID with its portable check, the answer of an earlier record. */
enum {
    UIBUILD_REF_ZERO = 0,
    UIBUILD_REF_ID = 1,
    UIBUILD_REF_RESULT = 2
};
/* What a claimed function answers. */
enum {
    UIBUILD_RET_VOID = 0,
    UIBUILD_RET_BOOL,
    UIBUILD_RET_U64,
    UIBUILD_RET_REASON,
    UIBUILD_RET_STRUCT_REASON
};
/* The answer the menu gets at the capture. */
enum {
    UIBUILD_PRED_VOID = 0,
    UIBUILD_PRED_TRUE,
    UIBUILD_PRED_CHECK,
    UIBUILD_PRED_TOKEN,
    UIBUILD_PRED_BIND
};
/* Which slots may use a claim: any, or only inside slot k's scope for the player's inventory. */
enum {
    UIBUILD_SLOTS_ANY = 0,
    UIBUILD_SLOTS_INVENTORY,
    UIBUILD_SLOTS_INVENTORY_ARG,
    UIBUILD_SLOTS_TASK6_PAINT
};
#define UIBUILD_PLAYER_PAINT 0x6bb8u /* U::Player default paint theme pointer (AddBuildTask6) */
#define UIBUILD_FAMILIES (UIREP_FAMILY_BUILD | UIREP_FAMILY_ASSETS)

/* ---- The claims ---- */

/* A claim: a row of uibuild_claims (part claims.h, where the argument spec's letters are listed). */
typedef struct {
    const char *name;
    unsigned family;
    const char *spec;
    unsigned char ret, pred, slots, arg;
    const char *after;
} uibuild_claim;
#define UIBUILD_CLAIMS (sizeof(uibuild_claims) / sizeof(*uibuild_claims))
#define UIBUILD_PLAN_CLAIM "SetConstructionSequenceFromConstructionMap"

/* ---- X4 code this module needs ---- */

/* The stock UI's struct layouts these functions take: the ffi.cdef of menu_ship_configuration.lua and
 * menu_map.lua. The Lua core compares them with ffi.offsetof at the arming. */
typedef struct {
    const char *ammo, *mode;
} uibuild_wsetting;
typedef struct {
    const char *macro, *type;
    size_t slot;
    unsigned char optional;
    uibuild_wsetting setting;
} uibuild_macro2;
typedef struct {
    const char *macro, *path, *group;
    uint32_t count;
    unsigned char optional;
    uibuild_wsetting setting;
} uibuild_group2;
typedef struct {
    const char *macro;
    uint32_t amount;
    unsigned char optional;
} uibuild_ammo;
typedef struct {
    const char *ware;
} uibuild_software;
typedef struct {
    const char *macro;
    unsigned char optional;
} uibuild_vmacro;
typedef struct {
    const char *role;
    uint32_t count;
    unsigned char optional;
} uibuild_crewdata;
typedef struct {
    uibuild_macro2 *weapons;
    uint32_t nweapons;
    uibuild_macro2 *turrets;
    uint32_t nturrets;
    uibuild_macro2 *shields;
    uint32_t nshields;
    uibuild_macro2 *engines;
    uint32_t nengines;
    uibuild_group2 *turretgroups;
    uint32_t nturretgroups;
    uibuild_group2 *shieldgroups;
    uint32_t nshieldgroups;
    uibuild_ammo *ammo;
    uint32_t nammo;
    uibuild_ammo *units;
    uint32_t nunits;
    uibuild_software *software;
    uint32_t nsoftware;
    uibuild_vmacro thruster;
    uint32_t ncrew;
    uibuild_crewdata *crew;
    unsigned char hascrewexperience;
} uibuild_loadout2;
typedef struct {
    const char *role;
    uint64_t seed;
    uint32_t amount;
    int64_t price;
} uibuild_xfer2;
typedef struct {
    uibuild_xfer2 *removed;
    uint32_t nremoved;
    uibuild_xfer2 *added;
    uint32_t nadded;
    uibuild_xfer2 *transferred;
    uint32_t ntransferred;
} uibuild_xferinfo2;
typedef struct {
    int32_t id;
    const char *type;
} uibuild_typeid;
typedef struct {
    uibuild_typeid *blacklists;
    uint32_t nblacklists;
    uibuild_typeid *fightrules;
    uint32_t nfightrules;
    const char *paint;
} uibuild_task6info;
typedef struct {
    uint64_t entity, personcontrollable, seed;
} uibuild_actor;
typedef struct {
    const char *role;
    uint64_t seed;
    uint32_t amount;
} uibuild_xfer;
_Static_assert(sizeof(uibuild_macro2) == 48 && sizeof(uibuild_group2) == 48 && sizeof(uibuild_ammo) == 16 &&
                       sizeof(uibuild_vmacro) == 16,
               "loadout entries");
_Static_assert(sizeof(uibuild_crewdata) == 16 && sizeof(uibuild_loadout2) == 184 &&
                       __builtin_offsetof(uibuild_loadout2, crew) == 168,
               "UILoadout2");
_Static_assert(sizeof(uibuild_xfer2) == 32 && sizeof(uibuild_xferinfo2) == 48 &&
                       sizeof(uibuild_typeid) == 16 && sizeof(uibuild_task6info) == 40,
               "build task");
_Static_assert(sizeof(uibuild_actor) == 24 && sizeof(uibuild_xfer) == 24, "crew");
/* A claimed function called with twelve integer arguments, or with one float. */
typedef uint64_t (*uibuild_call_fn)(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t,
                                    uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
typedef void (*uibuild_float1_fn)(uint64_t, float);
/* Coord3D Get...(UniverseID): the hidden pointer first. */
typedef void *(*uibuild_coord_fn)(void *, uint64_t);
/* GetBuildPlotSize and GetBuildPlotCenterOffset. */
#define UIBUILD_PLOT_SIZE 0x1c9450u
#define UIBUILD_PLOT_CENTER 0x1c9090u
#define UIBUILD_PINS (sizeof(uibuild_pin_table) / sizeof(*uibuild_pin_table))

/* ---- State ---- */

/* The longest faction ID of a slot (uibuild_faction_id), and a slot's entry with its terminating zero. */
#define UIBUILD_FACTION_ID 48u
#define UIBUILD_FACTION_ID_BYTES (UIBUILD_FACTION_ID + 1u)
/* The record reader's arena: four batches. */
#define UIBUILD_ARENA_BYTES (UIBUILD_BATCH_CAP * 4u)
/* X4's functions: where a claimed function is (tests: stand-ins), and the plot's size and centre. */
typedef struct {
    void *(*entry)(unsigned claim); /* where a claimed function is (tests: stand-ins) */
    uibuild_coord_fn plot_size, plot_center; /* GetBuildPlotSize, GetBuildPlotCenterOffset */
} uibuild_fns;
/* A refusal in the ring: its tick, what was refused and why. */
typedef struct {
    uint64_t tick;
    const char *what, *why;
} uibuild_refusal;
/* A slot's received batch (uibuild_rx_slot): its state, parts, the records' answers, strings, hash. */
enum {
    UIBUILD_RX_IDLE = 0,
    UIBUILD_RX_PARTS,
    UIBUILD_RX_READY,
    UIBUILD_RX_LUA
};
typedef struct {
#ifdef X4MP_RUST_UI_BUILD
    unsigned char state, seq, count, next;
    unsigned length;
    unsigned char buf[UIBUILD_BATCH_MAX];
    unsigned at, record, records;
    uint64_t results[UIBUILD_RECORDS_MAX];
    unsigned char ran[UIBUILD_RECORDS_MAX];
    unsigned strings;
    unsigned string_at[UIBUILD_STRINGS_MAX];
    char pool[UIBUILD_BATCH_MAX];
    unsigned pool_length;
    uint64_t hash;
#else
    unsigned char state, seq;
    unsigned count, next, length, want_length;
    uint64_t want_hash, last_tick;
    unsigned char buf[UIBUILD_BATCH_CAP];
    unsigned at, record, records;
    uint64_t results[UIBUILD_RECORDS_CAP];
    unsigned char ran[UIBUILD_RECORDS_CAP];
    unsigned strings;
    unsigned string_at[UIBUILD_STRINGS_CAP];
    char pool[UIBUILD_BATCH_CAP];
    unsigned pool_length;
    uint64_t hash;
#endif
} uibuild_rx;

/* ---- The record writer, the capture, the record reader ---- */

/* A record being written: bounds-checked, nothing lands in the open batch until it is whole. */
typedef struct {
    unsigned char *b;
    unsigned n, capacity;
    const char *why;
    unsigned strings;
#ifdef X4MP_RUST_UI_BUILD
    unsigned string_at[UIBUILD_STRINGS_MAX];
#else
    unsigned *string_at;
#endif
    char *pool;
    unsigned pool_length;
} uibuild_writer;
/* X4's claimed function through the guard's trampoline, with twelve integer arguments. */
typedef uint64_t (*uibuild_tramp_fn)(uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t,
                                     uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
/* A record being read: its bytes, where, why it stopped, its batch, and run or check. */
typedef struct {
    const unsigned char *b;
    unsigned n, at;
    const char *why;
    uibuild_rx *rx;
    int run;
} uibuild_reader;

#include "x4/ui_build/tasks.h"

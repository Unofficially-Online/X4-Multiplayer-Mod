/* UI construct, part: X4's layouts and functions, the record's version and limits, the entry
 * flags, the stock UI's loadout types, the function table and the plan types; it defines no
 * variable and no function. */

/* ---- X4 code this module needs ---- */

/* Ours: the record's version (version 1 is still read), its limits, the fingerprint of no plan and the
 * fingerprint's basis. */
#define UICONS_PLAN_VERSION 2u
#define UICONS_PLAN_V1 1u
#define UICONS_ENTRIES_MAX 200u
#define UICONS_ENTRIES_CAP 8192u
#define UICONS_SPEC_MAX (1024u * 1024u)
#ifndef X4MP_RUST_UI_CONSTRUCT
static unsigned uicons_entries_limit(void) {
#ifdef X4MP_RUST_UI_BUILD
    return UICONS_ENTRIES_MAX;
#else
    return uibuild_stream.enabled ? UICONS_ENTRIES_CAP : UICONS_ENTRIES_MAX;
#endif
}
#endif
#define UICONS_NONE 0xffffu
#define UICONS_BASE_NONE 0x4e4f504c414e3031ULL /* "NOPLAN01": the station has no planned sequence */
#define UICONS_FNV 0x55494355434f4e53ULL /* "UICUCONS" */
/* X4's layouts and functions. */
#define UICONS_HOLOMAP_OF 0x1beb30u /* holomap ID -> U::HoloMap (class 0x3a) or NULL */
#define UICONS_BEHAVIOR 0x2c0u /* U::HoloMap: its behaviour; vfunc +0x18 (kind 2) = a construction map */
#define UICONS_BEHAVIOR_KIND 3u
#define UICONS_BEHAVIOR_SEQUENCE 0x300u /* ConstructionMapBehavior: the sequence being edited */
#define UICONS_MACRO_LOOKUP 0xa2f0d0u /* MacroDB find: (db, {name, length}*, 0) -> U::Macro or NULL */
#define UICONS_MACRO_DB 0x6cf1628u
#define UICONS_MACRO_NAME 0x20u /* U::Macro: std::string */
#define UICONS_MACRO_DEF 0x48u /* U::Macro: its component definition */
/* A definition: its connections' begin and end, sorted by the name's hash at +8. */
#define UICONS_DEF_CONNECTIONS 0x170u
#define UICONS_CONNECTION_SIZE 0x160u
#define UICONS_CONNECTION_HASH 8u
#define UICONS_CONNECTION_NAME 0x10u /* std::string */
/* A sequence entry: its ID, macro, connection, predecessor, its connection, transform, upgrade plan, three
 * flags. */
#define UICONS_ENTRY_SIZE 0x210u
#define UICONS_E_ID 0x0u
#define UICONS_E_MACRO 0x8u
#define UICONS_E_CONNECTION 0x10u
#define UICONS_E_PRED 0x18u
#define UICONS_E_PRED_CONNECTION 0x20u
#define UICONS_E_TRANSFORM 0x30u /* 64 bytes: position (x, y, z, w) and three rotation rows */
#define UICONS_E_UPGRADE 0x70u
#define UICONS_E_FIXED 0x208u
#define UICONS_E_FLAG 0x209u
#define UICONS_E_BOOKMARK 0x20au
/* A sequence: the entries vector, the bookmark index vector (+0x18), current bookmark (+0x30), flag
 * (+0x34). */
#define UICONS_SEQUENCE_SIZE 0x38u
#define UICONS_PLANNED_SLOT 576u /* Container vfunc +0x1200: the planned sequence or NULL (0x3f48a0) */
#define UICONS_IS_CLASS_SLOT 572u /* +0x11e0 */
#define UICONS_IS_DERIVED_SLOT 573u /* +0x11e8 */
#define UICONS_CLASS_CONTAINER 0x62u
#define UICONS_CLASS_BUILD_PARENT 0x6fu
#define UICONS_PARENT 0x70u
#define UICONS_REFS 0x40u /* XLib reference count (+0x40), state (+0x44), its interface at +0x38 */
#define UICONS_BUILD_CONTEXT 0x3f76f0u
#define UICONS_ALLOCATE 0x14b7140u
#define UICONS_BUILD_TASK 0x3aa1d0u /* U::BuildTask's constructor */
#define UICONS_BUILD_TASK_SIZE 0x390u
#define UICONS_UPGRADE_EMPTY 0xe2acd0u
#define UICONS_UPGRADE_INIT 0xf16d0u
#define UICONS_UPGRADE_FREE 0xf03c0u
#define UICONS_UPGRADE_FROM 0x16ede0u
#define UICONS_LOADOUT 0x1cb770u /* GetConstructionMapItemLoadout2 */
#define UICONS_LOADOUT_COUNTS 0x1cba20u /* GetConstructionMapItemLoadoutCounts2 */
#define UICONS_STATION_VTABLE 0x2b764d8u
#define UICONS_PLANNED_FN 0x3f48a0u
/* U::Object::GetTrueOwner (+0x1620): the owner faction (the trade family's reading) */
#define UICONS_OWNER_SLOT 708u
#define UICONS_OWNER_FN 0x352b10u
#define UICONS_CID_COUNTER 0x38f4dd0u
#define UICONS_CID_LOCK 0x3d6b940u
/* Ours: the flags of an entry in the record. */
enum {
    UICONS_F_FIXED = 1,
    UICONS_F_FLAG = 2,
    UICONS_F_BOOKMARK = 4,
    UICONS_F_LOADOUT = 8
};
/* Ours: an entry's head byte in a version 2 record: the flags, then what follows the head. */
enum {
    UICONS_H_FLAGS = 15,
    UICONS_H_ID = 1 << 4,       /* a varint: the zigzag of the ID minus the previous present ID */
    UICONS_H_PRED = 1 << 5,     /* a varint: the entry's index - 1 - its predecessor's */
    UICONS_H_ROTATION = 1 << 6, /* the rotation is one of the 24 axis rotations: a byte, its code */
    UICONS_H_RESERVED = 1 << 7
};
#define UICONS_ROTATIONS 24u
/* A version 2 writer's loadouts: distinct ones kept, their keys' bytes, the longest key kept. */
#define UICONS_LOADOUT_CLASSES 256u
#define UICONS_LOADOUT_KEYS (64u * 1024u)
#define UICONS_LOADOUT_KEY_MAX 4096u
#define UICONS_PINS (sizeof(uicons_pin_table) / sizeof(*uicons_pin_table))
/* The stock UI's UILoadout (version 1: GetConstructionMapItemLoadout2's and the converter's), its counts. */
typedef struct {
    const char *macro, *type;
    size_t slot;
    unsigned char optional;
} uicons_macro1;
typedef struct {
    const char *macro, *path, *group;
    uint32_t count;
    unsigned char optional;
} uicons_group1;
typedef struct {
    uicons_macro1 *weapons;
    uint32_t nweapons;
    uicons_macro1 *turrets;
    uint32_t nturrets;
    uicons_macro1 *shields;
    uint32_t nshields;
    uicons_macro1 *engines;
    uint32_t nengines;
    uicons_group1 *turretgroups;
    uint32_t nturretgroups;
    uicons_group1 *shieldgroups;
    uint32_t nshieldgroups;
    uibuild_ammo *ammo;
    uint32_t nammo;
    uibuild_ammo *units;
    uint32_t nunits;
    uibuild_software *software;
    uint32_t nsoftware;
    uibuild_vmacro thruster;
} uicons_loadout1;
typedef struct {
    uint32_t nweapons, nturrets, nshields, nengines, nturretgroups, nshieldgroups, nammo, nunits, nsoftware;
} uicons_counts1;
_Static_assert(sizeof(uicons_macro1) == 32 && sizeof(uicons_group1) == 32 && sizeof(uicons_loadout1) == 160 &&
                       __builtin_offsetof(uicons_loadout1, thruster) == 144,
               "UILoadout");
_Static_assert(sizeof(uicons_counts1) == 36, "UILoadoutCounts");
/* X4's functions (tests: stand-ins); virtual calls go through the objects' own tables. */
typedef struct {
    void *(*holomap)(uint64_t);
    void *(*macro)(void *db, const void *view, uint64_t zero);
    void (*counts)(uicons_counts1 *, uint64_t holomap, size_t idx, uint64_t defensible, uint64_t module);
    void (*loadout)(uicons_loadout1 *, uint64_t holomap, size_t idx, uint64_t defensible, uint64_t module);
    unsigned char (*upgrade_empty)(const void *);
    void *(*upgrade_init)(void *);
    void (*upgrade_free)(void *);
    void (*upgrade_from)(void *plan, void *macro, const uicons_loadout1 *);
    void **(*build_context)(void *container, void **out);
    void *(*allocate)(size_t, uint64_t, uint64_t, uint64_t, uint32_t alignment);
    void *(*build_task)(void *task, void **container, void **parent, void *faction, void *sequence,
                        uint32_t bookmark, uint64_t zero);
} uicons_fns;
/* A plan as the record carries it, and its entries. */
typedef struct {
    uint64_t id;
    const char *macro, *conn, *pred_conn;
    unsigned pred;
    uint32_t transform[16];
    unsigned char flags;
    uicons_loadout1 *loadout;
    void *macro_ptr, *conn_ptr, *pred_conn_ptr;
} uicons_entry;
typedef struct {
    uint64_t base;
    uint32_t plot[6], bookmark;
    unsigned char seq_flag;
    unsigned count;
    uicons_entry e[UICONS_ENTRIES_CAP];
} uicons_plan;
/* A version 2 record being written: the last present ID, and each distinct loadout so far: its key (its
 * bytes with every string a pool index; the pool maps texts to indexes one to one) and its last entry. */
typedef struct {
    uint64_t previous;
    unsigned classes, used;
    unsigned at[UICONS_LOADOUT_CLASSES], length[UICONS_LOADOUT_CLASSES], last[UICONS_LOADOUT_CLASSES];
    unsigned char keys[UICONS_LOADOUT_KEYS];
} uicons_v2_out;

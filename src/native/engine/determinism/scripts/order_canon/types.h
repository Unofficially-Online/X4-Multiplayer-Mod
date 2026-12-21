#include "diagnostics/mem_count/session.h"
/* Order canon, part: the limits, modes, pick sites and the comparator's original bytes, the function and
 * row types of both halves (included first by order_canon.h, and by rust.h when the module is Rust). */

/* ---- X4 facts and limits ---- */

#define OC_PICKS 14u
/* the candidate pick that GenerateLoadout calls */
#define OC_TARGET X4_RVA_DEFENSIBLE_PICK_EQUIPMENT_CANDIDATE
#define OC_LESS_SITE 0xcca8bfu /* the table comparator's compare of the values themselves */
#define OC_LESS_BACK 0xcca8cau /* after the three replaced instructions */
#define OC_LESS_SIZE 11u
#define OC_LESS_SHA "2560d50ea78fe4306bface1ff13aaf7a28076ddc1a1c9543e31f6b3dc88b94a1"
#define OC_STOP_REASON 173u /* 172 loadout order */
#define OC_RING 8192u /* rows kept */
#define OC_SHOWN 4u /* macros named in a row */
#define OC_STUB_PICK 0x00u /* the stubs' places on our page */
#define OC_STUB_LESS 0x40u
#define OC_TYPE_WARE X4_VALUE_SCRIPT_VALUE_TYPE_WARE /* script value types */
#define OC_TYPE_FACTION 0x49
#define OC_TYPE_MACRO X4_VALUE_SCRIPT_VALUE_TYPE_MACRO
#define OC_WARE_ID X4_OFF_WARE_ID /* the ID string in a ware and in a macro */
#define OC_MACRO_ID X4_OFF_MACRO_NAME
enum {
    OC_OFF = 0,
    OC_OBSERVE = 1,
    OC_CANONICAL = 2
};
static const struct {
    uint32_t site;
    const char *sha;
} oc_picks[OC_PICKS] = {
        {0x5065feu, "5d4e33d8d1174c682669c3e5eab3b5611d2c89f1b047799a44105e5aa4124423"},
        {0x506638u, "cd5f8e8de30ba4f4726fda10cefb4a708bc92b4b0772ed00bdf89529d4e3a50d"},
        {0x506b5au, "020f7103cc79e2ef034f3a4545b9bfeaaab565d2805b27feb3e983e03cf87287"},
        {0x506b90u, "7135051389c97c4f8a19a8765b3e0153cc41083d1f76a29f1a7f500fb403bfe8"},
        {0x506f06u, "e92fe4e94b2eea9f6c1aeef4de18f6dde4f96c239c082e1d93ef9f772928603c"},
        {0x50737au, "c0726a17e4f01fb00bdd1d7ca5831716ab34a5c2cad5280c4c35aed80b127d89"},
        {0x5073bau, "a74533857961d2f2cb6bf77fa01f3ece06fe6694fb599c30bd2b806722bb7830"},
        {0x507a11u, "ecd1a1e5be562dbc64bc124049655ea5d889cacdcdd4dd83e83bf3db73b281e0"},
        {0x507a4au, "4e555f6187d2cc685abedaf88ff4c07c3ed3f2ff71838fb5b74b84773a5985d1"},
        {0x507f26u, "d619d321f90e098e8c9d807a184fead2c3afad914f555115ea572db5706add3e"},
        {0x507f5eu, "12dee695aff4d7165493179b90ec3e42f4f3ba71e134876680532499f462b588"},
        {0x5086a0u, "9720819bfc2f8351e4ad5375bdedf07c932334f17a24f9656cc234606211c7ff"},
        {0x508e9fu, "c3c495412dad6bff4d87286402b7d3bcf54c59e9f3e2b1192d894127947e352a"},
        {0x508ed9u, "8b8d49773fd6da91bc35c934ed303a4c2b41676873e6bac8982aae0d3be62da9"},
};
static const unsigned char oc_less_orig[OC_LESS_SIZE] = {0x48, 0x8b, 0x47, 0x08, 0x48, 0x39,
                                                         0x43, 0x08, 0x0f, 0x92, 0xc0};

typedef uint64_t (*oc_fn)(void *, void *, void *, void *, void *, void *, void *, void *);
/* One row of the window: written by the picking thread, published by `ready` = its index. */
typedef struct {
    volatile LONG64 ready;
    uint64_t tick, ptr[OC_SHOWN];
    uint32_t site, count;
    char name[OC_SHOWN][LL_ROW_NAME];
    uint8_t moved;
} oc_row_t;

/* ---- Address order census: limits and records ---- */

#define AO_IDS_PER_ROW 32u
#define AO_RING 8192u /* rows kept */
#define AO_MAX 200000u /* entries of one map at most */
#define AO_MACRO_DB X4_RVA_MACRO_DB_INSTANCE
#define AO_MACRO_MAP X4_OFF_MACRO_DB_DATABASE_MAP
#define AO_WARE_DB X4_RVA_WARE_DB_DATABASE
#define AO_WARE_MAP X4_OFF_WARE_DB_DATABASE_MAP
typedef struct {
    uint64_t address;
    uint32_t id;
} ao_entry_t;
typedef struct {
    uint32_t ids[AO_IDS_PER_ROW];
    uint64_t at;
    uint32_t total, part, count;
    uint8_t when, kind, partial;
} ao_row_t;

/* UI inventory family, part: the module's constants and types; it defines no variable and no function.
 * Included first by ui_inventory.h. The Rust port's shell (rust.h) includes it too: C and Rust read one
 * layout. */

/* ---- The event codec's limits and tags (native_gate_ui_replay_core.lua) ---- */

#define UIINV_KIND_DROP 3u
#define UIINV_KIND_DROP_PART 14u
#define UIINV_WARE_MAX 64u /* the codec's STRING_MAX */
#define UIINV_DROP_WARES 15u /* 1 + 2 * wares values stay inside the codec's ITEMS_MAX (32) */
#define UIINV_DROP_WARES_MAX 64u
#define UIINV_DROP_EVENTS 34u
#define UIINV_TAG_FALSE 1u
#define UIINV_TAG_TRUE 2u
/* Each part holds at least two complete wares. The final event holds the count, box and one ware. */
_Static_assert(3u + 2u * (2u + UIINV_WARE_MAX + 9u) <= UIREP_EVENT_FIT &&
                       2u + 9u + (2u + UIINV_WARE_MAX) + (2u + UIINV_WARE_MAX + 9u) <= UIREP_EVENT_FIT &&
                       (UIINV_DROP_WARES_MAX + 1u) / 2u + 1u <= UIINV_DROP_EVENTS,
               "a complete drop fits the piece array");
typedef struct {
    unsigned length;
    unsigned char data[UIREP_EVENT_FIT];
} uiinv_drop_piece;
#define UIINV_TAG_NIL 0u /* native_gate_ui_replay_core.lua TAG */
#define UIINV_TAG_NUMBER 3u
#define UIINV_TAG_STRING 4u
typedef struct {
    const char *ware;
    int32_t amount;
} uiinv_ware_amount; /* the stock UIWareAmount (16 bytes) */
_Static_assert(sizeof(uiinv_ware_amount) == 16, "UIWareAmount");

/* ---- The recorded exports ---- */

/* Argument letters (native_gate_ui_inventory_core.lua K.FFI): I a UniverseID, s a string, q an int64, Q a
 * 64-bit ID that is no component (this client's trade deal or diplomatic event; the Lua half makes it
 * portable), b a bool. */
#define UIINV_CALLS 11u

/* ---- State ---- */

/* One money row plus a full batch of the longest blueprint names. */
#define UIINV_RECORD_MAX 20480u
#define UIINV_RECORD_ITEMS 240u /* native_gate_ui_inventory_core.lua K.PURCHASE_ITEMS_MAX */
_Static_assert(UIINV_RECORD_ITEMS * (15u + UIINV_WARE_MAX + 1u) + 160u < UIINV_RECORD_MAX,
               "the inventory record must hold a full purchase");

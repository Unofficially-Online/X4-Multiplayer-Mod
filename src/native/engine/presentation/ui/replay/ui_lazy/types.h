#include "diagnostics/mem_count/session.h"
/* UI lazy, part: the constants and types of every part. */

/* ---- Constants and types ---- */

#define UL_TARGETS 12u
#define UL_STOP_REASON 170u /* 155 stock piloting, 160-164 virtual players, 165 Jolt, 166-169 camera */
#define UL_RING 16384u
#define UL_CHAIN 6u
#define UL_STUB 0x40u
enum {
    UL_OFF = 0,
    UL_OBSERVE = 1,
    UL_BLOCK = 2,
    UL_KEY = 3
};
#define UL_KEY_DOMAIN 0x58344c554c4b4559ULL /* "X4LULKEY" */
enum {
    UL_CARGO = 0,
    UL_TRADE = 1,
    UL_UNITS = 2,
    UL_BUILD = 3,
    UL_MAP = 4,
    UL_NOTE = 5,
    UL_NEED = 6,
    UL_MONEY = 7,
    UL_ORDERS = 8,
    UL_RESERVED = 9,
    UL_RESERVED_ALL = 10,
    UL_CARGO_AFTER = 11
};
#define UL_RESERVED_LIST 0x980u /* of a container: its reservations' begin, end, end of the room */
#define UL_RESERVED_ENTRY 0x30u /* one reservation; plain data */
typedef void (*ul_cargo_fn)(void *, double, uint64_t);
typedef uint64_t (*ul_trade_fn)(void *, uint64_t, uint64_t, uint64_t);
typedef uint64_t (*ul_units_fn)(void *, void *, uint64_t);
typedef void (*ul_build_fn)(void *, double, uint64_t);
typedef void (*ul_map_fn)(void *, void *);
typedef void (*ul_note_fn)(void *, void *, double);
typedef void *(*ul_need_fn)(void *, double, uint64_t, uint64_t);
typedef int64_t (*ul_money_fn)(void *);
typedef void (*ul_orders_fn)(void *);
typedef uint64_t (*ul_reserved_fn)(void *, void *, void *, uint64_t, uint64_t, uint64_t, uint64_t);
typedef uint64_t (*ul_cargo_after_fn)(void *, uint64_t);
/* One row: written by the call's thread, read by ul_row. */
typedef struct {
    volatile LONG64 ready;
    uint64_t tick, key, a1, a2, state;
    uint32_t chain[UL_CHAIN];
    uint8_t target, klass, blocked, lua, other;
} ul_row_t;
/* (target, the call's image return address, the one above it) -> count (query.h; tests read the table). */
#define UL_CALLERS 1024u
typedef struct {
    uint32_t c0, c1, count;
    uint8_t target, used;
} ul_caller_t;

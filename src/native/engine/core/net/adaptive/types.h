/* Adaptive, part: the schedule's sizes, the stop reasons and the record types; it defines no variable and no
 * function. Included first by core/net/adaptive.h, and by adaptive/rust.h when the module is Rust. */

/* gate.poll()'s fields take the Lua state (core/gate_lua_abi.h declares it later in the unit) */
typedef struct lua_State lua_State;
#define LOCKSTEP_ADAPTIVE 1
/* the newest entries kept (a ring by epoch-1); a schedule of one pilot delay has at most these */
#define ADAPT_ENTRIES 32u
#define ADAPT_EPOCH_MAX 1000000u
#define ADAPT_LOOK 8u /* entries a tick near now can be governed by */
#define ADAPT_STOP_PLAN 190u
#define ADAPT_STOP_SOURCE 191u
#define ADAPT_STOP_QUIET 192u
#define ADAPT_STOP_DROPPED 193u
#define ADAPT_STOP_PILOT 194u
#define ADAPT_PILOT_MAX 30u /* PILOT_DELAY_MAX */
#define ADAPT_KMAX_MAX 24u /* protocol 5 kmax ceiling (120 Hz WAN); permit lag up to ADAPT_KMAX_MAX + 1 */
#define ADAPT_STOP_FORWARD 114u /* a tick run on forwarded copies: its permit names other inputs */
#define ADAPT_STOP_FORWARD_TWICE 115u /* two different forwarded copies of one proposal */
#define ADAPT_FWD_RING 64u
#define ADAPT_PART_TEXT 1024u /* bytes of a permit's text in one part; the relay cuts there too (PART_TEXT) */
#define ADAPT_PARTS_MAX 4u    /* parts at most: 4,096 bytes; eight full blobs make a permit of 3,938 */
#define ADAPT_PARTS_RING 64u  /* permits in parts kept, by tick: wider than every window */
#define ADAPT_CARRY_MAX 3u    /* older reports a new one takes along at most (NGCARRY: a line with losses) */
typedef struct {
    uint64_t start;
    unsigned lag, pilot;
} adapt_entry;
typedef struct {
    uint64_t tick, source;
    int used, gap;
    unsigned epoch, mask;
    adapt_entry entry;
    char blobs[GATE_CLIENTS_MAX][GATE_BLOB_HEX_MAX + 1];
} adapt_permit;
/* One permit still coming in parts (tick 0: a free slot; have: a bit per part). */
typedef struct {
    uint64_t tick;
    unsigned total, check, have;
    char text[ADAPT_PARTS_MAX * ADAPT_PART_TEXT];
} adapt_parts_row;
/* Forwarding: the copies by proposal tick (have: a bit per slot), the ticks run on them (checked against
 * their permits), F. */
typedef struct {
    uint64_t source;
    unsigned have, used;
    char blobs[GATE_CLIENTS_MAX][GATE_BLOB_HEX_MAX + 1];
} adapt_fwd;
typedef struct {
    uint64_t tick, source;
    unsigned used, mask;
    int gap;
    char blobs[GATE_CLIENTS_MAX][GATE_BLOB_HEX_MAX + 1];
} adapt_run;

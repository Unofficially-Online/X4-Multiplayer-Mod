/* Pilot early, part: the ledger's rows and the join section's numbers (C in both builds). */

#define PEARLY_ROWS 64u
/* The join section and its ABORT record (tools/dev/native_gate_join.py: version, op, slot, tick, reason). */
#define PEARLY_SECTION_JOIN 0x4au
#define PEARLY_JOIN_VERSION 1u
#define PEARLY_JOIN_ABORT 5u
#define PEARLY_ABORT_BYTES 8u
typedef struct {
    uint64_t tick;
    uint32_t hash;
} pearly_row;

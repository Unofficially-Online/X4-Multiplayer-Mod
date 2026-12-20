/* Tick rate part: the stop reason, the ring and limit constants and the entry record (C neighbours and
 * tests use them). Included first by core/tick_rate.h and by the generated rust.h. */

#define TRATE_STOP_REASON 232u
#define TRATE_RING 8u /* entries kept to check older permits' copies */
#define TRATE_LEAD 36u /* relay: N at least this far past the newest permit (> GATE_FORWARD_MAX) */
#define TRATE_LOAD_US 500000u /* a load report twice a second */
#define TRATE_STALL_US 1000000u /* a step period over this is a stall, not load */
#define TRATE_TEST_MS_MAX 200u
typedef struct {
    uint64_t epoch, start;
    unsigned hz;
} trate_entry;

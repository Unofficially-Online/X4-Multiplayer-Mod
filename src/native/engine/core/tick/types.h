/* Tick part: the rate limits, the pacing constants and the pace record (render, tick_rate, the tests and the
 * portable transport use them). Included first by core/tick.h and by the generated rust.h. */

#define GATE_TICK_HZ_DEFAULT 60u
#define GATE_TICK_HZ_MIN 20u
#define GATE_TICK_HZ_MAX 120u
#define GATE_PACE_CATCHUP_MS 250
#define GATE_PACE_SPIN_US 1000
/* Inputs held after the deadline move the origin by the difference plus this cushion. */
#define GATE_PACE_SLIP_CUSHION_US 2000
/* gate_wait_pause: yield below this wait, nap on a high-resolution timer below the spin limit, then
 * Sleep(1). */
#define GATE_WAIT_YIELD_US 200
#define GATE_WAIT_NAP_US 100
#define GATE_WAIT_SPIN_US 20000
typedef struct {
    int64_t origin;
    uint64_t count, rebases, slips;
    int64_t slipped;
    int debt_on;
    int64_t debt, debt_paid;
    uint64_t holds, debt_made, debt_steps, debt_dropped;
} gate_pace_state;

/* Pilot foot slots, part: what it declares of pilot_helm, defined after it (players/slots/pilot_helm.h).
 * Both builds include it (the Rust one through rust.h): pilot_helm's C and its shell's imports use these. */

static int phelm_sit(unsigned k, int told);
static void phelm_stand(unsigned k);
static int phelm_status(char *out, size_t capacity);
static int phelm_armed; /* native_gate_pilot_helm; phelm_failed: players/input/pilot_inputs.h */

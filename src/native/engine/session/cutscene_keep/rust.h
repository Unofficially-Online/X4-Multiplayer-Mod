/* session/cutscene_keep in Rust (src/native/rust/engine/session/cutscene_keep): what the C unit sees while
 * selected (X4MP_RUST_CUTSCENE_KEEP). Variables are the Rust state's fields; functions are the Rust exports. */
#ifndef X4_RUST_SHELL_CUTSCENE_KEEP_H
#define X4_RUST_SHELL_CUTSCENE_KEEP_H
#ifndef X4_RUST_BRIDGE
#error "session/cutscene_keep in Rust needs the Rust bridge (-DX4_RUST_BRIDGE)"
#endif
#ifndef X4_GATE_UNIT
#include "x4/rust_standalone.h" /* a test program without core/gate.c */
#endif
#include "x4/cutscene/lengths.h"

/* ---- State: the Rust fields under the C names ---- */

int *x4ckeep_state_ckeep_armed(void);
#define ckeep_armed (*x4ckeep_state_ckeep_armed())
int *x4ckeep_state_ckeep_patched(void);
#define ckeep_patched (*x4ckeep_state_ckeep_patched())
const char **x4ckeep_state_ckeep_why(void);
#define ckeep_why (*x4ckeep_state_ckeep_why())

/* ---- Functions ---- */

int x4ckeep_ckeep_pins(uint8_t *base);
static inline int ckeep_pins(uint8_t *base) {
    return x4ckeep_ckeep_pins(base);
}
int x4ckeep_ckeep_swap(uint8_t *site, uint64_t expected, uint64_t value);
static inline int ckeep_swap(uint8_t *site, uint64_t expected, uint64_t value) {
    return x4ckeep_ckeep_swap(site, expected, value);
}
int x4ckeep_ckeep_arm_at(uint8_t *base);
static inline int ckeep_arm_at(uint8_t *base) {
    return x4ckeep_ckeep_arm_at(base);
}
int x4ckeep_ckeep_arm(void);
static inline int ckeep_arm(void) {
    return x4ckeep_ckeep_arm();
}
int x4ckeep_ckeep_status(char *out, size_t capacity);
static inline int ckeep_status(char *out, size_t capacity) {
    return x4ckeep_ckeep_status(out, capacity);
}
int x4ckeep_ckeep_install_at(uint8_t *base);
static inline int ckeep_install_at(uint8_t *base) {
    return x4ckeep_ckeep_install_at(base);
}
int x4ckeep_cutscene_keep_install(int flags);
static inline int cutscene_keep_install(int flags) {
    return x4ckeep_cutscene_keep_install(flags);
}
int x4ckeep_cutscene_keep_stop_due(void);
static inline int cutscene_keep_stop_due(void) {
    return x4ckeep_cutscene_keep_stop_due();
}
void x4ckeep_cutscene_keep_restore(void);
static inline void cutscene_keep_restore(void) {
    x4ckeep_cutscene_keep_restore();
}
int x4ckeep_cutscene_keep_status(char *out, size_t capacity);
static inline int cutscene_keep_status(char *out, size_t capacity) {
    return x4ckeep_cutscene_keep_status(out, capacity);
}
#endif /* X4_RUST_SHELL_CUTSCENE_KEEP_H */

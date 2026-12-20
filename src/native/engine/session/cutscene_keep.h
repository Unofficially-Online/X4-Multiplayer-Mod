/* native_gate_cutscene_keep (opt-in). Keep the video lengths for the life of this game process.
 * Later loads reuse the same catalog contents. A failed validation leaves normal loading available. */
#ifndef X4MP_RUST_CUTSCENE_KEEP /* the C module; Rust: src/native/rust/engine/session/cutscene_keep */
#include "x4/cutscene/lengths.h"

static int ckeep_armed, ckeep_patched;
static const char *ckeep_why = "-";

static int ckeep_arm_at(unsigned char *base) {
    if (ckeep_armed) {
        return 1;
    }
    if (!ckeep_pins(base)) {
        ckeep_why = "cutscene_keep_pins";
        return 0;
    }
    unsigned char *const site = X4B(base, CKEEP_SITE);
    uint64_t word = 0;
    memcpy(&word, site, 8);
    if (word != CKEEP_PATCHED && !ckeep_swap(site, CKEEP_ORIGINAL, CKEEP_PATCHED)) {
        ckeep_why = "cutscene_keep_install";
        return 0;
    }
    ckeep_patched = 1;
    ckeep_why = "-";
    ckeep_armed = 1;
    return 1;
}

static int ckeep_arm(void) {
    return ckeep_arm_at(image);
}

static int ckeep_status(char *out, size_t capacity) {
    int n = snprintf(out, capacity, "cutscene_keep=%d:%d why=%s", ckeep_armed, ckeep_patched, ckeep_why);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#else
#include "session/cutscene_keep/rust.h"
#endif /* X4MP_RUST_CUTSCENE_KEEP */

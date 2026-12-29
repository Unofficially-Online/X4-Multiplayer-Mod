/* Region RNG, part kept in C in both builds: the Move hook X4 calls through U::Region's vtable slot (it
 * reads the thread's word with interrupt_rng() outside the scope's SEH funclet and calls the scope), the
 * pins and the slot check. The hook's address must be the one the slot holds; the core has no vtable-slot
 * hook with a TEB read yet (RESHAPE/CORE-REQUESTS.md "region_rng"). */

#include "determinism/random/region_rng/hold.h"

/* noinline keeps the TEB read out of the SEH funclet of the scope. */
static __attribute__((noinline)) void region_rng_move(void *self) {
    if (region_rest_step()) {
        return;
    }
    region_rng_run((region_rng_fn)(X4P(REGION_RNG_MOVE)), interrupt_rng(), self);
}

/* ---- The site ---- */

/* Pins: X4's Move and the DamageField update, and both vtable slots. */
#ifndef REGION_RNG_OWN_PLATFORM
static int region_rng_pinned(void) {
    return hash_ok(X4P(REGION_RNG_MOVE), REGION_RNG_MOVE_LENGTH,
                   "2881619c10d25c81e817fb6a142740b71fe32c99d4ec22ebd43c0a838a9a4ef7") &&
           hash_ok(X4P(REGION_RNG_FIELD_UPDATE), REGION_RNG_FIELD_UPDATE_LENGTH,
                   "9717109c4eaf193fe03575f6cf27297cca1600a766d94820327ead9bd275fc79") &&
           *(void **)(X4P(REGION_RNG_SLOT)) == (void *)(X4P(REGION_RNG_MOVE)) &&
           *(void **)(X4P(REGION_RNG_FIELD_SLOT)) == (void *)(X4P(REGION_RNG_FIELD_UPDATE));
}
#endif

static int region_rng_owned(void) {
    return !region_rng_installed || *(void **)(X4P(REGION_RNG_SLOT)) == (void *)region_rng_move;
}

/* Gate, part: what the workers of X4MP_FIGHT_GUNS (Rust perf/fight_guns: weapons and bullets on every core) ask of the
 * hooks that are C. The first five are NULL while that station is off: each of those places then costs one load. Written
 * on the frame thread between two steps, read by any thread. */
#ifndef X4MP_GATE_FIGHT_GUNS_H
#define X4MP_GATE_FIGHT_GUNS_H
typedef struct {
    /* Rust's, for the hooks */
    int (*weapon)(void *object);  /* a weapon's Move: 1 = listed, it runs after the walk */
    int (*bullet)(void *object);  /* a bullet's Move: the same */
    void (*animation)(void);      /* a sampled animation would go on to its next state: a worker's weapon does not return */
    int (*casting)(void);         /* this thread flies a bullet on a worker: the ray alone, then ray() */
    void (*ray)(void *system, const float *origin, const float *ray, const uintptr_t *tail, int hit); /* a hit does
                                                                                                         not return */
    /* C's, for Rust (x4/rust_bridge.h fills them) */
    void (*claims)(void *bullet, void *system, const float *origin, const float *ray, const uintptr_t *tail);
} fight_guns_hooks;
static fight_guns_hooks fight_guns;
#endif

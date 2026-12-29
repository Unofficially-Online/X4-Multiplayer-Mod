/* Region RNG, part kept in C in both builds: no region steps while `on` is set, which a joiner sets between
 * its load and its admission (session/join/join_load/hold.h). Included by region_rng/c_kept.h only. */
typedef struct {
    volatile LONG on;
    volatile LONG64 steps; /* left out */
} region_rest_state;
static region_rest_state *region_rest(void) {
    static region_rest_state state;
    return &state;
}
static int region_rest_step(void) {
    region_rest_state *rest = region_rest();
    if (!InterlockedCompareExchange(&rest->on, 0, 0)) {
        return 0;
    }
    InterlockedIncrement64(&rest->steps);
    return 1;
}

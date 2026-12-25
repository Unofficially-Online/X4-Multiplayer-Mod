/* Spawn RNG, part: the entry, the thunk slot, the domain, the ring size, the stop reason, the modes and the
 * two records (determinism/random/spawn_rng.h). Both builds include it: the C module and the Rust shell; the
 * Linux gate (SPAWN_RNG_OWN_PLATFORM) brings its own entry. */

#ifndef SPAWN_RNG_OWN_PLATFORM
#define SPAWN_RNG_ENTRY 0xc841b0u
#define SPAWN_RNG_THUNK 3072u
#define SPAWN_RNG_STATION_ENTRY 0xc88820u
#define SPAWN_RNG_STATION_THUNK 3136u
#define SPAWN_RNG_STATION_LOADOUT_ENTRY 0xc86860u
#define SPAWN_RNG_STATION_LOADOUT_THUNK 3200u
#define SPAWN_RNG_GOD_PROD_ENTRY 0x5e28e0u
#define SPAWN_RNG_GOD_PROD_THUNK 3264u
#define SPAWN_RNG_GOD_STATION_ENTRY 0x5e4cd0u
#define SPAWN_RNG_GOD_STATION_THUNK 3392u
#define SPAWN_RNG_RESAREA_ENTRY X4_RVA_RESOURCE_AREA_CONSTRUCT
#define SPAWN_RNG_RESAREA_THUNK 3456u
#define SPAWN_RNG_MT_TARGET X4_RVA_MASS_TRAFFIC_MAKE_REAL_SHIP
#define SPAWN_RNG_MT_CALL_MOVE X4_RVA_MASS_TRAFFIC_MAKE_REAL_CALL_MOVE_SITE
#define SPAWN_RNG_MT_CALL_DIRECT X4_RVA_MASS_TRAFFIC_MAKE_REAL_CALL_DIRECT_SITE
#define SPAWN_RNG_MT_THUNK 3584u
#define SPAWN_RNG_MT_ORD_SLOTS 256u
#endif
#define SPAWN_RNG_DOMAIN 0x58344c5350574e31ULL /* "X4LSPWN1" */
#define SPAWN_RNG_RESAREA_DOMAIN 0x58344c5352415231ULL /* "X4LSRAR1" */
#define SPAWN_RNG_MT_DOMAIN 0x58344c534d543031ULL /* "X4LSMT01" */
#define SPAWN_RNG_RING 1024u
#define SPAWN_RNG_STOP_REASON 110u
enum {
    SPAWN_RNG_OBSERVE = 0,
    SPAWN_RNG_KEY = 1
};
typedef struct {
    uint64_t *word;
    uint64_t saved, state, key, entry, tick;
    unsigned phase, ui, active;
    uint64_t site;
    uint32_t chain[4];
    uintptr_t at;
} spawn_rng_scope;   /* site: Generate's return RVA; chain: the image frames above it */
typedef struct {
    uint64_t tick, state, key, caller, entry, exit;
    uint32_t draws, phase, ui, normal, mode;
    uint64_t site;
    uint32_t chain[4];
    uintptr_t at;
} spawn_rng_row_t;

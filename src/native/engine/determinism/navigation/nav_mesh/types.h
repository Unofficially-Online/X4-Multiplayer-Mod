/* Nav meshes, part. Both implementations use the same locks, buffers, callbacks and release model. */

#ifndef LOCKSTEP_NAV_MESH_TYPES_H
#define LOCKSTEP_NAV_MESH_TYPES_H

#ifdef X4MP_RUST_NAV_MESH
#include "determinism/navigation/nav_mesh/facts.h"
#include "determinism/navigation/nav_mesh/state.h"
#endif

/* The release model ('async'; native_gate_nav_mesh_model, set before arming): microseconds and percent, the
 * same on every client, its hash in the receipt. est = base + geom x parts + tile x tiles + pair x tiles x
 * parts, as a tile is rasterised against the object's parts. K = ceil(est x safety / tick) in [kmin, kmax];
 * est <= sync builds inside the take's join. The built-in model is fitted to two stations' builds. */
typedef struct {
    uint32_t base_us, geom_us, tile_us, safety_pct, kmin, kmax, sync_us, coalesce, pair_us;
} nmesh_model_t;
static const nmesh_model_t nmesh_model_default = {150000u, 0u, 1000u, 150u, 2u, 1800u, 0u, 1u, 70u};
static nmesh_model_t nmesh_model = {150000u, 0u, 1000u, 150u, 2u, 1800u, 0u, 1u, 70u};

/* The receipt: an FNV hash folded at each join with builds (main thread; a joiner's adopt at its
 * admission). */
static uint64_t nmesh_receipt = 0xcbf29ce484222325ull;
/* Whether an ID's object exists in X4's component map, the lookup X4's own build makes (NULL: tests and
 * before arming, every build folds). A build of an object X4 no longer had at its take, such as the menu's after
 * the load, is counted (gone=) and left out of the fold and of the hot join's terms. Asked at the take only: an
 * object that ends while its mesh is made stays in that map for longer on one PC than on another. */
typedef int (*nmesh_exists_fn)(uint64_t id);
static nmesh_exists_fn nmesh_exists;
/* The object is in X4's map, wherever it lies; NULL: nobody asks. */
static nmesh_exists_fn nmesh_is_there;
/* And whether it lies in a sector one PC works out for all, and in one of those that is about to be everybody's; whether a plan of
 * everybody's waits, or, if not `only_everybodys`, one of such a sector (owned.h). */
static nmesh_exists_fn nmesh_is_owned, nmesh_is_shared;
/* The same by the sector alone, which a build that comes out is asked for (join.h): to nmesh_is_owned what has ended is each PC's own
 * too, and an ended object is in that map for longer on one PC than on another. NULL: as nmesh_is_owned. */
static nmesh_exists_fn nmesh_lies_owned;
static int nmesh_comes_out_owned(uint64_t id) {
    const nmesh_exists_fn lies = nmesh_lies_owned ? nmesh_lies_owned : nmesh_is_owned;
    return lies && lies(id);
}
static int (*nmesh_common_waits)(unsigned char *cache, int only_everybodys);
/* Some sector has an owner in the step running now: the same on every PC (in_turn.h; NULL: none ever has). */
static int32_t (*nmesh_has_owner)(void);
/* The key of the sector an ID's object lies in, by which every PC knows it; 0: none (in_turn.h; NULL: nobody asks). */
static uint64_t (*nmesh_sector_of)(uint64_t id);
/* The PCs have other plans of the sectors that are handed over: those wait for the opening. The same on every PC (in_turn.h). */
static int32_t (*nmesh_handed_rests)(void);
/* That people can walk in an interior is not said to the object now: the event is kept (perf/sector_owner/rooms_ready.rs). */
static int32_t (*nmesh_slots_kept)(uintptr_t object, uintptr_t event);

/* The hot join (session/join/join.h): every term the receipt folded, sorted, each once (every client). A
 * joiner's catch-up: the session's terms, each left out of its fold once at its joins up to nmesh_skip_until,
 * since its load builds again the helpers the session built long before. */
static uint64_t *nmesh_known, *nmesh_skip;
static unsigned char *nmesh_skip_used; /* 1 used up; NMESH_SKIP_BUILT: by a build of this joiner's catch-up */
#define NMESH_SKIP_BUILT 2u
static uint64_t nmesh_slots_quiet; /* NPCSlotsValidatedEvents not sent for such a build */
static uint32_t nmesh_nknown, nmesh_known_cap, nmesh_nskip;
static uint64_t nmesh_skip_until, nmesh_skipped;

#include "determinism/navigation/nav_mesh/watch_state.h"

#endif

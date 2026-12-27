/* Nav meshes, part. The open join, its receipt inputs and the build on the cache worker. */

/* The gate between the cache's thread and the joins, under nmesh_lock. tstate: where the thread is (NS_*). */
static int nmesh_closed, nmesh_busy_now, nmesh_held, nmesh_deferred, nmesh_joining, nmesh_gate, nmesh_tstate;
/* The held build's ID, the open join's tick and sequence (a new one each join), a deferral's sequence. */
static uint64_t nmesh_held_id, nmesh_join_tick, nmesh_join_seq, nmesh_deferred_seq;
static nmesh_busy_fn nmesh_held_busy; /* the busy test the held build uses (X4's, or a test's) */
static double nmesh_time; /* the join's game time, the builder's TLS time inside it */
/* When the open join opened ('async': a build arriving late at its release stalled it this long). */
static LARGE_INTEGER nmesh_join_opened;
/* The open join's builds (the cache's thread adds them), folded into the receipt when it closes. */
static uint64_t nmesh_join_ids[NMESH_JOIN_MAX];
static uint8_t nmesh_join_kinds[NMESH_JOIN_MAX];
/* Their objects as at the take: portable key, its class, in X4's map. */
static uint64_t nmesh_join_keys[NMESH_JOIN_MAX];
static uint8_t nmesh_join_classes[NMESH_JOIN_MAX], nmesh_join_here[NMESH_JOIN_MAX];
static unsigned nmesh_join_count;
static int nmesh_win_on;
static uint64_t nmesh_win_from, nmesh_win_until; /* 'async': a hot join's window */
/* A tile an 'async' rebuild made, held until its release. */
typedef struct {
    int x, z, size;
    void *data;
} nmesh_tile;
/* The build the cache's thread runs now: one at a time (X4's build lock). That thread writes it; the fields
 * the join and the agreement read (take, release, k, snapped, released, active) are under nmesh_lock. */
typedef struct {
    unsigned char *cache;
    uint64_t id, key, take, release, k, est_us, geoms, tiles_est, tiles, kept, skipped, merged, gather_us, prep_us,
            work_us, wait_us, stall_us, snap;
    double release_time;
    unsigned kind, members, klass;
    int here, active, async, snapped, released, tiled;
    LARGE_INTEGER t0, gather_end;
    float lo[NMESH_MEMBERS][2], hi[NMESH_MEMBERS][2]; /* x, z of each merged box */
    nmesh_tile *tiles_held;
    unsigned nheld, held_cap;
} nmesh_build;
static nmesh_build nmesh_b;

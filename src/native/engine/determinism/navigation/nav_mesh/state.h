/* Nav meshes, part: modes, limits, the module's state and small helpers. */

/* ---- Modes, limits and state ---- */

#define NMESH_STOP_REASON 186u
#define NMESH_JOIN_MS 30000u
#define NMESH_RELEASE_MS 600000u /* 'async': how long a join may wait for a background build due at it */
#define NMESH_POLL_MS 50u /* a waiting thread looks at the cache's run flag this often */
/* a hot join: builds from T to T + 10 inside their join (session/join/join.h JOIN_NMESH_CATCHUP) */
#define NMESH_JOIN_WINDOW 10u
#define NMESH_MEMBERS 32u /* 'async': boxes merged into one rebuild */
#define NMESH_RING 4096u
#define NMESH_JOIN_MAX 1024u
#define NMESH_STUB_SIZE 0x1000u
enum {
    NMESH_OFF,
    NMESH_OBSERVE,
    NMESH_SYNC,
    NMESH_ASYNC
};
enum {
    NMESH_K_GENERATE,
    NMESH_K_REGENERATE
};
enum {
    NMESH_GATE_WAIT,
    NMESH_GATE_ARRIVED,
    NMESH_GATE_FORCED
};
/* Where the builder thread is (under the lock): NATIVE before it came round to our code. */
enum {
    NS_NATIVE,
    NS_RUN,
    NS_PARKED,
    NS_TAKE_WAIT,
    NS_BUILD_WAIT,
    NS_DEFERRED,
    NS_SNAPSHOT,
    NS_BACKGROUND,
    NS_RELEASE_WAIT,
    NS_RELEASING
};
/* Installed state: the UI thread writes it at arm and restore. done: a bit per site that is ours. open: the
 * builds may run while it is signaled. nmesh_lock guards the gate, the build and the counters. */
static int nmesh_mode, nmesh_installed, nmesh_restored, nmesh_lock_ready;
static unsigned nmesh_done;
static unsigned char *nmesh_stubs;
static CRITICAL_SECTION nmesh_lock;
static HANDLE nmesh_open; /* manual reset; signaled = builds may run */
#include "determinism/navigation/nav_mesh/build_state.h"
/* 'agreed' release (native_gate_nav_mesh_release), under the lock: the take of the build waiting for
 * agreement (0 none; set inside its take's join, cleared at the admission that agrees or at its release),
 * this client's report (the take of the latest build that reached its release wait here) and every slot's
 * latest report. */
#define NMESH_AGREE_BYTES 4u
#define NMESH_HOLDS 0x80000000u /* in such a report, 'apart': X4's thread has a plan in hand there */
/* Ticks: a build not agreed by T + max(K, cap) is released there, and a client that is not done stands until it is.
 * Eight minutes at 75 steps a second: at 900 (30 s) one slow disk made everybody stand, and the relay dropped that
 * player. */
#define NMESH_AGREE_CAP 36000u
#define NMESH_APART 2 /* 'agreed' where the PCs may ask for different plans (agreed.h) */
static int nmesh_agreed; /* set before arming; 0: 'model' */
static uint64_t nmesh_ag_take, nmesh_ready_take, nmesh_slot_ready[GATE_CLIENTS_MAX];
static uint8_t nmesh_slot_seen[GATE_CLIENTS_MAX], nmesh_slot_holds[GATE_CLIENTS_MAX];
/* The agreement's status counters. */
static uint64_t nmesh_agreements, nmesh_agree_wait, nmesh_agree_max_wait, nmesh_agree_capped,
        nmesh_agree_unheard, nmesh_agree_admissions, nmesh_agree_reports, nmesh_agree_flushed;
static unsigned nmesh_agree_silent;
/* Plans of a sector one PC works out for all, and those of them the join waited for, as one of everybody's was next. */
static uint64_t nmesh_owned_builds, nmesh_owned_first;
/* Those of a sector that was about to be everybody's, and how many of them a join waited for at T + K. */
static uint64_t nmesh_shared_builds, nmesh_shared_late;
/* Plans one PC had in hand as its own when their sector was handed over or opened: agreed on from that step on (owned.h). */
static uint64_t nmesh_handed;
static uint64_t nmesh_cuts; /* this PC's own that were left off, and are made anew (owned.h) */
/* Everybody's plans that were taken, those of them in a sector that had an owner, and one number of whose they were and in which
 * step each was: the same on every PC, or X4's scripts hear of a floor in other steps (owned.h). */
static uint64_t nmesh_took, nmesh_took_reopened, nmesh_took_sum;
/* Whose turn it is (in_turn.h), under the lock: everybody's plans are under way (`common_run`), or they wait
 * since the step `shut` (0: they do not) until every PC has said that it has none in hand (`opens`). */
static int nmesh_common_run, nmesh_opens;
static uint64_t nmesh_shut;
/* The one in hand that this PC took as its own, whatever has become of its sector since; 0: none. The main thread's. */
static uint64_t nmesh_own_in_hand;
/* So often they waited, so many steps in all and at most, and so often one PC never said it. The same on every PC. */
static uint64_t nmesh_shuts, nmesh_shut_steps, nmesh_shut_most, nmesh_shut_capped;
/* The last time they began to wait: the step, the first plan of everybody's that waited then (its interior's key and class, the
 * sector that lies in, and X4's set or NMESH_IN_LIST), and how many of everybody's there were. */
static struct {
    uint64_t step, key, sector;
    unsigned klass, set, many;
} nmesh_shut_by;
/* Of those, how many wait for their turn, and how often one was made to (in_turn.h). */
static unsigned nmesh_asides;
static uint64_t nmesh_set_asides, nmesh_aside_skipped; /* and joins before which the thread did not stand */
static uint64_t nmesh_aside_full; /* one stayed in X4's set, there was no room for it: goal 0 */
static uint64_t nmesh_asides_back, nmesh_asides_dropped; /* given back to X4, and wanted by nobody by then */
static uint64_t nmesh_asides_lost; /* of the latter, those that X4 wants all the same, and whose thing is there: goal 0 */
static uint64_t nmesh_asides_opened; /* and of the former, those whose sector had opened, which were thrown away before */
/* X4MP_PLANS_OPENED=0: they are thrown away as before, for a counter-proof. */
static int nmesh_opened_off;
/* X4MP_PLANS_ENDED=0: the plan of a thing that has ended is one of everybody's as before, for a counter-proof. And so often one was
 * found that is this PC's own for that (in_turn.h): each PC's own number. */
static int nmesh_ended_off;
static volatile LONG64 nmesh_plans_over;
/* X4MP_PLANS_REOPENED=0: what lies in a sector that had an owner is not seen as everybody's, as before, for a counter-proof. And so
 * often everybody's began to wait for the plan of such a thing first (in_turn.h): the same on every PC. */
static int nmesh_reopened_off;
static uint64_t nmesh_shut_reopened;
/* Status counters, under the lock: the build ones by the cache's thread, the join ones by the main thread. */
static uint64_t nmesh_generated, nmesh_regenerated, nmesh_join_builds, nmesh_free_builds, nmesh_waited,
        nmesh_deferrals, nmesh_held_deferred, nmesh_joins, nmesh_join_passes, nmesh_join_us,
        nmesh_max_join_us, nmesh_build_us, nmesh_max_build_us, nmesh_last_pending, nmesh_max_pending,
        nmesh_tls_set, nmesh_tls_inits, nmesh_tls_missing, nmesh_receipt_builds, nmesh_unkeyed, nmesh_gated,
        nmesh_pre_gate, nmesh_released, nmesh_gone, nmesh_ended;
static uint64_t nmesh_async_builds, nmesh_async_inline, nmesh_stalls, nmesh_stall_us, nmesh_max_stall_us,
        nmesh_gather_total_us, nmesh_max_gather_us, nmesh_merged, nmesh_merges, nmesh_tiles_swapped,
        nmesh_tiles_dropped, nmesh_tiles_skipped, nmesh_tiles_failed, nmesh_max_k, nmesh_flushed,
        nmesh_resets, nmesh_wait_us;
/* NAV_MESH_ROW per finished build: the ring (written under the lock); its count and the failures are
 * interlocked. */
typedef struct {
    uint64_t tick, id, us, time, take, gather_us, prep_us, wait_us, stall_us, tiles, kept, skipped, geoms,
            est_us, k, merged, snap;
    uint8_t kind, joined, async;
} nmesh_row;
static nmesh_row nmesh_ring[NMESH_RING];
static volatile LONG64 nmesh_rows, nmesh_failures;
#include "determinism/navigation/nav_mesh/gather_state.h"
/* Test only (native_gate_nav_mesh_slow_ms with _slot; the UI thread writes it): this client's background
 * builds wait this long before their release wait, as a slow PC's would. Only wall clock changes. */
static volatile LONG nmesh_slow_ms;
static uint64_t nmesh_slowed;
/* What the module did last, or why it failed (status stage=). Any thread. */
static const char *nmesh_stage = "idle";
/* The builder thread's TLS block. */
#ifndef X4MP_RUST_NAV_MESH
static unsigned char *nmesh_tls_native(void);
#include "determinism/navigation/nav_mesh/c_kept_tls.h"
#endif
/* X4's functions the hooks call (a test's own). */
static nmesh_gather_fn nmesh_gather_call;
static nmesh_publish_fn nmesh_publish_call;
static nmesh_tile_fn nmesh_tile_call;
static nmesh_post_fn nmesh_post_call;
static nmesh_slots_post_fn nmesh_slots_post_call;
static nmesh_tile_ref_fn nmesh_tile_ref_call;
static nmesh_tile_remove_fn nmesh_tile_remove_call;
static nmesh_tile_add_fn nmesh_tile_add_call;
static nmesh_free_fn nmesh_free_call;
static nmesh_delete_fn nmesh_delete_call;
static nmesh_hier_fn nmesh_hier_call;
static nmesh_gtr_fn nmesh_gtr_call;
static nmesh_part_pose_fn nmesh_part_pose_call;
static nmesh_node_fn nmesh_node_call;
static nmesh_ask_fn nmesh_ask_call;
static nmesh_erase_fn nmesh_erase_call;
static volatile const unsigned char *nmesh_app_flags;

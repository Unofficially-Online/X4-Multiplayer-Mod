/* Nav octrees, part: limits, modes, states, the records' types and the module's state (the C module's; while
 * the module is Rust, its state is src/native/rust/engine/determinism/navigation/nav_octree/state.rs and C
 * sees it through the generated shell). */

/* ---- Limits, modes and states ---- */

/* While the module is Rust these names are its constants (c_api.rs #[c_define], defined by the generated shell). */
#ifndef X4MP_RUST_NAV_OCTREE
/* Table sizes, the join's timeout (180 s: large megastation tick-0 drains exceed 10 s; stays under relay 200 s load drop), the 'deadline' delay's default and cap. */
#define NOCT_JOIN_MS 180000u
#define NOCT_STOP_REASON 137u /* 136 is the engine refresh module's */
#define NOCT_RING 8192u
#define NOCT_STUB_SIZE 0x1000u
#define NOCT_RECORDS 65536u /* power of two */
#define NOCT_HIDDEN 4096u
#define NOCT_INVALS 4096u
#define NOCT_DUE_MAX 1024u /* records published per join pass */
#define NOCT_DELAY_DEFAULT 30u
#define NOCT_DELAY_MAX 3600u
#define NOCT_NEVER UINT64_MAX
#define NOCT_OWN (UINT64_MAX - 1u) /* the due tick of what is this PC's own (own.h) */
#define NOCT_LATE UINT64_MAX /* the number of what shows when it is there and never gets one (told.h) */
#define NOCT_MEETS 1024u /* own ones everybody asks for between two joins */
#define NOCT_LEFT 1024u /* requests given up while X4's queue has them still */
#define NOCT_ORDER 65536u /* indices assigned and not yet shown everywhere; power of two */
#define NOCT_FRESH 8192u /* records opened between two joins */
#define NOCT_REPORT_BYTES 20u
#define NOCT_REPORT_BITS 128u
#define NOCT_LOOK_FRAME 512u /* distinct lookup rows per frame */
#define NOCT_SNAPS 16384u /* power of two */
#define NOCT_SNAP_ENTRY X4_OBJECT_NAV_OCTREE_BUILDER_PART_SIZE
#define NOCT_SNAP_PARTS 65536u /* parts one scratch collection may hold (never grown) */
#define NOCT_BUILDER_SIZE 0x1a0u
#define NOCT_LOOK_RING 16384u
#define NOCT_JOIN_WAITS 1024u
#define NOCT_LEAVE_COUNTS 7u /* what noct_join_models counts */
#define NOCT_JOIN_MARKS 4096u
#define NOCT_READY 1024u /* keys finished between two joins with the players apart */
#define NOCT_HEAD_APART (1ull << 63) /* the join's head, in the agreed count: the saver's players were apart */
/* native_gate_nav_octree's modes. */
enum {
    NOCT_OFF,
    NOCT_OBSERVE,
    NOCT_SYNC,
    NOCT_DEADLINE,
    NOCT_AGREED
};
/* A record's state: requested, built (hidden), a no-op build (an existing root-keyed octree), shown. */
enum {
    NOCT_R_FREE,
    NOCT_R_REQUESTED,
    NOCT_R_BUILT,
    NOCT_R_NOOP,
    NOCT_R_VISIBLE
};
/* A snapshot's state: pending until the next join captures it; gone: the object was gone then. */
enum {
    NOCT_S_FREE,
    NOCT_S_PENDING,
    NOCT_S_CAPTURED,
    NOCT_S_GONE
};
/* Lookup and invalidation rows: site (0..3 lookups, 4..8 invalidations, 9 other), result. */
enum {
    NOCT_L_MISS,
    NOCT_L_HIDDEN,
    NOCT_L_VISIBLE,
    NOCT_L_INVALIDATED
};
#endif

/* ---- Records ---- */

/* Per thread: the build in progress (builder thread or the join's inline build). */
#ifndef X4MP_RUST_NAV_OCTREE /* Rust: the shell defines these records from the Rust layouts */
typedef struct {
    uint64_t key, gen, serial, pop_serial;
    int has, valid, built;
#ifdef X4_RUST_BRIDGE
    unsigned char pad[4];
#endif
    void *existing;
} noct_context; /* existing: a build's no-op octree */
/* One NAV_OCTREE_ROW. joined: built while a join waited, or inline; due: the assignment tick in 'agreed'. */
typedef struct {
    uint64_t tick, id, us, due, index, content, cells;
    uint8_t flag, joined, snapshot;
#ifdef X4_RUST_BRIDGE
    unsigned char pad[5];
#endif
} noct_row;
/* A record is one request: key = ID*2+flag. */
typedef struct {
    uint64_t key, due, gen, us, index, opened, content, cells;
    void *octree;
    uint8_t state, inlined, snapshot;
#ifdef X4_RUST_BRIDGE
    unsigned char pad[5];
#endif
} noct_record; /* index: assigned index + 1 */
/* An octree a lookup reads as absent until its due tick. */
typedef struct {
    void *octree;
    uint64_t due, key;
} noct_hidden_entry;
/* An invalidation that dropped a record or the held ID: builds popped before its serial are stale. */
typedef struct {
    uint64_t id, serial;
} noct_inval;
/* 'agreed': index -> record (key, generation), agreement and publication. */
typedef struct {
    uint64_t key, gen, assigned;
    uint8_t agreed, shown;
#ifdef X4_RUST_BRIDGE
    unsigned char pad[6];
#endif
} noct_order_entry;
/* The latest report of each slot. */
typedef struct {
    uint64_t w;
    unsigned char bits[16]; /* NOCT_REPORT_BITS / 8 */
    int seen;
#ifdef X4_RUST_BRIDGE
    unsigned char pad[4];
#endif
} noct_slot_report;
typedef struct {
    uint64_t tick, id;
    uint32_t count;
    uint8_t site, flag, ask, result;
} noct_look;
typedef struct {
    uint64_t key, tick;
    unsigned char *parts;
    uint32_t count;
    uint8_t state;
    unsigned char box[0x30];
#ifdef X4_RUST_BRIDGE
    unsigned char pad[3];
#endif
} noct_snap;
#endif

#ifndef X4MP_RUST_NAV_OCTREE
/* The lookup sites' return addresses (rows name their call site by it). */
static const unsigned noct_look_returns[9] = {
        0x446a90u, X4_DOCKING_BAY_CALL_OCTREE_LOOKUP_A_RETURN,
        0x53fcffu, X4_RVA_POSITIONAL_NAV_OCTREE_LOOKUP_WITHOUT_TRIGGER_PARTS_CALL_CACHE_GET_RETURN,
        0x7450d8u, 0x74525au,
        0x753515u, 0x784696u,
        0};
#endif
/* Replay: adapt_replay in a journal replay (a test tool). */
#ifndef X4MP_RUST_NAV_OCTREE /* only this module's C reads it before core/net/adaptive.h */
static int adapt_replay; /* core/net/adaptive.h */
#endif

/* ---- State ---- */

#ifndef X4MP_RUST_NAV_OCTREE
/* Install: set on the UI thread at arm and restore (the snapshot's scratch and event at arm); noct_stage by
 * noct_fail on any thread. */
static int noct_installed, noct_restored, noct_mode;
static unsigned noct_done, noct_delay = NOCT_DELAY_DEFAULT;
static unsigned char *noct_stubs;
static CRITICAL_SECTION noct_lock;
static int noct_lock_ready;
static HANDLE noct_open; /* manual reset; signaled = builds may run */
static int noct_snapshot;
static struct {
    int slot1_swapped;
    int view_ask_done;
} noct_patches;
#define noct_slot1_swapped noct_patches.slot1_swapped
#define noct_view_ask_done noct_patches.view_ask_done
static noct_slot1_fn noct_slot1_original;
static noct_lookup_fn noct_lookup_original;
static noct_append_fn noct_append_original;
static HANDLE noct_snap_event; /* manual reset; set when a join has taken its snapshots, reset by the next request */
static unsigned char *noct_snap_scratch; /* NOCT_SNAP_PARTS entries */
static const char *noct_stage = "idle";
/* Builds, under noct_lock: what the builder thread holds and whether the builds are closed ('sync');
 * drained and drain_join: the join (main thread). Counters: pops..waited under the lock;
 * joins..held_deferred: the join; asks_held (under the lock): requests X4 was not asked for, because its builder
 * thread keeps that octree after X4 refused the build. */
static int noct_closed, noct_busy, noct_held, noct_deferred, noct_joining, noct_drained, noct_drain_join;
static uint64_t noct_pops, noct_builds, noct_deferrals, noct_join_builds, noct_free_builds, noct_build_us,
        noct_max_build_us, noct_waited;
static uint64_t noct_joins, noct_join_passes, noct_join_us, noct_max_join_us, noct_last_pending,
        noct_max_pending, noct_held_deferred, noct_asks_held;
static _Thread_local noct_context noct_ctx;
static _Thread_local int noct_tls_snapshot; /* the last slot 1 on this thread was filled from a snapshot */
static _Thread_local int noct_tls_unwanted; /* this thread's build is of a request that was dropped */
static uint64_t noct_snap_unwanted;         /* requests dropped after the thread took them: nothing built; under the lock */
/* The rows' ring, written under the lock at an interlocked index; failures counted interlocked. */
static noct_row noct_ring[NOCT_RING];
static volatile LONG64 noct_rows, noct_failures;
/* Records, under noct_lock. */
static noct_record noct_records[NOCT_RECORDS];
static noct_hidden_entry noct_hidden[NOCT_HIDDEN];
static noct_inval noct_invals[NOCT_INVALS];
/* 1024-bit bloom filter of object IDs present in records, snapshots or held_id (under noct_lock). */
static uint64_t noct_id_bloom[16];
/* live: records requested, built or no-op, not yet shown. */
static unsigned noct_hidden_count, noct_record_count, noct_live;
/* Record generations, the invalidation serial and count, the last join's tick, the next due tick
 * ('deadline'). */
static uint64_t noct_gen, noct_serial, noct_inval_count, noct_visible_tick, noct_next_due = NOCT_NEVER;
/* Counters (drain_us: the first join's drain). */
static uint64_t noct_view_asks; /* asks of this PC's own display, which reads only */
static uint64_t noct_requested, noct_published, noct_hides, noct_rerequests, noct_invalidations, noct_stale,
        noct_unrecorded, noct_inline, noct_inline_us, noct_max_inline_us, noct_postponed, noct_max_records,
        noct_max_hidden, noct_drain_us;
/* Under noct_lock: the index table, the records opened since the last join, the indices, this client's
 * report, the receipt's totals and keys hash. noct_held_id and noct_held_flag: the builder thread's popped
 * ID. */
static noct_order_entry noct_order[NOCT_ORDER];
static uint64_t noct_fresh[NOCT_FRESH];
static unsigned noct_fresh_count;
static uint64_t noct_next_index, noct_shown_index, noct_local_w, noct_agreed_total,
        noct_keys_hash = 0xcbf29ce484222325ull, noct_local_records, noct_reports, noct_max_wait, noct_held_id,
        noct_unheard;
static unsigned noct_silent; /* the last admission's slots without a report of their own (bit k-1: slot k) */
static uint32_t noct_held_flag;
/* Under noct_lock: the requested key the builder thread is building, 0 once its object is invalidated. */
static uint64_t noct_building;
static int noct_enumerated;
/* Under noct_lock. The players have been in different sectors (sector loading): each PC shows its octrees when
 * they are finished, by itself, until the session ends. ready: the keys finished since the last join; a count
 * above NOCT_READY looks through all records. */
static int noct_apart;
static uint64_t noct_ready[NOCT_READY];
static unsigned noct_ready_count;
static noct_slot_report noct_slot_reports[GATE_CLIENTS_MAX];
/* Under noct_lock: the own ones everybody asked for since the last join (own.h). Counters: records opened as own, looks
 * that showed one, those given up for everybody's, builds thrown away. */
static uint64_t noct_meets[NOCT_MEETS];
static unsigned noct_meet_count;
static uint64_t noct_own_opened, noct_own_looks, noct_own_given, noct_own_thrown;
static uint64_t noct_own_spared; /* builds that went on when the object's other octree was given up (own.h) */
/* Under noct_lock: the last requests given up while they waited in X4's queue (own.h), how many there were, and how many the
 * builder thread has dropped since. */
static uint64_t noct_left[NOCT_LEFT];
static uint64_t noct_left_count, noct_left_dropped;
static uint64_t noct_own_stays; /* objects whose octrees stayed when they left the physics (hooks.h noct_stays) */
/* Looks in a sector that flies: those that found none, for the one there is is this PC's own; and those that found none
 * though the other PCs have one: must stay 0, or their ships go another way. */
static uint64_t noct_own_unseen, noct_own_lacked;
static uint64_t noct_own_shared_met; /* looks of everybody's for an own one of parts everybody has (own.h) */
/* Under noct_lock: the keys of the own ones there are; some of them may be gone since (told.h). */
static uint64_t noct_own_keys[NOCT_MEETS];
static unsigned noct_own_count;
/* What an owner told since the last join (told.h): these get a number whether their object is here or not. */
typedef struct {
    uint64_t key, portable, gen;
    unsigned klass;
    uint8_t told;
} noct_fresh_entry;
#define NOCT_NAMED 256u /* told between two joins, and told ones that wait to be shown */
static noct_fresh_entry noct_named[NOCT_NAMED];
static unsigned noct_named_count;
/* Told ones whose object was not here: when it comes, the others have asked for its octree already (told.h). */
#define NOCT_ABSENTS 64u
static noct_fresh_entry noct_absents[NOCT_ABSENTS];
static unsigned noct_absent_count;
/* By their number: these were told. Not every PC has them when they show, so they stay out of trees= on all. */
static uint8_t noct_order_told[NOCT_ORDER];
/* Everybody's that show here when they are built, without a number: their keys. */
static uint64_t noct_lates[NOCT_NAMED];
static unsigned noct_late_count;
/* What was in the last ones on their owner's PC. */
typedef struct {
    uint64_t key, content;
} noct_told_content;
static noct_told_content noct_told_was[NOCT_NAMED];
/* Counters: told, of these kept here, not here at all, whose model's first object is not here, shown with something else in
 * them than their owner's, built only when the sector was about to be everybody's. */
static uint64_t noct_told_all, noct_told_kept, noct_told_absent, noct_told_missing, noct_told_unlike, noct_told_after;
static _Thread_local int noct_tls_own;        /* this thread's build is of an own record */
static _Thread_local uint64_t noct_tls_given; /* noct_own_given when it began */
/* The frame's rows (under the lock), the ring (interlocked index), the sites' and results' names. */
static noct_look noct_look_frame[NOCT_LOOK_FRAME], noct_look_ring[NOCT_LOOK_RING];
static unsigned noct_look_frame_count;
static volatile LONG64 noct_looks;
static uint64_t noct_look_overflow;
static const char *const noct_look_sites[10] = {"446a8b", "53f129", "53fcfa", "75b0db", "7450d3",
                                                "745255", "753510", "784691", "tail",   "other"};
#define NOCT_SITE_LEAVES 6u /* of these: X4 takes the object out of the physics */
#define NOCT_SITE_TAIL 8u   /* something of it came or went, and it is not in the physics */
static const char *const noct_look_results[4] = {"miss", "hidden", "visible", "invalidated"};
/* Snapshots, under noct_lock: by key, and those to capture at the next join. The scratch builder and
 * main_view: the join (main thread); builder_view: the builder thread's bank view, interlocked. */
static noct_snap noct_snaps[NOCT_SNAPS];
static unsigned noct_snap_count;
static uint64_t noct_snap_fresh[NOCT_FRESH];
static unsigned noct_snap_fresh_count;
static __attribute__((aligned(16))) unsigned char noct_scratch_builder[NOCT_BUILDER_SIZE];
static volatile LONG noct_builder_view = -1;
static volatile LONG noct_collector; /* the thread inside our collection: its questions get the live answers */
static LONG noct_main_view = -1;
static uint64_t noct_snap_captured, noct_snap_gone, noct_snap_used, noct_snap_live, noct_snap_waits,
        noct_snap_max_parts, noct_snap_us, noct_snap_max_us, noct_snap_dropped;
/* Hot join, main thread (under the lock at the adoption): the octrees the joiner's first join waits for, at
 * most noct_join_hold_ms; the counts of join_native=records:waited_ms:left:added. */
static uint64_t noct_join_waits[NOCT_JOIN_WAITS];
static unsigned noct_join_nwaits;
static uint64_t noct_join_native_records, noct_join_waited_ms, noct_join_wait_left, noct_join_shown_added;
static int noct_join_hold;
static unsigned noct_join_hold_ms = 300000u;
/* Keys the session held hidden that had no octree here at the admission: a later build of one without a
 * record stays hidden, as the session's. */
static uint64_t noct_join_marks[NOCT_JOIN_MARKS];
static unsigned noct_join_nmarked;
static uint64_t noct_join_marked_hides;
/* What the joiner's own load asked for and the session has no record of (hot_join.h noct_join_extras); the first join
 * takes those octrees out again behind its wait, once, and leaves in noct_join_swept what the walk did. */
static uint64_t noct_join_extra[NOCT_JOIN_WAITS];
static unsigned noct_join_nextra;
static int noct_join_sweep;
static uint64_t noct_join_swept[NOCT_LEAVE_COUNTS];
/* noct_join_replay_until, set by session/join/join.h at the admission (no bound) and at the handover (the
 * bound); the inline builds' counters (main thread). */
static uint64_t noct_join_replay_until;
static uint64_t noct_replay_inline, noct_replay_unbuilt, noct_replay_inline_us;
#endif

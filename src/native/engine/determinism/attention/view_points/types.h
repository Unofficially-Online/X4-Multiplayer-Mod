/* View points, part: the module's types and constants; it defines no variable and no function.
 * Included first by view_points.h. The Rust port's shell (rust.h) includes it too,
 * so C and Rust read one layout. */

/* ---- The view set ---- */

#define VIEW_MAX 8u     /* one view point per pilot slot (PILOT_SLOTS) */
#define VIEW_LEVELS 12u /* attention levels 0..11 */
enum {
    VIEW_OFF,
    VIEW_PLAYERS,
    VIEW_OBSERVE
};
typedef x4_attention_compute_fn view_attention_fn;
typedef x4_set_attention_fn view_set_attention_fn;

/* ---- The X4 code we patch and our page (sites.h) ---- */

#define VIEW_SITES X4_ATTENTION_UNIVERSE_LOAD_SITES
#define VIEW_PAGE_SIZE 0x10000u
#define VIEW_PAGE_CALL 0x0u      /* view_attention's address, read by the rewritten call */
#define VIEW_PAGE_UNIVERSE 0x8u  /* the universe pointer, read by the rewritten loads */
#define VIEW_PAGE_ACTIVE 0x10u   /* view_active_answer's address, read by the rewritten call of slot 688 */
#define VIEW_PAGE_SHADOW 0x1000u /* the stand-in universe record */
#define VIEW_SHADOW_SIZE X4_UNIVERSE_STANDIN_SIZE
#define VIEW_STUB_SIZE 0x1000u /* the connect stub's page: executable, a jump to view_connect_attention */

/* ---- Diagnostic rows (rows.h) ---- */

/* A diagnostic build may keep more rows and deeper chains (-DVIEW_ROW_RING=65536u -DVIEW_ROW_CHAIN=12u). */
#ifndef VIEW_ROW_RING
#define VIEW_ROW_RING 8192u
#endif
#ifndef VIEW_ROW_CHAIN
#define VIEW_ROW_CHAIN 4u
#endif
#define VIEW_ROW_PROBES 1024u /* one diagnostic lookup must not scan a nearly full table */
#define VIEW_ROW_SEEN 262144u /* objects remembered with their last level */
typedef struct {
    uint64_t tick, key;
    uint32_t vtable, trigger, chain[VIEW_ROW_CHAIN];
    int level, camera;
    unsigned char klass;
} view_row_t;
#define VIEW_CALLERS 24u /* trigger and caller pairs counted */

/* ---- Evaluations kept out (filters.h) ---- */

#define VIEW_TRIGGERS X4_ATTENTION_TRIGGER_RETURNS
#define VIEW_TRIGGER_CAMERA X4_ATTENTION_CAMERA_TRIGGERS
enum {
    VIEW_TRIGGER_OFF,
    VIEW_TRIGGER_BLOCK,
    VIEW_TRIGGER_OBSERVE
};
enum {
    VIEW_UI_OFF,
    VIEW_UI_BLOCK,
    VIEW_UI_OBSERVE
};
enum {
    VIEW_UI_NONE,
    VIEW_UI_PRESENT,
    VIEW_UI_VIEW,
    VIEW_UI_DISPATCH,
    VIEW_UI_RENDER,
    VIEW_UI_SLOT6,
    VIEW_UI_CAMERA,
    VIEW_UI_SCOPES
};
#define VIEW_UI_STACK 62u /* return addresses looked at */

/* ---- One object's level (evaluate.h) and chains of parents (refresh.h) ---- */

#define VIEW_POINT_FLOOR 9          /* the lowest level a view point itself evaluates */
#define VIEW_CLASS_SEARCH_DEPTH 16u /* parents looked at for a zone or a sector */
#define VIEW_CHAIN_DEPTH 17u        /* parents followed when a chain is recomputed */
#define VIEW_NEIGHBOURS_MAX 512u    /* neighbouring zones asked at one latch (neighbours.h) */

/* ---- Phantom players (phantoms.h) ---- */

#define VIEW_EXTRA_MAX 16u
#define VIEW_EXTRA_STOPS 8u
typedef struct {
    uint64_t saved[VIEW_EXTRA_STOPS], runtime[VIEW_EXTRA_STOPS];
    unsigned stops;
} view_extra_route_t;
typedef x4_component (*view_extra_lookup_fn)(uint64_t saved, uint64_t *runtime);

/* ---- The latch (latch.h) ---- */

enum {
    VIEW_SOURCE_PLAYER,
    VIEW_SOURCE_SHIP
};
#define VIEW_MASK_ALL ((1u << PILOT_SLOTS) - 1u) /* every pilot slot counts */

/* One latch's view points while they are taken, before they replace the latched set. */
typedef struct {
    x4_component points[VIEW_MAX];
    uint64_t ids[VIEW_MAX];
    unsigned char slots[VIEW_MAX]; /* each point's pilot slot */
    unsigned count;
    unsigned source; /* 1 slots, 2 player object, 3 occupied ship */
    unsigned suits; /* dead slots' spacesuits among the points */
    unsigned followed; /* players in a container in a different zone */
    unsigned nobody; /* the slots nobody is at (bit k-1 = slot k) */
    x4_component zones[VIEW_MAX];
    uint64_t zone_ids[VIEW_MAX];
    x4_component left[VIEW_MAX]; /* the zone a point left for another sector, or none */
    x4_component entered[VIEW_MAX]; /* the zone a point came into since the last latch, or none */
} view_latch_set;

/* ---- The module's state, by concern (each part named declares its variable, view_points_<concern>) ---- */

/* Arming (view_points.h). Written on the gate's thread by view_arm and view_restore; foreign by any
 * thread. */
struct view_points_arming {
    int patched;             /* our sites are in */
    int restored;            /* the stop put X4's bytes back */
    const char *stage;       /* the last step of arming, or why it failed */
    volatile LONG64 foreign; /* evaluations off the frame thread (interlocked) */
};
/* The rest of the latched set and the set before it (view_points.h). Written by the latch under view_lock. */
struct view_points_latched {
    x4_component previous[VIEW_MAX];      /* the view points before the last latch */
    x4_component previous_zone[VIEW_MAX]; /* each view point's zone at the last latch */
    uint64_t previous_zone_id[VIEW_MAX];  /* their runtime IDs */
    unsigned previous_count;              /* entries of previous */
    unsigned source;                      /* 0 none, 1 slots, 2 player object, 3 occupied ship */
    unsigned suits;                       /* dead slots' spacesuits in the set (view_dead_suit) */
    unsigned followed;
    uint64_t follow_latches;
    uint64_t previous_ids[VIEW_MAX];      /* runtime IDs of previous */
};
/* Phantom players' ships at the last latch (view_points.h). Written by the latch under view_lock. */
struct view_points_phantom_set {
    x4_component points[VIEW_EXTRA_MAX];
    uint64_t ids[VIEW_EXTRA_MAX]; /* their runtime IDs */
    unsigned count;
};
/* Counters of the status row (view_points.h): this step's (frame_*) and the session's. Written by evaluations
 * and the latch under view_lock; refreshing by the gate's own refresh on the frame thread. */
struct view_points_counts {
    uint64_t frame_calls, frame_evaluations, frame_differ, frame_levels[VIEW_LEVELS];
    uint64_t calls, evaluations, differ, first_differ, refreshes, latches, unreadable;
    unsigned refreshing; /* the gate's own SetAttention calls in progress (view_refresh_chain) */
};
/* Our page's neighbours and the re-parent rule (sites.h). Written by the arm and the tests; the counts by the
 * rewritten ConnectTo call (interlocked). */
struct view_points_sites {
    unsigned char *stub_page;                    /* the connect stub's page */
    int connect_on; /* tests: 0 keeps X4's re-parent rule for its own player only */
    volatile LONG64 connect_calls, connect_raises; /* ConnectTo's calls, and the raises they made */
    unsigned char pin_copy[1280]; /* the fingerprint check's copy: fits the largest needed function */
};
/* Diagnostic rows (rows.h). Written by evaluations under view_lock. */
typedef struct {
    x4_component object;
    int level, camera;
} view_row_seen_t;
typedef struct {
    uint32_t trigger, caller;
    uint64_t count;
} view_caller_t;
struct view_points_rows {
    view_row_t ring[VIEW_ROW_RING];
    view_row_seen_t seen[VIEW_ROW_SEEN]; /* objects with their last level */
    volatile LONG64 count; /* rows written */
    int started; /* rows start with the first admitted step */
    uint64_t full; /* objects not remembered: the table was full */
    view_caller_t callers[VIEW_CALLERS]; /* kept sorted */
    unsigned caller_count;
    uint64_t caller_other; /* evaluations of pairs past VIEW_CALLERS */
};
/* Evaluations kept out, counted (filters.h). Written by evaluations under view_lock. */
struct view_points_filter_counts {
    uint64_t trigger_counts[VIEW_TRIGGERS];
    uint64_t ui_counts[VIEW_UI_SCOPES], ui_blocked, ui_local;
};
/* Owed refreshes (refresh.h). Written by the latch under view_lock. */
struct view_points_refresh {
    unsigned owed; /* 1: a refresh owed; 2: the first latch's own part with it */
    uint64_t sector_moves; /* refreshes of a zone a view point left for another sector */
};
/* Phantom players (phantoms.h). Written by their arm before the first step; moves and gone by the latch. */
struct view_points_phantoms {
    view_extra_route_t routes[VIEW_EXTRA_MAX];
    unsigned players, hop, stagger;
    x4_component zone[VIEW_EXTRA_MAX]; /* each one's zone at the last latch */
    uint64_t moves, gone;
    view_extra_lookup_fn lookup; /* tests replace it */
};
/* Where view points come from (latch.h). Written by the arms before the first step; counts by the latch. */
struct view_points_source {
    int mode, armed; /* native_gate_view_points_source: VIEW_SOURCE_* */
    uint64_t ship_misses; /* latches of the player object with no ship to take */
    unsigned slot_mask; /* native_gate_view_points_mask: the slots that count */
    uint64_t masked; /* slots left out by the mask */
    uint64_t nobody; /* native_gate_view_present: slots left out, summed over latches */
    unsigned nobody_mask; /* the slots left out at the last latch */
};

/* The concern structs by a second name: each state variable carries its struct's tag, so the Rust shell's layout
 * checks name the type through these. */
typedef struct view_points_arming view_points_arming_t;
typedef struct view_points_latched view_points_latched_t;
typedef struct view_points_phantom_set view_points_phantom_set_t;
typedef struct view_points_counts view_points_counts_t;
typedef struct view_points_sites view_points_sites_t;
typedef struct view_points_rows view_points_rows_t;
typedef struct view_points_filter_counts view_points_filter_counts_t;
typedef struct view_points_refresh view_points_refresh_t;
typedef struct view_points_phantoms view_points_phantoms_t;
typedef struct view_points_source view_points_source_t;

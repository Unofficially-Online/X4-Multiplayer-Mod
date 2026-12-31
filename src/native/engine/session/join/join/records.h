/* Join part: the stop reason, section kinds, package versions, the records of versions 1 to 13 and the GATE
 * record. Included by session/join/join.h only. */

/* ---- The stop reason, X4's globals and offsets ---- */

#define JOIN_STOP_REASON 200u
#define JOIN_AI_DIRECTOR 0x6cf15f0u
#define JOIN_MD_SCHEDULER 0x6cf1828u
#define JOIN_MD_SEQ 0x38f52a4u
#define JOIN_TREE_INSERT 0x10c85d0u
#define JOIN_TREE_ERASE 0xb4b810u
#define JOIN_CTX_VTABLE 0x2c6a270u
#define JOIN_SAVE 0x9f0dd0u
#define JOIN_SAVE_POSSIBLE 0x9f2510u
#define JOIN_SAVE_GAME 0x3d196f0u
#define JOIN_SAVE_COUNTDOWN 0x3d198a8u
#define JOIN_SAVE_MODIFIED 0x31c20c7u
/* X4's compresssaves byte: the join save runs with it 0 and the writer thread compresses (join_save_gzip). */
#define JOIN_SAVE_COMPRESS 0x2f4b9bdu
#define JOIN_CTX_LIST 0x6cf2808u /* AI::g_AIScriptContextList: its first context */
#define JOIN_CTX_TAIL 0x6cf2de0u /* its last context */
#define JOIN_CTX_PREV 0xb0u
#define JOIN_CTX_NEXT 0xb8u
#define JOIN_CUE_VTABLE CUE_PATH_VT /* MD::Cue's vtable */
#define JOIN_DIR_TREE 0x1c0u
#define JOIN_TREE_ROOT 0x08u
#define JOIN_TREE_FIRST 0x20u
#define JOIN_TREE_SIZE 0x28u
#define JOIN_DIR_VEC 0x200u
#define JOIN_DIR_VEC_INDEX 0x230u
#define JOIN_NODE_KEY 0x20u
#define JOIN_NODE_CTX 0x28u
#define JOIN_CTX_SCRIPT 0xd8u
#define JOIN_CTX_ENTITY 0x120u
#define JOIN_CTX_MASK 0x188u
#define JOIN_CTX_REASON 0x18cu
#define JOIN_CTX_DUE 0x190u
#define JOIN_CTX_NODE 0x1a8u
#define JOIN_CTX_VEC 0x1b0u
#define JOIN_MD_HEAP 0x40u
#define JOIN_MD_RELEASE 0x58u
#define JOIN_MD_QUEUED 0xa0u
/* A static cue's path fields are determinism/scripts/md/cue_name.h's. */
#define JOIN_CUE_NAME CUE_PATH_NAME /* a static cue's own name */
#define JOIN_CUE_SCRIPT CUE_PATH_SCRIPT /* a static cue's MD script, 0 in an instance */
#define JOIN_SCRIPT_NAME CUE_PATH_SCRIPT_NAME /* the MD script's name */
#define JOIN_CUE_PARENT CUE_PATH_PARENT
#define JOIN_CUE_DEF CUE_PATH_DEF
#define JOIN_CUE_CREATOR 0x168u
#define JOIN_CUE_ROOT 0x170u
#define JOIN_CUE_STATE 0x180u
#define JOIN_CUE_CHILDREN CUE_PATH_SLOTS
#define JOIN_CUE_INSTANCES 0x1a8u /* the root instances this cue created, in saved order */
#define JOIN_CUE_ACTIVATION 0x1f8u
/* Parents from a nested cue up to its root instance, from a static cue up to its root. */
#define JOIN_CUE_DEPTH 64u
#define JOIN_CUE_CREATORS 8u /* creators from a root instance up to a static cue */
#define JOIN_CUE_LIST_MAX 1000000u
#define JOIN_MAX_RECORDS 4000000u
#define JOIN_IDMAP_BITS 21u

/* ---- Section kinds and package versions ---- */

enum {
    JOIN_SEC_GATE = 1,
    JOIN_SEC_IDS,
    JOIN_SEC_WAKE,
    JOIN_SEC_WAKEVEC,
    JOIN_SEC_MDHEAP,
    JOIN_SEC_MODULES,
    JOIN_SEC_CTX,
    JOIN_SEC_LUA,
    JOIN_SEC_HEALTH,
    JOIN_SEC_POSE,
    JOIN_SEC_SHIELD,
    JOIN_SEC_NAV,
    JOIN_SEC_ATTN,
    JOIN_SEC_KEYS,
    JOIN_SEC_PATH,
    JOIN_SEC_REGION,
    JOIN_SEC_FLIGHT,
    JOIN_SEC_SPLINE,
    JOIN_SEC_AGENT,
    JOIN_SEC_ROUTE,
    JOIN_SEC_PARAM,
    JOIN_SEC_DOCK,
    JOIN_SEC_STEER,
    JOIN_SEC_STEERPT,
    JOIN_SEC_SOLVER,
    JOIN_SEC_BULLET,
    JOIN_SEC_GRAV,
    JOIN_SEC_GRAVC,
    JOIN_SEC_GRAVS,
    JOIN_SEC_SPLM,
    JOIN_SEC_SPLME,
    JOIN_SEC_SPLMSEG,
    JOIN_SEC_GRAVN,
    JOIN_SEC_GRAVP,
    JOIN_SEC_GRAVQ,
    JOIN_SEC_JOBE,
    JOIN_SEC_EVQT,
    JOIN_SEC_GRAVD,
    JOIN_SEC_VIEWK,
    JOIN_SEC_VIEWKC,
    JOIN_SEC_VIEWF,
    JOIN_SEC_VIEWP,
    JOIN_SEC_SHOOT,
    JOIN_SEC_ATTK,
    JOIN_SEC_LIVEF,
    JOIN_SEC_SPEC,
    JOIN_SEC_NAVC,
    JOIN_SEC_JOBS,
    JOIN_SEC_GONE,
    JOIN_SEC_BODY,
    JOIN_SEC_BUPD,
    JOIN_SEC_LDC,
    JOIN_SEC_NAVT,
    JOIN_SEC_NMESH,
    JOIN_SEC_NOCT,
    JOIN_SEC_AGTT,
    JOIN_SEC_AGCB,
    JOIN_SEC_PBNK,
    JOIN_SEC_PEND,
    JOIN_SEC_GRAVB,
    JOIN_SEC_VIEWL,
    JOIN_SEC_IKV,
    JOIN_SEC_RCNT,
    JOIN_SEC_ECOS,
    JOIN_SEC_SHPW,
    JOIN_SEC_TRDN,
    JOIN_SEC_NPCA,
    JOIN_SEC_JOBG,
    JOIN_SEC_CODE,
    JOIN_SEC_ENGR,
    JOIN_SEC_SHGR,
    JOIN_SEC_BNDS,
    JOIN_SEC_OMGS,
    JOIN_SEC_RESV,
    JOIN_SEC_PCSV,
    JOIN_SEC_CONN,
    JOIN_SEC_WARP,
    JOIN_SEC_ARES,
    JOIN_SEC_LSTN,
    JOIN_SEC_UNDK,
    JOIN_SEC_SRCS,
    JOIN_SEC_FOBJ,
    JOIN_SEC_CUEI,
    JOIN_SEC_ANIS,
    JOIN_SEC_ANIL,
    JOIN_SEC_ZREF,
    JOIN_SEC_SREF,
    JOIN_SEC_PMOD,
    JOIN_SEC_NEED,
    JOIN_SEC_ACCT,
    JOIN_SEC_KIDS,
    JOIN_SEC_DOOR,
    JOIN_SEC_DRON,
    JOIN_SEC_REFP,
    JOIN_SEC_SPWN,
    JOIN_SEC_DKEY,
    JOIN_SEC_DEFR,
    JOIN_SEC_BCLK,
    JOIN_SEC_HWCF,
    JOIN_SEC_TURT,
    JOIN_SEC_SMOV,
    JOIN_SEC_BAYF,
    JOIN_SEC_RRCS,
    JOIN_SEC_VIEWM,
    JOIN_SEC_ADAPT
};
/* Package versions: each version added sections (docs/native/history/join.md). An older package is still
 * read; a strict joiner refuses it (package_v1 .. package_v11). */
#define JOIN_PACKAGE_VERSION 13u
#define JOIN_SECTIONS(version) \
    ((version) >= 13   ? 102u  \
     : (version) >= 12 ? 35u   \
     : (version) >= 11 ? 29u   \
     : (version) >= 10 ? 26u   \
     : (version) >= 9  ? 24u   \
     : (version) >= 8  ? 22u   \
     : (version) >= 7  ? 20u   \
     : (version) >= 6  ? 19u   \
     : (version) >= 5  ? 18u   \
     : (version) >= 4  ? 16u   \
     : (version) >= 3  ? 14u   \
     : (version) >= 2  ? 10u   \
                       : 8u)

/* ---- Refusal reasons, states, modes ---- */

/* FAILED and ABORT reasons, shared with native_gate_join.py REASONS and native_gate_join_core.lua. */
enum {
    JOIN_WHY_NONE,
    JOIN_WHY_NOT_ARMED,
    JOIN_WHY_NOT_POSSIBLE,
    JOIN_WHY_SAVE_FAILED,
    JOIN_WHY_FILE_MISSING,
    JOIN_WHY_CAPTURE,
    JOIN_WHY_UNSUPPORTED,
    JOIN_WHY_PACKAGE_WRITE,
    JOIN_WHY_BUSY,
    JOIN_WHY_TIMEOUT,
    JOIN_WHY_MISMATCH
};
/* JOIN_WRITING: saved and captured; the package is written and hashed on a worker thread while the session
 * steps on. join_writer_poll turns it into DONE or FAILED at a later step boundary. */
enum {
    JOIN_IDLE,
    JOIN_ARMED,
    JOIN_DONE,
    JOIN_FAILED,
    JOIN_WRITING
};
enum {
    JOIN_STRICT = 0,
    JOIN_REPORT = 1
};

/* ---- Version 1: contexts, timed wakes, wake vectors, MD heap, identities ---- */

typedef struct {
    uint64_t owner, script;
    uint32_t klass, version;
} join_ctx_rec;
typedef struct {
    uint64_t owner, script, due;
    uint32_t klass, version, reason, flags;
} join_wake_rec;
typedef struct {
    uint64_t owner, script;
    uint32_t klass, version, vector, position, mask, pad;
} join_vec_rec;
typedef struct {
    uint64_t name, root, time, activation;
    uint32_t seq, kind, ordinal, state;
} join_md_rec;
typedef struct {
    uint64_t runtime, portable;
    uint32_t klass, pad;
} join_id_rec;

/* ---- Version 2: HEALTH, POSE (session/join/join_world.h) ---- */

/* A destructible's hull and its shield group's value and changed time; a pure-transform controller's pose
 * lanes. Sorted by portable ID. */
typedef struct {
    uint64_t portable, hull, value, changed, maximum;
    uint32_t flags, count;
} join_health_rec;
typedef struct {
    uint64_t portable;
    uint32_t kind, form;
    uint32_t xyz[12];
} join_pose_rec;
enum {
    JOIN_HEALTH_SHIELD = 1u,
    JOIN_HEALTH_FULL = 2u
};

/* ---- Version 3: SHIELD, NAV, ATTN, KEYS ---- */

/* Sorted by portable ID; KEYS by table, then key.
 *   SHIELD  a shield group's other census fields
 *   NAV     a navigation controller's dues and cursor, and both pathing state banks by role
 *   ATTN    every present object's attention level, and an Object's attention due
 *   KEYS    the gate's first-call tables, so that the joiner's first calls are the session's */
typedef struct {
    uint64_t portable, delay;
    uint32_t rate, factor, mods[3], flags;
} join_shield_rec;
enum {
    JOIN_SHIELD_MODS_PRESENT = 1u
};
typedef struct {
    uint32_t xyz[18];
    uint64_t ref[2], eta, pending_ref, pending_count;
    uint32_t mode;
    uint8_t arrived, notified, layer, pending_state;
} join_nav_bank;
typedef struct {
    uint64_t portable, refresh, params_due, probe_due;
    uint32_t relation;
    uint8_t params_on, probe_on, flags, pad;
    join_nav_bank bank[2];
} join_nav_rec;
typedef struct {
    uint64_t portable, due;
    uint32_t level, flags;
} join_attn_rec;
enum {
    JOIN_ATTN_DUE = 1u,
    JOIN_ATTN_SETTLED = 2u
}; /* SETTLED: the session's per-level state agrees with its level (attn_states) */
typedef struct {
    uint64_t key;
    uint32_t table, actor;
} join_key_rec;
enum {
    JOIN_KEYS_ATTENTION_ALL = 1u,
    JOIN_KEYS_NAV_PROBE,
    JOIN_KEYS_NAV_PARAMS,
    JOIN_KEYS_ATTENTION_ACTOR,
    JOIN_KEYS_NAV_ACTOR,
    JOIN_KEYS_TABLES
};
_Static_assert(sizeof(join_shield_rec) == 40 && sizeof(join_nav_bank) == 120 && sizeof(join_nav_rec) == 280 &&
                       sizeof(join_attn_rec) == 24 && sizeof(join_key_rec) == 16,
               "join v3 record layout (native_gate_join.py)");

/* ---- Version 4: PATH, REGION ---- */

/*   PATH    the pathing manager as its next pass finds it: batch vectors, batches, members, new Agents
 *   REGION  every hazard region's damage field timers, sorted by (region, field) */
typedef struct {
    uint64_t portable;
    uint32_t kind, vector, batch, position, value, flags;
} join_path_rec;
enum {
    JOIN_PATH_KIND_MANAGER = 0u,
    JOIN_PATH_KIND_BATCH = 1u,
    JOIN_PATH_KIND_MEMBER = 2u,
    JOIN_PATH_KIND_PENDING = 3u
};
enum {
    JOIN_PATH_LOCAL = 1u
};
typedef struct {
    uint64_t region, last, due;
    uint32_t field, flags;
} join_region_rec;
_Static_assert(sizeof(join_path_rec) == 32 && sizeof(join_region_rec) == 32,
               "join v4 record layout (native_gate_join.py)");

/* ---- Version 5: FLIGHT, SPLINE ---- */

/*   FLIGHT  every navigation Agent's flight control model; a linear one with what its step reads
 *   SPLINE  the linear models' leg splines: Bezier segments and parameter pairs */
#define JOIN_FLIGHT_STATE 204u
#define JOIN_FLIGHT_SEGMENTS 64u
#define JOIN_FLIGHT_PAIRS 128u
#define JOIN_FLIGHT_SEGMENT 0xa0u
#define JOIN_FLIGHT_PAIRS_PER 20u
enum {
    JOIN_FLIGHT_OTHER = 1u,
    JOIN_FLIGHT_WORD = 2u,
    JOIN_FLIGHT_UNCARRIED = 4u
};
typedef struct {
    uint64_t portable;
    uint32_t kind, flags, segments, pairs;
    unsigned char state[JOIN_FLIGHT_STATE];
    uint32_t reserved;
} join_flight_rec;
typedef struct {
    uint64_t portable;
    uint32_t part, index;
    unsigned char data[JOIN_FLIGHT_SEGMENT];
} join_spline_rec;
_Static_assert(sizeof(join_flight_rec) == 232 && sizeof(join_spline_rec) == 176,
               "join v5 record layout (native_gate_join.py)");

/* ---- Version 6: AGENT ---- */

/* One record per FLIGHT record: the Agent inputs that the linear step and the Agent update read. `waited`: its updates
 * since it waits for a transition (the last flag), above 10 of which X4 gives up and tells the ship. */
#define JOIN_AGENT_VALUES 18u
#define JOIN_AGENT_FLAGS 12u
#define JOIN_AGENT_MADE 10u
typedef struct {
    uint64_t portable;
    uint32_t value[JOIN_AGENT_VALUES];
    unsigned char flag[JOIN_AGENT_FLAGS];
    uint16_t waypoints, pending, members, formation;
    uint32_t waited;
    uint32_t made[JOIN_AGENT_MADE]; /* its limits when X4 made it: how far it looks for obstacles, how it turns in a dogfight */
} join_agent_rec;
_Static_assert(sizeof(join_agent_rec) == 144, "join v6 record layout (native_gate_join.py)");

/* ---- Version 7: ROUTE ---- */

/* Per AGENT record a head, then the Agent's waypoint and pending waypoint entries, in (portable, kind, list,
 * index) order. A reference is a portable ID; a flags bit marks one that had none. */
#define JOIN_ROUTE_REFS 5u
#define JOIN_ROUTE_DATA 168u
/* Waypoints per vector: a late join's ship on a highway route held 68, more than the 64 of before. */
#define JOIN_ROUTE_POINTS 256u
enum {
    JOIN_ROUTE_HEAD = 0u,
    JOIN_ROUTE_POINT = 1u
};
enum {
    JOIN_ROUTE_UNMAPPED = 0x1fu,
    JOIN_ROUTE_SUB = 0x20u,
    JOIN_ROUTE_CONN = 0x40u,
    JOIN_ROUTE_SUB_CONN = 0x80u,
    JOIN_ROUTE_OTHER = 0x100u,
    JOIN_ROUTE_LINEAR = 0x200u,
    /* native_gate_join_forced_ref: a head's data[16..23] holds the forced reference's portable ID; every head
     * of a package agrees; without the flag these bytes stay 0. FORCE_UNMAPPED: it had no portable ID. */
    JOIN_ROUTE_FORCED = 0x400u,
    JOIN_ROUTE_FORCE_BIT = 11u,
    JOIN_ROUTE_FORCE_UNMAPPED = 1u << JOIN_ROUTE_FORCE_BIT
};
typedef struct {
    uint64_t portable;
    uint32_t kind;
    uint16_t list, index;
    uint32_t flags, reserved;
    uint64_t ref[JOIN_ROUTE_REFS];
    unsigned char data[JOIN_ROUTE_DATA];
} join_route_rec;
_Static_assert(sizeof(join_route_rec) == 232, "join v7 record layout (native_gate_join.py)");

/* ---- Version 8: PARAM, DOCK ---- */

/*   PARAM  per AGENT record: the Agent's three flight parameter slots, read, write and its own copy
 *   DOCK   every dock and undock movement controller's state, as the census hashes it */
#define JOIN_PARAM_ROLES 3u
#define JOIN_PARAM_SLOT 0x180u
#define JOIN_DOCK_VECTORS 14u
typedef struct {
    uint64_t portable;
    uint32_t flags, reserved;
    unsigned char slot[JOIN_PARAM_ROLES][JOIN_PARAM_SLOT];
} join_param_rec;
typedef struct {
    uint64_t portable;
    uint32_t kind, flags;
    uint64_t time;
    uint32_t animation;
    unsigned char option[2];
    uint16_t reserved;
    uint32_t xyz[JOIN_DOCK_VECTORS * 3];
} join_dock_rec;
_Static_assert(sizeof(join_param_rec) == 1168 && sizeof(join_dock_rec) == 200,
               "join v8 record layout (native_gate_join.py)");

/* ---- Version 9: STEER, STEERPT ---- */

/*   STEER    every steering flight control model's state and its two behaviours
 *   STEERPT  their path points, as ROUTE's points */
#define JOIN_STEER_MODEL 592u
#define JOIN_STEER_STATE 96u
enum {
    JOIN_STEER_UNMAPPED = 3u,
    JOIN_STEER_UNCARRIED0 = 4u,
    JOIN_STEER_UNCARRIED1 = 8u,
    JOIN_STEER_POINTS = 16u,
    JOIN_STEER_JOB = 32u
};
typedef struct {
    uint64_t portable;
    uint32_t flags, kind;
    uint64_t ref[2];
    uint32_t behaviour[2];
    uint16_t points, contacts;
    uint32_t reserved;
    unsigned char model[JOIN_STEER_MODEL];
    unsigned char state[2][JOIN_STEER_STATE];
} join_steer_rec;
_Static_assert(sizeof(join_steer_rec) == 832, "join v9 record layout (native_gate_join.py)");

/* ---- Version 10: SOLVER, BULLET ---- */

/*   SOLVER  every navigation Agent's motion solver, its pointers into itself and the image normalized; one
 *           that names a place of X4 our map does not know (JOIN_SOLVER_UNKNOWN) is not applied
 *   BULLET  a census of the projectiles in flight at T; the joiner writes nothing
 * Only SOLVER's (portable, kind) enter the portable digest: the constructor leaves bytes unset. */
#define JOIN_SOLVER_BYTES 0x18f60u
#define JOIN_SOLVER_POINTERS 256u
#define JOIN_SOLVER_DORMANT 256u
#define JOIN_BULLET_BYTES 0x330u
#define JOIN_BULLET_MOTION 0xb0u
#define JOIN_BULLET_MACRO 64u
enum {
    JOIN_SOLVER_ACTIVE = 1u,
    JOIN_SOLVER_OVERFLOW = 2u,
    JOIN_SOLVER_UNKNOWN = 4u
};
enum {
    JOIN_BULLET_NO_SHOOTER = 1u,
    JOIN_BULLET_NO_MACRO = 2u,
    JOIN_BULLET_NO_MOTION = 4u,
    JOIN_BULLET_BEAM = 8u /* motion +0x60.. holds the beam's own controller's words (join_bullet_beam) */
};
/* BULLET: a zone without a portable ID, keyed by its runtime ID. */
#define JOIN_BULLET_ZONE_RUNTIME (1ull << 63)
typedef struct {
    uint64_t portable;
    uint32_t flags, kind, pointers, reserved;
    uint32_t pointer[JOIN_SOLVER_POINTERS];
    unsigned char data[JOIN_SOLVER_BYTES];
} join_solver_rec;
typedef struct {
    uint64_t zone, shooter;
    uint32_t position, index, flags, motion_kind;
    char macro[JOIN_BULLET_MACRO];
    unsigned char bullet[JOIN_BULLET_BYTES];
    unsigned char motion[JOIN_BULLET_MOTION];
} join_bullet_rec;
_Static_assert(sizeof(join_solver_rec) == 103288 && sizeof(join_bullet_rec) == 1088,
               "join v10 record layout (native_gate_join.py)");

/* ---- Version 11: GRAV, GRAVC, GRAVS ---- */

/* The save writes every radar unit empty, so a loaded unit's first scans post events the session never posts.
 *   GRAV   every Gravidar unit's state, sorted by its owner's portable ID
 *   GRAVC  their contacts in the session's order; a dead contact by its runtime ID
 *   GRAVS  the worker's active sources, the sectors' factor-pass deadlines, the round-robin sector cursor */
#define JOIN_GRAV_BYTES 0xc8u
#define JOIN_GRAV_LISTS 4u
enum {
    JOIN_GRAV_ACTIVE = 1u,
    JOIN_GRAV_UNCARRIED = 2u
};
enum {
    JOIN_GRAVC_UNMAPPED = 1u,
    JOIN_GRAVC_DEAD = 2u
};
enum {
    JOIN_GRAVS_PENDING = 0u,
    JOIN_GRAVS_CURRENT = 1u,
    JOIN_GRAVS_SECTOR = 2u,
    JOIN_GRAVS_CURSOR = 3u,
    JOIN_GRAVS_LISTED = 4u /* behind the cursor: the key of one sector of its round (ai_sched_leave_out) */
};
enum {
    JOIN_GRAVS_UNMAPPED = 1u,
    JOIN_GRAVS_SEEN = 2u
};
typedef struct {
    uint64_t portable;
    uint32_t kind, flags;
    uint32_t count[JOIN_GRAV_LISTS];
    unsigned char unit[JOIN_GRAV_BYTES];
} join_grav_rec;
typedef struct {
    uint64_t portable;
    uint32_t list, index;
    uint64_t contact;
    uint32_t flags, reserved;
} join_gravc_rec;
typedef struct {
    uint64_t portable, value;
    uint32_t kind, index, flags, reserved;
} join_gravs_rec;
_Static_assert(sizeof(join_grav_rec) == 232 && sizeof(join_gravc_rec) == 32 && sizeof(join_gravs_rec) == 32,
               "join v11 record layout (native_gate_join.py)");

/* ---- Version 12: SPLM, SPLME, SPLMSEG, GRAVN, GRAVP, GRAVQ ---- */

/* The save keeps no spline model's route, so a joiner's model brakes.
 *   SPLM     one record per spline model: its bytes and the lengths of its deques and splines
 *   SPLME    one record per deque entry, with the spline it owns
 *   SPLMSEG  the splines' segments and pairs, as SPLINE's records */
#define JOIN_SPLM_BYTES 0x4c0u
#define JOIN_SPLM_ENTRIES 64u
enum {
    JOIN_SPLM_REQUESTS = 1u,
    JOIN_SPLM_UNCARRIED = 2u
};
enum {
    JOIN_SPLME_SPLINE = 1u
};
typedef struct {
    uint64_t portable;
    uint32_t flags, entries[2], requests, segments[2], pairs[2], reserved[2];
    unsigned char model[JOIN_SPLM_BYTES];
} join_splm_rec;
typedef struct {
    uint64_t portable;
    uint32_t list, index, flags, segments, pairs, reserved;
    unsigned char entry[0x50], spline[0x50];
} join_splme_rec;
/* GRAVN: the Gravidar zone groups' neighbour lists, which X4 builds as zones are added. One record per
 * (sector, zone, neighbour), sorted; a group without neighbours has one record with neighbour 0 and flag
 * 4. */
enum {
    JOIN_GRAVN_ZONE_UNMAPPED = 1u,
    JOIN_GRAVN_NEIGHBOUR_UNMAPPED = 2u,
    JOIN_GRAVN_NONE = 4u
};
typedef struct {
    uint64_t sector, zone, neighbour;
    uint32_t flags, reserved;
} join_gravn_rec;
/* GRAVP: the published view cache poses the radar reads, for every Gravidar unit's owner and its ancestors
 * below the sector, both views. Sorted by (portable, rel). */
enum {
    JOIN_GRAVP_PRESENT = 1u
};
typedef struct {
    uint64_t portable;
    uint32_t rel, flags;
    unsigned char pose[0x40];
} join_gravp_rec;
/* GRAVQ: the Gravidar worker's private command list at T, in list order: the has-scanned posts of the pass of
 * T. */
enum {
    JOIN_GRAVQ_UNMAPPED = 1u,
    JOIN_GRAVQ_OTHER = 2u
};
typedef struct {
    uint64_t portable;
    uint32_t index, kind, flags, event;
    uint64_t time, q[2];
} join_gravq_rec;

/* ==== Version 13's records and the GATE record ==== */

/* ---- Version 13: the job engine, events, the view cache, weapons ---- */

/* JOBE: the job engine's schedule at T, at most one record. A load runs a full pass at once; the session runs
 * one 5 s after its last. */
enum {
    JOIN_JOBE_ENABLED = 1u,
    JOIN_JOBE_RUNNING = 2u,
    JOIN_JOBE_GATE = 4u
}; /* GATE: the global job switch */
#define JOIN_JOBE_CURSOR 112u
typedef struct {
    uint64_t last;
    uint32_t flags, len;
    char cursor[JOIN_JOBE_CURSOR];
} join_jobe_rec;
/* EVQT: the events waiting in their sources at T, which a load schedules anew. One record per event, sorted
 * by (portable, class, time, place). */
/* RUNTIME: a source without a portable ID by its runtime ID, which the load keeps; UNMAPPED: none at all.
 * PAYLOAD: a second record of an NPC created event, naming its NPC: every such event has the universe as its
 * source. */
enum {
    JOIN_EVQT_UNMAPPED = 1u,
    JOIN_EVQT_RUNTIME = 2u,
    JOIN_EVQT_PAYLOAD = 4u
};
typedef struct {
    uint64_t portable;
    uint32_t cls, type, index, flags;
    uint64_t time;
} join_evqt_rec;
/* GRAVD: every ship's cached parent in both views of the view cache: the radar's gather drops ships docked
 * inside. Sorted by (ship, view). */
enum {
    JOIN_GRAVD_NONE = 1u,
    JOIN_GRAVD_UNMAPPED = 2u
};
typedef struct {
    uint64_t portable, parent;
    uint32_t rel, flags;
} join_gravd_rec;
/* VIEWK, VIEWKC: the view cache's pending flags and published children the session left unpublished. The
 * joiner writes the flags, and the session's children where they are among its own. Not in the portable
 * digest. */
#define JOIN_VIEWK_PENDING 0x7u
#define JOIN_VIEWK_CHILDREN 65536u
#define JOIN_VIEWK_MAX 400000u
enum {
    JOIN_VIEWK_UNMAPPED = 1u,
    JOIN_VIEWK_UNREAD = 2u
};
typedef struct {
    uint64_t portable;
    uint32_t rel, flags, vflags, count;
} join_viewk_rec;
typedef struct {
    uint64_t portable, child;
    uint32_t rel, index;
} join_viewkc_rec;
/* VIEWF: every component's view flags, both views. The joiner keeps its own words on every component the
 * session had in flight and on all its ancestors, and writes the session's everywhere else. Sorted by
 * portable ID; not in the portable digest. */
#define JOIN_VIEWF_INFLIGHT 0x80000000u
#define JOIN_VIEWF_KEEP 3u
typedef struct {
    uint64_t portable;
    uint32_t flags[2], attention[2];
} join_viewf_rec;
/* VIEWP: the settled published pose of every component whose cached parent is a zone, beyond GRAVP's radar
 * owners. Written at the admission, restored after T+1 and T+2. Sorted by portable ID; not in the portable
 * digest. */
typedef struct {
    uint64_t portable;
    unsigned char pose[0x40];
} join_viewp_rec;
/* SHOOT: every weapon's shoot controller and shot state, which the save keeps only as a rounded last shot
 * time. Sorted by portable ID; not in the portable digest. */
/* tol: the controller's aim cone, slightly wider in a controller made at a load than in one made at the
 * boot. */
typedef struct {
    uint64_t portable, lastshot, ctl[5];
    unsigned char aim[0x20];
    uint32_t ctl_vt;
    uint8_t wflags[3], cflags[2], has_ctl, pad[2];
    uint32_t tol;
} join_shoot_rec;
/* ATTK: a destructible's attack throttle times at full precision, which the save keeps to four decimals.
 * pad 0; with pad JOIN_ATTK_EVASION a ship's evasion instead, which the save leaves out: times[0] when it last
 * ran down (double), times[1] its value (float), all else 0. The save leaves out two choices of a gun's
 * controller too, one row for each such gun: with JOIN_ATTK_TARGET attacker is the target it chose last (0
 * none), with JOIN_ATTK_AIM times[0..1] are the four floats of its aim point; all else 0. And it leaves out who
 * shot at a player lately: with JOIN_ATTK_NOTICED portable is a shooter, attacker the player that has it in its
 * list and times[0] until when (a game time, double), all else 0. And with JOIN_ATTK_BARREL what a gun goes on
 * from: times[0] the barrel of its last shot, times[1] its next barrel, times[2] 1 once it has said that it
 * aims, and 2 while its joints turn back to their places; not all 0, all else 0. And with JOIN_ATTK_MISSILES a ship
 * or station that missiles fly at: times[0] how many, times[1] 1 when X4 holds them for enough; not both 0, all else
 * 0. And with JOIN_ATTK_LOAD what a
 * gun's next shot waits for: method JOIN_GUN_LOAD_CTL with a controller, times[0] since when it aims, times[1]
 * since when it charges, times[2] how far its aim is (float) and, in the high half, the shots left in its
 * magazine; attacker 0, without a controller only the latter. And with JOIN_ATTK_HEAT how hot a gun is:
 * times[0] since when (double), times[1] until when it is too hot (double, -1 it is not), times[2] its heat
 * (int) and, from bit 32 on, two bytes: it fires, and X4's own mark beside that; method and attacker 0.
 * Sorted by portable ID, then
 * pad (of JOIN_ATTK_NOTICED there may be one row for each player: then attacker); not in the portable digest. */
#define JOIN_ATTK_EVASION 1u
#define JOIN_ATTK_TARGET 2u
#define JOIN_ATTK_AIM 3u
#define JOIN_ATTK_NOTICED 4u
#define JOIN_ATTK_BARREL 5u
#define JOIN_ATTK_MISSILES 6u
#define JOIN_ATTK_LOAD 7u
#define JOIN_ATTK_HEAT 8u /* these rows go in the text part (package_write.h), not in the section */
#define JOIN_TEXT_HEAT "c_heat"
#define JOIN_GUN_HEAT_BITS 0x101ffffffffull /* what times[2] of such a row may hold */
#define JOIN_GUN_LOAD_CTL 1u
#define JOIN_GUN_LOAD_CHARGED 2u
#define JOIN_GUN_BARRELS 64u /* a barrel's number is below this */
typedef struct {
    uint64_t portable, attacker, times[3];
    uint32_t method, pad;
} join_attk_rec;
/* LIVEF: live publication flags the session holds stale and the joiner's load computes afresh: the bits to
 * set and to clear. Sorted by portable ID; not in the portable digest. */
typedef struct {
    uint64_t portable;
    uint32_t set, clear;
} join_livef_rec;
#define JOIN_LIVEF_BITS 0x20u /* the transform publication's static bit */
/* SPEC: the view cache specification entries, which a load starts at a random phase. Sorted by (portable ID,
 * kind); not in the portable digest. */
typedef struct {
    uint64_t portable;
    uint32_t kind, flags, klass, trunc;
    uint64_t interval, last;
} join_spec_rec;
/* NAVC: a navigation controller's cached transform and velocity, which the load overwrites with the save's
 * pose. Sorted by portable ID; not in the portable digest. */
typedef struct {
    uint64_t portable;
    unsigned char cache[0x60];
} join_navc_rec;

/* ---- Version 13: jobs, gone rows, bodies and the later sections ---- */

/* JOBS: per job with a state object, the state's word +0x48, compared only. The job by the FNV-1a hash of its
 * ID and its place in the tree; sorted by place; not in the portable digest. */
/* JOBS: active and waiting, the lengths of the state's ship vectors, in the former padding. */
typedef struct {
    uint64_t hash, value;
    uint32_t index;
    uint16_t active, waiting;
} join_jobs_rec;
/* GONE: a census row of the session whose object is gone at T (join_capture_gone). */
typedef struct {
    uint64_t portable;
} join_gone_rec;
/* BODY: a destructible's physics body (session/join/join_body.h); flags: X4's three and JOIN_BODY_SENSOR; pad 1
 * when the body moves. */
typedef struct {
    uint64_t portable;
    uint32_t which, flags;
    uint32_t pose[8], motion[23], pad, pre[8], delta[8];
} join_body_rec;
/* BUPD: a build object's last build update time. */
typedef struct {
    uint64_t portable, last;
} join_bupd_rec;
/* LDC: a drifting object's movement controller. kind: which of X4's (JOIN_LDC_SLOWING ..), and with it which
 * fields the state holds, from its front; the rest and the padding are zero. */
#define JOIN_LDC_STATE 0x71u
typedef struct {
    uint64_t portable;
    unsigned char state[JOIN_LDC_STATE], kind, pad[6];
} join_ldc_rec;
#define JOIN_LDC_SLOWING 0u /* linear deceleration, and a towed ship */
#define JOIN_LDC_STEADY 1u  /* linear velocity */
#define JOIN_LDC_ACCEL 2u   /* linear acceleration */
/* NAVT: the five vectors of each pathing state bank beyond NAV's six, by role as NAV. */
#define JOIN_NAVT_VECTORS 5u
typedef struct {
    uint64_t portable;
    uint32_t xyz[2][JOIN_NAVT_VECTORS * 3];
} join_navt_rec;
/* NMESH: the nav mesh receipt (determinism/navigation/nav_mesh.h, 'sync'): the receipt, its build count, then
 * every build term it folded, sorted. None without 'sync'. */
typedef struct {
    uint64_t v;
} join_nmesh_rec;
/* NOCT: the nav octree's 'agreed' index table (determinism/navigation/nav_octree.h): the head, the indices
 * not shown, the hidden keys, the shown octrees. None without 'agreed'. */
enum {
    JOIN_NOCT_HEAD = 0u,
    JOIN_NOCT_ENTRY = 1u,
    JOIN_NOCT_HIDDEN = 2u,
    JOIN_NOCT_SHOWN = 3u
}; /* per octree shown */
typedef struct {
    uint64_t a, b, c, d;
    uint32_t klass;
    uint8_t flag, kind, agreed, shown;
} join_noct_rec;
static int join_noct_shape(const join_noct_rec *r, uint32_t n); /* in admit.h */
/* AGTT: per AGENT record, the Agent's times the loader resets, and how a script told it to fly: the kind of behaviour it
 * falls back to and flag bytes (the last ones 0). */
#define JOIN_AGTT_FIELDS 3u
#define JOIN_AGTT_FLAGS 12u
#define JOIN_AGTT_WAY 5u /* of them in use */
typedef struct {
    uint64_t portable, v[JOIN_AGTT_FIELDS];
    uint32_t fly;
    unsigned char flag[JOIN_AGTT_FLAGS];
} join_agtt_rec;
/* Package flag bit 1 (native_gate_join_probe_roles): AGCB's two probe banks are in read/write order, their
 * targets are portable and the last vector belongs to NAV or PBNK. The section size stays fixed. */
#define JOIN_FLAG_PROBE_ROLES 2u
/* Package flag bit 2 (native_gate_join_fence_ticks): an ANIT payload's index bit 8 marks a first tick whose
 * event key is the source's sole fence listener's. */
#define JOIN_FLAG_FENCE_TICKS 4u
/* Package flag bit 3 (native_gate_join_storage_ticks): ANIT storage payloads name their ship and storage by
 * 1-based positions in the session's IDS table. */
#define JOIN_FLAG_STORAGE_TICKS 8u
/* Package flag bits 24 to 31: the SETA votes that are on after T (seta_book, session/seta; sector loading on). */
#define JOIN_FLAG_SETA_SHIFT 24u
/* AGCB: a pilot slot ship's Agent's command and probe block, raw, by portable ID. */
#define JOIN_AGCB_AT 0x6e0u
#define JOIN_AGCB_BYTES 0x400u
typedef struct {
    uint64_t portable;
    unsigned char block[JOIN_AGCB_BYTES];
} join_agcb_rec;
/* PBNK: a pilot slot ship's Agent's two pathing state banks by role, NAV's and NAVT's fields. */
typedef struct {
    uint64_t portable;
    uint32_t flags, pad;
    join_nav_bank bank[2];
    uint32_t tail[2][JOIN_NAVT_VECTORS * 3];
} join_pbnk_rec;
/* PEND: a component's pending view cache flags, the nonzero ones by portable ID. */
#define JOIN_PEND_AT 0x1e0u
typedef struct {
    uint64_t portable;
    uint32_t word, pad;
} join_pend_rec;
/* GRAVB: the Gravidar's mapped bounds by role (read buffer, write buffer, base): a sector and its x, y, r. */
#define JOIN_GRAVB_ROLES 3u
typedef struct {
    uint64_t portable;
    uint32_t role, v[3];
} join_gravb_rec;
/* VIEWL: an object's live view and player view flags, the objects with either set. */
typedef struct {
    uint64_t portable;
    unsigned char live, player, pad[6];
} join_viewl_rec;
/* IKV: the state of an object's skeleton IK joints: per joint its group, index, value, time, rate and
 * target. */
#define JOIN_IKV_STATE 24u
#define JOIN_IKV_GROUPS 16u
#define JOIN_IKV_JOINTS 64u
typedef struct {
    uint64_t portable;
    uint16_t group, joint;
    uint32_t pad;
    unsigned char state[JOIN_IKV_STATE];
} join_ikv_rec;
/* RCNT: the reference count of every ship and docking bay the session created. */
typedef struct {
    uint64_t portable;
    uint32_t count, pad;
} join_rcnt_rec;
/* ECOS: every economy object's next and last economy run (determinism/random/economy_load.h). */
typedef struct {
    uint64_t portable;
    double next, last;
} join_ecos_rec;
/* SHPW: the words of every ship that a load leaves at their defaults. */
#define JOIN_SHPW_WORDS 6u
typedef struct {
    uint64_t portable;
    uint64_t word[JOIN_SHPW_WORDS];
} join_shpw_rec;
/* TRDN: a container's next trade offer update. */
typedef struct {
    uint64_t portable;
    double next;
} join_trdn_rec;
/* NPCA: an active NPC's activation: its flags, the animation's index and the activation's stamps. A dead NPC
 * that a script still holds has its key and the flag 4 alone. */
#define JOIN_NPCA_BYTES 48u
typedef struct {
    uint64_t portable;
    uint32_t flags, index;
    unsigned char stamps[JOIN_NPCA_BYTES];
} join_npca_rec;
/* JOBG: a job's own generator word, which its ship macro choice draws from (determinism/random/spawn_rng.h).
 * By the FNV-1a hash of the job's ID; sorted by hash. */
typedef struct {
    uint64_t hash, word;
} join_jobg_rec;
/* CODE: X4's object code counter and the game's code seed, at most one record. */
typedef struct {
    uint32_t counter, seed;
} join_code_rec;
/* ENGR: every engine's boost ramp and travel ramp: the times they were last integrated and their factors. */
typedef struct {
    uint64_t portable;
    double ramp_time;
    uint64_t ramp_word;
    double travel_time;
    uint32_t travel_factor, pad;
} join_engr_rec;
/* SHGR: the shield recharge groups a container keeps for its docked ships: value and changed time.
 * key stands for the group's name (slotw_number_key); pad has a flag, and in the bytes above it the
 * name's number on the session's PC. */
typedef struct {
    uint64_t container, ship;
    uint32_t key, pad;
    double value, changed;
} join_shgr_rec;
/* BNDS: every station's five bounding structs and the six floats after them. */
#define JOIN_BNDS_STRUCTS 5u
#define JOIN_BNDS_TAIL_WORDS 6u
#define JOIN_BNDS_WORDS (JOIN_BNDS_STRUCTS * 9u + JOIN_BNDS_TAIL_WORDS)
typedef struct {
    uint64_t portable;
    uint32_t word[JOIN_BNDS_WORDS], pad;
} join_bnds_rec;
/* RESV: every zone's space reservations: the box and the expiry of each. */
#define JOIN_RESV_BOX_BYTES 0x70u
typedef struct {
    uint64_t zone, owner, index;
    unsigned char box[JOIN_RESV_BOX_BYTES];
    double expiry;
} join_resv_rec;
/* CONN: the NPCs' connections with a partner at T, and those partners' own partners. Sorted by (owner,
 * id). */
typedef struct {
    uint64_t owner, id, peer_owner, peer_id;
} join_conn_rec;
/* WARP: every pending warp event of a keyed source: its due time and its destination transform. */
typedef struct {
    uint64_t portable, time;
    uint32_t index, flags;
    unsigned char xform[0x40];
} join_warp_rec;
/* ARES: the Agent result banks of every Agent AGENT carries, by role; a bank's runtime ID as a portable
 * ID. */
typedef struct {
    uint64_t portable, ref[2];
    uint32_t flags, reserved;
    unsigned char bank[2][0x60];
} join_ares_rec;
enum {
    JOIN_ARES_UNMAPPED0 = 1u,
    JOIN_ARES_UNMAPPED1 = 2u
};
/* LSTN: an event source's listeners for one event type, in the session's order. Sorted by (source, type,
 * index). */
typedef struct {
    uint64_t source, owner, script;
    uint32_t type, index, kind, flags;
} join_lstn_rec;
/* UNDK: a steering model's active undock behaviour, its runtime ID and image pointers made portable. */
#define JOIN_UNDK_BYTES 0xc8u
typedef struct {
    uint64_t portable, ref;
    uint32_t flags, reserved;
    unsigned char state[JOIN_UNDK_BYTES];
} join_undk_rec;
/* SRCS: a keyed script context's own list of sources, in its order. Sorted by (kind, owner, script,
 * index). */
typedef struct {
    uint64_t owner, script, source;
    uint32_t kind, index, flags, reserved;
} join_srcs_rec;
/* FOBJ: a region field's spawned-object list, in order; as field JOIN_FOBJ_WAITING the region's own list of
 * objects that left their field. Sorted by (region, field, index). */
#define JOIN_FOBJ_WAITING UINT32_MAX
typedef struct {
    uint64_t region, object;
    uint32_t field, index, flags, reserved;
} join_fobj_rec;
/* CUEI: every MD cue the saver's save numbered: its save ordinal and its runtime ID. The save writes the
 * ordinal instead of the runtime ID (modules_cues.h); a joiner places each loaded cue at the runtime ID its
 * ordinal maps to (session/join/join_ids.h). Sorted by ordinal. */
typedef struct {
    uint64_t runtime;
    uint32_t ordinal, reserved;
} join_cuei_rec;
/* ANIS: a part animation sequence of an object: its queue, flags, times, the keys of its first stages and its
 * unit's states. Sorted by (portable, part). */
#define JOIN_ANIS_KEYS 8u
typedef struct {
    uint64_t portable;
    uint32_t part;
    uint16_t stages;
    uint8_t flags, pending;
    uint32_t first, sig;
    uint64_t start, w70, w78, w80, keys[JOIN_ANIS_KEYS], state, next;
} join_anis_rec;
/* ANIL: a listener waiting in a sequence's unit. Sorted by (portable, part, place). */
typedef struct {
    uint64_t portable;
    uint32_t part;
    uint16_t place;
    uint8_t flag, reserved;
    uint32_t cls, pad;
    uint64_t target;
} join_anil_rec;
/* ZREF: the zone reference table a temporary zone's kill check asks: count and time per zone. */
typedef struct {
    uint64_t zone;
    int32_t count;
    uint32_t pad;
    double time;
} join_zref_rec;
/* SREF: the script positions and rotations the join save's <ref> writers were given, in save order
 * (session/join/join_sref.h). */
typedef struct {
    uint32_t kind, pad;
    unsigned char value[48];
} join_sref_rec;
/* PMOD: every processing module's next update time and the time of its last state. */
typedef struct {
    uint64_t portable, next, since;
} join_pmod_rec;
/* NEED: the resource needs a container keeps once something asked: per container a head and its maps'
 * entries. */
typedef struct {
    uint64_t portable, ware;
    int32_t amount;
    uint8_t which, flags;
    uint16_t pad;
} join_need_rec;
/* ACCT: the account a container trades on where it is not the default, which a load sets back. */
typedef struct {
    uint64_t portable, account;
} join_acct_rec;
/* KIDS: the order of an object's children of one class bucket where the session made the object or a
 * child. */
typedef struct {
    uint64_t parent, child;
    uint32_t bucket, index;
} join_kids_rec;
/* DOOR: the containers whose dock doors are not set up on the session, or whose doors' map is empty there. */
typedef struct {
    uint64_t portable, flags;
} join_door_rec;
/* DRON: a container's pending drone modes and user transport mode where they are not its current ones. */
typedef struct {
    uint64_t portable;
    uint32_t pending[3], user;
} join_dron_rec;
/* REFP: a container's price entries whose buy or sell price has hundredths, which the save drops. */
typedef struct {
    uint64_t portable, ware;
    int64_t buy, sell;
    uint32_t which, pad;
} join_refp_rec;
/* SPWN: an object spawned from a region's field and where it came from. */
typedef struct {
    uint64_t portable, region, sector;
    uint32_t field, area, flags, pad;
} join_spwn_rec;
/* DKEY: a key of a container's dock door map where the session's map is not empty. */
typedef struct {
    uint64_t portable, key;
} join_dkey_rec;
/* DEFR: a post on the deferred event list at T, in list order. */
typedef struct {
    uint64_t portable;
    uint32_t cls, index;
    uint64_t time, stamp, word, seller, buyer, partner;
    uint32_t amount, flags;
} join_defr_rec;
#define JOIN_DEFR_ARRIVED 0x2baab60u
#define JOIN_DEFR_RETURN 0x2ba7788u
#define JOIN_DEFR_TRADE 1u
#define JOIN_DEFR_UNIT 2u
/* BCLK: a note of the gate's body clock (determinism/random/move_rng.h), in slot order. */
typedef struct {
    uint64_t id, over_tick;
    uint32_t motion, slot;
    uint64_t start, whole;
} join_bclk_rec;
/* HWCF: a highway's access points and their fractions along its spline. */
#define JOIN_HWCF_MAX 256u
typedef struct {
    uint64_t portable;
    uint16_t index, count;
    uint32_t frac;
} join_hwcf_rec;
static int join_hwcf_shape(const join_hwcf_rec *r, uint32_t n); /* in session/join/join_world.h */
/* TURT: every weapon's next weapon-mode update time, which no save keeps. */
typedef struct {
    uint64_t portable;
    double next;
} join_turt_rec;
/* SMOV: the static movement controllers of a drifting wreck's parts, which a load can leave out. */
typedef struct {
    uint64_t portable;
    unsigned char xf[64];
} join_smov_rec;
/* BAYF: a docking bay's flag where it is not 1, which a load sets to 1. */
typedef struct {
    uint64_t portable;
    uint32_t flag, pad;
} join_bayf_rec;
/* RRCS (section 103, OPTIONAL in v13; only with native_gate_runtime_ids_recycle): the saver's
 * recycling state at T as lockstep_runtime_ids.h rrc_join_export writes it (the shared list head to
 * tail with generations, its pending pool, the round's cells), in 16-byte records: the byte length
 * u64, the bytes, zeros to the record's end. A package without recycling has no RRCS section, so it
 * is byte for byte what it was. */
typedef struct {
    unsigned char b[16];
} join_rrcs_rec;
/* VIEWM (section 104, OPTIONAL in v13; native_gate_join_viewm, default on): the published MOTION of every
 * component with a portable ID, the bytes +0x50..+0x6f of the view block each view's pose pointer names
 * (object+0xe0+view*0x80, +0x28: the pose +0..+0x3f, the velocity +0x50 and the angular velocity +0x60),
 * motion[0] the current view's, [1] the other's, only where one of them is not zero. GRAVP and VIEWP carry
 * the poses (0x40) and no motion: the joiner's blocks held the motion of its load at T+1, and every refresh
 * of an avoidance cache reads a contact without a pathing Agent, and the frames up the chain to the ship's
 * reference, from these blocks, motion included (at T+1 most contacts of a docking ship's cache apart by a
 * few ulps, the contacts' published blocks apart in +0x50..+0x6f only, never in the pose). Sorted by
 * portable ID; not in the portable digest. */
typedef struct {
    uint64_t portable;
    unsigned char motion[2][0x20];
} join_viewm_rec;
_Static_assert(sizeof(join_viewm_rec) == 72, "join VIEWM record layout (native_gate_join.py)");
/* ADAPT (section 105, OPTIONAL in v13): live protocol-5 adaptive window + dynamic tick-rate state at save tick T.
 * Allows hot-joining any running protocol-5 adaptive + dynamic tick-rate session without downgrading to fixed
 * protocol 4. Not in the portable digest (identical across every saver at T). */
enum {
    JOIN_ADAPT_FLAG_ADAPTIVE = 1u,
    JOIN_ADAPT_FLAG_TRATE_ARMED = 2u,
    JOIN_ADAPT_FLAG_TRATE_PENDING = 4u,
    JOIN_ADAPT_FLAG_FORWARD = 8u
};
typedef struct {
    uint64_t entry_start;
    uint64_t cursor;
    uint64_t tick_rate_epoch;
    uint64_t tick_rate_start;
    uint32_t protocol_version;
    uint32_t kmax;
    uint32_t epoch;
    uint32_t k;
    uint32_t lag;
    uint32_t pilot_delay;
    uint32_t dropped_mask;
    uint32_t follows;
    uint32_t tick_hz;
    uint32_t flags;
} join_adapt_rec;
_Static_assert(sizeof(join_adapt_rec) == 72, "join ADAPT record layout (native_gate_join.py)");
/* PLANS (records in the text part, package_write.h; native_gate_join_plans, default on): where every module of a construction
 * sequence stands, built or planned, as it is in the session's memory (join_world/capture/plans.h). One record an
 * entry: the station or build storage; list 0 its own sequence, 1 the build tasks that wait, 2 those that run; the
 * task's place in that list (0 for list 0); the entry's place in the sequence and how many entries that has; its
 * position and the three rows of its turn. By (station, list, task, entry), each once. Not in the portable digest. */
#define JOIN_TEXT_PLANS "c_plans"
#define JOIN_PLANS_ENTRIES_MAX 65536u
typedef struct {
    uint64_t portable;
    uint32_t list, task, entry, entries;
    float place[12];
} join_plan_rec;
_Static_assert(sizeof(join_plan_rec) == 72, "join PLANS record layout");
/* SPOKEN (records in the text part; native_gate_join_spoken, default on): the lines that are spoken at T
 * (join_world/capture/spoken.h). One record a speaker: the line's start on the unpaused clock, its length, when its
 * timer looks next (game time; 0: it stands in no timer), as bits; X4's state of it; which line of how many; the three
 * bytes about its event at a time of its own. By portable ID, each once. Not in the portable digest. */
#define JOIN_TEXT_SPOKEN "c_spoken"
#define JOIN_SPOKEN_LINES_MAX 65536u
typedef struct {
    uint64_t portable, start, length, due;
    uint32_t state, index, lines, event;
} join_spoken_rec;
_Static_assert(sizeof(join_spoken_rec) == 48, "join SPOKEN record layout");
/* SPEAKERS (records in the text part; native_gate_join_speakers, default on): the notes of whose the spoken lines are
 * (join_world/capture/speakers.h, presentation/ui/speech_local.h). One record a noted speaker, by its place in the
 * table, and a last one, `at` = JOIN_SPEAKERS_MAX, whose `owner` is where the next note goes when every place is taken.
 * lives: the speaker is in the world at T. Not in the portable digest. */
#define JOIN_TEXT_SPEAKERS "c_speakers"
#define JOIN_SPEAKERS_MAX 24u
typedef struct {
    uint64_t portable;
    uint32_t at, owner, kind, voice, lives, zero;
} join_speaker_rec;
_Static_assert(sizeof(join_speaker_rec) == 32, "join SPEAKERS record layout");
/* PICKUPS (records in the text part): the things on their way at T to the ship that picks them up
 * (x4/join/picked_up.h). One record a thing: when that began (game time, as bits), the seconds of its glide
 * and of its stop, thirteen vectors of three floats (place and turn where it began, where its stop ended and
 * beside the ship in the end, four each, and its spin at the start); glides: the stop is over. By portable
 * ID, each once. Not in the portable digest. */
#define JOIN_TEXT_PICKUPS "c_pickups"
#define JOIN_PICKUP_VECTORS 13u
typedef struct {
    uint64_t portable, began;
    float span[2], vector[JOIN_PICKUP_VECTORS][3];
    uint32_t glides;
} join_pickup_rec;
_Static_assert(sizeof(join_pickup_rec) == 184, "join PICKUPS record layout");
/* TURNS (records in the text part): at T the place in the row of its turrets of every ship and station that
 * takes more than a step for a round of them, or stands elsewhere than at the first (x4/join/turret_turns.h):
 * the place, how many turrets, and a sum over their portable IDs in the row's order. By portable ID, each
 * once. Not in the portable digest. */
#define JOIN_TEXT_TURNS "c_turret_turns"
#define JOIN_TURN_MOST 4096u /* our bound */
typedef struct {
    uint64_t portable, order;
    uint32_t turn, turrets;
} join_turn_rec;
_Static_assert(sizeof(join_turn_rec) == 24, "join TURNS record layout");
/* FUSES (records in the text part): every missile and bomb that asked just before T whether it is to
 * explode, and when (x4/join/fuses.h). By portable ID, each once. Not in the portable digest. */
#define JOIN_TEXT_FUSES "c_fuses"
typedef struct {
    uint64_t portable;
    double asked;
} join_fuse_rec;
_Static_assert(sizeof(join_fuse_rec) == 16, "join FUSES record layout");
/* CLIPS (records in the text part): every person at T for whom an animation waits behind the running one
 * (x4/join/next_clip.h): the row of clips they are in, the one that waits, the clip in it to begin with, by
 * their places among the character's, and X4's four marks on how it begins. By portable ID, each once. Not in
 * the portable digest. */
#define JOIN_TEXT_CLIPS "c_next_clips"
#define JOIN_CLIP_MOST 65536u /* our bound */
typedef struct {
    uint64_t portable;
    uint32_t now, next, entry;
    unsigned char how[4];
} join_clip_rec;
_Static_assert(sizeof(join_clip_rec) == 24, "join CLIPS record layout");
/* ROWS (words in the text part): the rows of a ship's, station's or space's parts that do not stand by
 * ascending portable ID (x4/join/part_rows.h): whose; the row's kind, depth, number of parts and a sum over
 * their IDs; then in the session's order each part's place among them by ascending ID, four to a word.
 * Without parts the row is left as it is; JOIN_ROWS_FULL: no room for this ship and all behind it. By ship
 * and place, each once. Not in the portable digest. */
#define JOIN_TEXT_ROWS "c_part_rows"
#define JOIN_ROWS_MOST 16384u    /* our bound, the parts of one row */
#define JOIN_ROWS_WORDS 1048576u /* our bound: 16 MB of text; a native Linux joiner takes 32 MB in all */
#define JOIN_ROWS_PLACE(kind, depth) ((uint64_t)(kind) << 56u | (uint64_t)(depth) << 48u)
#define JOIN_ROWS_FULL JOIN_ROWS_PLACE(255u, 255u)
#define JOIN_ROWS_PARTS(word) ((uint32_t)((word) >> 32u) & 65535u)
/* SCENES (words in the text part): the physics scenes at T (x4/join/scenes.h): scene A, then the view scenes'
 * table, five words each: the portable ID of its sector (A: only while it is pinned), of its anchor's zone,
 * since when it waits to be empty, 1 for a scene that is there at all (the table grows), and the sector it
 * was left by, which gets the same scene again; then two for each view point: the place in the table that
 * held its sector at the latch of T, plus one, and its portable ID. All or none. Not in the portable
 * digest. */
#define JOIN_TEXT_SCENES "c_scenes"
#define JOIN_SCENES_EACH 5u
#define JOIN_SCENES_PLACES (1u + VSC_ENTRIES)
#define JOIN_SCENES_WORDS (JOIN_SCENES_PLACES * JOIN_SCENES_EACH + 2u * VIEW_MAX)
/* CELLS (words in the text part): the stores of rocks around the players as they stand at T
 * (x4/join/rock_cells.h). Three counts: stores, cells, sectors. A store: its view point's slot, flags and
 * number of levels (JOIN_CELLS_STORE), the portable ID of the cluster it is for; then its levels: the key,
 * the number of entries, a word for each entry's place in the grid. A cell with content,
 * in the order of X4's list: the store's place here, the level's, the entry's (JOIN_CELLS_AT) and its number
 * of fields, its zone; then its fields: the region, the field's place there with the number of rocks and
 * whether it still waits for its resource areas, and the rocks, X4's record as it is but for the area: its
 * sector's place among the names, from 1, and its own there. Last the sectors' names. All or none. Not in the
 * portable digest. */
#define JOIN_TEXT_CELLS "c_rock_cells"
#define JOIN_CELLS_WORDS 1048576u /* our bound, as ROWS */
#define JOIN_CELLS_LEVELS 16u     /* our bounds: a store's levels, a level's entries, cells, sectors */
#define JOIN_CELLS_ENTRIES 65536u
#define JOIN_CELLS_MOST 65536u
#define JOIN_CELLS_SECTORS 64u
#define JOIN_CELLS_STORE(slot, flags, levels) \
    ((uint64_t)(slot) | (uint64_t)(flags) << 8u | (uint64_t)(levels) << 32u)
#define JOIN_CELLS_AT(store, level, entry, fields) \
    ((uint64_t)(store) | (uint64_t)(level) << 8u | (uint64_t)(entry) << 16u | (uint64_t)(fields) << 40u)
#define JOIN_CELLS_AT_STORE(at) ((uint32_t)(at) & 255u)
#define JOIN_CELLS_AT_LEVEL(at) ((uint32_t)(at) >> 8u & 255u)
#define JOIN_CELLS_AT_ENTRY(at) ((uint32_t)((uint64_t)(at) << 24u >> 40u))
#define JOIN_CELLS_AT_FIELDS(at) ((uint32_t)((uint64_t)(at) >> 40u))
#define JOIN_CELLS_WAITS (1ull << 63u)
#define JOIN_CELLS_ROCK 17u      /* words of a rock */
#define JOIN_CELLS_ROCK_TIME 12u /* double: when it was put there */
#define JOIN_CELLS_ROCK_AREA 14u

/* PCSV: every PlayerController's own motion solver, in SOLVER's record. */
/* OMGS: each steering ship's two omega-switched controllers, by (portable ID, which). */
#define JOIN_OMGS_FROM 0x10u
#define JOIN_OMGS_SIZE 0x2248u
#define JOIN_OMGS_BYTES (JOIN_OMGS_SIZE - JOIN_OMGS_FROM)
typedef struct {
    uint64_t portable;
    uint32_t which, pad;
    unsigned char data[JOIN_OMGS_BYTES];
} join_omgs_rec;
_Static_assert(
        sizeof(join_splm_rec) == 1264 && sizeof(join_splme_rec) == 192 && sizeof(join_gravn_rec) == 32 &&
                sizeof(join_gravp_rec) == 80 && sizeof(join_gravq_rec) == 48 &&
                sizeof(join_jobe_rec) == 128 && sizeof(join_evqt_rec) == 32 && sizeof(join_gravd_rec) == 24 &&
                sizeof(join_viewk_rec) == 24 && sizeof(join_viewkc_rec) == 24 &&
                sizeof(join_viewf_rec) == 24 && sizeof(join_viewp_rec) == 72 &&
                sizeof(join_shoot_rec) == 104 && sizeof(join_attk_rec) == 48 &&
                sizeof(join_livef_rec) == 16 && sizeof(join_spec_rec) == 40 && sizeof(join_navc_rec) == 104 &&
                sizeof(join_jobs_rec) == 24 && sizeof(join_gone_rec) == 8 && sizeof(join_body_rec) == 208 &&
                sizeof(join_bupd_rec) == 16 && sizeof(join_ldc_rec) == 128 && sizeof(join_navt_rec) == 128 &&
                sizeof(join_nmesh_rec) == 8 && sizeof(join_noct_rec) == 40 && sizeof(join_agtt_rec) == 48 &&
                sizeof(join_agcb_rec) == 1032 && sizeof(join_pbnk_rec) == 376 &&
                sizeof(join_pend_rec) == 16 && sizeof(join_gravb_rec) == 24 && sizeof(join_viewl_rec) == 16 &&
                sizeof(join_ikv_rec) == 40 && sizeof(join_rcnt_rec) == 16 && sizeof(join_ecos_rec) == 24 &&
                sizeof(join_shpw_rec) == 56 && sizeof(join_trdn_rec) == 16 && sizeof(join_npca_rec) == 64 &&
                sizeof(join_jobg_rec) == 16 && sizeof(join_code_rec) == 8 && sizeof(join_engr_rec) == 40 &&
                sizeof(join_shgr_rec) == 40 && sizeof(join_bnds_rec) == 216 &&
                sizeof(join_omgs_rec) == 8776 && sizeof(join_resv_rec) == 144 &&
                sizeof(join_conn_rec) == 32 && sizeof(join_warp_rec) == 88 && sizeof(join_ares_rec) == 224 &&
                sizeof(join_lstn_rec) == 40 && sizeof(join_undk_rec) == 224 && sizeof(join_srcs_rec) == 40 &&
                sizeof(join_fobj_rec) == 32 && sizeof(join_cuei_rec) == 16 && sizeof(join_anis_rec) == 136 &&
                sizeof(join_anil_rec) == 32 && sizeof(join_zref_rec) == 24 && sizeof(join_sref_rec) == 56 &&
                sizeof(join_pmod_rec) == 24 && sizeof(join_need_rec) == 24 && sizeof(join_acct_rec) == 16 &&
                sizeof(join_kids_rec) == 24 && sizeof(join_door_rec) == 16 && sizeof(join_dron_rec) == 24 &&
                sizeof(join_refp_rec) == 40 && sizeof(join_spwn_rec) == 40 && sizeof(join_dkey_rec) == 16 &&
                sizeof(join_defr_rec) == 72 && sizeof(join_bclk_rec) == 40 && sizeof(join_hwcf_rec) == 16 &&
                sizeof(join_turt_rec) == 16 && sizeof(join_bayf_rec) == 16 && sizeof(join_smov_rec) == 72,
        "join v12 record layout (native_gate_join.py)");

/* ---- The GATE record ---- */

typedef struct {
    uint64_t tick, game, real;
    uint32_t wire_version, clients, lookahead, tick_hz, slot, md_seq;
    uint64_t rid_next, created_generation;
    uint32_t created_live, identities, ctx_count, wake_count, vec_index, vec0, vec1, md_count, md_void,
            md_release, md_queued, unsupported;
    char digest[64];
    unsigned char portable[16];
    uint64_t save_us, capture_us;
    uint32_t ambiguous, flags; /* flags: the numbers' list right after T (x4sown_join_word); 0: not carried */
    unsigned char fixture[12]; /* the session's view of each snapshot fixture actor at T; all 0: none bound */
    unsigned char flight[12]; /* each fixture actor's flight sample init generation at T; 0 before */
    uint64_t cid; /* X4's construction ID counter at T; 0: not carried */
    uint64_t unpaused; /* the unpaused clock's bits at T; 0: not carried */
} join_gate_rec;
_Static_assert(sizeof(join_ctx_rec) == 24 && sizeof(join_wake_rec) == 40 && sizeof(join_vec_rec) == 40 &&
                       sizeof(join_md_rec) == 48 && sizeof(join_id_rec) == 24 &&
                       sizeof(join_gate_rec) == 256 && sizeof(join_health_rec) == 48 &&
                       sizeof(join_pose_rec) == 64,
               "join record layout (native_gate_join.py)");

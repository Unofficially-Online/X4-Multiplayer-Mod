/* Script RNG, part: constants, enums and the records of identities, frames, rows and caches. */

#define SCRIPT_RNG_DOMAIN 0x58344c5343525054ULL       /* "X4LSCRPT" */
#define SCRIPT_RNG_MD_SCRIPT 0x4d445f4355455331ULL    /* "MD_CUES1" */
/* The Linux gate (linux/gate_script_rng.h) defines these for its executable, and its own guarded read. */
#ifndef SCRIPT_RNG_OWN_PLATFORM
#define SCRIPT_RNG_AI_VT 0x2c6a270u    /* AI::AIScriptContext::vftable */
#define SCRIPT_RNG_STACK_VT 0x2c690b8u /* AI::AICallStackContext::vftable */
#define SCRIPT_RNG_CUE_VT 0x2c75170u   /* MD::Cue::vftable */
#define SCRIPT_RNG_AI_VALUE 0xa8       /* a context Value's payload is the context plus this */
#define SCRIPT_RNG_MD_VALUE 0xb0       /* a cue Value's payload is the cue plus this */
#define SCRIPT_RNG_CONTEXT_SCRIPT 0xd8 /* the context's script descriptor */
#endif
#define SCRIPT_RNG_DEPTH 256u
/* Per-tick (owner, stream, detail) ordinals. A scope that finds the table full runs on the natural word
 * (table_full=). */
#define SCRIPT_RNG_TABLE 262144u
#define SCRIPT_RNG_PROBES 128u
#define SCRIPT_RNG_NAMES 4096u
#define SCRIPT_RNG_RING 32768u /* boot phase 2 alone keys about 12,300 scopes */
#define SCRIPT_RNG_STEP_CAP 4096u
#define SCRIPT_RNG_AI_CACHE 16384u
#define SCRIPT_RNG_SAVED_CACHE 4096u
enum {
    SCRIPT_RNG_OBSERVE = 0,
    SCRIPT_RNG_KEY = 1
};
enum {
    SCRIPT_RNG_AI = 1,
    SCRIPT_RNG_MD = 2,
    SCRIPT_RNG_BOOT = 4
}; /* arm mask; BOOT also keys boot phase 2 */
/* Entry sources: the hooks of interrupt.h, npc/npc_rng.h, md/script_rng_hooks.h and md/script_rng_md.h.
 * Every MD source from SR_CUE on reads the cue's own event record at cue+0x18. */
enum {
    SR_EXEC = 1,
    SR_RANGE = 2,
    SR_EVENT = 3,
    SR_STACK = 4,
    SR_CUE = 5,
    SR_TIMED = 6,
    SR_WAIT = 7,
    SR_RAISE = 8,
    SR_SOURCES = 9
};
enum {
    SR_PASS = 0,
    SR_OUTER = 1,
    SR_CHILD = 2,
    SR_SAME = 3,
    SR_NESTED_UNKEYED = 4,
    SR_UNKEYED = 5
};
enum {
    SR_OK = 0,
    SR_UNREADABLE = 1,
    SR_UNMAPPED = 2,
    SR_UNNAMED = 3,
    SR_FOREIGN = 4,
    SR_MASKED = 5,
    SR_REASONS = 6
};
/* Options (gate.script_rng's 4th argument): 1 rows of natural scopes, 2 unportable owners keyed by rank,
 * 4 trace rows. Options 1 and 4 change rows only. */
enum {
    SCRIPT_RNG_OPT_NATURAL = 1,
    SCRIPT_RNG_OPT_UNMAPPED = 2,
    SCRIPT_RNG_OPT_TRACE = 4,
    SCRIPT_RNG_OPTIONS = 7
};
/* "\x7fUNMAPPD": above every saved ID, bit 63 clear (created IDs set it) */
#define SCRIPT_RNG_UNMAPPED_OWNER 0x7f554e4d41505044ULL
#define SCRIPT_RNG_UNKEYED_DOMAIN 0x58344c53554e4b59ULL /* "X4LSUNKY": census join keys of unkeyed rows */
typedef struct {
    uint64_t owner, script, program, detail, stream;
    uintptr_t local;
    unsigned kind, instance, created;
    char name[64]; /* created: owner is a created ID */
} script_rng_identity;
typedef struct script_rng_frame {
    struct script_rng_frame *parent, *owner;
    uint64_t tick, key, parent_key, saved, seed, ordinal;
    script_rng_identity id;
    unsigned source, state, depth, seeded, why;
    uintptr_t exec;
    uint64_t pc_begin, pc_end, range_begin, range_end; /* option 4 */
    unsigned mpp_slot; /* players/missions/mission_owners.h: the slot whose scope this frame entered */
} script_rng_frame;
/* The path of the script or cue whose frame this is, "" none. An action runs in a frame of its own inside its
 * cue's (SR_SAME); that one gets no copy of the name, so it is read where it stands: in the cue's frame. */
static inline const char *script_rng_frame_name(const script_rng_frame *f) {
    if (!f) {
        return "";
    }
    return f->state == SR_SAME && f->owner && !f->id.name[0] ? f->owner->id.name : f->id.name;
}
/* Personal missions (players/missions/mission_owners.h): a frame of a slot's cue tree, or of a script X4 runs
 * on a slot's player or its ship computer, runs in that slot's scope. Windows only. */
#ifndef SCRIPT_RNG_OWN_PLATFORM
static unsigned mpp_frame_enter(void *cue);
static unsigned mpp_ai_frame_enter(uintptr_t context);
static void mpp_frame_leave(unsigned slot);
#define SCRIPT_RNG_MPP_ENTER(object) mpp_frame_enter(object)
#define SCRIPT_RNG_MPP_AI_ENTER(context) mpp_ai_frame_enter(context)
#define SCRIPT_RNG_MPP_LEAVE(slot) mpp_frame_leave(slot)
#else
#define SCRIPT_RNG_MPP_ENTER(object) 0u
#define SCRIPT_RNG_MPP_AI_ENTER(context) 0u
#define SCRIPT_RNG_MPP_LEAVE(slot) ((void)(slot))
#endif
typedef struct {
    uint64_t owner, stream;
    uint32_t count, epoch;
} script_rng_slot;
typedef struct {
    uintptr_t definition, module;
    uint64_t hash;
    char name[64];
} script_rng_name;
typedef struct {
    uint64_t tick, owner, stream, detail, ordinal, key, parent, seed, exit, caller;
    uint32_t draws, depth;
    uint8_t source, state, kind, instance, seeded, why;
    char name[64];
    uint64_t pc_begin, pc_end, range_begin, range_end; /* option 4 */
} script_rng_row_t;
typedef struct {
    uint64_t tick, draws, keyset, drawset, self, exec_keyset;
    uint32_t phase, open, entries, outer, child, unkeyed, unknown, exec_outer;
    uint32_t src[SR_SOURCES];
} script_rng_tally;
/* Performance caches, UI thread only, never a key input: an AI context's resolved identity, valid while the
 * context's vtable, entity, runtime ID, script and the script's name header are unchanged; and runtime ->
 * saved ID. gen 0 marks a saved ID, which never changes; a created ID or a miss expires with the created
 * table's generation. */
typedef struct {
    uintptr_t context, entity, script;
    uint64_t runtime, owner, hash, gen;
    unsigned char header[32];
    char name[64];
} script_rng_ai_entry;
typedef struct {
    uint64_t runtime, saved, gen;
} script_rng_saved_entry;

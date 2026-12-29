/* Mission owners, part: the ownership table and the scripts owned by name. */

/* ---- The ownership table ---- */

/* The table: written by replayed calls and the frame rule, on the frame thread. */
static mpp_owner_rec mpp_owners[MPP_OWNERS];
static unsigned mpp_count;
/* Counters of the status row: interlocked. */
static struct {
    volatile LONG64 claims, claim_gone, full, frames, entered, inside, conflicts, refused, leave_failed;
    volatile LONG64 generations, generated, pruned, created, gen1_frames, gen1_claims;
    volatile LONG64 story_asked, story_claimed, story_passed;
    volatile LONG64 most;
} mpp_counts;
#define mpp_claims mpp_counts.claims
#define mpp_claim_gone mpp_counts.claim_gone
#define mpp_full mpp_counts.full
#define mpp_frames mpp_counts.frames
#define mpp_entered mpp_counts.entered
#define mpp_inside mpp_counts.inside
#define mpp_conflicts mpp_counts.conflicts
#define mpp_refused mpp_counts.refused
#define mpp_leave_failed mpp_counts.leave_failed
#define mpp_generations mpp_counts.generations
#define mpp_generated mpp_counts.generated
#define mpp_pruned mpp_counts.pruned
#define mpp_created mpp_counts.created
#define mpp_gen1_frames mpp_counts.gen1_frames
#define mpp_gen1_claims mpp_counts.gen1_claims
#define mpp_story_asked mpp_counts.story_asked
#define mpp_story_claimed mpp_counts.story_claimed
#define mpp_story_passed mpp_counts.story_passed
#define mpp_most mpp_counts.most /* the most claims at once */
static struct {
    volatile LONG64 calls, refused, paused, resumed, failed;
    int lent;
} mpp_presentation;
#define mpp_calls mpp_presentation.calls
#define mpp_call_refused mpp_presentation.refused
#define mpp_pres_paused mpp_presentation.paused
#define mpp_pres_resumed mpp_presentation.resumed
#define mpp_pres_resume_failed mpp_presentation.failed
#define mpp_call_lent mpp_presentation.lent
/* The frames on the MD stack now: the frame thread. */
static unsigned mpp_depth; /* frames of the open scope's slot's own cues on the MD stack now */
static unsigned mpp_depth1; /* frames of cues slot 1 owns on the MD stack now, outside every scope */
static unsigned
        mpp_generating; /* the slot whose generic offers are being generated now (inside its scope), else 0 */
static unsigned
        mpp_gen1_depth; /* frames of the generic missions manager's own generation on the MD stack (MPP_FRAME_GEN1) */
static unsigned mpp_story_slot; /* the slot whose start story is being begun now (inside its scope), else 0 */
static uint64_t mpp_story_key; /* ...and the path key of the static cue that begins it */
static int mpp_story_missed; /* the last ask claimed nothing (yet) */
_Static_assert(PILOT_SLOTS <= MPP_SLOT_MASK, "a claim's slot fits its low bits");

/* The slot that claimed this cue ID, 0 none. */
static unsigned mpp_owner_of(uint64_t cue_id) {
    for (unsigned i = 0; i < mpp_count; i++) {
        if (mpp_owners[i].cue == cue_id) {
            return mpp_owners[i].slot & MPP_SLOT_MASK;
        }
    }
    return 0;
}
static unsigned mpp_first_count;
static int mpp_script_is_first(const unsigned char *cue);
/* The slot owning this MD cue (the cue or its nearest owned ancestor); 0 none, not a cue or unreadable.
 * A cue of a named script is its name's slot. Guarded copies: no system call per parent. */
static unsigned mpp_slot_of(const unsigned char *cue) {
    uintptr_t vt = 0, at = (uintptr_t)cue;
    if (!cue || !sample_read(cue, &vt, 8) || vt != (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT))) {
        return 0;
    }
    for (unsigned up = 0; at && up < MPP_DEPTH; up++) {
        uint64_t id = 0;
        uintptr_t parent = 0;
        if (!sample_read((void *)(at + MPP_CUE_ID), &id, 8)) {
            return 0;
        }
        const unsigned k = id ? mpp_owner_of(id) : 0;
        if (k) {
            return k;
        }
        if (!sample_read((void *)(at + MPP_CUE_PARENT), &parent, 8)) {
            return 0;
        }
        at = parent;
    }
    return mpp_first_count ? (unsigned)mpp_script_is_first(cue) : 0u;
}

/* ---- Scripts owned by name (gate.mpp_first) ---- */

/* A stock script named before the first tick is one slot's as a claimed cue is: a plot the other slots
 * run as copies (player 1's), or a continued game's plot copies given back to their slot. A script found
 * to be named, or not, is remembered by its address: scripts live as long as the game. */
/* The names (probe, at arming) and the script cache (frame thread). */
static uint64_t mpp_first[MPP_FIRST];
static unsigned char mpp_first_slot[MPP_FIRST], mpp_first_script_slot[MPP_FIRST];
static unsigned char mpp_first_tree[MPP_FIRST],
        mpp_first_script_tree[MPP_FIRST]; /* the script's frames open a place tree */
static uintptr_t mpp_first_scripts[MPP_FIRST], mpp_first_not[MPP_FIRST_SEEN];
static unsigned mpp_first_trees; /* names given with the tree flag */
static volatile LONG64 mpp_first_kept;
/* Names a script for slot k. With tree, every frame of the script is the root of a place tree of slot k:
 * a static cue nobody owns that one of its frames makes fire is slot k's until it waits again. */
static int mpp_first_add_slot_tree(const char *script, unsigned k, int tree) {
    const size_t n = script ? strlen(script) : 0;
    if (!n || n >= CUE_PATH_NAME_MAX || k < 1 || k > PILOT_SLOTS) {
        return 0;
    }
    const uint64_t key = cue_fnv(CUE_FNV_BASIS, script, n);
    for (unsigned i = 0; i < mpp_first_count; i++) {
        if (mpp_first[i] == key) {
            return mpp_first_slot[i] == k && mpp_first_tree[i] == (tree != 0); /* one slot per script */
        }
    }
    if (mpp_first_count == MPP_FIRST) {
        return 0;
    }
    memset(mpp_first_not, 0, sizeof(mpp_first_not)); /* a script seen before it was named is asked again */
    mpp_first_slot[mpp_first_count] = (unsigned char)k;
    mpp_first_tree[mpp_first_count] = tree != 0;
    mpp_first[mpp_first_count++] = key;
    if (tree) {
        ++mpp_first_trees;
    }
    return 1;
}
/* The slot whose script this cue (an instance or a static cue) is of, by a name given to mpp_first_add_slot; 0 none.
 * *tree (when given): 1 when that name came with the tree flag. */
static int mpp_script_first(const unsigned char *cue, int *tree) {
    uintptr_t def = 0, script = 0;
    char name[CUE_PATH_NAME_MAX];
    uint64_t size = 0;
    if (tree) {
        *tree = 0;
    }
    if (!mpp_first_count || !cue) {
        return 0;
    }
    if (!sample_read(cue + CUE_PATH_DEF, &def, 8) || !def) {
        def = (uintptr_t)cue;
    }
    if (!sample_read((const void *)(def + CUE_PATH_SCRIPT), &script, 8) || !script) {
        return 0;
    }
    for (unsigned i = 0; i < MPP_FIRST; i++) {
        if (mpp_first_scripts[i] == script) {
            InterlockedIncrement64(&mpp_first_kept);
            if (tree) {
                *tree = mpp_first_script_tree[i];
            }
            return mpp_first_script_slot[i];
        }
    }
    const unsigned seen = (unsigned)((script >> 4) % MPP_FIRST_SEEN);
    if (mpp_first_not[seen] == script) {
        return 0;
    }
    const int n = cue_string_with(read_local, script + CUE_PATH_SCRIPT_NAME, name, sizeof(name), &size);
    if (n <= 0) {
        return 0;
    }
    const uint64_t key = cue_fnv(CUE_FNV_BASIS, name, (size_t)n);
    for (unsigned i = 0; i < mpp_first_count; i++) {
        if (mpp_first[i] == key) {
            for (unsigned j = 0; j < MPP_FIRST; j++) {
                if (!mpp_first_scripts[j]) {
                    mpp_first_scripts[j] = script;
                    mpp_first_script_slot[j] = mpp_first_slot[i];
                    mpp_first_script_tree[j] = mpp_first_tree[i];
                    break;
                }
            }
            InterlockedIncrement64(&mpp_first_kept);
            if (tree) {
                *tree = mpp_first_tree[i];
            }
            return mpp_first_slot[i];
        }
    }
    mpp_first_not[seen] = script;
    return 0;
}
/* 1.. the slot of a named script's cue, 0 none. */
static int mpp_script_is_first(const unsigned char *cue) {
    return mpp_script_first(cue, NULL);
}

/* Mission owners, part: place events and place trees. */

/* ---- A place event's first player (players/slots/pilot_death.h pvehk_place) ---- */

/* What slot k's forwarded place event starts in a script nobody owns is slot k's: the cue's frame, the root
 * instances made in it, and a static cue it made fire (claimed "once", until it waits again). Scripts of
 * one player space or per-client state are not handed a place event. */
/* The forward's call now: the frame thread. */
static unsigned
        mpp_place_slot; /* the slot whose place event the forward hands to mpp_place_cue now, else 0 */
static const unsigned char *mpp_place_cue;
static volatile LONG64 mpp_place_frames, mpp_place_claims, mpp_place_released, mpp_place_denials;
/* A cue's state, all ones when unreadable. */
static uint32_t mpp_cue_state(const unsigned char *cue) {
    uint32_t s = 0;
    return cue && sample_read(cue + MPP_CUE_STATE, &s, 4) ? s : 0xffffffffu;
}
static int mpp_is_cue(const unsigned char *cue) {
    uintptr_t vt = 0;
    return cue && sample_read(cue, &vt, 8) && vt == (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT));
}
/* An MD cue that is a static cue (its definition is itself): its runtime ID, else 0. */
static uint64_t mpp_static_id(const unsigned char *cue) {
    uintptr_t vt = 0, def = 0;
    uint64_t id = 0;
    if (!cue || !sample_read(cue, &vt, 8) || vt != (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT)) ||
        !sample_read(cue + CUE_PATH_DEF, &def, 8) || def != (uintptr_t)cue ||
        !sample_read(cue + MPP_CUE_ID, &id, 8)) {
        return 0;
    }
    return id;
}
/* The forward's call of one cue begins (k, cue) and ends (0, NULL). */
static void mpp_place_call(unsigned k, const unsigned char *cue) {
    mpp_place_slot = cue && k >= 2 && k <= PILOT_SLOTS ? k : 0;
    mpp_place_cue = mpp_place_slot ? cue : NULL;
}
/* After the call: a static cue nobody owned that the event made fire is slot k's until it waits again. */
static void mpp_place_fired(unsigned k, const unsigned char *cue, uint32_t before) {
    if (!mpp_armed || k < 2 || k > PILOT_SLOTS || before != MPP_STATE_WAITING) {
        return;
    }
    const uint32_t after = mpp_cue_state(cue);
    if (after != MPP_STATE_ACTIVE && after != MPP_STATE_COMPLETE) {
        return;
    }
    const uint64_t id = mpp_static_id(cue);
    if (!id || mpp_slot_of(cue)) {
        return;
    }
    if (mpp_claim_id(k | MPP_SLOT_ONCE, id)) {
        InterlockedIncrement64(&mpp_place_claims);
    }
}
/* The live stream's manager is reset now: X4 disables it and lets it listen again in this one frame, on whoever is
 * its player then. In slot k's scope that was slot k's player, and player 1's next stream was heard by nobody. */
static int mpp_camera_resets(const unsigned char *cue) {
    uint32_t wanted = MPP_STATE_WAITING;
    return cue && sample_read(cue + MPP_CUE_WANTED, &wanted, 4) && wanted == MPP_STATE_DISABLED &&
           mpp_notice_script(cue) == MPP_NOTICE_CAMERA;
}
/* A frame of a static cue claimed so, while it waits again: the claim goes (the same frame on every client). */
static void mpp_once_check(const unsigned char *cue) {
    if (!mpp_once_count || (mpp_cue_state(cue) != MPP_STATE_WAITING && !mpp_camera_resets(cue))) {
        return;
    }
    const uint64_t id = mpp_static_id(cue);
    if (!id) {
        return;
    }
    for (unsigned i = 0; i < mpp_count; i++) {
        if (mpp_owners[i].cue == id) {
            if (!(mpp_owners[i].slot & MPP_SLOT_ONCE)) {
                return;
            }
            memmove(mpp_owners + i, mpp_owners + i + 1, (size_t)(mpp_count - i - 1) * sizeof(*mpp_owners));
            --mpp_count;
            if (mpp_once_count) {
                --mpp_once_count;
            }
            InterlockedIncrement64(&mpp_place_released);
            return;
        }
    }
}
static const char *const mpp_place_denied_script[MPP_PLACE_DENIED_SCRIPTS] = {
        "GenericMissions", "Guidance", "NPC_Instantiation", "Signal_Leaks"};
static const char *const mpp_place_denied_cue =
        "RemoveDueToDistance"; /* md.GenericMissions.OfferOnObject's, copied into each mission's script */
static uintptr_t mpp_place_scripts_denied[MPP_PLACE_DENIED_SCRIPTS], mpp_place_scripts_allowed[64];
/* 1: a cue of the scripts above, or the cue named above (not counted: the chains of the other events ask too,
 * players/slots/pilot_death.h pvehk_forward_from). */
static int mpp_script_denied(const unsigned char *cue) {
    uintptr_t def = 0, script = 0;
    char name[CUE_PATH_NAME_MAX];
    uint64_t size = 0;
    int n;
    if (!cue) {
        return 0;
    }
    if (!sample_read(cue + CUE_PATH_DEF, &def, 8) || !def) {
        def = (uintptr_t)cue;
    }
    if (sample_read((const void *)(def + CUE_PATH_SCRIPT), &script, 8) && script) {
        for (unsigned i = 0; i < MPP_PLACE_DENIED_SCRIPTS; i++) {
            if (mpp_place_scripts_denied[i] == script) {
                return 1;
            }
        }
        const unsigned seen = (unsigned)((script >> 4) % 64u);
        if (mpp_place_scripts_allowed[seen] != script &&
            (n = cue_string_with(read_local, script + CUE_PATH_SCRIPT_NAME, name, sizeof(name), &size)) > 0) {
            for (unsigned i = 0; i < MPP_PLACE_DENIED_SCRIPTS; i++) {
                if ((size_t)n == strlen(mpp_place_denied_script[i]) &&
                    !memcmp(name, mpp_place_denied_script[i], (size_t)n)) {
                    mpp_place_scripts_denied[i] = script;
                    return 1;
                }
            }
            mpp_place_scripts_allowed[seen] = script;
        }
    }
    n = cue_string_with(read_local, def + CUE_PATH_NAME, name, sizeof(name), &size);
    return n > 0 && (size_t)n == strlen(mpp_place_denied_cue) &&
           !memcmp(name, mpp_place_denied_cue, (size_t)n);
}
/* This cue's own name is this one. */
static int mpp_cue_named(const unsigned char *cue, const char *wanted) {
    uintptr_t def = 0;
    char name[CUE_PATH_NAME_MAX];
    uint64_t size = 0;
    if (!sample_read(cue + CUE_PATH_DEF, &def, 8) || !def) {
        def = (uintptr_t)cue;
    }
    const int n = cue_string_with(read_local, def + CUE_PATH_NAME, name, sizeof(name), &size);
    return n > 0 && (size_t)n == strlen(wanted) && !memcmp(name, wanted, (size_t)n);
}
/* The steps of ours that stand for their whole story. The second also takes a story somebody holds. */
static int mpp_story_pass(const unsigned char *cue) {
    return mpp_cue_named(cue, MPP_STORY_PASS);
}
static int mpp_story_step(const unsigned char *cue) {
    return mpp_cue_named(cue, MPP_STORY_STEP) || mpp_story_pass(cue);
}
/* 1: the forward does not hand a place event to this cue (its script or its own name above); counted. */
static int mpp_place_denied(const unsigned char *cue) {
    if (!mpp_script_denied(cue)) {
        return 0;
    }
    InterlockedIncrement64(&mpp_place_denials);
    return 1;
}

/* ---- Place trees: what a place event starts, and the scripts shown to a slot ---- */

/* A frame that X4's delivery of player 1's place event runs in an unowned cue is slot 1's, the root of a
 * place tree; a forwarded place frame of slot k is the root of slot k's. Inside a tree, a static cue nobody
 * owns that fires is claimed "once" for the tree's slot. Only frames during a place delivery are touched. */
/* The open tree and its watched cues: the frame thread. */
static unsigned mpp_tree_slot,
        mpp_tree_roots; /* the open place tree's slot and its root frames on the stack */
static struct {
    const unsigned char *cue;
    uint64_t id;
    unsigned slot, shown;
} mpp_tree_watch[MPP_TREE_WATCH];
static unsigned mpp_tree_top;
static mpp_shown_rec mpp_shown[MPP_SHOWN];
static unsigned mpp_shown_count, mpp_tree_first; /* the records; the open tree is an approach tree */
static unsigned mpp_shown_slot,
        mpp_shown_depth; /* the slot the nobody's frames on the stack show for, and how many */
static volatile LONG64 mpp_shown_frames;
/* The script object of a cue (an instance or a static cue), 0 when unreadable. */
static uintptr_t mpp_cue_script(const unsigned char *cue) {
    uintptr_t def = 0, script = 0;
    if (!cue) {
        return 0;
    }
    if (!sample_read(cue + CUE_PATH_DEF, &def, 8) || !def) {
        def = (uintptr_t)cue;
    }
    return sample_read((const void *)(def + CUE_PATH_SCRIPT), &script, 8) ? script : 0;
}
/* Marks this cue's script as shown to slot while the claim of id stands; a full list drops the oldest. */
static void mpp_shown_add(const unsigned char *cue, uint64_t id, unsigned slot) {
    const uintptr_t script = mpp_cue_script(cue);
    unsigned i = 0;
    if (!script || slot < 1 || slot > PILOT_SLOTS) {
        return;
    }
    while (i < mpp_shown_count && mpp_shown[i].script != script) {
        ++i;
    }
    if (i == mpp_shown_count) {
        if (mpp_shown_count == MPP_SHOWN) {
            memmove(mpp_shown, mpp_shown + 1, (MPP_SHOWN - 1) * sizeof(*mpp_shown));
            i = MPP_SHOWN - 1;
        } else {
            ++mpp_shown_count;
        }
    }
    mpp_shown[i].script = script;
    mpp_shown[i].id = id;
    mpp_shown[i].slot = slot;
}
/* The slot a frame of this cue's script shows for, 0 none; a record whose claim went goes with it. */
static unsigned mpp_shown_of(const unsigned char *cue) {
    const uintptr_t script = mpp_shown_count ? mpp_cue_script(cue) : 0;
    if (!script) {
        return 0;
    }
    for (unsigned i = 0; i < mpp_shown_count; i++) {
        if (mpp_shown[i].script == script) {
            if (mpp_owner_of(mpp_shown[i].id) == mpp_shown[i].slot) {
                return mpp_shown[i].slot;
            }
            memmove(mpp_shown + i, mpp_shown + i + 1, (size_t)(mpp_shown_count - i - 1) * sizeof(*mpp_shown));
            --mpp_shown_count;
            return 0;
        }
    }
    return 0;
}
/* The slot a nobody's frame of the live stream's script shows for, 0 none: whoever started the stream. Its
 * next shots, fades and banners come by timers and by what the camera watches, not by the streamer. */
static unsigned mpp_camera_shown(const unsigned char *cue) {
    const uintptr_t script = mpp_camera_by ? mpp_notice_scripts[MPP_NOTICE_CAMERA - 1u] : 0;
    if (!script || mpp_cue_script(cue) != script) {
        return 0;
    }
    InterlockedIncrement64(&mpp_camera_frames);
    return mpp_camera_by;
}
static volatile LONG64 mpp_place1_frames, mpp_tree_watched, mpp_tree_claims, mpp_tree_full,
        mpp_first_tree_frames;
/* A frame of the open tree begins: a static cue nobody owns that waits is watched, and in a slot's
 * approach tree the step that passes a held story on; 1 watched. With no tree open only a story's step
 * (MPP_STORY_STEP) inside slot scope's own scope is, for that slot: a talk runs in the talker's scope and
 * opens no tree. Never the step that passes a story on there: it gives a story away, held or not, and only
 * a relay of ours may ask for that. */
static int mpp_tree_enter_watch(const unsigned char *cue, unsigned scope) {
    if ((!mpp_tree_slot && !scope) || mpp_cue_state(cue) != MPP_STATE_WAITING) {
        return 0;
    }
    if (!mpp_tree_slot && !mpp_cue_named(cue, MPP_STORY_STEP)) {
        return 0;
    }
    const uint64_t id = mpp_static_id(cue);
    if (!id || (mpp_slot_of(cue) && !(mpp_tree_first && mpp_story_pass(cue)))) {
        return 0;
    }
    if (mpp_tree_top >= MPP_TREE_WATCH) {
        InterlockedIncrement64(&mpp_tree_full);
        return 0;
    }
    mpp_tree_watch[mpp_tree_top].cue = cue;
    mpp_tree_watch[mpp_tree_top].id = id;
    mpp_tree_watch[mpp_tree_top].slot = mpp_tree_slot ? mpp_tree_slot : scope;
    mpp_tree_watch[mpp_tree_top].shown = mpp_tree_first;
    ++mpp_tree_top;
    InterlockedIncrement64(&mpp_tree_watched);
    return 1;
}
/* ...and ends: fired and still nobody's, it is the tree's slot's until it waits again; a story's step gives that
 * slot the whole story. */
static void mpp_tree_leave_watch(void) {
    if (!mpp_tree_top) {
        return;
    }
    --mpp_tree_top;
    const unsigned char *const cue = mpp_tree_watch[mpp_tree_top].cue;
    const uint32_t after = mpp_cue_state(cue);
    if ((after != MPP_STATE_ACTIVE && after != MPP_STATE_COMPLETE) ||
        mpp_static_id(cue) != mpp_tree_watch[mpp_tree_top].id) {
        return;
    }
    const unsigned held = mpp_slot_of(cue);
    if (held && !(mpp_tree_watch[mpp_tree_top].shown && mpp_story_pass(cue))) {
        return;
    }
    if (mpp_story_step(cue)) {
        if (mpp_claim_story(mpp_tree_watch[mpp_tree_top].slot, cue)) {
            InterlockedIncrement64(held ? &mpp_story_passed : &mpp_story_claimed);
        }
        return;
    }
    if (!mpp_claim_id(mpp_tree_watch[mpp_tree_top].slot | MPP_SLOT_ONCE, mpp_tree_watch[mpp_tree_top].id)) {
        return;
    }
    InterlockedIncrement64(&mpp_tree_claims);
    if (mpp_tree_watch[mpp_tree_top].shown) {
        mpp_shown_add(cue, mpp_tree_watch[mpp_tree_top].id, mpp_tree_watch[mpp_tree_top].slot);
    }
}

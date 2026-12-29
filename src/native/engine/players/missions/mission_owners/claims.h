/* Mission owners, part: claims of a cue for a slot. */

/* ---- Claims ---- */

static unsigned mpp_once_count; /* claims with MPP_SLOT_ONCE in the table */
static void mpp_once_recount(void) {
    mpp_once_count = 0;
    for (unsigned i = 0; i < mpp_count; i++) {
        if (mpp_owners[i].slot & MPP_SLOT_ONCE) {
            ++mpp_once_count;
        }
    }
}
/* A full table: the claims of cues that are gone leave it, the others keep their order (the same on
 * every PC: the cues are the simulation's). Only with the engine's map at hand. Returns how many left. */
static unsigned mpp_prune(void) {
    unsigned kept = 0;
    if (!uirep_fn.find) {
        return 0;
    }
    for (unsigned i = 0; i < mpp_count; i++) {
        if (uimis_cue(mpp_owners[i].cue)) {
            mpp_owners[kept++] = mpp_owners[i];
        }
    }
    const unsigned gone = mpp_count - kept;
    mpp_count = kept;
    mpp_once_recount();
    InterlockedExchangeAdd64(&mpp_pruned, (LONG64)gone);
    return gone;
}
/* Slot k owns this cue from now on (a later claim by another slot takes it over). 1 claimed, 0 the table is full. k may
 * carry MPP_SLOT_ONCE (mpp_place_fired). */
static int mpp_claim_id(unsigned k, uint64_t cue_id) {
    for (unsigned i = 0; i < mpp_count; i++) {
        if (mpp_owners[i].cue == cue_id) {
            if (mpp_owners[i].slot & MPP_SLOT_ONCE) {
                --mpp_once_count;
            }
            if (k & MPP_SLOT_ONCE) {
                ++mpp_once_count;
            }
            mpp_owners[i].slot = k;
            InterlockedIncrement64(&mpp_claims);
            return 1;
        }
    }
    /* A search walks every row, so what a big page left behind goes again. By the count alone: a friend who
     * joined has the same rows and does it at the same claim. */
    if (mpp_count >= MPP_OWNERS_SWEEP && mpp_count % 64u == 0) {
        mpp_prune();
    }
    if (mpp_count >= MPP_OWNERS) {
        InterlockedIncrement64(&mpp_full);
        return 0;
    }
    mpp_owners[mpp_count].cue = cue_id;
    mpp_owners[mpp_count].slot = k;
    ++mpp_count;
    if ((LONG64)mpp_count > mpp_most) {
        mpp_most = (LONG64)mpp_count;
    }
    InterlockedIncrement64(&mpp_claims);
    if (k & MPP_SLOT_ONCE) {
        ++mpp_once_count;
    }
    return 1;
}
/* Room for a part a script makes in a frame of its owner. A mod's page makes many hundreds at once (player
 * 2's settings page: over 512, 27 Dec): they never take the table's last places, so a mission taken in that
 * moment still finds one. */
static int mpp_room_for_made(void) {
    const unsigned most = MPP_OWNERS - MPP_OWNERS_KEPT;
    if (mpp_generating || mpp_count < most || (mpp_prune() && mpp_count < most)) {
        return 1;
    }
    InterlockedIncrement64(&mpp_full);
    return 0;
}
/* A replayed accept: slot k claims the offer cue with this runtime ID (k may carry MPP_SLOT_ONCE). 1
 * claimed; 0 when the cue is gone here (the same on every PC when the worlds agree) or the table is full. */
static int mpp_claim(unsigned k, uint64_t cue_id) {
    const unsigned plain = k & ~MPP_SLOT_ONCE;
    if (!mpp_armed || plain < 1 || plain > PILOT_SLOTS) {
        return 0;
    }
    if (!uimis_cue(cue_id)) {
        InterlockedIncrement64(&mpp_claim_gone);
        return 0;
    }
    return mpp_claim_id(k, cue_id);
}
static unsigned char *(*mpp_claim_cue)(uint64_t) = NULL; /* tests */
static unsigned char *mpp_cue_of(uint64_t cue_id) {
    return mpp_claim_cue ? mpp_claim_cue(cue_id) : (unsigned char *)uimis_cue(cue_id);
}
/* The cue this one lies under, NULL for a script's own first cues. */
static unsigned char *mpp_parent_of(const unsigned char *cue) {
    unsigned char *parent = NULL;
    uintptr_t vt = 0;
    if (!sample_read(cue + MPP_CUE_PARENT, &parent, 8) || !parent || !sample_read(parent, &vt, 8) ||
        vt != (uintptr_t)(X4P(SCRIPT_RNG_CUE_VT))) {
        return NULL;
    }
    return parent;
}
/* The first cue of the script above this one, itself when it is one. */
static const unsigned char *mpp_story_root(const unsigned char *cue) {
    for (unsigned i = 0; i < MPP_DEPTH; i++) {
        const unsigned char *const parent = mpp_parent_of(cue);
        if (!parent) {
            return cue;
        }
        cue = parent;
    }
    return NULL;
}
/* A stock story is slot k's from now on, whole, as if it had accepted its offer: the first cue above this
 * step is claimed for good. The claims "once" of single steps below it go, and so do those of the slot
 * that held the story (MPP_STORY_PASS): the nearest owner would win. Another slot's own claim below it
 * stays. */
static int mpp_claim_story(unsigned k, const unsigned char *step) {
    const unsigned held = mpp_slot_of(step);
    const unsigned char *const root = mpp_story_root(step);
    uint64_t id = 0;
    if (!root || !sample_read(root + MPP_CUE_ID, &id, 8) || !id || !mpp_claim_id(k, id)) {
        return 0;
    }
    unsigned kept = 0;
    for (unsigned i = 0; i < mpp_count; i++) {
        const unsigned whose = mpp_owners[i].slot;
        const int goes = mpp_owners[i].cue != id &&
                         ((whose & MPP_SLOT_ONCE) || (held && (whose & MPP_SLOT_MASK) == held));
        const unsigned char *const below = goes ? mpp_cue_of(mpp_owners[i].cue) : NULL;
        if (!below || mpp_story_root(below) != root) {
            mpp_owners[kept++] = mpp_owners[i];
        }
    }
    mpp_count = kept;
    mpp_once_recount();
    return 1;
}
/* The claim of the cue `up` parents above this one: a continued game's claim of a generated mission's root,
 * which Lua cannot name. Claimed at the mission alone, the rest of its tree would run as player 1's. */
static int mpp_claim_up(unsigned k, uint64_t cue_id, unsigned up) {
    if (!mpp_armed || k < 1 || k > PILOT_SLOTS || up >= MPP_DEPTH) {
        return 0;
    }
    unsigned char *cue = mpp_cue_of(cue_id);
    for (unsigned i = 0; cue && i < up; i++) {
        cue = mpp_parent_of(cue);
    }
    uint64_t id = 0;
    if (!cue || !sample_read(cue + MPP_CUE_ID, &id, 8) || !id) {
        InterlockedIncrement64(&mpp_claim_gone);
        return 0;
    }
    return mpp_claim_id(k, id);
}

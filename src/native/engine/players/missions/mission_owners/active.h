/* Mission owners, part: replayed calls and the active mission per slot. */

/* ---- Replayed calls of a slot ---- */

/* A replayed call of slot k: 1 inside slot k's scope now (mpp_call_leave after the call), 0 refused. */
static int mpp_call_enter(unsigned k) {
    if (!mpp_armed || k < 2 || k > PILOT_SLOTS || !pslots[k].player || pstk_scope_slot ||
        !vpl_reentry_clear(pnat_base)) {
        InterlockedIncrement64(&mpp_call_refused);
        return 0;
    }
    const int lent = mpp_pres_lend();
    if (!pslot_scope_begin(k, &pslots[k], "mission_call")) {
        if (lent) {
            mpp_pres_back();
        }
        InterlockedIncrement64(&mpp_call_refused);
        return 0;
    }
    mpp_call_lent = lent;
    mpp_faction_enter(k);
    InterlockedIncrement64(&mpp_calls);
    return 1;
}
/* The call is over: its scope and faction close, and every per-call state is reset. */
static int mpp_call_leave(unsigned k) {
    mpp_generating = 0;
    mpp_depth = 0;
    mpp_story_slot = 0;
    mpp_story_key = 0;
    mpp_story_missed = 0;
    mpp_faction_leave(k); /* the call's own; a frame's inside it closed with that frame */
    const int left = pstk_scope_slot == k && pslot_leave(k);
    if (mpp_call_lent) {
        mpp_call_lent = 0;
        mpp_pres_back();
    }
    if (!left) {
        InterlockedIncrement64(&mpp_leave_failed);
        return 0;
    }
    return 1;
}

/* ---- The active mission per slot ---- */

/* The manager's active mission is per slot: slot k's scopes run on slot k's, and client k's presentation
 * scope shows it. A course a client plotted is its presentation only; the simulation keeps its own. */
/* The slots' active missions and the open exchange: the frame thread. */
static uint64_t mpp_active[PILOT_SLOTS +
                           1]; /* slot k's active mission ID while the manager holds another slot's (2..N) */
static uint64_t mpp_active_saved; /* the canonical ID while a scope is open */
static unsigned mpp_active_open; /* the slot whose active mission the manager holds now, 0 = canonical */
static volatile LONG64 mpp_active_swaps, mpp_active_gone, mpp_active_shown, mpp_active_shown_changed,
        mpp_active_guidance, mpp_active_guidance_refused;
static uint64_t
        mpp_active_shown_id; /* what this client's last presentation scope showed as its active mission */
static uint64_t mpp_course[PILOT_SLOTS +
                           1]; /* client k's own course as slot k's active mission: its presentation only */
static uint64_t
        mpp_course_base[PILOT_SLOTS + 1]; /* slot k's simulation active mission when that course was kept */
static uint64_t mpp_active_presented; /* what the open presentation scope put in the manager */
static int mpp_active_pres; /* the open scope is client k's presentation (pres_enter) */
static LONG64 mpp_active_guidance_at; /* the Guidance script's frames counted when the open scope began */
/* The manager's active mission becomes this ID with its index of now; an ID not in the vector is none. */
static void mpp_active_put(unsigned char *m, uint64_t id) {
    unsigned char *begin = NULL, *end = NULL;
    uint64_t index = 0;
    int found = 0;
    if (id && sample_read(m + UIMIS_MISSIONS, &begin, 8) && sample_read(m + UIMIS_MISSIONS + 8, &end, 8) &&
        begin && end >= begin) {
        size_t n = (size_t)(end - begin) / UIMIS_MISSION_SIZE;
        if (n > MPP_MISSIONS_MAX) {
            n = 0;
        }
        for (size_t i = 0; i < n && !found; i++) {
            uint64_t at = 0;
            if (!sample_read(begin + i * UIMIS_MISSION_SIZE, &at, 8)) {
                break;
            }
            if (at == id) {
                index = i;
                found = 1;
            }
        }
    }
    if (id && !found) {
        id = 0;
        InterlockedIncrement64(&mpp_active_gone);
    }
    *(volatile uint64_t *)(m + MPP_MGR_ACTIVE) = id;
    *(volatile uint64_t *)(m + MPP_MGR_ACTIVE_INDEX) = index;
}
/* 1: the manager's missions vector holds a mission with this ID, at *index. */
static int mpp_mission_index(unsigned char *m, uint64_t id, uint64_t *index) {
    unsigned char *begin = NULL, *end = NULL;
    if (!id || !sample_read(m + UIMIS_MISSIONS, &begin, 8) || !sample_read(m + UIMIS_MISSIONS + 8, &end, 8) ||
        !begin || end < begin) {
        return 0;
    }
    size_t n = (size_t)(end - begin) / UIMIS_MISSION_SIZE;
    if (n > MPP_MISSIONS_MAX) {
        return 0;
    }
    for (size_t i = 0; i < n; i++) {
        uint64_t at = 0;
        if (!sample_read(begin + i * UIMIS_MISSION_SIZE, &at, 8)) {
            return 0;
        }
        if (at == id) {
            *index = i;
            return 1;
        }
    }
    return 0;
}
static int mpp_mission_present(unsigned char *m, uint64_t id) {
    uint64_t index = 0;
    return mpp_mission_index(m, id, &index);
}
/* 1: this MD cue is of the script module with this name (its definition's module, or the cue itself for
 * static cues whose definition field is 0). */
static int mpp_cue_of_module(const unsigned char *cue, const char *module_name) {
    uintptr_t definition = 0, module = 0;
    char name[96];
    if (!cue || !read_local(cue + UIMIS_CUE_DEFINITION, &definition, 8)) {
        return 0;
    }
    if (!definition) {
        definition = (uintptr_t)cue;
    }
    if (!read_local((void *)(definition + UIMIS_DEFINITION_MODULE), &module, 8) || !module ||
        !npc_string_with(uimis_read, module + UIMIS_MODULE_NAME, name, sizeof(name))) {
        return 0;
    }
    return !strcmp(name, module_name);
}
/* What a presentation scope in which X4's Guidance script ran may keep as slot k's active mission: none, a
 * mission slot k owns, or one of the Guidance script's own that nobody owns (this client's course).
 * Anything else is what X4's manager picked when the course ended. Tests may answer for X4's cues. */
static int (*mpp_active_own_test)(unsigned k, uint64_t id);
static int mpp_active_own(unsigned k, uint64_t id) {
    if (!id) {
        return 1;
    }
    if (mpp_active_own_test) {
        return mpp_active_own_test(k, id);
    }
    const unsigned char *cue = uimis_cue(id);
    if (!cue) {
        return 0;
    }
    const unsigned owner = mpp_slot_of(cue);
    return owner == k || (!owner && mpp_cue_of_module(cue, "Guidance"));
}
/* Another player's mission is never slot k's active one. When the active mission ends, X4's manager makes
 * the next mission of its list the active one, whoever's it is: such a change is refused, and the slot
 * keeps what it had while that is still a mission, else none. A mission nobody owns is anybody's. */
static unsigned (*mpp_mission_owner_test)(uint64_t id);
static struct {
    unsigned actor;
    int (*course_test)(uint64_t);
    uint64_t step;
    volatile LONG64 refused, repaired, courses, new_kept, new_refused, new_given, noted, removed;
    mpp_gone_rec gone[MPP_GONE_KEEP];
} mpp_changes;
#define mpp_active_refused mpp_changes.refused
#define mpp_active_repaired mpp_changes.repaired
#define mpp_active_courses mpp_changes.courses
#define mpp_course_test mpp_changes.course_test
#define mpp_actor_slot mpp_changes.actor
#define mpp_actor_step mpp_changes.step
#define mpp_new_kept mpp_changes.new_kept
#define mpp_new_refused mpp_changes.new_refused
#define mpp_new_given mpp_changes.new_given
#define mpp_actor_noted mpp_changes.noted
#define mpp_gone_seen mpp_changes.removed
#define mpp_gone_recs mpp_changes.gone
/* The slot owning the mission with this ID, 0 nobody (tests may answer). */
static unsigned mpp_mission_owner(uint64_t id) {
    if (!id) {
        return 0;
    }
    if (mpp_mission_owner_test) {
        return mpp_mission_owner_test(id);
    }
    return mpp_count || mpp_first_count ? mpp_slot_of(uimis_cue(id)) : 0u;
}
static int mpp_active_foreign(unsigned k, uint64_t id) {
    const unsigned owner = mpp_mission_owner(id);
    return owner != 0 && owner != k;
}
/* A saved course belongs to one display. An unclaimed Guidance cue identifies it. */
static int mpp_is_course(uint64_t id) {
    if (!id) {
        return 0;
    }
    if (mpp_course_test) {
        return mpp_course_test(id);
    }
    const unsigned char *cue = uimis_cue(id);
    return cue && !mpp_slot_of(cue) && mpp_cue_of_module(cue, "Guidance");
}

/* A new course can displace a live mission on the display only. Keep the old mission in simulation. */
static uint64_t mpp_active_keep(unsigned char *m, unsigned k, uint64_t was, uint64_t now) {
    if (now == was) {
        return now;
    }
    if (mpp_is_course(now)) {
        InterlockedIncrement64(&mpp_active_courses);
        return was && mpp_mission_present(m, was) && !mpp_active_foreign(k, was) && !mpp_is_course(was) ? was
                                                                                                        : 0;
    }
    if (!mpp_active_foreign(k, now)) {
        return now;
    }
    InterlockedIncrement64(&mpp_active_refused);
    return was && mpp_mission_present(m, was) && !mpp_active_foreign(k, was) ? was : 0;
}

/* An unscoped plot frame can make an unowned mission active on behalf of the last research actor. */
static int mpp_actor_note(unsigned k, const char *kind) {
    if (!kind || !k || k > PILOT_SLOTS || (strcmp(kind, "research") && strcmp(kind, "research_cancel"))) {
        return 0;
    }
    mpp_actor_slot = k;
    mpp_actor_step = stats.issued;
    InterlockedIncrement64(&mpp_actor_noted);
    return 1;
}

static unsigned mpp_actor_take(void) {
    const unsigned slot = mpp_actor_slot;
    mpp_actor_slot = 0;
    return stats.issued >= mpp_actor_step && stats.issued - mpp_actor_step <= MPP_ACTOR_WINDOW ? slot : 0;
}

static uint64_t mpp_a1_keep(unsigned char *m, uint64_t was, uint64_t now) {
    if (now == was || !now || mpp_is_course(now) || mpp_mission_owner(now)) {
        return mpp_active_keep(m, 1, was, now);
    }
    const unsigned actor = mpp_actor_take();
    const int valid =
            was && mpp_mission_present(m, was) && !mpp_active_foreign(1, was) && !mpp_is_course(was);
    if (actor == 1 || (!actor && !valid)) {
        InterlockedIncrement64(actor ? &mpp_new_given : &mpp_new_kept);
        return now;
    }
    if (actor) {
        mpp_active[actor] = now;
        mpp_course[actor] = 0;
        InterlockedIncrement64(&mpp_new_given);
    }
    InterlockedIncrement64(&mpp_new_refused);
    return valid ? was : 0;
}

/* Status only. Record the last two frames that removed an active mission from the manager. */
static void mpp_gone_note(uint64_t id) {
    mpp_gone_rec *r = &mpp_gone_recs[(uint64_t)mpp_gone_seen % MPP_GONE_KEEP];
    const script_rng_frame *frame = script_rng_current;
    r->tick = stats.issued;
    r->id = id;
    snprintf(r->frame, sizeof(r->frame), "%s", frame && frame->id.name[0] ? frame->id.name : "-");
    InterlockedIncrement64(&mpp_gone_seen);
}

/* What slot s's player sees as its active mission on this client: its course while that is valid (kept
 * over the simulation's mission of now, and still a mission), else the simulation's. */
static uint64_t mpp_display(unsigned char *m, unsigned s) {
    if (mpp_course[s] && mpp_course_base[s] == mpp_active[s] && mpp_mission_present(m, mpp_course[s])) {
        return mpp_course[s];
    }
    mpp_course[s] = 0; /* the simulation moved slot s on, or the course is gone */
    return mpp_active[s];
}
/* What slot s's scope left while the Guidance script ran: that player's course when it is its own,
 * else refused (the course stays while it is there). */
static void mpp_course_keep(unsigned char *m, unsigned s, uint64_t now) {
    if (mpp_active_own(s, now)) {
        mpp_course[s] = now == mpp_active[s] ? 0 : now;
        mpp_course_base[s] = mpp_active[s];
        InterlockedIncrement64(&mpp_active_guidance);
    } else {
        if (!mpp_mission_present(m, mpp_course[s])) {
            mpp_course[s] = 0;
        }
        InterlockedIncrement64(&mpp_active_guidance_refused);
    }
}
/* X4 leaves a course alone when another mission goes: that mission was not the active one. Here it was, in the
 * simulation, and X4 then takes the mission that was active before it, or none. So a course goes on over what the
 * simulation has now. A mission made in the same frame takes the place from the course, as in X4: X4 appends new
 * missions, so it stands behind those of the frame's beginning. */
static uint64_t mpp_course_missions[PILOT_SLOTS + 1]; /* the missions as slot k's frame or scope began; 0: no course */
static volatile LONG64 mpp_course_kept; /* courses that went on when the mission under them went */
static void mpp_course_look(const unsigned char *m, unsigned k) {
    unsigned char *begin = NULL, *end = NULL;
    mpp_course_missions[k] = 0;
    if (mpp_course[k] && sample_read(m + UIMIS_MISSIONS, &begin, 8) &&
        sample_read(m + UIMIS_MISSIONS + 8, &end, 8) && begin && end >= begin) {
        mpp_course_missions[k] = (uint64_t)(end - begin) / UIMIS_MISSION_SIZE;
    }
}
/* Slot k's simulation has this active mission from now on, and its course goes on over it or not. The HUD has heard
 * X4's change: the probe's hud_mission has it look again when mpp_course_kept rose. */
static void mpp_active_move(unsigned char *m, unsigned k, uint64_t now) {
    const uint64_t was = mpp_active[k];
    uint64_t index = 0;
    mpp_active[k] = now;
    if (!was || now == was || !mpp_course[k] || mpp_course_base[k] != was || mpp_mission_present(m, was) ||
        (now && (!mpp_mission_index(m, now, &index) || index + 1 >= mpp_course_missions[k]))) {
        return;
    }
    mpp_course_base[k] = now;
    InterlockedIncrement64(&mpp_course_kept);
}

/* A scope of slot k opens: the simulation's (presentation 0) runs on mpp_active[k] alone; client k's
 * presentation (1) shows this client's own course instead while that is valid. */
static void mpp_active_enter(unsigned k, int presentation) {
    unsigned char *m;
    uint64_t now = 0, id;
    if (!mpp_armed || k < 2 || k > PILOT_SLOTS || mpp_active_open ||
        !(m = uimis_manager(UIMIS_MISSION_MANAGER)) || !sample_read(m + MPP_MGR_ACTIVE, &now, 8)) {
        return;
    }
    id = presentation ? mpp_display(m, k) : mpp_active[k];
    mpp_active_saved = now;
    mpp_active_put(m, id);
    mpp_active_open = k;
    mpp_active_pres = presentation != 0;
    InterlockedIncrement64(&mpp_active_swaps);
    mpp_active_presented = 0;
    (void)sample_read(m + MPP_MGR_ACTIVE, &mpp_active_presented, 8);
    mpp_active_guidance_at = script_rng_guidance_frames;
    if (!presentation) {
        mpp_course_look(m, k);
    }
}
/* ...and closes. keep (the simulation's scope): what it left is slot k's active mission from now on. A
 * presentation scope keeps nothing, but what the Guidance script left there becomes this client's course;
 * never mpp_active[k], which the simulation reads. */
static void mpp_active_leave(unsigned k, int keep) {
    unsigned char *m;
    uint64_t now = 0;
    if (!k || mpp_active_open != k) {
        return;
    }
    mpp_active_open = 0;
    mpp_active_pres = 0;
    if (!(m = uimis_manager(UIMIS_MISSION_MANAGER)) || !sample_read(m + MPP_MGR_ACTIVE, &now, 8)) {
        return;
    }
    const uint64_t shown = mpp_active_presented;
    if (keep) {
        mpp_active_move(m, k, mpp_active_keep(m, k, mpp_active[k], now));
    } else if (now != shown && script_rng_guidance_frames != mpp_active_guidance_at) {
        mpp_course_keep(m, k, now);
    } else {
        mpp_active_shown_id = shown;
        InterlockedIncrement64(&mpp_active_shown);
        if (now != shown && !(shown && !now)) {
            InterlockedIncrement64(&mpp_active_shown_changed);
        }
    }
    mpp_active_put(m, mpp_active_saved);
}

/* ---- Slot 1's active mission in the simulation ---- */

/* Every outermost MD and AI frame outside every slot scope runs on slot 1's simulation value. X4's own value
 * between the frames is client 1's display. A Guidance frame is this client's own course. Frame thread. */
static int mpp_a1_open; /* an outermost frame holds what mpp_a1_enter put */
static int mpp_a1_known; /* mpp_active[1] was learnt (the first frame after the arm) */
static int mpp_a1_guidance; /* ...and that frame is the Guidance script's */
static uint64_t mpp_a1_put; /* what that frame was given */
static uint64_t
        mpp_a1_left; /* what X4's value was when the last such frame left (the display between frames) */
static volatile LONG64 mpp_a1_frames, mpp_a1_swaps, mpp_a1_outside, mpp_a1_moved;
static unsigned (*mpp_local_slot_test)(void);
static void (*mpp_hud_refresh_test)(void);
/* The slot owning a removed mission's completion/failure/aborted HUD banner (0 = shared/unowned). */
static unsigned mpp_remove_notify_owner(const void *mission) {
    uint64_t id = 0;
    if (mission && sample_read(mission, &id, 8) && id) {
        const unsigned owner = mpp_mission_owner(id);
        if (owner) {
            return owner;
        }
    }
    return mpp_show_slot();
}
/* 1: display U::Mission::NotifyRemoved's HUD banner on this client; 0: suppress (belongs to another slot). */
static int mpp_remove_notify_keep(const void *mission) {
    if (!mpp_armed) {
        return 1;
    }
    const unsigned own = mpp_local_slot_test ? mpp_local_slot_test() : (unsigned)stats.slot;
    if (!own || own > PILOT_SLOTS) {
        return 1;
    }
    const unsigned owner = mpp_remove_notify_owner(mission);
    return !owner || owner == own;
}
/* This client's own player: slot k on client k, slot 1 on client 1 (and without a slot). */
static unsigned mpp_local_slot(void) {
    if (mpp_local_slot_test) {
        return mpp_local_slot_test();
    }
    return stats.slot >= 2 && stats.slot <= PILOT_SLOTS ? stats.slot : 1u;
}
/* 1: the MD frame of now is the Guidance script's. */
static int mpp_frame_is_guidance(void) {
    const script_rng_frame *const f = script_rng_current;
    return f && f->id.kind == SCRIPT_RNG_MD && !strncmp(f->id.name, "Guidance.", 9);
}
/* An MD (md 1) or AI frame begins outside every scope: slot 1's simulation value, or for a Guidance frame
 * (named by script_rng_current, or by cue when entered from the MD scheduler's delayed-actions hook before
 * ExecState_Run) the local player's display. MPP_FRAME_A1 when mpp_a1_leave is owed. */
static unsigned mpp_a1_enter_cue(int md, const unsigned char *cue) {
    unsigned char *m;
    uint64_t now = 0;
    if (!mpp_armed || mpp_a1_open || pstk_scope_slot || mpp_active_open || pres_open ||
        !pslot_frame_thread() || !(m = uimis_manager(UIMIS_MISSION_MANAGER)) ||
        !sample_read(m + MPP_MGR_ACTIVE, &now, 8)) {
        return 0;
    }
    /* Learnt at the first frame; a change between the frames is a replayed call's. */
    if (!mpp_a1_known) {
        mpp_active[1] = mpp_a1_left = now;
        mpp_a1_known = 1;
        if (mpp_is_course(now)) {
            mpp_active[1] = 0;
            InterlockedIncrement64(&mpp_active_courses);
            if (mpp_local_slot() == 1) {
                mpp_course[1] = now;
                mpp_course_base[1] = 0;
            }
        }
    } else if (now != mpp_a1_left) {
        mpp_active[1] = mpp_active_keep(m, 1, mpp_active[1], now);
        InterlockedIncrement64(&mpp_a1_outside);
    }
    const unsigned local = mpp_local_slot();
    mpp_a1_guidance = md && (mpp_frame_is_guidance() || (cue && mpp_cue_of_module(cue, "Guidance")));
    const uint64_t want = mpp_a1_guidance ? mpp_display(m, local) : mpp_active[1];
    if (want != now) {
        mpp_active_put(m, want);
        InterlockedIncrement64(&mpp_a1_swaps);
    }
    mpp_a1_put = want;
    (void)sample_read(m + MPP_MGR_ACTIVE, &mpp_a1_put, 8);
    mpp_a1_open = 1;
    if (!mpp_a1_guidance) {
        mpp_course_look(m, 1);
    }
    InterlockedIncrement64(&mpp_a1_frames);
    return MPP_FRAME_A1;
}
static unsigned mpp_a1_enter(int md) {
    return mpp_a1_enter_cue(md, NULL);
}
/* ...and ends: what the frame changed is slot 1's simulation value, or for a Guidance frame the local
 * player's course. X4's value is client 1's display again (on another client: the simulation's). */
static void mpp_a1_leave(void) {
    unsigned char *m;
    uint64_t now = 0;
    if (!mpp_a1_open) {
        return;
    }
    mpp_a1_open = 0;
    if (!(m = uimis_manager(UIMIS_MISSION_MANAGER)) || !sample_read(m + MPP_MGR_ACTIVE, &now, 8)) {
        return;
    }
    const unsigned local = mpp_local_slot();
    int refresh_hud = 0;
    if (now != mpp_a1_put) {
        if (mpp_a1_guidance) {
            mpp_course_keep(m, local, now);
            if (mpp_display(m, local) != now) {
                refresh_hud = 1;
            }
        } else {
            if (!now && mpp_a1_put && !mpp_mission_present(m, mpp_a1_put)) {
                mpp_gone_note(mpp_a1_put);
            }
            mpp_active_move(m, 1, mpp_a1_keep(m, mpp_active[1], now));
            InterlockedIncrement64(&mpp_a1_moved);
        }
    } else if (mpp_a1_guidance && mpp_a1_put && !mpp_mission_present(m, mpp_a1_put)) {
        mpp_course_keep(m, local, 0);
        refresh_hud = 1;
    }
    const uint64_t out = local == 1 ? mpp_display(m, 1) : mpp_active[1];
    if (out != now) {
        mpp_active_put(m, out);
    }
    mpp_a1_left = out;
    (void)sample_read(m + MPP_MGR_ACTIVE, &mpp_a1_left, 8);
    if (refresh_hud) {
        if (mpp_hud_refresh_test) {
            mpp_hud_refresh_test();
        } else {
            mpp_guidance_hud_refresh();
        }
    }
}

/* ---- A course is one client's own: what the scripts hear of it ---- */

/* A course takes the active place on its player's client only; the simulation's active mission stays (above). So
 * the two messages X4 raises with every change of that place, 'gained' and 'lost', must not reach the scripts
 * of the missions there: they would run on one client. */
static volatile LONG64 mpp_course_unheard; /* messages withheld */
static volatile LONG64 mpp_course_ended;   /* courses ended by their player's click on a mission */

/* md_timed_run, before a listener of a raised cue event is checked: 1 when it must not hear it. The listener
 * holds the event it is about to check. The Guidance script's own cues hear everything. */
static int mpp_course_silent(const unsigned char *listener) {
    uint32_t event = 0;
    if (!mpp_armed || !listener || !x4_md_cue_read_event_at(listener, &event, 4) ||
        (event != X4_MD_EVENT_MISSION_ACTIVATED && event != X4_MD_EVENT_MISSION_DEACTIVATED)) {
        return 0;
    }
    if (!mpp_frame_is_guidance() && !(mpp_a1_open && mpp_a1_guidance)) {
        return 0;
    }
    if (mpp_cue_of_module(listener, "Guidance")) {
        return 0;
    }
    InterlockedIncrement64(&mpp_course_unheard);
    return 1;
}
/* uimis_run, before slot's replayed SetActiveMission, on every client: on the slot's own client a course ends
 * first, by X4's own script (it hears that it lost the place, as when X4 itself gives the place away). Then the
 * manager holds slot 1's simulation value on every client, and the call raises the same messages everywhere. */
static void mpp_course_end(unsigned slot) {
    unsigned char *m;
    uint64_t now = 0;
    if (!mpp_armed || !slot || slot > PILOT_SLOTS || slot != mpp_local_slot() || !mpp_course[slot] ||
        !(m = uimis_manager(UIMIS_MISSION_MANAGER))) {
        return;
    }
    const uint64_t course = mpp_display(m, slot);
    if (course != mpp_active[slot] && mpp_is_course(course)) {
        InterlockedIncrement64(&mpp_course_ended);
        mpp_course_raise(uimis_cue(course));
    }
    mpp_course[slot] = 0;
    if (slot == 1 && mpp_a1_known && sample_read(m + MPP_MGR_ACTIVE, &now, 8) && now != mpp_active[1]) {
        mpp_active_put(m, mpp_active[1]);
        mpp_a1_left = mpp_active[1];
        (void)sample_read(m + MPP_MGR_ACTIVE, &mpp_a1_left, 8);
    }
}

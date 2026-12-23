/* Pilot death, part: scripts nobody owns hear every player (native_gate_shared_listeners, _shared_chains). */

/* ---- Scripts nobody owns hear every player ---- */

/* A script no player owns registered its player listeners at the game's start, on player 1's object, so it
 * never heard players 2..N. An event of slot k's player delivered inside slot k's scope is also handed to
 * player 1's listeners of its type that are MD cues no slot owns, as X4's delivery (0x99c470) does. With the
 * chains on, what it starts there is slot k's (players/missions/mission_owners.h).
 * Limits: not a plot the others run copies of; not a notice about slot k's faction's own library; inside slot
 *   k's scope only.
 * Status: shared=on/events/calls/owned/over. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_FWD_LOOKUP 0x999ae0u
#define PVEHK_FWD_LOOKUP_SIZE 0x265u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_FWD_LOOKUP_SHA "084258cbc58aec67bc26725e55bf8b8af8e2a3294900f6dda6cda4df102e6954"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_FWD_LISTENS 0x999dc0u
#define PVEHK_FWD_LISTENS_SIZE 0x99u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: numbers.rs, a strings entry */
#define PVEHK_FWD_LISTENS_SHA "a812d3d260bae97bf2547e3e90698adbe20ab0c4f4e486957f45d7708ee03028"
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_FWD_MAX 512u
#endif
/* U::UITriggeredEvent::vftable: MD's event_ui_triggered takes it from any source */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_FWD_UI_EVENT 0x2ba6e90u
#endif
/* U::PlayerOwnedObjectAttackedObjectEvent::vftable: MD's handler takes it from any source
 * (players/slots/pilot_attack.h hands slot k's here) */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines it) */
#define PVEHK_FWD_ANSWER_EVENT 0x2ba90e8u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_FWD_OWNED_ATTACK_EVENT 0x2ba95f0u
#endif
/* The travel drive's events (pilot_travel.h hands slot k's here): MD takes them from any source too.
 * Charge started, started, charge aborted, stopped. */
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static const unsigned pvehk_fwd_once_events[] = {0x2baaf50u, 0x2b48e40u, 0x2b48dd0u, 0x2b48e08u};
#endif
/* U::SignalUnlock{Failed,Finished,Impossible,Started}Event::GetType() (0x1b0..0x1b3): MD's OnSignalUnlock*
 * handlers ignore the event source and zero event.object (only event_player_signal_unlock_* exists), so
 * forwarding both `first` and `own` fires every unowned listener twice on the same tick. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: shared_listeners.rs */
static int pvehk_fwd_once_type(unsigned type) {
    return type >= 0x1b0u && type <= 0x1b3u;
}
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (shared_listeners.rs) */
static int pvehk_fwd_answer(void **vtable) {
    return vtable && vtable == (void **)(void *)(X4B(pnat_base, PVEHK_FWD_ANSWER_EVENT));
}
static int pvehk_fwd_once(void **vtable) {
    if (vtable == (void **)(void *)(X4B(pnat_base, PVEHK_FWD_UI_EVENT)) ||
        vtable == (void **)(void *)(X4B(pnat_base, PVEHK_FWD_OWNED_ATTACK_EVENT)) ||
        pvehk_fwd_answer(vtable)) {
        return 1;
    }
    for (unsigned i = 0; i < sizeof(pvehk_fwd_once_events) / sizeof(*pvehk_fwd_once_events); i++) {
        if (vtable == (void **)(void *)(X4B(pnat_base, pvehk_fwd_once_events[i]))) {
            return 1;
        }
    }
    return 0;
}
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static int pvehk_forward_on;
static int pvehk_chains_on; /* what a forwarded event starts is slot k's (gate.shared_chains) */
static volatile LONG64 pvehk_forward_events, pvehk_forward_calls, pvehk_forward_owned, pvehk_forward_over,
        pvehk_chain_calls, pvehk_forward_answers;
static unsigned pvehk_forward_slot; /* the slot whose event player 1's listeners get now, else 0 */
static unsigned pvehk_place1_open; /* X4's own place post on player 1 runs now (pvehk_place_post) */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* only this module's C calls them before their owners */
static unsigned mpp_slot_of(const unsigned char *cue); /* players/missions/mission_owners.h */
static int
mpp_script_is_first(const unsigned char *cue); /* ...a plot the others have copies of: player 1's own */
static int rsch_event_private(unsigned k,
                              unsigned type); /* players/factions/research_owner.h: slot k's own */
/* players/missions/mission_owners.h, a place event's first player: the scripts it is not handed to, a cue's
 * state, the call's frame rule and the claim of a static cue it made fire */
static int mpp_place_denied(const unsigned char *cue);
static uint32_t mpp_cue_state(const unsigned char *cue);
static int mpp_script_denied(const unsigned char *cue); /* ...the same scripts, not counted */
static void mpp_place_call(unsigned k, const unsigned char *cue);
static void mpp_place_fired(unsigned k, const unsigned char *cue, uint32_t before);
static void mpp_once_check(const unsigned char *cue);
static int mpp_faction_enter(unsigned k);
static void mpp_faction_leave(unsigned k);
static void *uitrade_slot_faction(unsigned slot);
static void *volatile *uitrade_player_faction(void);
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static int pvehk_place_mode; /* the forward hands over a place event of slot k's player now */
#endif
/* The object form's event.object (pvehk_objcond_check): the cue's event checked now, player 1's object's ID
 * it matched on, and the ID of slot k's counterpart that becomes event.object; NULL and 0 outside such a
 * call. */
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: c_api.rs constants, #[c_define] (the shell defines them) */
#define PVEHK_CUE_EVENT 0x18u
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static int pvehk_objcond_installed;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* in Rust: state.rs object_event */
static unsigned char *pvehk_object_event;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static uint64_t pvehk_object_from, pvehk_object_to;
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (shared_listeners.rs) */
static void pvehk_object_aim(unsigned k, unsigned char *cue, unsigned char *first, unsigned char *own) {
    unsigned char *const twin = own ? own : (first == pslot_p1 ? pslots[k].player : NULL);
    uint64_t from = 0, to = 0;
    pvehk_object_event = NULL;
    pvehk_object_from = pvehk_object_to = 0;
    if (!pvehk_objcond_installed || !twin || !read_local(first + 8, &from, 8) ||
        !read_local(twin + 8, &to, 8) || !from || !to || from == to) {
        return;
    }
    pvehk_object_event = cue + PVEHK_CUE_EVENT;
    pvehk_object_from = from;
    pvehk_object_to = to;
}
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (state.rs) */
static volatile LONG64 pvehk_place_denied;
#endif
/* tests: in place of X4's lookup (then no registration check) and of the cue's owner */
#ifndef X4MP_RUST_PILOT_DEATH /* Rust: callbacks.rs (the shell defines it) */
static unsigned char *(*pvehk_forward_lookup_test)(void *source, unsigned type);
static unsigned (*pvehk_forward_owner_test)(const unsigned char *cue);
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (shared_listeners.rs) */
static void pvehk_due_install(void); /* deliver.h: due events nobody on the player hears */
static void pvehk_place_install(void); /* place.h: a slot's player's place changes */
static int pvehk_forward_arm(void) {
    pvehk_forward_on =
            pnat_base &&
            hash_ok(X4B(pnat_base, PVEHK_FWD_LOOKUP), PVEHK_FWD_LOOKUP_SIZE, PVEHK_FWD_LOOKUP_SHA) &&
            hash_ok(X4B(pnat_base, PVEHK_FWD_LISTENS), PVEHK_FWD_LISTENS_SIZE, PVEHK_FWD_LISTENS_SHA);
    /* before the first tick the slots' near page may not exist yet */
    if (pvehk_forward_on && !pslot_page) {
        pslot_page = pslot_alloc_page();
    }
    if (pvehk_forward_on) {
        pvehk_due_install();
        pvehk_place_install();
    }
    return pvehk_forward_on;
}
/* gate.shared_chains(1): before the first tick, with the forward armed. */
static int pvehk_chains_arm(void) {
    if (!pvehk_forward_on || !stats.active || stats.issued || GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    pvehk_chain_calls = 0;
    pvehk_chains_on = 1;
    return 1;
}
/* Inside slot k's scope: the event to the listeners no slot owns of `first` (player 1's object or ship
 * computer); `own` is slot k's counterpart for the player form, NULL for an object's event. */
static void pvehk_forward_from(unsigned k, unsigned char *first, unsigned char *own, unsigned char *event,
                               double now) {
    void *listeners[PVEHK_FWD_MAX];
    unsigned n = 0, type = 0;
    if (!pvehk_forward_on || k < 2 || k > PILOT_SLOTS || pstk_scope_slot != k || !event || !first ||
        first == own) {
        return;
    }
    __try {
        void **vtable = NULL;
        unsigned char *entry = NULL;
        void **at = NULL, **end = NULL;
        /* a UI, travel or signal-unlock event's condition ignores source: both forms would fire twice */
        int once = 0;
        int answer = 0;
        if (read_local(event, &vtable, 8) && vtable) {
            type = ((unsigned (*)(void *))vtable[1])(event);
            once = own && (pvehk_fwd_once(vtable) || pvehk_fwd_once_type(type));
            answer = own && pvehk_fwd_answer(vtable);
            if (!rsch_event_private(k, type)) {
                entry = pvehk_forward_lookup_test
                                ? pvehk_forward_lookup_test(first, type)
                                : ((unsigned char *(*)(void *, unsigned, unsigned char))(
                                          void *)(X4B(pnat_base, PVEHK_FWD_LOOKUP)))(first, type, 0);
            }
        }
        if (entry && read_local(entry + 8, &at, 8) && read_local(entry + 0x10, &end, 8) && at && end > at) {
            for (; at < end; at++) {
                if (n == PVEHK_FWD_MAX) {
                    InterlockedIncrement64(&pvehk_forward_over);
                    break;
                }
                if (!read_local((const void *)at, &listeners[n], 8)) {
                    break;
                }
                n++;
            }
        }
        if (n) {
            InterlockedIncrement64(&pvehk_forward_events);
        }
        for (unsigned i = 0; i < n; i++) {
            unsigned char *const cue = listeners[i];
            void **cv = NULL;
            /* skipped before anything of it is read, as X4's delivery does: an earlier one took it away */
            if (!cue ||
                (!pvehk_forward_lookup_test && !((unsigned char (*)(void *, void *, unsigned))(void *)(X4B(
                                                       pnat_base, PVEHK_FWD_LISTENS)))(first, cue, type))) {
                continue;
            }
            if (!read_local(cue, &cv, 8) || cv != (void **)(void *)(X4B(pnat_base, SCRIPT_RNG_CUE_VT))) {
                continue; /* the engine's own listeners stay player 1's */
            }
            /* a first player's claim of a static cue that waits again ends here too (mission_owners.h) */
            if (!pvehk_forward_owner_test) {
                mpp_once_check(cue);
            }
            const unsigned owner =
                    pvehk_forward_owner_test ? pvehk_forward_owner_test(cue) : mpp_slot_of(cue);
            if (owner || (!pvehk_forward_owner_test && mpp_script_is_first(cue))) {
                if (!answer || !owner || owner != k) {
                    InterlockedIncrement64(&pvehk_forward_owned);
                    continue;
                }
                InterlockedIncrement64(&pvehk_forward_answers);
            }
            if (pvehk_place_mode && mpp_place_denied(cue)) {
                InterlockedIncrement64(&pvehk_place_denied);
                continue;
            }
            InterlockedIncrement64(&pvehk_forward_calls);
            /* a chain root: the cue's frame for it is slot k's, what it starts too (place events always) */
            const int chain = pvehk_place_mode || (pvehk_chains_on && !mpp_script_denied(cue));
            if (chain && !pvehk_place_mode) {
                InterlockedIncrement64(&pvehk_chain_calls);
            }
            const uint32_t before = chain ? mpp_cue_state(cue) : 0u;
            if (chain) {
                mpp_place_call(k, cue);
            }
            /* Twice, once per form: an object condition holds player 1's object, a player condition takes the
             * universe's player (slot k's here). Either way the event is slot k's (pvehk_forward_slot). */
            const unsigned outer = pvehk_forward_slot;
            pvehk_forward_slot = k;
            if (!once) {
                /* event.object becomes slot k's counterpart once the object condition matched */
                unsigned char *const outer_event = pvehk_object_event;
                const uint64_t outer_from = pvehk_object_from, outer_to = pvehk_object_to;
                pvehk_object_aim(k, cue, first, own);
                ((void (*)(void *, void *, double, unsigned, void *))cv[4])(cue, first, now, type, event);
                pvehk_object_event = outer_event;
                pvehk_object_from = outer_from;
                pvehk_object_to = outer_to;
            }
            if (own && (once || pvehk_forward_lookup_test ||
                        ((unsigned char (*)(void *, void *, unsigned))(
                                void *)(X4B(pnat_base, PVEHK_FWD_LISTENS)))(first, cue, type))) {
                ((void (*)(void *, void *, double, unsigned, void *))cv[4])(cue, own, now, type, event);
            }
            pvehk_forward_slot = outer;
            if (chain) {
                mpp_place_call(0, NULL);
                mpp_place_fired(k, cue, before);
            } /* a static cue it made fire: slot k's */
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        pvehk_forward_on = 0;
        pvehk_forward_slot = 0;
        mpp_place_call(0, NULL);
        pvehk_object_event = NULL;
    }
}
/* A slot's player's event: to player 1's object's listeners, in both forms. */
static void pvehk_forward(unsigned k, unsigned char *event, double now) {
    if (k >= 2 && k <= PILOT_SLOTS) {
        pvehk_forward_from(k, pslot_p1, pslots[k].player, event, now);
    }
}
#endif

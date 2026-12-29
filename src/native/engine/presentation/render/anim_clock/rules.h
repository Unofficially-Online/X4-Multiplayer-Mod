/* Anim clock, part: who samples, the thread's and the simulation's game time, and the rules that
 * hold a client's own samples. */

/* ---- Who samples ---- */

/* What a client draws, for the holds: animl_local_context's (render, camera, cache build), and with the
 * switch the render pass inside a presentation scope (VIEW_UI_PRESENT). 0: the simulation's or a player's own
 * code. */
static unsigned animc_context(void) {
    if (animc_local_test) {
        return animc_local_test();
    }
    const unsigned c = animl_local_context();
    if (c || !animc_present_render || GetCurrentThreadId() != ui_thread) {
        return c;
    }
    return InterlockedCompareExchange(&pres_open, 0, 0) &&
                           InterlockedCompareExchange(&render_rng_in_slot, 0, 0)
                   ? VIEW_UI_PRESENT
                   : 0;
}

/* ---- A held sample's cache ---- */

/* A held sample leaves no answer in the sequence's cache, so a later sample at the same time walks again. */
static void animc_uncache(unsigned char *sequence) {
    if (!sequence) {
        return;
    }
    const double never = INFINITY;
    memcpy(sequence + ANIMC_SEQ_CACHED_TIME, &never, 8);
}

/* ---- Which samples are held: the rules ---- */

/* Rule 'next': whether a listener waits for the state the unit goes on to, compared as X4's serve compares
 * them. */
typedef const uint64_t *(*animc_listener_state_fn)(void *listener);
static int animc_waits_for_next(void *unit) {
    const unsigned char *next = NULL;
    void **begin = NULL, **end = NULL;
    uint64_t want = 0;
    if (!read_local((unsigned char *)unit + ANIMC_UNIT_NEXT, &next, 8) || !next ||
        !read_local(next, &want, 8)) {
        return 0;
    }
    if (!read_local((unsigned char *)unit + ANIMC_UNIT_WAIT_BEGIN, &begin, 8) ||
        !read_local((unsigned char *)unit + ANIMC_UNIT_WAIT_END, &end, 8) || begin == end || end < begin ||
        end - begin > 256) {
        return 0;
    }
    for (void **at = begin; at < end; at++) {
        void *listener = NULL;
        unsigned char *vt = NULL;
        animc_listener_state_fn state_of = NULL;
        uint64_t has = 0;
        if (!read_local(at, &listener, 8) || !listener || !read_local(listener, &vt, 8) || !vt ||
            !read_local(vt + ANIMC_LISTENER_STATE_SLOT, &state_of, 8) || !state_of) {
            continue;
        }
        const uint64_t *state = state_of(listener);
        if (state && read_local(state, &has, 8) && has == want) {
            return 1;
        }
    }
    return 0;
}
/* The definitions (animc_definition_t, types.h) are kept hashed by address under the SRW lock (state.h). */
/* presentation/render/render_shots.h: the registry's object of a live runtime ID */
static unsigned char *rshot_live(uint64_t id);
/* Reads a definition into d (d->definition set). 0 unreadable. */
static int animc_definition_read(const unsigned char *definition, animc_definition_t *d) {
    const unsigned char *const *begin = NULL, *const *end = NULL;
    memset(d, 0, sizeof(*d));
    d->definition = definition;
    if (!definition || !read_local(definition, &begin, 8) || !read_local(definition + 8, &end, 8) ||
        end < begin || end - begin > 4096) {
        return 0;
    }
    d->begin = begin;
    d->end = end;
    for (const unsigned char *const *at = begin; at < end; at++) {
        const unsigned char *state = NULL, *first = NULL, *last = NULL;
        if (!read_local(at, &state, 8) || !state || !read_local(state + ANIMC_STATE_TRANSITIONS, &first, 8) ||
            !read_local(state + ANIMC_STATE_TRANSITIONS + 8, &last, 8) || last < first ||
            (size_t)(last - first) % ANIMC_TRANSITION || (size_t)(last - first) / ANIMC_TRANSITION > 4096) {
            return 0;
        }
        if (at == begin && !read_local(state, &d->first_key, 8)) {
            return 0;
        }
        d->states++;
        /* a transition without triggers seen in this state: Attach takes the first one at once */
        int immediate = 0;
        for (const unsigned char *t = first; t < last; t += ANIMC_TRANSITION) {
            uintptr_t words[4];
            if (!read_local(t + ANIMC_TRANSITION_TRIGGERS, words, 16) ||
                !read_local(t + ANIMC_TRANSITION_EVENTS, words + 2, 16)) {
                return 0;
            }
            if (words[3] < words[2] || (words[3] - words[2]) % 4 || (words[3] - words[2]) / 4 > 256) {
                return 0;
            }
            /* As Attach walks a state: a transition with triggers registers, and so does every transition
             * without triggers after the state's first one. */
            if (words[0] == words[1] && !immediate) {
                immediate = 1;
                continue;
            }
            d->takes = 1;
            /* Attach registers the transition's event types, and TriggerAnimationEvent for any transition
             * with triggers, also when the transition lists no type of its own. */
            for (uintptr_t y = words[2]; y <= words[3]; y += 4) {
                uint32_t type = ANIMC_TRIGGER_EVENT;
                if (y < words[3] && !read_local((const void *)y, &type, 4)) {
                    return 0;
                }
                unsigned i = 0;
                while (i < d->type_count && i < ANIMC_DEF_TYPES && d->types[i] != type) {
                    i++;
                }
                if (i == d->type_count) {
                    if (d->type_count < ANIMC_DEF_TYPES) {
                        d->types[d->type_count] = type;
                    }
                    d->type_count++;
                }
            }
        }
    }
    return 1;
}
/* A definition's home slot in the table. */
static unsigned animc_definition_slot(const unsigned char *definition) {
    return (unsigned)((((uint64_t)(uintptr_t)definition >> 4) * 0x9e3779b97f4a7c15ULL) >> 52) &
           (ANIMC_DEFINITIONS - 1u);
}
/* The kept entry of a unit's definition: read and kept on the first ask, read again when {begin, end} moved.
 * NULL when unreadable; the table full, *spare holds the reading. */
static animc_definition_t *animc_definition_entry(const void *unit, animc_definition_t *spare) {
    const unsigned char *definition = NULL;
    const void *now[2];
    if (!unit || !read_local((const unsigned char *)unit + ANIMC_UNIT_DEFINITION, &definition, 8) ||
        !definition || !read_local(definition, now, 16)) {
        return NULL;
    }
    const unsigned home = animc_definition_slot(definition);
    AcquireSRWLockShared(&animc_definitions_lock);
    for (unsigned n = 0, i = home; n < ANIMC_DEFINITIONS; n++, i = (i + 1u) & (ANIMC_DEFINITIONS - 1u)) {
        animc_definition_t *d = &animc_definitions[i];
        if (!d->definition) {
            break;
        }
        if (d->definition == definition) {
            const int same = d->begin == now[0] && d->end == now[1];
            ReleaseSRWLockShared(&animc_definitions_lock);
            if (same) {
                return d;
            }
            /* another definition at a freed one's address: read again, its counts from zero */
            animc_definition_t read;
            if (!animc_definition_read(definition, &read)) {
                return NULL;
            }
            AcquireSRWLockExclusive(&animc_definitions_lock);
            if (d->definition == definition) {
                *d = read;
            }
            ReleaseSRWLockExclusive(&animc_definitions_lock);
            return d;
        }
    }
    ReleaseSRWLockShared(&animc_definitions_lock);
    if (!animc_definition_read(definition, spare)) {
        return NULL;
    }
    animc_definition_t *kept = NULL;
    AcquireSRWLockExclusive(&animc_definitions_lock);
    for (unsigned n = 0, i = home; n < ANIMC_DEFINITIONS; n++, i = (i + 1u) & (ANIMC_DEFINITIONS - 1u)) {
        animc_definition_t *d = &animc_definitions[i];
        if (d->definition == definition) {
            /* another thread kept it meanwhile */
            kept = d;
            break;
        }
        if (!d->definition) {
            if (animc_definition_count < ANIMC_DEFINITIONS - ANIMC_DEFINITIONS / 8u) {
                *d = *spare;
                animc_definition_order[animc_definition_count++] = (uint16_t)i;
                kept = d;
            }
            break;
        }
    }
    ReleaseSRWLockExclusive(&animc_definitions_lock);
    return kept ? kept : spare;
}
/* The primary vtable (an RVA) of a unit's owner, 0 none or not readable. */
static uint32_t animc_owner_vt(const void *unit) {
    unsigned char *sequence = NULL, *object = NULL;
    uint64_t id = 0;
    uintptr_t vt = 0;
    if (!unit || !read_local((const unsigned char *)unit + 8, &sequence, 8) || !sequence ||
        !read_local(sequence + ANIMC_SEQ_OWNER, &id, 8) || !id) {
        return 0;
    }
    object = animc_owner_test ? animc_owner_test(id) : rshot_live(id);
    if (!object || !read_local(object, &vt, 8) || vt < (uintptr_t)image || X4R(vt) >= 0x6fa9000u) {
        return 0;
    }
    return (uint32_t)(X4R(vt));
}
/* 1 for a weapon's primary vtable. */
static int animc_weapon_class(uint32_t vt) {
    for (unsigned i = 0; i < ANIMC_WEAPONS; i++) {
        if (vt == animc_weapon_vt[i]) {
            return 1;
        }
    }
    return 0;
}
/* The owners 'events' holds: a weapon, a docking bay, a production module. The catch-up did not reach every
 * unit of a bay, so bays and production modules stay held; other owners are caught up before a due
 * TriggerAnimationEvent (c_kept_catch_up.h). */
static int animc_held_class(uint32_t vt) {
    return animc_weapon_class(vt) || vt == ANIMC_DOCK_VT || vt == ANIMC_PRODUCTION_VT;
}
/* Whether 'events' holds a unit nobody waits on: its definition takes events and its owner is of a held
 * class. *entry: the kept definition, for its hold count; NULL when not kept. A unit of an event-driven
 * definition with another owner counts as passed. */
static int animc_event_driven(const void *unit, animc_definition_t **entry) {
    animc_definition_t spare, *d = animc_definition_entry(unit, &spare);
    if (entry) {
        *entry = d && d != &spare ? d : NULL;
    }
    if (!d || !d->takes) {
        return 0;
    }
    const uint32_t vt = animc_owner_vt(unit);
    if (d != &spare) {
        d->owner_vt = vt;
    }
    if (animc_held_class(vt)) {
        return 1;
    }
    if (d != &spare) {
        InterlockedIncrement64(&d->passed);
    }
    InterlockedIncrement64(&animc_events_passed);
    return 0;
}
/* Whether a client's own sample of a SequenceControlUnit is held: 1 listeners wait on it, 2 rule 'events'
 * holds it although nobody waits. Rule 'next' is a comparison only: a state with an unconditional transition
 * goes on at once in the same set-state, so the next state's listener would still be served in what the
 * client draws. */
static int animc_local_hold(void *unit, uint64_t fn, animc_definition_t **held) {
    if (held) {
        *held = NULL;
    }
    if (!animc_local_rule || !unit || fn != (uint64_t)(uintptr_t)(X4P(ANIMC_SEQ_SLOT6))) {
        return 0;
    }
    int why = 1;
    if (animc_local_rule == 2) {
        if (!animc_waits_for_next(unit)) {
            return 0;
        }
    } else {
        void *begin = NULL, *end = NULL;
        if (!read_local((unsigned char *)unit + ANIMC_UNIT_WAIT_BEGIN, &begin, 8) ||
            !read_local((unsigned char *)unit + ANIMC_UNIT_WAIT_END, &end, 8) || begin == end) {
            if (animc_local_rule != 3 || !animc_event_driven(unit, held)) {
                return 0;
            }
            why = 2; /* 'events': nobody waits, but the state it goes on to decides which events it takes */
        }
    }
    return animc_context() != 0 ? why : 0;
}

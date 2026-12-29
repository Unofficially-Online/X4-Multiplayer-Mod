/* Script RNG, part: entering and leaving a scope. */

/* MD frames of X4's Guidance script begun (a static cue named "Guidance.*"), counted: a client's own guidance made inside
 * its presentation scope is kept as its slot's active mission (players/missions/mission_owners.h, 'active'). */
static volatile LONG64 script_rng_guidance_frames;
/* Optional read-only observer of every scope entered (diagnostics/census/border_census.h; NULL by default): the frame, its source and the
 * event record's address (0: no event). */
static void (*script_rng_watch)(const script_rng_frame *f, unsigned source, uintptr_t record);
/* Returns 1 when a frame was pushed (script_rng_leave must run), 0 for an untouched pass-through. rng is the
 * executing thread's TLS word. */
static int script_rng_enter(script_rng_frame *f, unsigned source, void *object, void *program, uint64_t begin,
                            uint64_t end, unsigned mode, uint64_t *rng) {
    if (!InterlockedCompareExchange(&script_rng_active, 0, 0) || !stats.active || source < SR_EXEC ||
        source >= SR_SOURCES) {
        return 0;
    }
    if (boot_phase != 3 &&
        !(boot_phase == 2 && boot_mode && !stats.issued && (script_rng_mask & SCRIPT_RNG_BOOT))) {
        return 0;
    }
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&script_rng_threads);
        return 0;
    }
    uint64_t start = script_rng_tsc();
    script_rng_frame *parent = script_rng_current;
    if (!rng || (parent && parent->depth >= SCRIPT_RNG_DEPTH)) {
        InterlockedIncrement64(&script_rng_failures);
        script_rng_spent(start);
        return 0;
    }
    DWORD error = GetLastError();
    memset(f, 0, sizeof(*f));
    f->parent = parent;
    f->depth = parent ? parent->depth + 1 : 1;
    f->source = source;
    f->tick = stats.issued;
    script_rng_roll(f->tick);
    ++script_rng_sources[source];
    ++script_rng_now.entries;
    ++script_rng_now.src[source];
    if (f->depth > script_rng_depth_max) {
        script_rng_depth_max = f->depth;
    }
    script_rng_frame *owner = parent ? parent->owner : NULL;
    uintptr_t record = 0;
    unsigned why = script_rng_locate(source, object, &f->id, &record);
    if (owner && !why && f->id.local == owner->id.local) {
        f->state = SR_SAME;
        ++script_rng_same;
        const int ring = script_rng_draw_ring && source == SR_RANGE;
        if (ring || (script_rng_rows &&
                     (script_rng_options & SCRIPT_RNG_OPT_TRACE))) { /* its row names the owner's scope */
            f->id.owner = owner->id.owner;
            f->id.stream = owner->id.stream;
            memcpy(f->id.name, owner->id.name, sizeof(f->id.name));
        }
        if (ring) { /* which handler of the script: first instruction, the one behind its last; no key */
            f->id.detail = begin << 32 | (uint32_t)end;
        }
    } else {
        if (!why) {
            why = script_rng_resolve(source, object, program, begin, end, mode, record, &f->id);
        }
        if (why == SR_UNMAPPED && (script_rng_options & SCRIPT_RNG_OPT_UNMAPPED)) {
            f->id.owner = SCRIPT_RNG_UNMAPPED_OWNER;
            f->why = SR_UNMAPPED;
            why = SR_OK;
            ++script_rng_unmapped_keyed;
        }
        if (!why && !(f->ordinal = script_rng_ordinal(f->id.owner, f->id.stream, f->id.detail))) {
            ++script_rng_table_full;
            why = SR_REASONS;
        }
        if (why) {
            /* Masked kinds are transparent by configuration, not missing identity. */
            if (why < SR_REASONS) {
                ++script_rng_why[why];
            }
            f->state = owner ? SR_NESTED_UNKEYED : SR_UNKEYED;
            f->why = why;
            if (why != SR_MASKED) {
                if (owner) {
                    ++script_rng_nested_unkeyed;
                } else {
                    ++script_rng_unkeyed;
                    ++script_rng_now.unkeyed;
                }
            }
            /* Option 1: a census join key for the natural row, in its own domain; never written. */
            if (f->state == SR_UNKEYED && why != SR_MASKED && (script_rng_options & SCRIPT_RNG_OPT_NATURAL)) {
                f->id.owner = SCRIPT_RNG_UNMAPPED_OWNER;
                f->ordinal = script_rng_ordinal(f->id.owner ^ SCRIPT_RNG_UNKEYED_DOMAIN, f->id.stream,
                                                f->id.detail);
                f->key = lockstep_seed(SCRIPT_RNG_UNKEYED_DOMAIN + source, f->tick, f->id.owner, f->id.stream,
                                       f->ordinal, f->id.detail);
            }
        } else {
            if (owner) {
                f->state = SR_CHILD;
                f->parent_key = owner->key;
                ++script_rng_child;
            } else {
                f->state = SR_OUTER;
                ++script_rng_outer;
            }
            if (f->id.created) {
                ++script_rng_created;
            }
            f->key = script_rng_key(source, f->tick, f->id.owner, f->id.stream, f->ordinal, f->id.detail);
        }
    }
    f->owner = f->state == SR_OUTER || f->state == SR_CHILD ? f : owner;
    if (f->id.kind == SCRIPT_RNG_MD && !strncmp(f->id.name, "Guidance.", 9)) {
        InterlockedIncrement64(&script_rng_guidance_frames);
    }
    if (script_rng_rows && (script_rng_options & SCRIPT_RNG_OPT_TRACE) &&
        (source == SR_EXEC || source == SR_RANGE) && object) {
        f->exec = (uintptr_t)object;
        if (!script_rng_read((unsigned char *)object + 0x18, &f->pc_begin, 8)) {
            f->pc_begin = UINT64_MAX;
        }
        if (source == SR_RANGE) {
            f->range_begin = begin;
            f->range_end = end;
        }
    }
    f->saved = *rng;
    if (f->owner == f && script_rng_mode == SCRIPT_RNG_KEY) {
        *rng = f->key;
        f->seeded = 1;
    }
    f->seed = *rng;
    script_rng_current = f;
    /* A nested scope of the same script (SR_SAME) is inside what its outer frame decided. */
    f->mpp_slot = source >= SR_CUE ? SCRIPT_RNG_MPP_ENTER(object)
                  : f->id.kind == SCRIPT_RNG_AI && f->id.local && f->state != SR_SAME
                          ? SCRIPT_RNG_MPP_AI_ENTER(f->id.local)
                          : 0u;
    if (script_rng_watch) {
        script_rng_watch(f, source, record);
    }
    SetLastError(error);
    script_rng_spent(start);
    return 1;
}
/* Always restores the caller's word for a seeded frame, including unwinding. */
static void script_rng_leave(script_rng_frame *f, int entered, uint64_t *rng, int abnormal) {
    if (!entered) {
        return;
    }
    if (f->mpp_slot) {
        DWORD error = GetLastError();
        SCRIPT_RNG_MPP_LEAVE(f->mpp_slot);
        f->mpp_slot = 0;
        SetLastError(error);
    }
    uint64_t start = script_rng_tsc(), exit = *rng;
    if (script_rng_current != f) {
        InterlockedIncrement64(&script_rng_failures);
    }
    if (f->seeded) {
        *rng = f->saved;
        ++script_rng_restores;
    }
    script_rng_current = f->parent;
    if (abnormal) {
        InterlockedIncrement64(&script_rng_failures);
    }
    if (f->exec && !script_rng_read((unsigned char *)f->exec + 0x18, &f->pc_end, 8)) {
        f->pc_end = UINT64_MAX;
    }
    if (f->owner == f) {
        script_rng_record(f, exit);
    } else if (f->state == SR_UNKEYED && f->why != SR_MASKED &&
               (script_rng_options & SCRIPT_RNG_OPT_NATURAL)) {
        script_rng_record_unkeyed(f, exit);
    } else if (f->state == SR_SAME) { /* evidence only, outside every tally */
        const int trace = script_rng_rows && (script_rng_options & SCRIPT_RNG_OPT_TRACE);
        if (trace || (script_rng_draw_ring && f->source == SR_RANGE)) {
            const uint32_t draws = script_rng_steps(f->seed, exit);
            if (trace || script_rng_ring_keeps(f, draws)) {
                script_rng_push(f, exit, draws);
            }
        }
    }
    script_rng_spent(start);
}

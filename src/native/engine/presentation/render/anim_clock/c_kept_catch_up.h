/* Anim clock, kept C: the catch-up before a due TriggerAnimationEvent (X4MP_ANIM_CATCH_UP=0: off). It stays C:
 * it calls X4's sample and load of a sequence and writes a sequence's start and cache (simulation state). The
 * C module includes it at this spot, the Rust module's shell at its end. */

/* On unless X4MP_ANIM_CATCH_UP=0 (animc_install reads it). */
static int animc_catch_up_on = 1;
/* U::TriggerAnimationEvent's vtable in this X4, set when the catch-up goes in. */
static uintptr_t animc_trigger_vt;

/* ---- Catch-up before a due TriggerAnimationEvent ---- */

/* A state that repeats itself (a ship at its dock) goes on only when somebody samples it: every picture on the
 * client that draws the ship, nobody on the others. The event's state is put behind what the running state has
 * left, or, when that is long over, begins at once (0x1165930); its listener hears of the end that much later,
 * and a ship that undocked asked for its new floor plan a step apart (28 Dec). So before such an event is
 * delivered every client samples each event-driven unit of the owner at the game time: each is then in its
 * clock state, with that state's start and registrations, on every client. Weapons, bays and production
 * modules are held in what a client draws (animc_held_class) and need none. Not covered: an event posted for
 * immediate delivery. */
/* An object's primary vtable as a 9.00 RVA, 0 none. Tests replace it. */
static uint32_t animc_class_native(const void *object) {
    uintptr_t vt = 0;
    if (!object || !read_local(object, &vt, 8) || vt < (uintptr_t)image || X4R(vt) >= 0x6fa9000u) {
        return 0;
    }
    return (uint32_t)(X4R(vt));
}
static uint32_t (*animc_class)(const void *object) = animc_class_native;
typedef void *(*animc_sample_fn)(void *sequence, double t);
typedef int (*animc_load_fn)(void *sequence);
static void (*animc_sample_test)(void *sequence, double t); /* tests: in place of X4's sample */
/* A sequence's queued stages: how many, where the first starts and the last ends (added up as the sample does),
 * and the last one's length. 0: none, or not to be read. */
typedef struct {
    int64_t count;
    double start, end;
    float last;
} animc_queued_t;
static int animc_queued(const unsigned char *sequence, animc_queued_t *q) {
    int64_t inline_mode = 0;
    unsigned char *const *stages = NULL;
    if (!read_local(sequence + 8, &q->start, 8) || !read_local(sequence + 0x38, &q->count, 8) ||
        !read_local(sequence + 0x30, &inline_mode, 8) || q->count < 1 || q->count > 64 ||
        !isfinite(q->start)) {
        return 0;
    }
    if (inline_mode == 4) {
        stages = (unsigned char *const *)(sequence + 0x10);
    } else if (!read_local(sequence + 0x10, &stages, 8) || !stages) {
        return 0;
    }
    q->end = q->start;
    for (int64_t i = 0; i < q->count; i++) {
        unsigned char *stage = NULL;
        if (!read_local(&stages[i], &stage, 8) || !stage || !read_local(stage + 0xa0, &q->last, 4) ||
            !(q->last > 0.0f)) {
            return 0;
        }
        q->end = (double)q->last + q->end;
    }
    return 1;
}
/* The transition a state takes at once when its stages are over: its first without triggers, as Attach
 * (0x116a060) finds it. The others only register the unit's face, which a state that repeats itself keeps. */
static const unsigned char *animc_at_once(const unsigned char *state) {
    const unsigned char *first = NULL, *last = NULL;
    if (!read_local(state + ANIMC_STATE_TRANSITIONS, &first, 8) ||
        !read_local(state + ANIMC_STATE_TRANSITIONS + 8, &last, 8) || last < first ||
        (size_t)(last - first) % ANIMC_TRANSITION || (size_t)(last - first) / ANIMC_TRANSITION > 256) {
        return NULL;
    }
    for (const unsigned char *at = first; at < last; at += ANIMC_TRANSITION) {
        uintptr_t triggers[2] = {0, 0};
        if (!read_local(at + ANIMC_TRANSITION_TRIGGERS, triggers, 16)) {
            return NULL;
        }
        if (triggers[0] == triggers[1]) {
            return at;
        }
    }
    return NULL;
}
/* Self-loop fast-forward: a unit whose state goes on to itself at once, without a draw and with nobody waiting
 * for it, only repeats that state. The iterations wholly before t are skipped by the same additions the sample
 * makes, and the cached stage is dropped as the stage queue does. The result is the same double on every
 * client; anything unusual is left to X4. */
static void animc_fast_forward(unsigned char *sequence, void *unit, double t) {
    unsigned char *cur = NULL, *next = NULL;
    int32_t pick[2] = {0, 0};
    animc_queued_t q = {0};
    if (!read_local((unsigned char *)unit + 0x28, &cur, 8) || !cur ||
        !read_local((unsigned char *)unit + ANIMC_UNIT_NEXT, &next, 8) || next != cur) {
        return;
    }
    if (animc_waits_for_next(unit)) {
        return;
    }
    const unsigned char *const again = animc_at_once(cur);
    if (!again || !read_local(again + 0x40, pick, 8) ||
        (!(pick[0] >= 0 && pick[0] <= 2) && pick[1] > 1)) {
        return; /* a weighted pick that draws */
    }
    if (!animc_queued(sequence, &q) || q.count != 1) {
        return; /* its iterations are one stage long; what is queued before it plays once */
    }
    uint64_t n = 0;
    double s = q.start;
    for (;;) {
        const double e = (double)q.last + s;
        if (!(e <= t) || !(e > s)) {
            break;
        }
        s = e;
        if (++n >= 10000000u) {
            return;
        }
    }
    if (n < 2) {
        return; /* one step: as natively */
    }
    const double cached = -1.0;
    const uint64_t zero = 0;
    memcpy(sequence + 8, &s, 8);
    memcpy(sequence + ANIMC_SEQ_CACHED_TIME, &cached, 8);
    memcpy(sequence + 0x70, &zero, 8);
    InterlockedIncrement64(&animc_forwarded);
    InterlockedExchangeAdd64(&animc_loops_skipped, (LONG64)n);
}
/* One vector of sequences {begin, end} (0x90 bytes each): each event-driven SequenceControlUnit sampled at t.
 * */
static void animc_catch_up_vector(const unsigned char *at, double t) {
    unsigned char *begin = NULL, *end = NULL;
    if (!read_local(at, &begin, 8) || !read_local(at + 8, &end, 8) || !begin || end <= begin ||
        (size_t)(end - begin) % ANIMC_SEQUENCE || (size_t)(end - begin) / ANIMC_SEQUENCE > 256) {
        return;
    }
    for (unsigned char *sequence = begin; sequence < end; sequence += ANIMC_SEQUENCE) {
        void *unit = NULL;
        unsigned char *asset = NULL, loaded = 0;
        if (!read_local(sequence + ANIMC_SEQ_UNIT, &unit, 8) || !unit || animc_class(unit) != ANIMC_UNIT_VT) {
            continue;
        }
        animc_definition_t spare, *d = animc_definition_entry(unit, &spare);
        if (!d || !d->takes) {
            continue;
        }
        if (animc_sample_test) {
            animc_sample_test(sequence, t);
            InterlockedIncrement64(&animc_caught);
            continue;
        }
        if (!read_local(sequence + ANIMC_SEQ_ASSET, &asset, 8) || !asset ||
            !read_local(asset + 0x130, &loaded, 1)) {
            continue;
        }
        if (!loaded) {
            ((animc_load_fn)(void *)(X4P(ANIMC_SEQ_LOAD)))(sequence);
        }
        /* what is queued plays out first, X4's own step at its end; if the state it goes on to repeats itself,
         * the repeats are skipped, not walked one by one */
        animc_queued_t q = {0};
        for (unsigned i = 0; i < ANIMC_CATCH_UP_STEPS && animc_queued(sequence, &q) && q.end <= t; i++) {
            ((animc_sample_fn)(void *)(X4P(ANIMC_SAMPLE)))(sequence, q.end);
            animc_fast_forward(sequence, unit, t);
        }
        ((animc_sample_fn)(void *)(X4P(ANIMC_SAMPLE)))(sequence, t);
        InterlockedIncrement64(&animc_caught);
    }
}
/* The catch-up of one owner, before its due event. */
static void animc_catch_up(void *source, void *event) {
    uintptr_t vt = 0;
    if (!event || !read_local(event, &vt, 8) || vt != animc_trigger_vt) {
        return; /* nearly every event */
    }
    if (!animc_installed || animc_local_rule != 3 || !source || !stats.issued || animc_context() ||
        animc_held_class(animc_class(source))) {
        return;
    }
    unsigned char *animations = NULL, *sets = NULL, *sets_end = NULL;
    if (!read_local((unsigned char *)source + ANIMC_SEQUENCES, &animations, 8) || !animations) {
        return;
    }
    double *now = animc_now();
    if (!now) {
        return;
    }
    const double t = *now;
    InterlockedIncrement64(&animc_catchups);
    animc_catch_up_vector(animations, t); /* the component's own sequences (Positional::vfunc622) */
    /* its parts' animation sets that are on: two sequences each, the lights' colour and intensity */
    if (!read_local(animations + ANIMC_SETS, &sets, 8) ||
        !read_local(animations + ANIMC_SETS + 8, &sets_end, 8) || !sets || sets_end <= sets ||
        (size_t)(sets_end - sets) % ANIMC_SET || (size_t)(sets_end - sets) / ANIMC_SET > 256) {
        return;
    }
    for (unsigned char *set = sets; set < sets_end; set += ANIMC_SET) {
        unsigned char on = 0;
        if (!read_local(set + 0x30, &on, 1) || !(on & 1)) {
            continue;
        }
        animc_catch_up_vector(set, t);
        animc_catch_up_vector(set + 0x18, t);
    }
}

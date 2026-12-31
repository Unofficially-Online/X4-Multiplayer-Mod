/* Anim clock, kept C part: the stubs' targets. The advance, with its held samples' rows, and the keyed
 * picks of a next state, with the thread's and the simulation's game time. It stays C: X4 calls the
 * advance and the picks through the stubs on every sampler thread and they decide a simulated part's next
 * state (a fault desyncs); each sets the thread's time or random word around X4's call in a __try/__finally,
 * and the thread's time is read from the TEB. The C module includes it at this spot, the Rust module's shell
 * at its end (presentation/render/anim_clock/rust.h). */

/* ---- The thread's and the simulation's game time ---- */

/* The thread's game time; NULL before X4 set the thread up. Tests replace it. */
static double *animc_now_native(void) {
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    unsigned char *block = tls ? (unsigned char *)tls[0] : NULL;
    return block && block[0x10] ? (double *)(block + 0x300) : NULL;
}
static double *(*animc_now)(void) = animc_now_native;
/* The simulation's game time: the same on every client at a tick, whatever thread asks. Tests replace it. */
static double animc_game_native(void) {
    return *(volatile double *)(X4P(GAME_RVA));
}
static double (*animc_game)(void) = animc_game_native;
/* presentation/render/render_shots.h: the registry's object of a live runtime ID */
static unsigned char *rshot_live(uint64_t id);

/* ---- Held samples' rows ---- */

/* The recent (unit, end) pairs under the hold lock (arming makes the lock); any sampler thread. */
static struct {
    void *unit;
    uint64_t end_bits;
} animc_hold_recent[ANIMC_HOLD_RECENT];
static unsigned animc_hold_next;
static CRITICAL_SECTION animc_hold_lock;
static volatile LONG animc_hold_lock_ready;

/* A held sample's ANIM_CLOCK_HOLD_ROW. Listeners are read only when they wait. */
static void animc_hold_note(void *unit, uint64_t fn, uint64_t end_bits, unsigned kind, unsigned context) {
    if (!animc_hold_ring || !unit || fn != (uint64_t)(uintptr_t)(X4P(ANIMC_SEQ_SLOT6))) {
        return;
    }
    void **begin = NULL, **end = NULL;
    if (!read_local((unsigned char *)unit + ANIMC_UNIT_WAIT_BEGIN, &begin, 8) ||
        !read_local((unsigned char *)unit + ANIMC_UNIT_WAIT_END, &end, 8) || (begin == end && kind != 'e') ||
        end < begin) {
        return; /* 'e': an event-driven unit nobody waits on (rule 'events') */
    }
    if (InterlockedCompareExchange64(&animc_hold_rows, 0, 0) >= (LONG64)ANIMC_HOLD_RING ||
        !InterlockedCompareExchange(&animc_hold_lock_ready, 0, 0)) {
        return;
    }
    EnterCriticalSection(&animc_hold_lock);
    for (unsigned i = 0; i < ANIMC_HOLD_RECENT; i++) {
        if (animc_hold_recent[i].unit == unit && animc_hold_recent[i].end_bits == end_bits) {
            LeaveCriticalSection(&animc_hold_lock);
            return;
        }
    }
    animc_hold_recent[animc_hold_next].unit = unit;
    animc_hold_recent[animc_hold_next].end_bits = end_bits;
    animc_hold_next = (animc_hold_next + 1u) % ANIMC_HOLD_RECENT;
    LeaveCriticalSection(&animc_hold_lock);
    animc_hold_row r;
    memset(&r, 0, sizeof(r));
    r.tick = *(volatile uint64_t *)&stats.issued;
    r.kind = kind;
    r.context = context;
    r.end_bits = end_bits;
    unsigned char *timeline = NULL;
    if (read_local((unsigned char *)unit + 8, &timeline, 8) && timeline) {
        read_local(timeline + 0x58, &r.owner, 8);
    }
    r.count = (uint32_t)(end - begin);
    for (unsigned i = 0; i < 4 && begin + i < end; i++) {
        void *listener = NULL;
        uintptr_t vt = 0;
        if (read_local(begin + i, &listener, 8) && listener && read_local(listener, &vt, 8) &&
            vt >= (uintptr_t)image && vt < (uintptr_t)X4P(0x6fa9000u)) {
            r.classes[i] = (uint32_t)(X4R(vt));
        }
    }
    void *frames[24];
    const USHORT got = unwind_capture(0, 24, frames, NULL);
    for (USHORT i = 0, k = 0; i < got && k < 8; i++) {
        const uintptr_t f = (uintptr_t)frames[i];
        if (f >= (uintptr_t)image && f < (uintptr_t)X4P(0x6fa9000u)) {
            r.frames[k++] = (uint32_t)(X4R(f));
        }
    }
    const LONG64 at = InterlockedIncrement64(&animc_hold_rows) - 1;
    if (at < (LONG64)ANIMC_HOLD_RING) {
        animc_hold_ring[at] = r;
    }
}

/* ---- The advance: the stub's target ---- */

#include "core/own_trim.h"
/* One more: `plain` without the bus lock (X4MP_OWN_TRIM; thousands of calls a step). */
#define ANIMC_COUNT(n, plain) ((plain) ? (void)++(n) : (void)InterlockedIncrement64(&(n)))

/* The stub's target, on whatever thread samples: the unit's slot 6 with the thread's game time at the end of
 * the finished stages for the call. Returns the slot's answer. sequence: the sampled sequence. */
static uint64_t animc_advance(void *unit, unsigned char *sequence, uint64_t fn, uint64_t end_bits) {
    const animc_unit_fn next = (animc_unit_fn)(uintptr_t)fn;
    double end;
    memcpy(&end, &end_bits, 8);
    double *now = animc_installed ? animc_now() : NULL;
    const int plain = (x4_own_trim() & OWN_TRIM_COUNTS) != 0;
    ANIMC_COUNT(animc_calls, plain);
    if (!now || !isfinite(end)) {
        InterlockedIncrement64(&animc_native);
        return next(unit, 1, NULL);
    }
    /* X4 was about to call the unit's slot 6, which reads this word first. */
    if (animc_rest && fn == (uint64_t)(uintptr_t)(X4P(ANIMC_SEQ_SLOT6)) &&
        !*(void *volatile *)((unsigned char *)unit + ANIMC_UNIT_NEXT)) {
        ANIMC_COUNT(animc_rests, plain);
        animc_uncache(sequence);
        return 0;
    }
    /* A sampler ahead of the simulation (the render's display time, a prediction): the sequence is not over
     * yet for the simulation, so the sample shows its last stage. The first sample once the game time has
     * reached the end goes on, at the end. */
    const double game = animc_game();
    if (isfinite(game) && end > game) {
        InterlockedIncrement64(&animc_held);
        animc_uncache(sequence);
        animc_hold_note(unit, fn, end_bits, 'a', 0);
        return 0;
    }
    if (fight_guns.animation) {
        fight_guns.animation();
    }
    /* Listeners wait on it, or with rule 'events' its state machine takes events, and this is a client's own
     * sample: the simulation's sample goes on, on every client. */
    animc_definition_t *d = NULL;
    const int local = animc_local_hold(unit, fn, &d);
    if (local) {
        InterlockedIncrement64(&animc_local);
        if (local == 2) {
            InterlockedIncrement64(&animc_local_events);
            if (d) {
                InterlockedIncrement64(&d->holds);
            }
        }
        animc_uncache(sequence);
        if (animc_hold_ring) {
            animc_hold_note(unit, fn, end_bits, local == 2 ? 'e' : 'l', animc_context());
        }
        return 0;
    }
    const double saved = *now;
    if (end == saved) {
        InterlockedIncrement64(&animc_same);
        return next(unit, 1, NULL);
    }
    InterlockedIncrement64(end < saved ? &animc_earlier : &animc_later);
    unsigned char r = 0;
    __try {
        *now = end;
        r = next(unit, 1, NULL);
    } __finally {
        *now = saved;
    }
    return r;
}

/* ---- Keyed picks of a next state ---- */

static uint64_t (*animc_key_test)(uint64_t id, unsigned *klass); /* tests: in place of the world identities */
/* A unit's owner's portable key, and the sequence's index among the owner's sequences (0xffff: not found).
 * 0: no key. */
static uint64_t animc_unit_key(const void *unit, unsigned *klass, unsigned *index) {
    unsigned char *sequence = NULL, *object = NULL, *vec = NULL, *begin = NULL, *end = NULL;
    uint64_t id = 0;
    *klass = WORLD_KEY_NONE;
    *index = 0xffffu;
    if (!unit || !read_local((const unsigned char *)unit + 8, &sequence, 8) || !sequence ||
        !read_local(sequence + ANIMC_SEQ_OWNER, &id, 8) || !id) {
        return 0;
    }
    object = animc_owner_test ? animc_owner_test(id) : rshot_live(id);
    if (object && read_local(object + ANIMC_SEQUENCES, &vec, 8) && vec && read_local(vec, &begin, 8) &&
        read_local(vec + 8, &end, 8) && sequence >= begin && sequence < end &&
        (size_t)(sequence - begin) % ANIMC_SEQUENCE == 0) {
        *index = (unsigned)((size_t)(sequence - begin) / ANIMC_SEQUENCE);
    }
    return animc_key_test ? animc_key_test(id, klass) : world_identity_key(id, klass);
}
/* The weighted pick of a unit's next state, keyed wherever the step runs. For the call the thread's word is a
 * seed of the site, the owner's key, the sequence's index and the step's game time, then put back. So the
 * pick is the same on every client and no other draw of the thread moves. An owner without a portable key
 * draws natively. */
typedef void *(*animc_pick_fn)(void *targets);
static void *(*animc_pick_native_test)(void *targets); /* tests: in place of X4's pick */
static void *animc_pick(void *targets, void *unit, unsigned site) {
    const animc_pick_fn native = animc_pick_native_test ? (animc_pick_fn)animc_pick_native_test
                                                        : (animc_pick_fn)(void *)(X4P(ANIMC_PICK));
    InterlockedIncrement64(&animc_picks);
    unsigned klass, index;
    const uint64_t key = animc_unit_key(unit, &klass, &index);
    uint64_t *word = event_rng_word();
    double *now = animc_now();
    if (!key || klass == WORLD_KEY_NONE || !word || !now) {
        InterlockedIncrement64(&animc_picks_local);
        return native(targets);
    }
    uint64_t bits;
    memcpy(&bits, now, 8);
    const uint64_t saved = *word;
    void *r = NULL;
    __try {
        *word = lockstep_seed(ANIMC_PICK_DOMAIN, site, key, klass, index, bits);
        r = native(targets);
    } __finally {
        *word = saved;
    }
    return r;
}
/* ---- A state that is named begins now ---- */

#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/stages.rs: what `unit` has played to its end goes out of its list when it is the picked
 * state's own, so X4 goes on to that at once. */
void x4sown_state_named(uintptr_t unit, uintptr_t picked, uint32_t which, double now, unsigned (*draws)(void));
#else
static void x4sown_state_named(uintptr_t unit, uintptr_t picked, uint32_t which, double now,
                               unsigned (*draws)(void)) {
    (void)unit, (void)picked, (void)which, (void)now, (void)draws;
}
#endif
/* which, two bits: X4's second pick; a first one behind which X4 may pick once more. */
enum { ANIMC_PICKED_SECOND = 1, ANIMC_PICKS_AGAIN = 2 };
static void *animc_named(void *unit, void *picked, uint32_t which) {
    const double *const now = animc_installed ? animc_now() : NULL;
    if (now && isfinite(*now)) {
        x4sown_state_named((uintptr_t)unit, (uintptr_t)picked, which, *now, animc_context);
    }
    return picked;
}
/* The two pick calls' stubs. again: X4's own word that a second pick may follow the first. */
static void *animc_pick_a(void *targets, void *unit, uint32_t again) {
    return animc_named(unit, animc_pick(targets, unit, 1), again ? ANIMC_PICKS_AGAIN : 0u);
}
static void *animc_pick_b(void *targets, void *unit) {
    return animc_named(unit, animc_pick(targets, unit, 2), ANIMC_PICKED_SECOND);
}

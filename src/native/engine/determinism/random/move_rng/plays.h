/* Move RNG, part: plays outside a Move: the character map, waiting plays, the play note. */

/* ---- The character map ---- */

static void bclk_note_for(uint64_t npc, unsigned which, uint64_t motion, uint64_t value);
static double bclk_x4(unsigned which, void *self, uint64_t character, uint64_t motion);
/* The character a Move asks about names the body: asks inside an NPC's or a player's Move record
 * (character, that body's portable ID). A character asked about by two bodies is left out (ambiguous). */
static bclk_char_t bclk_chars[BCLK_CHARS];
static volatile LONG64 bclk_outside, bclk_ambiguous;
/* The character key as the motion's: the 24-bit index and the type byte (the rest is not the key's). */
static uint32_t bclk_char_key(uint64_t character) {
    return bclk_motion_key(character);
}

static void bclk_char_note(uint64_t character, uint64_t npc) {
    const uint32_t key = bclk_char_key(character);
    const unsigned first = (unsigned)lockstep_mix((uint64_t)key * 0x9e3779b97f4a7c15ULL) & (BCLK_CHARS - 1u);
    for (unsigned n = 0; n < 16; n++) {
        unsigned at = (first + n) & (BCLK_CHARS - 1u);
        if (bclk_chars[at].used && bclk_chars[at].character == key) {
            if (bclk_alt && bclk_chars[at].npc == bclk_alt) {
                bclk_chars[at].npc = npc; /* the same body, now with its portable ID */
            }
            if (bclk_chars[at].npc != npc && bclk_chars[at].npc != BCLK_AMBIGUOUS) {
                bclk_chars[at].npc = BCLK_AMBIGUOUS;
                InterlockedIncrement64(&bclk_ambiguous);
            }
            return;
        }
        if (!bclk_chars[at].used) {
            bclk_chars[at].used = 1;
            bclk_chars[at].character = key;
            bclk_chars[at].npc = npc;
            return;
        }
    }
}

static uint64_t bclk_char_npc(uint64_t character) {
    const uint32_t key = bclk_char_key(character);
    const unsigned first = (unsigned)lockstep_mix((uint64_t)key * 0x9e3779b97f4a7c15ULL) & (BCLK_CHARS - 1u);
    for (unsigned n = 0; n < 16; n++) {
        unsigned at = (first + n) & (BCLK_CHARS - 1u);
        if (!bclk_chars[at].used) {
            return 0;
        }
        if (bclk_chars[at].character == key) {
            return bclk_chars[at].npc == BCLK_AMBIGUOUS ? 0 : bclk_chars[at].npc;
        }
    }
    return 0;
}

/* No longer asked by bclk_played (an outside play waits for its body, bclk_pending); kept for its tests.
 * The body a play belongs to: the Move's own, or (sim: in the simulation's own scope, outside any Move)
 * the body whose Move asked about the character. 0: none. */
__attribute__((unused)) static uint64_t bclk_play_npc(uint64_t character, int sim, int *outside) {
    *outside = 0;
    if (bclk_inside) {
        return bclk_npc;
    }
    if (!sim) {
        return 0;
    }
    const uint64_t npc = bclk_char_npc(character);
    *outside = npc != 0;
    return npc;
}

/* ---- Waiting plays ---- */

/* A play outside every body's Move waits here with the simulation's time of the play and X4's whole length
 * at that moment. The first ask about that character and motion inside a body's Move (the same Move on
 * every client: the simulation's order) takes it as that body's play. A play waits at most
 * BCLK_PENDING_TICKS steps. Not in the join package: a joiner that loads in between observes instead. */
static bclk_pending_t bclk_pending[BCLK_PENDING];
static volatile LONG64 bclk_pending_taken, bclk_pending_expired;
static void bclk_pending_add(uint64_t character, uint64_t motion, double start, double whole) {
    bclk_pending_t *slot = NULL, *oldest = NULL;
    for (unsigned i = 0; i < BCLK_PENDING; i++) {
        bclk_pending_t *p = &bclk_pending[i];
        if (p->used && stats.issued > p->tick + BCLK_PENDING_TICKS) {
            p->used = 0;
            InterlockedIncrement64(&bclk_pending_expired);
        }
        if (!p->used) {
            if (!slot) {
                slot = p;
            }
        } else if (!oldest || p->tick < oldest->tick) {
            oldest = p;
        }
    }
    if (!slot) {
        slot = oldest;
        InterlockedIncrement64(&bclk_pending_expired);
    }
    *slot = (bclk_pending_t){
            bclk_char_key(character), bclk_motion_key(motion), 1, stats.issued, start, whole};
}

/* An ask inside a body's Move: the oldest waiting play of that character and motion becomes this body's. */
static void bclk_adopt(uint64_t character, uint64_t motion) {
    if (!bclk_inside || !bclk_npc || GetCurrentThreadId() != ui_thread ||
        !InterlockedCompareExchange(&bclk_clock_on, 0, 0)) {
        return;
    }
    const uint32_t c = bclk_char_key(character), m = bclk_motion_key(motion);
    bclk_pending_t *found = NULL;
    for (unsigned i = 0; i < BCLK_PENDING; i++) {
        bclk_pending_t *p = &bclk_pending[i];
        if (!p->used || p->character != c || p->motion != m) {
            continue;
        }
        if (stats.issued > p->tick + BCLK_PENDING_TICKS) {
            p->used = 0;
            InterlockedIncrement64(&bclk_pending_expired);
            continue;
        }
        if (!found || p->tick < found->tick) {
            found = p;
        }
    }
    if (!found) {
        return;
    }
    bclk_carry_end(bclk_npc);
    bclk_entry_t *e = bclk_entry(bclk_npc, m, 1);
    e->start = found->start;
    e->whole = found->whole;
    e->over_tick = 0;
    e->observed = 0;
    e->seen = 0;
    if (e->whole > 0.0) {
        InterlockedIncrement64(&bclk_noted);
    }
    found->used = 0;
    InterlockedIncrement64(&bclk_pending_taken);
}

/* ---- The play note ---- */

/* character_play, after X4's play (vfunc 17) answered: character and motion as the play got them; sim: the
 * play ran in the simulation's own scope. Inside a body's Move it is that body's; outside, in the
 * simulation's scope, it waits for its body's next ask. */
static void bclk_played(void *self, uint64_t character, uint64_t motion, int started, int sim) {
    if (!InterlockedCompareExchange(&bclk_clock_on, 0, 0) || GetCurrentThreadId() != ui_thread) {
        return;
    }
    if (!bclk_inside) {
        if (!sim) {
            return;
        }
        InterlockedIncrement64(&bclk_plays);
        InterlockedIncrement64(&bclk_outside);
        double now = 0, whole = -1;
        if (started && bclk_now(&now)) {
            const double remaining = bclk_x4(1, self, character, motion),
                         elapsed = bclk_x4(2, self, character, motion);
            if (remaining > 0.0 && elapsed >= 0.0 && isfinite(remaining) && isfinite(elapsed)) {
                whole = remaining + elapsed;
            }
        }
        bclk_pending_add(character, motion, now,
                         whole); /* whole -1: a play without a control, X4's answers (as inside) */
        return;
    }
    const uint64_t npc = bclk_npc;
    if (!npc) {
        return;
    }
    InterlockedIncrement64(&bclk_plays);
    if ((npc & ~BCLK_RUNTIME_MASK) == BCLK_RUNTIME_TAG) {
        InterlockedIncrement64(&bclk_runtime_plays);
    }
    bclk_carry_end(npc);
    bclk_entry_t *e = bclk_entry(npc, bclk_motion_key(motion), 1);
    double now = 0;
    e->whole = -1;
    e->over_tick = 0;
    e->observed = 0;
    if (!started || !bclk_now(&now)) {
        return;
    }
    const double remaining = bclk_x4(1, self, character, motion);
    const double elapsed = bclk_x4(2, self, character, motion);
    {
        uint64_t bits;
        memcpy(&bits, &remaining, 8);
        bclk_note_for(npc, 3, motion, bits);
        memcpy(&bits, &elapsed, 8);
        bclk_note_for(npc, 4, motion, bits);
    } /* rows: X4's answers at the play */
    if (!(remaining > 0.0) || !(elapsed >= 0.0) || !isfinite(remaining) || !isfinite(elapsed)) {
        return; /* no control yet: X4's answers */
    }
    e->start = now;
    e->whole = remaining + elapsed;
    InterlockedIncrement64(&bclk_noted);
}

/* Move RNG, part: the body clock's sites and rows, its notes, and bodies without a portable ID. */

/* ---- Sites and rows ---- */

/* Diagnostic rows (native_gate_body_clock_rows): what BodyClass::Move is told about a body's running
 * animation. Its three questions to the character animation system (still active, remaining time, elapsed
 * time) go through wrappers that pass through and row each answer while an NPC's Move runs on the
 * simulation thread. Two clients' rows of one person and tick tell whether the answers part. */
static bclk_row_t *bclk_ring;
static volatile LONG64 bclk_cursor;
static volatile LONG bclk_on;
static int bclk_installed;
static const unsigned bclk_targets[3] = {0x129ff00u, 0x129fff0u, 0x12a0060u};
static const char *const bclk_shas[3] = {/* the first 0x20 bytes of each */
                                         "797e08026fa3c0168f909f5fb9d9b39c927f6c401a3f48974278decc9577490f",
                                         "75989b5e2a01efea0bffc4c3597feb3b5dff4d56795488b27fedabe135e21e9e",
                                         "75989b5e2a01efea0bffc4c3597feb3b5dff4d56795488b27fedabe135e21e9e"};

/* ---- Notes ---- */

/* The clock (native_gate_body_clock): when a body's Move starts an animation (character_play tells the play),
 * the gate notes the thread's game time and the animation's whole length as X4 answers it then. Inside that
 * body's Move the three answers then come from the simulation's time: elapsed = now - start, remaining =
 * whole - elapsed (not below 0), active = elapsed < whole. From the tick after the animation is over by this
 * clock the note is spent and X4 answers again. Without a noted play X4's answers pass through. */
static bclk_entry_t bclk_entries[BCLK_ENTRIES];
static volatile LONG bclk_clock_on;
static volatile LONG64 bclk_plays, bclk_noted, bclk_answers;
static double (*bclk_now_override)(void); /* tests only */
static uint32_t bclk_motion_key(uint64_t motion) {
    return (uint32_t)(motion & 0xffffffu) | ((uint32_t)(motion >> 32 & 0xffu) << 24);
}

static int bclk_now(double *now) {
    if (bclk_now_override) {
        *now = bclk_now_override();
        return 1;
    }
    uint64_t *word = actor_all_tls_rng();
    if (!word) {
        return 0;
    }
    memcpy(now, (unsigned char *)word - 0x18, 8); /* the thread's game time, beside its RNG word */
    return isfinite(*now);
}

static bclk_entry_t *bclk_entry(uint64_t id, uint32_t motion, int make) {
    const unsigned first =
            (unsigned)lockstep_mix(id ^ ((uint64_t)motion * 0x9e3779b97f4a7c15ULL)) & (BCLK_ENTRIES - 1u);
    bclk_entry_t *oldest = NULL;
    for (unsigned n = 0; n < 16; n++) {
        bclk_entry_t *e = &bclk_entries[(first + n) & (BCLK_ENTRIES - 1u)];
        if (e->used && e->id == id && e->motion == motion) {
            return e;
        }
        if (make && (!oldest || !e->used || (oldest->used && e->start < oldest->start))) {
            oldest = e;
        }
    }
    if (!make) {
        return NULL;
    }
    oldest->id = id;
    oldest->motion = motion;
    oldest->used = 1;
    oldest->start = 0;
    oldest->whole = -1;
    oldest->over_tick = 0;
    oldest->observed = 0;
    oldest->carried = 0;
    oldest->seen = 0;
    return oldest;
}

/* ---- Bodies without a portable ID ---- */

/* Such a body's Move keys the clock by its runtime ID (BCLK_RUNTIME_TAG | the ID; runtime IDs are the same
 * on every client), so its first play is noted. In its later Moves, with a portable ID, a note held under
 * the runtime key is moved to the portable ID. */
static volatile LONG64 bclk_runtime_plays, bclk_rekeyed;
static bclk_entry_t *bclk_find(uint64_t npc, uint32_t motion) {
    bclk_entry_t *e = bclk_entry(npc, motion, 0);
    if (e || !bclk_alt || bclk_alt == npc) {
        return e;
    }
    bclk_entry_t *old = bclk_entry(bclk_alt, motion, 0);
    if (!old) {
        return NULL;
    }
    const bclk_entry_t copy = *old;
    old->used = 0;
    e = bclk_entry(npc, motion, 1);
    *e = copy;
    e->id = npc;
    e->used = 1;
    InterlockedIncrement64(&bclk_rekeyed);
    return e;
}

/* ---- Notes a join brought ---- */

/* 1 from an admission until no brought note runs any more; brought notes given to this PC's clips so far. */
static int bclk_carried_left;
static volatile LONG64 bclk_carried_taken;

/* A new play of the person: its brought notes are the session's past and go; their numbers mean other clips
 * here. */
static void bclk_carry_end(uint64_t npc) {
    if (!bclk_carried_left) {
        return;
    }
    for (unsigned i = 0; i < BCLK_ENTRIES; i++) {
        bclk_entry_t *e = &bclk_entries[i];
        if (e->used && e->carried && (e->id == npc || (bclk_alt && e->id == bclk_alt))) {
            e->used = 0;
        }
    }
}

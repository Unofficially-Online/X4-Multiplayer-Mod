#include "presentation/render/character_play/c_shared_play.h"

static uint32_t cplay_caller_ordinal(uint64_t caller) {
    for (unsigned i = 0; i < cplay_caller_count; i++) {
        if (cplay_callers[i].caller == caller) {
            return cplay_callers[i].count++;
        }
    }
    if (cplay_caller_count == CPLAY_PAIRS) {
        return 0x80000000u | (uint32_t)cplay_frame_calls; /* counted with the pairs' overflow */
    }
    cplay_callers[cplay_caller_count].caller = caller;
    cplay_callers[cplay_caller_count].count = 1;
    ++cplay_caller_count;
    return 0;
}
/* How many calls with this character and motion came before in this tick: the row's pair ordinal. */
static uint32_t cplay_pair(uint64_t character, uint64_t motion) {
    for (unsigned i = 0; i < cplay_pair_count; i++) {
        if (cplay_pairs[i].character == character && cplay_pairs[i].motion == motion) {
            return cplay_pairs[i].count++;
        }
    }
    if (cplay_pair_count == CPLAY_PAIRS) {
        ++cplay_overflow;
        return 0x80000000u | (uint32_t)cplay_frame_calls;
    }
    cplay_pairs[cplay_pair_count].character = character;
    cplay_pairs[cplay_pair_count].motion = motion;
    cplay_pairs[cplay_pair_count].count = 1;
    ++cplay_pair_count;
    return 0;
}
#define CPLAY_ORIGINAL                                                                               \
    original(self, character, motion, x->a[0], x->a[1], x->a[2], x->a[3], x->a[4], x->a[5], x->a[6], \
             x->a[7], x->a[8])
/* Testable core: the original, the loader and the calling thread's word as arguments. */
static uint64_t cplay_execute(cplay_fn original, const sorder_loader *loader, uint64_t *word, void *self,
                              uint64_t character, uint64_t motion, const cplay_args *x, unsigned timeout_ms) {
    if (!cplay_live()) {
        if (GetCurrentThreadId() != ui_thread) {
            InterlockedIncrement64(&cplay_foreign);
        } else {
            ++cplay_native;
        }
        return CPLAY_ORIGINAL;
    }
    if (!word) {
        cplay_fail("word");
        return CPLAY_ORIGINAL;
    }
    if (cplay_tick != stats.issued) {
        cplay_tick = stats.issued;
        cplay_frame_calls = 0;
        cplay_pair_count = 0;
        cplay_caller_count = 0;
    }
    cplay_row r;
    memset(&r, 0, sizeof(r));
    r.tick = stats.issued;
    r.character = character;
    r.motion = motion;
    r.mode = (uint8_t)cplay_mode;
    const int level = cplay_asker_level();
    r.level = (int8_t)level;
    r.npc = cplay_asker_id();
    if (cplay_mode == CPLAY_SYNC && cplay_level_far(level)) {
        /* far from every player: declined on every client, nothing run */
        r.ordinal = (uint32_t)cplay_frame_calls;
        r.result = 4;
        ++cplay_calls;
        ++cplay_frame_calls;
        ++cplay_near_masked_plays;
        ++cplay_declined;
        bclk_played(self, character, motion, 0, 1);
        LONG64 at = InterlockedIncrement64(&cplay_rows) - 1;
        cplay_ring[(uint64_t)at % CPLAY_RING] = r;
        return 0;
    }
    r.ordinal = (uint32_t)cplay_frame_calls;
    r.pair = cplay_pair(character, motion);
    ++cplay_calls;
    ++cplay_frame_calls;
    const uint64_t keys[2] = {character, motion};
    for (unsigned i = 0; i < 2; i++) {
        int state = cplay_residency(loader, keys[i]);
        if (state < 0) {
            cplay_fail("asset_entry");
            return CPLAY_ORIGINAL;
        }
        r.before[i] = (uint8_t)state;
        if (state == CPLAY_RESIDENT) {
            ++cplay_resident;
        } else if (state == CPLAY_ABSENT) {
            ++cplay_absent;
        } else {
            ++cplay_invalid;
        }
        if (state == CPLAY_ABSENT && cplay_mode == CPLAY_SYNC && !cplay_noload) {
            uint32_t us = 0;
            /* with the near rule only the motions are kept alive */
            int got = cplay_load(loader, keys[i], timeout_ms, &us, i == 1 || !cplay_near);
            r.load_us += us;
            r.loaded[i] = got > 0 ? 1 : 2;
            if (got < 0) {
                /* the gate stops at the tick check; its row says who asked and for which file */
                r.result = 3;
                LONG64 at = InterlockedIncrement64(&cplay_rows) - 1;
                cplay_ring[(uint64_t)at % CPLAY_RING] = r;
                return CPLAY_ORIGINAL;
            }
        }
    }
    const int keyed = cplay_mode == CPLAY_SYNC;
    r.caller = *word;
    if (keyed) {
        r.seed = lockstep_seed(CPLAY_DOMAIN, r.tick, r.caller, 0, cplay_caller_ordinal(r.caller), 0);
        ++cplay_keyed;
    }
    volatile uint64_t result = 0;
    __try {
        if (keyed) {
            *word = r.seed;
        }
        result = CPLAY_ORIGINAL;
    } __finally {
        DWORD error = GetLastError();
        r.exit = *word;
        if (keyed) {
            *word = r.caller;
        }
        if (AbnormalTermination()) {
            cplay_fail("exception");
        }
        SetLastError(error);
    }
    r.result = (uint8_t)(result & 0xffu);
    if (!r.result) {
        ++cplay_declined;
    }
    /* move_rng's animation clock of the station people; a play outside a body's Move counts when it is the
     * simulation's own */
    bclk_played(self, character, motion, r.result != 0, bclk_inside || view_ui_scope() == VIEW_UI_NONE);
    r.draws = script_rng_steps(keyed ? r.seed : r.caller, r.exit);
    if (r.draws == UINT32_MAX) {
        ++cplay_uncounted;
    } else {
        cplay_draws += r.draws;
    }
    LONG64 at = InterlockedIncrement64(&cplay_rows) - 1;
    cplay_ring[(uint64_t)at % CPLAY_RING] = r;
    return result;
}
#undef CPLAY_ORIGINAL
/* Slot 17, through its vtable entry. */
static uint64_t cplay_play(void *self, uint64_t character, uint64_t motion, uint64_t a4, uint64_t a5,
                           uint64_t a6, uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11,
                           uint64_t a12) {
    const cplay_args x = {{a4, a5, a6, a7, a8, a9, a10, a11, a12}};
    const sorder_loader loader = sorder_native_loader();
    return cplay_execute((cplay_fn)(void *)(X4P(CPLAY_PLAY)), &loader, interrupt_rng(), self, character,
                         motion, &x, CPLAY_WAIT_MS);
}

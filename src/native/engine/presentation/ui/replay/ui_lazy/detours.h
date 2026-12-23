/* UI lazy, part: the five detours X4 calls in place of its lazy updates.
 * A UI query is skipped ('block', 'key'). In 'key' the simulation's cargo, trade and unit updates run
 * with the RNG word keyed per container. */

/* ---- The detours: skip, or run keyed ---- */

/* The units filter's class vtable RVA, for the rows: 0 none, ffffffff not in the image. */
static uint64_t ul_filter_class(const void *filter) {
    void *vt = NULL;
    if (!filter) {
        return 0;
    }
    if (!read_local(filter, &vt, 8)) {
        return 0xffffffffu;
    }
    return ul_rva(vt);
}
/* 'key': the TLS word to seed for a call that ran past ul_ui_query (NULL: run as is). */
static uint64_t *ul_key_word(unsigned target, const void *container, uint64_t bits, uint64_t *seed) {
    if (ul_mode != UL_KEY || !(stats.active && boot_phase == 3) || GetCurrentThreadId() != ui_thread) {
        return NULL;
    }
    uint64_t runtime = 0, key = 0;
    unsigned klass = WORLD_KEY_NONE;
    if (container && read_local((const unsigned char *)container + 8, &runtime, 8) && runtime) {
        key = world_identity_key(runtime, &klass);
    }
    uint64_t *word = key ? (ul_tls_word_fn ? ul_tls_word_fn : actor_all_tls_rng)() : NULL;
    if (!word) {
        ++ul_unkeyed;
        return NULL;
    }
    ++ul_keyed[target];
    *seed = target == UL_CARGO ? lockstep_seed(UL_KEY_DOMAIN, bits, key, 0, 0, 0)
                               : lockstep_seed(UL_KEY_DOMAIN, stats.issued, key, target,
                                               ul_state_of(target, container), 0);
    return word;
}
/* Target i's trampoline: X4's stolen bytes, then the jump back. */
static unsigned char *ul_trampoline(unsigned i) {
    return ul_page + UL_STUB * i;
}
static void ul_cargo(void *container, double now, uint64_t force) {
    uint64_t bits, seed = 0;
    memcpy(&bits, &now, 8);
    const uint64_t replayed_before = ul_replayed;
    if (ul_ui_query(UL_CARGO, container, bits, force & 0xff)) {
        return;
    }
    const int in_step = ul_replayed != replayed_before;
    if (in_step) {
        ++ul_replayed_depth;
    }
    uint64_t *word = ul_key_word(UL_CARGO, container, bits, &seed);
    uint64_t saved = 0;
    if (word) {
        saved = *word;
        *word = seed;
    }
    __try {
        ((ul_cargo_fn)(void *)ul_trampoline(UL_CARGO))(container, now, force);
    } __finally {
        if (word) {
            *word = saved;
        }
        if (in_step) {
            --ul_replayed_depth;
        }
    }
}
static uint64_t ul_trade(void *container, uint64_t force, uint64_t a3, uint64_t a4) {
    const uint64_t replayed_before = ul_replayed;
    if (ul_ui_query(UL_TRADE, container, force & 0xff, a3 & 0xff)) {
        return 0;
    }
    const int in_step = ul_replayed != replayed_before;
    if (in_step) {
        ++ul_replayed_depth;
    }
    uint64_t seed = 0, *word = ul_key_word(UL_TRADE, container, 0, &seed);
    uint64_t saved = 0, result = 0;
    if (word) {
        saved = *word;
        *word = seed;
    }
    __try {
        result = ((ul_trade_fn)(void *)ul_trampoline(UL_TRADE))(container, force, a3, a4);
    } __finally {
        if (word) {
            *word = saved;
        }
        if (in_step) {
            --ul_replayed_depth;
        }
    }
    return result;
}
#include "x4/ui_lazy/units.h"
static uint64_t ul_units(void *container, void *filter, uint64_t flag) {
    const uint64_t replayed_before = ul_replayed;
    if (ul_ui_query(UL_UNITS, container, ul_filter_class(filter), flag & 0xff)) {
        return ul_units_peek(container, filter, flag);
    }
    const int in_step = ul_replayed != replayed_before;
    if (in_step) {
        ++ul_replayed_depth;
    }
    uint64_t seed = 0, *word = ul_key_word(UL_UNITS, container, 0, &seed);
    uint64_t saved = 0, result = 0;
    if (word) {
        saved = *word;
        *word = seed;
    }
    __try {
        result = ((ul_units_fn)(void *)ul_trampoline(UL_UNITS))(container, filter, flag);
    } __finally {
        if (word) {
            *word = saved;
        }
        if (in_step) {
            --ul_replayed_depth;
        }
    }
    return result;
}
static void ul_build(void *container, double now, uint64_t force) {
    uint64_t bits;
    memcpy(&bits, &now, 8);
    const uint64_t replayed_before = ul_replayed;
    if (ul_ui_query(UL_BUILD, container, bits, force & 0xff)) {
        return;
    }
    const int in_step = ul_replayed != replayed_before;
    if (in_step) {
        ++ul_replayed_depth;
    }
    /* a container of a player's own faction (factions mode): built as that player's */
    const int own = fpres_sim_enter(container);
    __try {
        ((ul_build_fn)(void *)ul_trampoline(UL_BUILD))(container, now, force);
    } __finally {
        if (own) {
            fpres_sim_leave();
        }
        if (in_step) {
            --ul_replayed_depth;
        }
    }
}
/* The map's refresh of a shown ship: nothing in a session ('block' and 'key').
 * 'observe' counts it and runs it. */
static void ul_map(void *behavior, void *ship) {
    if (ul_mode >= UL_BLOCK && stats.active && boot_phase == 3) {
        ++ul_map_blocked;
        return;
    }
    ++ul_map_passed;
    ((ul_map_fn)(void *)ul_trampoline(UL_MAP))(behavior, ship);
}
static void *const ul_entries[UL_TARGETS] = {(void *)ul_cargo, (void *)ul_trade, (void *)ul_units,
                                             (void *)ul_build, (void *)ul_map};

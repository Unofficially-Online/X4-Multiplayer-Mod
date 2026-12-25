/* Spawn RNG: a ship's loadout follows the generator state its caller passed, not the thread's random word.
 * X4's ship generator picks the macro from the caller's explicit state but the loadout (engines, shields,
 * turrets) from the thread's word, which during the load is seeded from the clock: every load-spawned ship
 * was equipped differently per client. In each Generate call the thread's word is set from the explicit
 * state and put back after. On in every session: native_gate_spawn_rng = 'key'.
 * Limits: a null or unreadable state keeps X4's word (counted). History: docs/native/history/spawn_rng.md */

#ifndef X4MP_RUST_SPAWN_RNG /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   spawn_rng_arm(mode)                 Lua gate.spawn_rng(mode), UI thread, before the load
 *   spawn_rng_begin(), spawn_rng_end()  the shared Generate wrapper behind thunk slot 3072
 *                                       (determinism/random/creation_trace_forward.h), any thread
 *   spawn_rng_owned(), _restore()       core/gate.c: the code check; the stop
 *   spawn_rng_status(), spawn_rng_row(i)  Lua: the SPAWN_RNG row; SPAWN_RNG_ROW rows by absolute index
 * The Linux gate defines SPAWN_RNG_OWN_PLATFORM and brings its own entry, hook and arming.
 * The Lua methods are in determinism/random/lua/spawn_rng_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_spawn_rng        'key' (default) | 'observe': derives the key without writing
 *   native_gate_spawn_rng_rows   diagnostic: SPAWN_RNG rows in a play session
 * Stop: SPAWN_RNG_STOP_REASON (110), a Generate unwound or a thread without a word. The hook shares
 * Generate's entry with the creation trace: each refuses while the other is installed. */

/* ---- Constants and records ---- */

#include "determinism/random/spawn_rng/types.h"
static volatile LONG spawn_rng_active;
static int spawn_rng_armed, spawn_rng_installed, spawn_rng_station_installed, spawn_rng_restored,
        spawn_rng_mode;
static uint64_t spawn_rng_original_word, spawn_rng_patched_word;
static uint64_t spawn_rng_station_original_word, spawn_rng_station_patched_word;
static uint64_t spawn_rng_station_loadout_original_word, spawn_rng_station_loadout_patched_word;
static uint64_t spawn_rng_god_prod_original_word, spawn_rng_god_prod_patched_word;
static uint64_t spawn_rng_god_station_original_word, spawn_rng_god_station_patched_word;
#ifndef SPAWN_RNG_OWN_PLATFORM
static int spawn_rng_resarea_installed;
static uint64_t spawn_rng_resarea_original_word, spawn_rng_resarea_patched_word;
static int spawn_rng_mt_installed;
static uint64_t spawn_rng_mt_move_original_word, spawn_rng_mt_move_patched_word;
static uint64_t spawn_rng_mt_direct_original_word, spawn_rng_mt_direct_patched_word;
typedef struct {
    volatile LONG lock;
    uint64_t tick;
    uint64_t zone;
    uint64_t count;
    unsigned char used;
} spawn_rng_mt_ord_slot;
static spawn_rng_mt_ord_slot spawn_rng_mt_ord_table[SPAWN_RNG_MT_ORD_SLOTS];
#endif
static volatile LONG64 spawn_rng_calls, spawn_rng_keyed, spawn_rng_null, spawn_rng_unreadable,
        spawn_rng_failures, spawn_rng_cursor;
static volatile LONG64 spawn_rng_boot_calls, spawn_rng_resarea_calls, spawn_rng_mt_calls;
static spawn_rng_row_t spawn_rng_ring[SPAWN_RNG_RING];
/* The job a generator state belongs to, its ID's FNV-1a hash (0: none; session/join/join.h). */
static uint64_t (*spawn_rng_job)(uintptr_t state);
/* The calling thread's random word; replaceable by the offline tests. */
static uint64_t *(*spawn_rng_word)(void) = interrupt_rng;

/* ---- The scope around Generate ---- */

/* Sets the thread's word from the explicit state ('key'); 0 when the scope does not apply. */
static int spawn_rng_begin(uintptr_t state_pointer, spawn_rng_scope *s) {
    memset(s, 0, sizeof(*s));
    if (!InterlockedCompareExchange(&spawn_rng_active, 0, 0)) {
        return 0;
    }
    InterlockedIncrement64(&spawn_rng_calls);
    if (boot_phase < 3) {
        InterlockedIncrement64(&spawn_rng_boot_calls);
    }
    if (!state_pointer) {
        InterlockedIncrement64(&spawn_rng_null);
        return 0;
    }
    uint64_t state = 0, *word = spawn_rng_word();
    if (!script_rng_read((const void *)state_pointer, &state, 8)) {
        InterlockedIncrement64(&spawn_rng_unreadable);
        return 0;
    }
    if (!word) {
        InterlockedIncrement64(&spawn_rng_failures);
        return 0;
    }
    s->word = word;
    s->saved = *word;
    s->state = state;
    s->key = lockstep_seed(SPAWN_RNG_DOMAIN, state, 0, 0, 0, 0);
    s->at = state_pointer;
    s->tick = stats.issued;
    s->phase = (unsigned)boot_phase;
    s->ui = GetCurrentThreadId() == ui_thread;
    if (spawn_rng_mode == SPAWN_RNG_KEY) {
        *word = s->key;
        InterlockedIncrement64(&spawn_rng_keyed);
    }
    s->entry = *word;
    s->active = 1;
    return 1;
}
#ifndef SPAWN_RNG_OWN_PLATFORM
/* Deterministic yield RNG scope for U::ResourceArea::ResourceArea when randomize_yield != 0. */
static int spawn_rng_begin_resarea(uintptr_t yield_def, uintptr_t sector, unsigned char randomize_yield,
                                   spawn_rng_scope *s) {
    memset(s, 0, sizeof(*s));
    if (!randomize_yield || !InterlockedCompareExchange(&spawn_rng_active, 0, 0)) {
        return 0;
    }
    InterlockedIncrement64(&spawn_rng_calls);
    InterlockedIncrement64(&spawn_rng_resarea_calls);
    if (boot_phase < 3) {
        InterlockedIncrement64(&spawn_rng_boot_calls);
    }
    if (!yield_def || !sector) {
        InterlockedIncrement64(&spawn_rng_null);
        return 0;
    }
    uint64_t max_yield = 0, sector_rid = 0;
    uintptr_t areas_begin = 0, areas_end = 0;
    if (yield_def > UINTPTR_MAX - 0x30u || sector > UINTPTR_MAX - 0x408u ||
        !script_rng_read((const void *)(yield_def + 0x30u), &max_yield, 8) ||
        !script_rng_read((const void *)(sector + 8u), &sector_rid, 8) ||
        !script_rng_read((const void *)(sector + X4_OFF_SECTOR_RESOURCE_AREAS), &areas_begin, 8) ||
        !script_rng_read((const void *)(sector + X4_OFF_SECTOR_RESOURCE_AREAS + 8u), &areas_end, 8)) {
        InterlockedIncrement64(&spawn_rng_unreadable);
        return 0;
    }
    uint64_t *word = spawn_rng_word();
    if (!word) {
        InterlockedIncrement64(&spawn_rng_failures);
        return 0;
    }
    unsigned klass = 0;
    uint64_t sector_key = sector_rid ? world_identity_key(sector_rid, &klass) : 0u;
    if (!sector_key) {
        sector_key = sector_rid;
    }
    const uint64_t area_idx = areas_end >= areas_begin ? (uint64_t)((areas_end - areas_begin) >> 3) : 0u;
    s->word = word;
    s->saved = *word;
    s->state = sector_key;
    s->key = lockstep_seed(SPAWN_RNG_RESAREA_DOMAIN, sector_key, area_idx, max_yield, 0, 0);
    s->at = sector;
    s->tick = stats.issued;
    s->phase = (unsigned)boot_phase;
    s->ui = GetCurrentThreadId() == ui_thread;
    s->site = SPAWN_RNG_RESAREA_ENTRY;
    if (spawn_rng_mode == SPAWN_RNG_KEY) {
        *word = s->key;
        InterlockedIncrement64(&spawn_rng_keyed);
    }
    s->entry = *word;
    s->active = 1;
    return 1;
}
/* Thread-safe per-(tick, zone_key) ordinal allocator for MakeRealShip: each zone updates serially on one
 * worker thread, while distinct zones may run concurrently under helper-thread movement. */
static uint64_t spawn_rng_mt_zone_ordinal(uint64_t tick, uint64_t zone_key) {
    uint32_t start = (uint32_t)(lockstep_mix(zone_key ^ (tick * 0x9e3779b97f4a7c15ULL)) &
                                (SPAWN_RNG_MT_ORD_SLOTS - 1u));
    for (unsigned probe = 0; probe < SPAWN_RNG_MT_ORD_SLOTS; probe++) {
        spawn_rng_mt_ord_slot *e = &spawn_rng_mt_ord_table[(start + probe) & (SPAWN_RNG_MT_ORD_SLOTS - 1u)];
        while (InterlockedCompareExchange(&e->lock, 1, 0) != 0) {
        }
        if (e->used && e->tick == tick && e->zone == zone_key) {
            uint64_t ord = e->count++;
            InterlockedExchange(&e->lock, 0);
            return ord;
        }
        if (!e->used || e->tick != tick) {
            e->used = 1;
            e->tick = tick;
            e->zone = zone_key;
            e->count = 1;
            InterlockedExchange(&e->lock, 0);
            return 0;
        }
        InterlockedExchange(&e->lock, 0);
    }
    return 0;
}
static void spawn_rng_mt_ord_reset(void) {
    memset(spawn_rng_mt_ord_table, 0, sizeof(spawn_rng_mt_ord_table));
}
/* Deterministic per-call, per-zone RNG scope for U::MassTraffic::MakeRealShip (0x8bfb40):
 * keys TLS[+0x318] from (step, zone portable ID, per-zone call ordinal in this step) so unkeyed
 * make_real -> FindNPCGenerator/CreateNPC draws cannot drift from earlier single-PC draws or from
 * earlier traffic ships' variable draw counts. */
static int spawn_rng_begin_mt(uintptr_t network, uintptr_t site_rva, spawn_rng_scope *s) {
    memset(s, 0, sizeof(*s));
    if (!InterlockedCompareExchange(&spawn_rng_active, 0, 0)) {
        return 0;
    }
    InterlockedIncrement64(&spawn_rng_calls);
    InterlockedIncrement64(&spawn_rng_mt_calls);
    if (boot_phase < 3) {
        InterlockedIncrement64(&spawn_rng_boot_calls);
    }
    if (!network) {
        InterlockedIncrement64(&spawn_rng_null);
        return 0;
    }
    uintptr_t zone = 0;
    if (network > UINTPTR_MAX - X4_OFF_MASS_TRAFFIC_NETWORK_ZONE ||
        !script_rng_read((const void *)(network + X4_OFF_MASS_TRAFFIC_NETWORK_ZONE), &zone, 8)) {
        InterlockedIncrement64(&spawn_rng_unreadable);
        return 0;
    }
    if (!zone) {
        InterlockedIncrement64(&spawn_rng_null);
        return 0;
    }
    uint64_t zone_rid = 0;
    if (zone > UINTPTR_MAX - 8u || !script_rng_read((const void *)(zone + 8u), &zone_rid, 8)) {
        InterlockedIncrement64(&spawn_rng_unreadable);
        return 0;
    }
    uint64_t *word = spawn_rng_word();
    if (!word) {
        InterlockedIncrement64(&spawn_rng_failures);
        return 0;
    }
    unsigned klass = 0;
    uint64_t zone_key = zone_rid ? world_identity_key(zone_rid, &klass) : 0u;
    if (!zone_key) {
        zone_key = zone_rid;
    }
    const uint64_t tick = stats.issued;
    const uint64_t ordinal = spawn_rng_mt_zone_ordinal(tick, zone_key);
    s->word = word;
    s->saved = *word;
    s->state = zone_key;
    s->key = lockstep_seed(SPAWN_RNG_MT_DOMAIN, tick, zone_key, ordinal, 0, 0);
    s->at = network;
    s->tick = tick;
    s->phase = (unsigned)boot_phase;
    s->ui = GetCurrentThreadId() == ui_thread;
    s->site = (uint64_t)site_rva;
    if (spawn_rng_mode == SPAWN_RNG_KEY) {
        *word = s->key;
        InterlockedIncrement64(&spawn_rng_keyed);
    }
    s->entry = *word;
    s->active = 1;
    return 1;
}
#endif
/* Always restores a keyed scope's caller word, including unwinding. */
static void spawn_rng_end(spawn_rng_scope *s, int normal) {
    if (!s->active) {
        return;
    }
    uint64_t exit = *s->word;
    if (spawn_rng_mode == SPAWN_RNG_KEY) {
        *s->word = s->saved;
    }
    if (!normal) {
        InterlockedIncrement64(&spawn_rng_failures);
    }
    LONG64 index = InterlockedIncrement64(&spawn_rng_cursor) - 1;
    spawn_rng_row_t *r = &spawn_rng_ring[(uint64_t)index % SPAWN_RNG_RING];
    *r = (spawn_rng_row_t){s->tick,
                           s->state,
                           s->key,
                           s->saved,
                           s->entry,
                           exit,
                           script_rng_steps(s->entry, exit),
                           s->phase,
                           s->ui,
                           (uint32_t)(normal != 0),
                           (uint32_t)spawn_rng_mode,
                           s->site,
                           {s->chain[0], s->chain[1], s->chain[2], s->chain[3]},
                           s->at};
    s->active = 0;
}

/* ---- The Windows site ---- */

#ifndef SPAWN_RNG_OWN_PLATFORM
#include "determinism/random/spawn_rng/c_kept.h"
static int spawn_rng_owned(void) {
    if (spawn_rng_installed && *(volatile uint64_t *)(X4P(SPAWN_RNG_ENTRY)) != spawn_rng_patched_word) {
        return 0;
    }
    if (spawn_rng_station_installed &&
        (*(volatile uint64_t *)(X4P(SPAWN_RNG_STATION_ENTRY)) != spawn_rng_station_patched_word ||
         *(volatile uint64_t *)(X4P(SPAWN_RNG_STATION_LOADOUT_ENTRY)) !=
                 spawn_rng_station_loadout_patched_word ||
         *(volatile uint64_t *)(X4P(SPAWN_RNG_GOD_PROD_ENTRY)) != spawn_rng_god_prod_patched_word ||
         *(volatile uint64_t *)(X4P(SPAWN_RNG_GOD_STATION_ENTRY)) != spawn_rng_god_station_patched_word)) {
        return 0;
    }
    if (spawn_rng_resarea_installed &&
        *(volatile uint64_t *)(X4P(SPAWN_RNG_RESAREA_ENTRY)) != spawn_rng_resarea_patched_word) {
        return 0;
    }
    if (spawn_rng_mt_installed &&
        (*(volatile uint64_t *)(X4P(SPAWN_RNG_MT_CALL_MOVE)) != spawn_rng_mt_move_patched_word ||
         *(volatile uint64_t *)(X4P(SPAWN_RNG_MT_CALL_DIRECT)) != spawn_rng_mt_direct_patched_word)) {
        return 0;
    }
    return 1;
}
static int spawn_rng_build_call_word(unsigned rva, unsigned slot, uint64_t *orig_out,
                                     uint64_t *patched_out) {
    intptr_t distance = (intptr_t)(thunk + slot) - (intptr_t)(X4P(rva) + 5);
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    uint64_t orig = 0, patched = 0;
    memcpy(&orig, X4P(rva), 8);
    patched = orig;
    unsigned char *bytes = (unsigned char *)&patched;
    int32_t rel = (int32_t)distance;
    bytes[0] = 0xe8;
    memcpy(bytes + 1, &rel, 4);
    *orig_out = orig;
    *patched_out = patched;
    return 1;
}
static int spawn_rng_build_word(unsigned rva, unsigned slot, unsigned pad_to, uint64_t *orig_out,
                                uint64_t *patched_out) {
    intptr_t distance = (intptr_t)(thunk + slot + 32) - (intptr_t)(X4P(rva) + 5);
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    uint64_t orig = 0, patched = 0;
    memcpy(&orig, X4P(rva), 8);
    patched = orig;
    unsigned char *bytes = (unsigned char *)&patched;
    int32_t rel = (int32_t)distance;
    bytes[0] = 0xe9;
    memcpy(bytes + 1, &rel, 4);
    for (unsigned k = 5; k < pad_to && k < 8; k++) {
        bytes[k] = 0xcc;
    }
    *orig_out = orig;
    *patched_out = patched;
    return 1;
}
/* Armed before loading, so the load's job and god spawns and resource areas are covered; a loading-UI
 * reload that reruns the configuration with the same mode is accepted. */
static int spawn_rng_arm(int mode) {
    mode = mode == SPAWN_RNG_KEY ? SPAWN_RNG_KEY : SPAWN_RNG_OBSERVE;
    if (spawn_rng_armed) {
        return stats.active && spawn_rng_installed && spawn_rng_mode == mode;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        !thunk || !spawn_rng_pins() || !thunk_slot_ready(SPAWN_RNG_THUNK)) {
        return 0;
    }
    if (!spawn_rng_build_word(SPAWN_RNG_ENTRY, SPAWN_RNG_THUNK, 5, &spawn_rng_original_word,
                              &spawn_rng_patched_word)) {
        return 0;
    }
    spawn_rng_mode = mode;
    if (!spawn_rng_swap(spawn_rng_original_word, spawn_rng_patched_word)) {
        return 0;
    }
    spawn_rng_installed = 1;
    if (spawn_rng_station_pins() && thunk_slot_ready(SPAWN_RNG_STATION_THUNK) &&
        thunk_slot_ready(SPAWN_RNG_STATION_LOADOUT_THUNK) && thunk_slot_ready(SPAWN_RNG_GOD_PROD_THUNK) &&
        thunk_slot_ready(SPAWN_RNG_GOD_STATION_THUNK) &&
        spawn_rng_build_word(SPAWN_RNG_STATION_ENTRY, SPAWN_RNG_STATION_THUNK, 5,
                             &spawn_rng_station_original_word, &spawn_rng_station_patched_word) &&
        spawn_rng_build_word(SPAWN_RNG_STATION_LOADOUT_ENTRY, SPAWN_RNG_STATION_LOADOUT_THUNK, 7,
                             &spawn_rng_station_loadout_original_word,
                             &spawn_rng_station_loadout_patched_word) &&
        spawn_rng_build_word(SPAWN_RNG_GOD_PROD_ENTRY, SPAWN_RNG_GOD_PROD_THUNK, 7,
                             &spawn_rng_god_prod_original_word, &spawn_rng_god_prod_patched_word) &&
        spawn_rng_build_word(SPAWN_RNG_GOD_STATION_ENTRY, SPAWN_RNG_GOD_STATION_THUNK, 7,
                             &spawn_rng_god_station_original_word, &spawn_rng_god_station_patched_word)) {
        const unsigned rvas[4] = {SPAWN_RNG_STATION_ENTRY, SPAWN_RNG_STATION_LOADOUT_ENTRY,
                                  SPAWN_RNG_GOD_PROD_ENTRY, SPAWN_RNG_GOD_STATION_ENTRY};
        const uint64_t origs[4] = {spawn_rng_station_original_word, spawn_rng_station_loadout_original_word,
                                   spawn_rng_god_prod_original_word, spawn_rng_god_station_original_word};
        const uint64_t patched[4] = {spawn_rng_station_patched_word, spawn_rng_station_loadout_patched_word,
                                     spawn_rng_god_prod_patched_word, spawn_rng_god_station_patched_word};
        unsigned done = 0;
        while (done < 4 && spawn_rng_swap_at(rvas[done], origs[done], patched[done])) {
            done++;
        }
        if (done == 4) {
            spawn_rng_station_installed = 1;
        } else {
            while (done > 0) {
                done--;
                (void)spawn_rng_swap_at(rvas[done], patched[done], origs[done]);
            }
        }
    }
    if (spawn_rng_resarea_pins() && thunk_slot_ready(SPAWN_RNG_RESAREA_THUNK) &&
        spawn_rng_build_word(SPAWN_RNG_RESAREA_ENTRY, SPAWN_RNG_RESAREA_THUNK, 5,
                             &spawn_rng_resarea_original_word, &spawn_rng_resarea_patched_word) &&
        spawn_rng_swap_at(SPAWN_RNG_RESAREA_ENTRY, spawn_rng_resarea_original_word,
                          spawn_rng_resarea_patched_word)) {
        spawn_rng_resarea_installed = 1;
    }
    if (spawn_rng_mt_pins() && thunk_slot_ready(SPAWN_RNG_MT_THUNK) &&
        spawn_rng_build_call_word(SPAWN_RNG_MT_CALL_MOVE, SPAWN_RNG_MT_THUNK,
                                  &spawn_rng_mt_move_original_word, &spawn_rng_mt_move_patched_word) &&
        spawn_rng_build_call_word(SPAWN_RNG_MT_CALL_DIRECT, SPAWN_RNG_MT_THUNK,
                                  &spawn_rng_mt_direct_original_word, &spawn_rng_mt_direct_patched_word)) {
        spawn_rng_mt_ord_reset();
        if (spawn_rng_swap_at(SPAWN_RNG_MT_CALL_MOVE, spawn_rng_mt_move_original_word,
                              spawn_rng_mt_move_patched_word)) {
            if (spawn_rng_swap_at(SPAWN_RNG_MT_CALL_DIRECT, spawn_rng_mt_direct_original_word,
                                  spawn_rng_mt_direct_patched_word)) {
                spawn_rng_mt_installed = 1;
            } else {
                (void)spawn_rng_swap_at(SPAWN_RNG_MT_CALL_MOVE, spawn_rng_mt_move_patched_word,
                                        spawn_rng_mt_move_original_word);
            }
        }
    }
    spawn_rng_armed = 1;
    InterlockedExchange(&spawn_rng_active, 1);
    return 1;
}
#else
static int spawn_rng_swap(uint64_t expected, uint64_t value);
#endif

/* ---- Restore, status, rows ---- */

static void spawn_rng_restore(void) {
    if (!spawn_rng_armed) {
        return;
    }
    InterlockedExchange(&spawn_rng_active, 0);
#ifndef SPAWN_RNG_OWN_PLATFORM
    if (spawn_rng_station_installed) {
        int god_station_ok = spawn_rng_swap_at(SPAWN_RNG_GOD_STATION_ENTRY,
                                               spawn_rng_god_station_patched_word,
                                               spawn_rng_god_station_original_word);
        int god_prod_ok = spawn_rng_swap_at(SPAWN_RNG_GOD_PROD_ENTRY, spawn_rng_god_prod_patched_word,
                                            spawn_rng_god_prod_original_word);
        int loadout_ok = spawn_rng_swap_at(SPAWN_RNG_STATION_LOADOUT_ENTRY,
                                           spawn_rng_station_loadout_patched_word,
                                           spawn_rng_station_loadout_original_word);
        int station_ok = spawn_rng_swap_at(SPAWN_RNG_STATION_ENTRY, spawn_rng_station_patched_word,
                                           spawn_rng_station_original_word);
        if (god_station_ok && god_prod_ok && loadout_ok && station_ok) {
            spawn_rng_station_installed = 0;
        }
    }
    if (spawn_rng_resarea_installed &&
        spawn_rng_swap_at(SPAWN_RNG_RESAREA_ENTRY, spawn_rng_resarea_patched_word,
                          spawn_rng_resarea_original_word)) {
        spawn_rng_resarea_installed = 0;
    }
    if (spawn_rng_mt_installed) {
        int move_ok = spawn_rng_swap_at(SPAWN_RNG_MT_CALL_MOVE, spawn_rng_mt_move_patched_word,
                                        spawn_rng_mt_move_original_word);
        int direct_ok = spawn_rng_swap_at(SPAWN_RNG_MT_CALL_DIRECT, spawn_rng_mt_direct_patched_word,
                                          spawn_rng_mt_direct_original_word);
        if (move_ok && direct_ok) {
            spawn_rng_mt_installed = 0;
        }
    }
#endif
    if (spawn_rng_installed && spawn_rng_swap(spawn_rng_patched_word, spawn_rng_original_word)) {
        spawn_rng_installed = 0;
    }
#ifndef SPAWN_RNG_OWN_PLATFORM
    spawn_rng_restored = !spawn_rng_installed && !spawn_rng_station_installed &&
                         !spawn_rng_resarea_installed && !spawn_rng_mt_installed;
#else
    spawn_rng_restored = !spawn_rng_installed && !spawn_rng_station_installed;
#endif
}
static int spawn_rng_status(char *out, size_t cap) {
    LONG64 cursor = InterlockedCompareExchange64(&spawn_rng_cursor, 0, 0);
    status_row row = status_begin(out, cap);
    status_int(&row, "armed", spawn_rng_armed);
    status_int(&row, "installed", spawn_rng_installed);
    status_int(&row, "active", spawn_rng_active);
    status_int(&row, "mode", spawn_rng_mode);
    status_int(&row, "restored", spawn_rng_restored);
    status_i64(&row, "calls", spawn_rng_calls);
    status_i64(&row, "boot_calls", spawn_rng_boot_calls);
    status_i64(&row, "keyed", spawn_rng_keyed);
    status_i64(&row, "null", spawn_rng_null);
    status_i64(&row, "unreadable", spawn_rng_unreadable);
    status_i64(&row, "records", cursor);
    status_i64(&row, "dropped", cursor > (LONG64)SPAWN_RNG_RING ? cursor - (LONG64)SPAWN_RNG_RING : 0);
    status_uint(&row, "ring", SPAWN_RNG_RING);
    status_i64(&row, "failures", spawn_rng_failures);
    status_key(&row, "resarea");
#ifndef SPAWN_RNG_OWN_PLATFORM
    status_append_u64(&row, (uint64_t)(spawn_rng_resarea_installed != 0));
#else
    status_append_u64(&row, 0u);
#endif
    status_append_text(&row, "/");
    status_append_u64(&row, (uint64_t)InterlockedCompareExchange64(&spawn_rng_resarea_calls, 0, 0));
    status_key(&row, "mt");
#ifndef SPAWN_RNG_OWN_PLATFORM
    status_append_u64(&row, (uint64_t)(spawn_rng_mt_installed != 0));
#else
    status_append_u64(&row, 0u);
#endif
    status_append_text(&row, "/");
    status_append_u64(&row, (uint64_t)InterlockedCompareExchange64(&spawn_rng_mt_calls, 0, 0));
    return status_end(&row);
}
/* One row per call; the probe walks absolute indices until nil. */
static int spawn_rng_row(uint64_t index, char *out, size_t cap) {
    LONG64 cursor = InterlockedCompareExchange64(&spawn_rng_cursor, 0, 0);
    if ((LONG64)index >= cursor) {
        return 0;
    }
    status_row row = status_begin(out, cap);
    if (cursor > (LONG64)SPAWN_RNG_RING && index < (uint64_t)(cursor - (LONG64)SPAWN_RNG_RING)) {
        status_u64(&row, "index", index);
        status_text(&row, "evicted", "1");
    } else {
        const spawn_rng_row_t *r = &spawn_rng_ring[index % SPAWN_RNG_RING];
        status_u64(&row, "index", index);
        status_u64(&row, "tick", r->tick);
        status_uint(&row, "phase", r->phase);
        status_uint(&row, "ui", r->ui);
        status_uint(&row, "mode", r->mode);
        status_uint(&row, "normal", r->normal);
        status_hex64(&row, "state", r->state);
        status_hex64(&row, "key", r->key);
        status_hex64(&row, "caller", r->caller);
        status_hex64(&row, "entry", r->entry);
        status_hex64(&row, "exit", r->exit);
        status_i64(&row, "draws", r->draws == UINT32_MAX ? -1LL : (long long)r->draws);
        status_hex_u64(&row, "site", r->site);
        status_key(&row, "chain");
        status_append_hex(&row, r->chain[0]);
        status_append_text(&row, ",");
        status_append_hex(&row, r->chain[1]);
        status_append_text(&row, ",");
        status_append_hex(&row, r->chain[2]);
        status_append_text(&row, ",");
        status_append_hex(&row, r->chain[3]);
        status_hex64(&row, "job", spawn_rng_job ? spawn_rng_job(r->at) : 0u);
    }
    return status_end(&row);
}
#else
#include "determinism/random/spawn_rng/rust.h"
#endif

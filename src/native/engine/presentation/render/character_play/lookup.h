#include "presentation/render/character_play/c_shared_lookup.h"

/* Testable core: the original and the loader as arguments (NULL: the engine's, read only when a load may
 * follow). */
static void *cplay_lookup_with(cplay_lookup_fn original, const sorder_loader *native_loader, void *self,
                               void **out, uint64_t key, uint64_t a4, uint64_t a5, uint64_t a6) {
    const int live = out && cplay_mode == CPLAY_SYNC && cplay_live(),
              level = live ? cplay_asker_level() : CPLAY_LEVEL_NONE;
    if (live && cplay_level_far(level)) {
        /* none, on every client */
        *out = NULL;
        ++cplay_near_masked_lookups;
        return (void *)out;
    }
    void *result = original(self, out, key, a4, a5, a6);
    if (live && *out) {
        ++cplay_level_resident[cplay_level_index(level)];
    }
    if (!out || *out || cplay_mode != CPLAY_SYNC || !cplay_live()) {
        return result;
    }
    if (cplay_noload) {
        cplay_noload_add(key);
        return result;
    }
    if (cplay_lookup_missed_tick == stats.issued && cplay_lookup_missed_key == key) {
        return result;
    }
    const sorder_loader loader = native_loader ? *native_loader : sorder_native_loader();
    const int state = cplay_residency(&loader, key);
    if (state == CPLAY_RESIDENT) {
        /* X4 answered none and queued the file, and its loader thread was done before this look. Asked again:
         * else the body starts a step later here than on a client that had to load the file itself. */
        ++cplay_lookup_late;
        return original(self, out, key, a4, a5, a6);
    }
    if (state != CPLAY_ABSENT) {
        return result;
    }
    if (cplay_view_pass &&
        (cplay_view_scope_override ? cplay_view_scope_override() : view_ui_scope()) != VIEW_UI_NONE) {
        ++cplay_view_passed;
        return result;
    }
    uint32_t us = 0;
    InterlockedIncrement64(&cplay_lookup_absent);
    ++cplay_level_absent[cplay_level_index(level)];
    const int got = cplay_load(&loader, key, CPLAY_WAIT_MS, &us, !cplay_near);
    /* a row for the lookup's load too (motion 0, result 2 loaded, 3 not): every sync load is on record */
    {
        cplay_row r;
        memset(&r, 0, sizeof(r));
        r.tick = stats.issued;
        r.character = key;
        r.mode = (uint8_t)cplay_mode;
        r.load_us = us;
        r.before[0] = CPLAY_ABSENT;
        r.before[1] = CPLAY_INVALID;
        r.loaded[0] = got > 0 ? 1 : 2;
        r.result = got > 0 ? 2 : 3;
        r.ordinal = UINT32_MAX;
        r.level = (int8_t)level;
        r.npc = cplay_asker_id();
        /* who asked, a measurement: the client-local scope and the innermost return addresses as RVAs */
        {
            uint32_t frames[16];
            const unsigned n = view_ui_stack(frames, 16);
            const unsigned scope = view_ui_scope();
            r.scope = (uint8_t)scope;
            if (scope < VIEW_UI_SCOPES) {
                ++cplay_scope_absent[scope];
            }
            for (unsigned i = 0; i < n && i < 6; i++) {
                r.from[i] = frames[i];
            }
        }
        LONG64 at = InterlockedIncrement64(&cplay_rows) - 1;
        cplay_ring[(uint64_t)at % CPLAY_RING] = r;
    }
    if (got > 0) {
        InterlockedIncrement64(&cplay_lookup_loaded);
        return original(self, out, key, a4, a5, a6);
    }
    cplay_lookup_missed_key = key;
    cplay_lookup_missed_tick = stats.issued;
    return result;
}
/* Slot 15, through its vtable entry. */
static void *cplay_lookup(void *self, void **out, uint64_t key, uint64_t a4, uint64_t a5, uint64_t a6) {
    x4panim_door();
    return cplay_lookup_with((cplay_lookup_fn)(void *)(X4P(CPLAY_LOOKUP)), NULL, self, out, key, a4, a5, a6);
}
/* The lookup's vtable entry to cplay_lookup (on) or back to X4's, by compare-and-swap. */
static void cplay_lookup_install(int on) {
    DWORD old, ignored;
    void *from = on ? (void *)(X4P(CPLAY_LOOKUP)) : (void *)cplay_lookup,
         *to = on ? (void *)cplay_lookup : (void *)(X4P(CPLAY_LOOKUP));
    if (on == cplay_lookup_installed || !VirtualProtect(X4P(CPLAY_LOOKUP_SLOT), 8, PAGE_READWRITE, &old)) {
        return;
    }
    if (InterlockedCompareExchangePointer((void *volatile *)(X4P(CPLAY_LOOKUP_SLOT)), to, from) == from) {
        cplay_lookup_installed = on;
    }
    VirtualProtect(X4P(CPLAY_LOOKUP_SLOT), 8, old, &ignored);
}

/* ---- Between steps: keep-alive and the noload count ---- */

/* Main thread, every tick of an admitted session, the MoveWorker joined: every CPLAY_KEEP_TICKS the kept keys
 * are asked for. */
static void cplay_keep_frame_with(const sorder_loader *loader, uint64_t tick) {
    if (!cplay_keep_on || !cplay_installed || cplay_mode != CPLAY_SYNC || boot_phase != 3 ||
        !cplay_keep_count) {
        return;
    }
    if (cplay_keep_last != UINT64_MAX && tick < cplay_keep_last + CPLAY_KEEP_TICKS) {
        return;
    }
    cplay_keep_last = tick;
    if (!loader->manager || !cplay_keep_get) {
        return;
    }
    for (unsigned i = 0; i < cplay_keep_count;) {
        const int state = cplay_residency(loader, cplay_keep_keys[i]);
        if (state == CPLAY_RESIDENT) {
            cplay_keep_get(loader->manager, cplay_keep_keys[i], 0, 1);
            ++cplay_keep_touches;
            ++i;
            continue;
        }
        ++cplay_keep_dropped; /* gone (or a key the manager no longer knows): out of the list */
        cplay_keep_keys[i] = cplay_keep_keys[--cplay_keep_count];
        if (cplay_keep_next > cplay_keep_count) {
            cplay_keep_next = 0;
        }
    }
}
/* Between steps: the noload count, then the keep-alive. */
static void cplay_keep_frame(uint64_t tick) {
    if (cplay_noload && cplay_noload_count &&
        (cplay_noload_last == UINT64_MAX || tick >= cplay_noload_last + CPLAY_KEEP_TICKS)) {
        cplay_noload_last = tick;
        const sorder_loader loader = sorder_native_loader();
        for (unsigned i = 0; i < cplay_noload_count; i++) {
            if (!cplay_noload_seen[i] && cplay_residency(&loader, cplay_noload_keys[i]) == CPLAY_RESIDENT) {
                cplay_noload_seen[i] = 1;
                ++cplay_noload_resident;
            }
        }
    }
    if (!cplay_keep_on || !cplay_keep_count) {
        return;
    }
    const sorder_loader loader = sorder_native_loader();
    cplay_keep_frame_with(&loader, tick);
}

/* ---- Settings ---- */

/* native_gate_character_near_activation: the level an NPC's activation needs for its character.
 * 0: cplay_near's. */
static int cplay_near_activation_set(double level) {
    if (!(level >= 0.0 && level <= 11.0)) {
        return 0;
    }
    cplay_near_activation = (int)level;
    return 1;
}
/* native_gate_character_near: the attention level a body needs for a character (0: no rule). */
static int cplay_near_set(double level) {
    if (!(level >= 0.0 && level <= 11.0)) {
        return 0;
    }
    cplay_near = (int)level;
    if (cplay_installed && cplay_mode == CPLAY_SYNC) {
        /* armed already: the activation entry now, else at the arm */
        cplay_activate_install(cplay_near > 0);
        if (cplay_near > 0 && !cplay_activate_installed) {
            cplay_near = 0;
            return 0;
        }
    }
    return 1;
}
/* native_gate_character_keep, before or after arming: 1 on. */
static int cplay_keep(int on) {
    cplay_keep_on = on != 0;
    if (!cplay_keep_get) {
        cplay_keep_get = (cplay_get_fn)(void *)(X4P(CPLAY_GET_ASSET));
    }
    if (!on) {
        cplay_keep_count = cplay_keep_next = 0;
    }
    return 1;
}

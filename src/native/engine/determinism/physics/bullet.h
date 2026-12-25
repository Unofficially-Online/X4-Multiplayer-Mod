/* Bullet: a fixture gun's bullets draw from a word keyed by (tick, actor, slot, spawn, call).
 * The gate takes the zone's bullet creation slot and the bullet's Move slot. A bullet made inside a
 * registered gun's Move gets an identity (actor, upgrade slot, spawn number); its Move then draws from a
 * keyed word, put back after. The same wrapper holds a joiner's bullets still until its admission, and
 * feeds the hit-test cadence and the render shots. On in every session: native_gate_bullet_rng.
 * Limits: 16384 bullets tracked; U::Bullet only. History: docs/native/history/bullet.md */

#ifndef X4MP_RUST_BULLET /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   bullet_install(seed)                  core/gate.c at boot (boot option bits 23, 24; needs weapon.h's
 *                                         hook in both vtables), else stop 47
 *   bullet_create(zone, out, macro, f)    called by X4 through Zone vtable slot 930
 *   bullet_move(self)                     called by X4 through Bullet vtable slot 674
 *   bullet_owned(), bullet_restore()      core/gate.c and bullet_cadence.h: the code check; the stop
 *   bullet_hold, bullet_held              session/join/join.h: set before a joiner's load, cleared at T+1
 * Read by others: bullet_installed, bullet_failures (stop 48), bullet_events (Lua rows).
 * The Lua methods are in determinism/physics/lua/bullet_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_bullet_rng          default on (boot option bit 24): the draws are keyed
 *   native_gate_bullet_diag         diagnostic, off by default (bit 23): BULLET rows
 *   native_gate_join_hold_bullets   on in every joinable session (tools/dev/native_gate_join_overlays.py)
 * Stops: 47 the hooks could not be installed; 48 a bullet was not keyed (a failed read or registration,
 * no random word, an unwound Move). */

/* ---- Sites and the hooks this module feeds ---- */

/* Pointers and runtime IDs are guards only; a bullet's identity is its gun's actor, slot and spawn. */
#include "determinism/physics/bullet/types.h"
#include "determinism/physics/bullet/c_shared.h"
#include "determinism/physics/bullet/start_note.h"
#include "determinism/physics/bullet/look.h"
/* ---- The identity table ---- */

static uint64_t bullet_mix(uint64_t x) {
    return lockstep_mix(x);
}
static uint64_t bullet_seed(uint64_t tick, unsigned actor, unsigned slot, uint64_t spawn, uint64_t call) {
    return actor_seed(0x42554c4c45545f31ULL, tick, actor, slot, spawn, call);
}
static bullet_identity *bullet_find(void *object, int insert) {
    unsigned index = (unsigned)bullet_mix((uintptr_t)object) & (BULLET_CAP - 1);
    for (unsigned n = 0; n < BULLET_CAP; n++, index = (index + 1) & (BULLET_CAP - 1)) {
        bullet_identity *s = &bullet_registry[index];
        if (s->object == object) {
            return s;
        }
        if (!s->object) {
            return insert ? s : NULL;
        }
    }
    return NULL;
}
static bullet_event *bullet_record(bullet_identity *s, unsigned created) {
    if (gate_play_mode) {
        return NULL;
    }
    if (bullet_event_count == BULLET_EVENTS) {
        ++bullet_dropped;
        return NULL;
    } /* rows only: the key is in bullet_execute */
    bullet_event *e = &bullet_events[bullet_event_count++];
    memset(e, 0, sizeof(*e));
    e->tick = stats.issued;
    e->actor = s->actor;
    e->slot = s->slot;
    e->spawn = s->spawn;
    e->call = s->calls;
    e->created = created;
    return e;
}
static int bullet_register(void *object, weapon_sample *weapon, unsigned actor, unsigned slot) {
    void *vtable;
    uint64_t id;
    if (!object || !actor_is_ship(actor) || slot < 1 || slot > WEAPON_SLOTS ||
        !read_local(object, &vtable, 8) || !read_local((unsigned char *)object + 8, &id, 8) || !id) {
        return 0;
    }
    if (vtable != X4P(X4_RVA_BULLET_VTABLE)) {
        ++bullet_unsupported;
        return 0;
    }
    bullet_identity *s = bullet_find(object, 1);
    if (!s || (s->object && s->id == id)) {
        return 0;
    }
    *s = (bullet_identity){
            .object = object, .id = id, .spawn = ++weapon->spawns, .actor = actor, .slot = slot};
    ++bullet_created;
    bullet_record(s, 1);
    return 1;
}

/* ---- Creation ---- */

/* X4's bullet creation; a bullet made inside a registered gun's Move is registered with its identity. */
static void **bullet_create(void *zone, void **out, uintptr_t macro, uintptr_t flags) {
    void **result = ((bullet_create_fn)(X4P(BULLET_CREATE)))(zone, out, macro, flags);
    if (stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread && result && *result) {
        if (weapon_context) {
            if (!bullet_register(*result, weapon_context, weapon_context_actor, weapon_context_slot)) {
                ++bullet_failures;
            }
        } else {
            ++bullet_outside;
        }
    }
    return result;
}

/* ---- The keyed Move ---- */

/* X4's Move with the keyed word; the caller's word comes back even when Move unwinds. */
static void bullet_execute(weapon_fn original, bullet_identity *s, bullet_event *e, uint64_t *rng,
                           void *self) {
    uint64_t saved = rng ? *rng : 0;
    const int restore_rng = bullet_seeded && rng;
    __try {
        if (restore_rng) {
            *rng = bullet_seed(stats.issued, s->actor, s->slot, s->spawn, s->calls);
        }
        if (e) {
            e->before = rng ? *rng : 0;
        }
        original(self);
        if (e) {
            e->after = rng ? *rng : 0;
        }
    } __finally {
        DWORD error = GetLastError();
        if (restore_rng) {
            *rng = saved;
        }
        if (AbnormalTermination()) {
            InterlockedIncrement64((volatile LONG64 *)&bullet_failures);
        }
        SetLastError(error);
    }
}
/* The hook in Bullet slot 674: a registered bullet is keyed; any other goes to the player fire fixture
 * or X4. */
static void bullet_move(void *self) {
    weapon_fn original = (weapon_fn)(X4P(BULLET_MOVE));
    if (InterlockedCompareExchange(&bullet_hold, 0, 0)) {
        InterlockedIncrement64(&bullet_held);
        return;
    }
    bullet_look(self);
    if (fight_guns.bullet && fight_guns.bullet(self)) {
        return; /* flown after the walk (core/gate/fight_guns.h) */
    }
    if (!stats.active || boot_phase != 3 || GetCurrentThreadId() != ui_thread) {
        original(self);
        return;
    }
    rshot_note(self);
    bullet_identity *s = bullet_find(self, 0);
    uint64_t id;
    bullet_cadence_sample cadence;
    bullet_cadence_enter(self, &cadence);
    if (!s || !read_local((unsigned char *)self + 8, &id, 8) || s->id != id) {
        ++bullet_unknown;
        original(self);
        bullet_cadence_leave(self, &cadence, 1);
        bullet_start_note(self, &cadence);
        return;
    }
    if (s->tick != stats.issued) {
        s->tick = stats.issued;
        s->calls = 0;
    }
    ++s->calls;
    ++bullet_calls;
    bullet_event *e = bullet_record(s, 0);
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    uint64_t *rng =
            tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
    if (!rng) {
        ++bullet_failures;
    }
    if (e && (!read_local((unsigned char *)self + 0x268, &e->check_before, 8) ||
              !read_local((unsigned char *)self + 0x280, &e->hits_before, 4))) {
        ++bullet_failures;
    }
    bullet_execute(original, s, e, rng, self);
    /* X4 posts a bullet's destruction, so the bullet survives its own Move. */
    if (e && (!read_local((unsigned char *)self + 0x268, &e->check_after, 8) ||
              !read_local((unsigned char *)self + 0x280, &e->hits_after, 4))) {
        ++bullet_failures;
    }
    bullet_cadence_leave(self, &cadence, 0);
}

/* ---- The vtable slots ---- */

/* Slot 0 is the zone's creation, slot 1 the bullet's Move. */
static void *bullet_original(unsigned i) {
    return X4P((i ? BULLET_MOVE : BULLET_CREATE));
}
static void *bullet_wrapper(unsigned i) {
    return i ? (void *)bullet_move : (void *)bullet_create;
}
static int bullet_swap(unsigned i, void *expected, void *value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(bullet_entries[i]), 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual =
            InterlockedCompareExchangePointer((void *volatile *)(X4P(bullet_entries[i])), value, expected);
    VirtualProtect(X4P(bullet_entries[i]), 8, old, &ignored);
    return actual == expected;
}
static int bullet_owned(void) {
    for (unsigned i = 0; i < 2; i++) {
        if ((bullet_installed & (1 << i)) && *(void **)(X4P(bullet_entries[i])) != bullet_wrapper(i)) {
            return 0;
        }
    }
    return 1;
}
static void bullet_restore(void) {
    if (!bullet_installed) {
        return;
    }
    for (unsigned i = 0; i < 2; i++) {
        if ((bullet_installed & (1 << i)) && bullet_swap(i, bullet_wrapper(i), bullet_original(i))) {
            bullet_installed &= ~(1 << i);
        }
    }
    bullet_restored = bullet_installed == 0;
}

/* The fixed-tick and combat DLLs patch the same code: with either loaded the hooks refuse. */
static int bullet_install(int seed) {
    if (!boot_mode || weapon_installed != 3 || GetModuleHandleW(L"x4lan_fixedtick_64.dll") ||
        GetModuleHandleW(L"x4mp_combat.dll") ||
        !hash_ok(X4P(BULLET_CREATE), 32,
                 "888c3c759fbd81b7da71c3005dc04088abc8dca28695bb53950761e6dc4b641d") ||
        !hash_ok(X4P(BULLET_MOVE), 32, "5c2c66d25003bf15ecb36c641c6e46659067754dd45460a4b3575c1382e587bc")) {
        return 0;
    }
    for (unsigned i = 0; i < 2; i++) {
        if (*(void **)(X4P(bullet_entries[i])) != bullet_original(i)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < 2; i++) {
        if (!bullet_swap(i, bullet_original(i), bullet_wrapper(i))) {
            bullet_restore();
            return 0;
        }
        bullet_installed |= 1 << i;
    }
    bullet_seeded = seed;
    return 1;
}
#else
#include "determinism/physics/bullet/rust.h"
#endif

/* Weapon: every weapon's Move draws from a random word keyed alike on every client.
 * X4's weapons draw from the thread's random word in Weapon::Move. The gate takes Move's slot in the
 * weapon and missile launcher vtables. A registered fixture gun draws from a seed of (tick, actor,
 * upgrade slot, call); every other portable ship's weapon is keyed by actor_all; the player fire fixture
 * sees its own. X4's Move runs once. On in every session: native_gate_weapon_rng, native_gate_weapon_diag.
 * History: docs/native/history/weapon.md */

#ifndef X4MP_RUST_WEAPON /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   weapon_install(seed)                 core/gate.c at boot (boot option bits 13, 14), else stop 37
 *   weapon_move(self)                    called by X4 through vtable slot 674; keyed on the UI thread
 *   weapon_register(object, id, a, s)    Lua gate.register_weapon: the probe, for each fixture gun
 *   weapon_owned(), weapon_restore()     core/gate.c: the per-tick code check; the stop
 * Read by others: weapon_installed, weapon_seeded, weapon_failures (stop 38), weapon_samples (Lua rows),
 * weapon_context with its actor and slot (bullet.h keys a gun's bullets by it).
 * The Lua methods are in determinism/physics/lua/weapon_lua.h. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_weapon_rng    default on (boot option bit 14): the draws are keyed
 *   native_gate_weapon_diag   default on (bit 13): the probe registers the fixture guns
 * Stops: 37 the hook could not be installed; 38 a keyed Move unwound or the thread had no random word. */

/* ---- Sites and records ---- */

/* Fixture guns are identified by actor and upgrade slot, never by the process-local ID order. */
#include "core/script_cuts.h"
#include "determinism/physics/weapon/types.h"
#include "determinism/physics/weapon/c_shared.h"
/* ---- Registration ---- */

/* 1 when the object hangs under the actor's ship (a walk up its parents). */
static int weapon_actor(void *object, unsigned actor) {
    unsigned char *entity = object;
    for (unsigned depth = 0; entity && depth < 16; depth++) {
        uint64_t id;
        unsigned char *next;
        if (!read_local(entity + 8, &id, 8)) {
            return 0;
        }
        if (entity == actor_components[actor - 1] && id == actor_ids[actor - 1]) {
            return 1;
        }
        if (!x4_component_read_parent_at(entity, &next, 8) || next == entity) {
            return 0;
        }
        entity = next;
    }
    return 0;
}
static int weapon_register(void *object, uint64_t id, unsigned actor, unsigned slot) {
    void *vtable;
    uint64_t actual;
    if (!actor_is_ship(actor) || slot < 1 || slot > WEAPON_SLOTS || !id || !read_local(object, &vtable, 8) ||
        (vtable != X4P(weapon_vtables[0]) && vtable != X4P(weapon_vtables[1])) ||
        !read_local((unsigned char *)object + 8, &actual, 8) || actual != id ||
        !weapon_actor(object, actor)) {
        return 0;
    }
    weapon_sample *s = &weapon_samples[actor - 1][slot - 1];
    if (s->object) {
        return s->object == object && s->id == id;
    }
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        for (unsigned j = 0; j < WEAPON_SLOTS; j++) {
            if (weapon_samples[i][j].object == object) {
                return 0;
            }
        }
    }
    s->object = object;
    s->id = id;
    ++weapon_registered;
    return 1;
}

/* ---- The keyed call ---- */

/* X4's Move with the keyed word; the caller's word and the context come back even when Move unwinds. */
static void weapon_execute(weapon_fn original, weapon_sample *s, unsigned actor, unsigned slot, uint64_t *rng,
                           void *self) {
    uint64_t saved = rng ? *rng : 0;
    const int restore_rng = weapon_seeded && rng;
    weapon_sample *outer = weapon_context;
    unsigned outer_actor = weapon_context_actor, outer_slot = weapon_context_slot;
    __try {
        if (restore_rng) {
            *rng = actor_seed(0x574541504f4e5f4dULL, stats.issued, actor, slot, s->calls, 0);
        }
        weapon_context = s;
        weapon_context_actor = actor;
        weapon_context_slot = slot;
        s->rng_before = rng ? *rng : 0;
        original(self);
        s->rng_after = rng ? *rng : 0;
    } __finally {
        DWORD error = GetLastError();
        weapon_context = outer;
        weapon_context_actor = outer_actor;
        weapon_context_slot = outer_slot;
        if (restore_rng) {
            *rng = saved;
        }
        if (AbnormalTermination()) {
            InterlockedIncrement64((volatile LONG64 *)&weapon_failures);
        }
        SetLastError(error);
    }
}

/* The hook in slot 674: a registered gun is keyed here; any other goes to the player fire fixture,
 * actor_all or X4. */
static void weapon_move(void *self) {
    if (fight_guns.weapon && fight_guns.weapon(self)) {
        return; /* it runs after the walk (core/gate/fight_guns.h) */
    }
    weapon_fn original = (weapon_fn)(X4P(WEAPON_MOVE));
    weapon_sample *s = NULL;
    unsigned actor = 0, slot = 0;
    /* Only a test fixture registers guns. Without one the 960 records (54 KB) were searched for every gun X4 moves
     * on the simulation thread: 2.2 ms a step on the busy save with sectors shared (26 Dec). */
    if ((weapon_registered || !x4_script_cut(SCRIPT_CUT_GUNS)) && stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread) {
        for (unsigned i = 0; i < ACTOR_CAPACITY && !s; i++) {
            for (unsigned j = 0; j < WEAPON_SLOTS; j++) {
                weapon_sample *candidate = &weapon_samples[i][j];
                if (candidate->object == self && *(uint64_t *)((unsigned char *)self + 8) == candidate->id) {
                    s = candidate;
                    actor = i + 1;
                    slot = j + 1;
                    break;
                }
            }
        }
    }
    if (!s) {
        if (stats.active && boot_phase == 3 && GetCurrentThreadId() == ui_thread && actor_all_on()) {
            actor_all_weapon_execute(original, self, actor_all_tls_rng());
        } else {
            original(self);
        }
        return;
    }
    if (s->tick != stats.issued) {
        s->tick = stats.issued;
        s->calls = 0;
    }
    ++s->calls;
    ++weapon_calls;
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    uint64_t *rng =
            tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
    if (!rng) {
        ++weapon_failures;
    }
    weapon_execute(original, s, actor, slot, rng, self);
}

/* ---- The vtable slots ---- */

/* One pointer compare-and-swap of a vtable entry. */
static int weapon_swap(unsigned index, void *expected, void *value) {
    unsigned entry = weapon_entries[index];
    DWORD old, ignored;
    if (!VirtualProtect(X4P(entry), 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)(X4P(entry)), value, expected);
    VirtualProtect(X4P(entry), 8, old, &ignored);
    return actual == expected;
}
static int weapon_owned(void) {
    for (unsigned i = 0; i < 2; i++) {
        if ((weapon_installed & (1 << i)) && *(void **)(X4P(weapon_entries[i])) != (void *)weapon_move) {
            return 0;
        }
    }
    return 1;
}
static void weapon_restore(void) {
    if (!weapon_installed) {
        return;
    }
    for (unsigned i = 0; i < 2; i++) {
        if (weapon_installed & (1 << i)) {
            if (weapon_swap(i, (void *)weapon_move, X4P(WEAPON_MOVE))) {
                weapon_installed &= ~(1 << i);
            }
        }
    }
    weapon_restored = weapon_installed == 0;
}

/* The fixed-tick and combat DLLs patch the same code: with either loaded the hook refuses. */
static int weapon_install(int seed) {
    if (!boot_mode || GetModuleHandleW(L"x4lan_fixedtick_64.dll") || GetModuleHandleW(L"x4mp_combat.dll") ||
        !hash_ok(X4P(WEAPON_MOVE), 32, "2f3c1a7982a384fd4036b3bbd5051f9bee25ce0946e9211136c7ddbfb1217993")) {
        return 0;
    }
    for (unsigned i = 0; i < 2; i++) {
        if (*(void **)(X4P(weapon_entries[i])) != X4P(WEAPON_MOVE)) {
            return 0;
        }
    }
    for (unsigned i = 0; i < 2; i++) {
        if (!weapon_swap(i, X4P(WEAPON_MOVE), (void *)weapon_move)) {
            weapon_restore();
            return 0;
        }
        weapon_installed |= 1 << i;
    }
    weapon_seeded = seed;
    return 1;
}
#else
#include "determinism/physics/weapon/rust.h"
#endif

/* Keep occupied rooms active through zone changes, including the simulation player's room when enabled.
 * Recompute outer rooms before their children. A guest temporarily presented as player one never
 * replaces the simulation player's room.
 * Room attention and native_gate_room_attention_player1 are enabled by default.
 * History: docs/native/history/pilot_room_attention.md */

#ifndef X4MP_RUST_PILOT_ROOM_ATTENTION /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in players/slots/pilot_slots.h unless named).
 *   prat_arm_check(base, &rva)   pilot_room_attention_lua gate.pilot_slots_room_attention(1, first)
 *                                (UI thread)
 *   prat_install(), prat_restore(), prat_intact(), prat_reset()   with the slots' hooks: seat, stop, tick
 * check
 *   prat_pass()                  pslot_pass: frame thread, live window, no scope open
 *   prat_status(out, size, n)    the pilot slots row: rat= and rat_why=
 *   prat_room_attention(room)    called by X4: slot 703 of the three room classes (any thread computing
 * attention)
 *   prat_on                      also pilot_join_modules.h (module bit 128) */

/* Switches.
 *   native_gate_pilot_slots_room_attention   on in every session
 *   native_gate_room_attention_player1     include the first player by default
 *   native_gate_pilot_slots_player_attention   keep seated players and computers active by default */

/* ---- X4 code: the room compute, SetAttention, the room vtables ---- */
#include "players/slots/pilot_room_attention/types.h"

/* ---- State ---- */

#include "players/slots/pilot_room_attention/c_shared.h"
static prat_compute_fn prat_compute_override; /* tests: in place of X4's compute */
static prat_set_fn prat_set_override; /* tests: in place of X4's SetAttention */
static volatile LONG64 prat_asked, prat_recomputed;
static struct {
    volatile LONG64 all, first, bays;
} prat_raises;
#define prat_raised prat_raises.all
#define prat_raised_first prat_raises.first
#define prat_raised_bays prat_raises.bays

/* ---- Entries and a player's room ---- */

#include "players/slots/pilot_room_attention/c_kept_entry.h"
/* Use the saved parent when the presentation scope is open on either side of the read. */
static unsigned char *prat_first_parent(void) {
    unsigned char *const p1 = pslot_p1;
    unsigned char *at = NULL;
    if (!prat_first || !p1) {
        return NULL;
    }
    const LONG before = InterlockedCompareExchange(&pres_parent_swapped, 0, 0);
    if (!x4_component_read_parent_at(p1, &at, 8)) {
        return NULL;
    }
    if (before || InterlockedCompareExchange(&pres_parent_swapped, 0, 0)) {
        at = pres_parent_saved;
    }
    return at;
}
static int prat_chain_has(unsigned char *at, const unsigned char *room) {
    for (unsigned depth = 0; at && depth < PRAT_DEPTH; depth++) {
        if (at == room) {
            return 1;
        }
        if (!x4_component_read_parent_at(at, &at, 8)) {
            break;
        }
    }
    return 0;
}
static unsigned prat_holder(const unsigned char *room) {
    if (!room) {
        return 0;
    }
    if (prat_chain_has(prat_first_parent(), room)) {
        return 1;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const pslot_slot *s = &pslots[k];
        unsigned char *at = NULL;
        if (!s->player || !s->seated || !pilot_slot_someone(k, stats.issued) ||
            !x4_component_read_parent_at(s->player, &at, 8)) {
            continue;
        }
        if (prat_chain_has(at, room)) {
            return k;
        }
    }
    return 0;
}
static int prat_is_bay(const unsigned char *room) {
    uintptr_t vtable = 0;
    return read_local(room, &vtable, 8) && vtable == (uintptr_t)(X4B(pnat_base, prat_vtables[PRAT_BAY]));
}
static int32_t prat_room_attention(void *room) {
    prat_compute_fn original = prat_compute_override;
    if (!original) {
        original = (prat_compute_fn)(void *)(X4B(pnat_base, PRAT_ROOM_COMPUTE));
    }
    const int32_t level = original(room);
    InterlockedIncrement64(&prat_asked);
    if (level < PRAT_INROOM) {
        const unsigned holder = prat_holder((const unsigned char *)room);
        if (holder) {
            InterlockedIncrement64(&prat_raised);
            if (holder == 1) {
                InterlockedIncrement64(&prat_raised_first);
            }
            if (prat_is_bay((const unsigned char *)room)) {
                InterlockedIncrement64(&prat_raised_bays);
            }
            return PRAT_INROOM;
        }
    }
    return level;
}
static int prat_is_room(const unsigned char *component) {
    uintptr_t vtable = 0;
    if (!component || !read_local(component, &vtable, 8)) {
        return 0;
    }
    for (unsigned i = 0; i < PRAT_VTABLES; i++) {
        if (vtable == (uintptr_t)(X4B(pnat_base, prat_vtables[i]))) {
            return 1;
        }
    }
    return 0;
}
/* Resolve the same function for the room and seated player passes. */
static prat_set_fn prat_setter(void) {
    return prat_set_override ? prat_set_override : (prat_set_fn)(X4B(pnat_base, PRAT_SET_ATTENTION));
}
/* Ask X4 to recompute a live room only while its current level is below inroom. */
static void prat_raise(unsigned char *room) {
    int32_t level = PRAT_INROOM;
    unsigned char live = 0;
    if (!prat_is_room(room) || !x4_component_read_attention_at(room, &level, 4) || level >= PRAT_INROOM ||
        !x4_component_read_in_universe_at(room, &live, 1) || !live) {
        return;
    }
    prat_setter()(room, 1);
    InterlockedIncrement64(&prat_recomputed);
}
static void prat_raise_chain(unsigned char *at) {
    unsigned char *chain[PRAT_DEPTH];
    unsigned n = 0;
    while (at && n < PRAT_DEPTH) {
        chain[n++] = at;
        if (!read_local(at + PRAT_PARENT, &at, 8)) {
            break;
        }
    }
    while (n) {
        prat_raise(chain[--n]);
    }
}
static void prat_pass(void) {
    if (!prat_installed) {
        return;
    }
    prat_raise_chain(prat_first_parent());
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const pslot_slot *s = &pslots[k];
        unsigned char *room = NULL;
        if (!s->player || !s->seated || !pilot_slot_someone(k, stats.issued) ||
            !read_local(s->player + PRAT_PARENT, &room, 8)) {
            continue;
        }
        prat_raise_chain(room);
    }
}

#include "players/slots/pilot_room_attention/c_kept.h"
static void prat_reset(void) {
    prat_asked = 0;
    prat_raised = 0;
    prat_recomputed = 0;
    prat_raised_first = 0;
    prat_raised_bays = 0;
}

/* ---- Status ---- */

/* The status's part, after n bytes of it: the new length, 0 when it does not fit; nothing while the option is
 * off. */
static int prat_status(char *out, size_t capacity, int n) {
    char why[32];
    if (n <= 0 || (size_t)n >= capacity) {
        return 0;
    }
    if (!prat_on && !prat_installed) {
        return n;
    }
    if (!strcmp(prat_why, "pins")) {
        snprintf(why, sizeof(why), "pins:%x", prat_failed_rva);
    } else {
        snprintf(why, sizeof(why), "%s", prat_why);
    }
    const int more = snprintf(out + n, capacity - (size_t)n,
                              " rat=%d:%lld/%lld/%lld rat_why=%s rat1=%d:%lld ratbay=%lld", prat_installed,
                              (long long)prat_asked, (long long)prat_raised, (long long)prat_recomputed, why,
                              prat_first, (long long)prat_raised_first, (long long)prat_raised_bays);
    if (more < 0 || (size_t)(n + more) >= capacity) {
        return 0;
    }
    return n + more;
}
#include "players/slots/pilot_room_attention/player.h"
#else
#include "players/slots/pilot_room_attention/rust.h"
#endif

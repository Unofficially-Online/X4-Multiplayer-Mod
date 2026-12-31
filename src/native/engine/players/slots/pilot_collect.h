/* Pilot collect: a slot 2..N ship picks up its own deployables and ware containers, as X4's player does.
 * X4's touch handlers give them back only to its own player's ship. Their vtable entries now run X4's handler
 * in slot k's scope when the toucher is slot k's ship; the collect sound plays on that client only.
 * Turn on: installed with pilot_death's notices (native_gate_pilot_death, default); the sound rule needs
 * native_gate_local_audio.
 * History: docs/native/history/pilot_collect.md */

#ifndef X4MP_RUST_PILOT_COLLECT /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in players/slots/pilot_death.h unless named).
 *   pkup_install()             with the death module's notices: its first pass (frame thread)
 *   pkup_restore()             at the stop
 *   pkup_status(out, size)     the pilot death row: collect= and collect_diag=
 *   pkup_touch_<kind>(...)     called by X4: slot 539 of the twelve vtables (each touch, simulation thread)
 *   pkup_sound(...)            called by X4: the handlers' collect sound calls, through the page's jumps */

#include "players/slots/pilot_collect/types.h"

/* ---- State and test hooks ---- */

#include "players/slots/pilot_collect/c_shared.h"
static volatile LONG64 pkup_scoped[PKUP_KINDS], pkup_refused, pkup_played, pkup_dropped;
static volatile LONG64
        pkup_diag[2][8]; /* a deployable's touches by player 1's ship [0] and by a slot's in its scope [1],
                          * by which of X4's own tests fail: 1 the flag, 2 the owner, 4 the occupied ship */
#include "players/slots/pilot_collect/c_shared_fn.h"
static pkup_touch_fn pkup_touch_test; /* tests: in place of X4's handlers */
static int (*pkup_enter_test)(unsigned k); /* tests: in place of the scope */
static void (*pkup_leave_test)(unsigned k);

/* ---- Which slot touched it ---- */

/* The slot whose ship touched this deployable (0: none, or X4's own player's, whom X4 serves itself). */
static unsigned pkup_slot_of(unsigned kind, const unsigned char *self, const unsigned char *other,
                             const unsigned char *toucher) {
    if (!pkup_on || kind >= PKUP_KINDS || !self || self != other || !toucher || pstk_scope_slot ||
        InterlockedCompareExchange(&pres_open, 0, 0)) {
        return 0;
    }
    void *first = NULL;
    if (pslot_p1 && pkup_fn.occupied) {
        pkup_fn.occupied(pslot_p1, &first);
    }
    unsigned found = 0;
    for (unsigned depth = 0; toucher && depth < PKUP_DEPTH && !found; depth++) {
        if (toucher == first) {
            return 0;
        }
        for (unsigned k = 2; k <= PILOT_SLOTS && !found; k++) {
            const pslot_slot *s = &pslots[k];
            if (s->seated && !s->walking && s->player && s->ship == toucher) {
                found = k;
            }
        }
        if (!found && !read_local(toucher + PKUP_PARENT, &toucher, 8)) {
            return 0;
        }
    }
    if (!found || !pkup_kinds[kind].ship) {
        return found;
    }
    /* a ship: only one of the deployable kind (X4's branch asks the same) */
    const void *macro = NULL;
    const unsigned char *data = NULL;
    int32_t is = 0;
    if (!pkup_fn.ship_data || !read_local(self + PKUP_MACRO, &macro, 8) || !macro ||
        !(data = pkup_fn.ship_data(macro)) || !read_local(data + PKUP_SHIP_KIND, &is, 4) ||
        is != PKUP_SHIP_DEPLOYABLE) {
        return 0;
    }
    return found;
}
/* X4's own tests of a deployable's handler before the take, as the player `player` would meet them (a
 * diagnosis: the row's collect_diag; 0: all pass, the take then asks only for room in the hold). Pure reads
 * and getters. */
static unsigned pkup_check(const unsigned char *self, const unsigned char *toucher, unsigned char *player) {
    unsigned mask = 0;
    unsigned char flag = 0;
    void *vt = NULL, *faction = NULL, *occupied = NULL;
    void *(*owner)(const void *) = NULL;
    if (!read_local(self + PKUP_FLAG, &flag, 1) || flag) {
        mask |= 1;
    }
    if (!read_local(self, &vt, 8) || !vt || !read_local(X4B(pnat_base, PKUP_PLAYER_FACTION), &faction, 8) ||
        !read_local((const unsigned char *)vt + PKUP_OWNER, &owner, 8) || !owner || owner(self) != faction) {
        mask |= 2;
    }
    if (!player || !pkup_fn.occupied) {
        mask |= 4;
    } else {
        pkup_fn.occupied(player, &occupied);
        if (occupied != (void *)toucher) {
            mask |= 4;
        }
    }
    return mask;
}

/* ---- The touch wrappers ---- */

static int mpp_faction_enter(unsigned k); /* players/missions/mission_owners: slot k's company as the player's */
static void mpp_faction_leave(unsigned k);

static void pkup_touch(unsigned kind, void *self, void *other, double time, void *toucher, uint64_t a5,
                       uint64_t a6, uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11,
                       uint64_t a12) {
    const pkup_touch_fn original = pkup_touch_test
                                           ? pkup_touch_test
                                           : (pkup_touch_fn)(void *)(X4B(pnat_base, pkup_kinds[kind].target));
    const unsigned k = pkup_slot_of(kind, self, other, toucher);
    int entered = 0;
    const int diag =
            kind < PKUP_TOWER && !pkup_touch_test && pkup_on && self == other && toucher && !pstk_scope_slot;
    if (k) {
        entered = pkup_enter_test ? pkup_enter_test(k) : pslot_enter(k);
        if (entered) {
            InterlockedIncrement64(&pkup_scoped[kind]);
        } else {
            InterlockedIncrement64(&pkup_refused);
        }
        if (entered && diag) {
            InterlockedIncrement64(&pkup_diag[1][pkup_check(self, toucher, pslots[k].player) & 7u]);
        }
    } else if (diag && pslot_p1 && pkup_fn.occupied) {
        void *first = NULL;
        pkup_fn.occupied(pslot_p1, &first);
        if (first == toucher) {
            InterlockedIncrement64(&pkup_diag[0][pkup_check(self, toucher, pslot_p1) & 7u]);
        }
    }
    /* X4 gives a blueprint to a ship of the player's company only (0: one company for all) */
    const int company = entered && kind == PKUP_LEARN && !pkup_enter_test && mpp_faction_enter(k);
    original(self, other, time, toucher, a5, a6, a7, a8, a9, a10, a11, a12);
    if (company) {
        mpp_faction_leave(k);
    }
    if (entered) {
        if (pkup_leave_test) {
            pkup_leave_test(k);
        } else {
            (void)pslot_leave(k);
        }
    }
}
#define PKUP_TOUCH(kind, fn)                                                                          \
    static void fn(void *self, void *other, double time, void *toucher, uint64_t a5, uint64_t a6,     \
                   uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11, uint64_t a12) { \
        pkup_touch(kind, self, other, time, toucher, a5, a6, a7, a8, a9, a10, a11, a12);              \
    }
PKUP_TOUCH(PKUP_NAV, pkup_touch_nav)
PKUP_TOUCH(PKUP_PROBE, pkup_touch_probe)
PKUP_TOUCH(PKUP_SAT, pkup_touch_sat)
PKUP_TOUCH(PKUP_TOWER, pkup_touch_tower)
PKUP_TOUCH(PKUP_WARES, pkup_touch_wares)
PKUP_TOUCH(PKUP_LEARN, pkup_touch_learn)
#include "players/slots/pilot_collect/c_kept_touches.h"

/* ---- The sound ---- */

/* A handler's "collect_drop": on the client of the slot whose scope is open (slot 1 outside), when the sound
 * words are split (native_gate_local_audio on); otherwise as it came. */
static __attribute__((noinline)) uint64_t pkup_sound(void *manager, void *id, void *emitter, uint64_t a4,
                                                     uint64_t a5, uint64_t a6, uint64_t a7, uint64_t a8,
                                                     uint64_t a9, uint64_t a10, uint64_t a11, uint64_t a12,
                                                     uint64_t a13, uint64_t a14, uint64_t a15) {
    const unsigned source = pstk_scope_slot ? pstk_scope_slot : 1u;
    if (laud_on && stats.active && source != stats.slot) {
        InterlockedIncrement64(&pkup_dropped);
        return 0;
    }
    InterlockedIncrement64(&pkup_played);
    return pkup_fn.sound(manager, id, emitter, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15);
}

#include "players/slots/pilot_collect/c_kept.h"

/* ---- Status ---- */

static int pkup_status(char *out, size_t capacity) {
    long long scoped = 0;
    for (unsigned i = 0; i < PKUP_KINDS; i++) {
        scoped += (long long)pkup_scoped[i];
    }
    const int n = snprintf(
            out, capacity,
            " collect=%d/%d/%lld/%lld/%lld:%lld nav:probe:sat:tower:wares:learn=%lld:%lld:%lld:%lld:%lld:%lld collect_why=%s",
            pkup_installed, (int)PKUP_KINDS, scoped, (long long)pkup_refused, (long long)pkup_played,
            (long long)pkup_dropped, (long long)pkup_scoped[PKUP_NAV], (long long)pkup_scoped[PKUP_PROBE],
            (long long)pkup_scoped[PKUP_SAT], (long long)pkup_scoped[PKUP_TOWER],
            (long long)pkup_scoped[PKUP_WARES], (long long)pkup_scoped[PKUP_LEARN], pkup_why);
    if (n <= 0 || (size_t)n >= capacity) {
        return 0;
    }
    int m = n;
    for (unsigned r = 0; r < 2 && m > 0 && (size_t)m < capacity; r++) {
        m += snprintf(out + m, capacity - (size_t)m, r ? " slot:" : " collect_diag=p1:");
        for (unsigned i = 0; i < 8 && m > 0 && (size_t)m < capacity; i++) {
            m += snprintf(out + m, capacity - (size_t)m, "%s%lld", i ? "/" : "", (long long)pkup_diag[r][i]);
        }
    }
    return m > 0 && (size_t)m < capacity ? m : 0;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/slots/pilot_collect/rust_check.h"
#endif
#else
#include "players/slots/pilot_collect/rust.h"
#endif

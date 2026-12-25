/* Pilot attack: a slot ship's shot counts as its player's own attack, as X4 counts player 1's.
 * X4 has one rule for "the player's shot", so slot 2..N shots were NPC attacks: no relation loss, no police,
 * no turning hostile, no bail-out roll. Here X4's decision, its posts and its relation and claim calls ask
 * which slot's player controls the shooter, and the answer goes to that player (and its own company).
 * Turn on: armed with the fire lease, native_gate_pilot_fire = 'record' (session default); stop reason 240.
 * Limits: missiles stay X4's; ApplyHit's statistics stay slot 1's.
 * History: docs/native/history/pilot_attack.md */

#ifndef X4MP_RUST_PILOT_ATTACK /* the C module; Rust: src/native/rust/engine */
/* Entry points.
 *   patk_arm()                players/slots/pilot_fire.h: with the fire lease's arm (UI thread, before the
 *                             first tick); a refusal refuses the lease too
 *   patk_check()              core/gate.c every gate tick; 0 stops with PATK_STOP_REASON
 *   patk_restore()            core/gate.c at the stop: the sites back by CAS; the page stays
 *   patk_status(out, size)    pilot_fire's status row
 *   patk_post, patk_owner_post, patk_owner_answer, patk_manual, patk_rel_add, patk_rel_set, patk_claim
 *                             called by X4 through the page's stubs */

/* Switches.
 *   native_gate_pilot_fire   'record' (default) arms this with the fire lease */

#include "players/slots/pilot_attack/types.h"

/* ---- State and test hooks ---- */

static int patk_installed, patk_done, patk_restored, patk_pins_checked;
static unsigned char *patk_page;
static volatile LONG64 patk_own, patk_group, patk_slot[PILOT_SLOTS + 1], patk_told, patk_unscoped,
        patk_owner_posts, patk_failures;
static volatile LONG64 patk_boost[PILOT_SLOTS + 1], patk_stray, patk_owner_calls,
        patk_owner_last; /* [0]: X4's own yes */
static volatile LONG64 patk_company[PILOT_SLOTS + 1], patk_fleet_posts, patk_faction,
        patk_relations[PILOT_SLOTS + 1], patk_claims[PILOT_SLOTS + 1];
#include "players/slots/pilot_attack/c_shared.h"
static const char *patk_stage = "off";
static void *(*patk_slot_faction_test)(unsigned k); /* tests: slot k's own faction */
static unsigned char *(*patk_singleton_test)(void); /* tests: the universe player */
static void (*patk_told_test)(unsigned k, unsigned char *event,
                              double time); /* tests: in place of slot k's scope and forward */

/* ---- X4's rule: whose shot ---- */

/* X4's rule: the player's controlled ship, or NULL. */
static unsigned char *patk_controlled(unsigned char *player) {
    void **vtable = NULL, *entry = NULL;
    unsigned char **at = NULL, **end = NULL, *first = NULL, *c = NULL;
    if (!player || !read_local(player, &vtable, 8) || !vtable ||
        !read_local((unsigned char *)vtable + PATK_CONTROLLING, &entry, 8) || !entry ||
        !((unsigned char (*)(void *, unsigned char))entry)(player, 0)) {
        return NULL;
    }
    if (!read_local(player + 0x308, &at, 8) || !read_local(player + 0x310, &end, 8) || !at || end < at ||
        end - at > 4096) {
        return NULL;
    }
    for (; at < end && !first; at++) {
        if (!read_local(at, &first, 8)) {
            return NULL;
        }
    }
    if (!first || !read_local(player + 0x70, &c, 8)) {
        return NULL;
    }
    for (unsigned depth = 0; c && depth < PATK_DEPTH; depth++) {
        void *is = NULL;
        if (!read_local(c, &vtable, 8) || !vtable ||
            !read_local((unsigned char *)vtable + PATK_IS_CLASS, &is, 8) || !is) {
            return NULL;
        }
        if (((unsigned char (*)(void *, int))is)(c, PATK_CLASS_CONTROLLED)) {
            return c == first ? c : NULL;
        }
        unsigned char *parent = NULL;
        if (!read_local(c + 0x70, &parent, 8) || parent == c) {
            return NULL;
        }
        c = parent;
    }
    return NULL;
}
static unsigned char *patk_singleton(void) {
    unsigned char *universe = NULL, *player = NULL;
    if (patk_singleton_test) {
        return patk_singleton_test();
    }
    return read_local(X4P(VPL_UNIVERSE), &universe, 8) && universe &&
                           read_local(universe + VPS_SINGLETON, &player, 8)
                   ? player
                   : NULL;
}
/* Slot 1's player: the canonical one the slot module latched, else the singleton (no scopes without it). */
static unsigned char *patk_player1(void) {
    return pslot_p1 ? pslot_p1 : pstk_scope_slot ? NULL : patk_singleton();
}
/* Whose shot: the slot (1..N) whose player controls `ship` by X4's rule, else 0. The same answer on every
 * client. */
static unsigned patk_slot_of_ship(const unsigned char *ship) {
    if (!ship) {
        return 0;
    }
    unsigned char *p1 = patk_player1();
    if (p1 && patk_controlled(p1) == ship) {
        return 1;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].player && patk_controlled(pslots[k].player) == ship) {
            return k;
        }
    }
    return 0;
}

/* ---- The decision and the posts ---- */

/* The stub's question at 0x520172: the player the attack is posted on, NULL for the attacked-by path. */
static unsigned char *patk_attacker(unsigned char *shooter, unsigned char *controlled,
                                    unsigned char *player) {
    if (player && shooter == controlled) {
        InterlockedIncrement64(&patk_own);
        return player;
    } /* X4's own answer */
    const unsigned k = player ? patk_slot_of_ship(shooter) : 0;
    unsigned char *const p = k == 1 ? patk_player1() : k ? pslots[k].player : NULL;
    if (p && p != player) {
        InterlockedIncrement64(&patk_slot[k]);
        return p;
    }
    InterlockedIncrement64(&patk_group);
    return NULL;
}
/* The player path's post (0x5201ba). Slot k's player (k >= 2): the scripts nobody owns hear it first, inside
 * slot k's scope, then X4's post on P_k (which drops it unless one of slot k's own cues listens). Anyone
 * else: X4's post. The scripts hear it with slot k's faction as the player faction (mpp_faction_enter: a
 * player's own company in factions mode; coop: the same faction, nothing changes), as slot k's notice frames
 * run: md.Notifications.PlayerOwnedShipAttacks asks $attacker.isplayerowned (the true owner against
 * g_PlayerFaction) before the pilot bails and leaves the ship to be claimed; its frame is no notice frame. */
static void patk_post(unsigned char *source, unsigned char *event, double time, unsigned char immediate) {
    unsigned k = 0;
    for (unsigned j = 2; source && j <= PILOT_SLOTS && !k; j++) {
        if (pslots[j].player == source) {
            k = j;
        }
    }
    int entered = 0;
    if (k && patk_told_test) {
        const int faction = mpp_faction_enter(k);
        patk_told_test(k, event, time);
        InterlockedIncrement64(&patk_told);
        if (faction) {
            mpp_faction_leave(k);
            InterlockedIncrement64(&patk_faction);
        }
    } else if (k) {
        entered = pstk_scope_slot == k ? 0 : pslot_enter(k);
        if (pstk_scope_slot == k) {
            const int faction = mpp_faction_enter(k);
            pvehk_forward(k, event, time);
            InterlockedIncrement64(&patk_told);
            if (faction) {
                mpp_faction_leave(k);
                InterlockedIncrement64(&patk_faction);
            }
        } else {
            InterlockedIncrement64(&patk_unscoped);
        }
    }
    ((void (*)(void *, void *, double, unsigned char))(void *)(X4P(PATK_POST)))(source, event, time,
                                                                                immediate);
    if (entered) {
        (void)pslot_leave(k);
    }
}
/* Object::vfunc126's post (0x6d0cd4): a player-owned object attacked something, and X4 tells the universe
 * player (PlayerOwnedObjectAttackedObjectEvent, the attacker's ID at +0x28; MD
 * event_player_owned_attacked_object). The bail-out of a crewed target is decided there (notifications.xml
 * PlayerOwnedShipAttacks: hull below 75 %, shield below 20 %, a chance quartered unless the attacker is
 * player.occupiedship, every 30 s; the pilot bails when the rest of the crew has). Outside every scope that
 * player is player 1, so slot k's ship got a quarter of the chance and player 1's lines. When the attacker is
 * the ship slot k's player controls, the event goes to P_k as the attack itself does (patk_post). */
static uint64_t patk_ship_runtime(unsigned k) {
    unsigned char *ship = pslots[k].player ? patk_controlled(pslots[k].player) : NULL;
    uint64_t id = 0;
    return ship && read_local(ship + 8, &id, 8) ? id : 0;
}
/* vfunc126's owner call (0x6d0b99): X4 posts the player-owned attack only for an attacker the player faction
 * owns. In factions mode slot k's ship and fleet belong to slot k's own company (x4lan_player<k>), so nothing
 * was posted and no bail was rolled for player 2..N. The owner a slot's company: X4's player faction of the
 * moment (the attack is a player's, as player 1's company's is), and the slot is remembered for the post that
 * follows on this thread. Coop: every slot is the player faction, X4's own answer. */
static __attribute__((noinline)) void *patk_owner_answer(void *object) {
    void *owner = patk_owner_test ? patk_owner_test(object) : uitrade_owner(object);
    void *volatile *cell = patk_cell_test ? patk_cell_test() : uitrade_player_faction();
    void *now = cell ? *cell : NULL;
    patk_owner_slot = 0;
    if (!owner || !now || owner == now) {
        return owner;
    }
    for (unsigned k = 2; k <= pilot_slot_count && k <= PILOT_SLOTS; k++) {
        unsigned char *ship = pilot_slots[k - 1].object;
        if (!ship) {
            continue;
        }
        /* a ship they gave to another player names that one's company, not theirs */
        void *const company =
                uitrade_ship_given(k, ship)
                        ? (patk_slot_faction_test ? patk_slot_faction_test(k) : uitrade_slot_faction(k))
                        : (patk_owner_test ? patk_owner_test(ship) : uitrade_owner(ship));
        if (company == owner) {
            patk_owner_slot = k;
            InterlockedIncrement64(&patk_company[k]);
            return now;
        }
    }
    return owner;
}
static void patk_owner_post(unsigned char *source, unsigned char *event, double time,
                            unsigned char immediate) {
    uint64_t id = 0;
    unsigned k = 0;
    const unsigned company = patk_owner_slot;
    patk_owner_slot = 0;
    InterlockedIncrement64(&patk_owner_calls);
    if (event && read_local(event + 0x28, &id, 8) && id) {
        InterlockedExchange64(&patk_owner_last, (LONG64)id);
    }
    if (id) {
        for (unsigned j = 2; j <= PILOT_SLOTS && !k; j++) {
            if (patk_ship_runtime(j) == id) {
                k = j;
            }
        }
    }
    if (k) {
        InterlockedIncrement64(&patk_owner_posts);
        patk_post(pslots[k].player, event, time, immediate);
        return;
    }
    /* another ship of slot k's own company: on P_k, as player 1's fleet's goes to player 1 (the roll's
     * quarter chance) */
    if (company && pslots[company].player) {
        InterlockedIncrement64(&patk_fleet_posts);
        patk_post(pslots[company].player, event, time, immediate);
        return;
    }
    ((void (*)(void *, void *, double, unsigned char))(void *)(X4P(PATK_POST)))(source, event, time,
                                                                                immediate);
}

/* ---- The relation boost ---- */

/* The relation boost's question at 0x520628: is this weapon's shot the player's own (1: X4's full weight).
 * X4's answer first (the controller's vfunc +0x80); else a gun the fire lease holds for the slot whose ship
 * is the attacker, with the lease's Mindless controller on it, is that slot's player's aimed gun. X4 asks
 * this only after it found its player controlling the attacker. */
static unsigned char patk_manual(unsigned char *weapon, unsigned char *attacker) {
    unsigned char *controller = NULL;
    void **vtable = NULL, *players = NULL;
    if (!weapon || !read_local(weapon + PATK_WEAPON_CONTROLLER, &controller, 8) || !controller) {
        InterlockedIncrement64(&patk_stray);
        return 0;
    }
    if (read_local(controller, &vtable, 8) && vtable &&
        read_local((unsigned char *)vtable + PATK_CONTROLLER_PLAYERS, &players, 8) && players &&
        ((unsigned char (*)(void *))players)(controller)) {
        InterlockedIncrement64(&patk_boost[0]);
        return 1;
    }
    if (attacker && pfire_is(controller, PFIRE_MINDLESS_VTABLE)) {
        for (unsigned i = 0; i < pilot_slot_count && i < PILOT_SLOTS; i++) {
            const pfire_slot *f = &pfire_slots[i];
            if (!f->leased || pilot_slots[i].object != attacker) {
                continue;
            }
            for (unsigned g = 0; g < f->count && g < PFIRE_GUNS; g++) {
                if (f->guns[g].object == weapon && f->guns[g].controller == controller) {
                    InterlockedIncrement64(&patk_boost[i + 1]);
                    return 1;
                }
            }
        }
    }
    InterlockedIncrement64(&patk_stray);
    return 0;
}

/* ---- Own companies ---- */

/* Own companies: what an attack costs in reputation (md.Notifications.IllegalActivityRetaliate:
 * add_faction_relation faction="faction.player" otherfaction="$lawnpc.owner"; the police's own answer, signal
 * 'police', names the attacker's ship already). MD folds faction.player into player 1's faction when the
 * script is loaded, so a slot k's frame that runs with slot k's faction as the player faction
 * (mpp_faction_open: its notices, its owned missions, the shared scripts that hear its attack;
 * g_PlayerFaction is slot k's there) still charged player 1's company. Both calls of
 * FactionRelationAction::Execute are calls of the page's +0xd0 / +0xe0: inside slot k's faction scope player
 * 1's faction on either side is slot k's, as every engine call there sees it. Outside, and in coop (no scope
 * opens: the same faction), X4's own call. The same on every client (the scope is the simulation's). Status
 * relations=. */
#include "players/slots/pilot_attack/c_shared_relations.h"
static patk_rel_add_fn patk_rel_add_test;
static patk_rel_set_fn patk_rel_set_test; /* tests: X4's two calls */
static void *patk_rel_side(void *faction) {
    const unsigned k = mpp_faction_open;
    if (k >= 2 && k <= PILOT_SLOTS && faction && faction == mpp_faction_saved && mpp_faction_put) {
        InterlockedIncrement64(&patk_relations[k]);
        return mpp_faction_put;
    }
    if (!k && faction && faction == (patk_true_cell_test ? *patk_true_cell_test() : fpres_true_player())) {
        InterlockedIncrement64(&patk_relations[1]); /* player 1's own */
    }
    return faction;
}
static __attribute__((noinline)) uint64_t patk_rel_add(void *faction, void *other, float value, int reason) {
    faction = patk_rel_side(faction);
    other = patk_rel_side(other);
    return (patk_rel_add_test ? patk_rel_add_test
                              : (patk_rel_add_fn)(void *)(X4P(PATK_REL_ADD)))(faction, other, value, reason);
}
static __attribute__((noinline)) uint64_t patk_rel_set(void *faction, void *other, float value, int reason,
                                                       unsigned char flag) {
    faction = patk_rel_side(faction);
    other = patk_rel_side(other);
    return (patk_rel_set_test ? patk_rel_set_test : (patk_rel_set_fn)(void *)(X4P(PATK_REL_SET)))(
            faction, other, value, reason, flag);
}
/* Own companies: a ship claimed with the suit's repair laser (md.SignalLeaks.PlayerScannedClaimLeak:
 * claim_ship target="$ship" pilot="player.entity" faction="faction.player", heard by slot k inside its scope)
 * went to player 1's company: faction.player is folded at load. ClaimShipAction::Execute's call of the
 * target's Claim (vfunc +0x1f40, 0xbbe38d, crosses a 16-byte block: written whole) is a call of the page's
 * +0xf0, and so is the pilot= path's call r9 (0xbbe301: mov r9 loads the stub instead of the vfunc;
 * md.SignalLeaks names a pilot): a claim for X4's player faction by slot k's player entity (k >= 2) is for
 * slot k's own company, made inside slot k's faction scope so that Claim's own player test (its post on the
 * universe's player, slot k's there: the claimed-ship notice) holds as for player 1. Coop: slot k's company
 * is the player faction, X4's own call. The same on every client (the MD frame and the slot's ship are the
 * simulation's). Status claims= per slot. */
static __attribute__((noinline)) uint64_t patk_claim(void *ship, void *pilot, void *faction) {
    unsigned k = 0;
    for (unsigned j = 2; pilot && j <= PILOT_SLOTS && !k; j++) {
        if (pslots[j].player == pilot) {
            k = j;
        }
    }
    void *const player = patk_true_cell_test ? *patk_true_cell_test() : fpres_true_player();
    void *const own = k && faction && faction == player
                              ? (patk_slot_faction_test ? patk_slot_faction_test(k) : uitrade_slot_faction(k))
                              : NULL;
    int scope = 0;
    if (own && own != player) {
        faction = own;
        scope = mpp_faction_enter(k);
        InterlockedIncrement64(&patk_claims[k]);
    }
    void **vtable = *(void ***)ship;
    const uint64_t r = ((patk_claim_fn)vtable[PATK_CLAIM_SLOT / 8])(ship, pilot, faction);
    if (scope) {
        mpp_faction_leave(k);
    }
    return r;
}

#include "players/slots/pilot_attack/c_kept.h"

/* ---- Status ---- */

static int patk_status(char *out, size_t capacity) {
    int n = snprintf(out, capacity,
                     "attacks=%s own=%lld group=%lld told=%lld unscoped=%lld owner=%lld slots=", patk_stage,
                     (long long)patk_own, (long long)patk_group, (long long)patk_told,
                     (long long)patk_unscoped, (long long)patk_owner_posts);
    for (unsigned k = 1; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s%lld", k > 1 ? "/" : "", (long long)patk_slot[k]);
    }
    if (n > 0 && (size_t)n < capacity) {
        n += snprintf(out + n, capacity - (size_t)n, " boosts=%lld", (long long)patk_boost[0]);
    }
    for (unsigned k = 1; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "/%lld", (long long)patk_boost[k]);
    }
    if (n > 0 && (size_t)n < capacity) {
        n += snprintf(out + n, capacity - (size_t)n,
                      " stray=%lld owner_calls=%lld owner_last=%016llx fleet=%lld faction=%lld company=",
                      (long long)patk_stray, (long long)patk_owner_calls, (unsigned long long)patk_owner_last,
                      (long long)patk_fleet_posts, (long long)patk_faction);
    }
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s%lld", k > 2 ? "/" : "", (long long)patk_company[k]);
    }
    if (n > 0 && (size_t)n < capacity) {
        n += snprintf(out + n, capacity - (size_t)n,
                      " relations1=%lld relations=", (long long)patk_relations[1]);
    }
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s%lld", k > 2 ? "/" : "",
                      (long long)patk_relations[k]);
    }
    if (n > 0 && (size_t)n < capacity) {
        n += snprintf(out + n, capacity - (size_t)n, " claims=");
    }
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s%lld", k > 2 ? "/" : "", (long long)patk_claims[k]);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/slots/pilot_attack/rust_check.h"
#endif
#else
#include "players/slots/pilot_attack/rust.h"
#endif

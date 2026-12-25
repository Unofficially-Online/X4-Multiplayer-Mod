/* Pilot bomb: the suit's bomb launcher works for every player, from the replayed records.
 * In a session X4's trigger bytes stay 0, so no launcher shot. A launcher's Move runs X4's Move in its slot's
 * scope, with the slot's triggers of the tick and its recorded camera pick in place, then puts them back.
 * Turn on: native_gate_pilot_bomb = true (session default; needs pilot_fire; stop 258). Windows only.
 * Limits: no pick without the window's focus (X4 picks from the cursor).
 * History: docs/native/history/pilot_bomb.md */

#ifndef X4MP_RUST_PILOT_BOMB /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The launcher's Move (U::BombLauncher vtable slot 674) finds the slot whose ship or suit holds the launcher.
 * For a slot 2..N it enters the slot's scope, where X4's player is P_k. The player's camera pick is the
 * slot's recorded one of this tick and the four trigger bytes are the slot's triggers; X4's Move runs as for
 * its own player and decides the shot, the throw and the detonation; then the bytes and the pick go back. A
 * launcher of no slot and a call off the frame thread run X4's Move as it is; outside the live window, or
 * where the slot's scope cannot open, it runs with the bytes 0. */

/* Entry points (the gate.* calls are in pilot_bomb_lua.h).
 *   pbomb_arm()                    gate.pilot_bomb(): in a session, UI thread, stock piloting on
 *   pbomb_check()                  core/gate.c, every gate tick: 0 stops with 258
 *   pbomb_uninstall()              core/gate.c at the stop: the vtable slot back
 *   pbomb_status(out, capacity)    gate.pilot_bomb_status(): the PILOT_BOMB row
 *   pbomb_capture_pick(record)     players/input/pilot_stock.h: the capturing client, a tick with the trigger
 *   pbomb_move(launcher, ...)      X4: U::BombLauncher's vtable slot 674, every launcher's Move */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_pilot_bomb    true (default); needs native_gate_pilot_fire
 *   gate.pilot_bomb_script    test only, never a session's: a capture without a pick takes the soft target
 * Arming refused (pbomb_why): late, stock, pins, slot.
 * Stop: PBOMB_STOP_REASON (258); pbomb_check_why: slot_lost (the vtable slot not ours), scope_leave. */

/* ---- Stop reason and X4's facts ---- */
#include "players/slots/pilot_bomb/types.h"

/* ---- State ---- */

#include "players/slots/pilot_bomb/c_shared.h"
static unsigned (*pbomb_slot_test)(unsigned char *launcher); /* tests: in place of pbomb_slot_of's walk */
static unsigned char *(*pbomb_find_test)(uint64_t pick); /* tests: in place of the portable ID's lookup */
static int pbomb_thread_any; /* tests: any thread is the frame thread */
static int pbomb_live_any; /* tests: the pilot window is live */
static int (*pbomb_enter_test)(unsigned k), (*pbomb_leave_test)(unsigned k); /* tests: the slot scope */
static uint64_t (*pbomb_portable_test)(uint64_t runtime); /* tests: the portable ID of a runtime ID */
static volatile LONG64 pbomb_moves, pbomb_elsewhere, pbomb_other, pbomb_idle, pbomb_refused,
        pbomb_slots[PILOT_SLOTS + 1], pbomb_shots[PILOT_SLOTS + 1], pbomb_detonations[PILOT_SLOTS + 1],
        pbomb_picks[PILOT_SLOTS + 1], pbomb_pick_lost, pbomb_leave_fails, pbomb_captured, pbomb_capture_none,
        pbomb_capture_unportable, pbomb_capture_from[2], pbomb_capture_script, pbomb_classes[PBOMB_CLASSES];
static int pbomb_script; /* gate.pilot_bomb_script: test only, the soft target as this client's pick */
/* The last capture's raw picks (status raw=): the presented player's weapon and cursor picks, then X4's. */
static float pbomb_raw_distance[2][2] = {{-2.0f, -2.0f}, {-2.0f, -2.0f}};
static unsigned char pbomb_raw_component[2][2];
static uint64_t pbomb_last_tick;
static unsigned pbomb_last_slot;

/* ---- Lookups ---- */

#include "players/slots/pilot_bomb/c_shared_lookups.h"
static unsigned char *pbomb_singleton(void) {
    unsigned char *universe = pbomb_load(X4P(PBOMB_UNIVERSE));
    return universe ? pbomb_load(universe + PBOMB_PLAYER) : NULL;
}
/* The slot whose vehicle (resolved ship or suit) holds the launcher; 0 none. */
static unsigned pbomb_slot_of(unsigned char *launcher) {
    if (pbomb_slot_test) {
        return pbomb_slot_test(launcher);
    }
    for (unsigned k = 1; launcher && k <= PILOT_SLOTS; k++) {
        const pilot_slot *s = &pilot_slots[k - 1];
        if (s->object && !s->dead && pfire_under(launcher, s->object) && !uitrade_ship_given(k, s->object)) {
            return k;
        }
    }
    return 0;
}
static void pbomb_note_class(const unsigned char *launcher) {
    unsigned char *controller = pbomb_load(launcher + PBOMB_CONTROLLER),
                  *vtable = controller ? pbomb_load(controller) : NULL;
    InterlockedIncrement64(&pbomb_classes[!controller                              ? PBOMB_CLASS_NONE
                                          : vtable == X4P(PBOMB_CONTROLLER_VTABLE) ? PBOMB_CLASS_PLAYER
                                          : vtable == X4P(PFIRE_MINDLESS_VTABLE)   ? PBOMB_CLASS_MINDLESS
                                                                                   : PBOMB_CLASS_OTHER]);
}
static unsigned char *pbomb_component(uint64_t pick) {
    if (pbomb_find_test) {
        return pbomb_find_test(pick);
    }
    /* a saved ID, a slot ship built after a death, or an object made in the session (hit_native's lookup) */
    const uint64_t runtime = hitn_runtime_of(pick);
    return runtime ? pfire_find(runtime) : NULL;
}

/* ---- The Move ---- */

/* The slot's pick of this tick into the player's pick block (none: distance -1, no component). */
static void pbomb_write_pick(unsigned char *player, unsigned k, uint64_t tick) {
    unsigned char block[PBOMB_PICK_BYTES];
    const pstk_pick_state *p = &pstk_picks[k - 1];
    unsigned char *component = NULL;
    float none = -1.0f;
    memcpy(block, player + PBOMB_PICK, sizeof(block));
    if (p->tick == tick && p->pick) {
        component = pbomb_component(p->pick);
        if (!component) {
            InterlockedIncrement64(&pbomb_pick_lost);
        }
    }
    if (component) {
        memcpy(block, p->point, 16);
        memcpy(block + PBOMB_PICK_VECTOR, p->vector, 16);
        memcpy(block + PBOMB_PICK_DISTANCE, &p->distance, 4);
        InterlockedIncrement64(&pbomb_picks[k]);
    } else {
        memset(block, 0, PBOMB_PICK_DISTANCE);
        memcpy(block + PBOMB_PICK_DISTANCE, &none, 4);
    }
    memcpy(block + PBOMB_PICK_COMPONENT, &component, 8);
    memcpy(player + PBOMB_PICK, block, sizeof(block));
}
/* The four trigger bytes (keys and axes of the primary and the secondary trigger). */
static void pbomb_bytes(unsigned char out[4]) {
    out[0] = *(volatile unsigned char *)X4P(PBOMB_FIRE_KEYS);
    out[1] = *(volatile unsigned char *)X4P(PBOMB_FIRE_AXES);
    out[2] = *(volatile unsigned char *)X4P(PBOMB_FIRE2_KEYS);
    out[3] = *(volatile unsigned char *)X4P(PBOMB_FIRE2_AXES);
}
static void pbomb_set_bytes(const unsigned char in[4]) {
    *(volatile unsigned char *)X4P(PBOMB_FIRE_KEYS) = in[0];
    *(volatile unsigned char *)X4P(PBOMB_FIRE_AXES) = in[1];
    *(volatile unsigned char *)X4P(PBOMB_FIRE2_KEYS) = in[2];
    *(volatile unsigned char *)X4P(PBOMB_FIRE2_AXES) = in[3];
}
/* X4's Move with the four bytes 0 (a slot that cannot act now): no shot, no detonation, the rest as X4's. */
static void pbomb_neutral(void *launcher, void *a2, void *a3, void *a4) {
    unsigned char saved[4], zero[4] = {0, 0, 0, 0};
    pbomb_bytes(saved);
    pbomb_set_bytes(zero);
    pbomb_original(launcher, a2, a3, a4);
    pbomb_set_bytes(saved);
}
/* U::BombLauncher slot 674 while armed. */
static void pbomb_move(void *launcher, void *a2, void *a3, void *a4) {
    InterlockedIncrement64(&pbomb_moves);
    if (!pbomb_thread_any && GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&pbomb_elsewhere);
        pbomb_original(launcher, a2, a3, a4);
        return;
    }
    const unsigned k = pbomb_slot_of((unsigned char *)launcher);
    if (!k) {
        InterlockedIncrement64(&pbomb_other);
        pbomb_original(launcher, a2, a3, a4);
        return;
    }
    if (!pbomb_live_any && (!pnat_is_live() || stats.issued < pilot_start || stats.issued >= pilot_stop)) {
        InterlockedIncrement64(&pbomb_idle);
        pbomb_neutral(launcher, a2, a3, a4);
        return; /* outside the live window */
    }
    InterlockedIncrement64(&pbomb_slots[k]);
    pbomb_note_class((const unsigned char *)launcher);
    int scoped = 0;
    if (k >= 2 && pstk_scope_slot != k) {
        if (pstk_scope_slot || !(pbomb_enter_test ? pbomb_enter_test(k) : pslot_enter(k))) {
            InterlockedIncrement64(&pbomb_refused);
            pbomb_neutral(launcher, a2, a3, a4);
            return;
        }
        scoped = 1;
    } else if (k == 1 && pstk_scope_slot) {
        InterlockedIncrement64(&pbomb_refused);
        pbomb_neutral(launcher, a2, a3, a4);
        return;
    }
    unsigned char *player = pbomb_singleton();
    if (!player || player != uirep_slot_player(k)) {
        InterlockedIncrement64(&pbomb_refused);
        pbomb_neutral(launcher, a2, a3, a4);
    } else {
        const uint64_t tick = stats.issued;
        const int fire = pstk_fire_tick[k - 1] == tick && pstk_fire_on[k - 1],
                  fire2 = pstk_fire_tick[k - 1] == tick && pstk_fire2_on[k - 1] && !scl_mode_on(k);
        unsigned char saved[4], block[PBOMB_PICK_BYTES],
                now[4] = {(unsigned char)(fire != 0), 0, (unsigned char)(fire2 != 0), 0};
        memcpy(block, player + PBOMB_PICK, sizeof(block));
        pbomb_bytes(saved);
        pbomb_write_pick(player, k, tick);
        pbomb_set_bytes(now);
        pbomb_original(launcher, a2, a3, a4);
        pbomb_set_bytes(saved);
        memcpy(player + PBOMB_PICK, block, sizeof(block));
        if (fire) {
            InterlockedIncrement64(&pbomb_shots[k]);
        }
        if (fire2) {
            InterlockedIncrement64(&pbomb_detonations[k]);
        }
        pbomb_last_tick = tick;
        pbomb_last_slot = k;
    }
    if (scoped && !(pbomb_leave_test ? pbomb_leave_test(k) : pslot_leave(k))) {
        InterlockedIncrement64(&pbomb_leave_fails);
        if (!strcmp(pbomb_check_why, "-")) {
            pbomb_check_why = "scope_leave";
        }
    }
}

/* ---- Capture ---- */

/* The capturing client's pick of this tick into its record (pilot_stock's capture, with the trigger): the
 * camera pick of the player this client presents (pilot_stock_view's slot player), else of X4's player
 * (717ed0 writes the player it is called for from this client's camera); the first with a pick, by portable
 * ID. */
static int pbomb_pick_of(unsigned char *player, pstk_record *r, unsigned which) {
    unsigned char block[PBOMB_PICK_BYTES];
    float distance = -1.0f;
    unsigned char *component = NULL;
    uint64_t runtime = 0;
    if (!player || !read_local(player + PBOMB_PICK, block, sizeof(block))) {
        return 0;
    }
    memcpy(&distance, block + PBOMB_PICK_DISTANCE, 4);
    memcpy(&component, block + PBOMB_PICK_COMPONENT, 8);
    {
        /* the cursor ray's pick, which X4 copies into the block above in the weapon mode */
        unsigned char cursor[PBOMB_PICK_BYTES];
        pbomb_raw_distance[which][0] = distance;
        pbomb_raw_component[which][0] = component != NULL;
        if (read_local(player + PBOMB_CURSOR_PICK, cursor, sizeof(cursor))) {
            memcpy(&pbomb_raw_distance[which][1], cursor + PBOMB_PICK_DISTANCE, 4);
            unsigned char *c = NULL;
            memcpy(&c, cursor + PBOMB_PICK_COMPONENT, 8);
            pbomb_raw_component[which][1] = c != NULL;
        }
    }
    if (!(distance >= 0.0f) || !isfinite(distance) || !component ||
        !read_local(component + PBOMB_ID, &runtime, 8) || !runtime) {
        return 0;
    }
    float point[4], vector[4];
    memcpy(point, block, 16);
    memcpy(vector, block + PBOMB_PICK_VECTOR, 16);
    for (unsigned i = 0; i < 4; i++) {
        if (!isfinite(point[i]) || !isfinite(vector[i])) {
            return 0;
        }
    }
    const uint64_t pick =
            pbomb_portable_test ? pbomb_portable_test(runtime) : world_identity_portable(runtime);
    if (!pick) {
        return -1;
    }
    r->pick = pick;
    memcpy(r->pick_point, point, 16);
    memcpy(r->pick_vector, vector, 16);
    r->pick_distance = distance;
    return 1;
}
/* Test only: the presented player's soft target as the pick, in the frame and layout of X4's. */
static unsigned char *(*pbomb_target_test)(unsigned char *player); /* tests: the soft target's object */
static int pbomb_scripted_pick(unsigned char *player, pstk_record *r) {
    uint64_t runtime = 0;
    unsigned char *target = NULL, *zone = NULL;
    if (!player || !pstk_fn.transform || !pstk_fn.zone) {
        return 0;
    }
    if (pbomb_target_test) {
        target = pbomb_target_test(player);
    } else {
        if (pview_slot_player && !(uirep_families & UIREP_FAMILY_TARGET)) {
            runtime = pview_slot_target;
        } else {
            read_local(player + PBOMB_SOFT_TARGET, &runtime, 8);
        }
        target = runtime ? pfire_find(runtime) : NULL;
    }
    if (!target || !read_local(target + PBOMB_ID, &runtime, 8) || !runtime ||
        !(zone = pstk_fn.zone(player))) {
        return 0;
    }
    const uint64_t pick =
            pbomb_portable_test ? pbomb_portable_test(runtime) : world_identity_portable(runtime);
    if (!pick) {
        return 0;
    }
    float t[16], u[16], origin[3] = {0, 0, 0}, at[3], me[3];
    pstk_identity(t);
    pstk_fn.transform(target, t, zone, 0);
    pstk_apply(t, origin, at);
    pstk_identity(u);
    pstk_fn.transform(player, u, zone, 0);
    pstk_apply(u, origin, me);
    const float d[3] = {me[0] - at[0], me[1] - at[1], me[2] - at[2]},
                length = sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
    if (!isfinite(length) || !(length > 0.0f)) {
        return 0;
    }
    r->pick = pick;
    r->pick_distance = length;
    for (unsigned i = 0; i < 3; i++) {
        r->pick_point[i] = at[i];
        r->pick_vector[i] = d[i] / length;
    }
    r->pick_point[3] = 0.0f;
    r->pick_vector[3] = 0.0f;
    return 1;
}
static int pbomb_capture_pick(pstk_record *r) {
    unsigned char *const players[2] = {pview_slot_player, pnat_player()};
    int unportable = 0;
    for (unsigned i = 0; i < 2; i++) {
        if (!players[i] || (i && players[i] == players[0])) {
            continue;
        }
        const int got = pbomb_pick_of(players[i], r, i);
        if (got > 0) {
            InterlockedIncrement64(&pbomb_captured);
            InterlockedIncrement64(&pbomb_capture_from[i]);
            return 1;
        }
        if (got < 0) {
            unportable = 1;
        }
    }
    if (pbomb_script && pbomb_scripted_pick(players[0] ? players[0] : players[1], r)) {
        InterlockedIncrement64(&pbomb_capture_script);
        return 1;
    }
    InterlockedIncrement64(unportable ? &pbomb_capture_unportable : &pbomb_capture_none);
    return 0;
}

/* ---- Arm, check, uninstall ---- */
#include "players/slots/pilot_bomb/c_kept.h"

/* ---- Status ---- */

static int pbomb_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "installed=%d why=%s check=%s moves=%lld elsewhere=%lld other=%lld idle=%lld refused=%lld leave_fails=%lld "
            "classes=%lld/%lld/%lld/%lld capture=%lld/%lld/%lld/%lld from=%lld/%lld/%lld raw=%.1f:%d:%.1f:%d/%.1f:%d:%.1f:%d script=%d "
            "pick_lost=%lld last=%llu:%u slots=",
            pbomb_installed, pbomb_why, pbomb_check_why, (long long)pbomb_moves, (long long)pbomb_elsewhere,
            (long long)pbomb_other, (long long)pbomb_idle, (long long)pbomb_refused,
            (long long)pbomb_leave_fails, (long long)pbomb_classes[0], (long long)pbomb_classes[1],
            (long long)pbomb_classes[2], (long long)pbomb_classes[3], (long long)pbomb_captured,
            (long long)pbomb_capture_none, (long long)pbomb_capture_unportable, (long long)pbomb_pick_crowded,
            (long long)pbomb_capture_from[0], (long long)pbomb_capture_from[1],
            (long long)pbomb_capture_script, (double)pbomb_raw_distance[0][0], pbomb_raw_component[0][0],
            (double)pbomb_raw_distance[0][1], pbomb_raw_component[0][1], (double)pbomb_raw_distance[1][0],
            pbomb_raw_component[1][0], (double)pbomb_raw_distance[1][1], pbomb_raw_component[1][1],
            pbomb_script, (long long)pbomb_pick_lost, (unsigned long long)pbomb_last_tick, pbomb_last_slot);
    /* per slot: Moves of its launchers, ticks with the trigger, with the secondary trigger, with a pick */
    for (unsigned k = 1; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%s%lld/%lld/%lld/%lld", k > 1 ? "," : "",
                      (long long)pbomb_slots[k], (long long)pbomb_shots[k], (long long)pbomb_detonations[k],
                      (long long)pbomb_picks[k]);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#else
#include "players/slots/pilot_bomb/rust.h"
#endif

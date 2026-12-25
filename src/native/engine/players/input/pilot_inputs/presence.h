/* Pilot inputs, part: who is at a slot: absent slots and their handover, dropped slots, and the
 * join provider's state of them. */

/* ---- Absent slots (hot join, session/join/join.h) ---- */

/* A slot the session config names absent (native_gate_join.absent; never slot 1) has nobody at it until its
 * handover: neutral on every client, its rows the relay's stand-ins. HANDOVER(k, H) makes it a normal slot
 * from H; ABORT(k) makes its rows stand-ins again. Rejoinable slots (native_gate_join.rejoin) are present
 * from the start; the relay's drop of one is an ABORT. */
/* H at least this far after the record's tick: every client builds the player at H-2 */
#define PILOT_HANDOVER_LEAD 3u
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static unsigned pilot_absent; /* bit s-1: slot s is absent until its handover */
static unsigned pilot_rejoin; /* bit s-1: of those, present from the start (rejoinable) */
/* First own row, first stand-in again, enrolled. */
static uint64_t pilot_from[PILOT_SLOTS], pilot_until[PILOT_SLOTS], pilot_enroll[PILOT_SLOTS];
/* Slot-ticks of a window without a record because the slot is absent. */
static volatile LONG64 pilot_absent_skips;
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: presence_resolve.rs */
static int pilot_slot_absent(unsigned slot) {
    return slot >= 1 && slot <= PILOT_SLOTS && (pilot_absent >> (slot - 1) & 1u);
}
#endif

/* ---- Dropped slots (protocol 5, core/net/adaptive.h) ---- */

/* The relay drops a client stalled too long. From the proposal tick c of the first permit that names it, its
 * rows are no longer its own, and from c+delay it is silent, as an absent slot after its ABORT. */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static unsigned pilot_dropped; /* bit s-1: slot s was dropped (protocol 5 permit mask) */
static uint64_t pilot_drop_from[PILOT_SLOTS]; /* its first proposal tick without its own row */
/* Slot-ticks of a window without a record because the slot was dropped. */
static volatile LONG64 pilot_drop_skips;
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: presence_resolve.rs */
static int pilot_slot_dropped(unsigned slot, uint64_t tick) {
    return slot >= 1 && slot <= PILOT_SLOTS && (pilot_dropped >> (slot - 1) & 1u) &&
           tick >= pilot_drop_from[slot - 1];
}
/* A permit carrying proposal tick c with the relay's drop mask (adapt_take, every client the same tick). */
static void pilot_drop_note(unsigned mask, uint64_t c) {
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        if ((mask >> i & 1u) && !(pilot_dropped >> i & 1u)) {
            pilot_drop_from[i] = c;
            pilot_dropped |= 1u << i;
        }
    }
}

/* ---- Who is at a slot ---- */

/* The slot's rows are its own client's at tick t: its proposals of t reach the session. */
static int pilot_slot_present(unsigned slot, uint64_t tick) {
    if (pilot_slot_dropped(slot, tick)) {
        return 0;
    }
    if (!pilot_slot_absent(slot)) {
        return 1;
    }
    const unsigned i = slot - 1;
    return pilot_from[i] != UINT64_MAX && tick >= pilot_from[i] &&
           (pilot_until[i] == UINT64_MAX || tick < pilot_until[i]);
}
/* The slot has no record to apply at tick t: absent or dropped at its capture tick t-delay. */
static int pilot_slot_silent(unsigned slot, uint64_t tick, unsigned delay) {
    if (tick >= delay && pilot_slot_dropped(slot, tick - delay)) {
        return 1;
    }
    return pilot_slot_absent(slot) && !(tick >= delay && pilot_slot_present(slot, tick - delay));
}
/* The slot's ship takes part from tick t (seat, body, death, guns): always, or for an absent slot from its
 * enrollment. */
static int pilot_slot_enrolled(unsigned slot, uint64_t tick) {
    return !pilot_slot_absent(slot) || tick >= pilot_enroll[slot - 1];
}
#endif
/* The slots somebody plays in the step of tick t (bit s-1): their records apply in it. pilot_absent does not say that: it
 * names the slots that were open at the start, and a handover leaves it as it is; nor does it know of a player who left. */
static __attribute__((unused)) unsigned pilot_slots_played(uint64_t t) {
    unsigned played = 0;
    for (unsigned s = 1; s <= pilot_slot_count && s <= PILOT_SLOTS; s++) {
        played |= pilot_slot_silent(s, t, pilot_delay) ? 0u : 1u << (s - 1);
    }
    return played;
}
/* A slot somebody is at (native_gate_view_present): only such a slot is a view point and has its room inroom.
 *   slot 1          always
 *   a dropped slot  until its records stop (pilot_slot_silent's rule)
 *   an absent slot  from PILOT_HANDOVER_LEAD ticks before its handover until its ABORT is applied
 * pilot_view_present: 0 every slot; 1 ('left') the dropped slots' rule only; 2 ('all') both. */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: state.rs */
static int pilot_view_present;
#endif
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: presence_resolve.rs */
static int pilot_slot_someone(unsigned slot, uint64_t tick) {
    if (!pilot_view_present || slot <= 1 || slot > PILOT_SLOTS) {
        return 1;
    }
    if (tick >= pilot_delay && pilot_slot_dropped(slot, tick - pilot_delay)) {
        return 0;
    }
    if (pilot_view_present < 2 || !pilot_slot_absent(slot)) {
        return 1;
    }
    const unsigned i = slot - 1;
    return pilot_from[i] != UINT64_MAX && pilot_until[i] == UINT64_MAX &&
           tick + PILOT_HANDOVER_LEAD >= pilot_from[i];
}
#endif

/* ---- Arming, handover and abort ---- */

/* gate.pilot_absent(mask, rejoin): before the first tick; an identical rerun after a UI reload answers 1 at
 * any tick. rejoin, a subset of mask: the slots present from the start, their rows their own from tick 0. */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: handover_apply.rs */
static int pilot_absent_arm2(unsigned mask, unsigned rejoin) {
    if (pilot_absent) {
        return mask == pilot_absent && rejoin == pilot_rejoin;
    }
    if (!mask || (mask & 1u) || mask >= (1u << PILOT_SLOTS) || (rejoin & ~mask) || stats.issued) {
        return 0;
    }
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        pilot_until[i] = UINT64_MAX;
        pilot_from[i] = pilot_enroll[i] = (rejoin >> i & 1u) ? 0 : UINT64_MAX;
    }
    pilot_absent_skips = 0;
    pilot_absent = mask;
    pilot_rejoin = rejoin;
    return 1;
}
#endif
#define pilot_absent_arm(mask) pilot_absent_arm2((mask), 0u) /* no rejoinable slot (the tests' form) */
#ifndef X4MP_RUST_PILOT_INPUTS /* Rust: handover_apply.rs and presence_write.rs */
/* HANDOVER(k, H) applied at tick now, on every client at the same tick. A second needs an ABORT first. */
static int pilot_handover_apply(unsigned slot, uint64_t h, uint64_t now) {
    if (!pilot_slot_absent(slot) || h < now + PILOT_HANDOVER_LEAD || h > PILOT_TICK_MAX) {
        return 0;
    }
    const unsigned i = slot - 1;
    if (pilot_from[i] != UINT64_MAX && pilot_until[i] == UINT64_MAX) {
        return 0;
    }
    pilot_from[i] = h;
    pilot_until[i] = UINT64_MAX;
    if (pilot_enroll[i] == UINT64_MAX) {
        pilot_enroll[i] = h;
    }
    return 1;
}
/* ABORT(k) applied at tick now: the relay placed it in the row now-1-lookahead; slot k's rows are stand-ins
 * from there. */
static int pilot_abort_apply(unsigned slot, uint64_t now, unsigned lookahead) {
    if (!pilot_slot_absent(slot)) {
        return 0;
    }
    const unsigned i = slot - 1;
    if (pilot_from[i] == UINT64_MAX || pilot_until[i] != UINT64_MAX) {
        return 1; /* no handover pending, or stopped already */
    }
    pilot_until[i] = now >= 1u + lookahead ? now - 1u - lookahead : 0;
    if (pilot_enroll[i] == pilot_from[i] && now + 2 < pilot_enroll[i]) {
        pilot_enroll[i] = UINT64_MAX; /* its player is built at H-2: not yet */
    }
    return 1;
}

/* ---- The join's state of the absent slots, and their status ---- */

/* The probe's join state provider (native_gate_join_core.lua 'pilot_absent'): "1|mask|from,until,enroll|..."
 * for slots 2..PILOT_SLOTS, -1 for none. A joiner restores the session's at T, earlier handovers included. */
static int pilot_absent_state(char *out, size_t capacity) {
    int n = snprintf(out, capacity, "1|%x", pilot_absent);
    for (unsigned i = 1; n > 0 && (size_t)n < capacity && i < PILOT_SLOTS; i++) {
        n += snprintf(out + n, capacity - (size_t)n, "|%lld,%lld,%lld",
                      pilot_from[i] == UINT64_MAX ? -1LL : (long long)pilot_from[i],
                      pilot_until[i] == UINT64_MAX ? -1LL : (long long)pilot_until[i],
                      pilot_enroll[i] == UINT64_MAX ? -1LL : (long long)pilot_enroll[i]);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int pilot_absent_restore(const char *text) {
    unsigned mask = 0;
    int used = 0;
    uint64_t v[PILOT_SLOTS][3];
    if (!text || sscanf(text, "1|%x%n", &mask, &used) != 1 || mask != pilot_absent || !pilot_absent) {
        return 0;
    }
    text += used;
    for (unsigned i = 1; i < PILOT_SLOTS; i++) {
        long long a = 0, b = 0, c = 0;
        if (sscanf(text, "|%lld,%lld,%lld%n", &a, &b, &c, &used) != 3 || a < -1 || b < -1 || c < -1) {
            return 0;
        }
        text += used;
        v[i][0] = a < 0 ? UINT64_MAX : (uint64_t)a;
        v[i][1] = b < 0 ? UINT64_MAX : (uint64_t)b;
        v[i][2] = c < 0 ? UINT64_MAX : (uint64_t)c;
        if (!(pilot_absent >> i & 1u) && (a >= 0 || b >= 0 || c >= 0)) {
            return 0;
        }
    }
    if (*text) {
        return 0;
    }
    for (unsigned i = 1; i < PILOT_SLOTS; i++) {
        pilot_from[i] = v[i][0];
        pilot_until[i] = v[i][1];
        pilot_enroll[i] = v[i][2];
    }
    return 1;
}
static int pilot_absent_text(char *out, size_t capacity) {
    int n = snprintf(out, capacity, " absent=%x absent_skips=%lld", pilot_absent,
                     (long long)pilot_absent_skips);
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        if (!pilot_slot_absent(k)) {
            continue;
        }
        const unsigned i = k - 1;
        n += snprintf(out + n, capacity - (size_t)n, " h%u=%lld/%lld/%lld", k,
                      pilot_from[i] == UINT64_MAX ? -1LL : (long long)pilot_from[i],
                      pilot_until[i] == UINT64_MAX ? -1LL : (long long)pilot_until[i],
                      pilot_enroll[i] == UINT64_MAX ? -1LL : (long long)pilot_enroll[i]);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#endif

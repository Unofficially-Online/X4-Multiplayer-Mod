/* Pilot aim, part: the replay. Weapon::Move asks a gun's controller five things; for a leased gun the
 * Mindless vtable's entries answer from this tick's record of its slot, on every client. Anything else is
 * X4's answer. */

/* ---- The leased guns and the record ---- */

static unsigned char *paim_gun_at(const void *controller, unsigned *slot, unsigned *index) {
    for (unsigned s = 0; s < pilot_slot_count && s < PILOT_SLOTS; s++) {
        const pfire_slot *f = &pfire_slots[s];
        for (unsigned g = 0; f->leased && g < f->count && g < PFIRE_GUNS; g++) {
            if (f->guns[g].controller == controller && !f->guns[g].foreign) {
                *slot = s + 1;
                *index = g;
                return f->guns[g].object;
            }
        }
    }
    return NULL;
}
static unsigned char *paim_gun_of(const void *controller, unsigned *slot) {
    unsigned index = 0;
    return paim_gun_at(controller, slot, &index);
}
static int paim_lease_of(const void *controller, unsigned *slot) {
    return paim_gun_of(controller, slot) != NULL;
}
/* This tick's replayed aim of a slot: the point in its ship's frame and the steering byte. */
static int paim_record(unsigned slot, float p[3], unsigned char *steer) {
    if (slot == 1) {
        if (!pstk_aim_tick || pstk_aim_tick != stats.issued || !pstk_aim_valid_replay) {
            return 0;
        }
        memcpy(p, pstk_aim_replay, 12);
        *steer = pstk_aim_steer_replay;
    } else {
        const pstk_slot_frame *f = &pstk_slot_frames[slot - 1];
        if (!f->tick || f->tick != stats.issued || !(f->r.flags & PSTK_FLAG_AIM)) {
            return 0;
        }
        memcpy(p, f->r.aim, 12);
        *steer = f->r.steer;
    }
    return 1;
}
/* A leased controller of ours, asked on the frame thread with this tick's aim of its slot: the slot, or 0. */
static unsigned paim_asked(const void *controller, float p[3], unsigned char *steer) {
    unsigned slot = 0;
    if (!paim_armed || GetCurrentThreadId() != ui_thread || !paim_lease_of(controller, &slot) ||
        !paim_record(slot, p, steer)) {
        return 0;
    }
    return slot;
}

/* ---- The lock and the gimbal's turn ---- */

/* X4's lock path (7e8a42..7e8b6b) for one of our controllers: the lock decided (kept for slot 34), then X4's
 * aim on the target with the lead, slot 17 answering the target for that call. Without the lock and without
 * a12 (U::Weapon's vtable +0x1f50: no) X4's false, outputs untouched. a10 = 0 as X4's player passes it: the
 * lead without the AI's evasion factor. */
static unsigned char paim_lock(paim_lock_state *lock, unsigned slot, void *controller, unsigned char *target,
                               void *gun, float *first, float *second, void *space, void *weapon,
                               void *transform, float a7, float a8, unsigned char a9, unsigned char a10,
                               unsigned char a11, unsigned char a12, unsigned char a13) {
    float cone = 0.0f, min_distance = 0.0f;
    const int locked = paim_config(&cone, &min_distance) && paim_lock_ok(target, gun, min_distance);
    lock->locked = (unsigned char)locked;
    if (!locked) {
        InterlockedIncrement64(&paim_lock_refused);
    }
    if (!locked && !a12) {
        return 0;
    }
    (void)a10;
    paim_target = target;
    paim_target_for = controller;
    const unsigned char result =
            paim_original(controller, first, second, space, weapon, transform, a7, a8, a9, 0, a11, a12, a13);
    paim_target_for = NULL;
    paim_target = NULL;
    InterlockedIncrement64(result ? &paim_assisted : &paim_assist_missed);
    if (result) {
        ++paim_slot_locks[slot - 1];
    }
    return result;
}
/* An aim of ours answered true: Weapon::Move asks slot 18 next (8141ef), for the gimbal's turn. */
static unsigned char paim_turn(unsigned slot, void *controller, unsigned char result) {
    if (result) {
        paim_turn_for = controller;
        paim_turn_target = paim_slot_target(slot);
    }
    return result;
}

/* ---- The answers: slots 15, 17, 18, 34 ---- */

/* Slot 15: manual aim? Yes with the record's manual bit, and with its assist bit while the slot has an assist
 * target in the gun's range (the aim is then asked whatever the range). */
static unsigned char paim_manual_get(void *controller) {
    float p[3];
    unsigned char steer = 0;
    InterlockedIncrement64(&paim_manual_calls);
    unsigned slot = paim_asked(controller, p, &steer);
    if (slot &&
        ((steer & PAIM_STEER_MANUAL) ||
         ((steer & PAIM_STEER_ASSIST) && paim_assist_target(slot, paim_gun_of(controller, &slot), 1)))) {
        InterlockedIncrement64(&paim_manual_answers);
        return 1;
    }
    return paim_manual_original(controller);
}
/* Slot 17: the slot's target inside the assist's own aim call; X4's answer (none) at any other time. */
static void **paim_target_get(void *controller, void **out, void *weapon) {
    InterlockedIncrement64(&paim_target_calls);
    if (controller && out && controller == paim_target_for && GetCurrentThreadId() == ui_thread) {
        *out = paim_target;
        InterlockedIncrement64(&paim_target_answers);
        return out;
    }
    return paim_target_original(controller, out, weapon);
}
/* Slot 18: the slot's target at the gimbal's turn (from = the caller's return address), once, for the
 * controller whose aim just answered true; X4's answer (slot 17's: none) at every other call. */
static void **paim_via_answer(void *controller, void **out, void *weapon, uintptr_t from) {
    InterlockedIncrement64(&paim_via_calls);
    if (controller && out && controller == paim_turn_for && from == (uintptr_t)(X4P(PAIM_TURN_RETURN)) &&
        GetCurrentThreadId() == ui_thread) {
        void *target = paim_turn_target;
        paim_turn_for = NULL;
        paim_turn_target = NULL;
        if (target) {
            *out = target;
            InterlockedIncrement64(&paim_via_answers);
            return out;
        }
    }
    return paim_via_original(controller, out, weapon);
}
/* Slot 34: locked? For one of our guns whether its aim locked at this tick or the one before (X4 keeps its
 * flag until the next aim); X4's answer (no) otherwise. */
static unsigned char paim_locked_answer(void *controller, uintptr_t from) {
    unsigned slot = 0, index = 0;
    int answered = 0;
    InterlockedIncrement64(&paim_lock_calls);
    /* This client's own guns, as it sees them. */
    const unsigned char shown = paimp_locked_answer(controller, from, &answered);
    if (answered) {
        return shown;
    }
    if (paim_armed && paim_gun_at(controller, &slot, &index)) {
        const paim_lock_state *l = &paim_locks[slot - 1][index];
        const uint64_t now = stats.issued;
        if (l->controller == controller && l->locked && l->tick <= now && now - l->tick < PAIM_LOCK_FRESH) {
            InterlockedIncrement64(&paim_lock_answers);
            return 1;
        }
    }
    return paim_lock_original(controller);
}

/* ---- The aim: slot 21 ---- */

/* Slot 21: the aim, in X4's order (7e8650). */
static unsigned char paim_aim(void *controller, float *first, float *second, void *space, void *weapon,
                              void *transform, float a7, float a8, unsigned char a9, unsigned char a10,
                              unsigned char a11, unsigned char a12, unsigned char a13) {
    unsigned slot = 0, index = 0;
    float p[3], t[16], q[4] = {0.0f, 0.0f, 0.0f, 0.0f};
    unsigned char steer = 0, *gun = NULL;
    InterlockedIncrement64(&paim_calls);
    paim_turn_for = NULL;
    paim_turn_target = NULL;
    if (!paim_armed || !(gun = paim_gun_at(controller, &slot, &index))) {
        InterlockedIncrement64(&paim_other);
        return paim_original(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                             a13);
    }
    if (GetCurrentThreadId() != ui_thread) {
        InterlockedIncrement64(&paim_foreign);
        return paim_original(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                             a13);
    }
    paim_lock_state *lock = &paim_locks[slot - 1][index];
    lock->controller = controller;
    lock->tick = stats.issued;
    lock->locked = 0; /* X4 clears its lock at each aim (a13) */
    void *const asked = weapon ? weapon : gun;
    unsigned char *ship = pilot_slots[slot - 1].object;
    if (!first || !second || !space || !ship || !paim_record(slot, p, &steer) ||
        !(steer & (PAIM_STEER_MANUAL | PAIM_STEER_ASSIST))) {
        InterlockedIncrement64(&paim_rest);
        paim_fold_note(slot, index, PAIM_PATH_REST, 0, NULL, 0.0f);
        return paim_original(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                             a13);
    }
    /* The aim assist without manual aim: the lock on a target in the gun's range. */
    if (!(steer & PAIM_STEER_MANUAL)) {
        unsigned char *target = paim_assist_target(slot, gun, 1);
        if (!target) {
            InterlockedIncrement64(&paim_rest);
            paim_fold_note(slot, index, PAIM_PATH_REST, 1, NULL, 0.0f);
            return paim_original(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11,
                                 a12, a13);
        }
        const unsigned char locked = paim_lock(lock, slot, controller, target, asked, first, second, space,
                                               weapon, transform, a7, a8, a9, a10, a11, a12, a13);
        paim_fold_note(slot, index, PAIM_PATH_LOCK, locked, locked ? first : NULL, 0.0f);
        return paim_turn(slot, controller, locked);
    }
    pstk_identity(t);
    pstk_fn.transform(ship, t, space, 0);
    pstk_apply(t, p, q);
    if (!isfinite(q[0]) || !isfinite(q[1]) || !isfinite(q[2])) {
        InterlockedIncrement64(&paim_rest);
        paim_fold_note(slot, index, PAIM_PATH_REST, 2, NULL, 0.0f);
        return paim_original(controller, first, second, space, weapon, transform, a7, a8, a9, a10, a11, a12,
                             a13);
    }
    float cosine = 0.0f;
    /* Manual aim with the aim assist: the lock while the point is in the cone. */
    if (steer & PAIM_STEER_ASSIST) {
        unsigned char *target = paim_assist_target(slot, gun, 0);
        float cone = 0.0f, min_distance = 0.0f;
        if (target && paim_config(&cone, &min_distance)) {
            const int inside = paim_cone(slot, q, target, asked, space, cone, &cosine);
            paim_edge_note(slot, index, cosine, cone);
            if (inside) {
                InterlockedIncrement64(&paim_cone_hits);
                ++paim_slot_cones[slot - 1];
                const unsigned char locked =
                        paim_lock(lock, slot, controller, target, asked, first, second, space, weapon,
                                  transform, a7, a8, a9, a10, a11, a12, a13);
                paim_fold_note(slot, index, PAIM_PATH_CONE_HIT, locked, locked ? first : NULL, cosine);
                return paim_turn(slot, controller, locked);
            }
            InterlockedIncrement64(&paim_cone_misses);
            cosine = 0.0f; /* outside the cone the angle steers nothing: not in the fold (the Rust half says why) */
        }
    }
    memcpy(first, q, 16);
    memcpy(second, q, 16);
    InterlockedIncrement64(&paim_aimed);
    ++paim_slot_points[slot - 1];
    paim_fold_note(slot, index, (steer & PAIM_STEER_ASSIST) ? PAIM_PATH_CONE_MISS : PAIM_PATH_POINT, 1, q,
                   cosine);
    return paim_turn(slot, controller, 1);
}

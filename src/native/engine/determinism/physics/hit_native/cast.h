/* Hit native, part: the cast wrapper, inside X4's UpdateFlight.
 * The original cast runs exactly once. A keyed projectile's hit on a slot ship is then blanked, and the
 * owner casts again from its player's view to find its claims. X4MP_HIT_THROUGH: behind a blanked hit the ray looks on
 * (through.h). In a sector one PC works out X4's hit stands (own_place.h). A shot that touched a player's
 * ship meets nothing else (kept.h). */

static void hitn_after_cast(hitn_cast_fn original, unsigned char *bullet, void *system, unsigned char *result,
                            const float *origin, const float *ray, const hitn_cast_tail *tail) {
    uint64_t tick = stats.issued;
    hitn_projectile *e = hitn_identify(bullet, tick);
    if (!e || !(e->flags & HITN_KEYED) || hitn_place_hit(result)) {
        return;
    }
    /* The result block lives in UpdateFlight's frame (our caller's stack). */
    unsigned shooter_slot = e->shooter_slot;
    float fraction = *(volatile float *)(result + 0x20);
    unsigned char *component = *(unsigned char *volatile *)(result + 0x28);
    hitn_shot_keep(e, bullet, ray, tick);
    if (hitn_log_on()) {
        hitn_log_flight(e, bullet, origin, ray, tick);
        hitn_log_cast_done(original, system, e, bullet, origin, ray, tail, fraction, component, tick);
    }
    /* Suppression: identical on every client. A slot's projectile on any other ship keeps X4's hit. */
    if (fraction >= 0.0f && component) {
        unsigned target_slot = hitn_slot_of(component);
        if (target_slot) {
            *(volatile float *)(result + 0x20) = -1.0f;
            *(unsigned char *volatile *)(result + 0x28) = NULL;
            ++hitn_suppressed_in;
            hitn_kept_touch(e, bullet, result, target_slot, tick);
            hitn_through_blanked(original, system, result, origin, ray, tail);
            if (hitn_log_on()) {
                hitn_log_behind(e, result, tick);
            }
        } else if (hitn_kept_alone(e)) {
            *(volatile float *)(result + 0x20) = -1.0f;
            *(unsigned char *volatile *)(result + 0x28) = NULL;
            ++hitn_kept_left_out;
        } else {
            hitn_through_verify(original, system, result, origin, ray, tail);
            hitn_native_out += shooter_slot && hitn_ship_of(component);
        }
    }
    /* Owner evaluation: only this client's own slot ship, once per projectile. */
    const hitn_owner_view *view = hitn_owner_now(tick);
    if (!view || (e->flags & HITN_CLAIMED)) {
        return;
    }
    unsigned local = stats.slot;
    unsigned char *own = view->own;
    const float *body = view->body;
    unsigned char scratch[0x40];
    float o2[4], r2[4];
    if (shooter_slot != local) {
        float d2 = 0;
        for (unsigned i = 0; i < 3; i++) {
            float d = origin[i] - body[i];
            d2 += d * d;
        }
        float reach = HITN_RANGE + fabsf(ray[0]) + fabsf(ray[1]) + fabsf(ray[2]);
        if (!(d2 <= reach * reach)) {
            return;
        }
        if (view->moved) {
            hitn_rebase(&view->display, body, origin, o2, 0);
            hitn_rebase(&view->display, body, ray, r2, 1);
        } else {
            memcpy(o2, origin, 16);
            memcpy(r2, ray, 16);
        }
        memset(scratch, 0, sizeof(scratch));
        *(float *)(scratch + 0x20) = -1.0f;
        original(system, scratch, o2, r2, HITN_TAIL(tail));
        ++hitn_eval_in;
        unsigned char *hit = *(unsigned char **)(scratch + 0x28);
        if (*(float *)(scratch + 0x20) >= 0.0f && hit && hitn_slot_of(hit) == local) {
            float local_point[3];
            int16_t q[3];
            hitn_local(body, (const float *)scratch, local_point);
            if (hitn_quantize(local_point, q)) {
                hitn_candidate_add(HIT_INCOMING, bullet, e->key, pilot_slots[local - 1].saved, q, tick);
                e->flags |= HITN_CLAIMED;
            }
        }
    } else {
        float position[3], velocity[3];
        if (!hitn_bullet_motion(bullet, hitn_now(), position, velocity)) {
            return;
        }
        float shift = (float)pilot_delay * (float)PREDICT_DT;
        for (unsigned i = 0; i < 3; i++) {
            o2[i] = origin[i] + velocity[i] * shift;
        }
        o2[3] = origin[3];
        memset(scratch, 0, sizeof(scratch));
        *(float *)(scratch + 0x20) = -1.0f;
        original(system, scratch, o2, ray, HITN_TAIL(tail));
        ++hitn_eval_out;
        unsigned char *hit = *(unsigned char **)(scratch + 0x28), *ship = NULL;
        float bank[24];
        unsigned target_slot = 0;
        if (*(float *)(scratch + 0x20) >= 0.0f && hit && (ship = hitn_ship_of(hit)) && ship != own &&
            (target_slot = hitn_slot_of(ship)) && hitn_bank(ship, bank)) {
            float local_point[3];
            int16_t q[3];
            uint64_t target = target_slot && pilot_slots[target_slot - 1].renewed
                                      ? pilot_slots[target_slot - 1].saved
                                      : world_identity_portable(hitn_runtime(ship));
            hitn_local(bank, (const float *)scratch, local_point);
            if (target && hitn_quantize(local_point, q)) {
                hitn_candidate_add(HIT_OUTGOING, bullet, e->key, target, q, tick);
                e->flags |= HITN_CLAIMED;
            }
        }
    }
}
/* A bullet whose ray hit nothing on a worker (core/gate/fight_guns.h): what hitn_cast does beside the simulation's own
 * cast. UI thread, in runtime-ID order. */
static __attribute__((unused)) void hitn_claims(void *bullet, void *system, const float *origin, const float *ray,
                                                const uintptr_t *tail) {
    if (!InterlockedCompareExchange(&hitn_live, 0, 0) || GetCurrentThreadId() != ui_thread || !hitn_page) {
        return;
    }
    hitn_cast_tail kept;
    unsigned char miss[0x40] = {0};
    memcpy(kept.a, tail, sizeof(kept.a));
    *(float *)(miss + 0x20) = -1.0f;
    ++*(stats.issued ? &hitn_casts : &hitn_casts_early);
    hitn_after_cast((hitn_cast_fn)(X4P(HITN_CAST)), bullet, system, miss, origin, ray, &kept);
}
static uintptr_t hitn_cast(void *system, unsigned char *result, const float *origin, const float *ray,
                           uintptr_t a5, uintptr_t a6, uintptr_t a7, uintptr_t a8, uintptr_t a9,
                           uintptr_t a10, uintptr_t a11, uintptr_t a12, uintptr_t a13, uintptr_t a14,
                           uintptr_t a15) {
    hitn_cast_fn original = (hitn_cast_fn)(X4P(HITN_CAST));
    const hitn_cast_tail tail = {{a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15}};
    if (fight_guns.casting && fight_guns.casting()) { /* a worker: hitn_claims follows on the UI thread */
        uintptr_t value = original(system, result, origin, ray, HITN_TAIL(&tail));
        int hit = *(volatile float *)(result + 0x20) >= 0.0f && *(void *volatile *)(result + 0x28);
        if (hitn_log_on()) {
            hitn_log_helper(origin, ray, result, hit);
        }
        fight_guns.ray(system, origin, ray, tail.a, hit);
        return value;
    }
    if (!InterlockedCompareExchange(&hitn_live, 0, 0) || GetCurrentThreadId() != ui_thread || !hitn_page) {
        ++hitn_foreign;
        return original(system, result, origin, ray, HITN_TAIL(&tail));
    }
    unsigned char *bullet = *(unsigned char *volatile *)(hitn_page + 0x1000); /* stored by the stub */
    ++*(stats.issued ? &hitn_casts : &hitn_casts_early);
    uintptr_t value =
            original(system, result, origin, ray, HITN_TAIL(&tail)); /* exactly once, all fifteen arguments */
    if (bullet && result) {
        hitn_border_cast(bullet, result);
        hitn_after_cast(original, bullet, system, result, origin, ray, &tail);
    }
    return value;
}

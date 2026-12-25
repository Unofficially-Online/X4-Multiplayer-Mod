/* Hit native, part: the owner's view of its ship, claim geometry and the queue of claims to propose.
 * Floats in and out, on the owner only: never in the receipt. */

static void hitn_local(const float bank[16], const float point[3], float out[3]) {
    float d[3] = {point[0] - bank[0], point[1] - bank[1], point[2] - bank[2]};
    for (unsigned j = 0; j < 3; j++) {
        out[j] = d[0] * bank[4 * (j + 1)] + d[1] * bank[4 * (j + 1) + 1] + d[2] * bank[4 * (j + 1) + 2];
    }
}
static int hitn_quantize(const float local[3], int16_t point[3]) {
    for (unsigned i = 0; i < 3; i++) {
        float q = local[i] * 8.0f;
        if (!isfinite(q) || q > 32767.0f || q < -32767.0f) {
            return 0;
        }
        point[i] = (int16_t)lrintf(q);
    }
    return 1;
}
/* x' = S o D^-1 (x): a zone point relative to the displayed pose D, re-expressed
 * relative to the body pose S. Rotation only for directions (w = 0). */
static void hitn_rebase(const predict_pose *display, const float body[16], const float in[4], float out[4],
                        int direction) {
    double d[3], local[3];
    for (unsigned i = 0; i < 3; i++) {
        d[i] = in[i] - (direction ? 0.0 : display->p[i]);
    }
    for (unsigned j = 0; j < 3; j++) {
        local[j] = d[0] * display->r[3 * j] + d[1] * display->r[3 * j + 1] + d[2] * display->r[3 * j + 2];
    }
    for (unsigned i = 0; i < 3; i++) {
        out[i] = (float)((direction ? 0.0 : body[i]) + local[0] * body[4 + i] + local[1] * body[8 + i] +
                         local[2] * body[12 + i]);
    }
    out[3] = in[3];
}
static void hitn_candidate_add(unsigned kind, unsigned char *bullet, uint64_t key, uint64_t target,
                               const int16_t point[3], uint64_t tick) {
    for (unsigned i = 0; i < hitn_queue_count; i++) {
        if (hitn_queue[i].claim.projectile == key) {
            return;
        }
    }
    if (hitn_queue_count >= HITN_QUEUE) {
        ++hitn_candidates_dropped;
        return;
    }
    hitn_candidate *c = &hitn_queue[hitn_queue_count++];
    if (hitn_queue_count > hitn_queue_max) {
        hitn_queue_max = hitn_queue_count;
    }
    memset(c, 0, sizeof(*c));
    c->claim.kind = kind;
    c->claim.observe16 = (uint16_t)tick;
    c->claim.projectile = key;
    c->claim.target = target;
    memcpy(c->claim.point, point, sizeof(c->claim.point));
    c->bullet = bullet;
    c->observe = tick;
    if (kind == HIT_INCOMING) {
        ++hitn_claims_in;
    } else {
        ++hitn_claims_out;
    }
}
static uint64_t hitn_slot_saved(unsigned slot) {
    return slot >= 1 && slot <= pilot_slot_count && pilot_slots[slot - 1].resolved &&
                           pilot_slot_present(slot, stats.issued) &&
                           !uitrade_ship_given(slot, pilot_slots[slot - 1].object)
                   ? pilot_slots[slot - 1].saved
                   : 0;
}

/* Once per tick: the local slot ship's body pose (its read bank before this
 * tick's join) and the pose the player saw for it (previous tick's display). */
static const hitn_owner_view *hitn_owner_now(uint64_t tick) {
    if (hitn_owner.tick == tick) {
        return hitn_owner.valid ? &hitn_owner : NULL;
    }
    memset(&hitn_owner, 0, sizeof(hitn_owner));
    hitn_owner.tick = tick;
    unsigned local = stats.slot;
    if (local < 1 || local > pilot_slot_count || !pilot_slots[local - 1].resolved ||
        !pilot_slot_present(local, tick)) {
        return NULL;
    }
    hitn_owner.own = pilot_slots[local - 1].object;
    if (!hitn_bank(hitn_owner.own, hitn_owner.body)) {
        return NULL;
    }
    if (predict_armed && local <= PILOT_SLOTS && predict_slots[local - 1].enabled &&
        predict_slots[local - 1].display_tick + 1 == tick) {
        hitn_owner.display = predict_slots[local - 1].display;
        hitn_owner.moved = 1;
    }
    hitn_owner.valid = 1;
    return &hitn_owner;
}

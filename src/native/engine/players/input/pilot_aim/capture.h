/* Pilot aim, part: the capture. This client's aim of each capture tick for its slot's record (paim_take), and
 * the track that turns a point aimed near a moving target by the target's motion over the input delay. */

/* ---- The track ---- */

/* The record's point is applied pilot_delay ticks later, but the player aimed at the world as drawn, with
 * ships drawn ahead by the predictions. For a manual aim near the slot's target the capturing client turns
 * the point about the ship by the rotation that takes the target's drawn direction into its direction at
 * the apply tick. Only the record changes: the replay is the same on every client. */
static paim_track_state paim_track_last;
/* v turned by the rotation that takes the direction of a into the direction of b (both nonzero). */
static void paim_turn_by(const float a[3], const float b[3], const float v[3], float out[3]) {
    const float na = 1.0f / sqrtf(paim_dot(a, a)), nb = 1.0f / sqrtf(paim_dot(b, b));
    float x[3], y[3], k[3];
    for (unsigned i = 0; i < 3; i++) {
        x[i] = a[i] * na;
        y[i] = b[i] * nb;
    }
    k[0] = x[1] * y[2] - x[2] * y[1];
    k[1] = x[2] * y[0] - x[0] * y[2];
    k[2] = x[0] * y[1] - x[1] * y[0]; /* sin * axis */
    const float s2 = paim_dot(k, k), c = paim_dot(x, y);
    if (!(s2 > 1e-14f) || !(c > 0.0f)) {
        memcpy(out, v, 12);
        return;
    }
    const float kv[3] = {k[1] * v[2] - k[2] * v[1], k[2] * v[0] - k[0] * v[2], k[0] * v[1] - k[1] * v[0]},
                f = (1.0f - c) / s2, kd = paim_dot(k, v);
    for (unsigned i = 0; i < 3; i++) {
        out[i] = v[i] * c + kv[i] + k[i] * kd * f; /* Rodrigues: v cos + (k x v) + k (k.v)(1 - cos)/sin^2 */
    }
}
/* The display lead (ticks) of a slot's ship on this client: the own-ship prediction's h_eff, 0 without it. */
static double paim_drawn_ahead(unsigned slot, int own) {
    if (!opred_armed || opred_mode != OPRED_PRESENT || slot < 1 || slot > PILOT_SLOTS ||
        (!own && !opred_others)) {
        return 0.0;
    }
    const opred_slot *o = &opred_slots[slot - 1];
    return o->enabled && isfinite(o->h_eff) && o->h_eff > 0.0 ? o->h_eff : 0.0;
}
/* The slot whose ship this is, or 0. */
static unsigned paim_slot_of_ship(const void *object) {
    for (unsigned s = 0; s < pilot_slot_count && s < PILOT_SLOTS; s++) {
        if (object && pilot_slots[s].object == object && !uitrade_ship_given(s + 1, object)) {
            return s + 1;
        }
    }
    return 0;
}
/* The track of one manual aim point (above); counted in paim_tracked, paim_track_far, paim_track_fresh. */
static void paim_track(unsigned slot, float aim[3]) {
    unsigned char *ship = slot >= 1 && slot <= PILOT_SLOTS ? pilot_slots[slot - 1].object : NULL,
                  *target = paim_slot_target(slot), *zone = NULL;
    const unsigned char *player = uirep_slot_player(slot);
    float s[16], o[16], cone = 0.0f, min_distance = 0.0f;
    if (!ship || !target || !player || !pstk_fn.zone || !pstk_fn.transform ||
        !(zone = pstk_fn.zone((unsigned char *)player))) {
        paim_track_last.tick = 0;
        return;
    }
    pstk_identity(s);
    pstk_fn.transform(ship, s, zone, 0);
    pstk_identity(o);
    pstk_fn.transform(target, o, zone, 0);
    paim_track_state now = {stats.issued, slot, target, zone, ship, {s[0], s[1], s[2]}, {o[0], o[1], o[2]}};
    const paim_track_state last = paim_track_last;
    paim_track_last = now;
    if (!last.tick || last.tick + 1 != now.tick || last.slot != slot || last.target != target ||
        last.zone != zone || last.ship != ship) {
        InterlockedIncrement64(&paim_track_fresh);
        return;
    }
    const double d = (double)pilot_delay, own = paim_drawn_ahead(slot, 1),
                 other = paim_slot_of_ship(target) ? paim_drawn_ahead(paim_slot_of_ship(target), 0)
                                                   : rahead_steps_of(target);
    float drawn[3], then[3], w[3], ds[3], dt[3], a[3], b[3], v[3], r[3];
    for (unsigned i = 0; i < 3; i++) {
        ds[i] = now.own[i] - last.own[i];
        dt[i] = now.at[i] - last.at[i];
        /* The target as drawn, from the ship as drawn; then both at the apply tick. */
        drawn[i] = (float)((double)now.at[i] + other * dt[i] - ((double)now.own[i] + own * ds[i]));
        then[i] = (float)((double)now.at[i] + d * dt[i] - ((double)now.own[i] + d * ds[i]));
    }
    pstk_apply(s, aim, w);
    for (unsigned i = 0; i < 3; i++) {
        v[i] = w[i] - s[i]; /* the point from the ship, zone axes */
    }
    if (!(paim_dot(drawn, drawn) > 1.0f) || !(paim_dot(then, then) > 1.0f) || !(paim_dot(v, v) > 1.0f) ||
        !paim_config(&cone, &min_distance)) {
        return;
    }
    const float nv = 1.0f / sqrtf(paim_dot(v, v)), nd = 1.0f / sqrtf(paim_dot(drawn, drawn));
    for (unsigned i = 0; i < 3; i++) {
        a[i] = v[i] * nv;
        b[i] = drawn[i] * nd;
    }
    if (!(paim_dot(a, b) > cone)) {
        InterlockedIncrement64(&paim_track_far);
        return;
    }
    paim_turn_by(drawn, then, v, r);
    /* back into the ship's frame: its axes are orthonormal, so the transpose */
    const float x = r[0] * s[4] + r[1] * s[5] + r[2] * s[6], y = r[0] * s[8] + r[1] * s[9] + r[2] * s[10],
                z = r[0] * s[12] + r[1] * s[13] + r[2] * s[14];
    if (!isfinite(x) || !isfinite(y) || !isfinite(z)) {
        return;
    }
    aim[0] = x;
    aim[1] = y;
    aim[2] = z;
    InterlockedIncrement64(&paim_tracked);
}

/* ---- The capture ---- */

/* X4's manual aim predicate (PlayerShootController slot 15) restated: the mouse input switch on and the
 * guns at the cursor, by the fire source or X4's "shoot at the cursor" option. */
static int paim_manual_rule(int mouse_input, int fire_cursor, int force_cursor) {
    return mouse_input && (fire_cursor || force_cursor);
}
/* Manual aim now on this PC: X4's own answer, or (pnat_fire.source) the same rule with this PC's own fire
 * source in place of X4's fire-at-cursor byte, which the refused fire states never change in a session. */
static int paim_manual_now(void) {
    const paim_manual_fn manual =
            paim_manual_override ? paim_manual_override : (paim_manual_fn)(void *)(X4P(PAIM_MANUAL));
    const int x4 = manual(NULL) != 0;
    volatile unsigned char *const input = pnat_input;
    if (!pnat_fire.source || paim_manual_override || !input || !pnat_base) {
        return x4;
    }
    const int own = paim_manual_rule(input[X4_OFF_XIN_BASE_MOUSE_INPUT_SWITCH] != 0, pnat_fire.cursor != 0,
                                     *PNAT_U8(X4_RVA_OPTIONS_OPTION_FORCE_SHOOT_AT_CURSOR) != 0);
    if (own != x4) {
        InterlockedIncrement64(&pnat_fire.differs);
    }
    return own;
}
/* The capturing client's aim of this frame for its slot's record: 1 sampled, 0 not readable, -1 no focus. */
static int paim_take(unsigned slot, float aim[3], unsigned char *steer) {
    if (!paim_armed) {
        return slot == 1 ? pstk_aim_take(aim, steer) : 0;
    }
    if (paim_script_on) {
        memcpy(aim, paim_script_point, 12);
        *steer = paim_script_on == 2 ? PAIM_STEER_ASSIST : 1u | PAIM_STEER_MANUAL;
        if (paim_script_on == 1 && paim_assist_wanted(1)) {
            *steer |= PAIM_STEER_ASSIST; /* as a player with mouse steering */
        }
        InterlockedIncrement64(&paim_samples);
        if (*steer & PAIM_STEER_MANUAL) {
            InterlockedIncrement64(&paim_manual_samples);
        }
        if (*steer & PAIM_STEER_ASSIST) {
            InterlockedIncrement64(&paim_assist_samples);
        }
        paimp_note_sample(slot, aim, *steer);
        return 1;
    }
    if (!pstk_focused()) {
        InterlockedIncrement64(&pstk_aim_unfocused);
        return -1;
    }
    int resumed = 0;
    if (slot >= 2 && !pres_open) { /* the probe's frame: the slot's presentation scope for the sample */
        if (pres_slot != slot || !(resumed = pres_resume())) {
            InterlockedIncrement64(&paim_no_scope);
            return 0;
        }
    }
    const int ok = pstk_aim_sample(aim, steer);
    if (resumed) {
        pres_pause();
    }
    if (!ok) {
        InterlockedIncrement64(&paim_sample_failures);
        return 0;
    }
    if (paim_manual_now()) {
        *steer |= PAIM_STEER_MANUAL;
        InterlockedIncrement64(&paim_manual_samples);
    }
    if (paim_assist_wanted(*steer & 1u)) {
        *steer |= PAIM_STEER_ASSIST;
        InterlockedIncrement64(&paim_assist_samples);
    }
    /* As sampled: the presentation shows it now, the record carries it pilot_delay ticks later. */
    paimp_note_sample(slot, aim, *steer);
    if (*steer & PAIM_STEER_MANUAL) {
        paim_track(slot, aim);
    }
    InterlockedIncrement64(&paim_samples);
    return 1;
}

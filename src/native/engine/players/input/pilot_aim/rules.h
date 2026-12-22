/* Pilot aim, part: X4's player aim rules restated: the aim assist option, the config, the range gate, the
 * slot's target, the class flag, the cone and the lock. pilot_aim_present asks them too, with paim_quiet
 * set. */

/* ---- The aim assist option and the config ---- */

/* The player's side of X4's aim assist decision (7e86fc..7e8728): the option's mode (3: the other word's),
 * mouse steering. */
static int paim_assist_rule(uint32_t mode, uint32_t other, unsigned char steering) {
    if (mode == 3u) {
        mode = other;
    }
    return mode == 1u || (mode == 2u && !steering);
}
static int paim_assist_wanted(unsigned char steering) {
    uint32_t mode = 0, other = 0;
    if (paim_assist_override) {
        return paim_assist_override > 0;
    }
    if (!read_local(X4B(pnat_base, PAIM_ASSIST_MODE), &mode, 4) ||
        !read_local(X4B(pnat_base, PAIM_ASSIST_OTHER), &other, 4)) {
        return 0;
    }
    return paim_assist_rule(mode, other, steering);
}
/* The config X4's aim reads (*0x6cf1538): the cone's cosine and the lock's minimum distance. */
static int paim_config(float *cone, float *min_distance) {
    unsigned char *config = NULL;
    if (!read_local(X4B(pnat_base, PAIM_RANGE_SCALE), &config, 8) || !config ||
        !read_local(config + PAIM_CONE, cone, 4) ||
        !read_local(config + PAIM_MIN_DISTANCE, min_distance, 4) || !isfinite(*cone) ||
        !isfinite(*min_distance)) {
        if (!paim_quiet) {
            InterlockedIncrement64(&paim_config_unread);
        }
        return 0;
    }
    if (!paim_quiet) {
        paim_last_cone = *cone;
        paim_last_min_distance = *min_distance;
    }
    return 1;
}

/* ---- The range gate and the slot's target ---- */

/* X4's range gate for a targeted gun (Weapon::Move 813f45..8140dd), asked the same way. */
static int paim_in_range(unsigned char *target, unsigned char *gun) {
    unsigned char *vtable = NULL, *scale = NULL;
    paim_range_fn range = NULL;
    float factor = 0.0f;
    double now = 0.0;
    if (paim_range_override) {
        return paim_range_override > 0;
    }
    if (!gun || !paim_fn.distance || !read_local(gun, &vtable, 8) || !vtable ||
        !read_local(vtable + PAIM_RANGE_SLOT, &range, 8) || !range ||
        !read_local(X4B(pnat_base, PAIM_RANGE_SCALE), &scale, 8) || !scale ||
        !read_local(scale + 0x190, &factor, 4) || !pfire_now(&now)) {
        return 0;
    }
    const float distance2 = paim_fn.distance(target, gun, NULL, now, 1);
    const float reach = range(gun, 0) * factor;
    if (!paim_quiet) {
        paim_last_distance2 = distance2;
        paim_last_reach = reach;
    }
    return isfinite(distance2) && isfinite(reach) && distance2 < reach * reach;
}
/* The slot's target: its player's soft target, a live object, not the slot's own ship. */
static unsigned char *paim_slot_target(unsigned slot) {
    unsigned char *target = NULL;
    if (slot < 1 || slot > PILOT_SLOTS) {
        return NULL;
    }
    if (paim_target_override) {
        target = paim_target_override(slot);
    } else {
        const uint64_t id = pfire_slot_target(slot);
        target = id ? (unsigned char *)pfire_find(id) : NULL;
    }
    return target && target != pilot_slots[slot - 1].object ? target : NULL;
}
/* X4's aim assist flag of the target's class (7e8734..7e8744: 7ad890(macro) +0x318). */
static int paim_class_ok(unsigned char *target) {
    unsigned char *macro = NULL, *data = NULL, flag = 0;
    if (!paim_fn.class_of || !read_local(target + 0x60, &macro, 8) || !macro ||
        !(data = paim_fn.class_of(macro))) {
        return 0;
    }
    return read_local(data + PAIM_CLASS_FLAG, &flag, 1) && flag;
}
/* The slot's target for the aim assist of one of its guns: armed, X4's class flag, and in the gun's range
 * where X4 asks for that (ranged: Weapon::Move's gate without manual aim; X4's manual aim has none). */
static unsigned char *paim_assist_target(unsigned slot, unsigned char *gun, int ranged) {
    if (!paim_assist_on) {
        return NULL;
    }
    unsigned char *target = paim_slot_target(slot);
    if (!target) {
        return NULL;
    }
    if (!paim_class_ok(target)) {
        if (!paim_quiet) {
            InterlockedIncrement64(&paim_class_refused);
        }
        return NULL;
    }
    if (ranged && !paim_in_range(target, gun)) {
        if (!paim_quiet) {
            InterlockedIncrement64(&paim_out_of_range);
        }
        return NULL;
    }
    return target;
}

/* ---- The cone and the lock ---- */

/* X4's order: x + (y + z). */
static float paim_dot(const float a[3], const float b[3]) {
    return a[0] * b[0] + (a[1] * b[1] + a[2] * b[2]);
}
/* X4's cone (7e8883..7e8a15): the cosine between the directions from the slot's ship to the point q and
 * to the target's aim point nearest the gun, both in the asked frame (space), each normalized with an exact
 * root after adding PAIM_EPSILON to its squared length, clamped to [-1, 1] (a NaN to -1, as minss/maxss do),
 * above the config's cone. Exact roots where X4 uses rsqrtss, which differs between processors.
 * Uses the slot's deterministic ship rather than P_k, whose FirstPersonController base follows the local
 * camera on L/XL bridges and docking/standing transitions (R-NMKQ/R-2ZAT, R-6AJM/R-C9BD). */
static int paim_cone(unsigned slot, const float q[3], unsigned char *target, void *gun, void *space,
                     float cone, float *cosine) {
    unsigned char *ship = slot >= 1 && slot <= PILOT_SLOTS ? pilot_slots[slot - 1].object : NULL;
    const float *point = NULL;
    float t[16], o[16], at[3], a[3], b[3];
    if (!ship || !paim_fn.point || !pstk_fn.transform || !(point = paim_fn.point(target, gun))) {
        if (!paim_quiet) {
            InterlockedIncrement64(&paim_cone_unread);
        }
        return 0;
    }
    pstk_identity(t);
    pstk_fn.transform(target, t, space, 0);
    pstk_apply(t, point, at);
    pstk_identity(o);
    pstk_fn.transform(ship, o, space, 0);
    for (unsigned i = 0; i < 3; i++) {
        a[i] = q[i] - o[i];
        b[i] = at[i] - o[i];
    }
    if (!paim_quiet) {
        memcpy(paim_last_origin, o, 12);
        memcpy(paim_last_at, at, 12);
    }
    const float na = 1.0f / sqrtf(paim_dot(a, a) + PAIM_EPSILON),
                nb = 1.0f / sqrtf(paim_dot(b, b) + PAIM_EPSILON);
    for (unsigned i = 0; i < 3; i++) {
        a[i] *= na;
        b[i] *= nb;
    }
    float c = paim_dot(a, b);
    c = c > 1.0f ? 1.0f : c;
    c = c > -1.0f ? c : -1.0f;
    *cosine = c;
    if (!paim_quiet) {
        paim_last_cosine = c;
    }
    return c > cone;
}
/* X4's lock (7e8a42..7e8ae3): yes, unless the target's vtable +0x1bf0 says yes, it has no aim targets and its
 * squared distance 3e1930(target, gun, 0, now, 2) is below the square of the minimum distance (a NaN: no). */
static int paim_lock_ok(unsigned char *target, void *gun, float min_distance) {
    unsigned char *vtable = NULL, *macro = NULL, *data = NULL;
    paim_large_fn large = NULL;
    void *aims = NULL;
    double now = 0.0;
    if (!read_local(target, &vtable, 8) || !vtable || !read_local(vtable + PAIM_LARGE_SLOT, &large, 8) ||
        !large) {
        return 0;
    }
    if (!large(target)) {
        return 1;
    }
    if (!paim_fn.macro_of || !read_local(target + 0x60, &macro, 8) || !macro ||
        !(data = paim_fn.macro_of(macro)) || !read_local(data + PAIM_AIM_TARGETS, &aims, 8)) {
        return 0;
    }
    if (aims) {
        return 1;
    }
    if (!paim_fn.distance || !pfire_now(&now)) {
        return 0;
    }
    return paim_fn.distance(target, gun, NULL, now, 2) >= min_distance * min_distance;
}

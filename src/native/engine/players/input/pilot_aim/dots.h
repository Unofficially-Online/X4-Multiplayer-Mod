/* Pilot aim, part: the aim dots and the HUD's lead marker of this client's own guns, presentation only. X4
 * draws a dot per gun only when the controller's slot 16 says "a player's": inside X4's dot predicate it says
 * so, and slots 11 and 13 give the dot's two distances. Every other ask is X4's own. */

/* ---- This client's own guns ---- */

static unsigned paim_own_slot(void) {
    return paim_own_slot_override ? paim_own_slot_override() : pstk_capture_slot;
}
/* One of our leased guns of this client's own slot, by its controller: the gun, or NULL. */
static unsigned char *paim_own_gun(const void *controller) {
    unsigned slot = 0, index = 0;
    unsigned char *gun = paim_armed && controller ? paim_gun_at(controller, &slot, &index) : NULL;
    return gun && slot == paim_own_slot() ? gun : NULL;
}
/* The gun's range (its vtable's range slot): the barrel ray's distance when the ray hits nothing. */
static float paim_gun_range(void *gun) {
    unsigned char *vtable = NULL;
    paim_range_fn range = NULL;
    if (paim_gun_range_override) {
        return paim_gun_range_override(gun);
    }
    if (!gun || !read_local(gun, &vtable, 8) || !vtable || !read_local(vtable + PAIM_RANGE_SLOT, &range, 8) ||
        !range) {
        return 1.0f;
    }
    return range(gun, 0);
}

/* ---- The answers: slot 16, slots 11 and 13, U::Weapon's dot ---- */

/* Slot 16: yes for this client's own gun inside X4's dot predicate, and for a leased gun at the lead mark. */
static unsigned char paim_player_answer(void *controller, uintptr_t from) {
    if (controller && GetCurrentThreadId() == ui_thread) {
        if (controller == paim_dot_for && from == (uintptr_t)(X4P(PAIM_DOT_ASK_RETURN))) {
            return 1;
        }
        unsigned slot = 0;
        if (from == (uintptr_t)(X4P(PAIM_HUD_LEAD_RETURN)) && paim_armed &&
            paim_lease_of(controller, &slot)) {
            InterlockedIncrement64(&paim_hud_leads);
            return 1;
        }
    }
    return paim_player_original(controller);
}
/* Slots 13 (target_distance) and 11 at the dot's place and colour of this client's own gun; else X4's 1 m. */
static float paim_distance_answer(void *controller, int target_distance, uintptr_t from) {
    unsigned char *gun = NULL;
    const int site = target_distance ? from == (uintptr_t)(X4P(PAIM_DOT_TARGET_RETURN)) ||
                                               from == (uintptr_t)(X4P(PAIM_DOT_COLOUR_RETURN))
                                     : from == (uintptr_t)(X4P(PAIM_DOT_REACH_RETURN));
    if (!site || GetCurrentThreadId() != ui_thread || !(gun = paim_own_gun(controller))) {
        return (target_distance ? paim_distance_original : paim_reach_original)(controller);
    }
    InterlockedIncrement64(&paim_dot_distances);
    if (!target_distance) {
        return paim_gun_range(gun);
    }
    unsigned char *target = paim_slot_target(paim_own_slot());
    double now = 0.0;
    if (!target || !paim_fn.distance || !pfire_now(&now)) {
        return PAIM_DOT_FAR;
    }
    const float d2 = paim_fn.distance(target, gun, NULL, now, 1, 0);
    return isfinite(d2) && d2 >= 0.0f ? sqrtf(d2) : PAIM_DOT_FAR;
}
/* U::Weapon +0x2088, asked by the render for this client's own leased gun: X4's predicate, slot 16 yes. */
static unsigned char paim_dot_answer(void *weapon, uintptr_t from) {
    if (weapon && (from == (uintptr_t)(X4P(PAIM_DOT_RENDER)) || from == (uintptr_t)(X4P(PAIM_DOT_RENDER2)))) {
        unsigned char *controller = NULL;
        if (GetCurrentThreadId() != ui_thread) {
            InterlockedIncrement64(&paim_dot_elsewhere);
        } else if (read_local((unsigned char *)weapon + PFIRE_CONTROLLER, &controller, 8) && controller &&
                   paim_own_gun(controller) == weapon) {
            InterlockedIncrement64(&paim_dot_asks);
            paim_dot_for = controller;
            const unsigned char shown = paim_dot_original(weapon);
            paim_dot_for = NULL;
            if (shown) {
                InterlockedIncrement64(&paim_dot_shown);
            }
            return shown;
        }
    }
    return paim_dot_original(weapon);
}

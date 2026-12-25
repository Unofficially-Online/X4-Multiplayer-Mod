/* Pilot fire, part: a slot's missile launchers while their trigger is held: at its soft target, and with both triggers
 * (pfire_both) a missile that is not guided straight ahead. */

/* ---- Missiles ---- */

/* Missiles of one slot this tick (end: the window is over or the session stops: whatever shoots stops). */
static void pfire_missiles_stop(pfire_missile_slot *m) {
    for (unsigned l = 0; l < m->count; l++) {
        if (pfire_find(m->launchers[l].runtime) == m->launchers[l].object) {
            ((pfire_shoot_fn)(X4P(PFIRE_STOP)))(m->launchers[l].object);
        }
    }
    m->shooting = 0;
    m->count = 0;
    ++pfire_missile_stops;
}
static uint64_t pfire_slot_target(unsigned slot) {
    const unsigned char *player = uirep_slot_player(slot);
    uint64_t target = 0;
    if (player) {
        read_local(player + PFIRE_SOFT_TARGET, &target, 8);
    }
    return target;
}
static int pfire_missiles_tick(const pilot_slot *s, unsigned slot, uint64_t tick, int end) {
    pfire_missile_slot *m = &pfire_missiles[slot - 1];
    /* In the long-range scan mode the secondary trigger charges the scan (scan_long.h), as in stock. */
    int want = !end && pstk_fire_tick[slot - 1] == tick && pstk_fire2_on[slot - 1] && !scl_mode_on(slot);
    uint64_t target = want ? pfire_slot_target(slot) : 0;
    unsigned char *object = target ? pfire_find(target) : NULL;
    int32_t group = -2;
    read_local(s->object + PFIRE_ACTIVE2, &group, 4);
    if (want && !object) {
        ++pfire_missile_no_target;
    }
    if (m->shooting && (!want || !object || target != m->target || group != m->group)) {
        pfire_missiles_stop(m);
    }
    if (!want || !object || m->shooting) {
        return 1;
    }
    m->count = pfire_collect_in(s->object, m->launchers, PFIRE_GROUPS2, PFIRE_ACTIVE2, PFIRE_LAUNCHER_VTABLE);
    if (!m->count) {
        ++pfire_missile_empty;
        return 1;
    }
    pfire_shoot_at_fn shoot_at = pfire_shoot_at_override ? pfire_shoot_at_override
                                                         : (pfire_shoot_at_fn)(void *)(X4P(PFIRE_SHOOT_AT));
    for (unsigned l = 0; l < m->count; l++) {
        uint64_t list[3] = {0, 0, 0}; /* no further targets: one target, a basic controller */
        shoot_at(m->launchers[l].object, object, list, 0, 0.0f, 0);
    }
    m->shooting = 1;
    m->target = target;
    m->group = group;
    ++pfire_missile_starts;
    return 1;
}

/* ---- Launchers with both triggers ---- */

static unsigned pfire_at_runtime(const pfire_gun *guns, unsigned n, uint64_t runtime) {
    unsigned at = 0;
    while (at < n && guns[at].runtime != runtime) {
        ++at;
    }
    return at;
}
/* A missile that is not guided: X4's Mindless controller with its trigger set, as the guns have it; another controller on
 * the launcher (a script's) goes first, as at the lease. */
static void pfire_launch_ahead(unsigned char *launcher) {
    unsigned char *controller = NULL;
    if (read_local(launcher + PFIRE_CONTROLLER, &controller, 8) && controller &&
        !pfire_is(controller, PFIRE_MINDLESS_VTABLE)) {
        ((pfire_shoot_fn)(X4P(PFIRE_STOP)))(launcher);
    }
    ((pfire_shoot_fn)(X4P(PFIRE_START)))(launcher);
}
/* One slot's launchers with this step's triggers (0: after the window): the ones whose trigger, group or target is gone
 * stop, the ones now wanted start. Record, groups, target and macro are the simulation's: the same on every client. */
static void pfire_launchers_tick(const pilot_slot *s, unsigned slot, unsigned char triggers) {
    pfire_missile_slot *m = &pfire_missiles[slot - 1];
    pfire_second_counts *c = &pfire_second[slot - 1];
    pfire_gun found[PFIRE_GUNS];
    const unsigned held = triggers & (PFIRE_PRIMARY | PFIRE_SECONDARY);
    const unsigned n = held ? pfire_collect_both(s->object, found, PFIRE_LAUNCHER_VTABLE) : 0;
    const uint64_t target = n ? pfire_slot_target(slot) : 0;
    unsigned char *object = target ? pfire_find(target) : NULL;
    const uint64_t aimed = object ? target : 0;
    unsigned stopped = 0, started = 0, waits = 0;
    for (unsigned l = 0; l < m->count;) {
        const pfire_gun *launcher = &m->launchers[l];
        const unsigned at = pfire_at_runtime(found, n, launcher->runtime);
        const int there = pfire_find(launcher->runtime) == launcher->object;
        unsigned char firing = 0;
        if (there && at < n && pfire_group_wants(found[at].groups, triggers) &&
            (launcher->flag == PFIRE_AHEAD ? pfire_unguided(launcher->object) : aimed == m->target)) {
            c->launching += read_local(launcher->object + PFIRE_FIRING, &firing, 1) && firing;
            ++l;
            continue;
        }
        if (there) {
            ((pfire_shoot_fn)(X4P(PFIRE_STOP)))(launcher->object);
        }
        memmove(&m->launchers[l], &m->launchers[l + 1], (size_t)(m->count - l - 1) * sizeof(*launcher));
        --m->count;
        stopped = 1;
    }
    m->target = aimed;
    for (unsigned i = 0; i < n && m->count < PFIRE_GUNS; i++) {
        if (!pfire_group_wants(found[i].groups, triggers) ||
            pfire_at_runtime(m->launchers, m->count, found[i].runtime) < m->count) {
            continue;
        }
        const int ahead = pfire_unguided(found[i].object);
        if (!ahead && !object) {
            waits = 1;
            continue;
        }
        if (ahead) {
            pfire_launch_ahead(found[i].object);
        } else {
            uint64_t list[3] = {0, 0, 0}; /* no further targets, as pfire_missiles_tick */
            (pfire_shoot_at_override ? pfire_shoot_at_override
                                     : (pfire_shoot_at_fn)(void *)(X4P(PFIRE_SHOOT_AT)))(
                    found[i].object, object, list, 0, 0.0f, 0);
        }
        found[i].flag = ahead ? PFIRE_AHEAD : PFIRE_AT_TARGET;
        m->launchers[m->count++] = found[i];
        ++c->started;
        started = 1;
    }
    m->shooting = m->count != 0;
    pfire_missile_starts += started;
    pfire_missile_stops += stopped;
    pfire_missile_no_target += waits;
    c->no_target += waits;
    if ((triggers & PFIRE_SECONDARY) && !(triggers & PFIRE_SCANNING)) {
        unsigned second = 0;
        for (unsigned i = 0; i < n; i++) {
            second |= found[i].groups;
        }
        if (!(second & PFIRE_SECONDARY)) {
            const unsigned guns = pfire_collect_both(s->object, found, PFIRE_WEAPON_VTABLE);
            for (unsigned i = 0; i < guns; i++) {
                second |= found[i].groups;
            }
        }
        const unsigned none = !(second & PFIRE_SECONDARY);
        ++c->held;
        c->none += none;
        pfire_missile_empty += none;
    }
}

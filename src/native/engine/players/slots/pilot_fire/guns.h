/* Pilot fire, part: which guns a slot ship has, their lease, and who changed a leased gun. */

/* ---- X4 lookups (pilot_aim.h, pilot_bomb.h, pilot_attack.h, pilot_join_modules.h use them too) ---- */

static void *pfire_find(uint64_t runtime) {
    void *map = NULL;
    if (pfire_find_override) {
        return pfire_find_override(NULL, runtime, 4);
    }
    return runtime && read_local(X4P(0x6cf1500), &map, 8) && map
                   ? ((pilot_find_fn)(X4P(0xced70)))(map, runtime, 4)
                   : NULL;
}
/* One byte written into X4's memory with WriteProcessMemory (a controller's trigger). */
static int pfire_write_byte(unsigned char *at, unsigned char value) {
    SIZE_T done = 0;
    return WriteProcessMemory(GetCurrentProcess(), at, &value, 1, &done) && done == 1;
}
static int pfire_is(const unsigned char *object, unsigned vtable_rva) {
    uintptr_t vtable = 0;
    return object && read_local(object, &vtable, 8) && vtable == (uintptr_t)(X4P(vtable_rva));
}
static int pfire_under(unsigned char *component, const unsigned char *ship) {
    for (unsigned depth = 0; component && depth < 16; depth++) {
        if (component == ship) {
            return 1;
        }
        unsigned char *parent = NULL;
        if (!read_local(component + 0x70, &parent, 8) || parent == component) {
            return 0;
        }
        component = parent;
    }
    return 0;
}

/* ---- The guns of a group ---- */

/* Both triggers fire as in X4: a weapon in the active primary group by the primary one, in the active secondary group by
 * the secondary one (0x7e8bc0: any weapon class, either flag). The session's switch, and the UI replay's families that
 * carry the secondary trigger and the groups. Off: the primary trigger fires guns, the secondary one launchers at the
 * target, nothing else. */
static int pfire_both(void) {
    const unsigned need = UIREP_FAMILY_WEAPONS | UIREP_FAMILY_MISSILES;
    return pfire_both_on && (uirep_families & need) == need;
}
static unsigned pfire_collect_in(unsigned char *ship, pfire_gun out[PFIRE_GUNS], unsigned groups_at,
                                 unsigned active_at, unsigned vtable);
/* The weapons of that class in the ship's active primary group, in group order, then those only in the active secondary
 * one; groups says which. Without both triggers: the primary group's. */
static unsigned pfire_collect_both(unsigned char *ship, pfire_gun out[PFIRE_GUNS], unsigned vtable) {
    pfire_gun second[PFIRE_GUNS];
    unsigned n = pfire_collect_in(ship, out, PFIRE_GROUPS, PFIRE_ACTIVE, vtable);
    for (unsigned i = 0; i < n; i++) {
        out[i].groups = PFIRE_PRIMARY;
    }
    if (!pfire_both()) {
        return n;
    }
    const unsigned seconds = pfire_collect_in(ship, second, PFIRE_GROUPS2, PFIRE_ACTIVE2, vtable);
    for (unsigned i = 0; i < seconds; i++) {
        unsigned at = 0;
        while (at < n && out[at].runtime != second[i].runtime) {
            ++at;
        }
        if (at < n) {
            out[at].groups |= PFIRE_SECONDARY;
        } else if (n < PFIRE_GUNS) {
            out[n] = second[i];
            out[n++].groups = PFIRE_SECONDARY;
        }
    }
    return n;
}
static unsigned pfire_collect(unsigned char *ship, pfire_gun out[PFIRE_GUNS]) {
    return pfire_collect_both(ship, out, PFIRE_WEAPON_VTABLE);
}
/* Does this step's triggers fire a weapon of these groups. As X4's player (0x7e8bc0): in the long-range scan mode a
 * weapon of the secondary group is silent, whatever the primary trigger does. */
static unsigned char pfire_group_wants(unsigned char groups, unsigned char triggers) {
    if (!pfire_both()) {
        return triggers & PFIRE_PRIMARY;
    }
    if ((triggers & PFIRE_SCANNING) && (groups & PFIRE_SECONDARY)) {
        return 0;
    }
    return (triggers & groups & (PFIRE_PRIMARY | PFIRE_SECONDARY)) != 0;
}
static unsigned pfire_collect_in(unsigned char *ship, pfire_gun out[PFIRE_GUNS], unsigned groups_at,
                                 unsigned active_at, unsigned vtable) {
    unsigned char *groups[2] = {NULL, NULL}, *ids[2] = {NULL, NULL};
    uint32_t active = 0;
    unsigned n = 0;
    if (!read_local(ship + groups_at, groups, 16) || !read_local(ship + active_at, &active, 4) ||
        !groups[0] || groups[1] < groups[0] || (size_t)(groups[1] - groups[0]) % 0x18 ||
        active >= (size_t)(groups[1] - groups[0]) / 0x18 ||
        !read_local(groups[0] + (size_t)active * 0x18, ids, 16) || !ids[0] || ids[1] < ids[0] ||
        (size_t)(ids[1] - ids[0]) % 8) {
        return 0;
    }
    for (unsigned char *at = ids[0]; at < ids[1] && n < PFIRE_GUNS; at += 8) {
        uint64_t runtime = 0;
        unsigned char *gun;
        if (!read_local(at, &runtime, 8) || !(gun = pfire_find(runtime)) || !pfire_is(gun, vtable) ||
            !pfire_under(gun, ship)) {
            continue;
        }
        unsigned twice = 0;
        while (twice < n && out[twice].runtime != runtime) {
            ++twice;
        }
        if (twice < n) {
            continue; /* X4's SetWeaponGroup lists a weapon again when it is asked twice */
        }
        out[n].object = gun;
        out[n].runtime = runtime;
        out[n].controller = NULL;
        out[n].flag = out[n].foreign = out[n].groups = 0;
        ++n;
    }
    return n;
}

/* ---- Why a ship had no gun to lease ---- */

/* Why a slot's ship had no gun to lease, for the status (e<k>=groups/active/ids in the active group/first
 * id's vtable RVA/found/under the ship): the last empty lease's look at the ship's groups. */
static pfire_why_entry pfire_why[PILOT_SLOTS];
static void pfire_look(unsigned slot, unsigned char *ship) {
    unsigned char *groups[2] = {NULL, NULL}, *ids[2] = {NULL, NULL}, *gun = NULL;
    uint32_t active = 0;
    uint64_t runtime = 0;
    uintptr_t vtable = 0;
    if (slot < 1 || slot > PILOT_SLOTS) {
        return;
    }
    memset(&pfire_why[slot - 1], 0, sizeof(pfire_why[slot - 1]));
    if (!ship || !read_local(ship + PFIRE_GROUPS, groups, 16) ||
        !read_local(ship + PFIRE_ACTIVE, &active, 4) || !groups[0] || groups[1] < groups[0]) {
        return;
    }
    pfire_why[slot - 1].groups = (uint32_t)((size_t)(groups[1] - groups[0]) / 0x18);
    pfire_why[slot - 1].active = active;
    if (active >= pfire_why[slot - 1].groups || !read_local(groups[0] + (size_t)active * 0x18, ids, 16) ||
        !ids[0] || ids[1] < ids[0]) {
        return;
    }
    pfire_why[slot - 1].ids = (uint32_t)((size_t)(ids[1] - ids[0]) / 8);
    if (!pfire_why[slot - 1].ids || !read_local(ids[0], &runtime, 8) || !(gun = pfire_find(runtime))) {
        return;
    }
    pfire_why[slot - 1].found = 1;
    pfire_why[slot - 1].under = (unsigned char)pfire_under(gun, ship);
    if (read_local(gun, &vtable, 8) && vtable) {
        pfire_why[slot - 1].vtable = (uint32_t)(X4R(vtable));
    }
}

/* ---- The lease ---- */

/* One gun's controller becomes our Mindless with its trigger clear. 0: not X4's answer. */
static int pfire_take(pfire_gun *g) {
    unsigned char *gun = g->object, *controller = NULL;
    if (!read_local(gun + PFIRE_CONTROLLER, &controller, 8)) {
        return 0;
    }
    if (controller && !pfire_is(controller, PFIRE_MINDLESS_VTABLE)) {
        ((pfire_shoot_fn)(X4P(PFIRE_STOP)))(gun);
        ++pfire_replaced_at_lease; /* deletes the foreign controller */
        if (!read_local(gun + PFIRE_CONTROLLER, &controller, 8) || controller) {
            return 0;
        }
    }
    if (!controller) {
        ((pfire_shoot_fn)(X4P(PFIRE_START)))(gun);
        ++pfire_installs;
    }
    if (!read_local(gun + PFIRE_CONTROLLER, &controller, 8) || !pfire_is(controller, PFIRE_MINDLESS_VTABLE) ||
        !pfire_write_byte(controller + PFIRE_FLAG, 0)) {
        return 0;
    }
    g->controller = controller;
    return 1;
}
/* Lease one slot's guns; a gun that is firing waits (identical on every client). */
static int pfire_lease(pfire_slot *f, unsigned char *ship) {
    pfire_gun found[PFIRE_GUNS];
    unsigned n = pfire_collect(ship, found);
    if (!n) {
        if (f >= pfire_slots && f < pfire_slots + PILOT_SLOTS) {
            pfire_look((unsigned)(f - pfire_slots) + 1u, ship);
        }
        ++f->empty;
        return 1;
    }
    if (!read_local(ship + PFIRE_ACTIVE, &f->group, 4)) {
        return 0;
    }
    for (unsigned i = 0; i < n; i++) {
        unsigned char firing = 0;
        if (!read_local(found[i].object + PFIRE_FIRING, &firing, 1)) {
            return 0;
        }
        if (firing) {
            ++pfire_lease_waits;
            return 1;
        }
    }
    for (unsigned i = 0; i < n; i++) {
        if (!pfire_take(&found[i])) {
            return 0;
        }
    }
    memcpy(f->guns, found, sizeof(found));
    f->count = n;
    f->leased = 1;
    return 1;
}

/* ---- Who changed a leased gun ---- */

static const char *pfire_class(const unsigned char *controller) {
    uintptr_t vtable = 0;
    if (!controller) {
        return "none";
    }
    if (!read_local(controller, &vtable, 8)) {
        return "unreadable";
    }
    for (unsigned i = 0; i < sizeof(pfire_classes) / sizeof(*pfire_classes); i++) {
        if (vtable == (uintptr_t)(X4P(pfire_classes[i].vtable))) {
            return pfire_classes[i].name;
        }
    }
    return "other";
}
/* A leased gun's controller is no longer ours. On the local player's ship, or
 * with a player controller class (or an unreadable one) anywhere, the change
 * may exist on this client only: fail closed (0). Otherwise the simulation
 * made it on every client at this tick: with take, the gun is taken back now
 * (1) or, while it is firing, waits (2); without take it is let go (2). */
static int pfire_replaced(const pilot_slot *s, pfire_gun *g, unsigned slot, unsigned index,
                          unsigned char *controller, int take) {
    const char *kind = pfire_class(controller);
    int stock = pnat_mode == PNAT_MODE_STOCK && (pstk_slot_mask >> (slot - 1) & 1u);
    int local = !strcmp(kind, "unreadable") ||
                (!stock && (s->player || !strcmp(kind, "player") || !strcmp(kind, "player_bomb")));
    if (local || !g->foreign) {
        pfire_last_tick = stats.issued;
        pfire_last_slot = slot;
        pfire_last_gun = index;
        pfire_last_class = kind;
        pfire_last_local = local;
    }
    if (local) {
        pfire_stage = "controller_replaced";
        return 0;
    }
    if (!g->foreign) {
        g->foreign = 1;
        ++pfire_replaced_by_sim;
    }
    if (!take) {
        return 2;
    }
    unsigned char firing = 0, flag = 0;
    if (!read_local(g->object + PFIRE_FIRING, &firing, 1)) {
        pfire_stage = "retake";
        return 0;
    }
    if (firing) {
        ++pfire_retake_waits; /* not taken mid-shot, as at the lease */
        return 2;
    }
    if (controller && !pfire_is(controller, PFIRE_MINDLESS_VTABLE)) {
        ((pfire_shoot_fn)(X4P(PFIRE_STOP)))(g->object); /* deletes the simulation's controller */
        if (!read_local(g->object + PFIRE_CONTROLLER, &controller, 8) || controller) {
            pfire_stage = "retake";
            return 0;
        }
    }
    if (!controller) {
        ((pfire_shoot_fn)(X4P(PFIRE_START)))(g->object);
        ++pfire_installs;
        if (!read_local(g->object + PFIRE_CONTROLLER, &controller, 8)) {
            pfire_stage = "retake";
            return 0;
        }
    }
    if (!pfire_is(controller, PFIRE_MINDLESS_VTABLE) || !read_local(controller + PFIRE_FLAG, &flag, 1)) {
        pfire_stage = "retake";
        return 0;
    }
    g->controller = controller;
    g->flag = flag;
    g->foreign = 0;
    ++pfire_retaken;
    return 1;
}

/* ---- Holding, ending and following the lease ---- */

/* Keep a leased slot's guns ours and their triggers as this step's triggers want them, before this
 * tick's walk. A gun no longer found (destroyed) is dropped. */
static int pfire_hold(const pilot_slot *s, pfire_slot *f, unsigned slot, unsigned char triggers) {
    for (unsigned g = 0; g < f->count;) {
        pfire_gun *gun = &f->guns[g];
        const unsigned char want = pfire_group_wants(gun->groups, triggers);
        unsigned char *controller = NULL, flag = 0;
        if (pfire_find(gun->runtime) != gun->object) {
            memmove(gun, gun + 1, (size_t)(f->count - g - 1) * sizeof(*gun));
            --f->count;
            ++pfire_guns_lost;
            continue;
        }
        if (!read_local(gun->object + PFIRE_CONTROLLER, &controller, 8)) {
            pfire_stage = "read";
            return 0;
        }
        if (controller != gun->controller || !pfire_is(controller, PFIRE_MINDLESS_VTABLE)) {
            int kept = pfire_replaced(s, gun, slot, g, controller, 1);
            if (!kept) {
                return 0;
            }
            if (kept == 2) {
                ++g;
                continue;
            }
            controller = gun->controller;
        }
        if (!read_local(controller + PFIRE_FLAG, &flag, 1)) {
            pfire_stage = "read";
            return 0;
        }
        if (flag != gun->flag) {
            ++pfire_trigger_restored; /* <shoot>/<stop_shooting> on our controller */
        }
        if (flag != want && !pfire_write_byte(controller + PFIRE_FLAG, want)) {
            pfire_stage = "write";
            return 0;
        }
        gun->flag = want;
        if (want && (gun->groups & PFIRE_SECONDARY) && (triggers & PFIRE_SECONDARY)) {
            unsigned char firing = 0;
            ++pfire_second[slot - 1].guns;
            pfire_second[slot - 1].fired += read_local(gun->object + PFIRE_FIRING, &firing, 1) && firing;
        }
        ++g;
    }
    return 1;
}
/* After the window: each trigger still set is cleared once; a gun the
 * simulation took meanwhile is let go. */
static int pfire_end(const pilot_slot *s, pfire_slot *f, unsigned slot) {
    for (unsigned g = 0; f->leased && g < f->count; g++) {
        pfire_gun *gun = &f->guns[g];
        unsigned char *controller = NULL;
        if (!gun->flag || gun->foreign) {
            continue;
        }
        if (pfire_find(gun->runtime) != gun->object) {
            gun->flag = 0;
            continue;
        }
        if (!read_local(gun->object + PFIRE_CONTROLLER, &controller, 8)) {
            pfire_stage = "read";
            return 0;
        }
        if (controller != gun->controller || !pfire_is(controller, PFIRE_MINDLESS_VTABLE)) {
            if (!pfire_replaced(s, gun, slot, g, controller, 0)) {
                return 0;
            }
            gun->flag = 0;
            ++pfire_let_go;
            continue;
        }
        if (!pfire_write_byte(controller + PFIRE_FLAG, 0)) {
            pfire_stage = "write";
            return 0;
        }
        gun->flag = 0;
    }
    return 1;
}
/* A leased slot's guns as its active group holds them now: one that left is let go (its trigger cleared if it
 * is still ours; one that is gone counts as lost, as pfire_hold's), a new one is taken after the others
 * (firing: a later tick). */
static int pfire_follow(pfire_slot *f, unsigned char *ship) {
    pfire_gun found[PFIRE_GUNS];
    const unsigned n = pfire_collect(ship, found);
    for (unsigned g = 0; g < f->count;) {
        pfire_gun *gun = &f->guns[g];
        unsigned at = 0;
        unsigned char *controller = NULL;
        while (at < n && found[at].runtime != gun->runtime) {
            ++at;
        }
        if (at < n) {
            gun->groups = found[at].groups;
            ++g;
            continue;
        }
        if (pfire_find(gun->runtime) != gun->object) {
            ++pfire_guns_lost;
        } else {
            if (!read_local(gun->object + PFIRE_CONTROLLER, &controller, 8)) {
                return 0;
            }
            if (gun->flag && !gun->foreign && controller == gun->controller &&
                pfire_is(controller, PFIRE_MINDLESS_VTABLE) &&
                !pfire_write_byte(controller + PFIRE_FLAG, 0)) {
                return 0;
            }
            ++pfire_follow_left;
        }
        memmove(gun, gun + 1, (size_t)(f->count - g - 1) * sizeof(*gun));
        --f->count;
    }
    for (unsigned i = 0; i < n && f->count < PFIRE_GUNS; i++) {
        unsigned g = 0;
        unsigned char firing = 0;
        while (g < f->count && f->guns[g].runtime != found[i].runtime) {
            ++g;
        }
        if (g < f->count) {
            continue;
        }
        if (!read_local(found[i].object + PFIRE_FIRING, &firing, 1)) {
            return 0;
        }
        if (firing) {
            ++pfire_lease_waits;
            continue;
        }
        if (!pfire_take(&found[i])) {
            return 0;
        }
        f->guns[f->count++] = found[i];
        ++pfire_follow_taken;
    }
    return 1;
}

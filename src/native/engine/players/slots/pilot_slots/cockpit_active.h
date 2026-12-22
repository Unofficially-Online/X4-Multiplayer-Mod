/* Pilot slots, part: deterministic U::Ship::ShouldCockpitBeActive hook for slots 2..N (C twin of
 * cockpit_active.rs; C build only; its state: hud_state.h; install/restore: status.h). */

/* ---- Xenon / holographic cockpit activation ---- */

static unsigned char *pslot_cockpit_resolve_floor(uint64_t floor_id) {
    if (pslot_cockpit_find_test) {
        return pslot_cockpit_find_test(floor_id);
    }
    if (!pnat_base) {
        return NULL;
    }
    void *map = NULL;
    if (!read_local(X4B(pnat_base, X4_RVA_UNIVERSE_ID_MAP), &map, 8) || !map) {
        return NULL;
    }
    unsigned char *found = NULL;
    __try {
        found = ((unsigned char *(*)(void *, uint64_t, unsigned))(void *)X4B(
                pnat_base, X4_RVA_UNIVERSE_ID_MAP_FIND))(map, floor_id, 4);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        found = NULL;
    }
    return found;
}

static unsigned char *pslot_cockpit_ship_of(unsigned char *component) {
    unsigned char *ship = NULL;
    __try {
        ship = pslot_cockpit_ship_of_test ? pslot_cockpit_ship_of_test(component) : pfslot_ship_of(component);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        ship = NULL;
    }
    return ship;
}

__attribute__((noinline)) static unsigned char pslot_cockpit_active(void *ship) {
    const pslot_cockpit_fn original =
            pslot_cockpit_original
                    ? pslot_cockpit_original
                    : (pslot_cockpit_fn)(void *)(pslot_cockpit_page + PSLOT_COCKPIT_TRAMPOLINE);
    const unsigned char answer = original(ship);
    InterlockedIncrement64(&pslot_cockpit_asked);
    if (answer || !pslot_armed || !ship) {
        return answer;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const pslot_slot *const s = &pslots[k];
        if (!s->seated) {
            continue;
        }
        if (!s->walking) {
            unsigned char *const at = s->aboard ? s->aboard : s->ship;
            if (at == (unsigned char *)ship) {
                InterlockedIncrement64(&pslot_cockpit_seated);
                return 1;
            }
            continue;
        }
        unsigned char *const fpc =
                pslot_cockpit_fpc_test ? pslot_cockpit_fpc_test(k) : pfslot_walking_fpc(k);
        if (!fpc) {
            continue;
        }
        unsigned char *floor_part = NULL;
        uint64_t flags = 0, floor_id = 0;
        if (!read_local(fpc + PSLOT_COCKPIT_FLOOR_PART, &floor_part, 8) || !floor_part ||
            !read_local(floor_part + PSLOT_COCKPIT_PART_FLAGS, &flags, 8) ||
            !(flags & PSLOT_COCKPIT_TRIGGER_INSIDE) ||
            !read_local(fpc + PSLOT_COCKPIT_FLOOR_ID, &floor_id, 8) || !floor_id) {
            continue;
        }
        unsigned char *const floor_comp = pslot_cockpit_resolve_floor(floor_id);
        if (!floor_comp) {
            continue;
        }
        unsigned char *const floor_ship =
                floor_comp == (unsigned char *)ship ? floor_comp : pslot_cockpit_ship_of(floor_comp);
        if (floor_ship == (unsigned char *)ship) {
            InterlockedIncrement64(&pslot_cockpit_walking);
            return 1;
        }
    }
    return 0;
}

/* Pilot present, part: U::Ship::vfunc836 (0x7d4d40, vtable slot 836 +0x1a20) vtable hook for
 * Client k >= 2 so flyable ships with opaque exterior carapaces (Xenon PE, P, SE, F/B, etc.) cull
 * non-visible_inside exterior hull parts and render visible_inside cockpit interiors during Client k's
 * presentation pass.
 *
 * Swapping vtable slot 836 across all 7 ship vtables leaves 0x7d4d40's code bytes untouched (preserving
 * pilot_stock_view's SHA pin) and verifies slot 836 == X4B(pnat_base, 0x7d4d40) before swapping so
 * version shifts fail-safe cleanly. Outside pres_open, on Client 1, or on any non-UI thread, calls
 * forward directly to the original 0x7d4d40 with zero simulation/lockstep impact. */

#define PRES_SHIP_HIDE_EXTERIOR_SLOT 836u /* vtable +0x1a20 */
#define PRES_SHIP_HIDE_EXTERIOR_FN 0x7d4d40u /* 9.00 RVA (634655: 0x7d4e60) */
#define PRES_SHIP_RESOLVE_ID_FN 0xcd480u /* ResolveComponentID(&id) -> Component* */
#define PRES_SHIP_VTABLE_COUNT 7u
#define PRES_SHIP_FPC_FLOOR_ID 0x390u /* FirstPersonController: floor ComponentID */
#define PRES_SHIP_FPC_FLOOR_PART 0x398u /* FirstPersonController: floor Part* */
#define PRES_SHIP_PART_FLAGS 0xe8u /* Part: bit 32 = trigger_inside */
#define PRES_SHIP_CONN_FLAGS 0xf0u /* Connection: bit 32 = trigger_inside */
#define PRES_SHIP_TRIGGER_INSIDE_BIT 0x100000000ULL
#define PRES_SHIP_MACRO 0x60u /* Component: macro pointer (FUN_14069ffb0) */
#define PRES_SHIP_MACRO_CONNS 0xc8u /* Macro: connection vector pointer */
#define PRES_SHIP_MACRO_TMPL 0x48u /* Macro: template pointer */
#define PRES_SHIP_TMPL_CONNS 0x1b8u /* Template: connection vector pointer */
#define PRES_SHIP_IS_A_SLOT (0x11e0u / 8u) /* Component vtable +0x11e0: IsClass(self, 0x75) */
#define PRES_SHIP_CLASS_ID 0x75 /* U::Ship class id used by GetShip (0x48ed00) */
#define PRES_SHIP_CONNS_MAX 4096u

typedef unsigned char (*pres_ship_hide_fn)(void *, void *);
typedef unsigned char *(*pres_ship_resolve_fn)(const uint64_t *);
typedef unsigned char *(*pres_ship_fpc_fn)(unsigned);

static const unsigned pres_ship_vtables[PRES_SHIP_VTABLE_COUNT] = {
        0x2b84a98u, /* U::Ship */
        0x2b82440u, /* U::ShipMedium */
        0x2b7feb8u, /* U::ShipSmall */
        0x2b9bff8u, /* U::ShipLarge */
        0x2b99a88u, /* U::ShipExtraLarge */
        0x2b7d738u, /* U::ShipExtraSmall */
        0x2b789b0u, /* U::SpaceSuit */
};

static pres_ship_hide_fn pres_cockpit_original;
static pres_ship_resolve_fn pres_cockpit_resolve_test; /* optional test override */
static pres_ship_fpc_fn pres_cockpit_fpc_test; /* optional test override */
static unsigned pres_cockpit_installed_mask;
static unsigned char *pres_cockpit_cached_ship;
static unsigned char pres_cockpit_cached_inside;

/* Resolve a floor ComponentID via X4's 0xcd480 (or test override), guarded against faults. */
static unsigned char *pres_cockpit_resolve_id(const uint64_t *id) {
    const pres_ship_resolve_fn resolve =
            pres_cockpit_resolve_test ? pres_cockpit_resolve_test : (pres_ship_resolve_fn)X4P(PRES_SHIP_RESOLVE_ID_FN);
    unsigned char *result = NULL;
    __try {
        result = resolve(id);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        result = NULL;
    }
    return result;
}

/* First U::Ship ancestor of `c` (read-only equivalent of 0x48ed00 without touching refcounts):
 * checks vtable +0x11e0(c, 0x75) and walks the render view-cache parent, falling back to PRES_PARENT. */
static unsigned char *pres_cockpit_ship_of(unsigned char *c, unsigned bank) {
    for (unsigned depth = 0; c && depth < 32u; depth++) {
        void **vt = NULL;
        unsigned char is_ship = 0;
        int fault = 0;
        if (!read_local(c, &vt, 8) || !vt) {
            return NULL;
        }
        __try {
            is_ship = ((unsigned char (*)(void *, int))vt[PRES_SHIP_IS_A_SLOT])(c, PRES_SHIP_CLASS_ID);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            return NULL;
        }
        if (is_ship) {
            return c;
        }
        unsigned char *next = NULL;
        if (!read_local(c + PRES_VIEW_CACHE + bank * PRES_VIEW_STRIDE, &next, 8)) {
            return NULL;
        }
        if (!next && !read_local(c + PRES_PARENT, &next, 8)) {
            return NULL;
        }
        c = next;
    }
    return NULL;
}

/* Whether `ship` has any connection with the trigger_inside flag (conn + 0xf0 bit 32), matching
 * FUN_14069ffb0(ship)'s connection vector lookup; cached per ship pointer for O(1) per-frame cost. */
static unsigned char pres_cockpit_ship_has_trigger_inside(unsigned char *ship) {
    if (!ship) {
        return 0;
    }
    if (ship == pres_cockpit_cached_ship) {
        return pres_cockpit_cached_inside;
    }
    unsigned char found = 0;
    unsigned char *macro = NULL, *vec = NULL;
    if (read_local(ship + PRES_SHIP_MACRO, &macro, 8) && macro) {
        if (!read_local(macro + PRES_SHIP_MACRO_CONNS, &vec, 8) || !vec) {
            unsigned char *tmpl = NULL;
            if (read_local(macro + PRES_SHIP_MACRO_TMPL, &tmpl, 8) && tmpl) {
                read_local(tmpl + PRES_SHIP_TMPL_CONNS, &vec, 8);
            }
        }
    }
    if (vec) {
        uintptr_t bounds[2] = {0, 0};
        if (read_local(vec, bounds, sizeof(bounds)) && bounds[1] >= bounds[0] &&
            (bounds[1] - bounds[0]) % 8u == 0) {
            size_t count = (size_t)((bounds[1] - bounds[0]) / 8u);
            if (count > PRES_SHIP_CONNS_MAX) {
                count = PRES_SHIP_CONNS_MAX;
            }
            for (size_t i = 0; i < count; i++) {
                unsigned char *conn = NULL;
                uint64_t flags = 0;
                if (read_local((const unsigned char *)(bounds[0] + i * 8u), &conn, 8) && conn &&
                    read_local(conn + PRES_SHIP_CONN_FLAGS, &flags, 8) &&
                    (flags & PRES_SHIP_TRIGGER_INSIDE_BIT)) {
                    found = 1;
                    break;
                }
            }
        }
    }
    pres_cockpit_cached_ship = ship;
    pres_cockpit_cached_inside = found;
    return found;
}

static unsigned char pres_ship_hide_exterior(void *ship, void *camera) {
    if (!InterlockedCompareExchange(&pres_open, 0, 0) || pres_slot < 2u || pres_slot > PILOT_SLOTS ||
        GetCurrentThreadId() != ui_thread) {
        return pres_cockpit_original ? pres_cockpit_original(ship, camera) : 0;
    }
    unsigned char *universe = NULL, *main_camera = NULL;
    if (!read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) || !universe ||
        !read_local(universe + PRES_CAMERA, &main_camera, 8)) {
        return 0;
    }
    if (camera && camera != (void *)main_camera) {
        return 0;
    }
    if (main_camera) {
        int mode = 0;
        if (!read_local(main_camera + PRES_MODE, &mode, 4) || mode != 0) {
            return 0;
        }
    }
    const pslot_slot *s = &pslots[pres_slot];
    if (!s->seated) {
        return 0;
    }
    if (s->walking) {
        const pres_ship_fpc_fn get_fpc = pres_cockpit_fpc_test ? pres_cockpit_fpc_test : pfslot_walking_fpc;
        unsigned char *fpc = get_fpc(pres_slot);
        uint64_t floor_id = 0, part_flags = 0;
        unsigned char *floor_part = NULL;
        if (!fpc || !read_local(fpc + PRES_SHIP_FPC_FLOOR_ID, &floor_id, 8) || !floor_id ||
            !read_local(fpc + PRES_SHIP_FPC_FLOOR_PART, &floor_part, 8) || !floor_part ||
            !read_local(floor_part + PRES_SHIP_PART_FLAGS, &part_flags, 8) ||
            !(part_flags & PRES_SHIP_TRIGGER_INSIDE_BIT)) {
            return 0;
        }
        unsigned char *floor_comp = pres_cockpit_resolve_id(&floor_id);
        unsigned char *p1 = NULL;
        unsigned bank = 0;
        if (!floor_comp || !read_local(universe + VPS_SINGLETON, &p1, 8) || !p1) {
            return 0;
        }
        if (!read_local(X4B(pnat_base, PRES_VIEW_INDEX), &bank, 4) || bank > 1u) {
            bank = 0;
        }
        return pres_cockpit_ship_of(floor_comp, bank) == (unsigned char *)ship &&
               pres_cockpit_ship_of(p1, bank) == (unsigned char *)ship;
    }
    unsigned char *seat_ship = s->aboard ? s->aboard : s->ship;
    if ((unsigned char *)ship != seat_ship) {
        return 0;
    }
    return pres_cockpit_ship_has_trigger_inside((unsigned char *)ship);
}

static int pres_cockpit_install(void) {
    void *expected = (void *)X4B(pnat_base, PRES_SHIP_HIDE_EXTERIOR_FN);
    pres_cockpit_original = (pres_ship_hide_fn)expected;
    pres_cockpit_installed_mask = 0;
    pres_cockpit_cached_ship = NULL;
    pres_cockpit_cached_inside = 0;
    for (unsigned i = 0; i < PRES_SHIP_VTABLE_COUNT; i++) {
        void **slot = (void **)(X4B(pnat_base, pres_ship_vtables[i]) + 8u * PRES_SHIP_HIDE_EXTERIOR_SLOT);
        void *current = NULL;
        if (!read_local(slot, &current, 8) || current != expected) {
            continue; /* fail-safe: only swap when slot 836 holds 0x7d4d40 */
        }
        if (pnat_swap8(slot, expected, (void *)pres_ship_hide_exterior, 1)) {
            pres_cockpit_installed_mask |= 1u << i;
        }
    }
    return 1;
}

static int pres_cockpit_intact(void) {
    for (unsigned i = 0; i < PRES_SHIP_VTABLE_COUNT; i++) {
        if (!(pres_cockpit_installed_mask & (1u << i))) {
            continue;
        }
        void **slot = (void **)(X4B(pnat_base, pres_ship_vtables[i]) + 8u * PRES_SHIP_HIDE_EXTERIOR_SLOT);
        if (*(void *volatile *)slot != (void *)pres_ship_hide_exterior) {
            return 0;
        }
    }
    return 1;
}

static void pres_cockpit_uninstall(void) {
    void *original = (void *)pres_cockpit_original;
    for (unsigned i = PRES_SHIP_VTABLE_COUNT; i-- > 0;) {
        if (!(pres_cockpit_installed_mask & (1u << i))) {
            continue;
        }
        void **slot = (void **)(X4B(pnat_base, pres_ship_vtables[i]) + 8u * PRES_SHIP_HIDE_EXTERIOR_SLOT);
        if (pnat_swap8(slot, (void *)pres_ship_hide_exterior, original, 1)) {
            pres_cockpit_installed_mask &= ~(1u << i);
        }
    }
    pres_cockpit_cached_ship = NULL;
    pres_cockpit_cached_inside = 0;
}

/* Pilot foot slots, part: a docked ship's seat. */

/* ---- A docked ship's seat ---- */

/* A slot whose ship docked sits in it without a PlayerController, as X4's own player does. Its stand-up skips
 * the release; its sit-down there seats it without a take; once the ship is free again the pass takes its
 * controls. A ship is docked by X4's own answer, a docking or undocking controller on it, or a container
 * above it (stored in a carrier). Status docked=. */
static volatile LONG64 pfslot_dock_takes, pfslot_dock_sits, pfslot_dock_getups, pfslot_dock_inside;
static int (*pfslot_ship_docked_test)(const unsigned char *ship); /* tests: in place of X4's answer */
static int pfslot_ship_inside(const unsigned char *ship) {
    unsigned char *c = (unsigned char *)ship;
    for (unsigned depth = 0; depth < 16; depth++) {
        void **vt = NULL;
        unsigned char is = 0;
        int fault = 0;
        if (!read_local(c + 0x70, &c, 8) || !c || !read_local(c, &vt, 8) || !vt) {
            return 0;
        }
        __try {
            is = ((unsigned char (*)(void *, int))vt[0x11e8 / 8])(c, 0x6f);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault) {
            return 0;
        }
        if (is) {
            return 1;
        }
    }
    return 0;
}
/* X4's dock connection counts only while a docking bay is above the ship: X4 can leave the connection on a
 * ship that has flown on, and saves it. A left-over connection is counted (dock_left). */
static unsigned char *(*pfslot_dock_test)(unsigned char *ship); /* tests: in place of 7ced40 */
static volatile LONG64 pfslot_dock_leftovers;
static int pfslot_dock_held(unsigned char *ship) {
    unsigned char *dock = NULL, *c = ship;
    int fault = 0;
    if (pfslot_dock_test) {
        dock = pfslot_dock_test(ship);
    } else {
        __try {
            (void)((void *(*)(void *, void **))(void *)(X4B(pnat_base, PVEHK_DOCKED)))(ship, (void **)&dock);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
    }
    if (fault || !dock) {
        return 0;
    }
    for (unsigned depth = 0; depth < 16; depth++) {
        void **vt = NULL;
        unsigned char is = 0;
        if (!read_local(c + 0x70, &c, 8) || !c || !read_local(c, &vt, 8) || !vt) {
            break;
        }
        __try {
            is = ((unsigned char (*)(void *, int))vt[0x11e8 / 8])(c, 0x28);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault || is) {
            return 1; /* unreadable: X4's own answer */
        }
    }
    InterlockedIncrement64(&pfslot_dock_leftovers);
    return 0;
}
/* A docking bay above the ship. X4 lets an undocking ship go by connecting it to its zone, but its dock
 * connection stays: the parents decide. Unreadable: docked. */
static int pfslot_bay_above(const unsigned char *ship) {
    unsigned char *c = (unsigned char *)ship;
    for (unsigned depth = 0; depth < 16; depth++) {
        void **vt = NULL;
        unsigned char is = 0;
        int fault = 0;
        if (!read_local(c + 0x70, &c, 8) || !c || !read_local(c, &vt, 8) || !vt) {
            return 0;
        }
        __try {
            is = ((unsigned char (*)(void *, int))vt[0x11e8 / 8])(c, 0x28);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (fault || is) {
            return 1;
        }
    }
    return 0;
}
/* X4's docking controller holds the ship: a docking bay or a container is above it. X4 hangs a ship on its bay
 * first and gives it that controller then (0x540530). On a ship out in its zone it is left over (dock_left): X4
 * let the ship go at once (0x5423c0), which replaces the controller of its own player's ship alone. */
static int pfslot_docks_held(const unsigned char *ship) {
    if (pfslot_bay_above(ship) || pfslot_ship_inside(ship)) {
        return 1;
    }
    InterlockedIncrement64(&pfslot_dock_leftovers);
    return 0;
}
static int pfslot_ship_docked(unsigned char *ship) {
    if (pfslot_ship_docked_test) {
        return pfslot_ship_docked_test(ship);
    }
    if (!ship || !pnat_base) {
        return 0;
    }
    /* Its undocking controller says nothing by itself: the ship keeps it after X4 has let it go. Its docking
     * controller: docked or on the way in, unless it is left over. */
    if (pfoot_ship_undocks(ship)) {
        return pfslot_bay_above(ship);
    }
    if (pfoot_ship_docks(ship)) {
        return pfslot_docks_held(ship);
    }
    if (pfslot_ship_inside(ship)) {
        InterlockedIncrement64(&pfslot_dock_inside);
        return 1;
    } /* stored in a carrier, or at a dock */
    if (!pvehk_poll_on) {
        return 1; /* X4's answer cannot be asked on this image: a docked seat stays docked */
    }
    return pfslot_dock_held(ship);
}
/* A seat's question (players/slots/pilot_slots.h pslot_seat): docked or stored by X4's own answers only.
 * Where X4 cannot be asked, not docked: a new seat takes, and pfslot_ship_docked keeps a docked seat
 * docked. */
static int pfslot_seat_docked(unsigned char *ship) {
    if (pfslot_ship_docked_test) {
        return pfslot_ship_docked_test(ship);
    }
    if (!ship || !pnat_base) {
        return 0;
    }
    if (pfoot_ship_undocks(ship) || pfoot_ship_docks(ship)) {
        return pfslot_ship_docked(ship); /* on its way out or in: X4's answer as the walking seat has it */
    }
    if (pfslot_ship_inside(ship)) {
        return 1;
    }
    if (!pfslot_dock_test && !pvehk_poll_on &&
        !hash_ok(X4B(pnat_base, PVEHK_DOCKED), PVEHK_DOCKED_SIZE, PVEHK_DOCKED_SHA)) {
        return 0;
    }
    return pfslot_dock_held(ship);
}

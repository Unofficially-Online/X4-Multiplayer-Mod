/* Guest HUD room scanners. X4 starts its scanners in the first player's room. When the guest
 * moves, collect the rooms visible from the guest's room and update only the listeners added here.
 * The scope and RNG save are shared with pilot_present. A failed pin disables only this pass.
 *
 * Player 1 has X4's own scanners, told by X4 when that player walks or its ship docks. A ship flown by player
 * k docks in slot k's scope, so X4 tells the dock's rooms to player k: a player 1 riding along was not told,
 * found nothing to click on that station and nobody to talk to, until its own ship flew off and docked again.
 * So the same pass runs on player 1's PC, outside any scope: it adds only what X4 did not (status added).
 * X4MP_FIRST_ROOMS=0 (that PC's own) switches it off. */
#include "x4/ui/room_scanner.h"

#define PHR_EVERY 30u /* scope passes between two collects of the same room */
#define PHR_ROOMS 64u
#define PHR_HOLD 64u
static int phr_on; /* with phz_on, when the pins hold */
static int phr_first = -1; /* player 1's PC: 1 on, 0 off, -1 not asked yet */
static void *(*phr_lookup)(uint64_t id); /* the ID map (psctx_lookup; a test's) */
static unsigned char *phr_anchor; /* slot k's room at the last collect */
static uint64_t phr_anchor_id;
static LONG64 phr_collected_pass = -(LONG64)PHR_EVERY;
#define PHR_HELD_SCANNERS 8u
static struct {
    unsigned char *room;
    uint64_t id;
    unsigned char *scanners[PHR_HELD_SCANNERS];
    unsigned n;
} phr_held[PHR_HOLD]; /* the rooms this module added, for which scanners */
static unsigned phr_nheld, phr_last_scanners;
static uint64_t phr_last_room;
static int phr_last_listeners;
static volatile LONG64 phr_passes, phr_collects, phr_added_n, phr_removed_n, phr_refused, phr_faults,
        phr_full;
static void *psctx_lookup(uint64_t id); /* players/slots/pilot_present.h: the ID map */
static int phr_pins(void) {
    if (!phr_bind_scanners()) {
        return 0;
    }
    phr_lookup = psctx_lookup;
    return 1;
}

/* The talk diagnostic counts only started scanners, returning -1 on an unreadable room. */
static __attribute__((unused)) int phr_room_listened(unsigned char *component) {
    unsigned char *manager = NULL, *scanners[PHZ_SCANNERS], *room = NULL, *parent = NULL;
    int found = 0, count = 0, fault = 0;
    if (!phr_vt[0] || !phz_manager_at || !component || !read_local(phz_manager_at, &manager, 8) || !manager ||
        !read_local(component + PHZ_PARENT, &parent, 8)) {
        return -1;
    }
    __try {
        room = phr_room_of(parent);
        if (room && (found = phr_scanners(manager, scanners, PHZ_SCANNERS)) >= 0) {
            for (int i = 0; i < found; i++) {
                const int on = phr_listens(room, scanners[i]);
                if (on < 0) {
                    count = -1;
                    break;
                }
                count += on;
            }
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    return fault || !room || found < 0 ? -1 : count;
}
static void phr_fail(void) {
    phr_on = 0;
    phr_first = 0;
    InterlockedIncrement64(&phr_faults);
}

static int phr_contains(unsigned char **items, int count, unsigned char *item) {
    for (int i = 0; i < count; ++i) {
        if (items[i] == item) {
            return 1;
        }
    }
    return 0;
}

/* Only detach listeners added by this pass, while both the room and scanner still exist. */
static int phr_drop_rooms(unsigned char *player, double time, unsigned char **rooms, int nrooms,
                          unsigned char **scanners, int nscanners) {
    for (unsigned h = 0; h < phr_nheld;) {
        if (phr_contains(rooms, nrooms, phr_held[h].room)) {
            h++;
            continue;
        }
        if (phr_lookup && phr_lookup(phr_held[h].id) == phr_held[h].room) {
            for (unsigned j = 0; j < phr_held[h].n; j++) {
                unsigned char *scanner = phr_held[h].scanners[j];
                if (!phr_contains(scanners, nscanners, scanner) ||
                    phr_listens(phr_held[h].room, scanner) != 1) {
                    continue;
                }
                if (!phr_call(phr_removed, scanner, player, time, phr_held[h].room)) {
                    return 0;
                }
                InterlockedIncrement64(&phr_removed_n);
            }
        }
        phr_held[h] = phr_held[--phr_nheld];
    }
    return 1;
}

/* Keep an entry only after the engine accepts the listener. */
static void phr_add_rooms(unsigned char *player, double time, unsigned char *room, unsigned char **rooms,
                          int nrooms, unsigned char **scanners, int nscanners) {
    for (int r = 0; r < nrooms; r++) {
        int added = 0;
        unsigned h = 0;
        while (h < phr_nheld && phr_held[h].room != rooms[r]) {
            h++;
        }
        for (int s = 0; s < nscanners; s++) {
            const int on = phr_listens(rooms[r], scanners[s]);
            if (on != 0) {
                continue;
            }
            if (!phr_call(phr_added, scanners[s], player, time, rooms[r])) {
                phr_fail();
                return;
            }
            if (phr_listens(rooms[r], scanners[s]) != 1) {
                InterlockedIncrement64(&phr_refused);
                continue;
            } /* X4's own visibility said no */
            added = 1;
            InterlockedIncrement64(&phr_added_n);
            if (h == phr_nheld) {
                if (phr_nheld == PHR_HOLD) {
                    InterlockedIncrement64(&phr_full);
                    continue;
                }
                phr_held[h].room = rooms[r];
                phr_held[h].id = phz_id(rooms[r]);
                phr_held[h].n = 0;
                phr_nheld++;
            }
            if (phr_held[h].n < PHR_HELD_SCANNERS) {
                phr_held[h].scanners[phr_held[h].n++] = scanners[s];
            }
        }
        if (added || rooms[r] == room) {
            int listeners = 0;
            for (int s = 0; s < nscanners; s++) {
                listeners += phr_listens(rooms[r], scanners[s]) == 1;
            }
            phr_last_room = phz_id(rooms[r]);
            phr_last_listeners = listeners;
        }
    }
}
/* The rooms near the player X4's HUD shows, for each of its room scanners. */
static void phr_pass(void) {
    unsigned char *manager = NULL, *player = NULL, *room = NULL, *rooms[PHR_ROOMS], *scanners[PHZ_SCANNERS];
    int nrooms = 0, nscanners = 0, fault = 0;
    const LONG64 pass = InterlockedIncrement64(&phr_passes);
    if (!read_local(phz_manager_at, &manager, 8) || !manager ||
        !read_local(manager + PHZ_MANAGER_PLAYER, &player, 8) || !player || player != pslot_p1) {
        return;
    }
    __try {
        room = phr_room_of(player);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        phr_fail();
        return;
    }
    const uint64_t room_id = phz_id(room);
    if (room == phr_anchor && room_id == phr_anchor_id && pass - phr_collected_pass < (LONG64)PHR_EVERY) {
        return;
    }
    phr_anchor = room;
    phr_anchor_id = room_id;
    phr_collected_pass = pass;
    InterlockedIncrement64(&phr_collects);
    if (room && (nrooms = phr_rooms(room, rooms, PHR_ROOMS)) < 0) {
        phr_fail();
        return;
    }
    if (room && !phr_contains(rooms, nrooms, room) && nrooms < (int)PHR_ROOMS) {
        rooms[nrooms++] = room;
    }
    __try {
        nscanners = phr_scanners(manager, scanners, PHZ_SCANNERS);
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (fault) {
        phr_fail();
        return;
    }
    if (nscanners < 0) {
        return;
    }
    phr_last_scanners = (unsigned)nscanners;
    if (!nscanners) {
        return;
    }
    const double time = phr_time();
    if (!phr_drop_rooms(player, time, rooms, nrooms, scanners, nscanners)) {
        phr_fail();
        return;
    }
    phr_add_rooms(player, time, room, rooms, nrooms, scanners, nscanners);
}
/* Every UI frame in this client's own presentation scope (pres_ui_move), after the zone pass. */
static void phr_scope_pass(void) {
    if (!phr_on || !phz_on || !phz_manager_at || !InterlockedCompareExchange(&pres_open, 0, 0)) {
        return;
    }
    phr_pass();
}
/* Every UI frame on player 1's PC. No presentation is installed there, so the UI entry is own_predict_hud's
 * (ophud_ui_move), not pres_ui_move. phr_lookup says that the pins hold. */
static void phr_first_pass(void) {
    if (!phr_first || !phr_lookup || !phz_asked || !phz_manager_at || stats.slot != 1 || !stats.active ||
        pstk_scope_slot || InterlockedCompareExchange(&pres_open, 0, 0)) {
        return;
    }
    if (phr_first < 0) {
        char text[4];
        const DWORD got = GetEnvironmentVariableA("X4MP_FIRST_ROOMS", text, sizeof(text));
        phr_first = !(got == 1 && text[0] == '0');
        if (!phr_first) {
            return;
        }
    }
    hud_join(); /* as a scope's start: the last UI move is over before its scanners are touched */
    phr_pass();
}
static void phr_reset(void) {
    phr_first = -1;
    phr_passes = phr_collects = phr_added_n = phr_removed_n = phr_refused = phr_faults = phr_full = 0;
    phr_last_scanners = 0;
    phr_last_room = 0;
    phr_last_listeners = 0;
    phr_anchor = NULL;
    phr_anchor_id = 0;
    phr_collected_pass = -(LONG64)PHR_EVERY;
    phr_nheld = 0;
}
static int phr_status(char *out, size_t capacity) {
    int n = snprintf(out, capacity, " hud_rooms=%d/%lld/%lld/%lld/%lld/%lld/%u/%lld",
                     phr_on || phr_first == 1, (long long)phr_passes, (long long)phr_collects,
                     (long long)phr_added_n, (long long)phr_removed_n, (long long)phr_refused,
                     phr_last_scanners, (long long)phr_faults);
    if (n > 0 && (size_t)n < capacity && phr_full) {
        n += snprintf(out + n, capacity - (size_t)n, "/full%lld", (long long)phr_full);
    }
    if (n > 0 && (size_t)n < capacity && phr_last_room) {
        n += snprintf(out + n, capacity - (size_t)n, "/%llx:%d", (unsigned long long)phr_last_room,
                      phr_last_listeners);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}

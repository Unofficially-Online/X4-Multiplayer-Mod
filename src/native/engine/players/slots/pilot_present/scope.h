/* While a guest borrows the player object, slot one still occupies its saved room. */
static volatile LONG pres_parent_swapped;

/* Pilot present, part: the presentation scope: X4's player takes slot k's identity, and gives it back. */

/* ---- Presenting stops ---- */

static void pres_stop_presenting(const char *why) {
    pres_active = 0;
    pres_stage = "failed";
    if (!strcmp(pres_why, "-")) {
        pres_why = why;
    }
    pres_failed = 1;
    pnat_async_fail(why);
}
static int pres_has_seat(void) {
    return pslots[pres_slot].seated;
}

/* ---- Enter and leave ---- */

static unsigned char *pres_room;
static int pres_room_is; /* the open scope's room, and whether it is one */
static uint64_t pres_last_ship_saved; /* Player+0x6a30 saved across the presentation scope */
static uint64_t pres_cover_saved; /* slot 1's cover, likewise */
/* X4 counts the orders that run below a ship. Those that begin on its player in the scope are slot 1's ship's, not slot
 * k's (in Rust: players/slots/pilot_present/orders_moved.rs). */
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
void x4pres_orders_begin(void *player);
void x4pres_orders_end(void *player, void *lent, void *own);
#else
static __inline void x4pres_orders_begin(void *player) {
    (void)player;
}
static __inline void x4pres_orders_end(void *player, void *lent, void *own) {
    (void)player, (void)lent, (void)own;
}
#endif
static int pres_enter(void) {
    pslot_slot *s = &pslots[pres_slot];
    unsigned char *universe = NULL, *now = NULL, *p1 = pslot_p1;
    unsigned n = 0, p = 0, bank = 0;
    if (!pres_active) {
        return 0;
    }
    if (!pres_open) {
        hud_join(); /* the UI move on the helper holds the scope: it ends first (slot 10 may share it) */
    }
    /* The seat's ship (or shipless room) went in this frame (pilot_death.h): the next pass ends it. */
    if (pdeath_armed && s->seated &&
        (s->ship ? (!pdeath_find || pdeath_find(pdeath_map, s->runtime, 4) != s->ship)
                 : (!s->walking || pslot_ship_dying(s)))) {
        InterlockedIncrement64(&pres_skipped);
        return 0;
    }
    if (pres_open || pstk_scope_slot || GetCurrentThreadId() != ui_thread || !s->seated || !p1 ||
        !vpl_reentry_clear(pnat_base) || !read_local(X4B(pnat_base, VPL_UNIVERSE), &universe, 8) ||
        !universe || !read_local(universe + VPS_SINGLETON, &now, 8) || now != p1 ||
        !read_local(X4B(pnat_base, PRES_VIEW_INDEX), &bank, 4) || bank > 1) {
        InterlockedIncrement64(&pres_skipped);
        return 0;
    }
    x4ppath_picture_scope_begins(); /* a pathing pass beside the scripts reads what is swapped next */
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base == VPL_BASE_PLAYER) {
            if (r->cls == VPL_SIM) {
                memcpy(pres_player_saved + p, p1 + r->offset, r->size);
                memcpy(p1 + r->offset, s->player + r->offset, r->size);
                p += r->size;
            }
            continue;
        }
        if (!(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (r->cls != VPL_LOCAL) {
            memcpy(pres_saved + n, (const void *)(X4B(pnat_base, r->offset)), r->size);
            memcpy((void *)(X4B(pnat_base, r->offset)), s->store + n, r->size);
        }
        n += r->size;
    }
    if (pres_target_set) {
        memcpy(p1 + PRES_TARGET, &pres_local_target, 8);
    }
    /* The player's identity: upward pointers only; its children and the room's children stay. */
    memcpy(&pres_position_saved, p1 + PRES_POSITION, 4);
    memcpy(p1 + PRES_POSITION, s->player + PRES_POSITION, 4);
    /* HoloMap's UMB_GetPlayerTarget (0xde5925) and GetLastPlayerControlledShipID (0x1e4f2c) read p1+0x6a30:
     * serve slot k's own ship (0 when shipless) inside the scope, never slot 1's ship (presentation only). */
    memcpy(&pres_last_ship_saved, p1 + PRES_LAST_SHIP, 8);
    {
        const uint64_t last_ship = s->runtime;
        memcpy(p1 + PRES_LAST_SHIP, &last_ship, 8);
    }
    /* The cover: while the player wears one, X4's menus take only the ship they fly for the company's own
     * (0x3e88d0: names, orders, 'owned by the player'), and the standings are the cover's (0x9f7ef0). In the
     * scope that is slot k's cover, mostly none, never slot 1's. */
    memcpy(&pres_cover_saved, p1 + PRES_COVER, 8);
    memcpy(p1 + PRES_COVER, s->player + PRES_COVER, 8);
    if (memcmp(p1 + PRES_COVER, &pres_cover_saved, 8)) {
        InterlockedIncrement64(&pres_covers);
    }
    memcpy(pres_vector_saved, p1 + PRES_VECTOR, sizeof(pres_vector_saved));
    if (pres_walk_hud && s->walking) { /* on foot: it controls nothing (the cockpit HUD and the radar go) */
        void *none[3] = {&s->vector[0], &s->vector[0], &s->vector[0]};
        memcpy(p1 + PRES_VECTOR, none, sizeof(none));
        InterlockedIncrement64(&pres_walk_scopes);
    } else {
        memcpy(p1 + PRES_VECTOR, s->player + PRES_VECTOR, sizeof(pres_vector_saved));
    }
    /* The room the slot's player is in: its seat's, or the one it walked into (pilot_foot_body.h); kept for
     * the scope's exit. */
    pres_room = pslot_at(s);
    pres_room_is = !s->roomless || s->walk_room != NULL;
    pres_parent_saved = *(unsigned char *volatile *)(p1 + PRES_PARENT);
    x4pres_orders_begin(p1);
    InterlockedExchange(&pres_parent_swapped, 1);
    *(unsigned char *volatile *)(p1 + PRES_PARENT) = pres_room;
    pres_view_at = p1 + PRES_VIEW_CACHE + bank * PRES_VIEW_STRIDE;
    pres_view_parent_saved = *(unsigned char *volatile *)pres_view_at;
    *(unsigned char *volatile *)pres_view_at = pres_room;
    /* The room as the player's room: only when it is a room (a ship without one keeps its attention). */
    if (pres_room_is) {
        memcpy(&pres_room_attention_saved, pres_room + PRES_ATTENTION, 4);
        memcpy(&pres_room_view_attention_saved, pres_room + PRES_VIEW_ATTENTION + bank * PRES_VIEW_STRIDE, 4);
        *(volatile int *)(pres_room + PRES_ATTENTION) = PRES_ROOM_ATTENTION;
        *(volatile int *)(pres_room + PRES_VIEW_ATTENTION + bank * PRES_VIEW_STRIDE) = PRES_ROOM_ATTENTION;
    }
    pres_main_at = NULL;
    {
        unsigned other = bank;
        if (read_local(X4B(pnat_base, PRES_MAIN_INDEX), &other, 4) && other <= 1 && other != bank) {
            pres_main_at = p1 + PRES_VIEW_CACHE + other * PRES_VIEW_STRIDE;
            pres_main_parent_saved = *(unsigned char *volatile *)pres_main_at;
            *(unsigned char *volatile *)pres_main_at = pres_room;
            if (pres_room_is) {
                memcpy(&pres_main_attention_saved, pres_room + PRES_VIEW_ATTENTION + other * PRES_VIEW_STRIDE,
                       4);
                *(volatile int *)(pres_room + PRES_VIEW_ATTENTION + other * PRES_VIEW_STRIDE) =
                        PRES_ROOM_ATTENTION;
            }
        }
    }
    /* The eye at slot k's seat (pilot_eye.h): the player's own pose, live and published, with D applied. */
    peye_enter(p1, pres_view_at, bank, s, pres_parent_saved);
    if (pres_main_at) {
        peye_enter_main(pres_main_at,
                        (unsigned)((size_t)(pres_main_at - (p1 + PRES_VIEW_CACHE)) / PRES_VIEW_STRIDE));
    }
    /* the HUD's anchor scene: no head movement of X4's own player in it */
    peye_anchor_enter(p1, pres_camera);
    pwcam_enter(pres_camera, s); /* a walking slot: the camera on its eye, as after X4's own stand-up */
    /* Slot k's player inventory pointer on X4's player (seated and on foot alike, so C++ HUD/UI checks such
     * as SETA, spacesuit upgrades, illegal wares and workbenches read slot k's inventory, not slot 1's). */
    pres_inventory_open = 0;
    if (pres_slot >= 2 && pres_foot_inventory_at && s->player) {
        memcpy(&pres_foot_inventory_saved, p1 + pres_foot_inventory_at, 8);
        memcpy(p1 + pres_foot_inventory_at, s->player + pres_foot_inventory_at, 8);
        pres_inventory_open = 1;
    }
    /* a walking slot: its interactables and floor (foot.h) */
    pres_foot_enter(p1, s, pres_slot);
    /* its long-range scan's charge ring */
    {
        double now = 0;
        if (pnat_fn.time && pnat_fn.time(&now)) {
            scl_present_enter(p1, pres_slot, now);
        }
    }
    scm_present_enter(p1, pres_slot); /* The charge and the scan share their progress field. */
    InterlockedExchange(&pres_open, 1);
    InterlockedIncrement64(&pres_scopes);
    mpp_active_enter(pres_slot, 1); /* this client's own active mission on its HUD and in its menus */
    rsch_view_enter(pres_slot); /* and its own faction's research, when it has its own faction */
    if (pres_settings_hook) {
        pres_settings_hook(1);
    }
    pstk_fly_show(); /* and its own flight options, for the options menu and the HUD */
    fpres_enter(pres_slot); /* last in, first out: and its own faction as the player faction */
    return 1;
}
static void pres_leave(void) {
    pslot_slot *s = &pslots[pres_slot];
    unsigned char *p1 = pslot_p1;
    unsigned n = 0, p = 0;
    if (!pres_open) {
        return;
    }
    fpres_leave();
    pstk_fly_shown();
    if (pres_settings_hook) {
        pres_settings_hook(0);
    }
    rsch_view_leave(pres_slot);
    mpp_active_leave(pres_slot, 0);
    scm_present_leave(p1);
    scl_present_leave(p1);
    pres_foot_leave(p1, s);
    if (pres_inventory_open) {
        pres_inventory_open = 0;
        if (memcmp(p1 + pres_foot_inventory_at, s->player + pres_foot_inventory_at, 8)) {
            InterlockedIncrement64(&pres_foot_moved);
        }
        memcpy(p1 + pres_foot_inventory_at, &pres_foot_inventory_saved, 8);
    }
    pwcam_leave();
    peye_leave();
    if (pres_room_is) {
        size_t bank = (size_t)(pres_view_at - (p1 + PRES_VIEW_CACHE));
        *(volatile int *)(pres_room + PRES_ATTENTION) = pres_room_attention_saved;
        *(volatile int *)(pres_room + PRES_VIEW_ATTENTION + bank) = pres_room_view_attention_saved;
    }
    if (pres_main_at) {
        const size_t other = (size_t)(pres_main_at - (p1 + PRES_VIEW_CACHE));
        if (pres_room_is) {
            *(volatile int *)(pres_room + PRES_VIEW_ATTENTION + other) = pres_main_attention_saved;
        }
        if (*(unsigned char *volatile *)pres_main_at == pres_room) { /* else the engine's own by now */
            *(unsigned char *volatile *)pres_main_at = pres_main_parent_saved;
        }
        pres_main_at = NULL;
    }
    *(unsigned char *volatile *)pres_view_at = pres_view_parent_saved;
    x4pres_orders_end(p1, pres_room, pres_parent_saved);
    *(unsigned char *volatile *)(p1 + PRES_PARENT) = pres_parent_saved;
    InterlockedExchange(&pres_parent_swapped, 0);
    memcpy(p1 + PRES_VECTOR, pres_vector_saved, sizeof(pres_vector_saved));
    memcpy(p1 + PRES_LAST_SHIP, &pres_last_ship_saved, 8);
    memcpy(p1 + PRES_COVER, &pres_cover_saved, 8);
    memcpy(p1 + PRES_POSITION, &pres_position_saved, 4);
    {
        uint64_t now = 0, was = 0;
        memcpy(&now, p1 + PRES_TARGET, 8);
        if (pres_target_set) {
            was = pres_local_target;
        } else {
            memcpy(&was, s->player + PRES_TARGET, 8);
        }
        if (now != was && !(uirep_families & UIREP_FAMILY_TARGET)) {
            pres_local_target = now;
            pres_target_set = 1;
            pview_slot_target = now;
            InterlockedIncrement64(&pres_targets);
        }
        /* not a refused write: the player's own value goes back below */
        memcpy(p1 + PRES_TARGET, s->player + PRES_TARGET, 8);
    }
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base == VPL_BASE_PLAYER) {
            if (r->cls == VPL_SIM) {
                if (memcmp(p1 + r->offset, s->player + r->offset, r->size)) {
                    InterlockedIncrement64(&pres_refused_player);
                    pres_refused_region = r->name;
                }
                memcpy(p1 + r->offset, pres_player_saved + p, r->size);
                p += r->size;
            }
            continue;
        }
        if (!(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (r->cls != VPL_LOCAL) {
            if (r->cls == VPL_SIM &&
                memcmp((const void *)(X4B(pnat_base, r->offset)), s->store + n, r->size)) {
                InterlockedIncrement64(&pres_refused);
                pres_refused_region = r->name;
            }
            memcpy((void *)(X4B(pnat_base, r->offset)), pres_saved + n, r->size);
        }
        n += r->size;
    }
    InterlockedExchange(&pres_open, 0);
}

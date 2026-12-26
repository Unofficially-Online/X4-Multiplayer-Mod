/* Pilot native, part: install, uninstall and the intact check of every piece. */

/* ---- Uninstall ---- */

/* Every piece back, the live flag and the routed controller first. pnat_restored: all went back. */
static void pnat_uninstall(void) {
    InterlockedExchange(&pnat_live, 0);
    pnat_route_controller = NULL;
    int ok = 1;
    if (pnat_vector_entry) { /* found again by value: the vector may have grown */
        void **where = NULL;
        if (pnat_vector_find(pnat_input, (void *)pnat_space, &where) == 1 &&
            pnat_swap8(where, (void *)pnat_space, X4B(pnat_base, PNAT_SPACE_RVA), 0)) {
            pnat_vector_entry = NULL;
        } else {
            ok = 0;
        }
    }
    for (unsigned i = PNAT_PATCH_COUNT; i-- > 0;) {
        pnat_patch *p = &pnat_patches[i];
        if (p->installed) {
            if (pnat_swap16(p->rva, p->patched, p->original)) {
                p->installed = 0;
            } else {
                ok = 0;
            }
        }
    }
    static void (*const routers[PNAT_SLOTS_ROUTED])(void) = {pnat_vf6, pnat_vf7, pnat_vf10};
    for (unsigned i = 0; i < PNAT_SLOTS_ROUTED; i++) {
        if (pnat_vf_installed[i]) {
            void **slot = (void **)(X4B(pnat_base, PNAT_VTABLE) + 8 * pnat_vf_slots[i]);
            if (pnat_swap8(slot, (void *)routers[i], pnat_vf_orig[i], 1)) {
                pnat_vf_installed[i] = 0;
            } else {
                ok = 0;
            }
        }
    }
    pstk_fly_stop(); /* X4's flight options are this PC's own again */
    if (!pstk_aim_uninstall()) {
        ok = 0;
    }
    if (!pview_uninstall()) {
        ok = 0;
    }
    pfoot_uninstall();
    if (!pfoot_restored) {
        ok = 0;
    }
    if (!uirh_uninstall()) {
        ok = 0; /* before X4 runs on: a held UI reload is X4's in its next frame */
    }
    pnat_installed = !ok;
    pnat_restored = ok;
}

/* ---- Install ---- */

/* At start-2 on the MoveWorker, controls parked by our share: everything is installed inert, then switched on
 * together. post_ship: slot 1 starts at a secondary post of that ship (stock mode only, players/on_foot/
 * pilot_foot.h PFOOT_POST); there is no PlayerController, and the ship is the stock slot's. */
static int pnat_install_on(unsigned char *controller, unsigned char *post_ship) {
    unsigned char *ship = post_ship, *input = NULL;
    if (pnat_installed || (pnat_base == image && !pnat_pins()) ||
        (post_ship ? (controller || pnat_mode != PNAT_MODE_STOCK)
                   : (!controller || !read_local(controller + 0x28, &ship, 8))) ||
        !ship || !read_local(X4B(pnat_base, PNAT_INPUT), &input, 8) || !input ||
        pnat_vector_find(input, X4B(pnat_base, PNAT_SPACE_RVA), &pnat_vector_entry) != 1 ||
        pnat_vector_find(input, (void *)pnat_space, NULL)) {
        pnat_vector_entry = NULL;
        return 0;
    }
    void **vector_entry = pnat_vector_entry;
    pnat_vector_entry = NULL;
    static void (*const routers[PNAT_SLOTS_ROUTED])(void) = {pnat_vf6, pnat_vf7, pnat_vf10};
    pnat_installed = 1;
    pnat_restored = 0;
    pnat_cursor_resume = X4B(pnat_base, PNAT_CURSOR_RESUME);
    for (unsigned i = 0; pnat_routers_used() && i < PNAT_SLOTS_ROUTED; i++) {
        void **slot = (void **)(X4B(pnat_base, PNAT_VTABLE) + 8 * pnat_vf_slots[i]);
        pnat_vf_orig[i] = X4B(pnat_base, pnat_vf_originals[i]);
        pnat_vf_base[i] = X4B(pnat_base, pnat_vf_bases[i]);
        if (!pnat_swap8(slot, pnat_vf_orig[i], (void *)routers[i], 1)) {
            pnat_uninstall();
            return 0;
        }
        pnat_vf_installed[i] = 1;
    }
    for (unsigned i = 0; i < PNAT_PATCH_COUNT; i++) {
        pnat_patch *p = &pnat_patches[i];
        if (!pnat_patch_used(i)) {
            continue;
        }
        memcpy(&p->original, X4B(pnat_base, p->rva), 16);
        if (memcmp(&p->original, X4EXPECT(p->rva, p->expected, 16), 16)) {
            pnat_uninstall();
            return 0;
        }
        p->patched = pnat_jump(p->target);
        if (!pnat_swap16(p->rva, p->original, p->patched)) {
            pnat_uninstall();
            return 0;
        }
        p->installed = 1;
    }
    if (!pnat_swap8(vector_entry, X4B(pnat_base, PNAT_SPACE_RVA), (void *)pnat_space, 0)) {
        pnat_uninstall();
        return 0;
    }
    pnat_vector_entry = vector_entry;
    pnat_controller = controller;
    pnat_ship = ship;
    pnat_input = input;
    pnat_req_tick = 0;
    pnat_req_mask = 0;
    memset(pnat_range_active, 0, sizeof(pnat_range_active));
    memset(pnat_fire.held, 0, sizeof(pnat_fire.held));
    if (pnat_mode != PNAT_MODE_STOCK) {
        pnat_route_controller = controller;
    }
    InterlockedExchange(&pnat_live, 1);
    return 1;
}
static int pnat_install(unsigned char *controller) {
    return pnat_install_on(controller, NULL);
}

/* ---- Every piece in place ---- */

/* Checked every live pass; finds the SPACE entry again, since the vector may have grown. */
static int pnat_intact(void) {
    static void (*const routers[PNAT_SLOTS_ROUTED])(void) = {pnat_vf6, pnat_vf7, pnat_vf10};
    for (unsigned i = 0; pnat_routers_used() && i < PNAT_SLOTS_ROUTED; i++) {
        if (!pnat_vf_installed[i] ||
            *(void *volatile *)(X4B(pnat_base, PNAT_VTABLE) + 8 * pnat_vf_slots[i]) != (void *)routers[i]) {
            return 0;
        }
    }
    for (unsigned i = 0; i < PNAT_PATCH_COUNT; i++) {
        if (pnat_patch_used(i) && (!pnat_patches[i].installed || memcmp(X4B(pnat_base, pnat_patches[i].rva),
                                                                        &pnat_patches[i].patched, 16))) {
            return 0;
        }
    }
    void **where = NULL;
    if (pnat_vector_find(pnat_input, (void *)pnat_space, &where) != 1 ||
        pnat_vector_find(pnat_input, X4B(pnat_base, PNAT_SPACE_RVA), NULL)) {
        return 0;
    }
    pnat_vector_entry = where;
    return 1;
}

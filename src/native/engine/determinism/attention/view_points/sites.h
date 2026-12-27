/* View points, part: the X4 code we patch, as x4/patch.h sites, and the X4 functions we depend on.
 *   - the 20 loads of the universe record in X4's attention functions: they read our page's pointer instead;
 *   - SetAttention's call of vtable slot 703: it calls view_attention through our page;
 *   - SetAttention's call of vtable slot 688: it calls view_active_answer through our page;
 *   - ConnectTo's SetAttention call for the re-parented object: it calls view_connect_attention through a
 * stub. Before anything is installed, every function holding a site must be the one studied (x4_require).
 * The sites are written and taken back here; install.h decides when. */

/* ---- The X4 functions this module needs ---- */

/* Every function that holds one of our sites. ConnectTo is required on its own: its site is installed in
 * 'players' mode only. */
static const x4_function *const view_points_needs[] = {
        &x4_fn_positional_compute_attention,
        &x4_fn_object_compute_attention,
        &x4_fn_ship_compute_attention,
        &x4_fn_controllable_compute_attention,
        &x4_fn_room_compute_attention,
        &x4_fn_zone_compute_attention,
        &x4_fn_sector_compute_attention,
        &x4_fn_cluster_compute_attention,
        &x4_fn_component_has_camera_anchor,
        &x4_fn_walkable_module_compute_attention,
        &x4_fn_cutscene_anchor_compute_attention,
        &x4_fn_component_set_attention,
};
static const x4_function *const view_points_connect_needs[] = {&x4_fn_component_connect_to};
#define VIEW_NEEDS (sizeof(view_points_needs) / sizeof(*view_points_needs))

/* ---- Our page near X4's image ---- */

/* The rewritten instructions reach it by 32-bit displacements (layout: VIEW_PAGE_* in types.h). */

static unsigned char *view_stub_near(void);

/* The page's universe slot, which the rewritten loads read. */
static inline volatile x4_universe *view_universe_slot(void) {
    return (volatile x4_universe *)(view_page + VIEW_PAGE_UNIVERSE);
}

/* ---- The sites ---- */

static x4_patch_site view_loads[VIEW_SITES];
static x4_patch_site view_slot_call;
static x4_patch_site view_active_call;
static x4_patch_site view_connect_call;

/* The sites aimed from their facts at our current page and stub (asked again whenever they are used, since
 * tests and the arm take the page anew). Their installed state is kept. */
static void view_sites_aim(void) {
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        x4_patch_aim_load(&view_loads[i], &x4_attention_universe_load_sites[i], "view_points",
                          view_page ? view_page + VIEW_PAGE_UNIVERSE : NULL);
    }
    x4_patch_aim_call_through(&view_slot_call, &x4_site_component_set_attention_slot_call, "view_points",
                              view_page ? view_page + VIEW_PAGE_CALL : NULL);
    x4_patch_aim_call_through(&view_active_call, &x4_site_component_set_attention_active_call, "view_points",
                              view_page ? view_page + VIEW_PAGE_ACTIVE : NULL);
    x4_patch_aim_call(&view_connect_call, &x4_site_component_connect_to_set_attention_call, "view_points",
                      view_points_sites.stub_page);
}
/* Each site's state: 0 X4's bytes, 1 ours, -1 anything else. */
static int view_site_state(unsigned i) {
    view_sites_aim();
    return x4_patch_state(&view_loads[i]);
}
static int view_call_state(void) {
    view_sites_aim();
    return x4_patch_state(&view_slot_call);
}
static int view_active_call_state(void) {
    view_sites_aim();
    return x4_patch_state(&view_active_call);
}
static int view_connect_state(void) {
    view_sites_aim();
    return x4_patch_state(&view_connect_call);
}

/* ---- Writing and taking back the sites ---- */

/* Write every site; 0 at the first that does not hold X4's bytes. ConnectTo's in 'players' mode only. */
static int view_install_patches(void) {
    view_sites_aim();
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        if (!x4_patch_install(&view_loads[i])) {
            return 0;
        }
    }
    if (!x4_patch_install(&view_slot_call) || !x4_patch_install(&view_active_call)) {
        return 0;
    }
    if (view_mode == VIEW_PLAYERS && view_points_sites.connect_on) {
        if (!view_points_sites.stub_page) {
            view_points_sites.stub_page = view_stub_near();
        }
        if (!view_points_sites.stub_page) {
            return 0;
        }
        view_sites_aim();
        if (!x4_patch_install(&view_connect_call)) {
            return 0;
        }
    }
    return 1;
}
/* Put back every site still holding our bytes; 1 when none is left patched. */
static int view_remove_patches(void) {
    int all = 1;
    view_sites_aim();
    if (view_connect_call.installed && !x4_patch_restore(&view_connect_call)) {
        all = 0;
    }
    if (view_active_call.installed && !x4_patch_restore(&view_active_call)) {
        all = 0;
    }
    if (view_slot_call.installed && !x4_patch_restore(&view_slot_call)) {
        all = 0;
    }
    for (unsigned i = 0; i < VIEW_SITES; i++) {
        if (view_loads[i].installed && !x4_patch_restore(&view_loads[i])) {
            all = 0;
        }
    }
    return all;
}

/* ---- Pins ---- */

/* The needed functions hold the bytes studied (our installed sites read as X4's); ConnectTo too while the
 * re-parent rule is on. */
static int view_pins(void) {
    view_sites_aim();
    if (!x4_require(view_points_needs, VIEW_NEEDS, view_points_sites.pin_copy,
                    sizeof(view_points_sites.pin_copy))) {
        return 0;
    }
    return !view_points_sites.connect_on ||
           x4_require(view_points_connect_needs, 1, view_points_sites.pin_copy,
                      sizeof(view_points_sites.pin_copy));
}
/* For players/slots/pilot_room_attention.h, not converted yet: X4's bytes, installed sites read as X4's. */
static int view_as_original(const unsigned char *base, unsigned rva, unsigned size, unsigned char *copy) {
    return x4_patch_read_original(base, rva, size, copy);
}

/* ---- Finding our page ---- */

/* The nearest free 64 KiB around SetAttention from which every site reaches the page. */
static unsigned char *view_page_near(void) {
    view_sites_aim();
    uintptr_t at = (uintptr_t)(X4P(X4_RVA_COMPONENT_SET_ATTENTION)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, VIEW_PAGE_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int fits = x4_patch_reaches(&view_slot_call, p + VIEW_PAGE_CALL) &&
                       x4_patch_reaches(&view_active_call, p + VIEW_PAGE_ACTIVE);
            for (unsigned i = 0; fits && i < VIEW_SITES; i++) {
                fits = x4_patch_reaches(&view_loads[i], p + VIEW_PAGE_UNIVERSE);
            }
            if (fits) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}

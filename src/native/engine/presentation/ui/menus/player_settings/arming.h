/* Player settings, part: the pins, arming, the pass every tick and the stop. */

/* ---- Pins, arming, the pass, the stop ---- */

/* 1 when every pinned function and the player's owner slot are as pinned; checked once. */
static int pss_pins(void) {
    if (!pss_pins_checked) {
        int ok = 1;
        for (unsigned i = 0; ok && i < pss_pin_count; i++) {
            if (!(ok = hash_ok(X4P(pss_pin_tab[i].rva), pss_pin_tab[i].size, pss_pin_tab[i].sha))) {
                pin_failed_rva = pss_pin_tab[i].rva;
            }
        }
        /* The canonical player's vtable slot 706 is the pinned owner function. */
        if (ok && pss_pin_count) {
            unsigned char *slot = NULL;
            memcpy(&slot, X4P(PSS_PLAYER_VTABLE) + 8u * PSS_OWNER_SLOT, 8);
            if (!(ok = slot == X4P(PSS_OWNER_FN))) {
                pin_failed_rva = PSS_PLAYER_VTABLE;
            }
        }
        pss_pins_checked = ok ? 1 : -1;
    }
    return pss_pins_checked == 1;
}
/* The reason arming refused. */
static int pss_refuse(const char *why) {
    pss_arm_why = why;
    return 0;
}
/* X4's functions this module calls. */
static void pss_use_image(void) {
    pss_fn.macro_props = (unsigned char *(*)(void *))(void *)(X4P(PSS_MACRO_PROPS));
    pss_fn.has_licence = (unsigned char (*)(void *, uint32_t, void *))(void *)(X4P(PSS_HAS_LICENCE));
    pss_fn.push_back = (void (*)(void *, void *const *))(void *)(X4P(PSS_PUSH_BACK));
    pss_fn.theme_paint_mod = (void *(*)(void *, void *))(void *)(X4P(PSS_THEME_MOD_FN));
    pss_fn.has_tag = (unsigned char (*)(void *, void *))(void *)(X4P(PSS_HAS_TAG_FN));
    pss_fn.paint_theme_mod =
            (unsigned char (*)(const char *, const char *, void *))(void *)(X4P(PSS_PAINT_THEME_MOD_FN));
    pss_fn.avail_themes_orig = NULL;
}
/* After gate.ui_faction, before the first tick, on the UI thread: 1, or 0 and why. The hooks go in at the
 * replay's first pass. */
static int pss_arm_using(void) {
    if (pss_armed) {
        return 1;
    }
    if (!uifac_armed) {
        return pss_refuse("needs_ui_faction");
    }
    if (!pss_fn.macro_props || !pss_fn.has_licence || !pss_fn.push_back || !pss_fn.theme_paint_mod ||
        !pss_fn.has_tag || !pss_fn.paint_theme_mod) {
        return pss_refuse("functions");
    }
    for (unsigned h = 0; h < PSS_HOOKS; h++) {
        if (pss_state_of(h) != 0) {
            return pss_refuse("entry_changed");
        }
    }
    memset(pss_slots, 0, sizeof(pss_slots));
    pss_own_id[0] = 0;
    pss_swap_slot = 0;
    pss_swap_depth = 0;
    pss_swap_player = NULL;
    pss_cover_on = 0;
    pss_present_on = 0;
    pss_done = 0;
    pss_installed = 0;
    pss_restored = 1;
    memset((void *)pss_swaps, 0, sizeof(pss_swaps));
    memset((void *)pss_reads_slot, 0, sizeof(pss_reads_slot));
    memset((void *)pss_reads_player, 0, sizeof(pss_reads_player));
    memset((void *)pss_reads_stock, 0, sizeof(pss_reads_stock));
    pss_refused = pss_rewrites = pss_exchanged = pss_fills = pss_fill_wares = pss_swap_refused = 0;
    pss_stage = "armed";
    pss_why = "-";
    pss_arm_why = "-";
    pss_refused_region = "-";
    pss_armed = 1;
    pres_settings_hook = pss_present_hook;
    pss_refresh();
    return 1;
}
/* gate.player_settings(): the pins checked and X4's functions set, then the arming above. */
static int pss_arm(void) {
    if (pss_armed) {
        return pss_arm_using();
    }
    if (stats.issued) {
        return pss_refuse("after_first_tick");
    }
    if (GetCurrentThreadId() != ui_thread) {
        return pss_refuse("thread");
    }
    static char pin_why[40];
    if (!pss_pins()) {
        snprintf(pin_why, sizeof(pin_why), "pins_player_settings:%x", pin_failed_rva);
        return pss_refuse(pin_why);
    }
    pss_use_image();
    return pss_arm_using();
}
/* The first failure's reason stays; the stage says failed. */
static int pss_fail(const char *why) {
    pss_stage = "failed";
    if (!strcmp(pss_why, "-")) {
        pss_why = why;
    }
    return 0;
}
/* The faction family's pass, every tick on the frame thread between frames: 0 stops, with uifac_why =
 * pss_why. */
static int pss_pass(uint64_t tick) {
    if (!pss_armed) {
        return 1;
    }
    if (pss_swap_depth) {
        pss_swap_unwind();
        return pss_fail("player_settings_scope_open");
    }
    if (tick > pilot_stop) {
        if (pss_installed) {
            pss_uninstall();
            if (!pss_restored) {
                return pss_fail("player_settings_restore");
            }
            pss_stage = "stopped";
        }
        pres_settings_hook = NULL;
        return 1;
    }
    if (!pss_installed) {
        if (!pss_install()) {
            return pss_fail("player_settings_install");
        }
        pss_stage = "live";
    } else if (!pss_intact()) {
        return pss_fail("player_settings_hook_lost");
    }
    pss_refresh();
    return 1;
}
/* The replay's restore: the scopes closed, the entries X4's again. */
static void pss_restore(void) {
    if (!pss_armed) {
        return;
    }
    pres_settings_hook = NULL;
    if (GetCurrentThreadId() == ui_thread) {
        pss_swap_unwind();
    }
    if (pss_installed) {
        pss_uninstall();
    }
    if (pss_installed) {
        pss_stage = "restore_refused";
    } else if (strcmp(pss_stage, "failed")) {
        pss_stage = "stopped";
    }
}

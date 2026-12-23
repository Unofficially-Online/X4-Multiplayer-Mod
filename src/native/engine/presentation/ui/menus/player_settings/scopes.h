/* Player settings, part: the swap on the UI thread (the canonical player's fields hold slot
 * k's values) and its scopes: an apply, client k's view, client k's presentation. */

/* ---- The swap, UI thread: the canonical player's fields hold slot k's values ---- */

/* Slot k (2..N) has a table in use. */
static int pss_slot_ready(unsigned slot) {
    return slot >= 2 && slot <= PILOT_SLOTS && pss_slots[slot].used && pss_slots[slot].filled;
}
/* 1 when slot k owns a paint theme table (pss armed & ready; *out may be NULL = None), 0 otherwise. */
static int pss_slot_paint_theme(unsigned slot, void **out) {
    if (!pss_armed || !pss_slot_ready(slot)) {
        return 0;
    }
    *out = pss_load_ptr(pss_live(slot, PSS_AT_PAINT));
    return 1;
}
/* 1 entered, 0 refused and counted: another slot's scope is open, an apply inside anything, or nothing to
 * hold. */
static int pss_swap_enter(unsigned slot, unsigned kind, int cover) {
    unsigned char *p = pss_swap_depth ? pss_swap_player : pss_player();
    if (!pss_armed || !p || !pss_slot_ready(slot) || pss_swap_depth >= PSS_DEPTH ||
        GetCurrentThreadId() != ui_thread ||
        (pss_swap_depth &&
         (pss_swap_slot != slot || kind == PSS_K_APPLY || pss_swap_kind[0] == PSS_K_APPLY))) {
        InterlockedIncrement64(&pss_swap_refused);
        return 0;
    }
    if (!pss_swap_depth) {
        for (unsigned r = 0; r < PSS_REGIONS; r++) {
            memcpy(pss_saved + pss_regions[r].at, p + pss_regions[r].offset, pss_regions[r].size);
            memcpy(p + pss_regions[r].offset, pss_slots[slot].values + pss_regions[r].at,
                   pss_regions[r].size);
        }
        pss_swap_player = p;
        pss_swap_slot = slot;
    }
    unsigned char covered = 0;
    if (cover && !pss_cover_on) {
        pss_saved_cover = pss_load_ptr(p + PSS_COVER);
        pss_cover_faction = pss_slots[slot].faction;
        memcpy(p + PSS_COVER, &pss_cover_faction, 8);
        pss_cover_on = 1;
        covered = 1;
    }
    pss_swap_kind[pss_swap_depth] = (unsigned char)kind;
    pss_swap_covered[pss_swap_depth] = covered;
    ++pss_swap_depth;
    InterlockedIncrement64(&pss_swaps[kind]);
    return 1;
}
/* 1 left as entered; 0 the innermost scope was another kind, or the cover changed inside; everything is put
 * back. A committed apply's values go into the slot's table; a UI scope's changes are refused, counted and
 * discarded. */
static int pss_swap_close(unsigned kind, int commit) {
    if (!pss_swap_depth) {
        return 0;
    }
    unsigned char *p = pss_swap_player;
    int ok = pss_swap_kind[pss_swap_depth - 1] == kind;
    --pss_swap_depth;
    if (pss_swap_covered[pss_swap_depth]) {
        if (pss_load_ptr(p + PSS_COVER) != pss_cover_faction) {
            ok = 0;
        }
        memcpy(p + PSS_COVER, &pss_saved_cover, 8);
        pss_cover_on = 0;
        pss_saved_cover = pss_cover_faction = NULL;
    }
    if (!pss_swap_depth) {
        pss_slot_t *s = &pss_slots[pss_swap_slot];
        for (unsigned r = 0; r < PSS_REGIONS; r++) {
            unsigned char *field = p + pss_regions[r].offset, *mine = s->values + pss_regions[r].at;
            /* The ware vector always: X4 may have moved its heap block, and the table owns it now. */
            if (kind == PSS_K_APPLY && ((ok && commit) || r == PSS_R_WARES)) {
                memcpy(mine, field, pss_regions[r].size);
            } else if (kind == PSS_K_APPLY) {
            } /* a fault or a changed cover: the session stops, the table stays */
            else if (memcmp(mine, field, pss_regions[r].size)) {
                InterlockedIncrement64(&pss_refused);
                pss_refused_region = pss_regions[r].name;
            }
            memcpy(field, pss_saved + pss_regions[r].at, pss_regions[r].size);
        }
        pss_swap_slot = 0;
        pss_swap_player = NULL;
    }
    return ok;
}
/* Everything back at once (a pass that finds a scope open, a stop). */
static void pss_swap_unwind(void) {
    while (pss_swap_depth) {
        pss_swap_close(pss_swap_kind[pss_swap_depth - 1], 0);
    }
    pss_present_on = 0;
}
/* The presentation scope's part (players/slots/pilot_present.h pres_enter / pres_leave). */
static void pss_present_hook(int enter) {
    if (enter) {
        if (!pss_present_on && pss_slot_ready(pres_slot)) {
            pss_present_on = pss_swap_enter(pres_slot, PSS_K_PRESENT, 0);
        }
    } else if (pss_present_on) {
        pss_present_on = 0;
        if (!pss_swap_close(PSS_K_PRESENT, 0)) {
            pss_why = "player_settings_present";
            uirep_async_fail("player_settings_present");
        }
    }
}
/* The faction family's apply and view (players/factions/ui_faction.h). */
static int pss_apply_enter(unsigned slot) {
    return pss_swap_enter(slot, PSS_K_APPLY, 1);
}
static int pss_apply_leave(int commit) {
    return pss_swap_close(PSS_K_APPLY, commit);
}
static int pss_view_enter(unsigned slot) {
    return pss_armed && pss_slot_ready(slot) ? pss_swap_enter(slot, PSS_K_VIEW, 1) : 0;
}
static int pss_view_leave(void) {
    return pss_swap_close(PSS_K_VIEW, 0);
}

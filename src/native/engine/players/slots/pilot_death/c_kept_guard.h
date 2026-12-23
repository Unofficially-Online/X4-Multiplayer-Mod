/* Pilot death, part: the game over guard, and the install and restore of every site of the module. */

/* ---- The guard ---- */

#ifndef X4MP_RUST_PILOT_DEATH /* only this module's C calls them before their owner */
static void pkup_install(void);
static void pkup_restore(void);
static int pkup_status(char *out, size_t capacity); /* players/slots/pilot_collect.h */
#endif
#ifndef X4MP_RUST_PILOT_DEATH /* this part's C; Rust: src/native/rust/engine (guard_install) */
/* X4's game over call in U::Player::vfunc9, re-pointed here: its player died another way (stop 163). */
static void pdeath_game_over(void) {
    InterlockedIncrement64(&pdeath_game_overs);
    pdeath_stage = "failed";
    if (!strcmp(pdeath_why, "-")) {
        pdeath_why = "player_killed";
    }
    pdeath_failed = 1;
    pnat_async_fail("player_killed");
}
/* The pass's first call: the guard, then every site of the module where this image has it. */
static int pdeath_guard_install(void) {
    if (pdeath_guard_installed) {
        return 1;
    }
    if (!pslot_page && !(pslot_page = pslot_alloc_page())) {
        return 0;
    }
    if (!pres_site_install(PDEATH_GAME_OVER_CALL, PDEATH_GAME_OVER, PDEATH_STUB, (void *)pdeath_game_over,
                           pdeath_guard_patched)) {
        return 0;
    }
    pvehk_poll_pins(); /* before the entry's call site inside 0x731560 is re-pointed */
    pvehk_events_pins(); /* MD's object and room events for a slot's player */
    event_order_scope_enter = pvehk_deliver_enter;
    event_order_scope_leave = pvehk_deliver_leave; /* ...and its due events in its scope */
    event_order_scope_forward = pvehk_deliver_forward;
    event_order_scope_after = pvehk_deliver_after;
    pvehk_enter_install(); /* X4's entry of a suited player (suit_entry.h) */
    pvehk_fade_install(); /* the fade of an exit or an entry: on the client whose player it is */
    pvehk_menu_install(); /* the menu of a seat change: on the client whose player it is */
    pvehk_zone_install(); /* a flying slot's reference frame: its own environment zone */
    pvehk_did_install(); /* what a slot's ship did: told to that slot's player */
    pkup_install(); /* what a slot's ship picks up (deployables): X4's handler in that slot's scope */
    pvehk_scan_install(); /* a slot's player's scan and unlock progress: inside its scope */
    pvehk_scan_posts_install(); /* ...and its posts also to the scripts nobody owns */
    pvehk_computer_install(); /* a slot's ship computer's signals (after the UI replay's pins) */
    pdeath_guard_installed = 1;
    return 1;
}
/* At the stop: every site back, in the reverse order of the install. */
static void pdeath_restore(void) {
    event_order_scope_enter = NULL;
    event_order_scope_leave = NULL;
    event_order_scope_forward = NULL;
    event_order_scope_after = NULL;
    pvehk_due_restore();
    pvehk_place_restore();
    pvehk_now_restore();
    pvehk_objcond_restore();
    pvehk_computer_restore();
    pvehk_scan_posts_restore();
    pvehk_scan_restore();
    pvehk_did_restore();
    pkup_restore();
    pvehk_zone_restore();
    pvehk_menu_restore();
    pvehk_fade_restore();
    pvehk_enter_restore();
    if (pdeath_guard_installed &&
        pres_site_uninstall(PDEATH_GAME_OVER_CALL, PDEATH_GAME_OVER, pdeath_guard_patched)) {
        pdeath_guard_installed = 0;
    }
}
#endif

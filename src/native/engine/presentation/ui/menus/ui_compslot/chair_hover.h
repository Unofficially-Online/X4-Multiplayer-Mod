/* Only a one-frame hint. No input is captured until a click. */
static unsigned uics_hint_slot;
static uint64_t uics_hint_tick;
static void uics_seat_hover(unsigned char *player) {
    uics_hint_slot = 0;
    if (!uics_armed || !uics_seat_pick_on || !pfslot_own_walking() || !pnat_is_live() || !player) {
        return;
    }
    const unsigned k = pstk_capture_slot;
    if (uics_chair_probe(k, player, NULL, 0) < 0) {
        return;
    }
    uics_hint_tick = stats.issued;
    uics_hint_slot = k;
}
static int uics_seat_hint_take(void) {
    const unsigned slot = uics_hint_slot;
    uics_hint_slot = 0;
    return slot && slot == pstk_capture_slot && uics_armed && pfslot_own_walking() && pnat_is_live() &&
           (uint64_t)stats.issued - uics_hint_tick <= 1;
}

/* After the game's click, keep a single validated fallback if no native seat event was recorded. */
static void uics_seat_pick(unsigned char *player) {
    const unsigned k = pstk_capture_slot;
    if (!uics_armed || !pfslot_own_walking() || !pfslot_ship_at(k, 1)) {
        return;
    }
    InterlockedIncrement64(&uics_seat_whys);
    const int picked = uics_chair_probe(k, player, uics_seat_why_text, sizeof(uics_seat_why_text));
    if (picked < 0 || !uics_seat_pick_on || !uirep_capture_now()) {
        return;
    }
    if (uics_seat_record_at(picked, 1, pfslot_carrier(k) != NULL)) { /* the probe picks in the ship around it only */
        InterlockedIncrement64(&uics_seat_picks);
        InterlockedIncrement64(&uics_seat_clicks);
    }
}

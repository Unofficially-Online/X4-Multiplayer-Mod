/* players/slots/pilot_transit, kept C part: the pins and X4's functions. */

/* ---- Pins ---- */

static int ptran_pins(void) {
    for (unsigned i = 0; i < PTRAN_PIN_COUNT; i++) {
        if (!hash_ok(X4P(ptran_pin_table[i].rva), ptran_pin_table[i].size, ptran_pin_table[i].sha)) {
            pin_failed_rva = ptran_pin_table[i].rva;
            return 0;
        }
    }
    ptran_fn.player_ship = (ptran_out_fn)(void *)(X4P(PTRAN_PLAYER_SHIP));
    ptran_fn.controlled = (ptran_out_fn)(void *)(X4P(PTRAN_CONTROLLED));
    ptran_fn.cockpit = (ptran_out_fn)(void *)(X4P(PTRAN_COCKPIT));
    ptran_fn.external = (ptran_external_fn)(void *)(X4P(PTRAN_EXTERNAL));
    ptran_fn.fx = (ptran_fx_fn)(void *)(X4P(PTRAN_GATE_FX));
    ptran_fn.universe_at = X4P(PTRAN_UNIVERSE);
    ptran_field_pins_read(); /* not as read: the field's part stays out, the gate's goes on */
    return 1;
}

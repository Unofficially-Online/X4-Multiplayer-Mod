/* Pilot present, part: whether the HUD's anchor already follows the scope (C in both builds: its callers pass
 * a slot record, which the Rust shell cannot spell yet; CORE-REQUESTS.md). */

/* In the camera's own scene, wherever that hangs (X4's 0x8e8450 takes it before any room, and the outside
 * view or a cutscene hangs it on a ship, not on the player), under the player itself when the ship has no
 * room, or in the room: the anchor follows the scope without a connection. */
static int pres_anchor_placed(unsigned char *universe, const pslot_slot *s) {
    unsigned char *scene = NULL;
    (void)read_local(universe + PRES_CAMERA_SCENE, &scene, 8);
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *at = NULL;
        if (!read_local(universe + PRES_UI_ANCHOR + 8 * i, &at, 8) || !at) {
            continue;
        }
        for (unsigned step = 0; at && step < 4; step++) {
            if (!read_local(at + PRES_PARENT, &at, 8)) {
                break;
            }
            if (at == pslot_at(s) || (at && (at == pslot_p1 || (!step && at == scene)))) {
                return 1;
            }
        }
    }
    return 0;
}

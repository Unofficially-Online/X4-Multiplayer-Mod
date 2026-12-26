/* Player one's object. Before the players are set up (the first steps after a load, a resync or a join)
 * pslot_p1 is empty; X4's own player is player one on every PC then, because every PC loads the same save.
 * Without it a player one who was saved on foot far from their ship had no view point: X4 stopped moving
 * the place they stood in, and the session's start got no answer (docs/native/history/view_points.md). */
static unsigned char *view_first_player(void) {
    return pslot_p1 ? pslot_p1 : x4_component_pointer(x4_universe_player(x4_universe_get()));
}
/* Read the simulation parent even when presentation has lent player one a guest's room.
 * The two samples cover a scope that starts or ends during the guarded read. */
static x4_component view_slot_parent(unsigned slot) {
    if (!slot || slot > PILOT_SLOTS) {
        return x4_component_none();
    }
    unsigned char *player = slot == 1 ? view_first_player() : pslots[slot].player;
    if (!player || (slot != 1 && !pslots[slot].seated)) {
        return x4_component_none();
    }
    const LONG before = slot == 1 && InterlockedCompareExchange(&pres_parent_swapped, 0, 0);
    x4_component parent = x4_component_none();
    if (!x4_component_read_parent(x4_component_from_pointer(player), &parent)) {
        return x4_component_none();
    }
    if (slot == 1 && (before || InterlockedCompareExchange(&pres_parent_swapped, 0, 0))) {
        return x4_component_from_pointer(pres_parent_saved);
    }
    return parent;
}
/* On foot with no ship to stand for them. Slot 1 is X4's own player, who walks on when the ship they left is lost:
 * no ship is found for them from its first dying step on, and `dead` is only for who went with it. */
__attribute__((unused)) static int view_walks_shipless(unsigned slot) {
    if (slot == 1) {
        return pilot_slots[0].reversed && !pilot_slots[0].resolved && !pilot_slots[0].dead;
    }
    return slot && slot <= PILOT_SLOTS && pslots[slot].seated && pslots[slot].walking && !pslots[slot].ship;
}

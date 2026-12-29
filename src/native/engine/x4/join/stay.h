/* Ships that wake at a late join stay where the session has them. X4 looks for a free place around a ship
 * that wakes and puts it there (Ship::vfunc701), but never while a save loads. The admission wakes the other
 * players' sectors behind the load, so each ship beside something stood elsewhere (srv-far-6: three, by 725
 * to 3,046 m) and the third player was out in his first step. Every ship has X4's own switch for it (a script
 * sets it, the save keeps it, nothing else reads it): off while the levels rise, then as it was; the rise has
 * no early end in between. A ship in a dock is in the list like any other. A common load and the safe join
 * need nothing: there every PC wakes the sectors alike. Note JOIN_STAY: ships= had it on, back= as many
 * wanted. Included by session/join/join_world_parts.h only. History: join_world.md */
#ifndef X4MP_RUST_JOIN_WORLD
static struct {
    uint64_t *ship; /* the runtime IDs of those that had it on */
    uint32_t ships, back;
    ULONGLONG ms;
} join_stay;

/* A ship's switch, NULL: the thing is no ship, or gone. A player's space suit is one here: its handler calls
 * the ship's first. */
static unsigned char *join_stay_switch(uint64_t runtime) {
    unsigned char *const object = join_object(runtime);
    uintptr_t vtable = 0;
    unsigned char is = 0;
    if (!object || !join_read(object, &vtable, 8) ||
        (!join_is_ship_vt(pslot_canonical_vtable(vtable)) &&
         vtable != (uintptr_t)X4P(X4_RVA_SPACE_SUIT_SPACESUIT_VTABLE)) ||
        !join_read(object + X4_OFF_SHIP_FREE_PLACE_ALLOWED, &is, 1)) {
        return NULL;
    }
    return object + X4_OFF_SHIP_FREE_PLACE_ALLOWED;
}
/* Before the levels rise. No memory: X4 does as it does (ships=0 in the row). */
static void join_stay_begin(const join_tables *mine) {
    const ULONGLONG from = GetTickCount64();
    memset(&join_stay, 0, sizeof(join_stay));
    join_stay.ship = mine->nids ? calloc(mine->nids, sizeof(*join_stay.ship)) : NULL;
    for (uint32_t i = 0; join_stay.ship && i < mine->nids; i++) {
        unsigned char *const allowed = join_stay_switch(mine->ids[i].runtime);
        if (allowed && *allowed == 1) {
            *allowed = 0;
            join_stay.ship[join_stay.ships++] = mine->ids[i].runtime;
        }
    }
    join_stay.ms = GetTickCount64() - from;
}
/* Behind it, whatever the levels came to. */
static void join_stay_end(uint64_t tick) {
    const ULONGLONG from = GetTickCount64();
    char row[160];
    for (uint32_t i = 0; i < join_stay.ships; i++) {
        unsigned char *const allowed = join_stay_switch(join_stay.ship[i]);
        if (allowed) {
            *allowed = 1;
            ++join_stay.back;
        }
    }
    free(join_stay.ship);
    join_stay.ship = NULL;
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE JOIN_STAY tick=%llu ships=%u back=%u ms=%llu\r\n",
                           (unsigned long long)tick, join_stay.ships, join_stay.back,
                           (unsigned long long)(join_stay.ms + GetTickCount64() - from));
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
#endif

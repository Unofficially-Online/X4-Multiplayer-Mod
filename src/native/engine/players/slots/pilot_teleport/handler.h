/* Pilot teleport, part: U::Player's slot 76 as ours: who an event is for and what is done, and the entry's
 * install. */

/* ---- The handler (U::Player's slot 76) ---- */

#ifdef X4_RUST_BRIDGE
/* perf/sector_owner/afoot.rs: every PC in the same step has taken this player into `room`, by a click or for a script. Where
 * they were told to be before that is over. */
extern void x4sown_player_is_sent(uintptr_t player, uintptr_t room);
#else
static void x4sown_player_is_sent(uintptr_t player, uintptr_t room) {
    (void)player;
    (void)room;
}
#endif
/* U::Player's slot 76: every TeleportEvent X4 dispatches to an entity. */
static void ptele_handler(void *self, void *target, double time, void *room, void *place,
                          unsigned char control, unsigned char posted, unsigned char bare) {
    unsigned k = 0;
    for (unsigned i = 2; self && i <= PILOT_SLOTS; i++) {
        if (pslots[i].player == (unsigned char *)self) {
            k = i;
            break;
        }
    }
    /* X4's own player, every other entity, a target that is not the listener (X4 returns) */
    if (!k || self != target) {
        if (self && self == (void *)pslot_p1 && self == target) {
            unsigned char *from = NULL;
            (void)read_local((unsigned char *)self + 0x70, &from, 8);
            ptele_row(1, room, from, place, control, posted, bare, "x4");
        }
        InterlockedIncrement64(&ptele_passed);
        ptele_x4(self, target, time, room, place, control, posted, bare);
        if (self && self == (void *)pslot_p1 && self == target) {
            x4sown_player_is_sent((uintptr_t)self, (uintptr_t)room);
        }
        return;
    }
    unsigned char *old = NULL;
    (void)read_local(pslots[k].player + 0x70, &old, 8);
    if (!ptele_room_takes(room)) { /* X4's failure event only, in the slot's scope where one can open */
        const int entered = pstk_scope_slot ? 0 : pslot_enter(k);
        InterlockedIncrement64(&ptele_refused);
        ptele_row(k, room, old, place, control, posted, bare, "refused");
        ptele_x4(self, target, time, room, place, control, posted, bare);
        if (entered && !pslot_leave(k)) {
            (void)ptele_fail(pslot_leave_named("teleport_leave"));
        }
        return;
    }
    const int suited = pdeath_armed && pdeath_slots[k - 1].out == 2 && ptele_board_on();
    const char *held = suited ? ptele_board_note(k, room, place, control, posted, bare)
                              : ptele_apply(k, time, room, place, control, posted, bare);
    if (!held) {
        x4sown_player_is_sent((uintptr_t)self, (uintptr_t)room); /* a suit boards later: then it is not on foot yet */
        ptele_row(k, room, old, place, control, posted, bare,
                  suited             ? "board"
                  : ptele_room_entry ? "applied entry"
                                     : "applied");
        return;
    }
    char what[40];
    snprintf(what, sizeof(what), "held:%s", held);
    InterlockedIncrement64(&ptele_held);
    InterlockedIncrement64(&ptele_slots[k].held);
    ptele_row(k, room, old, place, control, posted, bare, what);
}

/* ---- Its install ---- */

static int ptele_install(int on) {
#ifdef PTELE_STORY
    if (!ptele_story_install(on)) {
        return 0;
    }
#endif
    if (on && !ptele_installed) {
        if (!script_rng_slot_swap(PTELE_ENTRY, X4P(PTELE_HANDLER), (void *)ptele_handler)) {
            return 0;
        }
        ptele_installed = 1;
    } else if (!on && ptele_installed) {
        if (!script_rng_slot_swap(PTELE_ENTRY, (void *)ptele_handler, X4P(PTELE_HANDLER))) {
            return 0;
        }
        ptele_installed = 0;
    }
    return 1;
}

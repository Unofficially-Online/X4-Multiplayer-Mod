/* Pilot foot slots, part: the pass and the receipt. */

/* ---- The pass (pnat_pass, stock mode, before the slots' part) ---- */

static int pfslot_hook_install(void) {
    if (pfslot_hook_installed) {
        return 1;
    }
    if (!pres_site_install(PFSLOT_CALL_SITE, PFSLOT_FPC_UPDATE, PFSLOT_STUB, (void *)pfslot_update,
                           pfslot_site_patched)) {
        return 0;
    }
    pfslot_hook_installed = 1;
    if (!pfslot_owner_install()) {
        return 0;
    }
    return 1;
}
static int pfslot_hook_uninstall(void) {
    if (!pfslot_owner_uninstall()) {
        return 0;
    }
    if (!pfslot_hook_installed) {
        return 1;
    }
    if (!pres_site_uninstall(PFSLOT_CALL_SITE, PFSLOT_FPC_UPDATE, pfslot_site_patched)) {
        return 0;
    }
    pfslot_hook_installed = 0;
    return 1;
}
/* A walking slot stays 'seated' for the slot module, without a controller: its FPC is still its movement
 * controller, its parent still its room (its seat's, or the one it walked into: pilot_foot_body.h). */
static int pfslot_check(unsigned k) {
    pslot_slot *s = &pslots[k];
    pfslot_slot *f = &pfslots[k];
    unsigned char *parent = NULL;
    int refs = 0;
    if (!s->seated || !s->walking) {
        return pfslot_fail("slot_unseated");
    }
    if (pfslot_fpc_of(s->player) != f->fpc) {
        return pfslot_fail("slot_fpc_lost");
    }
    if (!read_local(s->player + 0x70, &parent, 8) || parent != pslot_at(s)) {
        return pfslot_fail("slot_moved");
    }
    if (!read_local(s->player + 0x40, &refs, 4) || refs < 1) {
        return pfslot_fail("slot_player_lost");
    }
    return 1;
}
static int pfslot_prepare_hook(uint64_t tick, uint64_t take) {
    if (!pfslot_hook_installed) {
        if (!pfslot_hook_install()) {
            return pfslot_fail("slot_hook_install");
        }
        pfslot_update_tick = tick ? tick - 1 : 0;
        pfslot_stage = tick < take ? "early" : "live";
    } else if (memcmp(X4B(pnat_base, PFSLOT_CALL_SITE), pfslot_site_patched, 5)) {
        return pfslot_fail("slot_hook_lost");
    }
    return 1;
}
static int pfslot_pass(uint64_t tick) {
    uint64_t take = pilot_start - PILOT_SUPPRESS_LEAD;
    if (!pfslot_armed) {
        return 1;
    }
    if (pfslot_failed) {
        return 0;
    }
    if (tick == pilot_stop + 1) { /* before the seats' release: no walking update after this */
        if (!pfslot_hook_uninstall()) {
            return pfslot_fail("slot_hook_restore");
        }
        for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
            pfslots[k].walking = 0; /* the release takes their seats' pointers (pslot_release) */
        }
        pfslot_stage = "released";
        return 1;
    }
    if (tick > pilot_stop) {
        return 1;
    }
    if (!pfslot_prepare_hook(tick, take)) {
        return 0;
    }
    if (tick < take) {
        return 1;
    }
    if (!strcmp(pfslot_stage, "early")) {
        pfslot_stage = "live";
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pfslots[k].reseat && !pfslot_reseat(k)) {
            return 0; /* a sit-down in another ship */
        }
    }
    if (!pfslot_undocked()) {
        return 0; /* a docked slot whose ship is free again: its controls */
    }
    if (!pfslot_any_walking()) {
        return 1;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pfslots[k].walking && !pfslot_check(k)) {
            return 0;
        }
    }
    if (pfslot_update_tick + 1 != tick) { /* X4 skipped the call (no FPC on its own player): update here */
        InterlockedIncrement64(&pfslot_late);
        pfslot_update_walkers();
        if (pfslot_failed) {
            return 0;
        }
    }
    pfslot_stage = "walking";
    return 1;
}
/* ---- The receipt ---- */

/* After this tick's replay: slot k's bank and its FPC's pose (the same on every client). With sector sharing by the rule 'near'
 * the bank alone where one PC works out the slot's place: doors and people stand elsewhere on each PC, and so may the walker.
 * And of the bank what the input writes: X4's update, which writes the rest, runs on that PC alone (pfoot_bank_moved). */
static void pfslot_frame(void) {
    double now = 0;
    if (!pfslot_armed || !pnat_fn.time(&now)) {
        return;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pfslot_slot *f = &pfslots[k];
        f->frame_state = (unsigned char)f->walking;
        f->frame_hash = 0;
        f->frame_bank = f->frame_pose = 0;
        if (!f->walking) {
            continue;
        }
        uint64_t h = PFSLOT_DOMAIN + k;
        const int apart = x4sown_player_apart(k); /* players/on_foot/pilot_foot/receipt.h */
        for (unsigned i = 0; i < PFOOT_BANK_SIZE; i++) {
            if (pfslot_bank_byte(i) && !(apart && pfoot_bank_moved(i))) {
                h ^= f->bank[i];
                h *= 0x100000001b3ULL;
            }
        }
        f->frame_bank = h; /* the bank alone: which half parts when a receipt does */
        __attribute__((aligned(16))) float pose[16];
        memset(pose, 0, sizeof(pose));
        __try {
            pfslot_fn.pose(f->fpc, pose, now, 1);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            memset(pose, 0xff, sizeof(pose));
        }
        for (unsigned i = 0; i < 16; i++) {
            if ((i & 3) != 3) {
                uint32_t v;
                memcpy(&v, &pose[i], 4);
                for (unsigned b = 0; b < 4; b++) {
                    h ^= (unsigned char)(v >> (8 * b));
                    h *= 0x100000001b3ULL;
                }
            }
        }
        {
            uint64_t p = PFSLOT_DOMAIN ^ 0x706f7365ULL;
            for (unsigned i = 0; i < 16; i++) {
                if ((i & 3) != 3) {
                    uint32_t v;
                    memcpy(&v, &pose[i], 4);
                    for (unsigned b = 0; b < 4; b++) {
                        p ^= (unsigned char)(v >> (8 * b));
                        p *= 0x100000001b3ULL;
                    }
                }
            }
            f->frame_pose = p;
        }
        if (apart) {
            h = f->frame_bank;
        }
        f->frame_hash = h | 1u;
    }
}
static int pfslot_frame_text(char *out, size_t capacity) {
    int n = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!(pslot_mask >> (k - 1) & 1u)) {
            continue;
        }
        int more = snprintf(out + n, capacity - (size_t)n, "|W%u:%u:%016llx", k, pfslots[k].frame_state,
                            (unsigned long long)pfslots[k].frame_hash);
        if (more <= 0 || (size_t)(n + more) >= capacity) {
            return 0;
        }
        n += more;
    }
    return n;
}
/* An abnormal stop: the call site back (a CAS, any thread once the frame is out of it). */
static void pfslot_restore(void) {
    if (!pfslot_armed) {
        return;
    }
    if (!pfslot_hook_uninstall()) {
        pfslot_stage = "hook_left";
    }
}

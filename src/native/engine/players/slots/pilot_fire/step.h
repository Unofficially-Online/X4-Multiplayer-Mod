/* Pilot fire, part: the trigger a slot wants this tick, and the step at path_release. */

/* ---- The trigger a slot wants ---- */

static unsigned char pfire_wanted(const pilot_slot *s, unsigned slot, uint64_t tick) {
    if (pilot_slot_silent(slot, tick, pilot_delay)) {
        return 0; /* absent (hot join): no trigger before its first record */
    }
    if (pfire_mode == PFIRE_SCRIPT) {
        return (!pfire_script_mask || (pfire_script_mask >> (slot - 1) & 1u)) && tick >= pilot_start &&
               (tick - pilot_start + slot * 7) % 120 < 30;
    }
    if (pnat_mode == PNAT_MODE_STOCK && (pstk_slot_mask >> (slot - 1) & 1u)) {
        return pstk_fire_tick[slot - 1] == tick && pstk_fire_on[slot - 1];
    }
    return s->driving && (s->record.buttons & 1) && !(s->record.mode & PILOT_MODE_TRAVEL);
}

/* The triggers of this step (PFIRE_PRIMARY, _SECONDARY, _SCANNING): the primary one as pfire_wanted has it, and with both
 * triggers the record's secondary one and the scan mode, for a slot flown through the stock path. */
static unsigned char pfire_triggers(const pilot_slot *s, unsigned slot, uint64_t tick) {
    unsigned char triggers = pfire_wanted(s, slot, tick) ? PFIRE_PRIMARY : 0;
    if (!pfire_both() || pfire_mode != PFIRE_RECORD || pilot_slot_silent(slot, tick, pilot_delay)) {
        return triggers;
    }
    if (pstk_fire_tick[slot - 1] == tick && pstk_fire2_on[slot - 1]) {
        triggers |= PFIRE_SECONDARY;
    }
    return scl_mode_on(slot) ? triggers | PFIRE_SCANNING : triggers;
}

/* ---- The step (path_release, MoveWorker) ---- */

/* path_release, MoveWorker, after the pilot frame for this tick is published. */
static int pfire_before_release(void) {
    if (!pfire_armed) {
        return 1;
    }
    uint64_t tick = stats.issued;
    if (pilot_frame_tick != tick) {
        pfire_stage = "frame";
        return 0;
    }
    for (unsigned i = 0; i < pilot_slot_count; i++) {
        pilot_slot *s = &pilot_slots[i];
        pfire_slot *f = &pfire_slots[i];
        if (tick < pilot_start || !s->resolved || !pilot_slot_enrolled(i + 1, tick)) {
            if (pfire_both() && pfire_missiles[i].count) {
                pfire_launchers_tick(s, i + 1, 0); /* its launchers stop once */
            }
            continue; /* absent: its guns stay its AI's */
        }
        if (pfire_stock_mask >> i & 1u) {
            continue; /* test: a stock reference, X4's own controllers */
        }
        const unsigned char triggers = tick > pilot_stop ? 0 : pfire_triggers(s, i + 1, tick);
        if (pfire_both()) {
            pfire_launchers_tick(s, i + 1, triggers);
        } else if (uirep_families & UIREP_FAMILY_MISSILES) {
            pfire_missiles_tick(s, i + 1, tick, tick > pilot_stop);
        }
        if (tick > pilot_stop) {
            if (!pfire_end(s, f, i + 1)) {
                return 0;
            }
            continue;
        }
        if (!f->leased && !pfire_lease(f, s->object)) {
            pfire_stage = "lease";
            return 0;
        }
        if (!f->leased) {
            continue;
        }
        /* The UI replay's weapon family changes a slot's active group, the same tick on every client: the old
         * guns' triggers are cleared and the new group is leased. */
        int32_t group = 0;
        if ((uirep_families & UIREP_FAMILY_WEAPONS) && read_local(s->object + PFIRE_ACTIVE, &group, 4) &&
            group != f->group) {
            if (!pfire_end(s, f, i + 1)) {
                return 0;
            }
            f->leased = 0;
            f->count = 0;
            ++pfire_relets;
            if (!pfire_lease(f, s->object)) {
                pfire_stage = "lease";
                return 0;
            }
            if (!f->leased) {
                continue;
            }
        } else if ((uirep_families & UIREP_FAMILY_WEAPONS) && !pfire_follow(f, s->object)) {
            pfire_stage = "follow";
            return 0;
        }
        if (!pfire_hold(s, f, i + 1, triggers)) {
            return 0;
        }
        if (triggers & PFIRE_PRIMARY) {
            ++pfire_triggered;
        }
    }
    pfire_tick = tick;
    ++pfire_frames;
    pfire_stage = "live";
    return 1;
}

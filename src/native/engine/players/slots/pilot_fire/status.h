/* Pilot fire, part: the status row (pilot_attack.h's at its end). */

/* ---- The status row ---- */

static int pfire_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "mode=%s armed=%d frames=%llu tick=%llu triggered=%llu installs=%llu replaced_at_lease=%llu lease_waits=%llu "
            "replaced_by_sim=%llu retaken=%llu retake_waits=%llu trigger_restored=%llu guns_lost=%llu let_go=%llu relets=%llu "
            "follow=%llu/%llu both=%d missiles=%llu/%llu/%llu/%llu yielded=%llu captains=%llu "
            "last_replaced=t%llu/s%u/g%u/%s/%s filled=%llu/t%llu cleared=%llu firing=%u receipt=%016llx stage=%s failures=%lld",
            pfire_mode == PFIRE_RECORD   ? "record"
            : pfire_mode == PFIRE_SCRIPT ? "script"
                                         : "off",
            pfire_armed, (unsigned long long)pfire_frames, (unsigned long long)pfire_tick,
            (unsigned long long)pfire_triggered, (unsigned long long)pfire_installs,
            (unsigned long long)pfire_replaced_at_lease, (unsigned long long)pfire_lease_waits,
            (unsigned long long)pfire_replaced_by_sim, (unsigned long long)pfire_retaken,
            (unsigned long long)pfire_retake_waits, (unsigned long long)pfire_trigger_restored,
            (unsigned long long)pfire_guns_lost, (unsigned long long)pfire_let_go,
            (unsigned long long)pfire_relets, (unsigned long long)pfire_follow_taken,
            (unsigned long long)pfire_follow_left, pfire_both(), (unsigned long long)pfire_missile_starts,
            (unsigned long long)pfire_missile_stops, (unsigned long long)pfire_missile_empty,
            (unsigned long long)pfire_missile_no_target, (unsigned long long)pfire_yielded.other,
            (unsigned long long)pfire_yielded.captain,
            (unsigned long long)pfire_last_tick, pfire_last_slot, pfire_last_gun, pfire_last_class,
            pfire_last_local ? "local" : "sim",
            (unsigned long long)pfire_filled, (unsigned long long)pfire_filled_tick,
            (unsigned long long)pfire_cleared, pfire_frame_firing, (unsigned long long)pfire_receipt,
            pfire_stage, (long long)pfire_failures);
    for (unsigned i = 0; n > 0 && (size_t)n < capacity && i < pilot_slot_count; i++) {
        n += snprintf(out + n, capacity - (size_t)n, " s%u=%u/%u/%u", i + 1, pfire_slots[i].leased,
                      pfire_slots[i].count, pfire_slots[i].empty);
    }
    for (unsigned i = 0; n > 0 && (size_t)n < capacity && i < pilot_slot_count; i++) {
        if (pfire_slots[i].empty && !pfire_slots[i].count) {
            n += snprintf(out + n, capacity - (size_t)n, " e%u=%u/%u/%u/%x/%u/%u", i + 1, pfire_why[i].groups,
                          pfire_why[i].active, pfire_why[i].ids, pfire_why[i].vtable, pfire_why[i].found,
                          pfire_why[i].under);
        }
    }
    /* Both triggers, per player whose secondary trigger or launchers did something: steps held/nothing in the group, gun
     * steps held/in a shot, launchers started/launcher steps in a shot/steps a guided one had no target. */
    for (unsigned i = 0; n > 0 && (size_t)n < capacity && i < pilot_slot_count; i++) {
        const pfire_second_counts *c = &pfire_second[i];
        if (c->held || c->started || c->no_target) {
            n += snprintf(out + n, capacity - (size_t)n, " 2nd%u=%llu/%llu/%llu/%llu/%llu/%llu/%llu", i + 1,
                          (unsigned long long)c->held, (unsigned long long)c->none,
                          (unsigned long long)c->guns, (unsigned long long)c->fired,
                          (unsigned long long)c->started, (unsigned long long)c->launching,
                          (unsigned long long)c->no_target);
        }
    }
    if (n > 0 && (size_t)n + 1 < capacity) {
        out[n++] = ' ';
        int more = patk_status(out + n, capacity - (size_t)n);
        n = more ? n + more : 0;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}

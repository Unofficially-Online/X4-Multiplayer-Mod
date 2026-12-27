/* Pilot teleport, part: the teleport part of the pilot status row. */

/* ---- The status part ---- */

static int ptele_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            " teleport=%s/%d/%lld/%lld/%lld/%lld/%016llx teleport_why=%s teleport_slot=%u x4=%lld/%lld/%lld board=%lld/%lld/%lld",
            ptele_stage, ptele_installed, (long long)ptele_applied, (long long)ptele_held,
            (long long)ptele_refused, (long long)ptele_passed, (unsigned long long)ptele_digest, ptele_why,
            ptele_failed_slot, (long long)ptele_cameras_back, (long long)ptele_taken_off,
            (long long)ptele_kept, (long long)ptele_board_noted, (long long)ptele_board_done,
            (long long)ptele_board_gone);
    if (n > 0 && (size_t)n < capacity) {
        n += snprintf(out + n, capacity - (size_t)n, " undock=%lld/%lld/%lld/%lld/%lld",
                      (long long)ptele_keys, (long long)ptele_keys_moved, (long long)ptele_keys_none,
                      (long long)ptele_keys_refused, (long long)ptele_keys_busy);
    }
#ifdef PTELE_STORY
    if (n > 0 && (size_t)n < capacity) {
        n += snprintf(out + n, capacity - (size_t)n, " story=%d/%lld/%lld/%lld/%lld", ptele_story_installed,
                      (long long)ptele_story_asked, (long long)ptele_story_moved, (long long)ptele_story_boarded,
                      (long long)ptele_story_left);
    }
#endif
    for (unsigned k = 2; n > 0 && (size_t)n < capacity && k <= PILOT_SLOTS; k++) {
        if (!(pslot_mask >> (k - 1) & 1u)) {
            continue;
        }
        const int more = snprintf(out + n, capacity - (size_t)n, " tp%u=%lld/%lld/%llx", k,
                                  (long long)ptele_slots[k].applied, (long long)ptele_slots[k].held,
                                  (unsigned long long)ptele_slots[k].room);
        if (more < 0) {
            return 0;
        }
        n += more;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}

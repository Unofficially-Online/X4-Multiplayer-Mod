/* Pilot stock, part: the status row (the receipt's PSTOCK_1 part: frame_text.h). */

/* ---- The status row: stock= ... held=, then the other pilot modules' fields ---- */

static int pstk_status(char *out, size_t capacity) {
    char keys[PSTK_LOCAL_KEYS * 32 + 2];
    pstk_local_keys_text(keys, sizeof(keys));
    int n = snprintf(
            out, capacity,
            " stock=%s slot=%u slots=%x flight=%u/%u capture_start=%llu first_apply=%llu recorded=%lld dropped=%lld "
            "replayed=%lld records=%lld staged=%lld space=%lld/%lld cursor=%lld injected=%lld unfocused=%lld overflows=%lld max_events=%lld settings=%016llx "
            "aim=%d/%lld/%lld/%lld/%lld/%lld/%lld local_keys=%s local_ranges=%lld local_pressed=%lld releases=%lld/%lld "
            "unfocused_drops=%lld/%lld/%lld menu_hold=%d/%lld/%lld axis=%lld/%lld/%lld held=%lld "
            "quiet_kept=%lld direct=%lld/%lld",
            pstk_capturing ? "capture" : "replay", pstk_capturing ? pstk_capture_slot : pstk_slot,
            pstk_slot_mask, pstk_flight, pstk_flight_known, (unsigned long long)pstk_capture_start,
            (unsigned long long)pstk_first_apply, (long long)pstk_recorded, (long long)pstk_dropped,
            (long long)pstk_replayed, (long long)pstk_records, (long long)pstk_staged_count,
            (long long)pstk_space_local, (long long)pstk_space_replayed, (long long)pstk_cursor_calls,
            (long long)pstk_injected, (long long)pstk_unfocused, (long long)pstk_overflows,
            (long long)pstk_max_events, (unsigned long long)pstk_settings, pstk_aim_installed,
            (long long)pstk_aim_calls, (long long)pstk_aim_replaced, (long long)pstk_aim_neutral,
            (long long)pstk_aim_samples, (long long)pstk_aim_sample_failures, (long long)pstk_aim_foreign,
            keys, (long long)pstk_local_ranges, (long long)pstk_local_pressed, (long long)pstk_releases,
            (long long)pstk_released_events, (long long)pstk_cursor_unfocused, (long long)pstk_aim_unfocused,
            (long long)pstk_local_unfocused, pstk_menu_hold_on, (long long)pstk_menu_holds,
            (long long)pstk_menu_hold_ends, (long long)pstk_axis_recorded, (long long)pstk_axis_zeroed,
            (long long)pstk_cursor_own, (long long)pstk_held_back, (long long)pstk_quiet_kept,
            (long long)pstk_direct_kept, (long long)pstk_direct_read);
    if (n <= 0 || (size_t)n >= capacity) {
        return 0;
    }
    unsigned char own[3];
    pstk_own_values(own);
    int own_n = snprintf(out + n, capacity - (size_t)n, " own=%d/%u/%u/%u front_other=%lld/%lld key=%lld@%llu/%u/%d",
                         pstk_own_options, own[0], own[1], own[2], (long long)pstk_front_other,
                         (long long)pstk_front_ranges, (long long)pstk_keys_handed,
                         (unsigned long long)pstk_key_tick, pstk_key_kind, pstk_key_id);
    if (own_n <= 0 || (size_t)own_n >= capacity - (size_t)n) {
        return 0;
    }
    n += own_n;
    int more = pstk_fly_status(out + n, capacity - (size_t)n);
    if (!more) {
        return 0;
    }
    n += more;
    more = pview_status(out + n, capacity - (size_t)n);
    if (!more) {
        return 0;
    }
    n += more;
    if (pslot_armed) {
        more = pslot_status(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (pres_armed) {
        more = pres_status(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (pdeath_armed) {
        more = pdeath_status(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (pfoot_armed) {
        more = pfoot_status(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (pfbody_armed) {
        more = pfbody_status(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (pfslot_armed) {
        more = pfslot_status(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (ptele_armed) {
        more = ptele_status(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    if (pfbody_armed) {
        n += pfground_status(out + n, capacity - (size_t)n);
        n += pfwhy_status(out + n, capacity - (size_t)n);
    }
    return n;
}

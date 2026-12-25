/* Pilot native, part: its part of the PILOT_INPUTS status row. */

/* The keys native= to restored=, then pilot_stock's part in stock mode. Tools parse the keys in order. */
static int pnat_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            " native=%s mode=%s live=%d requests=%d auth=%lld/%lld/%lld natural=%u flight=%u assist=%u vf=%lld/%lld/%lld "
            "space=%lld/%lld cursor=%lld windows=%lld dispatch=%lld/%lld/%lld refused=%lld dropped=%lld wrapped=%lld req=%lld/%lld "
            "uihold=%lld passes=%lld async=%lld stopship=%u restored=%d",
            pnat_stage, pnat_mode == PNAT_MODE_STOCK ? "stock" : "native", pnat_is_live(),
            pnat_capture_requests, (long long)pnat_auth_routed, (long long)pnat_auth_natural,
            (long long)pnat_auth_override, pnat_natural, pnat_flight_seen, pnat_assist,
            (long long)pnat_vf_hits[0], (long long)pnat_vf_hits[1], (long long)pnat_vf_hits[2],
            (long long)pnat_space_on, (long long)pnat_space_off, (long long)pnat_cursor_calls,
            (long long)pnat_windows, (long long)pnat_dispatched[0], (long long)pnat_dispatched[1],
            (long long)pnat_dispatched[2], (long long)pnat_refused, (long long)pnat_refusal_dropped,
            (long long)pnat_wrapped, (long long)pnat_req_calls, (long long)pnat_req_records,
            (long long)pnat_ui_passes, (long long)pnat_passes, (long long)pnat_async_failures,
            pnat_stop_in_menu, pnat_restored);
    if (n > 0 && (size_t)n < capacity && pnat_mode == PNAT_MODE_STOCK) {
        int more = pkey_stock_status(out + n, capacity - (size_t)n);
        if (!more) {
            return 0;
        }
        n += more;
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}

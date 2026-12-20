/* Pilot stock, part: the capture's list of events (Rust: event_record.rs; pstk_build stays C's). */

/* ---- The capture side ---- */

/* Capture side (MoveWorker): one event in dispatch order; repeated absolute analog axes coalesce in place,
 * and an overflowing tick fails closed. */
static void pstk_async_fail(const char *why);
static int pstk_is_coalescable_analog_axis(unsigned id) {
    return (id >= 1u && id <= 6u) || (id >= 0xdu && id <= 0x10u);
}
static int pstk_record_event(unsigned kind, unsigned id, uint32_t value) {
    if (kind == PSTK_RANGE && pstk_is_coalescable_analog_axis(id)) {
        for (unsigned i = pstk_build.count; i > 0; i--) {
            pstk_event *prev = &pstk_build.events[i - 1];
            if (prev->kind == PSTK_SPACE || prev->kind == PSTK_ACTION) {
                break;
            }
            if (prev->kind == PSTK_RANGE && prev->id == (uint16_t)id) {
                prev->value = value;
                InterlockedIncrement64(&pstk_recorded);
                return 1;
            }
        }
    }
    if (pstk_build.count >= PSTK_EVENTS_MAX) {
        InterlockedIncrement64(&pstk_overflows);
        pstk_async_fail("stock_overflow");
        return 0;
    }
    pstk_event *e = &pstk_build.events[pstk_build.count++];
    e->kind = (unsigned char)kind;
    e->id = (uint16_t)id;
    e->value = value;
    if ((LONG64)pstk_build.count > pstk_max_events) {
        pstk_max_events = (LONG64)pstk_build.count;
    }
    InterlockedIncrement64(&pstk_recorded);
    return 1;
}

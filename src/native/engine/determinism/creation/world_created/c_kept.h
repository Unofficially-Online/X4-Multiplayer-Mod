/* World created, part (kept C, both builds): the hook X4 calls through thunk slot 448. It reads its return
 * address for runtime_ids' rid_assign; a Rust entry that does (x4::return_address_hook!) drags its body's
 * imports into the portable test programs (CORE-REQUESTS 'entries are always live'), so it stays C and calls
 * created_assign_execute (Rust or C) by its C name. */

#ifndef CREATED_OWN_PLATFORM
static __attribute__((noinline)) uint64_t created_assign(void *object) {
    if (rid_mode) {
        return rid_assign(object, __builtin_return_address(0));
    }
    return created_assign_execute((created_assign_fn)(thunk + CREATED_THUNK), object);
}
#endif
/* MoveWorker, a fixed point of the step: a zone the region thread made, now in its sector (tempzone_order's record).
 * It gets its identity with this step's creations, below its sector. 0: nothing is recorded. */
static int created_note_zone(void *zone) {
    if (!InterlockedCompareExchange(&created_recording, 0, 0)) {
        return 0;
    }
    created_note_with(zone, CREATED_MOVEWORKER);
    return 1;
}

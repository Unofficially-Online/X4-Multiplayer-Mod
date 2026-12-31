/* Runtime IDs, part: the allocation hook. */

/* ---- The allocation hook ---- */

#ifndef RID_OWN_PLATFORM
/* The created identities hook with this module on: the stack, the route, the original once, the note. */
/* An observer of every assignment's route and ID (determinism/random/present_rng.h: the IDs an effect's call
 * takes). */
static void (*rid_assign_observer)(unsigned route, uint64_t id);
static uint64_t rid_assign(void *object, void *caller) {
    const DWORD error = GetLastError();
    uint32_t frames[RID_STACK];
    const unsigned count = rid_frames_of(caller, frames), thread = created_thread_class(),
                   route = rid_route_of(frames, count);
    if (rid_sealed && InterlockedCompareExchange(&unwind_compare_on, 0, 0)) {
        rid_compare_route(frames, count);
    }
    char cue[RID_CUE];
    cue[0] = 0;
    if (rid_sealed && rid_is_cue(frames, count)) {
        rid_cue_name(cue);
    } else if (rid_sealed && rid_is_ai(frames, count)) {
        rid_ai_name(cue);
    }
#ifdef RID_SETATT_CUE
    if (rid_sealed && !cue[0]) {
        rid_setatt_cue(frames, count, cue);
    }
#endif
    SetLastError(error);
    created_assign_fn assign = route == RID_ROUTE_UI     ? rid_assign_ui
                               : route == RID_ROUTE_VIEW ? rid_assign_view
                                                         : rid_assign_original();
    if (route == RID_ROUTE_SHARED) {
        assign = join_ids_route(assign,
                                count ? frames[0] : 0u); /* a hot joiner's load (session/join/join_ids.h) */
    }
    (void)created_assign_execute(assign, object);
    uint64_t result; /* X4's AssignNewID answers nothing: the ID stands in the object */
    memcpy(&result, (const unsigned char *)object + 8, sizeof(result));
    const DWORD after = GetLastError();
    const uint64_t key = rid_note_caller_cue(frames, count, route, thread, cue[0] ? cue : NULL);
    rid_row_note(key, thread, route, result);
    if (rid_assign_observer) {
        rid_assign_observer(route, result);
    }
    SetLastError(after);
    return result;
}
#endif

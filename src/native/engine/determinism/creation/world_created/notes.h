/* World created, part: the load's notes and the hook itself. */

/* ---- Hook: the notes ---- */

/* Load notes: lock-free append; a slot whose writer has not finished reads runtime 0 at the seal, skipped. */
static void created_load_note(void *object) {
    uint64_t runtime = 0;
    if (!created_read((unsigned char *)object + 8, &runtime, 8) || !runtime) {
        InterlockedIncrement64(&created_unreadable);
        return;
    }
    LONG64 index = InterlockedIncrement64(&created_load_noted) - 1;
    if (!created_load || index >= (LONG64)CREATED_LOAD_NOTES) {
        InterlockedIncrement64(&created_load_overflow);
        return;
    }
    created_load[index].thread = (uint32_t)GetCurrentThreadId();
    created_load[index].reserved = 0;
    __atomic_thread_fence(__ATOMIC_RELEASE);
    created_load[index].runtime = runtime;
    if (created_load_stack_min && runtime >= created_load_stack_min && created_load_stack) {
        /* the ring (1): the last notes; an object's class is not yet its own when its ID is assigned */
        (void)object;
        created_load_stack_note(runtime);
    }
}
static uint64_t created_assign_execute(created_assign_fn original, void *object) {
    uint64_t result = original(object); /* exactly once, same argument and result */
    InterlockedIncrement64(&created_calls);
    if (__atomic_load_n(&created_recording, __ATOMIC_ACQUIRE)) {
        DWORD error = GetLastError();
        created_note_with(object, created_thread_class());
        SetLastError(error);
    } else if (__atomic_load_n(&created_load_recording, __ATOMIC_ACQUIRE)) {
        DWORD error = GetLastError();
        created_load_note(object);
        SetLastError(error);
    }
    return result;
}

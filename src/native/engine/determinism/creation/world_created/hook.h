/* World created, part: the hook's thread class and its notes of a creation. */

/* ---- Hook ---- */

#ifdef CREATED_OWN_PLATFORM
static unsigned created_thread_class(void);
#else
static unsigned created_thread_class(void) {
    unsigned char view = 0;
    if (GetCurrentThreadId() == main_thread) {
        return CREATED_MAIN;
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    void *slot = slots ? slots[0] : NULL;
    if (slot && created_read((unsigned char *)slot + X4_OFF_THREAD_STATE_VIEW_SELECTOR, &view, 1) &&
        view == 1) {
        return CREATED_MOVEWORKER;
    }
    return CREATED_OTHER;
}
#endif
/* The pending list is full: memory for CREATED_PENDING notes more, inside the range reserved at arming (pending lock
 * held). 0: the range is used up, or there is no memory. */
static int created_pending_grow(void) {
    if (!created_pending || created_pending_room + CREATED_PENDING > CREATED_NOTES ||
        !created_commit(created_pending + created_pending_room, sizeof(*created_pending) * CREATED_PENDING)) {
        return 0;
    }
    created_pending_room += CREATED_PENDING;
    ++created_grown;
    return 1;
}
static void created_note_with(void *object, unsigned thread) {
    uint64_t runtime = 0;
    if (!created_read((unsigned char *)object + 8, &runtime, 8) || !runtime) {
        InterlockedIncrement64(&created_unreadable);
        return;
    }
    AcquireSRWLockExclusive(&created_pending_lock);
    if (created_pending && (created_pending_count < created_pending_room || created_pending_grow())) {
        created_pending[created_pending_count].runtime = runtime;
        created_pending[created_pending_count].thread = thread;
        ++created_pending_count;
        InterlockedIncrement64(&created_noted);
    } else {
        InterlockedIncrement64(&created_pending_overflow);
    }
    ReleaseSRWLockExclusive(&created_pending_lock);
}

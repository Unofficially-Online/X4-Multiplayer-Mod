/* Fences, events and semaphores. A batch is done the moment it is handed over, so a wait ends at once,
 * unless its batch is still to come from another thread. With X4NULL_LATE_MS (a test's slow card)
 * whoever only ASKS hears 'not yet' for so long: that is how X4's loaders learn that a mesh or a texture is
 * there, while the picture's own fence is waited for and the steps keep their pace. */
typedef struct {
    volatile LONG64 done; /* 0: not yet; else the tick from which it counts as done */
} moment;

typedef struct {
    volatile LONG64 value;
} semaphore;

static int reached(const moment *m) {
    LONG64 done = m->done;
    return done && ticks() >= done;
}

static void wake_all(void) {
    AcquireSRWLockExclusive(&vk.lock);
    ReleaseSRWLockExclusive(&vk.lock);
    WakeAllConditionVariable(&vk.changed);
}

typedef struct {
    uint32_t count;
    const VkObject *list;
    const uint64_t *values;
    int any;
} wanted;

/* One look at what a thread waits for: 1 all there, 0 not yet. */
typedef int (*look)(const wanted *w);

/* Milliseconds of sleep until `until`, one at least; no end (INT64_MAX) sleeps until something changes. */
static DWORD sleep_to(int64_t until) {
    if (until == INT64_MAX) {
        return INFINITE;
    }
    int64_t left = (until - ticks()) * 1000 / journal.rate.QuadPart;
    return left < 1 ? 1 : left > 60000 ? 60000 : (DWORD)left;
}

static int64_t end_of(uint64_t timeout_ns) {
    double spans = (double)timeout_ns * (double)journal.rate.QuadPart / 1e9;
    return spans > 1e17 ? INT64_MAX : ticks() + (int64_t)spans;
}

static VkResult wait_for(look there, const wanted *w, uint64_t timeout_ns) {
    if (there(w)) {
        return VK_SUCCESS;
    }
    if (!timeout_ns) {
        return VK_TIMEOUT;
    }
    int64_t end = end_of(timeout_ns);
    AcquireSRWLockExclusive(&vk.lock);
    for (;;) {
        if (there(w)) {
            ReleaseSRWLockExclusive(&vk.lock);
            return VK_SUCCESS;
        }
        if (end != INT64_MAX && ticks() >= end) {
            ReleaseSRWLockExclusive(&vk.lock);
            return VK_TIMEOUT;
        }
        SleepConditionVariableSRW(&vk.changed, &vk.lock, sleep_to(end), 0);
    }
}

static int fences_there(const wanted *w) {
    uint32_t there = 0;
    for (uint32_t i = 0; i < w->count; ++i) {
        const moment *m = object_of(w->list[i]);
        there += m->done != 0;
    }
    return there == w->count || (w->any && there);
}

static int semaphores_there(const wanted *w) {
    uint32_t there = 0;
    for (uint32_t i = 0; i < w->count; ++i) {
        there += (uint64_t)((semaphore *)object_of(w->list[i]))->value >= w->values[i];
    }
    return there == w->count || (w->any && there);
}

static VkResult make(size_t size, VkObject *out) {
    void *object = calloc(1, size);
    if (!object) {
        return VK_ERROR_OUT_OF_HOST_MEMORY;
    }
    *out = handle_of(object);
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkCreateFence(VkDevice device, const VkFlagsCreateInfo *info, VkAllocator a,
                                    VkObject *out) {
    USED(CreateFence);
    (void)device, (void)a;
    VkResult result = make(sizeof(moment), out);
    if (result == VK_SUCCESS && (info->flags & 1)) {
        ((moment *)object_of(*out))->done = 1;
    }
    InterlockedIncrement64(&vk.fences);
    return result;
}

VKAPI void VKCALL vkDestroyFence(VkDevice device, VkObject fence, VkAllocator a) {
    USED(DestroyFence);
    (void)device, (void)a;
    free(object_of(fence));
}

VKAPI VkResult VKCALL vkResetFences(VkDevice device, uint32_t count, const VkObject *fences) {
    USED(ResetFences);
    (void)device;
    for (uint32_t i = 0; i < count; ++i) {
        InterlockedExchange64(&((moment *)object_of(fences[i]))->done, 0);
    }
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkGetFenceStatus(VkDevice device, VkObject fence) {
    USED(GetFenceStatus);
    (void)device;
    InterlockedIncrement64(&vk.fence_asks);
    return reached(object_of(fence)) ? VK_SUCCESS : VK_NOT_READY;
}

VKAPI VkResult VKCALL vkWaitForFences(VkDevice device, uint32_t count, const VkObject *fences, VkBool32 all,
                                      uint64_t timeout) {
    USED(WaitForFences);
    (void)device;
    wanted w = {count, fences, 0, !all};
    InterlockedIncrement64(&vk.fence_waits);
    VkResult result = wait_for(fences_there, &w, timeout);
    for (uint32_t i = 0; result == VK_SUCCESS && i < count; ++i) { /* waited for: from now on it is there */
        moment *m = object_of(fences[i]);
        if (m->done) {
            InterlockedExchange64(&m->done, 1);
        }
    }
    return result;
}

VKAPI VkResult VKCALL vkCreateEvent(VkDevice device, const VkFlagsCreateInfo *info, VkAllocator a,
                                    VkObject *out) {
    USED(CreateEvent);
    (void)device, (void)info, (void)a;
    return make(sizeof(moment), out);
}

VKAPI void VKCALL vkDestroyEvent(VkDevice device, VkObject event, VkAllocator a) {
    USED(DestroyEvent);
    (void)device, (void)a;
    free(object_of(event));
}

VKAPI VkResult VKCALL vkGetEventStatus(VkDevice device, VkObject event) {
    USED(GetEventStatus);
    (void)device;
    return reached(object_of(event)) ? VK_EVENT_SET : VK_EVENT_RESET;
}

VKAPI VkResult VKCALL vkResetEvent(VkDevice device, VkObject event) {
    USED(ResetEvent);
    (void)device;
    InterlockedExchange64(&((moment *)object_of(event))->done, 0);
    return VK_SUCCESS;
}

/* The struct of one kind in a chain, or 0. */
static void *chained(VkChain *chain, int32_t type) {
    while (chain && chain->sType != type) {
        chain = chain->pNext;
    }
    return chain;
}

VKAPI VkResult VKCALL vkCreateSemaphore(VkDevice device, const VkFlagsCreateInfo *info, VkAllocator a,
                                        VkObject *out) {
    USED(CreateSemaphore);
    (void)device, (void)a;
    const VkSemaphoreTypeCreateInfo *kind = chained(info->head.pNext, VK_TYPE_SEMAPHORE_TYPE_CREATE_INFO);
    VkResult result = make(sizeof(semaphore), out);
    if (result == VK_SUCCESS && kind) {
        ((semaphore *)object_of(*out))->value = (LONG64)kind->initialValue;
    }
    return result;
}

VKAPI void VKCALL vkDestroySemaphore(VkDevice device, VkObject s, VkAllocator a) {
    USED(DestroySemaphore);
    (void)device, (void)a;
    free(object_of(s));
}

VKAPI VkResult VKCALL vkGetSemaphoreCounterValue(VkDevice device, VkObject s, uint64_t *value) {
    USED(GetSemaphoreCounterValue);
    (void)device;
    *value = (uint64_t)((semaphore *)object_of(s))->value;
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkWaitSemaphores(VkDevice device, const VkSemaphoreWaitInfo *info, uint64_t timeout) {
    USED(WaitSemaphores);
    (void)device;
    wanted w = {info->semaphoreCount, info->pSemaphores, info->pValues, (int)(info->flags & 1)};
    return wait_for(semaphores_there, &w, timeout);
}

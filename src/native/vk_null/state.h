/* What the stand-in holds: the one instance, device and queue, the counts, and the lock under which
 * threads wait. */
typedef struct {
    uintptr_t dispatch; /* the first word belongs to whoever wraps a dispatchable handle */
} dispatchable;

struct VkInstance_T {
    dispatchable head;
};
struct VkPhysicalDevice_T {
    dispatchable head;
};
struct VkDevice_T {
    dispatchable head;
};
struct VkQueue_T {
    dispatchable head;
};

enum {
#define EXPORTED(name) F_##name,
#define BY_NAME(name) F_##name,
#include "function_list.h"
#undef EXPORTED
#undef BY_NAME
    F_ALL
};

enum {
    HEAP_CARD, /* memory of the card alone: counted, nothing behind it */
    HEAP_SHARED, /* memory the processor writes: ordinary memory */
    HEAPS
};

static struct {
    struct VkInstance_T instance;
    struct VkPhysicalDevice_T card;
    struct VkDevice_T device;
    struct VkQueue_T queue;
    volatile LONG64 next_handle;
    volatile LONG64 heap_used[HEAPS], heap_most[HEAPS];
    volatile LONG64 submits, batches, command_buffers, presents, acquires, fences, fence_asks, fence_waits,
            idle_waits, events_set;
    volatile LONG64 images, buffers, pipelines, unknown_names;
    volatile LONG64 last_done; /* when the last batch counts as done */
    int64_t late, frame; /* ticks: a batch is done that much later; least time between two pictures */
    int64_t card_bytes;
    int64_t next_picture;
    /* Which functions were used at all: written once, so that threads that draw share no hot line. */
    volatile unsigned char used[F_ALL], told[F_ALL];
    SRWLOCK lock;
    CONDITION_VARIABLE changed;
} vk = {.next_handle = 1 << 16, .lock = SRWLOCK_INIT, .changed = CONDITION_VARIABLE_INIT};

#define USED(name)                 \
    do {                           \
        if (!vk.used[F_##name]) {  \
            vk.used[F_##name] = 1; \
        }                          \
    } while (0)

/* Objects X4 only names again: a number of their own is all they are. */
static VkObject new_handle(void) {
    return (VkObject)InterlockedAdd64(&vk.next_handle, 16);
}

static void *object_of(VkObject handle) {
    return (void *)(uintptr_t)handle;
}

static VkObject handle_of(void *object) {
    return (VkObject)(uintptr_t)object;
}

static int64_t setting(const wchar_t *name, int64_t otherwise) {
    wchar_t text[32];
    return heard(name, text, 32) ? wcstoll(text, 0, 10) : otherwise;
}

/* The protocol of every list Vulkan hands out: count alone, or as many as fit. */
static VkResult hand_out(const void *from, uint32_t have, size_t size, uint32_t *count, void *to) {
    if (!to) {
        *count = have;
        return VK_SUCCESS;
    }
    uint32_t give = *count < have ? *count : have;
    memcpy(to, from, give * size);
    *count = give;
    return give < have ? VK_INCOMPLETE : VK_SUCCESS;
}

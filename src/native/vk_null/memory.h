/* Memory, buffers and images. Two heaps: the card's own, which is only counted (X4 maps nothing the
 * processor cannot see, so nobody ever looks for it), and the shared one, which is ordinary memory, given
 * as it is first written. */
#define DEVICE_LOCAL 1u
#define HOST_VISIBLE 2u
#define HOST_COHERENT 4u
#define HOST_CACHED 8u
#define ALL_MEMORY_TYPES 7u
#define BUFFER_ALIGNMENT 256u
#define IMAGE_ALIGNMENT 4096u

typedef struct {
    void *bytes; /* 0: the card's own */
    uint64_t size;
    int heap;
} memory;

typedef struct {
    uint64_t size;
} sized;

static const VkMemoryType memory_types[] = {
        {DEVICE_LOCAL, HEAP_CARD},
        {HOST_VISIBLE | HOST_COHERENT, HEAP_SHARED},
        {HOST_VISIBLE | HOST_COHERENT | HOST_CACHED, HEAP_SHARED},
};

static uint64_t shared_bytes(void) {
    MEMORYSTATUSEX now = {.dwLength = sizeof(now)};
    return GlobalMemoryStatusEx(&now) ? now.ullTotalPhys / 2 : (uint64_t)4 << 30;
}

static void fill_memory(VkPhysicalDeviceMemoryProperties *m) {
    memset(m, 0, sizeof(*m));
    m->memoryTypeCount = 3;
    memcpy(m->memoryTypes, memory_types, sizeof(memory_types));
    m->memoryHeapCount = HEAPS;
    m->memoryHeaps[HEAP_CARD].size = (VkDeviceSize)vk.card_bytes;
    m->memoryHeaps[HEAP_CARD].flags = DEVICE_LOCAL;
    m->memoryHeaps[HEAP_SHARED].size = shared_bytes();
}

static void fill_budget(VkPhysicalDeviceMemoryBudgetProperties *b) {
    memset(b->heapBudget, 0, sizeof(b->heapBudget));
    memset(b->heapUsage, 0, sizeof(b->heapUsage));
    b->heapBudget[HEAP_CARD] = (VkDeviceSize)vk.card_bytes / 100 * CARD_SHARE_PERCENT;
    b->heapBudget[HEAP_SHARED] = shared_bytes() / 100 * CARD_SHARE_PERCENT;
    for (int i = 0; i < HEAPS; ++i) {
        b->heapUsage[i] = (VkDeviceSize)vk.heap_used[i];
    }
}

static void count_heap(int heap, int64_t bytes) {
    LONG64 now = InterlockedAdd64(&vk.heap_used[heap], bytes);
    if (now > vk.heap_most[heap]) {
        vk.heap_most[heap] = now;
    }
}

VKAPI VkResult VKCALL vkAllocateMemory(VkDevice device, const VkMemoryAllocateInfo *info, VkAllocator a,
                                       VkObject *out) {
    USED(AllocateMemory);
    (void)device, (void)a;
    memory *m = calloc(1, sizeof(*m));
    if (!m) {
        return VK_ERROR_OUT_OF_HOST_MEMORY;
    }
    m->size = info->allocationSize;
    m->heap = info->memoryTypeIndex ? HEAP_SHARED : HEAP_CARD;
    if (m->heap == HEAP_SHARED) {
        m->bytes = VirtualAlloc(0, m->size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        if (!m->bytes) {
            say("no memory: %llu bytes refused", (unsigned long long)m->size);
            free(m);
            return VK_ERROR_OUT_OF_HOST_MEMORY;
        }
    }
    count_heap(m->heap, (int64_t)m->size);
    *out = handle_of(m);
    return VK_SUCCESS;
}

VKAPI void VKCALL vkFreeMemory(VkDevice device, VkObject handle, VkAllocator a) {
    USED(FreeMemory);
    (void)device, (void)a;
    memory *m = object_of(handle);
    if (!m) {
        return;
    }
    if (m->bytes) {
        VirtualFree(m->bytes, 0, MEM_RELEASE);
    }
    count_heap(m->heap, -(int64_t)m->size);
    free(m);
}

VKAPI VkResult VKCALL vkMapMemory(VkDevice device, VkObject handle, VkDeviceSize offset, VkDeviceSize size,
                                  VkFlags flags, void **out) {
    USED(MapMemory);
    (void)device, (void)size, (void)flags;
    memory *m = object_of(handle);
    if (!m->bytes) {
        say("X4 maps memory of the card alone: refused");
        return VK_ERROR_MEMORY_MAP_FAILED;
    }
    *out = (char *)m->bytes + offset;
    return VK_SUCCESS;
}

static void VKCALL vkUnmapMemory(VkDevice device, VkObject handle) {
    USED(UnmapMemory);
    (void)device, (void)handle;
}

static VkResult VKCALL vkFlushMappedMemoryRanges(VkDevice device, uint32_t count, VkUnread ranges) {
    USED(FlushMappedMemoryRanges);
    (void)device, (void)count, (void)ranges;
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkBindBufferMemory(VkDevice device, VkObject buffer, VkObject m, VkDeviceSize offset) {
    USED(BindBufferMemory);
    (void)device, (void)buffer, (void)m, (void)offset;
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkBindImageMemory(VkDevice device, VkObject image, VkObject m, VkDeviceSize offset) {
    USED(BindImageMemory);
    (void)device, (void)image, (void)m, (void)offset;
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkCreateBuffer(VkDevice device, const VkBufferCreateInfo *info, VkAllocator a,
                                     VkObject *out) {
    USED(CreateBuffer);
    (void)device, (void)a;
    VkResult result = make(sizeof(sized), out);
    if (result == VK_SUCCESS) {
        ((sized *)object_of(*out))->size = info->size;
        InterlockedIncrement64(&vk.buffers);
    }
    return result;
}

VKAPI void VKCALL vkDestroyBuffer(VkDevice device, VkObject buffer, VkAllocator a) {
    USED(DestroyBuffer);
    (void)device, (void)a;
    free(object_of(buffer));
}

static void require(VkObject object, uint64_t alignment, VkMemoryRequirements *out) {
    uint64_t size = ((sized *)object_of(object))->size;
    out->size = (size + alignment - 1) / alignment * alignment;
    out->alignment = alignment;
    out->memoryTypeBits = ALL_MEMORY_TYPES;
}

VKAPI void VKCALL vkGetBufferMemoryRequirements(VkDevice device, VkObject buffer, VkMemoryRequirements *out) {
    USED(GetBufferMemoryRequirements);
    (void)device;
    require(buffer, BUFFER_ALIGNMENT, out);
}

VKAPI void VKCALL vkGetBufferMemoryRequirements2(VkDevice device, const VkBufferMemoryRequirementsInfo2 *info,
                                                 VkMemoryRequirements2 *out) {
    USED(GetBufferMemoryRequirements2);
    (void)device;
    VkFeatureRow *dedicated = chained(out->head.pNext, VK_TYPE_MEMORY_DEDICATED_REQUIREMENTS);
    if (dedicated) {
        dedicated->on[0] = dedicated->on[1] = 0;
    }
    require(info->buffer, BUFFER_ALIGNMENT, &out->memoryRequirements);
}

VKAPI void VKCALL vkGetImageMemoryRequirements(VkDevice device, VkObject image, VkMemoryRequirements *out) {
    USED(GetImageMemoryRequirements);
    (void)device;
    require(image, IMAGE_ALIGNMENT, out);
}

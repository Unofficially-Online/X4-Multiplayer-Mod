/* Command pools and buffers. Nothing X4 records is kept but the events it wants set: those are how it
 * learns that the card has come so far. */
typedef struct pool pool;
typedef struct VkCommandBuffer_T command_buffer;

struct VkCommandBuffer_T {
    dispatchable head;
    command_buffer *before, *behind;
    pool *of;
    uint32_t events, room;
    VkObject *event;
};

struct pool {
    command_buffer *first;
};

VKAPI VkResult VKCALL vkCreateCommandPool(VkDevice device, const VkFlagsCreateInfo *info, VkAllocator a,
                                          VkObject *out) {
    USED(CreateCommandPool);
    (void)device, (void)info, (void)a;
    return make(sizeof(pool), out);
}

static void drop_buffer(VkCommandBuffer b) {
    if (b->before) {
        b->before->behind = b->behind;
    } else {
        b->of->first = b->behind;
    }
    if (b->behind) {
        b->behind->before = b->before;
    }
    free(b->event);
    free(b);
}

VKAPI void VKCALL vkDestroyCommandPool(VkDevice device, VkObject handle, VkAllocator a) {
    USED(DestroyCommandPool);
    (void)device, (void)a;
    pool *p = object_of(handle);
    while (p && p->first) {
        drop_buffer(p->first);
    }
    free(p);
}

VKAPI VkResult VKCALL vkResetCommandPool(VkDevice device, VkObject handle, VkFlags flags) {
    USED(ResetCommandPool);
    (void)device, (void)flags;
    for (command_buffer *b = ((pool *)object_of(handle))->first; b; b = b->behind) {
        b->events = 0;
    }
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkAllocateCommandBuffers(VkDevice device, const VkCommandBufferAllocateInfo *info,
                                               VkCommandBuffer *out) {
    USED(AllocateCommandBuffers);
    (void)device;
    pool *p = object_of(info->commandPool);
    for (uint32_t i = 0; i < info->commandBufferCount; ++i) {
        command_buffer *b = calloc(1, sizeof(*b));
        if (!b) {
            return VK_ERROR_OUT_OF_HOST_MEMORY;
        }
        b->of = p;
        b->behind = p->first;
        if (p->first) {
            p->first->before = b;
        }
        p->first = b;
        out[i] = b;
    }
    return VK_SUCCESS;
}

VKAPI void VKCALL vkFreeCommandBuffers(VkDevice device, VkObject handle, uint32_t count,
                                       const VkCommandBuffer *buffers) {
    USED(FreeCommandBuffers);
    (void)device, (void)handle;
    for (uint32_t i = 0; i < count; ++i) {
        if (buffers[i]) {
            drop_buffer(buffers[i]);
        }
    }
}

VKAPI VkResult VKCALL vkBeginCommandBuffer(VkCommandBuffer b, VkUnread info) {
    USED(BeginCommandBuffer);
    (void)info;
    b->events = 0;
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkEndCommandBuffer(VkCommandBuffer b) {
    USED(EndCommandBuffer);
    (void)b;
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkResetCommandBuffer(VkCommandBuffer b, VkFlags flags) {
    USED(ResetCommandBuffer);
    (void)flags;
    b->events = 0;
    return VK_SUCCESS;
}

VKAPI void VKCALL vkCmdSetEvent(VkCommandBuffer b, VkObject event, VkFlags stages) {
    USED(CmdSetEvent);
    (void)stages;
    if (b->events == b->room) {
        uint32_t room = b->room ? b->room * 2 : 4;
        VkObject *more = realloc(b->event, room * sizeof(*more));
        if (!more) {
            say("no memory for an event X4 waits for");
            return;
        }
        b->event = more;
        b->room = room;
    }
    b->event[b->events++] = event;
}

/* Everything that would draw, copy or compute. The arguments are X4's; none is read. */
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wunused-parameter"
VKAPI void VKCALL vkCmdBindPipeline(VkCommandBuffer b, int32_t point, VkObject pipeline) {
    USED(CmdBindPipeline);
}

VKAPI void VKCALL vkCmdSetViewport(VkCommandBuffer b, uint32_t first, uint32_t count, VkUnread viewports) {
    USED(CmdSetViewport);
}

VKAPI void VKCALL vkCmdSetScissor(VkCommandBuffer b, uint32_t first, uint32_t count, VkUnread scissors) {
    USED(CmdSetScissor);
}

VKAPI void VKCALL vkCmdSetDepthBias(VkCommandBuffer b, float constant, float clamp, float slope) {
    USED(CmdSetDepthBias);
}

VKAPI void VKCALL vkCmdBindDescriptorSets(VkCommandBuffer b, int32_t point, VkObject layout, uint32_t first,
                                          uint32_t count, VkUnread sets, uint32_t offsets, VkUnread offset) {
    USED(CmdBindDescriptorSets);
}

VKAPI void VKCALL vkCmdBindIndexBuffer(VkCommandBuffer b, VkObject buffer, VkDeviceSize offset,
                                       int32_t type) {
    USED(CmdBindIndexBuffer);
}

VKAPI void VKCALL vkCmdBindVertexBuffers(VkCommandBuffer b, uint32_t first, uint32_t count, VkUnread buffers,
                                         VkUnread offsets) {
    USED(CmdBindVertexBuffers);
}

VKAPI void VKCALL vkCmdDraw(VkCommandBuffer b, uint32_t vertices, uint32_t instances, uint32_t first,
                            uint32_t instance) {
    USED(CmdDraw);
}

VKAPI void VKCALL vkCmdDrawIndexed(VkCommandBuffer b, uint32_t indices, uint32_t instances, uint32_t first,
                                   int32_t offset, uint32_t instance) {
    USED(CmdDrawIndexed);
}

VKAPI void VKCALL vkCmdDispatch(VkCommandBuffer b, uint32_t x, uint32_t y, uint32_t z) {
    USED(CmdDispatch);
}

VKAPI void VKCALL vkCmdCopyBuffer(VkCommandBuffer b, VkObject from, VkObject to, uint32_t count,
                                  VkUnread regions) {
    USED(CmdCopyBuffer);
}

VKAPI void VKCALL vkCmdCopyImage(VkCommandBuffer b, VkObject from, int32_t was, VkObject to, int32_t is,
                                 uint32_t count, VkUnread regions) {
    USED(CmdCopyImage);
}

VKAPI void VKCALL vkCmdBlitImage(VkCommandBuffer b, VkObject from, int32_t was, VkObject to, int32_t is,
                                 uint32_t count, VkUnread regions, int32_t filter) {
    USED(CmdBlitImage);
}

VKAPI void VKCALL vkCmdCopyBufferToImage(VkCommandBuffer b, VkObject from, VkObject to, int32_t is,
                                         uint32_t count, VkUnread regions) {
    USED(CmdCopyBufferToImage);
}

VKAPI void VKCALL vkCmdCopyImageToBuffer(VkCommandBuffer b, VkObject from, int32_t was, VkObject to,
                                         uint32_t count, VkUnread regions) {
    USED(CmdCopyImageToBuffer);
}

VKAPI void VKCALL vkCmdClearColorImage(VkCommandBuffer b, VkObject image, int32_t is, VkUnread color,
                                       uint32_t count, VkUnread ranges) {
    USED(CmdClearColorImage);
}

VKAPI void VKCALL vkCmdClearDepthStencilImage(VkCommandBuffer b, VkObject image, int32_t is, VkUnread value,
                                              uint32_t count, VkUnread ranges) {
    USED(CmdClearDepthStencilImage);
}

VKAPI void VKCALL vkCmdResolveImage(VkCommandBuffer b, VkObject from, int32_t was, VkObject to, int32_t is,
                                    uint32_t count, VkUnread regions) {
    USED(CmdResolveImage);
}

VKAPI void VKCALL vkCmdPipelineBarrier(VkCommandBuffer b, VkFlags before, VkFlags behind, VkFlags flags,
                                       uint32_t memories, VkUnread memory, uint32_t buffers, VkUnread buffer,
                                       uint32_t images, VkUnread image) {
    USED(CmdPipelineBarrier);
}

VKAPI void VKCALL vkCmdPushConstants(VkCommandBuffer b, VkObject layout, VkFlags stages, uint32_t offset,
                                     uint32_t size, VkUnread values) {
    USED(CmdPushConstants);
}

VKAPI void VKCALL vkCmdBeginRenderPass(VkCommandBuffer b, VkUnread info, int32_t contents) {
    USED(CmdBeginRenderPass);
}

VKAPI void VKCALL vkCmdEndRenderPass(VkCommandBuffer b) {
    USED(CmdEndRenderPass);
}

static void VKCALL vkCmdFillBuffer(VkCommandBuffer b, VkObject to, VkDeviceSize offset, VkDeviceSize size,
                                   uint32_t value) {
    USED(CmdFillBuffer);
}

static void VKCALL vkCmdDispatchIndirect(VkCommandBuffer b, VkObject buffer, VkDeviceSize offset) {
    USED(CmdDispatchIndirect);
}

#pragma clang diagnostic pop

static void set_events(const command_buffer *b, LONG64 done) {
    for (uint32_t i = 0; i < b->events; ++i) {
        InterlockedExchange64(&((moment *)object_of(b->event[i]))->done, done);
        InterlockedIncrement64(&vk.events_set);
    }
}

static void signal_semaphores(const VkSubmitInfo *batch) {
    const VkTimelineSemaphoreSubmitInfo *values =
            chained(batch->head.pNext, VK_TYPE_TIMELINE_SEMAPHORE_SUBMIT_INFO);
    if (!values) {
        return;
    }
    for (uint32_t i = 0; i < batch->signalSemaphoreCount && i < values->signalSemaphoreValueCount; ++i) {
        semaphore *s = object_of(batch->pSignalSemaphores[i]);
        InterlockedExchange64(&s->value, (LONG64)values->pSignalSemaphoreValues[i]);
    }
}

VKAPI VkResult VKCALL vkQueueSubmit(VkQueue queue, uint32_t count, const VkSubmitInfo *batches,
                                    VkObject fence) {
    USED(QueueSubmit);
    (void)queue;
    LONG64 done = ticks() + vk.late;
    for (uint32_t i = 0; i < count; ++i) {
        for (uint32_t j = 0; j < batches[i].commandBufferCount; ++j) {
            set_events(batches[i].pCommandBuffers[j], done);
        }
        InterlockedAdd64(&vk.command_buffers, batches[i].commandBufferCount);
        signal_semaphores(&batches[i]);
    }
    if (fence) {
        InterlockedExchange64(&((moment *)object_of(fence))->done, done);
    }
    InterlockedExchange64(&vk.last_done, done);
    InterlockedIncrement64(&vk.submits);
    InterlockedAdd64(&vk.batches, count);
    wake_all();
    return VK_SUCCESS;
}

static VkResult wait_until_idle(void) {
    InterlockedIncrement64(&vk.idle_waits);
    int64_t left = vk.last_done - ticks();
    if (left > 0) {
        Sleep((DWORD)(left * 1000 / journal.rate.QuadPart + 1));
    }
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkQueueWaitIdle(VkQueue queue) {
    USED(QueueWaitIdle);
    (void)queue;
    return wait_until_idle();
}

VKAPI VkResult VKCALL vkDeviceWaitIdle(VkDevice device) {
    USED(DeviceWaitIdle);
    (void)device;
    return wait_until_idle();
}

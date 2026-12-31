/* Objects of which X4 only ever gives the handle back: each is a number of its own and nothing else. */
#define NAMED(what, linkage)                                                                               \
    linkage VkResult VKCALL vkCreate##what(VkDevice device, VkUnread info, VkAllocator a, VkObject *out) { \
        USED(Create##what);                                                                                \
        (void)device, (void)info, (void)a;                                                                 \
        *out = new_handle();                                                                               \
        return VK_SUCCESS;                                                                                 \
    }                                                                                                      \
    linkage void VKCALL vkDestroy##what(VkDevice device, VkObject object, VkAllocator a) {                 \
        USED(Destroy##what);                                                                               \
        (void)device, (void)object, (void)a;                                                               \
    }

NAMED(ImageView, VKAPI)
NAMED(ShaderModule, VKAPI)
NAMED(PipelineCache, VKAPI)
NAMED(PipelineLayout, VKAPI)
NAMED(Sampler, VKAPI)
NAMED(DescriptorSetLayout, VKAPI)
NAMED(DescriptorPool, VKAPI)
NAMED(Framebuffer, VKAPI)
NAMED(RenderPass, VKAPI)
NAMED(BufferView, static)

VKAPI VkResult VKCALL vkAllocateDescriptorSets(VkDevice device, const VkDescriptorSetAllocateInfo *info,
                                               VkObject *out) {
    USED(AllocateDescriptorSets);
    (void)device;
    for (uint32_t i = 0; i < info->descriptorSetCount; ++i) {
        out[i] = new_handle();
    }
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkFreeDescriptorSets(VkDevice device, VkObject pool, uint32_t count,
                                           const VkObject *sets) {
    USED(FreeDescriptorSets);
    (void)device, (void)pool, (void)count, (void)sets;
    return VK_SUCCESS;
}

VKAPI void VKCALL vkUpdateDescriptorSets(VkDevice device, uint32_t writes, VkUnread write, uint32_t copies,
                                         VkUnread copy) {
    USED(UpdateDescriptorSets);
    (void)device, (void)writes, (void)write, (void)copies, (void)copy;
}

static VkResult pipelines(uint32_t count, VkObject *out) {
    for (uint32_t i = 0; i < count; ++i) {
        out[i] = new_handle();
    }
    InterlockedAdd64(&vk.pipelines, count);
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkCreateGraphicsPipelines(VkDevice device, VkObject cache, uint32_t count,
                                                VkUnread infos, VkAllocator a, VkObject *out) {
    USED(CreateGraphicsPipelines);
    (void)device, (void)cache, (void)infos, (void)a;
    return pipelines(count, out);
}

VKAPI VkResult VKCALL vkCreateComputePipelines(VkDevice device, VkObject cache, uint32_t count,
                                               VkUnread infos, VkAllocator a, VkObject *out) {
    USED(CreateComputePipelines);
    (void)device, (void)cache, (void)infos, (void)a;
    return pipelines(count, out);
}

VKAPI void VKCALL vkDestroyPipeline(VkDevice device, VkObject pipeline, VkAllocator a) {
    USED(DestroyPipeline);
    (void)device, (void)pipeline, (void)a;
}

/* An empty cache in the form every driver's begins with: its length, version 1, the maker, the device, its
 * number. */
VKAPI VkResult VKCALL vkGetPipelineCacheData(VkDevice device, VkObject cache, size_t *size, void *out) {
    USED(GetPipelineCacheData);
    (void)device, (void)cache;
    struct {
        uint32_t length, version, vendor, device;
        uint8_t uuid[16];
    } head = {sizeof(head), 1, VENDOR_NONE, 1, {0}};
    memcpy(head.uuid, cache_uuid, sizeof(cache_uuid));
    if (!out) {
        *size = sizeof(head);
        return VK_SUCCESS;
    }
    if (*size < sizeof(head)) {
        *size = 0;
        return VK_INCOMPLETE;
    }
    memcpy(out, &head, sizeof(head));
    *size = sizeof(head);
    return VK_SUCCESS;
}

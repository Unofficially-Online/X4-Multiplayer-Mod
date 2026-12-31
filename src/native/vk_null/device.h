/* The instance, the one device and its one queue, and what X4 may ask of them. */
VKAPI VkResult VKCALL vkEnumerateInstanceExtensionProperties(const char *layer, uint32_t *count,
                                                             VkExtensionProperties *out) {
    USED(EnumerateInstanceExtensionProperties);
    (void)layer;
    uint32_t have = sizeof(instance_extensions) / sizeof(instance_extensions[0]);
    return hand_out(instance_extensions, have, sizeof(instance_extensions[0]), count, out);
}

VKAPI VkResult VKCALL vkEnumerateInstanceLayerProperties(uint32_t *count, VkUnread out) {
    USED(EnumerateInstanceLayerProperties);
    (void)out;
    *count = 0;
    return VK_SUCCESS;
}

VKAPI VkResult VKCALL vkEnumerateDeviceExtensionProperties(VkPhysicalDevice card, const char *layer,
                                                           uint32_t *count, VkExtensionProperties *out) {
    USED(EnumerateDeviceExtensionProperties);
    (void)card, (void)layer;
    uint32_t have = sizeof(device_extensions) / sizeof(device_extensions[0]);
    return hand_out(device_extensions, have, sizeof(device_extensions[0]), count, out);
}

VKAPI VkResult VKCALL vkEnumerateDeviceLayerProperties(VkPhysicalDevice card, uint32_t *count, VkUnread out) {
    USED(EnumerateDeviceLayerProperties);
    (void)card, (void)out;
    *count = 0;
    return VK_SUCCESS;
}

static void say_list(const char *what, uint32_t count, const char *const *names) {
    for (uint32_t i = 0; i < count; ++i) {
        say("%s: %s", what, names[i]);
    }
}

VKAPI VkResult VKCALL vkCreateInstance(const VkInstanceCreateInfo *info, VkAllocator a, VkInstance *out) {
    USED(CreateInstance);
    (void)a;
    journal_begin();
    if (info->pApplicationInfo) {
        uint32_t v = info->pApplicationInfo->apiVersion;
        say("X4 asks for Vulkan %u.%u.%u", v >> 22 & 127, v >> 12 & 1023, v & 4095);
    }
    say_list("instance layer", info->enabledLayerCount, info->ppEnabledLayerNames);
    say_list("instance extension", info->enabledExtensionCount, info->ppEnabledExtensionNames);
    *out = &vk.instance;
    return VK_SUCCESS;
}

VKAPI void VKCALL vkDestroyInstance(VkInstance instance, VkAllocator a) {
    USED(DestroyInstance);
    (void)instance, (void)a;
}

VKAPI VkResult VKCALL vkEnumeratePhysicalDevices(VkInstance instance, uint32_t *count,
                                                 VkPhysicalDevice *out) {
    USED(EnumeratePhysicalDevices);
    (void)instance;
    VkPhysicalDevice card = &vk.card;
    return hand_out(&card, 1, sizeof(card), count, out);
}

VKAPI void VKCALL vkGetPhysicalDeviceProperties(VkPhysicalDevice card, VkPhysicalDeviceProperties *out) {
    USED(GetPhysicalDeviceProperties);
    (void)card;
    fill_properties(out);
}

VKAPI void VKCALL vkGetPhysicalDeviceProperties2(VkPhysicalDevice card, VkPhysicalDeviceProperties2 *out) {
    USED(GetPhysicalDeviceProperties2);
    (void)card;
    fill_properties(&out->properties);
    fill_chained_properties(out->pNext);
}

VKAPI void VKCALL vkGetPhysicalDeviceFeatures(VkPhysicalDevice card, VkPhysicalDeviceFeatures *out) {
    USED(GetPhysicalDeviceFeatures);
    (void)card;
    fill_features(out);
}

VKAPI void VKCALL vkGetPhysicalDeviceFeatures2(VkPhysicalDevice card, VkPhysicalDeviceFeatures2 *out) {
    USED(GetPhysicalDeviceFeatures2);
    (void)card;
    fill_features(&out->features);
    fill_chained_features(out->pNext);
}

VKAPI void VKCALL vkGetPhysicalDeviceMemoryProperties(VkPhysicalDevice card,
                                                      VkPhysicalDeviceMemoryProperties *out) {
    USED(GetPhysicalDeviceMemoryProperties);
    (void)card;
    fill_memory(out);
}

VKAPI void VKCALL vkGetPhysicalDeviceMemoryProperties2(VkPhysicalDevice card,
                                                       VkPhysicalDeviceMemoryProperties2 *out) {
    USED(GetPhysicalDeviceMemoryProperties2);
    (void)card;
    fill_memory(&out->memoryProperties);
    VkPhysicalDeviceMemoryBudgetProperties *budget = chained(out->pNext, VK_TYPE_MEMORY_BUDGET_PROPERTIES);
    if (budget) {
        fill_budget(budget);
    }
}

VKAPI void VKCALL vkGetPhysicalDeviceQueueFamilyProperties(VkPhysicalDevice card, uint32_t *count,
                                                           VkQueueFamilyProperties *out) {
    static const VkQueueFamilyProperties family = {7, 1, 64, {1, 1, 1}}; /* graphics, compute, transfer */
    USED(GetPhysicalDeviceQueueFamilyProperties);
    (void)card;
    hand_out(&family, 1, sizeof(family), count, out);
}

VKAPI VkResult VKCALL vkCreateDevice(VkPhysicalDevice card, const VkDeviceCreateInfo *info, VkAllocator a,
                                     VkDevice *out) {
    USED(CreateDevice);
    (void)card, (void)a;
    say_list("device extension", info->enabledExtensionCount, info->ppEnabledExtensionNames);
    for (int i = 0; info->pEnabledFeatures && i < VK_FEATURES; ++i) {
        if (info->pEnabledFeatures->on[i]) {
            say("device feature %d", i);
        }
    }
    for (const VkChain *c = info->head.pNext; c; c = c->pNext) {
        say("device settings of kind %d", c->sType);
    }
    *out = &vk.device;
    return VK_SUCCESS;
}

VKAPI void VKCALL vkDestroyDevice(VkDevice device, VkAllocator a) {
    USED(DestroyDevice);
    (void)device, (void)a;
}

VKAPI void VKCALL vkGetDeviceQueue(VkDevice device, uint32_t family, uint32_t index, VkQueue *out) {
    USED(GetDeviceQueue);
    (void)device, (void)family, (void)index;
    *out = &vk.queue;
}

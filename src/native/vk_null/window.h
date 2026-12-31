/* The window's surface and its swapchain: images nobody sees, handed out in turn. Two pictures are never
 * closer together than X4NULL_FPS allows (120 a second), so that a menu does not keep a processor
 * busy; a game's step is far slower than that and never waits here. */
#define FEWEST_IMAGES 2u
#define MOST_IMAGES 8u
#define LARGEST_EDGE 16384u
#define FORMAT_RGBA8 37
#define FORMAT_BGRA8 44
#define TRANSFORM_NONE 1
#define ALPHA_OPAQUE 1u
#define IMAGE_USES 159u /* transfer both ways, sampled, storage, colour, input */

typedef struct {
    HWND window;
    VkExtent2D last;
} surface;

typedef struct {
    uint32_t count;
    volatile LONG next;
    VkObject image[MOST_IMAGES];
} swapchain;

VKAPI VkResult VKCALL vkCreateWin32SurfaceKHR(VkInstance i, const VkWin32SurfaceCreateInfoKHR *info,
                                              VkAllocator a, VkObject *out) {
    USED(CreateWin32SurfaceKHR);
    (void)i, (void)a;
    VkResult result = make(sizeof(surface), out);
    if (result == VK_SUCCESS) {
        surface *s = object_of(*out);
        s->window = info->hwnd;
        s->last.width = 1280;
        s->last.height = 720;
    }
    return result;
}

VKAPI void VKCALL vkDestroySurfaceKHR(VkInstance instance, VkObject s, VkAllocator a) {
    USED(DestroySurfaceKHR);
    (void)instance, (void)a;
    free(object_of(s));
}

VKAPI VkResult VKCALL vkGetPhysicalDeviceSurfaceSupportKHR(VkPhysicalDevice card, uint32_t family, VkObject s,
                                                           VkBool32 *yes) {
    USED(GetPhysicalDeviceSurfaceSupportKHR);
    (void)card, (void)family, (void)s;
    *yes = 1;
    return VK_SUCCESS;
}

/* The window's inner size; a window without one (minimized) keeps its last. */
static VkExtent2D size_of(surface *s) {
    RECT r;
    if (GetClientRect(s->window, &r) && r.right > 0 && r.bottom > 0) {
        s->last.width = (uint32_t)r.right;
        s->last.height = (uint32_t)r.bottom;
    }
    return s->last;
}

static VkResult VKCALL vkGetPhysicalDeviceSurfaceCapabilitiesKHR(VkPhysicalDevice card, VkObject s,
                                                                 VkSurfaceCapabilitiesKHR *out) {
    USED(GetPhysicalDeviceSurfaceCapabilitiesKHR);
    (void)card;
    VkExtent2D size = size_of(object_of(s));
    memset(out, 0, sizeof(*out));
    out->minImageCount = FEWEST_IMAGES;
    out->maxImageCount = MOST_IMAGES;
    out->currentExtent = size;
    out->minImageExtent.width = out->minImageExtent.height = 1;
    out->maxImageExtent.width = out->maxImageExtent.height = LARGEST_EDGE;
    out->maxImageArrayLayers = 1;
    out->supportedTransforms = TRANSFORM_NONE;
    out->currentTransform = TRANSFORM_NONE;
    out->supportedCompositeAlpha = ALPHA_OPAQUE;
    out->supportedUsageFlags = IMAGE_USES;
    return VK_SUCCESS;
}

static VkResult VKCALL vkGetPhysicalDeviceSurfaceFormatsKHR(VkPhysicalDevice card, VkObject s,
                                                            uint32_t *count, VkSurfaceFormatKHR *out) {
    static const VkSurfaceFormatKHR formats[] = {{FORMAT_BGRA8, 0}, {FORMAT_RGBA8, 0}};
    USED(GetPhysicalDeviceSurfaceFormatsKHR);
    (void)card, (void)s;
    return hand_out(formats, 2, sizeof(formats[0]), count, out);
}

static VkResult VKCALL vkGetPhysicalDeviceSurfacePresentModesKHR(VkPhysicalDevice card, VkObject s,
                                                                 uint32_t *count, int32_t *out) {
    static const int32_t modes[] = {2, 3, 1, 0}; /* in order, in order but late, newest only, at once */
    USED(GetPhysicalDeviceSurfacePresentModesKHR);
    (void)card, (void)s;
    return hand_out(modes, 4, sizeof(modes[0]), count, out);
}

VKAPI VkResult VKCALL vkCreateSwapchainKHR(VkDevice device, const VkSwapchainCreateInfoKHR *info,
                                           VkAllocator a, VkObject *out) {
    USED(CreateSwapchainKHR);
    (void)device, (void)a;
    VkResult result = make(sizeof(swapchain), out);
    if (result != VK_SUCCESS) {
        return result;
    }
    swapchain *c = object_of(*out);
    c->count = info->minImageCount < FEWEST_IMAGES ? FEWEST_IMAGES : info->minImageCount;
    c->count = c->count > MOST_IMAGES ? MOST_IMAGES : c->count;
    for (uint32_t i = 0; i < c->count; ++i) {
        result = make(sizeof(sized), &c->image[i]);
        if (result != VK_SUCCESS) {
            return result;
        }
    }
    say("swapchain %u x %u, %u images, format %d, mode %d", info->imageExtent.width, info->imageExtent.height,
        c->count, info->imageFormat, info->presentMode);
    return VK_SUCCESS;
}

VKAPI void VKCALL vkDestroySwapchainKHR(VkDevice device, VkObject handle, VkAllocator a) {
    USED(DestroySwapchainKHR);
    (void)device, (void)a;
    swapchain *c = object_of(handle);
    for (uint32_t i = 0; c && i < c->count; ++i) {
        free(object_of(c->image[i]));
    }
    free(c);
}

VKAPI VkResult VKCALL vkGetSwapchainImagesKHR(VkDevice device, VkObject handle, uint32_t *count,
                                              VkObject *out) {
    USED(GetSwapchainImagesKHR);
    (void)device;
    const swapchain *c = object_of(handle);
    return hand_out(c->image, c->count, sizeof(c->image[0]), count, out);
}

VKAPI VkResult VKCALL vkAcquireNextImageKHR(VkDevice device, VkObject handle, uint64_t timeout, VkObject s,
                                            VkObject fence, uint32_t *index) {
    USED(AcquireNextImageKHR);
    (void)device, (void)timeout, (void)s;
    swapchain *c = object_of(handle);
    *index = (uint32_t)(InterlockedIncrement(&c->next) - 1) % c->count;
    if (fence) {
        InterlockedExchange64(&((moment *)object_of(fence))->done, ticks());
        wake_all();
    }
    InterlockedIncrement64(&vk.acquires);
    return VK_SUCCESS;
}

static void hold_the_rate(void) {
    int64_t now = ticks();
    if (vk.frame && now < vk.next_picture) {
        Sleep((DWORD)((vk.next_picture - now) * 1000 / journal.rate.QuadPart));
        now = ticks();
    }
    vk.next_picture = now + vk.frame;
}

VKAPI VkResult VKCALL vkQueuePresentKHR(VkQueue queue, const VkPresentInfoKHR *info) {
    USED(QueuePresentKHR);
    (void)queue;
    for (uint32_t i = 0; info->pResults && i < info->swapchainCount; ++i) {
        info->pResults[i] = VK_SUCCESS;
    }
    InterlockedIncrement64(&vk.presents);
    hold_the_rate();
    return VK_SUCCESS;
}

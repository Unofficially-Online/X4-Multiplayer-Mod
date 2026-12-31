/* Loads the vulkan-1.dll named on the command line and goes X4's way through it, without X4 and without a
 * window: every name X4 imports is there, the device is one X4 takes, a batch ends and sets its events,
 * memory holds. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../vulkan_abi.h"

typedef void(VKCALL *function)(void);
typedef function(VKCALL *ask)(VkInstance, const char *);
typedef VkResult(VKCALL *create)(VkDevice, VkUnread, VkAllocator, VkObject *);
typedef VkResult(VKCALL *ask_object)(VkDevice, VkObject);
typedef VkResult(VKCALL *wait_fences)(VkDevice, uint32_t, const VkObject *, VkBool32, uint64_t);
typedef DWORD(WINAPI *pad_call)(DWORD, VkUnread);
typedef VkResult(VKCALL *map_memory)(VkDevice, VkObject, VkDeviceSize, VkDeviceSize, VkFlags, char **);

static struct {
    HMODULE dll;
    ask by_name;
    int bad;
} test;

static void check(int good, const char *what) {
    printf("%s %s\n", good ? "ok  " : "BAD ", what);
    test.bad += !good;
}

static function exported(const char *name) {
    return (function)GetProcAddress(test.dll, name);
}

static function get(const char *name) {
    function call = exported(name);
    return call ? call : test.by_name(0, name);
}

#define CALL(result, name, ...) ((result(VKCALL *)(__VA_ARGS__))get(name))

static const char *const imported[] = {
#define EXPORTED(name) "vk" #name,
#define BY_NAME(name)
#include "../function_list.h"
};

static void check_names(void) {
    int missing = 0, count = sizeof(imported) / sizeof(imported[0]);
    for (int i = 0; i < count; ++i) {
        if (!exported(imported[i])) {
            printf("not exported: %s\n", imported[i]);
            missing++;
        }
    }
    printf("%d names\n", count);
    check(count == 112 && !missing, "every name X4 imports is exported");
    check(!test.by_name(0, "vkNoSuchFunction"), "an unknown name gives nothing");
    check(test.by_name(0, "vkGetPhysicalDeviceSurfaceCapabilitiesKHR") != 0, "a name asked for only");
}

static void check_device(void) {
    VkInstanceCreateInfo info = {.head.sType = 1};
    VkInstance instance = 0;
    VkPhysicalDevice card = 0;
    uint32_t count = 1;
    CALL(VkResult, "vkCreateInstance", const VkInstanceCreateInfo *, VkUnread, VkInstance *)(&info, 0,
                                                                                             &instance);
    CALL(VkResult, "vkEnumeratePhysicalDevices", VkInstance, uint32_t *, VkPhysicalDevice *)(instance, &count,
                                                                                             &card);
    check(instance && card && count == 1, "one instance, one device");
    VkFeatureRow indexing = {.head.sType = VK_TYPE_DESCRIPTOR_INDEXING_FEATURES};
    VkPhysicalDeviceFeatures2 features = {.pNext = &indexing.head};
    CALL(void, "vkGetPhysicalDeviceFeatures2", VkPhysicalDevice, VkPhysicalDeviceFeatures2 *)(card,
                                                                                              &features);
    check(indexing.on[0] && indexing.on[19] && !indexing.on[20], "twenty features of descriptor indexing");
    check(features.features.on[0] && !features.features.on[VK_FEATURE_SPARSE_FIRST], "features, none sparse");
    VkPhysicalDeviceProperties properties;
    CALL(void, "vkGetPhysicalDeviceProperties", VkPhysicalDevice, VkPhysicalDeviceProperties *)(card,
                                                                                                &properties);
    check(properties.limits.maxBoundDescriptorSets >= 6 && properties.apiVersion >= (1u << 22 | 2u << 12),
          "six descriptor sets, Vulkan 1.2");
    VkFormatProperties format;
    CALL(void, "vkGetPhysicalDeviceFormatProperties", VkPhysicalDevice, int32_t,
         VkFormatProperties *)(card, 145, &format);
    check(format.optimalTilingFeatures & 1, "textures of the last block format can be read");
}

static void check_batch(void) {
    VkObject pool, event, fence;
    VkCommandBuffer commands;
    VkFlagsCreateInfo flags = {{0}, 0};
    ((create)get("vkCreateCommandPool"))(0, &flags, 0, &pool);
    ((create)get("vkCreateEvent"))(0, &flags, 0, &event);
    ((create)get("vkCreateFence"))(0, &flags, 0, &fence);
    VkCommandBufferAllocateInfo want = {.commandPool = pool, .commandBufferCount = 1};
    CALL(VkResult, "vkAllocateCommandBuffers", VkUnread, VkUnread, VkCommandBuffer *)(0, &want, &commands);
    CALL(VkResult, "vkBeginCommandBuffer", VkCommandBuffer, VkUnread)(commands, 0);
    CALL(void, "vkCmdSetEvent", VkCommandBuffer, VkObject, VkFlags)(commands, event, 0);
    ask_object status = (ask_object)get("vkGetFenceStatus");
    ask_object event_status = (ask_object)get("vkGetEventStatus");
    wait_fences wait = (wait_fences)get("vkWaitForFences");
    check(status(0, fence) == VK_NOT_READY && event_status(0, event) == VK_EVENT_RESET,
          "nothing done before");
    check(wait(0, 1, &fence, 1, 1000000) == VK_TIMEOUT, "a wait of a millisecond ends");
    VkSubmitInfo batch = {.head.sType = 4, .commandBufferCount = 1, .pCommandBuffers = &commands};
    DWORD began = GetTickCount();
    CALL(VkResult, "vkQueueSubmit", VkUnread, uint32_t, VkUnread, VkObject)(0, 1, &batch, fence);
    while (status(0, fence) != VK_SUCCESS && GetTickCount() - began < 5000) {
        Sleep(1);
    }
    printf("asked, the batch took %lu ms\n", GetTickCount() - began);
    check(wait(0, 1, &fence, 1, UINT64_MAX) == VK_SUCCESS, "the batch ends");
    check(status(0, fence) == VK_SUCCESS && event_status(0, event) == VK_EVENT_SET,
          "its fence and event are set");
    CALL(VkResult, "vkResetFences", VkUnread, uint32_t, VkObject *)(0, 1, &fence);
    check(status(0, fence) == VK_NOT_READY, "a reset fence waits again");
    began = GetTickCount();
    CALL(VkResult, "vkQueueSubmit", VkUnread, uint32_t, VkUnread, VkObject)(0, 1, &batch, fence);
    check(wait(0, 1, &fence, 1, UINT64_MAX) == VK_SUCCESS && GetTickCount() - began < 100,
          "who waits does not wait long, late or not");
    check(status(0, fence) == VK_SUCCESS, "and then the fence is there for who asks");
    CALL(void, "vkDestroyCommandPool", VkUnread, VkObject, VkUnread)(0, pool, 0);
}

static void check_memory(void) {
    VkMemoryAllocateInfo want = {.allocationSize = 1 << 20, .memoryTypeIndex = 1};
    VkObject shared, card;
    char *bytes = 0;
    create allocate = (create)get("vkAllocateMemory");
    map_memory map = (map_memory)get("vkMapMemory");
    check(allocate(0, &want, 0, &shared) == VK_SUCCESS && map(0, shared, 16, 16, 0, &bytes) == VK_SUCCESS,
          "memory the processor writes");
    if (bytes) {
        memset(bytes, 7, 1024);
        check(bytes[1023] == 7, "it holds what is written");
    }
    want.memoryTypeIndex = 0;
    want.allocationSize = (VkDeviceSize)64 << 30;
    check(allocate(0, &want, 0, &card) == VK_SUCCESS, "64 GB of the card's own cost nothing");
    check(map(0, card, 0, 16, 0, &bytes) != VK_SUCCESS, "and cannot be written");
}

static void check_pads(const wchar_t *path) {
    HMODULE dll = LoadLibraryW(path);
    for (WORD number = 2; number <= 3; ++number) {
        pad_call call = dll ? (pad_call)(function)GetProcAddress(dll, MAKEINTRESOURCEA(number)) : 0;
        check(call && call(0, 0) == ERROR_DEVICE_NOT_CONNECTED, "a game pad function by its number: no pad");
    }
}

/* CHECK vulkan-1.dll [XINPUT1_3.dll] */
int wmain(int count, wchar_t **words) {
    setvbuf(stdout, 0, _IONBF, 0);
    test.dll = count >= 2 ? LoadLibraryW(words[1]) : 0;
    if (!test.dll) {
        printf("BAD  the library does not load: %lu\n", GetLastError());
        return 2;
    }
    test.by_name = (ask)exported("vkGetInstanceProcAddr");
    check_names();
    check_device();
    check_batch();
    check_memory();
    if (count > 2) {
        check_pads(words[2]);
    }
    Sleep(700); /* the journal's thread writes twice a second */
    printf("%s, %d bad\n", test.bad ? "RED" : "GREEN", test.bad);
    return test.bad != 0;
}

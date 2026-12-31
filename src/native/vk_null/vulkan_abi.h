/* The part of Vulkan's public C interface our stand-in answers, written out so that no header has to be
 * fetched. Sizes and places are held by the checks at the end; those marked X4 were also seen in X4's own
 * accesses. */
#include <stddef.h>
#include <stdint.h>

#define VKAPI __declspec(dllexport)
#define VKCALL __stdcall

typedef uint32_t VkBool32;
typedef uint32_t VkFlags;
typedef uint64_t VkDeviceSize;
typedef int32_t VkResult;
typedef uint64_t VkObject; /* every handle that is not dispatchable */

/* The dispatchable handles: pointers to objects whose first word belongs to whoever wraps them. */
typedef struct VkInstance_T *VkInstance;
typedef struct VkPhysicalDevice_T *VkPhysicalDevice;
typedef struct VkDevice_T *VkDevice;
typedef struct VkQueue_T *VkQueue;
typedef struct VkCommandBuffer_T *VkCommandBuffer;
typedef const struct VkAllocationCallbacks *VkAllocator; /* X4's own allocation: never used */
typedef const void *VkUnread; /* an argument nobody here looks into */

enum {
    VK_SUCCESS = 0,
    VK_NOT_READY = 1,
    VK_TIMEOUT = 2,
    VK_EVENT_SET = 3,
    VK_EVENT_RESET = 4,
    VK_INCOMPLETE = 5,
    VK_ERROR_OUT_OF_HOST_MEMORY = -1,
    VK_ERROR_MEMORY_MAP_FAILED = -5,
    VK_ERROR_LAYER_NOT_PRESENT = -6
};

enum {
    VK_TYPE_VULKAN_1_1_FEATURES = 49,
    VK_TYPE_VULKAN_1_1_PROPERTIES = 50,
    VK_TYPE_VULKAN_1_2_FEATURES = 51,
    VK_TYPE_VULKAN_1_2_PROPERTIES = 52,
    VK_TYPE_SHADER_FLOAT16_INT8_FEATURES = 1000082000,
    VK_TYPE_16BIT_STORAGE_FEATURES = 1000083000,
    VK_TYPE_MEMORY_DEDICATED_REQUIREMENTS = 1000127000,
    VK_TYPE_DESCRIPTOR_INDEXING_FEATURES = 1000161001,
    VK_TYPE_DESCRIPTOR_INDEXING_PROPERTIES = 1000161002,
    VK_TYPE_TIMELINE_SEMAPHORE_FEATURES = 1000207000,
    VK_TYPE_SEMAPHORE_TYPE_CREATE_INFO = 1000207002,
    VK_TYPE_TIMELINE_SEMAPHORE_SUBMIT_INFO = 1000207003,
    VK_TYPE_SUBGROUP_SIZE_CONTROL_PROPERTIES = 1000225000,
    VK_TYPE_MEMORY_BUDGET_PROPERTIES = 1000237000,
    VK_TYPE_MEMORY_PRIORITY_FEATURES = 1000238000
};

/* The head every chained struct begins with. */
typedef struct VkChain {
    int32_t sType;
    struct VkChain *pNext;
} VkChain;

typedef struct VkExtent2D {
    uint32_t width, height;
} VkExtent2D;

typedef struct VkExtensionProperties {
    char extensionName[256];
    uint32_t specVersion;
} VkExtensionProperties;

typedef struct VkPhysicalDeviceLimits {
    uint32_t maxImageDimension1D, maxImageDimension2D, maxImageDimension3D, maxImageDimensionCube;
    uint32_t maxImageArrayLayers, maxTexelBufferElements, maxUniformBufferRange, maxStorageBufferRange;
    uint32_t maxPushConstantsSize, maxMemoryAllocationCount, maxSamplerAllocationCount;
    VkDeviceSize bufferImageGranularity, sparseAddressSpaceSize;
    uint32_t maxBoundDescriptorSets;
    uint32_t maxPerStageDescriptorSamplers, maxPerStageDescriptorUniformBuffers;
    uint32_t maxPerStageDescriptorStorageBuffers, maxPerStageDescriptorSampledImages;
    uint32_t maxPerStageDescriptorStorageImages, maxPerStageDescriptorInputAttachments;
    uint32_t maxPerStageResources;
    uint32_t maxDescriptorSetSamplers, maxDescriptorSetUniformBuffers, maxDescriptorSetUniformBuffersDynamic;
    uint32_t maxDescriptorSetStorageBuffers, maxDescriptorSetStorageBuffersDynamic;
    uint32_t maxDescriptorSetSampledImages, maxDescriptorSetStorageImages, maxDescriptorSetInputAttachments;
    uint32_t maxVertexInputAttributes, maxVertexInputBindings, maxVertexInputAttributeOffset;
    uint32_t maxVertexInputBindingStride, maxVertexOutputComponents;
    uint32_t maxTessellationGenerationLevel, maxTessellationPatchSize;
    uint32_t maxTessellationControlPerVertexInputComponents, maxTessellationControlPerVertexOutputComponents;
    uint32_t maxTessellationControlPerPatchOutputComponents, maxTessellationControlTotalOutputComponents;
    uint32_t maxTessellationEvaluationInputComponents, maxTessellationEvaluationOutputComponents;
    uint32_t maxGeometryShaderInvocations, maxGeometryInputComponents, maxGeometryOutputComponents;
    uint32_t maxGeometryOutputVertices, maxGeometryTotalOutputComponents;
    uint32_t maxFragmentInputComponents, maxFragmentOutputAttachments, maxFragmentDualSrcAttachments;
    uint32_t maxFragmentCombinedOutputResources;
    uint32_t maxComputeSharedMemorySize, maxComputeWorkGroupCount[3], maxComputeWorkGroupInvocations;
    uint32_t maxComputeWorkGroupSize[3];
    uint32_t subPixelPrecisionBits, subTexelPrecisionBits, mipmapPrecisionBits;
    uint32_t maxDrawIndexedIndexValue, maxDrawIndirectCount;
    float maxSamplerLodBias, maxSamplerAnisotropy;
    uint32_t maxViewports, maxViewportDimensions[2];
    float viewportBoundsRange[2];
    uint32_t viewportSubPixelBits;
    size_t minMemoryMapAlignment;
    VkDeviceSize minTexelBufferOffsetAlignment, minUniformBufferOffsetAlignment;
    VkDeviceSize minStorageBufferOffsetAlignment;
    int32_t minTexelOffset;
    uint32_t maxTexelOffset;
    int32_t minTexelGatherOffset;
    uint32_t maxTexelGatherOffset;
    float minInterpolationOffset, maxInterpolationOffset;
    uint32_t subPixelInterpolationOffsetBits;
    uint32_t maxFramebufferWidth, maxFramebufferHeight, maxFramebufferLayers;
    VkFlags framebufferColorSampleCounts, framebufferDepthSampleCounts, framebufferStencilSampleCounts;
    VkFlags framebufferNoAttachmentsSampleCounts;
    uint32_t maxColorAttachments;
    VkFlags sampledImageColorSampleCounts, sampledImageIntegerSampleCounts, sampledImageDepthSampleCounts;
    VkFlags sampledImageStencilSampleCounts, storageImageSampleCounts;
    uint32_t maxSampleMaskWords;
    VkBool32 timestampComputeAndGraphics;
    float timestampPeriod;
    uint32_t maxClipDistances, maxCullDistances, maxCombinedClipAndCullDistances;
    uint32_t discreteQueuePriorities;
    float pointSizeRange[2], lineWidthRange[2], pointSizeGranularity, lineWidthGranularity;
    VkBool32 strictLines, standardSampleLocations;
    VkDeviceSize optimalBufferCopyOffsetAlignment, optimalBufferCopyRowPitchAlignment, nonCoherentAtomSize;
} VkPhysicalDeviceLimits;

typedef struct VkPhysicalDeviceProperties {
    uint32_t apiVersion, driverVersion, vendorID, deviceID;
    int32_t deviceType;
    char deviceName[256];
    uint8_t pipelineCacheUUID[16];
    VkPhysicalDeviceLimits limits;
    VkBool32 sparseProperties[5];
} VkPhysicalDeviceProperties;

typedef struct VkPhysicalDeviceProperties2 {
    int32_t sType;
    VkChain *pNext;
    VkPhysicalDeviceProperties properties;
} VkPhysicalDeviceProperties2;

enum {
    VK_FEATURE_COMPRESSION_ETC2 = 20,
    VK_FEATURE_COMPRESSION_ASTC = 21,
    VK_FEATURE_SPARSE_FIRST = 44,
    VK_FEATURE_SPARSE_LAST = 52,
    VK_FEATURES = 55
};

typedef struct VkPhysicalDeviceFeatures {
    VkBool32 on[VK_FEATURES];
} VkPhysicalDeviceFeatures;

typedef struct VkPhysicalDeviceFeatures2 {
    int32_t sType;
    VkChain *pNext;
    VkPhysicalDeviceFeatures features;
} VkPhysicalDeviceFeatures2;

/* Every chained feature struct is a head and a row of booleans. */
typedef struct VkFeatureRow {
    VkChain head;
    VkBool32 on[64];
} VkFeatureRow;

typedef struct VkPhysicalDeviceVulkan11Properties {
    VkChain head;
    uint8_t deviceUUID[16], driverUUID[16], deviceLUID[8];
    uint32_t deviceNodeMask;
    VkBool32 deviceLUIDValid;
    uint32_t subgroupSize;
    VkFlags subgroupSupportedStages, subgroupSupportedOperations;
    VkBool32 subgroupQuadOperationsInAllStages;
    int32_t pointClippingBehavior;
    uint32_t maxMultiviewViewCount, maxMultiviewInstanceIndex;
    VkBool32 protectedNoFault;
    uint32_t maxPerSetDescriptors;
    VkDeviceSize maxMemoryAllocationSize;
} VkPhysicalDeviceVulkan11Properties;

typedef struct VkPhysicalDeviceDescriptorIndexingProperties {
    VkChain head;
    uint32_t maxUpdateAfterBindDescriptorsInAllPools;
    VkBool32 native[7]; /* five kinds indexed natively, robust access, quad divergent level of detail */
    uint32_t limits[15]; /* seven a stage, eight a set */
} VkPhysicalDeviceDescriptorIndexingProperties;

typedef struct VkPhysicalDeviceSubgroupSizeControlProperties {
    VkChain head;
    uint32_t minSubgroupSize, maxSubgroupSize, maxComputeWorkgroupSubgroups;
    VkFlags requiredSubgroupSizeStages;
} VkPhysicalDeviceSubgroupSizeControlProperties;

typedef struct VkMemoryType {
    VkFlags propertyFlags;
    uint32_t heapIndex;
} VkMemoryType;

typedef struct VkMemoryHeap {
    VkDeviceSize size;
    VkFlags flags;
} VkMemoryHeap;

typedef struct VkPhysicalDeviceMemoryProperties {
    uint32_t memoryTypeCount;
    VkMemoryType memoryTypes[32];
    uint32_t memoryHeapCount;
    VkMemoryHeap memoryHeaps[16];
} VkPhysicalDeviceMemoryProperties;

typedef struct VkPhysicalDeviceMemoryProperties2 {
    int32_t sType;
    VkChain *pNext;
    VkPhysicalDeviceMemoryProperties memoryProperties;
} VkPhysicalDeviceMemoryProperties2;

typedef struct VkPhysicalDeviceMemoryBudgetProperties {
    VkChain head;
    VkDeviceSize heapBudget[16], heapUsage[16];
} VkPhysicalDeviceMemoryBudgetProperties;

typedef struct VkQueueFamilyProperties {
    VkFlags queueFlags;
    uint32_t queueCount, timestampValidBits, minImageTransferGranularity[3];
} VkQueueFamilyProperties;

typedef struct VkFormatProperties {
    VkFlags linearTilingFeatures, optimalTilingFeatures, bufferFeatures;
} VkFormatProperties;

typedef struct VkApplicationInfo {
    VkChain head;
    const char *pApplicationName;
    uint32_t applicationVersion;
    const char *pEngineName;
    uint32_t engineVersion, apiVersion;
} VkApplicationInfo;

typedef struct VkInstanceCreateInfo {
    VkChain head;
    VkFlags flags;
    const VkApplicationInfo *pApplicationInfo;
    uint32_t enabledLayerCount;
    const char *const *ppEnabledLayerNames;
    uint32_t enabledExtensionCount;
    const char *const *ppEnabledExtensionNames;
} VkInstanceCreateInfo;

typedef struct VkDeviceCreateInfo {
    VkChain head;
    VkFlags flags;
    uint32_t queueCreateInfoCount;
    VkUnread pQueueCreateInfos;
    uint32_t enabledLayerCount;
    const char *const *ppEnabledLayerNames;
    uint32_t enabledExtensionCount;
    const char *const *ppEnabledExtensionNames;
    const VkPhysicalDeviceFeatures *pEnabledFeatures;
} VkDeviceCreateInfo;

typedef struct VkMemoryAllocateInfo {
    VkChain head;
    VkDeviceSize allocationSize;
    uint32_t memoryTypeIndex;
} VkMemoryAllocateInfo;

typedef struct VkMemoryRequirements {
    VkDeviceSize size, alignment;
    uint32_t memoryTypeBits;
} VkMemoryRequirements;

typedef struct VkMemoryRequirements2 {
    VkChain head;
    VkMemoryRequirements memoryRequirements;
} VkMemoryRequirements2;

typedef struct VkBufferMemoryRequirementsInfo2 {
    VkChain head;
    VkObject buffer;
} VkBufferMemoryRequirementsInfo2;

typedef struct VkBufferCreateInfo {
    VkChain head;
    VkFlags flags;
    VkDeviceSize size;
    VkFlags usage;
    int32_t sharingMode;
    uint32_t queueFamilyIndexCount;
    const uint32_t *pQueueFamilyIndices;
} VkBufferCreateInfo;

typedef struct VkImageCreateInfo {
    VkChain head;
    VkFlags flags;
    int32_t imageType, format;
    uint32_t width, height, depth, mipLevels, arrayLayers;
    int32_t samples, tiling;
    VkFlags usage;
    int32_t sharingMode;
    uint32_t queueFamilyIndexCount;
    const uint32_t *pQueueFamilyIndices;
    int32_t initialLayout;
} VkImageCreateInfo;

typedef struct VkFlagsCreateInfo { /* fences, semaphores, events, pools: a head and flags */
    VkChain head;
    VkFlags flags;
} VkFlagsCreateInfo;

typedef struct VkSemaphoreTypeCreateInfo {
    VkChain head;
    int32_t semaphoreType;
    uint64_t initialValue;
} VkSemaphoreTypeCreateInfo;

typedef struct VkSemaphoreWaitInfo {
    VkChain head;
    VkFlags flags;
    uint32_t semaphoreCount;
    const VkObject *pSemaphores;
    const uint64_t *pValues;
} VkSemaphoreWaitInfo;

typedef struct VkTimelineSemaphoreSubmitInfo {
    VkChain head;
    uint32_t waitSemaphoreValueCount;
    const uint64_t *pWaitSemaphoreValues;
    uint32_t signalSemaphoreValueCount;
    const uint64_t *pSignalSemaphoreValues;
} VkTimelineSemaphoreSubmitInfo;

typedef struct VkSubmitInfo {
    VkChain head;
    uint32_t waitSemaphoreCount;
    const VkObject *pWaitSemaphores;
    const VkFlags *pWaitDstStageMask;
    uint32_t commandBufferCount;
    const VkCommandBuffer *pCommandBuffers;
    uint32_t signalSemaphoreCount;
    const VkObject *pSignalSemaphores;
} VkSubmitInfo;

typedef struct VkCommandBufferAllocateInfo {
    VkChain head;
    VkObject commandPool;
    int32_t level;
    uint32_t commandBufferCount;
} VkCommandBufferAllocateInfo;

typedef struct VkDescriptorSetAllocateInfo {
    VkChain head;
    VkObject descriptorPool;
    uint32_t descriptorSetCount;
    const VkObject *pSetLayouts;
} VkDescriptorSetAllocateInfo;

typedef struct VkWin32SurfaceCreateInfoKHR {
    VkChain head;
    VkFlags flags;
    HINSTANCE hinstance;
    HWND hwnd;
} VkWin32SurfaceCreateInfoKHR;

typedef struct VkSurfaceCapabilitiesKHR {
    uint32_t minImageCount, maxImageCount;
    VkExtent2D currentExtent, minImageExtent, maxImageExtent;
    uint32_t maxImageArrayLayers;
    VkFlags supportedTransforms;
    int32_t currentTransform;
    VkFlags supportedCompositeAlpha, supportedUsageFlags;
} VkSurfaceCapabilitiesKHR;

typedef struct VkSurfaceFormatKHR {
    int32_t format, colorSpace;
} VkSurfaceFormatKHR;

typedef struct VkSwapchainCreateInfoKHR {
    VkChain head;
    VkFlags flags;
    VkObject surface;
    uint32_t minImageCount;
    int32_t imageFormat, imageColorSpace;
    VkExtent2D imageExtent;
    uint32_t imageArrayLayers;
    VkFlags imageUsage;
    int32_t imageSharingMode;
    uint32_t queueFamilyIndexCount;
    const uint32_t *pQueueFamilyIndices;
    int32_t preTransform, compositeAlpha, presentMode;
    VkBool32 clipped;
    VkObject oldSwapchain;
} VkSwapchainCreateInfoKHR;

typedef struct VkPresentInfoKHR {
    VkChain head;
    uint32_t waitSemaphoreCount;
    const VkObject *pWaitSemaphores;
    uint32_t swapchainCount;
    const VkObject *pSwapchains;
    const uint32_t *pImageIndices;
    VkResult *pResults;
} VkPresentInfoKHR;

#define VK_SIZE(type, bytes) _Static_assert(sizeof(type) == (bytes), #type " has another size")
#define VK_PLACE(type, field, bytes) _Static_assert(offsetof(type, field) == (bytes), #type "." #field)

VK_SIZE(VkChain, 16);
VK_SIZE(VkExtensionProperties, 260); /* X4 */
VK_SIZE(VkPhysicalDeviceLimits, 504);
VK_SIZE(VkPhysicalDeviceProperties, 824); /* X4: the features lie behind it */
VK_PLACE(VkPhysicalDeviceProperties, limits, 296);
VK_PLACE(VkPhysicalDeviceLimits, maxBoundDescriptorSets, 64); /* X4 */
VK_PLACE(VkPhysicalDeviceLimits, framebufferColorSampleCounts, 376); /* X4 */
VK_PLACE(VkPhysicalDeviceLimits, framebufferDepthSampleCounts, 380); /* X4 */
VK_PLACE(VkPhysicalDeviceLimits, sampledImageColorSampleCounts, 396); /* X4 */
VK_PLACE(VkPhysicalDeviceLimits, sampledImageDepthSampleCounts, 404); /* X4 */
VK_SIZE(VkPhysicalDeviceProperties2, 840); /* X4 */
VK_SIZE(VkPhysicalDeviceFeatures2, 240); /* X4 */
VK_SIZE(VkPhysicalDeviceVulkan11Properties, 112);
VK_SIZE(VkPhysicalDeviceDescriptorIndexingProperties, 112); /* X4 */
VK_SIZE(VkPhysicalDeviceMemoryProperties, 520);
VK_PLACE(VkPhysicalDeviceMemoryProperties, memoryHeapCount, 260); /* X4 */
VK_SIZE(VkPhysicalDeviceMemoryProperties2, 536); /* X4 */
VK_SIZE(VkPhysicalDeviceMemoryBudgetProperties, 272); /* X4 */
VK_SIZE(VkQueueFamilyProperties, 24); /* X4 */
VK_SIZE(VkApplicationInfo, 48);
VK_SIZE(VkInstanceCreateInfo, 64);
VK_SIZE(VkDeviceCreateInfo, 72);
VK_SIZE(VkMemoryAllocateInfo, 32);
VK_SIZE(VkMemoryRequirements, 24);
VK_SIZE(VkBufferCreateInfo, 56);
VK_SIZE(VkImageCreateInfo, 88);
VK_SIZE(VkSemaphoreTypeCreateInfo, 32);
VK_SIZE(VkSemaphoreWaitInfo, 40);
VK_SIZE(VkTimelineSemaphoreSubmitInfo, 48);
VK_SIZE(VkSubmitInfo, 72);
VK_SIZE(VkCommandBufferAllocateInfo, 32);
VK_SIZE(VkDescriptorSetAllocateInfo, 40);
VK_SIZE(VkWin32SurfaceCreateInfoKHR, 40);
VK_SIZE(VkSurfaceCapabilitiesKHR, 52);
VK_PLACE(VkSurfaceCapabilitiesKHR, supportedTransforms, 36); /* X4 */
VK_PLACE(VkSurfaceCapabilitiesKHR, supportedUsageFlags, 48); /* X4 */
VK_SIZE(VkSwapchainCreateInfoKHR, 104); /* X4 */
VK_SIZE(VkPresentInfoKHR, 64);

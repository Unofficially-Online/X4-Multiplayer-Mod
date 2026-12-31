/* What the device says of itself: one honest software device, with the room and the features of an
 * ordinary card. */
#define DEVICE_NAME "X4 Online null device (draws nothing)"
#define VENDOR_NONE 131071u /* no card maker's number: X4 has ways of its own for AMD, NVIDIA and Intel */
#define DEVICE_TYPE_CPU 4
#define API_1_2 (1u << 22 | 2u << 12)
#define DRIVER_VERSION 1u
#define PLENTY 1048576u
#define SAMPLES_1_TO_8 15u
#define COMPUTE_STAGE 32u
#define ALL_STAGES 63u
#define CARD_SHARE_PERCENT 90

static const uint8_t cache_uuid[16] = "x4mp-vk-null-1";

static const VkExtensionProperties instance_extensions[] = {
        {"VK_KHR_surface", 25},
        {"VK_KHR_win32_surface", 6},
        {"VK_KHR_get_physical_device_properties2", 2},
};

static const VkExtensionProperties device_extensions[] = {
        {"VK_KHR_swapchain", 70},           {"VK_KHR_get_memory_requirements2", 1},
        {"VK_KHR_dedicated_allocation", 3}, {"VK_EXT_descriptor_indexing", 2},
        {"VK_EXT_memory_budget", 1},
};

static void fill_limits(VkPhysicalDeviceLimits *l) {
    uint32_t *descriptors = &l->maxPerStageDescriptorSamplers;
    l->maxImageDimension1D = l->maxImageDimension2D = l->maxImageDimensionCube = 16384;
    l->maxImageDimension3D = l->maxImageArrayLayers = 2048;
    l->maxTexelBufferElements = 1u << 27;
    l->maxUniformBufferRange = 65536;
    l->maxStorageBufferRange = UINT32_MAX;
    l->maxPushConstantsSize = 256;
    l->maxMemoryAllocationCount = UINT32_MAX;
    l->maxSamplerAllocationCount = 65536;
    l->bufferImageGranularity = 1;
    l->maxBoundDescriptorSets = 8;
    for (int i = 0; i < 15; ++i) { /* seven a stage, eight a set */
        descriptors[i] = PLENTY;
    }
    l->maxVertexInputAttributes = l->maxVertexInputBindings = 32;
    l->maxVertexInputAttributeOffset = 2047;
    l->maxVertexInputBindingStride = 2048;
    l->maxVertexOutputComponents = 128;
    l->maxTessellationGenerationLevel = 64;
    l->maxTessellationPatchSize = 32;
    l->maxTessellationControlPerVertexInputComponents = l->maxTessellationControlPerVertexOutputComponents =
            128;
    l->maxTessellationControlPerPatchOutputComponents = 120;
    l->maxTessellationControlTotalOutputComponents = 4096;
    l->maxTessellationEvaluationInputComponents = l->maxTessellationEvaluationOutputComponents = 128;
    l->maxGeometryShaderInvocations = 32;
    l->maxGeometryInputComponents = l->maxGeometryOutputComponents = 128;
    l->maxGeometryOutputVertices = l->maxGeometryTotalOutputComponents = 1024;
    l->maxFragmentInputComponents = 128;
    l->maxFragmentOutputAttachments = l->maxColorAttachments = 8;
    l->maxFragmentDualSrcAttachments = 1;
    l->maxFragmentCombinedOutputResources = PLENTY;
}

static void fill_more_limits(VkPhysicalDeviceLimits *l) {
    l->maxComputeSharedMemorySize = 32768;
    l->maxComputeWorkGroupInvocations = 1024;
    for (int i = 0; i < 3; ++i) {
        l->maxComputeWorkGroupCount[i] = 65535;
        l->maxComputeWorkGroupSize[i] = 1024;
    }
    l->subPixelPrecisionBits = l->subTexelPrecisionBits = l->mipmapPrecisionBits = 8;
    l->maxDrawIndexedIndexValue = l->maxDrawIndirectCount = UINT32_MAX;
    l->maxSamplerLodBias = 15;
    l->maxSamplerAnisotropy = 16;
    l->maxViewports = 16;
    l->maxViewportDimensions[0] = l->maxViewportDimensions[1] = 16384;
    l->viewportBoundsRange[0] = -32768;
    l->viewportBoundsRange[1] = 32767;
    l->viewportSubPixelBits = 8;
    l->minMemoryMapAlignment = 4096;
    l->minTexelBufferOffsetAlignment = l->minStorageBufferOffsetAlignment = 16;
    l->minUniformBufferOffsetAlignment = 64;
    l->minTexelOffset = l->minTexelGatherOffset = -8;
    l->maxTexelOffset = l->maxTexelGatherOffset = 7;
    l->minInterpolationOffset = -0.5f;
    l->maxInterpolationOffset = 0.4375f;
    l->subPixelInterpolationOffsetBits = 4;
    l->maxFramebufferWidth = l->maxFramebufferHeight = 16384;
    l->maxFramebufferLayers = 2048;
    l->framebufferColorSampleCounts = l->framebufferDepthSampleCounts = SAMPLES_1_TO_8;
    l->framebufferStencilSampleCounts = l->framebufferNoAttachmentsSampleCounts = SAMPLES_1_TO_8;
    l->sampledImageColorSampleCounts = l->sampledImageIntegerSampleCounts = SAMPLES_1_TO_8;
    l->sampledImageDepthSampleCounts = l->sampledImageStencilSampleCounts = SAMPLES_1_TO_8;
    l->storageImageSampleCounts = l->maxSampleMaskWords = 1;
    l->timestampComputeAndGraphics = 1;
    l->timestampPeriod = 1;
    l->maxClipDistances = l->maxCullDistances = l->maxCombinedClipAndCullDistances = 8;
    l->discreteQueuePriorities = 2;
    l->pointSizeRange[0] = l->lineWidthRange[0] = l->lineWidthRange[1] = 1;
    l->pointSizeRange[1] = 64;
    l->pointSizeGranularity = 1;
    l->strictLines = l->standardSampleLocations = 1;
    l->optimalBufferCopyOffsetAlignment = l->optimalBufferCopyRowPitchAlignment = 1;
    l->nonCoherentAtomSize = 64;
}

static void fill_properties(VkPhysicalDeviceProperties *p) {
    memset(p, 0, sizeof(*p));
    p->apiVersion = API_1_2;
    p->driverVersion = DRIVER_VERSION;
    p->vendorID = VENDOR_NONE;
    p->deviceID = 1;
    p->deviceType = DEVICE_TYPE_CPU;
    memcpy(p->deviceName, DEVICE_NAME, sizeof(DEVICE_NAME));
    memcpy(p->pipelineCacheUUID, cache_uuid, sizeof(cache_uuid));
    fill_limits(&p->limits);
    fill_more_limits(&p->limits);
}

static void fill_features(VkPhysicalDeviceFeatures *f) {
    for (int i = 0; i < VK_FEATURES; ++i) {
        int sparse = i >= VK_FEATURE_SPARSE_FIRST && i <= VK_FEATURE_SPARSE_LAST;
        f->on[i] = !sparse && i != VK_FEATURE_COMPRESSION_ETC2 && i != VK_FEATURE_COMPRESSION_ASTC;
    }
}

static void fill_11(VkPhysicalDeviceVulkan11Properties *p) {
    memcpy(p->deviceUUID, cache_uuid, sizeof(cache_uuid));
    memcpy(p->driverUUID, cache_uuid, sizeof(cache_uuid));
    memset(p->deviceLUID, 0, sizeof(p->deviceLUID));
    p->deviceNodeMask = 0;
    p->deviceLUIDValid = 0;
    p->subgroupSize = 32;
    p->subgroupSupportedStages = ALL_STAGES;
    p->subgroupSupportedOperations = 255;
    p->subgroupQuadOperationsInAllStages = 1;
    p->pointClippingBehavior = 0;
    p->maxMultiviewViewCount = 6;
    p->maxMultiviewInstanceIndex = INT32_MAX;
    p->protectedNoFault = 0;
    p->maxPerSetDescriptors = PLENTY;
    p->maxMemoryAllocationSize = (VkDeviceSize)1 << 32;
}

/* A chained struct seen as the kind its sType names. */
static void *as_itself(VkChain *chain) {
    return chain;
}

static void fill_chained_properties(VkChain *chain) {
    for (; chain; chain = chain->pNext) {
        if (chain->sType == VK_TYPE_VULKAN_1_1_PROPERTIES) {
            fill_11((VkPhysicalDeviceVulkan11Properties *)chain);
        } else if (chain->sType == VK_TYPE_DESCRIPTOR_INDEXING_PROPERTIES) {
            VkPhysicalDeviceDescriptorIndexingProperties *p = as_itself(chain);
            p->maxUpdateAfterBindDescriptorsInAllPools = PLENTY;
            for (int i = 0; i < 7; ++i) {
                p->native[i] = 1;
            }
            for (int i = 0; i < 15; ++i) {
                p->limits[i] = PLENTY;
            }
        } else if (chain->sType == VK_TYPE_SUBGROUP_SIZE_CONTROL_PROPERTIES) {
            VkPhysicalDeviceSubgroupSizeControlProperties *p = as_itself(chain);
            p->minSubgroupSize = p->maxSubgroupSize = 32;
            p->maxComputeWorkgroupSubgroups = 64;
            p->requiredSubgroupSizeStages = COMPUTE_STAGE;
        } else {
            say("device properties of a kind we do not answer: %d", chain->sType);
        }
    }
}

/* How many booleans a chained feature struct holds; 0: a kind we leave as X4 made it (all off). */
static int feature_rows(int32_t type) {
    switch (type) {
        case VK_TYPE_DESCRIPTOR_INDEXING_FEATURES:
            return 20;
        case VK_TYPE_16BIT_STORAGE_FEATURES:
            return 4;
        case VK_TYPE_SHADER_FLOAT16_INT8_FEATURES:
            return 2;
        case VK_TYPE_MEMORY_PRIORITY_FEATURES:
        case VK_TYPE_TIMELINE_SEMAPHORE_FEATURES:
            return 1;
        default:
            return 0;
    }
}

static void fill_chained_features(VkChain *chain) {
    for (; chain; chain = chain->pNext) {
        int rows = feature_rows(chain->sType);
        for (int i = 0; i < rows; ++i) {
            ((VkFeatureRow *)chain)->on[i] = 1;
        }
        if (!rows) {
            say("device features of a kind we do not answer (left off): %d", chain->sType);
        }
    }
}

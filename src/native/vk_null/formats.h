/* The core formats: bytes of a block, its edge, and what an ordinary card does with it. */
#define SAMPLED 1u
#define STORAGE (1u << 1)
#define STORAGE_ATOMIC (1u << 2)
#define TEXEL_BUFFER (7u << 3) /* uniform, storage, storage with atomics */
#define VERTEX_BUFFER (1u << 6)
#define COLOR_AND_BLEND (3u << 7)
#define DEPTH_STENCIL (1u << 9)
#define BLIT_FROM (1u << 10)
#define BLIT_TO (1u << 11)
#define LINEAR_FILTER (1u << 12)
#define TRANSFER (3u << 14)
#define MIN_MAX_FILTER (1u << 16)
#define FORMAT_LAST 146 /* the last block-compressed one a desktop card reads */

typedef enum {
    COLOR,
    THREE_PARTS, /* 24, 48 and 96 bits a point: no card reads pictures of these */
    DEPTH,
    BLOCKS
} format_kind;

typedef struct {
    uint8_t last, bytes, kind;
} format_row;

/* Rows of formats of one size, each up to and with `last`, in Vulkan's order. */
static const format_row format_rows[] = {
        {1, 1, COLOR},          {8, 2, COLOR},          {15, 1, COLOR},        {22, 2, COLOR},
        {36, 3, THREE_PARTS},   {69, 4, COLOR},         {76, 2, COLOR},        {83, 4, COLOR},
        {90, 6, THREE_PARTS},   {97, 8, COLOR},         {100, 4, COLOR},       {103, 8, COLOR},
        {106, 12, THREE_PARTS}, {109, 16, COLOR},       {112, 8, THREE_PARTS}, {115, 16, THREE_PARTS},
        {118, 24, THREE_PARTS}, {121, 32, THREE_PARTS}, {123, 4, COLOR},       {124, 2, DEPTH},
        {126, 4, DEPTH},        {127, 1, DEPTH},        {129, 4, DEPTH},       {130, 8, DEPTH},
        {134, 8, BLOCKS},       {138, 16, BLOCKS},      {140, 8, BLOCKS},      {146, 16, BLOCKS},
};

static const format_row *format_of(int32_t format) {
    if (format <= 0 || format > FORMAT_LAST) {
        return 0;
    }
    const format_row *row = format_rows;
    while (row->last < format) {
        row++;
    }
    return row;
}

static uint32_t image_features(const format_row *row) {
    switch (row->kind) {
        case COLOR:
            return SAMPLED | STORAGE | STORAGE_ATOMIC | COLOR_AND_BLEND | BLIT_FROM | BLIT_TO |
                   LINEAR_FILTER | TRANSFER | MIN_MAX_FILTER;
        case DEPTH:
            return SAMPLED | DEPTH_STENCIL | BLIT_FROM | BLIT_TO | LINEAR_FILTER | TRANSFER | MIN_MAX_FILTER;
        case BLOCKS:
            return SAMPLED | BLIT_FROM | LINEAR_FILTER | TRANSFER;
        default:
            return 0;
    }
}

VKAPI void VKCALL vkGetPhysicalDeviceFormatProperties(VkPhysicalDevice card, int32_t format,
                                                      VkFormatProperties *out) {
    USED(GetPhysicalDeviceFormatProperties);
    (void)card;
    const format_row *row = format_of(format);
    memset(out, 0, sizeof(*out));
    if (!row) {
        say("X4 asks for a format we do not have: %d", format);
        return;
    }
    out->optimalTilingFeatures = out->linearTilingFeatures = image_features(row);
    if (row->kind == COLOR || row->kind == THREE_PARTS) {
        out->bufferFeatures = VERTEX_BUFFER | TEXEL_BUFFER;
    }
}

static uint32_t halved(uint32_t edge, uint32_t times) {
    uint32_t small = times < 32 ? edge >> times : 0;
    return small ? small : 1;
}

/* About what a card would take: every level of every layer, in blocks. */
static uint64_t image_bytes(const VkImageCreateInfo *info) {
    const format_row *row = format_of(info->format);
    uint64_t block = row ? row->bytes : 4, bytes = 0;
    uint32_t edge = row && row->kind == BLOCKS ? 4 : 1;
    for (uint32_t level = 0; level < info->mipLevels; ++level) {
        uint64_t wide = (halved(info->width, level) + edge - 1) / edge;
        uint64_t high = (halved(info->height, level) + edge - 1) / edge;
        bytes += wide * high * halved(info->depth, level) * block;
    }
    return bytes * info->arrayLayers * (uint32_t)info->samples;
}

VKAPI VkResult VKCALL vkCreateImage(VkDevice device, const VkImageCreateInfo *info, VkAllocator a,
                                    VkObject *out) {
    USED(CreateImage);
    (void)device, (void)a;
    VkResult result = make(sizeof(sized), out);
    if (result == VK_SUCCESS) {
        ((sized *)object_of(*out))->size = image_bytes(info);
        InterlockedIncrement64(&vk.images);
    }
    return result;
}

VKAPI void VKCALL vkDestroyImage(VkDevice device, VkObject image, VkAllocator a) {
    USED(DestroyImage);
    (void)device, (void)a;
    free(object_of(image));
}

/* X4's table of the display's calls (filled once, from the graphics driver) and the calls every picture goes through:
 * the end of X4's frame asks for the next image and waits for it without end, and shows the picture once it is drawn. An
 * answer that is neither an image nor an error (time out, not ready) has a branch of its own in X4: the frame ends without
 * a picture and nothing is built anew. Check that branch before changing anything here.
 * An image or a picture answered "suboptimal" or "out of date": the next frame builds all images of the window anew and
 * gives the old ones up by the third call, inside the frame. */
#define PICTURE_TABLE 0x6cf2a80u
#define PICTURE_PRESENT 0x26b0u /* vkQueuePresentKHR */
#define PICTURE_GIVE_UP (-4) /* vkDestroySwapchainKHR, 0x2690: four places before it */
#define PICTURE_ACQUIRE 0x26b8u /* vkAcquireNextImageKHR */
#define PICTURE_MAKE (-5) /* vkCreateSwapchainKHR, 0x2688: beside the giving up */
#define PICTURE_SURFACE (-2) /* vkGetPhysicalDeviceSurfaceCapabilitiesKHR, 0x26a0 */
#define PICTURE_CARD 0x1b58u /* the graphics card, in the same object as the table */
#define PICTURE_MAKER_APPLE 0x106bu
#define PICTURE_NOT_READY 1
#define PICTURE_TIMEOUT 2
#define PICTURE_SUBOPTIMAL 1000001003
#define PICTURE_OUT_OF_DATE (-1000001004)
typedef void *picture_place; /* one place of the table */
typedef void *picture_handle; /* the driver's: a device, a queue */
typedef const void *picture_info;
typedef int32_t(WINAPI *picture_acquire_fn)(picture_handle, uint64_t, uint64_t, uint64_t, uint64_t,
                                            uint32_t *);
typedef int32_t(WINAPI *picture_present_fn)(picture_handle, picture_info);
typedef void(WINAPI *picture_give_up_fn)(picture_handle, uint64_t, picture_info);
/* What X4 orders new images with (VkSwapchainCreateInfoKHR). */
typedef struct {
    uint32_t type;
    const void *next;
    uint32_t flags;
    uint64_t surface;
    uint32_t count, format, space, size[2], layers, usage, sharing, families;
    const uint32_t *family;
    uint32_t turn, alpha, present, clipped;
    uint64_t old; /* the images it has, handed over; 0: none */
} picture_order;
_Static_assert(sizeof(picture_order) == 104 && __builtin_offsetof(picture_order, size) == 44 &&
                       __builtin_offsetof(picture_order, old) == 96,
               "as the driver reads it");
typedef int32_t(WINAPI *picture_make_fn)(picture_handle, const picture_order *, picture_info, uint64_t *);
typedef int32_t(WINAPI *picture_surface_fn)(picture_handle, uint64_t, uint32_t *);
/* The three calls of one table, or ours. */
typedef struct {
    picture_present_fn present;
    picture_acquire_fn acquire;
    picture_give_up_fn give_up;
} picture_calls;
static picture_calls picture_calls_at(const picture_place *at) {
    return (picture_calls){.present = (picture_present_fn)at[0],
                           .acquire = (picture_acquire_fn)at[1],
                           .give_up = (picture_give_up_fn)at[PICTURE_GIVE_UP]};
}
/* Each of the three places that holds the old call holds the new one. */
static void picture_calls_swap(picture_place *at, const picture_calls *old, const picture_calls *now) {
    const picture_calls held = picture_calls_at(at);
    if (held.present == old->present) {
        at[0] = (picture_place)now->present;
    }
    if (held.acquire == old->acquire) {
        at[1] = (picture_place)now->acquire;
    }
    if (held.give_up == old->give_up) {
        at[PICTURE_GIVE_UP] = (picture_place)now->give_up;
    }
}
/* How many of the three calls are the same in both. */
static int picture_calls_alike(const picture_calls *a, const picture_calls *b) {
    return (a->present == b->present) + (a->acquire == b->acquire) + (a->give_up == b->give_up);
}
/* The frame's end takes both calls from those places of the table, asks without end, and sorts the answers; the building
 * anew takes the third from its own place. */
static const struct {
    unsigned at, size;
    const char *bytes;
} picture_pin[] = {
        {0x100ca75u, 4, "\x4c\x8d\x43\xff"},
        {0x100cab4u, 7, "\x4c\x8b\x90\xb8\x26\x00\x00"},
        {0x100cad3u, 3, "\x41\xff\xd2"},
        {0x100cb08u, 11, "\x85\xc0\x74\x0c\x3d\xeb\xcd\x9a\x3b\x75\x7b"},
        {0x100cb93u, 17, "\x44\x88\xa5\xc8\x03\x00\x00\x44\x88\x64\x24\x50\xe9\xa7\x0b\x00\x00"},
        {0x100dbc5u, 7, "\x4c\x8b\x80\xb0\x26\x00\x00"},
        {0x100dbd6u, 3, "\x41\xff\xd0"},
        {0x10126ecu, 19, "\x4c\x8b\x88\x90\x26\x00\x00\x45\x33\xc0\x49\x8b\xd6\x49\x8b\xcf\x41\xff\xd1"},
};
#define PICTURE_PINS (sizeof(picture_pin) / sizeof(*picture_pin))
static int picture_pins(void) {
    for (unsigned i = 0; i < PICTURE_PINS; i++) {
        if (memcmp(X4P(picture_pin[i].at), picture_pin[i].bytes, picture_pin[i].size)) {
            return 0;
        }
    }
    return 1;
}
/* The places in the running X4's table, from the showing on; 0: there is none yet. */
static picture_place *picture_table(void) {
    unsigned char *video = 0;
    if (!read_local(X4P(PICTURE_TABLE), &video, 8) || !video) {
        return 0;
    }
    return (picture_place *)(video + PICTURE_PRESENT);
}
/* Where X4 makes the images: it asks the surface's size, then orders them, each by its place of the table. */
#define PICTURE_MAKE_ROOM 0x10121a3u
#define PICTURE_MAKE_CALL 0x1012666u
static uint32_t picture_number(const unsigned char *at) {
    uint32_t number;
    memcpy(&number, at, 4);
    return number;
}
static int picture_make_pins(void) {
    const unsigned char *room = X4P(PICTURE_MAKE_ROOM), *call = X4P(PICTURE_MAKE_CALL);
    /* mov r9, [table + 26a0]; lea; mov rdx, [surface]; mov rcx, [r13 + 1b58] */
    return picture_number(room + 3) == PICTURE_PRESENT + 8 * PICTURE_SURFACE && room[14] == 0x48 &&
           room[15] == 0x8b && room[16] == 0x15 && picture_number(room + 24) == PICTURE_CARD &&
           /* mov r10, [table + 2688]; ...; call r10 */
           picture_number(call + 3) == PICTURE_PRESENT + 8 * PICTURE_MAKE && call[20] == 0x41 &&
           call[21] == 0xff && call[22] == 0xd2;
}
/* The graphics card of the running X4; 0: none yet. Only with picture_make_pins. */
static picture_handle picture_card_handle(void) {
    const unsigned char *table = (const unsigned char *)picture_table();
    picture_handle card = 0;
    return table && read_local(table - PICTURE_PRESENT + PICTURE_CARD, &card, 8) ? card : 0;
}
/* What the driver said of the card when X4 chose it (VkPhysicalDeviceProperties): X4 keeps it right behind the card. */
typedef struct {
    uint32_t api, driver, maker, device, kind;
    char name[64]; /* its beginning */
} picture_card_said;
/* Read in X4's memory, the driver is not asked. 0: not as we know it. Only with picture_make_pins. */
static int picture_card_read(picture_card_said *out) {
    const unsigned char *table = (const unsigned char *)picture_table();
    picture_card_said found;
    if (!table || !read_local(table - PICTURE_PRESENT + PICTURE_CARD + 8, &found, sizeof(found)) ||
        found.api >> 22 != 1 || found.kind > 4) {
        return 0;
    }
    *out = found;
    return 1;
}
/* The size the window's surface gives now, asked as X4 asks it; 0 x 0: no answer. Only with picture_make_pins. */
static void picture_surface_size(uint32_t size[2]) {
    const unsigned char *room = X4P(PICTURE_MAKE_ROOM);
    picture_place *table = picture_table();
    const picture_handle card = picture_card_handle();
    uint64_t surface = 0;
    uint32_t says[16] = {0}; /* VkSurfaceCapabilitiesKHR, 52 bytes: the size now is its third and fourth number */
    size[0] = size[1] = 0;
    if (!card || !read_local(room + 21 + (int32_t)picture_number(room + 17), &surface, 8) || !surface ||
        !table[PICTURE_SURFACE] || ((picture_surface_fn)table[PICTURE_SURFACE])(card, surface, says)) {
        return;
    }
    size[0] = says[2];
    size[1] = says[3];
}

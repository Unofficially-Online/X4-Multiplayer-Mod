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

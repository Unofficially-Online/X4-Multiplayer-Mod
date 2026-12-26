/* X4's table of the display's calls (filled once, from the graphics driver) and the two calls every picture goes through:
 * the end of X4's frame asks for the next image and waits for it without end, and shows the picture once it is drawn. An
 * answer that is neither an image nor an error (time out, not ready) has a branch of its own in X4: the frame ends without
 * a picture and nothing is built anew. Check that branch before changing anything here. */
#define PICTURE_TABLE 0x6cf2a80u
#define PICTURE_PRESENT 0x26b0u /* vkQueuePresentKHR */
#define PICTURE_ACQUIRE 0x26b8u /* vkAcquireNextImageKHR */
#define PICTURE_NOT_READY 1
#define PICTURE_TIMEOUT 2
#define PICTURE_SUBOPTIMAL 1000001003
/* The frame's end takes both calls from those places of the table, asks without end, and sorts the answers. */
static int picture_pins(void) {
    return !memcmp(X4P(0x100ca75u), "\x4c\x8d\x43\xff", 4) &&
           !memcmp(X4P(0x100cab4u), "\x4c\x8b\x90\xb8\x26\x00\x00", 7) &&
           !memcmp(X4P(0x100cad3u), "\x41\xff\xd2", 3) &&
           !memcmp(X4P(0x100cb08u), "\x85\xc0\x74\x0c\x3d\xeb\xcd\x9a\x3b\x75\x7b", 11) &&
           !memcmp(X4P(0x100cb93u), "\x44\x88\xa5\xc8\x03\x00\x00\x44\x88\x64\x24\x50\xe9\xa7\x0b\x00\x00", 17) &&
           !memcmp(X4P(0x100dbc5u), "\x4c\x8b\x80\xb0\x26\x00\x00", 7) &&
           !memcmp(X4P(0x100dbd6u), "\x41\xff\xd0", 3);
}
/* The two places in the running X4's table; 0: there is none yet. */
static void **picture_table(void) {
    unsigned char *video = 0;
    if (!read_local(X4P(PICTURE_TABLE), &video, 8) || !video) {
        return 0;
    }
    return (void **)(video + PICTURE_PRESENT);
}

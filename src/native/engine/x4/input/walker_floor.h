/* X4's walking controller (U::FirstPersonController) as it is without the floor under its feet.
 * While it stands on a component (+0x380, its part +0x388) its place, speeds and view count from that one's
 * frame (+0x100). X4's setter (0xd7df10) with none turns them back into the room's and gives its hold
 * back. */
#define WFLOOR_BYTES 0x3b8u /* the class it shares begins here */
#define WFLOOR_CROUCHED 0xf0u
#define WFLOOR_BODY 0x270u /* its crouch +0x14 */
#define WFLOOR_AT 0x380u
#define WFLOOR_COUNT 0x40u /* a component's count of those who hold it */
typedef void (*wfloor_set)(void *controller, void *component, void *part);

/* `c` into `copy` (16-byte aligned), there without a floor; `c` and the floor's count stay. 0: unreadable. */
static int wfloor_without(unsigned char *copy, const unsigned char *c, wfloor_set set) {
    unsigned char *body = NULL, *floor = NULL;
    int32_t count = 0;
    if (!read_local(c, copy, WFLOOR_BYTES)) {
        return 0;
    }
    memcpy(&body, copy + WFLOOR_BODY, 8);
    memcpy(&floor, copy + WFLOOR_AT, 8);
    if (body && !read_local(body + 0x14, copy + WFLOOR_CROUCHED, 1)) {
        return 0;
    }
    if (floor) {
        if (!read_local(floor + WFLOOR_COUNT, &count, 4) || count < 1) {
            return 0;
        }
        InterlockedIncrement((volatile LONG *)(void *)(floor + WFLOOR_COUNT)); /* the setter takes one off */
        set(copy, NULL, NULL);
    }
    return 1;
}

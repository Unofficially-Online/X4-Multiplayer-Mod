/* The wares reserved at a container, as a menu or the map sees them.
 * X4 keeps the reservations in a list at the container. One is over when its deal, its time or the ship that made it is
 * gone; the first who looks (0x412490 one ware, 0x4126d0 all wares, 0x3ff3a0 the cargo after all orders) takes it off
 * the list and gives its amount back to an offer that is still there. Whoever of the simulation takes one off when a
 * reservation is removed (0x413060, at every trade a script carries out) or in a building site's event (0x3862e0) has
 * X4 renew all offers of the container at once. A menu that had looked first took that renewal from its own client.
 * While a menu or the map looks, the list without the ones that are over lies at the container: X4 counts the same,
 * finds none to take off, and its own list lies there again behind the look. */

#define UL_RESERVED_OVER 0x4133e0u /* X4's (unused, reservation): 1 when it is over; it changes nothing */

static struct {
    uint64_t looks, left;                  /* looks that got a list of their own; reservations left out of them */
    uint8_t (*over)(void *, const void *); /* tests: in place of X4's */
} ul_reserves;
/* X4's list while another lies at the container. */
typedef struct {
    unsigned char *list[3], *own;
} ul_reserved_kept;

static int ul_reserved_ended(const unsigned char *entry) {
    return (ul_reserves.over ? ul_reserves.over
                             : (uint8_t (*)(void *, const void *))(void *)(X4P(UL_RESERVED_OVER)))(NULL, entry) != 0;
}
/* The reservations at a container that are over. */
static unsigned ul_reserved_over(const void *container) {
    const unsigned char *list[2];
    unsigned over = 0;
    memcpy(list, (const unsigned char *)container + UL_RESERVED_LIST, sizeof(list));
    for (const unsigned char *entry = list[0]; entry != list[1]; entry += UL_RESERVED_ENTRY) {
        over += (unsigned)ul_reserved_ended(entry);
    }
    return over;
}
/* The list without them lies at the container. 0: no memory, X4's list lies there. */
static int ul_reserved_hide(void *container, unsigned over, ul_reserved_kept *kept) {
    unsigned char *const at = (unsigned char *)container + UL_RESERVED_LIST;
    memcpy(kept->list, at, sizeof(kept->list));
    const size_t bytes = (size_t)(kept->list[1] - kept->list[0]);
    kept->own = HeapAlloc(GetProcessHeap(), 0, bytes);
    if (!kept->own) {
        return 0;
    }
    unsigned char *end = kept->own;
    for (size_t i = 0; i < bytes; i += UL_RESERVED_ENTRY) {
        if (!ul_reserved_ended(kept->list[0] + i)) {
            memcpy(end, kept->list[0] + i, UL_RESERVED_ENTRY);
            end += UL_RESERVED_ENTRY;
        }
    }
    unsigned char *const shown[3] = {kept->own, end, kept->own + bytes};
    memcpy(at, shown, sizeof(shown));
    ++ul_reserves.looks;
    ul_reserves.left += over;
    return 1;
}
/* X4's list lies at the container again. */
static void ul_reserved_show(void *container, const ul_reserved_kept *kept) {
    memcpy((unsigned char *)container + UL_RESERVED_LIST, kept->list, sizeof(kept->list));
    HeapFree(GetProcessHeap(), 0, kept->own);
}
/* A look at a container's reservations: 1 when it is a menu's or the map's and gets a list of its own. Without one that
 * is over there is nothing to take off, and nobody is asked who they are. */
static int ul_reserved_look(unsigned target, void *container, ul_reserved_kept *kept) {
    const unsigned over = ul_reserved_over(container);
    return over && ul_ui_query(target, container, over, 0) && ul_reserved_hide(container, over, kept);
}
static void ul_reserved_clear(void) {
    ul_reserves.looks = ul_reserves.left = 0;
}

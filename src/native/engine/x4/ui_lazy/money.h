/* The money a container's production needs, as a menu or the map sees it.
 * X4 (0x425260) keeps the number at the container, worked out by the first who asks: two hours of its needs at the
 * prices its player set, at a building site less what lies in store. It is forgotten (below 0) when the workforce or its
 * modules change, a ware is added to its trade; a new price does not make X4 forget it. A menu that asked first kept a
 * number of its own on that client: X4 works it out for the menu, and it is forgotten again. */

#define UL_MONEY_SHOWN 16u
#define UL_MONEY_STEPS 30u /* how long a menu goes on showing its own answer: X4's menus ask at every redraw */
static struct {
    struct {
        uint64_t id, step;
        int64_t money;
    } shown[UL_MONEY_SHOWN]; /* of the thread X4's UI move runs on alone, inside that move (needs.h) */
    uint64_t looks;          /* worked out for a look */
    LONGLONG ticks;          /* the performance counter's, in them */
} ul_moneys;

static int64_t ul_money_kept(const void *container) {
    int64_t kept;
    memcpy(&kept, (const unsigned char *)container + X4_OFF_CONTAINER_PRODUCTION_MONEY, 8);
    return kept;
}
/* A look at a container whose number is to be worked out: X4's answer, and nothing kept at the container. */
static int64_t ul_money_look(void *container) {
    const int64_t kept = ul_money_kept(container);
    const int menus = ul_need_owner() && !ul_needs.probe;
    uint64_t id;
    memcpy(&id, (unsigned char *)container + 8, 8);
    const unsigned at = (unsigned)(id % UL_MONEY_SHOWN);
    if (menus && ul_moneys.shown[at].id == id && stats.issued - ul_moneys.shown[at].step < UL_MONEY_STEPS) {
        return ul_moneys.shown[at].money;
    }
    LARGE_INTEGER from, to;
    QueryPerformanceCounter(&from);
    const int64_t money = ((ul_money_fn)(void *)ul_trampoline(UL_MONEY))(container);
    QueryPerformanceCounter(&to);
    memcpy((unsigned char *)container + X4_OFF_CONTAINER_PRODUCTION_MONEY, &kept, 8);
    ul_moneys.ticks += to.QuadPart - from.QuadPart;
    ++ul_moneys.looks;
    if (menus) {
        ul_moneys.shown[at].id = id;
        ul_moneys.shown[at].step = stats.issued;
        ul_moneys.shown[at].money = money;
    }
    return money;
}
/* The time of the looks in microseconds. */
static uint64_t ul_money_us(void) {
    LARGE_INTEGER f;
    return QueryPerformanceFrequency(&f) && f.QuadPart ? (uint64_t)(ul_moneys.ticks * 1000000 / f.QuadPart) : 0;
}
static void ul_money_clear(void) {
    memset(&ul_moneys, 0, sizeof(ul_moneys));
}

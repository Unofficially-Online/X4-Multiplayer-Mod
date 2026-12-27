/* The trade orders in a ship's queue, as X4's pruning (0x1080770) meets them. */

#define UL_ORDER_TRADE 0x60u /* an order's trade, by its number; 0: not a trade order */

/* 1 when an order of the queue has a trade: without one X4's pruning has nothing to do, whoever asks. */
static int ul_orders_trade(const void *queue) {
    const unsigned char *const *at, *const *end;
    memcpy(&at, queue, 8);
    memcpy(&end, (const unsigned char *)queue + 8, 8);
    for (; at != end; ++at) {
        uint64_t trade;
        memcpy(&trade, *at + UL_ORDER_TRADE, 8);
        if (trade) {
            return 1;
        }
    }
    return 0;
}

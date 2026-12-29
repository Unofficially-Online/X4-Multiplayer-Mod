/* What every client does behind a late join's step T (x4/join): what the needs cost is forgotten,
 * reservations that ran out are taken off, the highways' frames go to 0; and the look at offers for a test
 * game. The objects are the stand-ins of session/join/tests/test_join.h, which includes this file. */
static struct {
    unsigned asked, wrong, frames;
} tbehind;

/* ---- reserved.h: a stand-in for X4's question takes them off, by this thread's clock ---- */
static int tbehind_ask(void *container, const void *ware, const uint32_t *flags, uint64_t who, uint8_t a,
                       uint8_t b, uint8_t c) {
    unsigned char *o = container;
    double now;
    uintptr_t from, to;
    memcpy(&now, tcues_mine + JOIN_RESERVED_CLOCK, 8);
    memcpy(&from, o + JOIN_RESERVED_LIST, 8);
    memcpy(&to, o + JOIN_RESERVED_LIST + 8, 8);
    ++tbehind.asked;
    tbehind.wrong += ware || !flags || *flags != 0xffffffffu || who || a || b || c || now != 100.0;
    for (uintptr_t at = from; at < to;) {
        double until;
        memcpy(&until, (void *)(at + 0x28), 8);
        if (until > -0.9999 && until < now) {
            memmove((void *)at, (void *)(at + 48u), (size_t)(to - at - 48u));
            to -= 48u;
        } else {
            at += 48u;
        }
    }
    memcpy(o + JOIN_RESERVED_LIST + 8, &to, 8);
    return 0;
}
static void tbehind_list(unsigned char *box, unsigned char *list, unsigned n) {
    const uintptr_t from = (uintptr_t)list, to = from + n * 48u;
    memcpy(box + JOIN_RESERVED_LIST, &from, 8);
    memcpy(box + JOIN_RESERVED_LIST + 8, &to, 8);
}
/* Three containers with three each: one ran out, one holds for ever, one ends at this very moment; the
 * second's list is empty. */
static void tbehind_boxes(unsigned char box[3][0xa00], unsigned char list[3][3 * 48]) {
    static const double until[3] = {90.0, -1.0, 100.0};
    for (unsigned b = 0; b < 3u; b++) {
        for (unsigned i = 0; i < 3u; i++) {
            memset(list[b] + i * 48u, (int)(b * 3u + i + 1u), 48);
            memcpy(list[b] + i * 48u + 0x28, &until[i], 8);
        }
        tbehind_list(box[b], list[b], b == 1 ? 0 : 3u);
    }
}
static void tbehind_clock(unsigned char box[3][0xa00], double now) {
    join_cues_worker = 0; /* no block with the step's clock: nothing is asked */
    join_reserved.test = tbehind_ask;
    memset(&tbehind, 0, sizeof(tbehind));
    join_reserved_begin(now);
    join_reserved_clear(0x70, box[0]);
    assert(!join_reserved.worker && !tbehind.asked && join_reserved.code == 1 && !join_reserved.clock);
    join_cues_worker = (uintptr_t)tcues_worker;
    join_reserved_begin(now + 1.0);
    assert(!join_reserved.worker);
    join_reserved_begin(now);
    assert(join_reserved.worker == tcues_worker);
}
/* The second join of a session at step 1600, one reservation of box 0 has run out there: the host, player 2
 * who came late himself at 700, the newcomer. Player 2 held that step against his own join's clock and asked
 * nothing (srv-m16-1: clock=0 had=0 beside clock=1 had=1592); the same is taken off at all three. */
static void tbehind_second(unsigned char box[3][0xa00], unsigned char list[3][3 * 48], double now) {
    static const struct {
        int joiner;
        uint64_t tick;
        double package, own;
    } pc[3] = {{0, 0, 0.0, 100.0}, {1, 700, 35.0, 100.0}, {1, 1600, 100.0, 2.0}};
    const double game = stats.game;
    const int joiner = join_shape_joiner;
    const uint64_t tick = join_rx.t.gate.tick, at = join_rx.t.gate.game;
    uint64_t sum = 0;
    join_cues_worker = (uintptr_t)tcues_worker;
    join_reserved.test = tbehind_ask;
    for (unsigned k = 0; k < 3u; k++) {
        tbehind_boxes(box, list);
        join_shape_joiner = pc[k].joiner;
        join_rx.t.gate.tick = pc[k].tick;
        join_rx.t.gate.game = tj_bits(pc[k].package);
        stats.game = pc[k].own;
        assert(tj_bits(join_money_clock(1600)) == tj_bits(now));
        join_reserved_begin(join_money_clock(1600));
        join_reserved_clear(0x70, box[0]);
        assert(join_reserved.clock && join_reserved.had == 3 && join_reserved.cleared == 1);
        assert(join_reserved.sum && (!k || join_reserved.sum == sum));
        sum = join_reserved.sum;
    }
    tbehind_boxes(box, list);
    join_rx.t.gate.tick = tick;
    join_rx.t.gate.game = at;
    join_shape_joiner = joiner;
    stats.game = game;
}
/* X4's file at `image`, the menus' hook not in (test_ui_lazy_native_image): the cure finds X4's question as
 * it is, behind the hook where the hook lies, and does not ask when a byte is another. */
static void test_join_reserved_hooked(void) {
    unsigned char *const at = X4P(JOIN_RESERVED_ASK), kept[8];
    memset(&join_reserved, 0, sizeof(join_reserved));
    assert(join_reserved_pins() == 1 && join_reserved.ask == (join_reserved_fn)(void *)at);
    unsigned char *const page = ul_page = ul_alloc_page();
    assert(page && ul_state(UL_RESERVED) == 0 && join_reserved_pins() == 1);
    ul_write_code(page + UL_STUB * UL_RESERVED, UL_RESERVED, at);
    const int32_t rel = ul_rel(UL_RESERVED);
    memcpy(kept, at, sizeof(kept));
    at[0] = 0xe9;
    memcpy(at + 1, &rel, 4);
    assert(ul_state(UL_RESERVED) == 1 && join_reserved_pins() == 2 &&
           join_reserved.ask == (join_reserved_fn)(void *)(page + UL_STUB * UL_RESERVED));
    at[100] ^= 1; /* other code behind the hook */
    assert(!join_reserved_pins() && !join_reserved.ask);
    at[100] ^= 1;
    at[1] ^= 1; /* somebody else's jump */
    assert(!join_reserved_pins() && !join_reserved.ask);
    memcpy(at, kept, sizeof(kept));
    assert(join_reserved_pins() == 1 && VirtualFree(page, 0, MEM_RELEASE));
    ul_page = NULL;
    memset(&join_reserved, 0, sizeof(join_reserved));
}
static void test_join_reserved(void) {
    static _Alignas(16) unsigned char box[3][0xa00], list[3][3 * 48];
    unsigned char *(*const tls)(void) = join_cues_tls;
    const uintptr_t worker = join_cues_worker;
    const double now = 100.0;
    unsigned char mine[sizeof(tcues_mine)];
    uintptr_t left;
    memset(tcues_mine, 0x11, sizeof(tcues_mine));
    memset(tcues_worker, 0x22, sizeof(tcues_worker));
    memcpy(tcues_worker + JOIN_RESERVED_CLOCK, &now, 8);
    memcpy(mine, tcues_mine, sizeof(mine));
    tbehind_boxes(box, list);
    join_cues_tls = tcues_tls;
    tbehind_second(box, list, now);
    tbehind_clock(box, now);
    join_reserved_clear(0x70, box[0]);
    join_reserved_clear(0x71, box[1]); /* an empty list */
    assert(tbehind.asked == 1 && !tbehind.wrong && !memcmp(mine, tcues_mine, sizeof(mine)));
    assert(join_reserved.containers == 1 && join_reserved.had == 3 && join_reserved.cleared == 1);
    memcpy(&left, box[0] + JOIN_RESERVED_LIST + 8, 8);
    assert(left == (uintptr_t)list[0] + 96u && list[0][0] == 2 && list[0][48] == 3);
    const uint64_t first = join_reserved.sum;
    join_reserved_begin(now); /* once more: nothing is left to take off, as on a joiner */
    join_reserved_clear(0x70, box[0]);
    assert(first && join_reserved.had == 2 && !join_reserved.cleared && !join_reserved.sum);
    join_reserved_begin(now); /* the same number at another container is another sum */
    join_reserved_clear(0x72, box[2]);
    assert(join_reserved.cleared == 1 && join_reserved.sum != first);
    join_reserved_begin(now); /* no lists of X4's */
    tbehind_list(box[2], list[2], JOIN_RESERVED_MAX + 1u);
    join_reserved_clear(0x72, box[2]);
    left = (uintptr_t)list[2] + 47u;
    memcpy(box[2] + JOIN_RESERVED_LIST + 8, &left, 8);
    join_reserved_clear(0x72, box[2]);
    assert(join_reserved.over == 2 && !join_reserved.containers && tbehind.asked == 3);
    join_cues_tls = tls;
    join_cues_worker = worker;
    memset(&join_reserved, 0, sizeof(join_reserved));
}

/* ---- highway_frames.h, on the highways of test_join_hwcf: 0 stood at the end, 1 near the beginning, 2 at
 * it, 3 has no line, and the fifth object is none ---- */
static void tbehind_frame(void *highway, float place) {
    ++tbehind.frames;
    memcpy((unsigned char *)highway + JOIN_HIGHWAY_PLACE, &place, 4);
}
static void test_join_highways(void) {
    static const unsigned char none[16];
    static const float had[4] = {1.0f, 0.00005f, 0.0f, 1.0f};
    const uintptr_t line = 1, no_line = 0;
    join_tables t;
    memset(&t, 0, sizeof(t));
    assert(thw_ids(&t) && t.nids);
    join_highways.set = tbehind_frame;
    for (unsigned round = 0; round < 3u; round++) { /* a session's, once more, a joiner's own load */
        for (unsigned k = 0; k < 4u && round != 1; k++) {
            unsigned char *o = thw_obj[1][k];
            memcpy(o + JOIN_HIGHWAY_PLACE, round ? &had[2] : &had[k], 4);
            memset(o + JOIN_HIGHWAY_SEEN, 7, 4);
            memset(o + JOIN_HIGHWAY_SEEN_AT, 7, 20);
            memcpy(o + JOIN_HIGHWAY_LINE, k == 3 ? &no_line : &line, 8);
        }
        tbehind.frames = 0;
        join_highways_of(t.ids, t.nids);
        assert(join_highways.all == 3 && tbehind.frames == (round ? 0u : 2u));
        assert(join_highways.moved == tbehind.frames);
        assert((join_highways.sum != 0) == !round && (join_highways.first != 0) == !round);
        for (unsigned k = 0; k < 3u; k++) {
            unsigned char *o = thw_obj[1][k];
            assert(!memcmp(o + JOIN_HIGHWAY_PLACE, none, 8) && !memcmp(o + JOIN_HIGHWAY_SEEN_AT, none, 16));
            assert(o[JOIN_HIGHWAY_SEEN_AT + 16] == 7);
        }
        /* the one without a line is left alone */
        assert(!memcmp(thw_obj[1][3] + JOIN_HIGHWAY_PLACE, round == 2 ? &had[2] : &had[3], 4));
    }
    join_highways.set = NULL;
    join_tables_free(&t);
}

/* ---- needs_cost.h, on the containers of test_join_need: 0 has a number, 1 none, 2 needs nothing ---- */
static void test_join_needs_cost(void) {
    static const int64_t had[3] = {4200, -1, 0};
    static const join_id_rec ids[5] = {
            {0xf0u, 0x30u, 0, 0}, {0xf1u, 0x31u, 0, 0}, {0xf2u, 0x32u, 0, 0},
            {0xf3u, 0x33u, 0, 0}, {0xf0u, 0, 0, 0}};
    const uintptr_t vt = (uintptr_t)tneed_vt;
    int64_t left;
    for (unsigned round = 0; round < 3u; round++) {
        for (unsigned k = 0; k < 3u; k++) {
            memcpy(tneed_obj[k], &vt, 8);
            memcpy(tneed_obj[k] + X4_OFF_CONTAINER_PRODUCTION_MONEY, &had[k], 8);
            memset(tneed_obj[k] + X4_OFF_CONTAINER_PRODUCTION_MONEY + 8, 7, 8);
        }
        if (round == 2) {
            memset(tneed_obj[0], 0, 8); /* no container: left alone */
        }
        memset(&join_money, 0, sizeof(join_money));
        join_money_of(ids + (round == 1 ? 4 : 0), round == 1 ? 1 : 5);
        assert(join_money.containers == (round == 1 ? 0u : round ? 2u : 3u));
        assert(join_money.kept == (round == 1 ? 0u : round ? 1u : 2u));
        assert((join_money.sum != 0) == (round != 1));
        for (unsigned k = 0; k < 3u; k++) {
            memcpy(&left, tneed_obj[k] + X4_OFF_CONTAINER_PRODUCTION_MONEY, 8);
            assert(left == (round == 1 || (round == 2 && !k) ? had[k] : -1));
            assert(tneed_obj[k][X4_OFF_CONTAINER_PRODUCTION_MONEY + 8] == 7);
        }
    }
}

/* ---- trade_look.h: a reservation that ran out or whose owner is gone is told apart, an amount or an entry
 * more is another sum, a container without either has no row, one like before no second ---- */
static _Alignas(16) unsigned char tbehind_ware[0x30];
static void tbehind_switch(void) {
    assert(!join_trade_steps());
    join_trade_begin(900);
    assert(!join_trade.until && !join_trade.seen);
    SetEnvironmentVariableA("X4MP_JOIN_TRADE", "2001");
    assert(!join_trade_steps());
    SetEnvironmentVariableA("X4MP_JOIN_TRADE", "1x");
    assert(!join_trade_steps());
    SetEnvironmentVariableA("X4MP_JOIN_TRADE", "100");
    join_trade_begin(900);
    SetEnvironmentVariableA("X4MP_JOIN_TRADE", NULL);
    assert(join_trade.every == 100 && join_trade.until == 900 + JOIN_TRADE_SPAN && join_trade.seen);
}
static void tbehind_trades(void) {
    unsigned char *bank = tdf_bank;
    memset(tdf_obj, 0, sizeof(tdf_obj));
    memset(tdf_bank, 0, sizeof(tdf_bank));
    memset(tdf_reg, 0, sizeof(tdf_reg));
    memset(tdf_trade, 0, sizeof(tdf_trade));
    for (unsigned k = 0; k < 3u; k++) {
        const uint64_t runtime = 0xd0u + k;
        memcpy(tdf_obj[k] + 8, &runtime, 8);
    }
    memcpy(tdf_reg + 0x58, &bank, 8);
    join_trade.registry = tdf_reg;
    tdf_slot(4, 0, 5, 0xd1, 0, 0xd1);
    assert(join_trade_of(5) == tdf_trade[0] && !join_trade_of(6) && !join_trade_of(0));
}
static void tbehind_names(join_trade_res res[2]) {
    const uint64_t name = 15, size = 3;
    char said[JOIN_TRADE_NAME + 1u];
    memcpy(tbehind_ware + 0x10, "ore", 4);
    memcpy(tbehind_ware + 0x20, &size, 8);
    memcpy(tbehind_ware + 0x28, &name, 8);
    join_trade_ware((uint64_t)(uintptr_t)tbehind_ware, said);
    assert(!strcmp(said, "ore"));
    join_trade_ware(0, said);
    assert(!strcmp(said, "?"));
    res[0].ware = res[1].ware = (uint64_t)(uintptr_t)tbehind_ware;
    assert(join_trade_gone(&res[0], 100.0) && !join_trade_gone(&res[1], 100.0));
    res[1].until = -1.0; /* for ever */
    assert(!join_trade_gone(&res[1], 100.0));
    res[1].deal = 6; /* a deal X4 no longer holds */
    assert(join_trade_gone(&res[1], 100.0));
    res[1].deal = 5;
    assert(!join_trade_gone(&res[1], 100.0));
    res[1].who = 0xdfu; /* nobody */
    assert(join_trade_gone(&res[1], 100.0));
    res[1].who = 0xd1u;
}
/* One look at the box; bit k of the answer: sum k is another than `had`. */
static unsigned tbehind_look(unsigned char *box, const uint64_t had[3]) {
    memset(&join_trade.now, 0, sizeof(join_trade.now));
    join_trade_container(1000, 0x77, box, 100.0);
    return (unsigned)(join_trade.now.sum[0] != had[0]) | (unsigned)(join_trade.now.sum[1] != had[1]) << 1 |
           (unsigned)(join_trade.now.sum[2] != had[2]) << 2;
}
static void tbehind_sums(unsigned char *box, join_trade_res res[2]) {
    static uint64_t offers[2] = {5, 6};
    const uint64_t from = (uint64_t)(uintptr_t)res, begin = (uint64_t)(uintptr_t)offers, end = begin + 16;
    uint64_t to = from + 96, had[3] = {0, 0, 0};
    assert(!tbehind_look(box, had) && !join_trade.now.containers && !join_trade.now.over);
    memcpy(box + JOIN_RESERVED_LIST, &from, 8);
    memcpy(box + JOIN_RESERVED_LIST + 8, &to, 8);
    memcpy(box + JOIN_TRADE_LIST, &begin, 8);
    memcpy(box + JOIN_TRADE_LIST + 8, &end, 8);
    assert(tbehind_look(box, had) == 7u && join_trade.now.containers == 1 && join_trade.now.reserved == 2);
    assert(join_trade.now.out == 1 && join_trade.now.offers == 2 && join_trade.now.changed == 1);
    memcpy(had, join_trade.now.sum, sizeof(had));
    assert(!tbehind_look(box, had) && join_trade.now.containers == 1 && !join_trade.now.changed);
    *(uint32_t *)(tdf_trade[0] + 0x28) ^= 1u; /* an offer of another size */
    assert(tbehind_look(box, had) == 4u && join_trade.now.changed == 1);
    *(uint32_t *)(tdf_trade[0] + 0x28) ^= 1u;
    box[X4_OFF_CONTAINER_PRODUCTION_MONEY] ^= 1u; /* another number for what its needs cost */
    assert(tbehind_look(box, had) == 1u && join_trade.now.changed == 1);
    box[X4_OFF_CONTAINER_PRODUCTION_MONEY] ^= 1u;
    to -= 48u;
    memcpy(box + JOIN_RESERVED_LIST + 8, &to, 8);
    assert(tbehind_look(box, had) == 3u && join_trade.now.reserved == 1);
    to = from + 48u * (JOIN_TRADE_MAX + 1u); /* no list of X4's */
    memcpy(box + JOIN_RESERVED_LIST + 8, &to, 8);
    (void)tbehind_look(box, had);
    assert(join_trade.now.over == 1 && !join_trade.now.containers);
}
static void test_join_trade_look(void) {
    static _Alignas(16) unsigned char box[0xa00];
    join_trade_res res[2] = {{.who = 0xd1u, .amount = 5, .until = 90.0},
                             {.who = 0xd1u, .amount = 7, .until = 200.0}};
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    uint64_t (*key)(uint64_t, unsigned *) = join_key;
    tbehind_switch();
    join_world_find = tdf_find;
    join_world_map = (void *)tdf_obj;
    join_key = tdf_key;
    tbehind_trades();
    tbehind_names(res);
    tbehind_sums(box, res);
    assert(!join_trade_holds(box) && !join_trade_holds(NULL));
    *(void **)box = X4P(X4_RVA_STATION_VTABLE);
    assert(join_trade_holds(box));
    join_trade_rows(901, 100.0); /* no step of a look */
    assert(join_trade.until);
    join_trade_rows(900 + JOIN_TRADE_SPAN + 1u, 100.0);
    assert(!join_trade.until && !join_trade.seen);
    memset(&join_trade, 0, sizeof(join_trade));
    join_world_find = find;
    join_world_map = map;
    join_key = key;
}

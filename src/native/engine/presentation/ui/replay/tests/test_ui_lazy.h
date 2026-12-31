/* native_gate_ui_lazy: UI (Lua) queries counted/blocked in admitted frames, simulation calls native, rows,
 * trampoline and stub layout, arming refusals, the pinned prologues. */
#include "x4/ui_lazy/test_units.h"
#include "x4/ui_lazy/test_display.h"

static struct {
    int lua, deep;
    uint32_t site;
    const uint32_t *chain;
} test_ul_stack;
#define test_ul_lua test_ul_stack.lua
#define test_ul_site test_ul_stack.site

static int test_ul_from_lua(uint32_t *chain, int *display) {
    *display = test_ul_stack.deep;
    for (unsigned i = 0; i < UL_CHAIN; i++) {
        chain[i] = test_ul_stack.chain ? test_ul_stack.chain[i] : 0x1000u + i;
        if (i == 1 && test_ul_site) {
            chain[i] = test_ul_site;
        }
        if (chain[i] != UINT32_MAX && ul_display_rva(chain[i])) {
            *display = 1;
        }
    }
    return test_ul_lua;
}

static void test_ul_display_queries(unsigned char *station) {
    static char text[4096];
    const uint64_t cargo = ul_sim[UL_CARGO], trade = ul_sim[UL_TRADE], units = ul_sim[UL_UNITS];
    const uint64_t lua = ul_lua[UL_CARGO], blocked = ul_blocked;
    test_ul_lua = 0;
    memset(ul_display_target, 0, sizeof(ul_display_target));
    ul_callers_full = 0;
    for (int mode = UL_BLOCK; mode <= UL_KEY; mode++) {
        ul_mode = mode;
        test_ul_stack.chain = ul_cargo_chain;
        assert(ul_ui_query(UL_CARGO, station, 1, 0) == 1);
        test_ul_stack.chain = ul_units_chain;
        assert(ul_ui_query(UL_UNITS, station, 0, 0) == 1);
    }
    assert(ul_display_blocked == 4 && !ul_display_passed && ul_display_target[UL_CARGO] == 2);
    assert(ul_display_target[UL_UNITS] == 2 && ul_sim[UL_CARGO] == cargo && ul_sim[UL_UNITS] == units);
    assert(ul_lua[UL_CARGO] == lua && ul_blocked == blocked);
    assert(ul_callers_text(text, sizeof(text)) > 0 && !strcmp(text, "sites=0 full=0"));
    assert(ul_units(station, NULL, 0) == 17 && ul_display_target[UL_UNITS] == 3);
    test_ul_stack.chain = NULL;
    test_ul_stack.deep = 1;
    assert(ul_ui_query(UL_TRADE, station, 0, 0) == 1 && ul_display_target[UL_TRADE] == 1);
    test_ul_stack.deep = 0;
    ul_mode = UL_OBSERVE;
    test_ul_stack.chain = ul_cargo_chain;
    assert(ul_ui_query(UL_CARGO, station, 1, 0) == 0 && ul_display_passed == 1 && ul_display_blocked == 6);
    ul_mode = UL_KEY;
    test_ul_stack.chain = ul_trade_sim;
    assert(ul_ui_query(UL_TRADE, station, 0, 0) == 0 && ul_sim[UL_TRADE] == trade + 1);
    test_ul_stack.chain = ul_cargo_sim;
    assert(ul_ui_query(UL_CARGO, station, 1, 0) == 0 && ul_sim[UL_CARGO] == cargo + 1);
    assert(ul_callers_text(text, sizeof(text)) > 0);
    assert(!strcmp(text, "sites=2 full=0 c:3fa89f/41ac7c=1 t:40a40a/ce0b78=1"));
    assert(ul_status(text, sizeof(text)) > 0 && strstr(text, " display=6/1 displayt=2/1/3/0"));
    ul_sim[UL_CARGO] = cargo;
    ul_sim[UL_TRADE] = trade;
    test_ul_stack.chain = NULL;
    test_ul_lua = 1;
    ul_display_blocked = ul_display_passed = 0;
    memset(ul_display_target, 0, sizeof(ul_display_target));
    memset(ul_callers, 0, sizeof(ul_callers));
}

static uint64_t *test_ul_word_ptr;
static uint64_t *test_ul_word(void) {
    return test_ul_word_ptr;
}
static uint64_t test_ul_seen;
static unsigned test_ul_nest_cargo_calls, test_ul_nest_units_calls;
static void test_ul_nest_cargo(void *c, double now, uint64_t force) {
    (void)c;
    (void)now;
    (void)force;
    ++test_ul_nest_cargo_calls;
}
static uint64_t test_ul_nest_units(void *c, void *filter, uint64_t flag) {
    (void)c;
    (void)filter;
    (void)flag;
    ++test_ul_nest_units_calls;
    return 42;
}
static int test_ul_trade_nest;
static uint64_t test_ul_trade_native(void *c, uint64_t f, uint64_t a3, uint64_t a4) {
    (void)f;
    (void)a3;
    (void)a4;
    test_ul_seen = *test_ul_word_ptr;
    *test_ul_word_ptr ^= 1;
    if (test_ul_trade_nest) {
        /* Mirrors Container::UpdateTradeOffers(this, 1, 0) calling unforced UpdateProduction and units. */
        ul_cargo(c, 25.0, 0);
        assert(ul_units(c, NULL, 0) == 42);
    }
    return 0x55;
}
static unsigned test_ul_map_calls;
static void *test_ul_map_ship;
static void test_ul_map_native(void *behavior, void *ship) {
    (void)behavior;
    ++test_ul_map_calls;
    test_ul_map_ship = ship;
}
static unsigned test_ul_note_calls;
static double test_ul_note_now;
static void test_ul_note_native(void *build, void *wares, double now) {
    (void)build;
    (void)wares;
    ++test_ul_note_calls;
    test_ul_note_now = now;
}
/* An entry of a note as X4 writes it (0x8f1200): the ware hidden by the entry's address, the second by that. */
static void test_ul_note_put(void *entry, uint64_t ware, uint32_t since) {
    const uint64_t hidden = (uint64_t)(uintptr_t)entry ^ ware;
    const uint32_t second = ((uint32_t)hidden & 0x7fffffffu) ^ since;
    memcpy(entry, &hidden, 8);
    memcpy((unsigned char *)entry + 8, &second, 4);
}
/* The sum of the notes the simulation wrote: the same whatever the order of the wares and of two builds in a step, and
 * wherever a note lies in memory, by whole windows of steps. */
static void test_ul_note_sum(void) {
    static unsigned char build[0x400];
    uint64_t wares[6] = {0}, list[6] = {0, 0, 0, 0, 2, 0}, *at = list;
    const uint64_t issued = stats.issued;
    memset(build, 0, sizeof(build));
    assert(!ul_note_is(build)); /* no note */
    memcpy(build + UL_NOTE_LIST, &at, 8);
    assert(!ul_note_is(build)); /* an empty one */
    test_ul_note_put(list, 0x1234567890u, 40349);
    test_ul_note_put(list + 2, 0x1234567990u, 40351);
    list[5] = 2;
    const uint64_t here = ul_note_is(build);
    assert(here == lockstep_mix(40350u) + lockstep_mix(40352u));
    test_ul_note_put(wares, 0x2234567990u, 40351); /* another PC: other addresses, another order */
    test_ul_note_put(wares + 2, 0x2234567890u, 40349);
    test_ul_note_put(wares + 4, 0x2234567a90u, 40351);
    const void *const elsewhere = &wares[0];
    memcpy(list, &elsewhere, 8);
    list[4] = 8;
    assert(ul_note_is(build) == here);
    list[5] = 3;
    const uint64_t more = ul_note_is(build);
    assert(more != here);
    list[5] = UL_NOTE_MOST + 1u;
    assert(!ul_note_is(build));
    uint64_t sums[2];
    for (unsigned i = 0; i < 2; i++) {
        ul_note_clear();
        ul_note_wrote(i ? 8 : 7, 0, i ? more : here, UL_NOTE_STEPS + 5);
        ul_note_wrote(i ? 7 : 8, 0, i ? here : more, UL_NOTE_STEPS + 5);
        ul_note_wrote(7, here, here, UL_NOTE_STEPS + 6); /* nothing changed */
        stats.issued = 2 * UL_NOTE_STEPS - 1u;
        assert(!ul_note_last(1) && !ul_note_last(2));
        stats.issued = 2 * UL_NOTE_STEPS;
        assert(ul_note_last(0) == UL_NOTE_STEPS && ul_note_last(1) == 2);
        sums[i] = ul_note_last(2);
    }
    assert(sums[0] == sums[1] && sums[0]);
    ul_note_wrote(7, here, more, 3 * UL_NOTE_STEPS - 1u);
    stats.issued = 3 * UL_NOTE_STEPS;
    assert(ul_note_last(0) == 2 * UL_NOTE_STEPS && ul_note_last(1) == 1 && ul_note_last(2) != sums[0]);
    stats.issued = 5 * UL_NOTE_STEPS; /* a whole window without any */
    assert(ul_note_last(0) == 4 * UL_NOTE_STEPS && !ul_note_last(1) && !ul_note_last(2));
    ul_note_clear();
    stats.issued = issued;
}
/* A waiting build's note of the second since when it lacks each ware (0x3ad660): a menu's or the map's price question
 * leaves it alone, a replayed click's too; the simulation writes it, also inside a replayed trade update. */
static void test_ul_note(void) {
    static unsigned char build[0x400];
    static uint64_t noted[8];
    char out[1536], text[4096];
    uint64_t *at = noted;
    const uint64_t blocked0 = ul_blocked, replayed0 = ul_replayed, unmapped0 = ul_unmapped;
    const uint64_t display0 = ul_display_blocked;
    memset(build, 0, sizeof(build));
    *(uint64_t *)(build + 8) = 0x77;
    memcpy(build + 0x340, &at, 8);
    noted[5] = 3; /* the wares it holds */
    unsigned char *saved_page = ul_page;
    ul_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(ul_page);
    void *to = (void *)test_ul_note_native;
    unsigned char *t = ul_trampoline(UL_NOTE);
    t[0] = 0xff;
    t[1] = 0x25;
    memset(t + 2, 0, 4);
    memcpy(t + 6, &to, 8);
    memset(ul_callers, 0, sizeof(ul_callers));
    ul_mode = UL_KEY;
    test_ul_lua = 1;
    LONG64 rows = ul_rows;
    ul_note(build, NULL, 40.5);
    assert(!test_ul_note_calls && ul_lua[UL_NOTE] == 1 && ul_blocked == blocked0 + 1);
    assert(ul_rows == rows + 1 && ul_unmapped == unmapped0);
    assert(ul_row((uint64_t)rows, out, sizeof(out)) > 0 && strstr(out, " target=note class=none ") &&
           strstr(out, " lua=1 blocked=1 a1=4044400000000000 a2=77 state=0000000000000003 "));
    const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
    ul_note(build, NULL, 40.5);
    assert(!test_ul_note_calls && ul_lua[UL_NOTE] == 2 && ul_replayed == replayed0);
    ++ul_replayed_depth;
    ul_note(build, NULL, 41.5);
    --ul_replayed_depth;
    assert(test_ul_note_calls == 1 && test_ul_note_now == 41.5 && ul_replayed == replayed0 + 1);
    InterlockedExchange(&uirep_replaying, replaying);
    test_ul_lua = 0;
    ul_note(build, NULL, 42.5);
    assert(test_ul_note_calls == 2 && test_ul_note_now == 42.5 && ul_sim[UL_NOTE] == 1);
    assert(ul_callers_text(text, sizeof(text)) > 0 && !strcmp(text, "sites=1 full=0 n:1000/1001=1"));
    test_ul_stack.deep = 1;
    ul_note(build, NULL, 43.5);
    test_ul_stack.deep = 0;
    assert(test_ul_note_calls == 2 && ul_display_target[UL_NOTE] == 1);
    boot_phase = 2; /* loading: X4's own work */
    test_ul_lua = 1;
    ul_note(build, NULL, 44.5);
    boot_phase = 3;
    assert(test_ul_note_calls == 3);
    assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " note=2/1/0/1"));
    VirtualFree(ul_page, 0, MEM_RELEASE);
    ul_page = saved_page;
    ul_blocked = blocked0;
    ul_replayed = replayed0;
    ul_display_blocked = display0;
    ul_lua[UL_NOTE] = ul_sim[UL_NOTE] = ul_display_target[UL_NOTE] = 0;
    ul_rows = rows;
    ul_mode = UL_BLOCK;
    memset(ul_callers, 0, sizeof(ul_callers));
}
static struct {
    unsigned calls;
    double horizon;
    uint64_t a3, a4, answer[6];
} test_ul_filled;
static void *test_ul_need_native(void *container, double horizon, uint64_t a3, uint64_t a4) {
    (void)container;
    ++test_ul_filled.calls;
    test_ul_filled.horizon = horizon;
    test_ul_filled.a3 = a3;
    test_ul_filled.a4 = a4;
    return test_ul_filled.answer;
}
/* The table of the wares a container needs (0x420aa0): a menu's question reads the table the simulation left, or an
 * empty list; X4 fills it for the simulation, for a replayed order that cuts its limit to the table, for the question
 * that puts the container's tables back itself, and for a call of ours. */
static void test_ul_need(void) {
    static unsigned char box[0x1000];
    static uint64_t table[6];
    char out[1536], text[4096];
    void *at = table;
    const unsigned char *const menu = X4P(0x1e66f9), *const aside = X4P(0x424294);
    const unsigned char *const orders[2] = {X4P(0x42039e), X4P(0x42072e)};
    const uint64_t blocked0 = ul_blocked, replayed0 = ul_replayed, unmapped0 = ul_unmapped;
    const uint64_t display0 = ul_display_blocked;
    memset(box, 0, sizeof(box));
    memset(&test_ul_filled, 0, sizeof(test_ul_filled));
    *(uint64_t *)(box + 8) = 0x78;
    unsigned char *saved_page = ul_page;
    ul_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(ul_page);
    void *to = (void *)test_ul_need_native;
    unsigned char *t = ul_trampoline(UL_NEED);
    t[0] = 0xff;
    t[1] = 0x25;
    memset(t + 2, 0, 4);
    memcpy(t + 6, &to, 8);
    memset(ul_callers, 0, sizeof(ul_callers));
    ul_mode = UL_KEY;
    ul_need_clear();
    test_ul_lua = 1;
    LONG64 rows = ul_rows;
    /* No table yet, as after a load: an empty list, nothing made at the container. */
    const uint64_t *answer = ul_need_from(box, -1.0, 1, 0, menu);
    assert(!test_ul_filled.calls && answer[4] == 2 && !answer[5] && ul_needs.none == 1);
    assert(ul_lua[UL_NEED] == 1 && ul_blocked == blocked0 + 1 && !*(uint64_t *)(box + 0x940) && !box[0x931]);
    assert(ul_row((uint64_t)rows, out, sizeof(out)) > 0 && strstr(out, " target=need class=none ") &&
           strstr(out, " lua=1 blocked=1 a1=bff0000000000000 a2=0 state=ffffffffffffffff "));
    memcpy(box + 0x940, &at, 8);
    table[5] = 3; /* the wares it holds */
    assert(ul_need_from(box, -1.0, 1, 0, menu) == at && !test_ul_filled.calls && ul_needs.none == 1);
    box[0x931] = 1;
    assert(ul_state_of(UL_NEED, box) == 0x100000003ULL);
    assert(ul_need_from(box, 600.0, 1, 0, orders[0]) == at && !test_ul_filled.calls); /* not replayed */
    const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
    assert(ul_need_from(box, 600.0, 1, 0, menu) == at && !test_ul_filled.calls && ul_replayed == replayed0);
    for (unsigned i = 0; i < 2; i++) {
        assert(ul_need_from(box, 600.0 + i, 1, 0, orders[i]) == test_ul_filled.answer);
        assert(test_ul_filled.calls == i + 1 && test_ul_filled.horizon == 600.0 + i);
        assert(test_ul_filled.a3 == 1 && !test_ul_filled.a4 && ul_replayed == replayed0 + i + 1);
    }
    ++ul_replayed_depth;
    ul_need_from(box, 600.0, 1, 0, menu);
    --ul_replayed_depth;
    assert(test_ul_filled.calls == 3 && ul_replayed == replayed0 + 3);
    InterlockedExchange(&uirep_replaying, replaying);
    const uint64_t asked = ul_lua[UL_NEED];
    ul_need_from(box, 3600.0, 0, 0, aside); /* its tables come back from the caller */
    ul_need(box, 600.0, 1, 0);              /* the join, from this program and not from X4's image */
    assert(test_ul_filled.calls == 5 && ul_lua[UL_NEED] == asked && asked == 4);
    test_ul_lua = 0;
    ul_need_from(box, 600.0, 1, 0, menu);
    assert(test_ul_filled.calls == 6 && ul_sim[UL_NEED] == 1);
    assert(ul_callers_text(text, sizeof(text)) > 0 && !strcmp(text, "sites=1 full=0 w:1000/1001=1"));
    test_ul_stack.deep = 1;
    ul_need_from(box, 600.0, 1, 0, menu);
    test_ul_stack.deep = 0;
    assert(test_ul_filled.calls == 6 && ul_display_target[UL_NEED] == 1);
    boot_phase = 2; /* loading: X4's own work */
    test_ul_lua = 1;
    ul_need_from(box, 600.0, 1, 0, menu);
    boot_phase = 3;
    assert(test_ul_filled.calls == 7);
    assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " need=4/1/0/1 needcopies=0 needcopyus=0 neednone=1"));
    VirtualFree(ul_page, 0, MEM_RELEASE);
    ul_page = saved_page;
    ul_blocked = blocked0;
    ul_replayed = replayed0;
    ul_unmapped = unmapped0;
    ul_display_blocked = display0;
    ul_lua[UL_NEED] = ul_sim[UL_NEED] = ul_display_target[UL_NEED] = ul_needs.none = 0;
    ul_rows = rows;
    ul_mode = UL_BLOCK;
    memset(ul_callers, 0, sizeof(ul_callers));
}
/* X4's own: a kept number is the answer, otherwise it is worked out and kept. */
static struct {
    unsigned calls;
    int64_t money;
} test_ul_worked;
static int64_t test_ul_money_native(void *container) {
    int64_t kept;
    memcpy(&kept, (unsigned char *)container + 0x938, 8);
    if (kept < 0) {
        ++test_ul_worked.calls;
        kept = test_ul_worked.money;
        memcpy((unsigned char *)container + 0x938, &kept, 8);
    }
    return kept;
}
/* The money a container's production needs (0x425260): a look of a menu or the map is answered and keeps nothing at the
 * container; the simulation's question keeps the number, and everybody reads it from then on. */
static void test_ul_money(void) {
    static unsigned char boxes[2][0x1000];
    unsigned char *const box = boxes[0], *const other = boxes[1];
    char out[1536], text[4096];
    const uint64_t blocked0 = ul_blocked, replayed0 = ul_replayed, unmapped0 = ul_unmapped;
    const uint64_t display0 = ul_display_blocked, issued0 = stats.issued;
    int64_t *const kept = (int64_t *)(box + 0x938);
    memset(boxes, 0, sizeof(boxes));
    memset(&test_ul_worked, 0, sizeof(test_ul_worked));
    *(uint64_t *)(box + 8) = 0x91;
    *(uint64_t *)(other + 8) = 0x91 + UL_MONEY_SHOWN; /* the same place among the shown ones */
    *kept = *(int64_t *)(other + 0x938) = -1;
    unsigned char *saved_page = ul_page;
    ul_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(ul_page);
    void *to = (void *)test_ul_money_native;
    unsigned char *t = ul_trampoline(UL_MONEY);
    t[0] = 0xff;
    t[1] = 0x25;
    memset(t + 2, 0, 4);
    memcpy(t + 6, &to, 8);
    memset(ul_callers, 0, sizeof(ul_callers));
    ul_mode = UL_KEY;
    ul_money_clear();
    LONG64 rows = ul_rows;
    /* A script event's Lua, outside the menus' move: worked out at every look, nothing kept. */
    test_ul_lua = 1;
    test_ul_worked.money = 700;
    assert(ul_money(box) == 700 && *kept == -1 && test_ul_worked.calls == 1);
    assert(ul_lua[UL_MONEY] == 1 && ul_blocked == blocked0 + 1);
    assert(ul_row((uint64_t)rows, out, sizeof(out)) > 0 && strstr(out, " target=money class=none ") &&
           strstr(out, " lua=1 blocked=1 a1=0 a2=0 state=ffffffffffffffff "));
    test_ul_worked.money = 710;
    assert(ul_money(box) == 710 && *kept == -1 && test_ul_worked.calls == 2);
    /* The menus' move: one answer serves the redraws of a second, for this container alone. */
    ul_need_ui(1);
    test_ul_worked.money = 720;
    assert(ul_money(box) == 720 && test_ul_worked.calls == 3);
    test_ul_worked.money = 730;
    stats.issued = issued0 + UL_MONEY_STEPS - 1;
    assert(ul_money(box) == 720 && test_ul_worked.calls == 3 && *kept == -1);
    assert(ul_money(other) == 730 && test_ul_worked.calls == 4);
    assert(ul_money(box) == 730 && test_ul_worked.calls == 5); /* the other one took its place */
    test_ul_worked.money = 740;
    stats.issued += UL_MONEY_STEPS;
    assert(ul_money(box) == 740 && test_ul_worked.calls == 6);
    stats.issued = issued0; /* a world loaded again counts from below */
    test_ul_worked.money = 750;
    assert(ul_money(box) == 750 && test_ul_worked.calls == 7);
    ul_need_ui(0);
    assert(*kept == -1 && *(int64_t *)(other + 0x938) == -1 && ul_moneys.looks == 7);
    /* The map's drawing. */
    test_ul_lua = 0;
    test_ul_stack.deep = 1;
    assert(ul_money(box) == 750 && *kept == -1 && test_ul_worked.calls == 8 && ul_display_target[UL_MONEY] == 1);
    test_ul_stack.deep = 0;
    /* A replayed call reads it like a menu; the offers a replayed call renews have it kept. */
    test_ul_lua = 1;
    const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
    assert(ul_money(box) == 750 && *kept == -1 && ul_replayed == replayed0);
    ++ul_replayed_depth;
    assert(ul_money(box) == 750 && *kept == 750 && ul_replayed == replayed0 + 1);
    --ul_replayed_depth;
    InterlockedExchange(&uirep_replaying, replaying);
    /* Kept: everybody reads it, nobody is asked who they are. */
    const uint64_t asked = ul_lua[UL_MONEY];
    const unsigned calls = test_ul_worked.calls;
    test_ul_worked.money = 800;
    assert(ul_money(box) == 750 && ul_lua[UL_MONEY] == asked && test_ul_worked.calls == calls);
    *kept = 0; /* a station that needs nothing */
    assert(ul_money(box) == 0 && ul_lua[UL_MONEY] == asked && test_ul_worked.calls == calls);
    /* The simulation. */
    test_ul_lua = 0;
    *kept = -1;
    assert(ul_money(box) == 800 && *kept == 800 && ul_sim[UL_MONEY] == 1);
    assert(ul_callers_text(text, sizeof(text)) > 0 && !strcmp(text, "sites=1 full=0 p:1000/1001=1"));
    boot_phase = 2; /* loading: X4's own work */
    test_ul_lua = 1;
    *kept = -1;
    assert(ul_money(box) == 800 && *kept == 800);
    boot_phase = 3;
    assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " money=9/1/0/1 moneylooks=9 moneyus="));
    VirtualFree(ul_page, 0, MEM_RELEASE);
    ul_page = saved_page;
    ul_money_clear();
    stats.issued = issued0;
    ul_blocked = blocked0;
    ul_replayed = replayed0;
    ul_unmapped = unmapped0;
    ul_display_blocked = display0;
    ul_lua[UL_MONEY] = ul_sim[UL_MONEY] = ul_display_target[UL_MONEY] = 0;
    ul_rows = rows;
    ul_mode = UL_BLOCK;
    memset(ul_callers, 0, sizeof(ul_callers));
}
/* X4's pruning of a ship's orders (0x1080770), here: the last order goes. */
static unsigned test_ul_orders_calls;
static void test_ul_orders_native(void *queue) {
    ++test_ul_orders_calls;
    uint64_t *end = (uint64_t *)((unsigned char *)queue + 8);
    if (*end != *(uint64_t *)queue) {
        *end -= 8;
    }
}
/* The orders whose trade is gone: a menu's or the map's look leaves them in the queue; the simulation takes them away,
 * and so does a replayed click, on every client. */
static void test_ul_orders(void) {
    static unsigned char ship[0x600], order[3][0x80];
    static unsigned char *queue[3];
    char out[1536], text[4096];
    const uint64_t blocked0 = ul_blocked, replayed0 = ul_replayed, unmapped0 = ul_unmapped;
    const uint64_t display0 = ul_display_blocked;
    memset(ship, 0, sizeof(ship));
    memset(order, 0, sizeof(order));
    unsigned char **const range = (unsigned char **)(ship + X4_OFF_CONTROLLABLE_ORDERS);
    for (unsigned i = 0; i < 3; i++) {
        queue[i] = order[i];
    }
    range[0] = (unsigned char *)queue;
    range[1] = (unsigned char *)(queue + 3);
    *(uint64_t *)(ship + 8) = 0x92;
    *(uint64_t *)(ship + X4_OFF_CONTROLLABLE_CURRENT_ORDER_INDEX) = 1;
#define TEST_UL_LEFT ((unsigned)((range[1] - range[0]) / 8))
    unsigned char *saved_page = ul_page;
    ul_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(ul_page);
    void *to = (void *)test_ul_orders_native;
    unsigned char *t = ul_trampoline(UL_ORDERS);
    t[0] = 0xff;
    t[1] = 0x25;
    memset(t + 2, 0, 4);
    memcpy(t + 6, &to, 8);
    memset(ul_callers, 0, sizeof(ul_callers));
    test_ul_orders_calls = 0;
    ul_mode = UL_KEY;
    test_ul_lua = 1;
    const LONG64 rows = ul_rows;
    /* No order with a trade: X4's own look, which finds nothing to do; nobody is asked who they are. */
    assert(!ul_orders_trade(range));
    range[1] = range[0];
    ul_orders(range);
    assert(test_ul_orders_calls == 1 && !ul_lua[UL_ORDERS] && ul_rows == rows);
    range[1] = range[0] + 24;
    /* A menu, and the map. */
    *(uint64_t *)(order[2] + UL_ORDER_TRADE) = 0x1234;
    assert(ul_orders_trade(range));
    ul_orders(range);
    assert(test_ul_orders_calls == 1 && TEST_UL_LEFT == 3 && ul_lua[UL_ORDERS] == 1 && ul_blocked == blocked0 + 1);
    assert(ul_row((uint64_t)rows, out, sizeof(out)) > 0 && strstr(out, " target=orders class=none ") &&
           strstr(out, " lua=1 blocked=1 a1=0 a2=0 state=0000000100000003 "));
    test_ul_lua = 0;
    test_ul_stack.deep = 1;
    ul_orders(range);
    test_ul_stack.deep = 0;
    assert(test_ul_orders_calls == 1 && TEST_UL_LEFT == 3 && ul_display_target[UL_ORDERS] == 1);
    /* The simulation. */
    ul_orders(range);
    assert(test_ul_orders_calls == 2 && TEST_UL_LEFT == 2 && ul_sim[UL_ORDERS] == 1);
    assert(ul_callers_text(text, sizeof(text)) > 0 && !strcmp(text, "sites=1 full=0 o:1000/1001=1"));
    /* A replayed click. */
    test_ul_lua = 1;
    range[1] = range[0] + 24;
    const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
    ul_orders(range);
    InterlockedExchange(&uirep_replaying, replaying);
    assert(test_ul_orders_calls == 3 && TEST_UL_LEFT == 2 && ul_replayed == replayed0 + 1);
    boot_phase = 2; /* loading: X4's own work */
    range[1] = range[0] + 24;
    ul_orders(range);
    boot_phase = 3;
    assert(test_ul_orders_calls == 4 && TEST_UL_LEFT == 2);
#undef TEST_UL_LEFT
    assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " orders=1/1/0/1"));
    VirtualFree(ul_page, 0, MEM_RELEASE);
    ul_page = saved_page;
    ul_blocked = blocked0;
    ul_replayed = replayed0;
    ul_unmapped = unmapped0;
    ul_display_blocked = display0;
    ul_lua[UL_ORDERS] = ul_sim[UL_ORDERS] = ul_display_target[UL_ORDERS] = 0;
    ul_rows = rows;
    ul_mode = UL_BLOCK;
    memset(ul_callers, 0, sizeof(ul_callers));
}
/* A container's reservations (+0x980), here: each is over when its last byte says so. X4's look adds up what holds,
 * takes off those that are over and, for the cargo, asks for the amounts inside. */
static struct {
    unsigned calls, taken;
    uint64_t args[6];
} test_ul_looked;
static uint8_t test_ul_reserved_over(void *unused, const void *entry) {
    (void)unused;
    return ((const unsigned char *)entry)[UL_RESERVED_ENTRY - 1];
}
static uint64_t test_ul_reserved_native(void *container, void *a2, void *a3, uint64_t a4, uint64_t a5, uint64_t a6,
                                        uint64_t a7) {
    unsigned char **const list = (unsigned char **)((unsigned char *)container + UL_RESERVED_LIST);
    uint64_t sum = 0;
    ++test_ul_looked.calls;
    test_ul_looked.args[0] = (uint64_t)(uintptr_t)a2;
    test_ul_looked.args[1] = (uint64_t)(uintptr_t)a3;
    test_ul_looked.args[2] = a4;
    test_ul_looked.args[3] = a5;
    test_ul_looked.args[4] = a6;
    test_ul_looked.args[5] = a7;
    for (unsigned char *entry = list[0]; entry != list[1];) {
        if (!test_ul_reserved_over(NULL, entry)) {
            sum += *(uint32_t *)(entry + 0x20);
            entry += UL_RESERVED_ENTRY;
            continue;
        }
        ++test_ul_looked.taken;
        memmove(entry, entry + UL_RESERVED_ENTRY, (size_t)(list[1] - entry) - UL_RESERVED_ENTRY);
        list[1] -= UL_RESERVED_ENTRY;
    }
    return sum;
}
static uint64_t test_ul_cargo_after_native(void *container, uint64_t orders) {
    const unsigned calls = test_ul_looked.calls;
    const uint64_t asked = ul_lua[UL_RESERVED];
    const uint64_t sum = ul_reserved(container, NULL, NULL, 0, 0, 0, 0);
    /* the list at the container has none that is over: X4's own look, nobody is asked */
    assert(test_ul_looked.calls == calls + 1 && ul_lua[UL_RESERVED] == asked);
    return orders + test_ul_reserved_native(container, NULL, NULL, 0, 0, 0, 0) + sum;
}
/* The four reservations and the list of them are as they were. */
static int test_ul_reserved_whole(unsigned char *const *list, const unsigned char *entries,
                                  const unsigned char *before) {
    return list[0] == entries && list[1] == entries + 4 * UL_RESERVED_ENTRY && list[2] == list[1] &&
           !memcmp(entries, before, 4 * UL_RESERVED_ENTRY) && !test_ul_looked.taken;
}
/* Reservations that are over: a menu's or the map's look counts the others and leaves the list as it is, and so does a
 * replayed question; the simulation's look takes them off, and so does a replayed update. */
static void test_ul_reserved(void) {
    static unsigned char box[0x1000], entries[4 * UL_RESERVED_ENTRY], before[sizeof(entries)];
    char out[1536], text[4096];
    const uint64_t blocked0 = ul_blocked, replayed0 = ul_replayed, unmapped0 = ul_unmapped;
    const uint64_t display0 = ul_display_blocked;
    unsigned char **const list = (unsigned char **)(box + UL_RESERVED_LIST);
    memset(box, 0, sizeof(box));
    memset(entries, 0, sizeof(entries));
    memset(&test_ul_looked, 0, sizeof(test_ul_looked));
    *(uint64_t *)(box + 8) = 0x93;
    for (unsigned i = 0; i < 4; i++) {
        *(uint32_t *)(entries + i * UL_RESERVED_ENTRY + 0x20) = 10u << i;
    }
    list[0] = entries;
    list[1] = list[2] = entries + sizeof(entries);
    unsigned char *saved_page = ul_page;
    ul_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(ul_page);
    void *const natives[3] = {(void *)test_ul_reserved_native, (void *)test_ul_reserved_native,
                              (void *)test_ul_cargo_after_native};
    for (unsigned i = 0; i < 3; i++) {
        unsigned char *t = ul_trampoline(UL_RESERVED + i);
        t[0] = 0xff;
        t[1] = 0x25;
        memset(t + 2, 0, 4);
        memcpy(t + 6, &natives[i], 8);
    }
    memset(ul_callers, 0, sizeof(ul_callers));
    ul_mode = UL_KEY;
    ul_reserved_clear();
    ul_reserves.over = test_ul_reserved_over;
    const LONG64 rows = ul_rows;
    /* None is over: X4's own look, the arguments as they came, nobody is asked who they are. */
    test_ul_lua = 1;
    assert(ul_reserved(box, entries, before, 4, 5, 6, 7) == 150 && test_ul_looked.calls == 1);
    assert(test_ul_looked.args[0] == (uint64_t)(uintptr_t)entries &&
           test_ul_looked.args[1] == (uint64_t)(uintptr_t)before && test_ul_looked.args[2] == 4 &&
           test_ul_looked.args[3] == 5 && test_ul_looked.args[4] == 6 && test_ul_looked.args[5] == 7);
    assert(!ul_lua[UL_RESERVED] && ul_rows == rows && !ul_reserves.looks);
    /* A menu: the first and the third are over. */
    entries[UL_RESERVED_ENTRY - 1] = entries[3 * UL_RESERVED_ENTRY - 1] = 1;
    memcpy(before, entries, sizeof(entries));
    assert(ul_reserved(box, NULL, NULL, 4, 5, 6, 7) == 100 && test_ul_reserved_whole(list, entries, before));
    assert(ul_reserves.looks == 1 && ul_reserves.left == 2 && test_ul_looked.args[2] == 4 &&
           test_ul_looked.args[5] == 7);
    assert(ul_lua[UL_RESERVED] == 1 && ul_blocked == blocked0 + 1);
    assert(ul_row((uint64_t)rows, out, sizeof(out)) > 0 && strstr(out, " target=reserved class=none ") &&
           strstr(out, " lua=1 blocked=1 a1=2 a2=0 state=0000000000000004 "));
    assert(ul_reserved_all(box, NULL, NULL, 4, 5, 6, 7) == 100 && test_ul_reserved_whole(list, entries, before));
    assert(ul_lua[UL_RESERVED_ALL] == 1);
    assert(ul_cargo_after(box, 1000) == 1200 && test_ul_reserved_whole(list, entries, before));
    assert(ul_lua[UL_CARGO_AFTER] == 1);
    /* The map's drawing. */
    test_ul_lua = 0;
    test_ul_stack.deep = 1;
    assert(ul_reserved(box, NULL, NULL, 0, 0, 0, 0) == 100 && test_ul_reserved_whole(list, entries, before));
    assert(ul_display_target[UL_RESERVED] == 1);
    test_ul_stack.deep = 0;
    /* A replayed question; then one inside a replayed update. */
    test_ul_lua = 1;
    const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
    assert(ul_reserved(box, NULL, NULL, 0, 0, 0, 0) == 100 && test_ul_reserved_whole(list, entries, before));
    assert(ul_replayed == replayed0);
    ++ul_replayed_depth;
    assert(ul_reserved_all(box, NULL, NULL, 0, 0, 0, 0) == 100 && test_ul_looked.taken == 2 &&
           list[1] == entries + 2 * UL_RESERVED_ENTRY && ul_replayed == replayed0 + 1);
    --ul_replayed_depth;
    InterlockedExchange(&uirep_replaying, replaying);
    /* All of them are over, for a menu and then for the simulation. */
    entries[UL_RESERVED_ENTRY - 1] = entries[2 * UL_RESERVED_ENTRY - 1] = 1;
    test_ul_looked.taken = 0;
    assert(ul_reserved(box, NULL, NULL, 0, 0, 0, 0) == 0 && !test_ul_looked.taken &&
           list[1] == entries + 2 * UL_RESERVED_ENTRY);
    test_ul_lua = 0;
    assert(ul_reserved(box, NULL, NULL, 0, 0, 0, 0) == 0 && test_ul_looked.taken == 2 && list[1] == entries &&
           ul_sim[UL_RESERVED] == 1);
    assert(ul_callers_text(text, sizeof(text)) > 0 && !strcmp(text, "sites=1 full=0 r:1000/1001=1"));
    /* Loading: X4's own work. */
    list[1] = entries + UL_RESERVED_ENTRY;
    boot_phase = 2;
    test_ul_lua = 1;
    assert(ul_reserved(box, NULL, NULL, 0, 0, 0, 0) == 0 && test_ul_looked.taken == 3 && list[1] == entries);
    boot_phase = 3;
    assert(ul_status(out, sizeof(out)) > 0 &&
           strstr(out, " reserved=5/1/0/1 reservedlooks=6 reservedleft=12"));
    VirtualFree(ul_page, 0, MEM_RELEASE);
    ul_page = saved_page;
    ul_reserves.over = NULL;
    ul_reserved_clear();
    ul_blocked = blocked0;
    ul_replayed = replayed0;
    ul_unmapped = unmapped0;
    ul_display_blocked = display0;
    for (unsigned i = UL_RESERVED; i <= UL_CARGO_AFTER; i++) {
        ul_lua[i] = ul_sim[i] = ul_display_target[i] = 0;
    }
    ul_rows = rows;
    ul_mode = UL_BLOCK;
    memset(ul_callers, 0, sizeof(ul_callers));
}
/* The menus' own copies: a container the simulation made no tables for yet, or whose tables are not up to date. */
static struct {
    unsigned char *box[2];
    uint64_t made[2][6];
    unsigned calls, drops;
    const void *dropped[4];
    int none;
} test_ul_copies;
static void *test_ul_copies_native(void *container, double horizon, uint64_t a3, uint64_t a4) {
    unsigned char *const c = container;
    void *const tables[2] = {test_ul_copies.made[0], test_ul_copies.made[1]};
    (void)horizon, (void)a3, (void)a4;
    ++test_ul_copies.calls;
    assert(!*(uint64_t *)(c + 0x940) && !*(uint64_t *)(c + 0x948) && !c[0x931]);
    if (test_ul_copies.none) {
        return NULL;
    }
    memcpy(c + 0x940, tables, 16);
    c[0x931] = 1;
    return tables[0];
}
static uint64_t test_ul_copies_trade(void *container, uint64_t force, uint64_t a3, uint64_t a4) {
    (void)force, (void)a3, (void)a4;
    return !ul_needs.count && !((unsigned char *)container)[0x931] ? 7 : 0;
}
static void test_ul_copies_drop(void *table) {
    assert(test_ul_copies.drops < 4);
    test_ul_copies.dropped[test_ul_copies.drops++] = table;
}
static void *test_ul_copies_find(uint64_t id) {
    return id == 0x81 || id == 0x82 ? test_ul_copies.box[id - 0x81] : NULL;
}
static DWORD WINAPI test_ul_copies_other(void *box) {
    ul_need_ui(1); /* a second move beside the owner's: refused */
    ul_need_probe(1);
    ul_need_simulation();
    ul_need_ui(0);
    return ul_needs.count == 1 && !ul_needs.probe && *(void **)((unsigned char *)box + 0x940) == test_ul_copies.made[0]
                   ? 0
                   : 1;
}
static void test_ul_need_copies(void) {
    static unsigned char boxes[2][0x1000];
    static uint64_t left[2][6];
    unsigned char *const box = boxes[0];
    void *const old[2] = {left[0], left[1]};
    const uint64_t blocked0 = ul_blocked, none0 = ul_needs.none, copies0 = ul_needs.copies;
    const unsigned char *const menu = X4P(0x1e66f9);
    char out[1536];
    LONG64 rows = ul_rows;
    memset(boxes, 0, sizeof(boxes));
    memset(&test_ul_copies, 0, sizeof(test_ul_copies));
    for (unsigned i = 0; i < 2; i++) {
        *(uint64_t *)(boxes[i] + 8) = 0x81 + i;
        test_ul_copies.box[i] = boxes[i];
    }
    unsigned char *saved_page = ul_page;
    ul_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
    assert(ul_page);
    void *const natives[2] = {(void *)test_ul_copies_native, (void *)test_ul_copies_trade};
    for (unsigned i = 0; i < 2; i++) {
        unsigned char *t = ul_trampoline(i ? UL_TRADE : UL_NEED);
        t[0] = 0xff;
        t[1] = 0x25;
        memset(t + 2, 0, 4);
        memcpy(t + 6, &natives[i], 8);
    }
    ul_needs.drop = test_ul_copies_drop;
    ul_needs.find = test_ul_copies_find;
    ul_mode = UL_KEY;
    test_ul_lua = 1;
    /* No table yet, as after a load: the menu reads its copy at the container until X4's move ends. */
    ul_need_ui(1);
    assert(ul_need_from(box, -1.0, 1, 0, menu) == test_ul_copies.made[0] && test_ul_copies.calls == 1);
    assert(*(void **)(box + 0x940) == test_ul_copies.made[0] && box[0x931] == 1 && ul_needs.count == 1);
    assert(ul_need_from(box, -1.0, 1, 0, menu) == test_ul_copies.made[0] && test_ul_copies.calls == 1);
    HANDLE other = CreateThread(NULL, 0, test_ul_copies_other, box, 0, NULL);
    DWORD failed = 1;
    assert(other && WaitForSingleObject(other, INFINITE) == WAIT_OBJECT_0 && GetExitCodeThread(other, &failed));
    CloseHandle(other);
    assert(!failed && !test_ul_copies.drops);
    ul_need_ui(0);
    assert(!*(uint64_t *)(box + 0x940) && !*(uint64_t *)(box + 0x948) && !box[0x931] && !ul_needs.owner);
    assert(test_ul_copies.drops == 2 && test_ul_copies.dropped[0] == test_ul_copies.made[0] &&
           test_ul_copies.dropped[1] == test_ul_copies.made[1]);
    /* Tables that are not up to date: the simulation's lie there again when the probe's frame begins, and inside that
     * frame a question makes no copy. */
    test_ul_copies.drops = 0;
    memcpy(box + 0x940, old, 16);
    ul_need_ui(1);
    assert(ul_need_from(box, -1.0, 1, 0, menu) == test_ul_copies.made[0] && test_ul_copies.calls == 2);
    ul_need_probe(1);
    assert(!memcmp(box + 0x940, old, 16) && !box[0x931] && test_ul_copies.drops == 2);
    assert(ul_need_from(box, -1.0, 1, 0, menu) == old[0] && test_ul_copies.calls == 2 && !ul_needs.count);
    ul_need_probe(0);
    /* A call of the simulation in the middle of the move finds its own. */
    test_ul_copies.drops = 0;
    assert(ul_need_from(box, -1.0, 1, 0, menu) == test_ul_copies.made[0] && ul_needs.count == 1);
    const uint64_t trades0 = ul_sim[UL_TRADE];
    test_ul_lua = 0; /* its own update of the trade offers, run as is */
    ul_mode = UL_BLOCK;
    assert(ul_trade(box, 0, 0, 0) == 7);
    ul_mode = UL_KEY;
    test_ul_lua = 1;
    ul_sim[UL_TRADE] = trades0;
    memset(ul_callers, 0, sizeof(ul_callers));
    assert(!memcmp(box + 0x940, old, 16) && !box[0x931] && test_ul_copies.drops == 2 && !ul_needs.count);
    /* A container that went away in between: it freed the copy, the kept tables are freed here. */
    test_ul_copies.drops = 0;
    assert(ul_need_from(box, -1.0, 1, 0, menu) == test_ul_copies.made[0]);
    test_ul_copies.box[0] = NULL;
    ul_need_ui(0);
    assert(test_ul_copies.drops == 2 && test_ul_copies.dropped[0] == old[0] && test_ul_copies.dropped[1] == old[1]);
    /* X4 made none; and a container the game does not know by its number is left alone. */
    test_ul_copies.drops = 0;
    test_ul_copies.none = 1;
    ul_need_ui(1);
    const uint64_t *answer = ul_need_from(boxes[1], -1.0, 1, 0, menu);
    assert(answer[4] == 2 && !answer[5] && !ul_needs.count && test_ul_copies.calls == 5 && !boxes[1][0x931]);
    test_ul_copies.box[1] = NULL;
    answer = ul_need_from(boxes[1], -1.0, 1, 0, menu);
    assert(answer[4] == 2 && !answer[5] && test_ul_copies.calls == 5 && ul_needs.none == none0 + 1);
    ul_need_ui(0);
    assert(ul_needs.copies == copies0 + 5 && !test_ul_copies.drops);
    LARGE_INTEGER second;
    assert(QueryPerformanceFrequency(&second));
    ul_needs.copies = 5;
    ul_needs.none = 1;
    ul_needs.ticks = 2 * second.QuadPart;
    assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " needcopies=5 needcopyus=2000000 neednone=1"));
    VirtualFree(ul_page, 0, MEM_RELEASE);
    ul_page = saved_page;
    ul_needs.drop = NULL;
    ul_needs.find = NULL;
    ul_need_clear();
    ul_blocked = blocked0;
    ul_lua[UL_NEED] = 0;
    ul_rows = rows;
    ul_mode = UL_BLOCK;
    test_ul_lua = 0;
}
static void test_ui_lazy(void) {
    uint64_t saved_issued = stats.issued;
    DWORD saved_ui = ui_thread, saved_main = main_thread;
    uint32_t saved_active = stats.active;
    int saved_boot = boot_mode, saved_phase = boot_phase;
    int saved_ids = world_identity_installed;
    world_identity_entry *prior = world_identities;
    unsigned prior_count = world_identity_count;
    LONG prior_sealed = world_identity_sealed;
    world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                    MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(world_identities);
    world_identity_count = 0;
    world_identity_sealed = 0;
    assert(world_identity_record(0xa0001, 0x1f2df));
    static unsigned char station[0xb00];
    memset(station, 0, sizeof(station));
    *(uint64_t *)(station + 8) = 0xa0001;
    *(uint32_t *)(station + 0x680) = 17;
    ul_row_t *saved_ring = ul_ring;
    ul_ring = VirtualAlloc(NULL, sizeof(ul_row_t) * UL_RING, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(ul_ring);
    /* Read the ring before any real query, including a slot whose writer has not published it. */
    {
        char line[256] = "old";
        ul_rows = 0;
        assert(!ul_row(0, line, sizeof(line)) && !strcmp(line, "old"));
        ul_rows = UL_RING + 1;
        assert(ul_row(0, line, sizeof(line)) > 0 && !strcmp(line, "index=0 evicted=1 next=1"));
        assert(!ul_row(UL_RING, line, sizeof(line)) && !strcmp(line, "index=0 evicted=1 next=1"));
        ul_ring[0].target = ul_ring[0].klass = 255;
        for (unsigned i = 0; i < UL_CHAIN; i++) {
            ul_ring[0].chain[i] = 10 + i;
        }
        InterlockedExchange64(&ul_ring[0].ready, UL_RING);
        int n = ul_row(UL_RING, line, sizeof(line));
        assert(n > 0 && strstr(line, " target=cargo class=none "));
        assert(strstr(line, " chain=0000000a,0000000b,0000000c,0000000d,0000000e,0000000f other=0"));
        char short_line[8];
        assert(ul_row(UL_RING, short_line, sizeof(short_line)) == 0);
        assert(!memcmp(short_line, line, sizeof(short_line) - 1) && !short_line[sizeof(short_line) - 1]);
        memset(ul_ring, 0, sizeof(*ul_ring));
        ul_rows = 0;
    }
    ul_from_lua_fn = test_ul_from_lua;
    memset(ul_lua, 0, sizeof(ul_lua));
    memset(ul_sim, 0, sizeof(ul_sim));
    ul_blocked = ul_unmapped = 0;
    ul_rows = 0;
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 3;
    stats.issued = 1077;
    ui_thread = GetCurrentThreadId();
    main_thread = ui_thread + 1;
    /* Off: never a UI query. */
    ul_mode = UL_OFF;
    test_ul_lua = 1;
    assert(!ul_ui_query(UL_TRADE, station, 0, 0) && !ul_rows);
    /* Simulation calls (no Lua on the stack) run natively and are counted. */
    ul_mode = UL_BLOCK;
    test_ul_lua = 0;
    assert(!ul_ui_query(UL_TRADE, station, 0, 0) && ul_sim[UL_TRADE] == 1 && !ul_rows);
    /* Simulation calls are counted per call site (chain[0], chain[1]). */
    {
        static char text[4096];
        memset(ul_callers, 0, sizeof(ul_callers));
        ul_callers_full = 0;
        test_ul_lua = 0;
        assert(!ul_ui_query(UL_TRADE, station, 0, 0) && !ul_ui_query(UL_CARGO, station, 0, 0) &&
               !ul_ui_query(UL_TRADE, station, 0, 0));
        assert(ul_callers_text(text, sizeof(text)) > 0 &&
               !strcmp(text, "sites=2 full=0 c:1000/1001=1 t:1000/1001=2"));
        ul_sim[UL_TRADE] = 1;
        ul_sim[UL_CARGO] = 0;
    }
    /* A UI query: blocked, counted, one row with the portable key. */
    test_ul_lua = 1;
    assert(ul_ui_query(UL_TRADE, station, 0, 0) && ul_lua[UL_TRADE] == 1 && ul_blocked == 1 && ul_rows == 1);
    char out[512];
    assert(ul_row(0, out, sizeof(out)) > 0 &&
           strstr(out, "tick=1077 target=trade class=saved key=000000000001f2df lua=1 blocked=1 ") &&
           strstr(out, " chain=00001000,00001001"));
    /* observe: counted and recorded, not blocked. */
    ul_mode = UL_OBSERVE;
    assert(!ul_ui_query(UL_CARGO, station, 0, 0) && ul_lua[UL_CARGO] == 1 && ul_blocked == 1 && ul_rows == 2);
    assert(ul_row(1, out, sizeof(out)) > 0 && strstr(out, " target=cargo ") && strstr(out, " blocked=0 "));
    /* Loading frames and other threads: native, uncounted. */
    ul_mode = UL_BLOCK;
    boot_phase = 2;
    assert(!ul_ui_query(UL_UNITS, station, 0, 0));
    /* The menus beside the load, on the main thread: held and counted, without a row. Not in a game without a session, and
     * not what X4 does there itself. */
    {
        const uint64_t looks = ul_lua[UL_UNITS], early = ul_early;
        const LONG64 rows = ul_rows;
        main_thread = GetCurrentThreadId();
        assert(ul_ui_query(UL_UNITS, station, 0, 0) && ul_ui_query(UL_CARGO, station, 0, 1) && ul_early == early + 2);
        test_ul_lua = 0;
        assert(!ul_ui_query(UL_UNITS, station, 0, 0));
        test_ul_lua = 1;
        ul_mode = UL_OBSERVE;
        assert(!ul_ui_query(UL_UNITS, station, 0, 0));
        ul_mode = UL_BLOCK;
        boot_mode = 0;
        assert(!ul_ui_query(UL_UNITS, station, 0, 0));
        boot_mode = 1;
        assert(ul_early == early + 2 && ul_lua[UL_UNITS] == looks && ul_rows == rows);
        main_thread = ui_thread + 1;
    }
    boot_phase = 3;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!ul_ui_query(UL_UNITS, station, 0, 0));
    ui_thread = GetCurrentThreadId();
    /* units blocked: the cached total. */
    assert(ul_units(station, NULL, 0) == 17 && ul_lua[UL_UNITS] == 1);
    static unsigned char ship[0x40];
    memset(ship, 0, sizeof(ship));
    *(uint64_t *)(ship + 8) = 0x9999;
    assert(ul_ui_query(UL_CARGO, ship, 0, 0) && ul_unmapped == 1);
    /* A replayed call that forces the cargo update is the simulation's step on every client: it runs, uncounted as a UI query. */
    {
        const uint64_t lua0 = ul_lua[UL_CARGO], blocked0 = ul_blocked, replayed0 = ul_replayed;
        const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
        assert(!ul_ui_query(UL_CARGO, station, 0, 1) && ul_replayed == replayed0 + 1 &&
               ul_lua[UL_CARGO] == lua0 && ul_blocked == blocked0);
        InterlockedExchange(&uirep_replaying, replaying);
    }
    assert(ul_status(out, sizeof(out)) > 0 &&
           strstr(out, "mode=block frame=1077 lua=2/1/1 sim=0/1/0 other=0/0/1 blocked=3 unmapped=1 "));
    /* Replayed forced trade offer updates (e.g. SetContainerBuildMethod -> UpdateTradeOffers(this, 1, 0))
     * are simulation steps on every client; unforced or non-replayed forced trade queries stay blocked. */
    {
        const uint64_t lua_t0 = ul_lua[UL_TRADE], lua_c0 = ul_lua[UL_CARGO];
        const uint64_t blocked0 = ul_blocked, replayed0 = ul_replayed;
        assert(ul_ui_query(UL_TRADE, station, 1, 0) && ul_lua[UL_TRADE] == lua_t0 + 1 &&
               ul_blocked == blocked0 + 1);
        const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
        assert(!ul_ui_query(UL_TRADE, station, 1, 0) && ul_replayed == replayed0 + 1 &&
               ul_lua[UL_TRADE] == lua_t0 + 1 && ul_blocked == blocked0 + 1);
        assert(ul_ui_query(UL_TRADE, station, 0, 0) && ul_lua[UL_TRADE] == lua_t0 + 2 &&
               ul_blocked == blocked0 + 2);
        assert(ul_ui_query(UL_TRADE, station, 0x100, 0) && ul_lua[UL_TRADE] == lua_t0 + 3 &&
               ul_blocked == blocked0 + 3);
        assert(ul_ui_query(UL_CARGO, station, 0, 0) && ul_lua[UL_CARGO] == lua_c0 + 1 &&
               ul_blocked == blocked0 + 4);
        InterlockedExchange(&uirep_replaying, replaying);
        ul_lua[UL_TRADE] = lua_t0;
        ul_lua[UL_CARGO] = lua_c0;
        ul_blocked = blocked0;
        ul_replayed = replayed0;
    }
    /* A container's builds (0x4280e0): a menu's question does not bring them up to date; the simulation's does; a
     * replayed call's does, forced or not; the row's state is the time the builds were last brought to (+0xa58). */
    {
        const uint64_t blocked0 = ul_blocked, replayed0 = ul_replayed;
        uint64_t bits;
        double t = 40.5;
        memcpy(&bits, &t, 8);
        *(double *)(station + 0xa58) = 40.0;
        LONG64 rows = ul_rows;
        test_ul_lua = 1;
        assert(ul_ui_query(UL_BUILD, station, bits, 0) && ul_lua[UL_BUILD] == 1 &&
               ul_blocked == blocked0 + 1 && ul_rows == rows + 1);
        assert(ul_row((uint64_t)rows, out, sizeof(out)) > 0 &&
               strstr(out,
                      " target=build class=saved key=000000000001f2df lua=1 blocked=1 a1=4044400000000000 a2=0 state=4044000000000000 "));
        assert(ul_ui_query(UL_BUILD, station, bits, 1) &&
               ul_lua[UL_BUILD] == 2);                    /* a forced question of a menu too */
        ul_build(station, t, 0);
        assert(ul_lua[UL_BUILD] == 3 && *(double *)(station + 0xa58) == 40.0); /* the entry: nothing ran */
        const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
        assert(!ul_ui_query(UL_BUILD, station, bits, 0) && ul_replayed == replayed0 + 1 &&
               ul_lua[UL_BUILD] == 3);
        InterlockedExchange(&uirep_replaying, replaying);
        test_ul_lua = 0;
        assert(!ul_ui_query(UL_BUILD, station, bits, 0) && ul_sim[UL_BUILD] == 1);
        test_ul_lua = 1;
        assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " build=3/1/0"));
        ul_blocked = blocked0;
        ul_replayed = replayed0;
        ul_lua[UL_BUILD] = 0;
        ul_sim[UL_BUILD] = 0;
        memset(ul_callers, 0, sizeof(ul_callers));
    }
    test_ul_note();
    test_ul_note_sum();
    test_ul_need();
    test_ul_need_copies();
    test_ul_money();
    test_ul_orders();
    test_ul_reserved();
    /* The map's refresh of a shown ship (0xdcaa00): nothing in a session's admitted frames, whoever is on the stack
     * (the map's update is native code); outside them, and in 'observe', X4's routine runs. */
    {
        unsigned char *saved_page = ul_page;
        ul_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
        assert(ul_page);
        /* the trampoline jumps to a stand-in that notes its arguments */
        {
            void *to = (void *)test_ul_map_native;
            unsigned char *t = ul_trampoline(UL_MAP);
            t[0] = 0xff;
            t[1] = 0x25;
            memset(t + 2, 0, 4);
            memcpy(t + 6, &to, 8);
        }
        test_ul_map_calls = 0;
        ul_map_blocked = ul_map_passed = 0;
        ul_mode = UL_BLOCK;
        test_ul_lua = 0;
        ul_map(station, ship);
        assert(ul_map_blocked == 1 && !ul_map_passed && !test_ul_map_calls);
        test_ul_lua = 1;
        ul_map(station, ship);
        assert(ul_map_blocked == 2 && !test_ul_map_calls);
        ul_mode = UL_KEY;
        ul_map(station, ship);
        assert(ul_map_blocked == 3 && !test_ul_map_calls);
        boot_phase = 2;
        ul_map(station, ship);
        assert(ul_map_blocked == 3 && ul_map_passed == 1 && test_ul_map_calls == 1 &&
               test_ul_map_ship == ship);
        boot_phase = 3;
        ul_mode = UL_OBSERVE;
        ul_map(station, ship);
        assert(ul_map_blocked == 3 && ul_map_passed == 2 && test_ul_map_calls == 2);
        ul_mode = UL_BLOCK;
        assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " map=3/2"));
        ul_map_blocked = ul_map_passed = 0;
        test_ul_lua = 1;
        /* The map's own storage query (0x3f9760 called at 0xdd081a, no Lua on the stack): skipped like a Lua query in
         * 'block' and 'key', counted and run in 'observe'; any other native caller stays a simulation call. */
        {
            uint64_t sim0 = ul_sim[UL_CARGO], lua0 = ul_lua[UL_CARGO], blocked0 = ul_blocked;
            ul_display_blocked = ul_display_passed = 0;
            test_ul_lua = 0;
            test_ul_site = 0xdd081fu;
            ul_mode = UL_BLOCK;
            assert(ul_ui_query(UL_CARGO, station, 1, 0) == 1 && ul_display_blocked == 1 &&
                   !ul_display_passed);
            ul_mode = UL_KEY;
            assert(ul_ui_query(UL_CARGO, station, 1, 0) == 1 && ul_display_blocked == 2);
            ul_mode = UL_OBSERVE;
            assert(ul_ui_query(UL_CARGO, station, 1, 0) == 0 && ul_display_blocked == 2 &&
                   ul_display_passed == 1);
            assert(ul_sim[UL_CARGO] == sim0 && ul_lua[UL_CARGO] == lua0 && ul_blocked == blocked0);
            ul_mode = UL_BLOCK;
            assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " display=2/1"));
            test_ul_site = 0xdd1322u;
            assert(ul_ui_query(UL_CARGO, station, 1, 0) == 1 && ul_display_blocked == 3);
            --ul_display_blocked;
            test_ul_site = ul_display_ranges[0].start + ul_display_ranges[0].size;
            assert(ul_ui_query(UL_CARGO, station, 1, 0) == 0 && ul_sim[UL_CARGO] == sim0 + 1 &&
                   ul_display_blocked == 2);
            test_ul_site = ul_display_ranges[0].start - 1;
            assert(ul_ui_query(UL_CARGO, station, 1, 0) == 0 && ul_sim[UL_CARGO] == sim0 + 2);
            for (unsigned i = 0; i < UL_DISPLAY_RANGES; i++) {
                const uint32_t start = ul_display_ranges[i].start, end = start + ul_display_ranges[i].size;
                assert(ul_display_rva(start) && ul_display_rva(end - 1));
                assert(!ul_display_rva(start - 1) && !ul_display_rva(end));
            }
            assert(!ul_display_rva(UINT32_MAX) && !ul_display_rva(0));
            ul_sim[UL_CARGO] = sim0;
            test_ul_site = 0;
            test_ul_lua = 1;
            ul_display_blocked = ul_display_passed = 0;
            memset(ul_callers, 0, sizeof(ul_callers));
        }
        test_ul_display_queries(station);
        VirtualFree(ul_page, 0, MEM_RELEASE);
        ul_page = saved_page;
    }
    /* Row window: simulation calls in it are rows with their arguments and state. */
    {
        int saved_installed = ul_installed;
        ul_installed = 0;
        assert(!ul_window(0, 5) && !ul_window(10, 5) && !ul_window(1, 700) && ul_window(1070, 1080));
        ul_installed = 1;
        assert(!ul_window(1, 2) && ul_window(1070, 1080));
        ul_installed = saved_installed;
        *(double *)(station + 0xa18) = 25.0;
        LONG64 rows = ul_rows;
        test_ul_lua = 0;
        uint64_t bits;
        double t = 25.03;
        memcpy(&bits, &t, 8);
        assert(!ul_ui_query(UL_CARGO, station, bits, 0) && ul_rows == rows + 1);
        assert(ul_row((uint64_t)rows, out, sizeof(out)) > 0 &&
               strstr(out,
                      " target=cargo class=saved key=000000000001f2df lua=0 blocked=0 a1=403907ae147ae148 a2=0 state=4039000000000000 "));
        *(uint8_t *)(station + 0x684) = 1;
        assert(!ul_ui_query(UL_UNITS, station, 0, 0) && ul_row((uint64_t)rows + 1, out, sizeof(out)) > 0 &&
               strstr(out, " state=0000000100000011 "));
        stats.issued = 1081;
        assert(!ul_ui_query(UL_CARGO, station, bits, 0) && ul_rows == rows + 2);
        stats.issued = 1077;
        /* Another thread: native, counted, and in the window a row that says so. */
        assert(ul_row((uint64_t)rows, out, sizeof(out)) > 0 && strstr(out, " other=0"));
        ui_thread = GetCurrentThreadId() + 1;
        assert(!ul_ui_query(UL_TRADE, station, 1, 0) && ul_rows == rows + 3 && ul_other[UL_TRADE] == 1);
        ui_thread = GetCurrentThreadId();
        assert(ul_row((uint64_t)rows + 2, out, sizeof(out)) > 0 && strstr(out, " target=trade ") &&
               strstr(out, " lua=0 ") && strstr(out, " other=1"));
        stats.issued = 1081;
        ui_thread = GetCurrentThreadId() + 1;
        assert(!ul_ui_query(UL_TRADE, station, 1, 0) && ul_rows == rows + 3 && ul_other[UL_TRADE] == 2);
        ui_thread = GetCurrentThreadId();
        stats.issued = 1077;
        assert(ul_status(out, sizeof(out)) > 0 && strstr(out, " window=1070-1080 "));
        assert(ul_filter_class(NULL) == 0);
        ul_window_from = ul_window_to = 0;
        test_ul_lua = 1;
    }
    /* 'key': a simulation cargo call gets the word lockstep_seed(domain, time bits, portable key), restored after;
     * UI queries are blocked as in 'block'; no portable key or another thread: not keyed. */
    {
        static uint64_t word;
        uint64_t bits = 0x403907ae147ae148ULL, seed = 0;
        ul_tls_word_fn = test_ul_word;
        test_ul_word_ptr = &word;
        /* The trade trampoline jumps to a stand-in that reads the word it is called with. */
        unsigned char *saved_page = ul_page;
        ul_page = VirtualAlloc(NULL, 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
        assert(ul_page);
        {
            void *to = (void *)test_ul_trade_native;
            unsigned char *t = ul_trampoline(UL_TRADE);
            t[0] = 0xff;
            t[1] = 0x25;
            memset(t + 2, 0, 4);
            memcpy(t + 6, &to, 8);
        }
        ul_mode = UL_KEY;
        test_ul_lua = 1;
        assert(ul_ui_query(UL_CARGO, station, bits, 0));
        test_ul_lua = 0;
        assert(ul_key_word(UL_CARGO, station, bits, &seed) == &word &&
               seed == lockstep_seed(UL_KEY_DOMAIN, bits, 0x1f2df, 0, 0, 0) && ul_keyed[UL_CARGO] == 1);
        *(double *)(station + 0x928) = 31.0;
        uint64_t next;
        memcpy(&next, station + 0x928, 8);
        assert(ul_key_word(UL_TRADE, station, 0, &seed) == &word &&
               seed == lockstep_seed(UL_KEY_DOMAIN, 1077, 0x1f2df, UL_TRADE, next, 0) &&
               ul_keyed[UL_TRADE] == 1);
        word = 5;
        assert(ul_trade(station, 0, 0, 0) == 0x55 && word == 5 &&
               test_ul_seen == lockstep_seed(UL_KEY_DOMAIN, 1077, 0x1f2df, UL_TRADE, next, 0));
        assert(!ul_key_word(UL_CARGO, ship, bits, &seed) && ul_unkeyed == 1);
        ui_thread = GetCurrentThreadId() + 1;
        assert(!ul_key_word(UL_CARGO, station, bits, &seed));
        ui_thread = GetCurrentThreadId();
        test_ul_word_ptr = NULL;
        assert(!ul_key_word(UL_CARGO, station, bits, &seed) && ul_unkeyed == 2);
        ul_mode = UL_BLOCK;
        test_ul_word_ptr = &word;
        assert(!ul_key_word(UL_CARGO, station, bits, &seed) && ul_keyed[UL_CARGO] == 1);
        ul_mode = UL_KEY;
        assert(ul_status(out, sizeof(out)) > 0 && strstr(out, "mode=key ") &&
               strstr(out, " keyed=1/2/0 unkeyed=2"));
        /* Replayed forced trade offer updates run keyed in 'key' mode, and nested unforced cargo/units calls
         * inside them (e.g. SetContainerBuildMethod -> UpdateTradeOffers -> UpdateProduction/GetTotalUnitCapacity)
         * run keyed too; standalone unforced queries stay blocked and depth returns to 0. */
        {
            const uint64_t replayed0 = ul_replayed, blocked0 = ul_blocked;
            const uint64_t lua_t0 = ul_lua[UL_TRADE], lua_c0 = ul_lua[UL_CARGO], lua_u0 = ul_lua[UL_UNITS];
            {
                void *to_c = (void *)test_ul_nest_cargo, *to_u = (void *)test_ul_nest_units;
                unsigned char *tc = ul_trampoline(UL_CARGO), *tu = ul_trampoline(UL_UNITS);
                tc[0] = 0xff;
                tc[1] = 0x25;
                memset(tc + 2, 0, 4);
                memcpy(tc + 6, &to_c, 8);
                tu[0] = 0xff;
                tu[1] = 0x25;
                memset(tu + 2, 0, 4);
                memcpy(tu + 6, &to_u, 8);
            }
            const LONG replaying = InterlockedExchange(&uirep_replaying, 1);
            test_ul_lua = 1;
            word = 5;
            test_ul_seen = 0;
            test_ul_nest_cargo_calls = test_ul_nest_units_calls = 0;
            test_ul_trade_nest = 1;
            assert(ul_trade(station, 1, 0, 0) == 0x55 && word == 5 && ul_replayed_depth == 0 &&
                   test_ul_seen == lockstep_seed(UL_KEY_DOMAIN, 1077, 0x1f2df, UL_TRADE, next, 0) &&
                   test_ul_nest_cargo_calls == 1 && test_ul_nest_units_calls == 1 &&
                   ul_keyed[UL_TRADE] == 3 && ul_keyed[UL_CARGO] == 2 && ul_keyed[UL_UNITS] == 1 &&
                   ul_replayed == replayed0 + 3 &&
                   ul_lua[UL_TRADE] == lua_t0 && ul_lua[UL_CARGO] == lua_c0 && ul_lua[UL_UNITS] == lua_u0);
            test_ul_trade_nest = 0;
            test_ul_seen = 0;
            assert(ul_trade(station, 0, 0, 0) == 0 && test_ul_seen == 0 && ul_replayed_depth == 0 &&
                   ul_lua[UL_TRADE] == lua_t0 + 1 && ul_blocked == blocked0 + 1);
            ul_cargo(station, 25.0, 0);
            assert(test_ul_nest_cargo_calls == 1 && ul_lua[UL_CARGO] == lua_c0 + 1 && ul_blocked == blocked0 + 2);
            const uint8_t saved_pending = *(uint8_t *)(station + 0x684);
            *(uint8_t *)(station + 0x684) = 0;
            assert(ul_units(station, NULL, 0) == 17 && test_ul_nest_units_calls == 1 &&
                   ul_lua[UL_UNITS] == lua_u0 + 1 && ul_blocked == blocked0 + 3);
            *(uint8_t *)(station + 0x684) = saved_pending;
            InterlockedExchange(&uirep_replaying, replaying);
            ul_lua[UL_TRADE] = lua_t0;
            ul_lua[UL_CARGO] = lua_c0;
            ul_lua[UL_UNITS] = lua_u0;
            ul_blocked = blocked0;
            ul_replayed = replayed0;
        }
        VirtualFree(ul_page, 0, MEM_RELEASE);
        ul_page = saved_page;
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
        ul_tls_word_fn=NULL;memset(ul_keyed,0,sizeof(ul_keyed));ul_unkeyed=0;test_ul_lua=1;
    }
#include "x4/ui_lazy/test_capacity.h"
    /* Code layout: stolen bytes, jmp [rip] back; entry stub at +0x20 jmp [rip] to the C entry. */
    unsigned char page[UL_STUB];const unsigned char stolen[7]={0x48,0x8b,0xc4,0x48,0x89,0x58,0x10};ul_write_code(page,UL_TRADE,stolen);
    assert(!memcmp(page,stolen,7) && page[7]==0xff && page[8]==0x25 && *(void**)(page+13)==(void*)(X4P(0x4079e7u)));
    // clang-format on
    assert(page[0x20] == 0xff && page[0x21] == 0x25 && *(void **)(page + 0x26) == ul_entries[UL_TRADE] &&
           page[0x15] == 0xcc);
    /* Arming refusals on the zero image. */
    ul_mode = UL_OFF;
    ul_installed = 0;
    stats.active = 1;
    boot_mode = 1;
    boot_phase = 0;
    stats.issued = 0;
    assert(!ul_arm(0) && !strcmp(ul_stage, "mode"));
    world_identity_installed = 0;
    assert(!ul_arm(UL_BLOCK) && !strcmp(ul_stage, "needs"));
    world_identity_installed = 1;
    assert(!ul_arm(UL_BLOCK) && !strcmp(ul_stage, "pins") && !ul_installed);
    stats.issued = 1;
    assert(!ul_arm(UL_BLOCK));
    stats.issued = 0;
    boot_phase = 2;
    assert(!ul_arm(UL_BLOCK));
    boot_phase = 0;
    ui_thread = GetCurrentThreadId() + 1;
    assert(!ul_arm(UL_BLOCK));
    ui_thread = GetCurrentThreadId();
    ul_from_lua_fn = NULL;
    ul_stage = "idle";
    ul_mode = UL_OFF;
    VirtualFree(ul_ring, 0, MEM_RELEASE);
    ul_ring = saved_ring;
    ul_rows = 0;
    VirtualFree(world_identities, 0, MEM_RELEASE);
    world_identities = prior;
    world_identity_count = prior_count;
    world_identity_sealed = prior_sealed;
    world_identity_installed = saved_ids;
    stats.issued = saved_issued;
    ui_thread = saved_ui;
    main_thread = saved_main;
    stats.active = saved_active;
    boot_mode = saved_boot;
    boot_phase = saved_phase;
    printf("UI lazy query block/observe/rows/code/arm tests PASS\n");
}
static void test_ui_lazy_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000));
    unsigned char *prior = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    unsigned char *saved_page = ul_page;
    ul_page = NULL;
    for (unsigned i = 0; i < UL_TARGETS; i++) {
        assert(ul_state(i) == 0);
    }
    /* The stolen bytes are whole, position-independent instructions: mov rax,rsp; mov [rax+8/0x10],rbx; mov [rsp+0x10],rbx. */
    assert(!memcmp(X4P(0x41a910), "\x48\x8b\xc4\x48\x89\x58\x08", 7) &&
           !memcmp(X4P(0x4079e0), "\x48\x8b\xc4\x48\x89\x58\x10", 7));
    assert(!memcmp(X4P(0x4d8110), "\x48\x89\x5c\x24\x10", 5));
    /* The build update 0x4280e0: mov rax,rsp; mov [rax+8],rbx; without force it compares +0xa58 with the time and
     * leaves, else stores the time there. BuildProcessor 0x38dd40 forwards to it; GetCurrentBuildProgress (0x1e4580)
     * asks the build processor with the update flag set (mov dl,1; call 0x38c100). */
    assert(!memcmp(X4P(0x4280e0), "\x48\x8b\xc4\x48\x89\x58\x08", 7) &&
           !memcmp(X4P(0x42812e), "\xf2\x0f\x10\x81\x58\x0a\x00\x00", 8));
    assert(!memcmp(X4P(0x428146), "\xf2\x44\x0f\x11\x81\x58\x0a\x00\x00", 9));
    assert(X4P(0x38dd98)[0] == 0xe8 && X4REL(0x38dd9du, *(int32_t *)(X4P(0x38dd99))) == 0x4280e0u);
    assert(X4P(0x1e4635)[0] == 0xb2 && X4P(0x1e4636)[0] == 1 && X4P(0x1e463a)[0] == 0xe8 &&
           X4REL(0x1e463fu, *(int32_t *)(X4P(0x1e463b))) == 0x38c100u);
    assert(X4P(0x38c13e)[0] == 0xe8 && X4REL(0x38c143u, *(int32_t *)(X4P(0x38c13f))) == 0x38dd40u);
    X4P(0x4280e0 + 0x30)[0] ^= 1;
    assert(ul_state(UL_BUILD) < 0);
    X4P(0x4280e0 + 0x30)[0] ^= 1;
    assert(ul_state(UL_BUILD) == 0);
    /* The map's refresh 0xdcaa00: mov [rsp+0x10],rbx; it removes the ship's pending event 0x20f (0x99aa90), builds a
     * U::UpdateEngineParametersEvent (vtable 0x2baf650) and posts it for now (jmp 0x99a720). Its six callers are in
     * U::UniverseMapBehavior's two update routines; the first tests the object's attention against 7 before it. */
    assert(!memcmp(X4P(0xdcaa00), "\x48\x89\x5c\x24\x10", 5) &&
           !memcmp(X4P(0xdcaa0d), "\xba\x0f\x02\x00\x00", 5));
    assert(X4P(0xdcaa15)[0] == 0xe8 && X4REL(0xdcaa1au, *(int32_t *)(X4P(0xdcaa16))) == 0x99aa90u);
    assert(!memcmp(X4P(0xdcaa61), "\x48\x8d\x0d", 3) &&
           X4REL(0xdcaa68u, *(int32_t *)(X4P(0xdcaa64))) == 0x2baf650u);
    assert(X4P(0xdcaa85)[0] == 0xe9 && X4REL(0xdcaa8au, *(int32_t *)(X4P(0xdcaa86))) == 0x99a720u);
    {
        static const uint32_t sites[6] = {0xdc52d8u, 0xdc55fbu, 0xdc691fu, 0xdc9384u, 0xdc9697u, 0xdc98fcu};
        for (unsigned i = 0; i < 6; i++) {
            assert(X4P(sites[i])[0] == 0xe8 && sites[i] + 5u + *(int32_t *)(X4P(sites[i]) + 1) == 0xdcaa00u);
        }
    }
    assert(!memcmp(X4P(0xdc52cc), "\x83\xf8\x07\x7d", 4));
    X4P(0xdcaa00 + 0x40)[0] ^= 1;
    assert(ul_state(UL_MAP) < 0);
    X4P(0xdcaa00 + 0x40)[0] ^= 1;
    assert(ul_state(UL_MAP) == 0);
    /* The note 0x3ad660: mov [rsp+8],rbx; its two callers, the price (0x43ffb0) and a waiting build's missing
     * wares (0x43ad80); the note's list lies at the build's +0x340. */
    assert(!memcmp(X4P(0x3ad660), "\x48\x89\x5c\x24\x08", 5));
    assert(X4P(0x4405b4)[0] == 0xe8 && X4REL(0x4405b9u, *(int32_t *)(X4P(0x4405b5))) == 0x3ad660u);
    assert(X4P(0x43b059)[0] == 0xe8 && X4REL(0x43b05eu, *(int32_t *)(X4P(0x43b05a))) == 0x3ad660u);
    X4P(0x3ad660 + 0x20)[0] ^= 1;
    assert(ul_state(UL_NOTE) < 0);
    X4P(0x3ad660 + 0x20)[0] ^= 1;
    assert(ul_state(UL_NOTE) == 0);
    /* The fill of the needs' table 0x420aa0: mov [rsp+0x20],r9b. A menu's own call (GetNumContainerCriticalWares), the
     * two orders that cut a limit to the table, and the question that puts the tables back: 0x424240 reads +0x940 into
     * rsi first and writes the byte +0x931 back behind the call. */
    assert(!memcmp(X4P(0x420aa0), "\x44\x88\x4c\x24\x20", 5));
    {
        static const uint32_t calls[4] = {0x1e66f4u, X4_RVA_CONTAINER_SET_BUY_LIMIT_NEEDS_CALL,
                                          X4_RVA_CONTAINER_SET_SELL_LIMIT_NEEDS_CALL,
                                          X4_RVA_CONTAINER_STORAGE_FOR_TIME_NEEDS_CALL};
        for (unsigned i = 0; i < 4; i++) {
            const unsigned char *back = X4P(calls[i] + 5u);
            assert(back[-5] == 0xe8 && X4REL(calls[i] + 5u, *(int32_t *)(back - 4)) == 0x420aa0u);
            assert(ul_need_kept(back) == (i < 3) && ul_need_order(back) == (i == 1 || i == 2));
        }
    }
    assert(!memcmp(X4P(0x42425e), "\x48\x8b\xb1\x40\x09\x00\x00", 7) &&
           !memcmp(X4P(0x424294), "\x88\x9d\x31\x09\x00\x00", 6));
    X4P(0x420aa0 + 0x80)[0] ^= 1;
    assert(ul_state(UL_NEED) < 0);
    X4P(0x420aa0 + 0x80)[0] ^= 1;
    assert(ul_state(UL_NEED) == 0);
    /* The reservations: push r13; push r14; push r15, and twice mov [rsp+n],rbx. Each asks 0x4133e0 for a reservation of
     * the list at +0x980 (rdx) and reads al. The removal 0x413060 renews all offers by force (mov dl,1) when one was
     * over. */
    assert(!memcmp(X4P(0x412490), "\x41\x55\x41\x56\x41\x57", 6));
    assert(!memcmp(X4P(0x4126d0), "\x48\x89\x5c\x24\x08", 5) && !memcmp(X4P(0x3ff3a0), "\x48\x89\x5c\x24\x18", 5));
    assert(!memcmp(X4P(0x4124c0), "\x48\x8b\x99\x80\x09\x00\x00", 7) &&
           !memcmp(X4P(0x41270f), "\x48\x8b\x99\x80\x09\x00\x00", 7));
    {
        static const uint32_t asks[3] = {0x4124f7u, 0x412736u, 0x3ffb16u};
        for (unsigned i = 0; i < 3; i++) {
            const unsigned char *back = X4P(asks[i] + 5u);
            assert(back[-5] == 0xe8 && X4REL(asks[i] + 5u, *(int32_t *)(back - 4)) == UL_RESERVED_OVER &&
                   back[0] == 0x84 && back[1] == 0xc0);
        }
    }
    assert(!memcmp(X4P(0x4132cb), "\xb2\x01", 2) && X4P(0x4132d0)[0] == 0xe8 &&
           X4REL(0x4132d5u, *(int32_t *)(X4P(0x4132d1))) == 0x4079e0u);
    for (unsigned i = UL_RESERVED; i <= UL_CARGO_AFTER; i++) {
        X4P(ul_targets[i].rva + 8)[0] ^= 1;
        assert(ul_state(i) < 0);
        X4P(ul_targets[i].rva + 8)[0] ^= 1;
        assert(ul_state(i) == 0);
    }
    /* The map's storage query: the draw routine calls 0x3f9760 at 0xdd081a (return address 0xdd081f, the display
     * site), and 0x3f9760 brings the container's cargo up to now (call 0x41a910 at 0x3f9799, force 0: xor r8d,r8d). */
    assert(X4P(0xdd081a)[0] == 0xe8 && X4REL(0xdd081fu, *(int32_t *)(X4P(0xdd081b))) == 0x3f9760u);
    assert(X4P(0x3f9799)[0] == 0xe8 && X4REL(0x3f979eu, *(int32_t *)(X4P(0x3f979a))) == 0x41a910u &&
           !memcmp(X4P(0x3f978e), "\x45\x33\xc0", 3));
    assert(X4P(0x2e9a2c)[0] == 0xe8 && X4REL(0x2e9a31u, *(int32_t *)(X4P(0x2e9a2d))) == 0x3f9760u);
    assert(ul_display_rva(0xdd081fu));
    /* ... and its second question: 0x4254a0 at 0xdd131d (return address 0xdd1322), which reaches the same update
     * through 0x424390 (call at 0x4254e2) and its call of 0x41a910 at 0x424424. */
    assert(X4P(0xdd131d)[0] == 0xe8 && X4REL(0xdd1322u, *(int32_t *)(X4P(0xdd131e))) == 0x4254a0u);
    assert(X4P(0x4254e2)[0] == 0xe8 && X4REL(0x4254e7u, *(int32_t *)(X4P(0x4254e3))) == 0x424390u);
    assert(X4P(0x424424)[0] == 0xe8 && X4REL(0x424429u, *(int32_t *)(X4P(0x424425))) == 0x41a910u);
    assert(ul_display_rva(0xdd1322u));
    test_ul_display_image(&nt);
    /* 0x4d8110 is Defensible slot 1105 in the Container/BuildStorage/Station vtables; its fast path returns +0x680. */
    assert(*(uint64_t *)(X4P(0x2a91478)) == 0x140000000ULL + x4_rva(0x4d8110u) &&
           !memcmp(X4P(0x4d813e), "\x8b\x81\x80\x06\x00\x00", 6));
    /* The trade offer query 0x40a3f0 (script property lookups) calls UpdateTradeOffers without force. */
    assert(X4P(0x40a405)[0] == 0xe8 && X4REL(0x40a40au, *(int32_t *)(X4P(0x40a406))) == 0x4079e0u);
    X4P(0x41a910 + 0x40)[0] ^= 1;
    assert(ul_state(UL_CARGO) < 0);
    X4P(0x41a910 + 0x40)[0] ^= 1;
    assert(ul_state(UL_CARGO) == 0);
    test_join_reserved_hooked(); /* x4/tests/join/test_behind_join.h: the question behind the hook */
    ul_page = saved_page;
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior;
    puts("UI lazy query detour prologues, units slot and trade query call verified");
}

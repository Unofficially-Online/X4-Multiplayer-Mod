/* UI lazy, part: the detours X4 calls in place of its lazy updates.
 * A UI query is skipped ('block', 'key'). In 'key' the simulation's cargo, trade and unit updates run
 * with the RNG word keyed per container. */

/* ---- The detours: skip, or run keyed ---- */

/* The units filter's class vtable RVA, for the rows: 0 none, ffffffff not in the image. */
static uint64_t ul_filter_class(const void *filter) {
    void *vt = NULL;
    if (!filter) {
        return 0;
    }
    if (!read_local(filter, &vt, 8)) {
        return 0xffffffffu;
    }
    return ul_rva(vt);
}
/* 'key': the TLS word to seed for a call that ran past ul_ui_query (NULL: run as is). */
static uint64_t *ul_key_word(unsigned target, const void *container, uint64_t bits, uint64_t *seed) {
    if (ul_mode != UL_KEY || !(stats.active && boot_phase == 3) || GetCurrentThreadId() != ui_thread) {
        return NULL;
    }
    uint64_t runtime = 0, key = 0;
    unsigned klass = WORLD_KEY_NONE;
    if (container && read_local((const unsigned char *)container + 8, &runtime, 8) && runtime) {
        key = script_rng_saved_with(runtime, &klass);
    }
    uint64_t *word = key ? (ul_tls_word_fn ? ul_tls_word_fn : actor_all_tls_rng)() : NULL;
    if (!word) {
        ++ul_unkeyed;
        return NULL;
    }
    ++ul_keyed[target];
    *seed = target == UL_CARGO ? lockstep_seed(UL_KEY_DOMAIN, bits, key, 0, 0, 0)
                               : lockstep_seed(UL_KEY_DOMAIN, stats.issued, key, target,
                                               ul_state_of(target, container), 0);
    return word;
}
/* Target i's trampoline: X4's stolen bytes, then the jump back. */
static unsigned char *ul_trampoline(unsigned i) {
    return ul_page + UL_STUB * i;
}
#include "x4/ui_lazy/needs.h"
#include "x4/ui_lazy/money.h"
#include "x4/ui_lazy/orders.h"
#include "x4/ui_lazy/reserved.h"
static void ul_cargo(void *container, double now, uint64_t force) {
    uint64_t bits, seed = 0;
    memcpy(&bits, &now, 8);
    const uint64_t replayed_before = ul_replayed;
    if (ul_ui_query(UL_CARGO, container, bits, force & 0xff)) {
        return;
    }
    ul_need_simulation(); /* the update settles the shortages against the table */
    const int in_step = ul_replayed != replayed_before;
    if (in_step) {
        ++ul_replayed_depth;
    }
    uint64_t *word = ul_key_word(UL_CARGO, container, bits, &seed);
    if (!word && !in_step) {
        ((ul_cargo_fn)(void *)ul_trampoline(UL_CARGO))(container, now, force);
        return;
    }
    uint64_t saved = 0;
    if (word) {
        saved = *word;
        *word = seed;
    }
    __try {
        ((ul_cargo_fn)(void *)ul_trampoline(UL_CARGO))(container, now, force);
    } __finally {
        if (word) {
            *word = saved;
        }
        if (in_step) {
            --ul_replayed_depth;
        }
    }
}
#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_trade_renew(uintptr_t station, uint64_t now);
#else
static int32_t x4sown_trade_renew(uintptr_t station, uint64_t now) {
    (void)station;
    (void)now;
    return 0;
}
#endif
static uint64_t ul_trade(void *container, uint64_t force, uint64_t a3, uint64_t a4) {
    if (x4sown_trade_renew((uintptr_t)container, force)) { /* a script of an owned sector: told to every PC */
        return 0;
    }
    const uint64_t replayed_before = ul_replayed;
    if (ul_ui_query(UL_TRADE, container, force & 0xff, a3 & 0xff)) {
        return 0;
    }
    ul_need_simulation(); /* the offers are made against the table */
    const int in_step = ul_replayed != replayed_before;
    if (in_step) {
        ++ul_replayed_depth;
    }
    uint64_t seed = 0, *word = ul_key_word(UL_TRADE, container, 0, &seed);
    if (!word && !in_step) {
        return ((ul_trade_fn)(void *)ul_trampoline(UL_TRADE))(container, force, a3, a4);
    }
    uint64_t saved = 0, result = 0;
    if (word) {
        saved = *word;
        *word = seed;
    }
    __try {
        result = ((ul_trade_fn)(void *)ul_trampoline(UL_TRADE))(container, force, a3, a4);
    } __finally {
        if (word) {
            *word = saved;
        }
        if (in_step) {
            --ul_replayed_depth;
        }
    }
    return result;
}
#include "x4/ui_lazy/units.h"
static uint64_t ul_units(void *container, void *filter, uint64_t flag) {
    const uint64_t replayed_before = ul_replayed;
    if (ul_ui_query(UL_UNITS, container, ul_filter_class(filter), flag & 0xff)) {
        return ul_units_peek(container, filter, flag);
    }
    const int in_step = ul_replayed != replayed_before;
    if (in_step) {
        ++ul_replayed_depth;
    }
    uint64_t seed = 0, *word = ul_key_word(UL_UNITS, container, 0, &seed);
    if (!word && !in_step) {
        return ((ul_units_fn)(void *)ul_trampoline(UL_UNITS))(container, filter, flag);
    }
    uint64_t saved = 0, result = 0;
    if (word) {
        saved = *word;
        *word = seed;
    }
    __try {
        result = ((ul_units_fn)(void *)ul_trampoline(UL_UNITS))(container, filter, flag);
    } __finally {
        if (word) {
            *word = saved;
        }
        if (in_step) {
            --ul_replayed_depth;
        }
    }
    return result;
}
static void ul_build(void *container, double now, uint64_t force) {
    uint64_t bits;
    memcpy(&bits, &now, 8);
    const uint64_t replayed_before = ul_replayed;
    if (ul_ui_query(UL_BUILD, container, bits, force & 0xff)) {
        return;
    }
    const int in_step = ul_replayed != replayed_before;
    if (in_step) {
        ++ul_replayed_depth;
    }
    /* a container of a player's own faction (factions mode): built as that player's */
    const int own = fpres_sim_enter(container);
    if (!own && !in_step) {
        ((ul_build_fn)(void *)ul_trampoline(UL_BUILD))(container, now, force);
        return;
    }
    __try {
        ((ul_build_fn)(void *)ul_trampoline(UL_BUILD))(container, now, force);
    } __finally {
        if (own) {
            fpres_sim_leave();
        }
        if (in_step) {
            --ul_replayed_depth;
        }
    }
}
/* The map's refresh of a shown ship: nothing in a session ('block' and 'key').
 * 'observe' counts it and runs it. */
static void ul_map(void *behavior, void *ship) {
    if (ul_mode >= UL_BLOCK && stats.active && boot_phase == 3) {
        ++ul_map_blocked;
        return;
    }
    ++ul_map_passed;
    ((ul_map_fn)(void *)ul_trampoline(UL_MAP))(behavior, ship);
}
#include "x4/ui_lazy/notes.h"
/* A waiting build's note of the second since when it lacks each ware. X4 writes it whenever anybody asks a price,
 * and the price rises with that time: only the simulation's question writes it, the same on every client. */
static void ul_note(void *build, void *wares, double now) {
    uint64_t bits, id = 0;
    memcpy(&bits, &now, 8);
    read_local((const unsigned char *)build + 8, &id, 8);
    if (!ul_ui_query(UL_NOTE, build, bits, id)) {
        const uint64_t before = ul_note_is(build);
        ((ul_note_fn)(void *)ul_trampoline(UL_NOTE))(build, wares, now);
        ul_note_wrote(id, before, ul_note_is(build), stats.issued);
    }
}
/* The table of the wares a container needs. The container's update drops every shortage whose ware is not in the
 * table, so a menu that fills it first keeps shortages (and the second since when) that other clients drop: a menu
 * gets a copy of its own, and the simulation never meets one. back: the call's return address. */
static void *ul_need_from(void *container, double horizon, uint64_t a3, uint64_t a4, const unsigned char *back) {
    uint64_t bits;
    memcpy(&bits, &horizon, 8);
    if (ul_need_kept(back)) {
        if (ul_ui_query(UL_NEED, container, bits, ul_need_order(back))) {
            return ul_need_answer(container, horizon, a3, a4);
        }
        ul_need_simulation();
    }
    return ((ul_need_fn)(void *)ul_trampoline(UL_NEED))(container, horizon, a3, a4);
}
static void *ul_need(void *container, double horizon, uint64_t a3, uint64_t a4) {
    return ul_need_from(container, horizon, a3, a4, __builtin_return_address(0));
}
/* The money a container's production needs. A kept number is the answer, as X4 gives it. One that is to be worked out
 * is kept for the simulation's question alone: X4's offers go by it, and so does the script that pays a player what a
 * station has above it. */
static int64_t ul_money(void *container) {
    const int64_t kept = ul_money_kept(container);
    if (kept >= 0) {
        return kept;
    }
    if (ul_ui_query(UL_MONEY, container, 0, 0)) {
        return ul_money_look(container);
    }
    ul_need_simulation(); /* it is worked out against the table of the needs */
    return ((ul_money_fn)(void *)ul_trampoline(UL_MONEY))(container);
}
/* X4's pruning of a ship's orders: the order behind one whose trade, buyer or seller is gone leaves the queue, the next
 * may begin, events go out. The money line on top of X4's menus asks for it over all ships of the player: a menu or the
 * map leaves the orders as they are (its callers pass over a trade that is gone); the simulation prunes. */
static void ul_orders(void *queue) {
    if (!ul_orders_trade(queue) ||
        !ul_ui_query(UL_ORDERS, (unsigned char *)queue - X4_OFF_CONTROLLABLE_ORDERS, 0, 0)) {
        ((ul_orders_fn)(void *)ul_trampoline(UL_ORDERS))(queue);
    }
}
/* The reservations at a container, asked by a menu or the map: X4's answer, and none is taken off the list. The
 * simulation's look, and one inside a replayed update, takes off those that are over, on every client in one step. */
static uint64_t ul_reserved_ask(unsigned target, void *container, void *a2, void *a3, uint64_t a4, uint64_t a5,
                                uint64_t a6, uint64_t a7) {
    ul_reserved_kept kept;
    if (!ul_reserved_look(target, container, &kept)) {
        return ((ul_reserved_fn)(void *)ul_trampoline(target))(container, a2, a3, a4, a5, a6, a7);
    }
    uint64_t result = 0;
    __try {
        result = ((ul_reserved_fn)(void *)ul_trampoline(target))(container, a2, a3, a4, a5, a6, a7);
    } __finally {
        ul_reserved_show(container, &kept);
    }
    return result;
}
/* The amount of one ware: (container, ware, kinds, who reserved, three flags). */
static uint64_t ul_reserved(void *container, void *ware, void *kinds, uint64_t who, uint64_t a5, uint64_t a6,
                            uint64_t a7) {
    return ul_reserved_ask(UL_RESERVED, container, ware, kinds, who, a5, a6, a7);
}
/* The amounts of all wares: (container, sold, bought, unused, flag, unused, flag). */
static uint64_t ul_reserved_all(void *container, void *sold, void *bought, uint64_t a4, uint64_t a5, uint64_t a6,
                                uint64_t a7) {
    return ul_reserved_ask(UL_RESERVED_ALL, container, sold, bought, a4, a5, a6, a7);
}
/* A container's cargo behind its first `orders` trade orders and its reservations, written where X4 plans its storage. */
static uint64_t ul_cargo_after(void *container, uint64_t orders) {
    ul_reserved_kept kept;
    if (!ul_reserved_look(UL_CARGO_AFTER, container, &kept)) {
        return ((ul_cargo_after_fn)(void *)ul_trampoline(UL_CARGO_AFTER))(container, orders);
    }
    uint64_t result = 0;
    __try {
        result = ((ul_cargo_after_fn)(void *)ul_trampoline(UL_CARGO_AFTER))(container, orders);
    } __finally {
        ul_reserved_show(container, &kept);
    }
    return result;
}
static void *const ul_entries[UL_TARGETS] = {
    (void *)ul_cargo,  (void *)ul_trade,    (void *)ul_units,        (void *)ul_build,
    (void *)ul_map,    (void *)ul_note,     (void *)ul_need,         (void *)ul_money,
    (void *)ul_orders, (void *)ul_reserved, (void *)ul_reserved_all, (void *)ul_cargo_after};

/* UI replay, part: the queue editor (family queue) and the ship-slot rules of slots' orders. */

/* ---- An order by its own number (both halves) ---- */

/* X4 numbers its orders from one list, the same on every PC (determinism/creation/own_numbers). A click names the order it
 * means by its place and by that number: orders before it may be over until the click is applied. */
#define UIREP_ORDERS_MAX 1000u /* as far as X4's own GetNumOrders counts */
/* The number of the order in place `place` (from 1) of a controllable's queue; 0 without one. */
static uint64_t uirep_order_number(uint64_t ctl, uint32_t place) {
    unsigned char *const object = uirep_component(ctl), *span[2] = {NULL, NULL}, *order = NULL;
    uint64_t number = 0;
    if (!object || !place || place > UIREP_ORDERS_MAX ||
        !read_local(object + X4_OFF_CONTROLLABLE_ORDERS, span, sizeof(span)) || !span[0] ||
        (uintptr_t)span[1] < (uintptr_t)span[0] || place > ((uintptr_t)span[1] - (uintptr_t)span[0]) / 8u ||
        !read_local(span[0] + (place - 1u) * 8u, &order, 8) || !order ||
        !read_local(order + X4_OFF_AI_ORDER_ID, &number, 8)) {
        return 0;
    }
    return number;
}
/* Where the order of that number stands now, first looked for in the place it had; 0: it is over. */
static uint32_t uirep_order_place(uint64_t ctl, uint32_t place, uint64_t number) {
    if (!number || uirep_order_number(ctl, place) == number) {
        return number ? place : 0;
    }
    for (uint32_t i = 1; i <= UIREP_ORDERS_MAX; i++) {
        const uint64_t there = uirep_order_number(ctl, i);
        if (!there || there == number) {
            return there ? i : 0;
        }
    }
    return 0;
}
/* X4 has one set of numbered coordination points, its player's: two companies would wait for each other at them and release
 * each other's ships. So each company has a band of a thousand numbers in it, by the number in its own ID: a save keeps
 * them, whoever plays it. X4's player's company has X4's own numbers, and the menus show 1 to 10 to everybody. */
static int uitrade_company_number(unsigned slot); /* included later: ui_trade/factions.h */
static uint32_t uirep_point_number(unsigned slot, uint32_t point) {
    const int company = uitrade_company_number(slot);
    return company > 0 && point && point < UIREP_POINT_BAND ? point + UIREP_POINT_BAND * (uint32_t)company : point;
}
/* The player has no company to use a point for, among players who have their own. */
static int uirep_points_closed(unsigned hook, unsigned slot) {
    return hook >= UIREP_H_POINT_SET && hook <= UIREP_H_POINT_AUTO_ORDER && uitrade_company_number(slot) < 0;
}

#ifndef X4MP_RUST_UI_REPLAY /* this part's C; Rust: src/native/rust/engine/presentation/ui/replay/ui_replay */
/* ---- The queue editor (family queue) ---- */

/* The map's order rows, hooked here or wrapped by the Lua core: Lua-run events, applied in call order in the
 * probe's frame on every client. A create answers at once with a predicted index: the queue's length + 1 +
 * this client's creates still in flight. Its apply records the index X4 gave (an alias); the slot's later
 * events captured before it applied take the real index. Every client derives the same aliases from the same
 * events. */
static uirep_q_alias uirep_q_aliases[UIREP_Q_ALIASES];
static unsigned uirep_q_alias_count;
static uint64_t uirep_q_pending_ctl[UIREP_Q_PENDING];
static uint32_t uirep_q_pending_seq[UIREP_Q_PENDING], uirep_q_captured_creates, uirep_q_applied[PILOT_SLOTS];
static void mpp_cmd_note(unsigned slot, uint64_t runtime);
static volatile LONG64 uirep_q_captured, uirep_q_calls, uirep_q_mapped, uirep_q_moved, uirep_q_creates,
        uirep_q_skipped;
static uint32_t (*uirep_num_orders_override)(uint64_t); /* tests */
static void uirep_queue_reset(void) {
    memset(uirep_q_aliases, 0, sizeof(uirep_q_aliases));
    uirep_q_alias_count = 0;
    memset(uirep_q_pending_ctl, 0, sizeof(uirep_q_pending_ctl));
    memset(uirep_q_pending_seq, 0, sizeof(uirep_q_pending_seq));
    uirep_q_captured_creates = 0;
    memset(uirep_q_applied, 0, sizeof(uirep_q_applied));
    uirep_q_captured = uirep_q_calls = uirep_q_mapped = uirep_q_moved = uirep_q_creates = uirep_q_skipped = 0;
}
static uint32_t uirep_q_own_applied(void) {
    unsigned s = pstk_capture_slot;
    return s >= 1 && s <= PILOT_SLOTS ? uirep_q_applied[s - 1] : 0;
}
static unsigned uirep_q_pending_of(uint64_t ctl) {
    unsigned n = 0;
    uint32_t applied = uirep_q_own_applied();
    for (unsigned i = 0; i < UIREP_Q_PENDING; i++) {
        if (uirep_q_pending_ctl[i] == ctl && uirep_q_pending_seq[i] > applied) {
            ++n;
        }
    }
    return n;
}
static int uitrade_ship_given(unsigned slot, const unsigned char *ship); /* included later: ui_trade/factions.h */
/* The slot (1..N) whose ship the component is, 0 none. A ship its player gave to another is not theirs any more, though
 * they flew no other one since. */
static unsigned uirep_ship_slot(uint64_t runtime) {
    unsigned char *object = runtime ? uirep_component(runtime) : NULL;
    for (unsigned i = 0; object && i < pilot_slot_count && i < PILOT_SLOTS; i++) {
        if (pilot_slots[i].object == object && !uitrade_ship_given(i + 1u, object)) {
            return i + 1u;
        }
    }
    return 0;
}
static int uirep_other_slot_ship(uint64_t runtime, unsigned slot) {
    unsigned s = uirep_ship_slot(runtime);
    return s && s != slot;
}
/* The ship slot k's player holds a post on now, at its helm or another control post: X4's "player occupied
 * ship". Slot 1: X4's own player holds a control position (pfslot_canon_seated). Slots 2..N: seated and not
 * walking, its seat's ship or the ship whose post it took. NULL none. World state, the same on every client
 * at a tick. *unknown: no canonical player yet. */
static unsigned char *(*uirep_post_ship_test)(unsigned k); /* tests */
static unsigned char *uirep_post_ship(unsigned k, int *unknown) {
    if (uirep_post_ship_test) {
        return uirep_post_ship_test(k);
    }
    if (k == 1) {
        if (!pslot_p1 || !pnat_base) {
            *unknown = 1;
            return NULL;
        }
        return pfslot_canon_seated() ? pfslot_ship_of(pfslot_p1_place()) : NULL;
    }
    if (k < 2 || k > PILOT_SLOTS || !pslots[k].seated || pslots[k].walking) {
        return NULL;
    }
    return pslots[k].aboard ? pslots[k].aboard : pslots[k].ship;
}
/* Slot k's player sits at a post in this ship now; slot 1 unknown: as if. */
static int uirep_sits_in(unsigned k, const unsigned char *object) {
    int unknown = 0;
    const unsigned char *ship = uirep_post_ship(k, &unknown);
    return unknown || ship == object;
}
/* A player holds a post on this ship (any slot). Slot 1 unknown: its own ship counts as held (the rule
 * before). */
static int uirep_ship_held(const unsigned char *object) {
    for (unsigned k = 1; object && k <= pilot_slot_count && k <= PILOT_SLOTS; k++) {
        int unknown = 0;
        unsigned char *ship = uirep_post_ship(k, &unknown);
        if (ship == object || (unknown && pilot_slots[k - 1].object == object)) {
            return 1;
        }
    }
    return 0;
}
/* Another player than slot `slot`'s holds a post on the component of `runtime` now. Coop crew claims are
 * refused by this rule alone: a ship a player flew earlier and left is the shared company's to crew. */
static int uirep_ship_held_other(uint64_t runtime, unsigned slot) {
    unsigned char *object = runtime ? uirep_component(runtime) : NULL;
    for (unsigned k = 1; object && k <= pilot_slot_count && k <= PILOT_SLOTS; k++) {
        int unknown = 0;
        unsigned char *ship = k != slot ? uirep_post_ship(k, &unknown) : NULL;
        if (k != slot && (ship == object || (unknown && pilot_slots[k - 1].object == object))) {
            return 1;
        }
    }
    return 0;
}
/* A ship whose orders no click of slot `slot` may change: another player's ship, or any ship a player holds a
 * post on. A player's own ship it holds no post on is a fleet ship as X4 has it then. */
static int uirep_slot_ship_for(uint64_t runtime, unsigned slot) {
    unsigned char *object = runtime ? uirep_component(runtime) : NULL;
    if (!object) {
        return 0;
    }
    unsigned s = uirep_ship_slot(runtime);
    return (s && s != slot) || uirep_ship_held(object);
}
static int uitrade_friends_ship(unsigned slot, const unsigned char *ship); /* included later: ui_trade/factions.h */
/* A ship of another player's company: no order of slot `slot` changes it. X4 asks whose a ship is where it makes an order,
 * not where it clears a queue or ends a loop. Asked at the apply. */
static int uirep_friends_ship(uint64_t runtime, unsigned slot) {
    unsigned char *object = runtime ? uirep_component(runtime) : NULL;
    return object && uitrade_friends_ship(slot, object);
}
static uint32_t uirep_num_orders(uint64_t ctl) {
    return uirep_num_orders_override
                   ? uirep_num_orders_override(ctl)
                   : ((uint32_t (*)(uint64_t))(void *)(X4B(pnat_base, UIREP_NUM_ORDERS)))(ctl);
}
/* The index an event of this slot meant: the real one of a create it could not have seen applied. */
static uint32_t uirep_q_map(unsigned slot, uint64_t ctl, uint32_t index, uint32_t seen) {
    for (unsigned i = uirep_q_alias_count; i-- > 0 && uirep_q_alias_count - i <= UIREP_Q_ALIASES;) {
        const uirep_q_alias *a = &uirep_q_aliases[i % UIREP_Q_ALIASES];
        if (a->slot == slot && a->ctl == ctl && a->predicted == index && seen < a->seq) {
            if (a->real != index) {
                InterlockedIncrement64(&uirep_q_mapped);
            }
            return a->real;
        }
    }
    return index;
}
/* The menu's own question to X4 (check only), with the points as X4 has them. */
static uint64_t uirep_queue_ask(unsigned hook, const char *spec, uint64_t a[UIREP_ARGS]) {
    const char *const point = strchr(spec, 'p');
    if (point) {
        a[point - spec] = uirep_point_number(pstk_capture_slot, (uint32_t)a[point - spec]);
    }
    return uirep_forward(hook, a);
}
static uint64_t uirep_queue_call(unsigned hook, uint64_t a[UIREP_ARGS]) {
    const uirep_call_spec *c = uirep_queue_spec_of(hook);
    if (!c || !uirep_capture_now()) {
        InterlockedIncrement64(&uirep_passed);
        return uirep_forward(hook, a);
    }
    int k = uirep_spec_checkonly(c->spec);
    if (k >= 0 && (a[k] & 0xffu)) {
        return uirep_queue_ask(hook, c->spec, a); /* a query changes nothing */
    }
    unsigned char data[UIREP_EVENT_MAX];
    unsigned n = 0;
    const char *why = NULL;
    uint32_t seen = uirep_q_own_applied(), predicted = 0;
    data[n++] = (unsigned char)hook;
    data[n++] = (unsigned char)seen;
    data[n++] = (unsigned char)(seen >> 8);
    if (uirep_points_closed(hook, pstk_capture_slot)) {
        why = "own_points";
    }
    for (unsigned i = 0; c->spec[i] && !why; i++) {
        switch (c->spec[i]) {
            case 'I':
                if (!a[i] || !uirep_component(a[i]) || !uirep_check_of(a[i])) {
                    why = "unmapped";
                } else if (uirep_slot_ship_for(a[i], pstk_capture_slot)) {
                    why = "slot_ship"; /* flown by a player: no queue (the Lua side alike) */
                } else {
                    uirep_put_ref(data + n, a[i]);
                    n += UIREP_REF;
                }
                break;
            case 'q':
            case 'o':
                if (a[i] > 0xffffffffu) {
                    why = "index";
                } else {
                    for (unsigned b = 0; b < 4; b++) {
                        data[n++] = (unsigned char)(a[i] >> (8 * b));
                    }
                    if (c->spec[i] == 'o') { /* 0: an order made in this same breath, known by its predicted place */
                        const uint64_t number = uirep_order_number(a[0], (uint32_t)a[i]);
                        memcpy(data + n, &number, 8);
                        n += 8;
                    }
                }
                break;
            case 'p': /* the point as the menu counts it: whose band it is in, the apply knows from the slot */
            case 'u': /* a uint32_t argument: the register's upper half is not part of it */
                for (unsigned b = 0; b < 4; b++) {
                    data[n++] = (unsigned char)(a[i] >> (8 * b));
                }
                break;
            case 'b':
                data[n++] = (unsigned char)a[i];
                break;
            case 's': {
                const char *s = (const char *)(uintptr_t)a[i];
                size_t len = s ? strnlen(s, UIREP_STRING_MAX + 1) : 0;
                if (!s || len > UIREP_STRING_MAX) {
                    why = "string";
                } else {
                    data[n++] = (unsigned char)len;
                    memcpy(data + n, s, len);
                    n += (unsigned)len;
                }
                break;
            }
            default:
                break; /* k */
        }
    }
    if (seen > 0xffffu) {
        why = "seen";
    }
    if (!why && c->returns == UIREP_RET_ORDER) {
        int planned_default = hook == UIREP_H_CREATE3 &&
                              (a[2] & 0xffu); /* the planned default order is not in the queue: 0 */
        predicted = planned_default ? 0 : uirep_num_orders(a[0]) + 1u + uirep_q_pending_of(a[0]);
        for (unsigned b = 0; b < 4; b++) {
            data[n++] = (unsigned char)(predicted >> (8 * b));
        }
    }
    if (why) {
        uirep_note_refusal(uirep_hooks[hook].name, why);
        return 0;
    }
    if (!uirep_push(UIREP_OP_QUEUE, data, n)) {
        return 0;
    }
    InterlockedIncrement64(&uirep_q_captured);
    if (c->returns == UIREP_RET_ORDER) {
        if (predicted) {
            uint32_t seq = ++uirep_q_captured_creates;
            uirep_q_pending_ctl[seq % UIREP_Q_PENDING] = a[0];
            uirep_q_pending_seq[seq % UIREP_Q_PENDING] = seq;
        }
        return predicted;
    }
    if (c->returns == UIREP_RET_PREDICT && k >= 0) {
        a[k] = 1;
        return uirep_queue_ask(hook, c->spec, a);
    }
    return c->returns == UIREP_RET_ONE;
}
/* One queue event of slot `slot` (the probe's frame, every client): 1 = X4 ran it (its answer in what), 0 =
 * nothing ran, the same everywhere (the controllable is gone or a slot ship), -1 = stop (decode; known out of
 * sync and the references differ). */
static int uirep_queue_run(unsigned slot, const unsigned char *data, unsigned n, char *what,
                           size_t capacity) {
    const uirep_call_spec *c = n ? uirep_queue_spec_of(data[0]) : NULL;
    uint64_t a[UIREP_ARGS] = {0}, ctl = 0;
    static char strings[UIREP_ARGS][UIREP_STRING_MAX + 1];
    if (!c || slot < 1 || slot > PILOT_SLOTS || uirep_queue_length(data, n) != n) {
        status_row row = status_begin(what, capacity);
        status_word(&row, "decode");
        return -1;
    }
    uint32_t seen = data[1] | (uint32_t)data[2] << 8, predicted = 0;
    unsigned at = 3;
    int gone = 0;
    for (unsigned i = 0; c->spec[i]; i++) {
        switch (c->spec[i]) {
            case 'I': {
                uint64_t runtime = 0;
                unsigned char *component = NULL;
                int resolved = uirep_resolve(data + at, &runtime, &component);
                at += UIREP_REF;
                if (resolved < 0) {
                    status_row row = status_begin(what, capacity);
                    status_word(&row, "ref_mismatch");
                    return -1;
                }
                if (!resolved) {
                    gone = 1;
                }
                a[i] = runtime;
                if (!i) {
                    ctl = runtime;
                }
                break;
            }
            case 'q':
            case 'p':
            case 'u': {
                uint32_t w = 0;
                for (unsigned b = 0; b < 4; b++) {
                    w |= (uint32_t)data[at + b] << (8 * b);
                }
                at += 4;
                a[i] = c->spec[i] == 'q'   ? uirep_q_map(slot, ctl, w, seen)
                       : c->spec[i] == 'p' ? uirep_point_number(slot, w)
                                           : w;
                break;
            }
            case 'o': {
                uint32_t place = 0;
                uint64_t number = 0;
                memcpy(&place, data + at, 4);
                memcpy(&number, data + at + 4, 8);
                at += 12;
                a[i] = number ? uirep_order_place(ctl, place, number) : uirep_q_map(slot, ctl, place, seen);
                if (!a[i] && !gone) {
                    gone = 4;
                }
                break;
            }
            case 'b':
                a[i] = data[at++];
                break;
            case 's': {
                unsigned len = data[at++];
                memcpy(strings[i], data + at, len);
                strings[i][len] = 0;
                at += len;
                a[i] = (uint64_t)(uintptr_t)strings[i];
                break;
            }
            default:
                a[i] = 0;
                break; /* k: the call itself */
        }
    }
    if (c->returns == UIREP_RET_ORDER) {
        for (unsigned b = 0; b < 4; b++) {
            predicted |= (uint32_t)data[at + b] << (8 * b);
        }
    }
    const char *name = uirep_hooks[data[0]].name;
    uint64_t result = 0;
    if (!gone) {
        gone = uirep_points_closed(data[0], slot)  ? 5
               : uirep_slot_ship_for(ctl, slot) ? 2
               : uirep_friends_ship(ctl, slot)  ? 3
                                                : 0;
    }
    if (!gone) {
        result = uirep_forward(data[0], a);
        InterlockedIncrement64(&uirep_q_calls);
        mpp_cmd_note(slot, ctl);
    } else {
        InterlockedIncrement64(&uirep_q_skipped);
    }
    if (c->returns == UIREP_RET_ORDER &&
        predicted) { /* numbered on every client alike, whether it ran or not */
        uirep_q_alias *al = &uirep_q_aliases[uirep_q_alias_count++ % UIREP_Q_ALIASES];
        al->slot = slot;
        al->ctl = ctl;
        al->predicted = predicted;
        al->real = gone ? 0 : (uint32_t)result;
        al->seq = ++uirep_q_applied[slot - 1];
        InterlockedIncrement64(&uirep_q_creates);
        if (al->real != predicted) {
            InterlockedIncrement64(&uirep_q_moved);
        }
    }
    if (gone) {
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, name);
        status_separate(&row);
        status_append_text(&row, 
                           gone == 5   ? "own_points"
                           : gone == 4 ? "order_gone"
                           : gone == 3 ? "friends_ship"
                           : gone == 2 ? "slot_ship"
                                       : "gone");
    } else if (c->returns == UIREP_RET_VOID) {
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, name);
    } else if (c->returns == UIREP_RET_ORDER) {
        status_row row = status_begin(what, capacity);
        status_key(&row, name);
        status_append_uint(&row, (unsigned)(uint32_t)result);
        status_append_text(&row, "/");
        status_append_uint(&row, predicted);
    } else {
        status_row row = status_begin(what, capacity);
        status_key(&row, name);
        status_append_uint(&row, result & 0xffu);
    }
    return gone ? 0 : 1;
}
#endif /* X4MP_RUST_UI_REPLAY */

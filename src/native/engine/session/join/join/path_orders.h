/* Join part: PORD, the joiner's drop of queued Path orders. Included by session/join/join.h only. */

/* ---- PORD: the joiner's queued Path orders ---- */

/* native_gate_join_porders: the pathing manager keeps a list of queued Path orders that the frame's dispatch
 * swaps out under its lock and runs, each order with the Agent its key names. A load queues orders that the
 * session's frame T ran long before. The capture counts the session's list (status pord_s=), the admission's
 * end the joiner's (pord=). With the option the joiner empties its list under the lock and destroys every
 * order (pord=on:count:dropped:classes, the four commonest order vtables as RVAs with their counts). */
#define JOIN_PORD_MANAGER 0x6cf21c8u
#define JOIN_PORD_LIST 0xb8u
#define JOIN_PORD_LOCK 0x90u
#define JOIN_PORD_LOCK_IAT 0x1bc1408u /* the two imports the dispatch brackets its swap with */
#define JOIN_PORD_UNLOCK_IAT 0x1bc1410u
#ifndef X4MP_RUST_JOIN /* PORD's C; Rust: src/native/rust/engine (the numbers above: both builds) */
static int join_pord_on;
static uint64_t join_pord_count, join_pord_dropped; /* the saver's count: session/join/join_world.h */
static uint32_t join_pord_vt[4], join_pord_vtn[4];
static void join_pord_classes(uint32_t vt, uint32_t *v, uint32_t *n) {
    unsigned k = 0;
    while (k < 4 && v[k] && v[k] != vt) {
        ++k;
    }
    if (k < 4) {
        if (!v[k]) {
            v[k] = vt;
        }
        ++n[k];
    }
}
/* The list's orders counted by class, and with drop taken out of the manager: the count, -1 unreadable. */
static int64_t join_pord_walk(int drop, uint32_t *v, uint32_t *n) {
    unsigned char *m = NULL, *sentinel = NULL, *node = NULL;
    uint64_t size = 0;
    memset(v, 0, 4 * sizeof(*v));
    memset(n, 0, 4 * sizeof(*n));
    if (!join_read(X4P(JOIN_PORD_MANAGER), &m, 8) || !m || !join_read(m + JOIN_PORD_LIST, &sentinel, 8) ||
        !sentinel || !join_read(m + JOIN_PORD_LIST + 8, &size, 8) || size > 100000u) {
        return -1;
    }
    void (*lock)(void *) = NULL, (*unlock)(void *) = NULL;
    if (drop && (!join_read(X4P(JOIN_PORD_LOCK_IAT), &lock, 8) ||
                 !join_read(X4P(JOIN_PORD_UNLOCK_IAT), &unlock, 8) || !lock || !unlock)) {
        return -1;
    }
    if (drop) {
        lock(m + JOIN_PORD_LOCK);
    }
    if (!join_read(sentinel, &node, 8)) {
        if (drop) {
            unlock(m + JOIN_PORD_LOCK);
        }
        return -1;
    }
    unsigned char *first = node;
    if (drop && node != sentinel) {
        *(unsigned char **)sentinel = sentinel;
        *(unsigned char **)(sentinel + 8) = sentinel;
        *(uint64_t *)(m + JOIN_PORD_LIST + 8) = 0;
    }
    if (drop) {
        unlock(m + JOIN_PORD_LOCK);
    }
    int64_t count = 0;
    for (node = first; node && node != sentinel && count < 100000; count++) {
        unsigned char *order = NULL, *next = NULL;
        uintptr_t vt = 0;
        if (!join_read(node, &next, 8) || !join_read(node + 0x18, &order, 8)) {
            break;
        }
        if (order && join_read(order, &vt, 8) && vt > (uintptr_t)image) {
            join_pord_classes((uint32_t)(X4R(vt)), v, n);
        }
        if (drop && order) {
            ((void (*)(void *, int))(*(void ***)order)[0])(order, 1);
            ++join_pord_dropped;
        }
        node = next;
    }
    return count;
}
static void join_pord_text(char *out, size_t cap, const uint32_t *v, const uint32_t *n) {
    size_t at = 0;
    out[0] = 0;
    for (unsigned k = 0; k < 4 && v[k] && at + 24 < cap; k++) {
        at += (size_t)snprintf(out + at, cap - at, "%s%x=%u", k ? "," : "", v[k], n[k]);
    }
    if (!at) {
        snprintf(out, cap, "-");
    }
}
#endif

/* ---- PORD drain: every session client applies the queued Path orders at T ---- */

/* native_gate_join_pord_drain (on). Declining a save while the list holds orders (the busy test, saver.h)
 * made joins fail outright in a busy sector: twenty refusals in a row, most of them path_orders. Instead
 * every session client applies the list at the boundary after T (learnt from SAVE_AT, gate.join_avdc_at),
 * before the capture, through the manager's own ApplyQueuedOrders (the call the frame of T+1 makes first, and
 * X4's own save and load make too): the same orders in the same order on every client, as T+1 would run them,
 * nothing of the step between. The save then holds their effects, the busy test finds none, and at T+1 no
 * client has orders left. A list that still holds orders after JOIN_PORD_PASSES calls (an applied order may
 * queue more) keeps the busy test's answer. Row JOIN_PORD_DRAIN on every client that applied any. C in both
 * builds (it calls join_pord_walk and join_pord_text, Rust in the Rust build).
 *
 * The call goes the way X4's own three calls go (perf/v3_register/wake.rs): with X4MP_V3_REGISTER on, a ship
 * that was left out of step T and has an order now gets T's stamp, as on the joiner; else X4's refresh in
 * T+1 would pass it over on the session's PCs alone. The switch off: X4's function and nothing else. */
#ifdef X4_RUST_BRIDGE
extern void x4v3r_apply_orders(uintptr_t manager); /* PathingManager::ApplyQueuedOrders, 0xeace40 */
#else                                              /* a C build has no register: X4's function itself */
#define JOIN_PORD_APPLY 0xeace40u
static void x4v3r_apply_orders(uintptr_t manager) {
    ((void (*)(void *))(void *)(X4P(JOIN_PORD_APPLY)))((void *)manager);
}
#endif
#define JOIN_PORD_PASSES 8u
#define JOIN_PORD_ON_COLLISION 0x2c51478u /* U::Path::OnCollisionOrder */
static uint32_t
        join_pord_collide; /* CBUSY (below): the collision orders the drain at this boundary applies */
static uint64_t join_pord_collide_tick;
static int join_pord_drain_on = 1;
static uint64_t join_pord_drains, join_pord_drained;
static void (*join_pord_apply_test)(void *manager); /* tests: a synthetic ApplyQueuedOrders */
static void join_pord_drain(uint64_t completed) {
    uint32_t v[4], n[4];
    if (!join_pord_drain_on) {
        return;
    }
    const int64_t pending = join_pord_walk(0, v, n);
    unsigned char *m = NULL;
    if (pending <= 0 || !join_read(X4P(JOIN_PORD_MANAGER), &m, 8) || !m) {
        return;
    }
    join_pord_collide = 0;
    join_pord_collide_tick = completed;
    for (unsigned k = 0; k < 4; k++) {
        if (v[k] == JOIN_PORD_ON_COLLISION) {
            join_pord_collide += n[k];
        }
    }
    char classes[120];
    join_pord_text(classes, sizeof(classes), v, n);
    int64_t left = pending;
    unsigned passes = 0;
    LARGE_INTEGER from, to, each;
    QueryPerformanceCounter(&from);
    while (left > 0 && passes < JOIN_PORD_PASSES) { /* an applied order may queue more: again, bounded */
        if (join_pord_apply_test) {
            join_pord_apply_test(m);
        } else {
            x4v3r_apply_orders((uintptr_t)m);
        }
        ++passes;
        left = join_pord_walk(0, v, n);
    }
    QueryPerformanceCounter(&to);
    QueryPerformanceFrequency(&each);
    ++join_pord_drains;
    join_pord_drained += (uint64_t)pending;
    char row[240];
    const int k =
            snprintf(row, sizeof(row),
                     "[X4LAN] NATIVE_GATE JOIN_PORD_DRAIN tick=%llu applied=%lld left=%lld passes=%u "
                     "classes=%s us=%lld\r\n",
                     (unsigned long long)completed, (long long)pending, (long long)left, passes, classes,
                     (long long)(each.QuadPart ? (to.QuadPart - from.QuadPart) * 1000000 / each.QuadPart : 0));
    if (k > 0) {
        crash_note_write(row, k < (int)sizeof(row) ? k : (int)sizeof(row) - 1);
    }
}
/* CBUSY (native_gate_join_collide_busy, default off): a collision in step T leaves the session two things a
 * joiner does not get. The physics callback queues an OnCollisionOrder (the PORD drain above applies it on
 * every session client before the save) and posts an ObjectCollidedEvent (0x28 bytes, +0x18 the other
 * object's runtime ID) to the ship's event source at the time of T, delivered to its script listeners in step
 * T+1. The load keeps no ObjectCollidedEvent: two docking ships that had touched at T held one each on the
 * session alone and were the first motion split at T+1. With the option the saver declines a save with either
 * at T as busy ("collisions:<orders>/<events>"); the relay asks again a few ticks later, as for the other busy
 * answers. */
#define JOIN_COLLIDED_EVENT 0x2ba7210u /* U::ObjectCollidedEvent */
static int join_collide_busy_on;
static uint64_t join_collide_declined;
static uint32_t join_collided_events(void) {
    uint64_t count = 0;
    unsigned char *node = NULL;
    uint32_t found = 0;
    if (!join_read(join_evq_at(JOIN_EVQ_COUNT), &count, 8) || !count ||
        !join_read(join_evq_at(JOIN_EVQ_LEFT), &node, 8)) {
        return 0;
    }
    for (uint64_t i = 0; i < count && i < 200000u && node; i++, node = join_evq_next(node)) {
        unsigned char *src = NULL, *q = NULL, *e = NULL;
        uint64_t m = 0;
        if (!join_read(node + 0x28, &src, 8) || !src || !join_read(src + 0x20, &q, 8) || !q ||
            !join_read(q + 0x28, &m, 8) || !join_read(q + 0x20, &e, 8)) {
            continue;
        }
        for (uint64_t k = 0; k < m && k < 4096u && e; k++, e = join_evq_next(e)) {
            unsigned char *ev = NULL;
            uintptr_t v = 0;
            if (!join_read(e + 0x28, &ev, 8) || !ev || !join_read(ev, &v, 8)) {
                break;
            }
            if (v >= (uintptr_t)image && X4R(v) == JOIN_COLLIDED_EVENT) {
                ++found;
            }
        }
    }
    return found;
}
static int join_collide_pending(uint64_t completed, char *why, size_t cap) {
    if (!join_collide_busy_on) {
        return 0;
    }
    const uint32_t orders = join_pord_collide_tick == completed ? join_pord_collide : 0u;
    const uint32_t events = join_collided_events();
    if (!orders && !events) {
        return 0;
    }
    ++join_collide_declined;
    snprintf(why, cap, "collisions:%u/%u", orders, events);
    return 1;
}

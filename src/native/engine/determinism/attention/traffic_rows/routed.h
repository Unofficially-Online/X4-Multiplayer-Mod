/* Traffic rows, part: the render pass's calls, routed. */

/* ---- The render pass's calls, routed ---- */

static void *tp_target(unsigned call) {
    return X4P(rc_calls[call].target);
}
/* The render pass leaves the network. */
static void tp_render_end(void *outer) {
    if (tp_stretch) {
        Sleep(tp_stretch);
    }
    InterlockedExchangePointer(&tp_render_state.inside, outer);
}
/* A menu can hide this call on one client. In view mode the renderer must neither advance
 * a member window nor overwrite the simulation time: the start and end stubs see to both, and nothing is
 * written, for our pass can be in the same network on its own thread. With tp_still 0 the times are held and
 * put back, as until 0.29.1. A nested hold belongs to its caller. */
static void tp_render(void *network, void *zone, void *view) {
    InterlockedIncrement64(&rc_stub_calls[TP_RENDER_CALL]);
    if (tp_mode != TP_VIEW || !network || tp_ours()) {
        tp_update(network, zone, view);
        return;
    }
    /* In this order: for the pass no render call is about when `inside` is empty and `calls` stands still. */
    void *const outer = InterlockedExchangePointer(&tp_render_state.inside, network);
    InterlockedIncrement64(&tp_render_state.calls);
    if (tp_still) {
        tp_update(network, zone, view);
        tp_render_end(outer);
        return;
    }
    unsigned char *objects[128];
    double times[128];
    unsigned char held[128];
    const unsigned n = tq_objects(network, objects, 128);
    unsigned count = 0;
    for (unsigned k = 0; k < n; k++) {
        held[k] = tp_read_time(objects[k], &times[k]) && times[k] != TP_E8_HELD;
        if (held[k]) {
            tp_write_time(objects[k], TP_E8_HELD);
            count++;
        }
    }
    tp_update(network, zone, view);
    tp_render_end(outer);
    for (unsigned k = 0; k < n; k++) {
        if (held[k]) {
            tp_write_time(objects[k], times[k]);
        }
    }
    InterlockedExchangeAdd64(&tp_render_state.held, (LONG64)count);
    if (n >= 128) {
        InterlockedIncrement64(&tp_render_state.full);
    }
}
/* 0x3dde10(a, out, b, flag): a's transform in b's frame. Ours: from the simulation, both in a's cluster at
 * the thread's time. The same float sums on every client: keep their order. */
static void *tp_relative_at(void *a, float *out, void *b, unsigned char flag, unsigned call) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    void *const cluster = a && b && tp_ours() ? rc_ancestor(a, 0xf) : NULL;
    if (!cluster || rc_ancestor(b, 0xf) != cluster) {
        return (tp_relative_native ? tp_relative_native : (tp_relative_fn)tp_target(call))(a, out, b, flag);
    }
    InterlockedIncrement64(&tp_relative);
    __declspec(align(16)) float ta[16], tb[16];
    const double now = rc_thread_time();
    rc_gtr(a, ta, now, cluster);
    rc_gtr(b, tb, now, cluster);
    const float d[3] = {ta[0] - tb[0], ta[1] - tb[1], ta[2] - tb[2]};
    float m[16];
    for (unsigned j = 0; j < 3; j++) {
        m[j] = d[0] * tb[4 + 4 * j] + d[1] * tb[5 + 4 * j] + d[2] * tb[6 + 4 * j];
    }
    m[3] = 0;
    for (unsigned i = 0; i < 3; i++) {
        for (unsigned j = 0; j < 3; j++) {
            m[4 + 4 * i + j] = ta[4 + 4 * i] * tb[4 + 4 * j] + ta[5 + 4 * i] * tb[5 + 4 * j] +
                               ta[6 + 4 * i] * tb[6 + 4 * j];
        }
        m[7 + 4 * i] = 0;
    }
    memcpy(out, m, sizeof(m));
    return out;
}
static void *tp_relative_a(void *a, float *out, void *b, unsigned char flag) {
    return tp_relative_at(a, out, b, flag, TP_RELATIVE_CALL);
}
static void *tp_relative_b(void *a, float *out, void *b, unsigned char flag) {
    return tp_relative_at(a, out, b, flag, TP_RELATIVE_CALL + 1);
}
static void *tp_relative_c(void *a, float *out, void *b, unsigned char flag) {
    return tp_relative_at(a, out, b, flag, TP_RELATIVE_CALL + 2);
}
/* 0x6e59b0(ship, position, transform, parent): a real traffic ship placed on its lane. */
static void tp_place_at(void *ship, void *pos, void *posrot, void *parent, unsigned call) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    const int ours = tp_ours();
    if (tp_skip(ours)) {
        InterlockedIncrement64(&tp_place_skipped);
        return;
    }
    InterlockedIncrement64(&tp_place[ours]);
    /* Policy rows: the ship and where. */
    if (rc_pick_rows_ticks && ship && pos) {
        rc_pick_note_pos(0x10fu, ship, RC_OBJ_R12, ours, (const float *)pos);
    }
    if (ours) {
        tp_keep((unsigned char *)ship, pos, posrot);
    }
    (tp_place_native ? tp_place_native : (tp_place_fn)tp_target(call))(ship, pos, posrot, parent);
}
static void tp_place_a(void *ship, void *pos, void *posrot, void *parent) {
    tp_place_at(ship, pos, posrot, parent, TP_PLACE_CALL);
}
static void tp_place_b(void *ship, void *pos, void *posrot, void *parent) {
    tp_place_at(ship, pos, posrot, parent, TP_PLACE_CALL + 1);
}
/* 0x8c0180(traffic, ship, now, start, end, lane): a real traffic ship's collision-ignore pairs (result unused
 * at the call). */
static void *tp_filter_call(void *traffic, void *ship, double now, double start, double end, void *lane) {
    InterlockedIncrement64(&rc_stub_calls[TP_FILTER_CALL]);
    const int ours = tp_ours();
    if (tp_skip(ours)) {
        InterlockedIncrement64(&tp_filter_skipped);
        return NULL;
    }
    InterlockedIncrement64(&tp_filter[ours]);
    return (tp_filter_native ? tp_filter_native : (tp_filter_fn)tp_target(TP_FILTER_CALL))(traffic, ship, now,
                                                                                           start, end, lane);
}
/* 0xfb36d0: an instance drawn for the view; never for the pass's views. */
static void tp_draw(uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t f, uint64_t g,
                    uint64_t h) {
    InterlockedIncrement64(&rc_stub_calls[TP_DRAW_CALL]);
    if (tp_ours()) {
        InterlockedIncrement64(&tp_draw_skipped);
        return;
    }
    (tp_draw_native ? tp_draw_native : (tp_draw_fn)tp_target(TP_DRAW_CALL))(a, b, c, d, e, f, g, h);
}
/* 0x83ef20(zone, 1): is a player near this zone, and is it awake? With 1 X4 reads the zone's level and parents in the
 * picture's copy, of which there are two. After a late join one of the joiner's copies still held its load's level: the
 * joiner's pass left a station's traffic out for one step and made its ships one step later than the others (24 Dec
 * 2026). The simulation asks with 0, as Zone::Move does (0x834cb7): the zone's own level and parents, on every client.
 * The picture's own question stays X4's. tp_near_apart: how often a copy's level was not the zone's own. */
static char tp_near_at(void *zone, char copy, int sim, unsigned call) {
    InterlockedIncrement64(&rc_stub_calls[call]);
    if (sim && zone) {
        const unsigned char *const at = (const unsigned char *)zone;
        const int32_t level = *(const volatile int32_t *)(at + X4_OFF_COMPONENT_ATTENTION);
        InterlockedIncrement64(&tp_near);
        for (unsigned bank = 0; bank < 2; bank++) {
            if (*(const volatile int32_t *)(at + X4_OFF_COMPONENT_VIEW_ATTENTION +
                                            bank * X4_OFF_COMPONENT_VIEW_CACHE_STRIDE) != level) {
                InterlockedIncrement64(&tp_near_apart);
                break;
            }
        }
        copy = 0;
    }
    return (tp_near_native ? tp_near_native : (tp_near_fn)tp_target(call))(zone, copy);
}
static char tp_near_view(void *zone, char copy) {
    return tp_near_at(zone, copy, tp_ours(), TP_NEAR_CALL);
}
/* The traffic task's own pass: one step's, the ships' thread parked. */
static char tp_near_task(void *zone, char copy) {
    if (x4sown_craft_quiet(zone)) { /* X4 switches it off then, if it is on */
        InterlockedIncrement64(&rc_stub_calls[TP_NEAR_CALL + 1]);
        x4tells_look(zone, 1);
        return 0;
    }
    const char is_near = tp_near_at(zone, copy, tp_mode != TP_OFF, TP_NEAR_CALL + 1);
    if (tp_mode != TP_OFF) {
        x4tells_look(zone, !is_near);
    }
    if (is_near) {
        x4sown_pictures_begins(zone);
    }
    return is_near;
}
#include "determinism/attention/traffic_rows/c_kept_hook.h"

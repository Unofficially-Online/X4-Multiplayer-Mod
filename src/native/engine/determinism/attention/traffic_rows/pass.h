/* Traffic rows, part: the pass over every view point, with its join watch. */

/* ---- The pass ---- */

/* The camera 0x82f1e0 compares a view's +0x90 with: its two loads (cutscene manager +0xb0, else universe
 * +0x3d0), as installed. */
static void *tp_camera(void) {
    const int routed = rc_page && (rc_installed_groups & (1u << RC_TRAFFIC_VIEWS));
    unsigned char *manager = routed ? rc_page + RC_MANAGER : *(unsigned char *volatile *)(X4P(RC_CUTSCENE)),
                  *universe;
    void *camera = NULL;
    if (manager) {
        x4_cutscene_manager_read_camera_at(manager, &camera, 8);
    }
    if (!camera) {
        universe = routed ? rc_page + RC_SHADOW : *(unsigned char *volatile *)(X4P(RC_UNIVERSE));
        if (universe) {
            read_local(universe + 0x3d0, &camera, 8);
        }
    }
    return camera;
}
/* Diagnostic: the first network whose objects a joiner's restart switched, its objects, and from then on its
 * checks, ready checks, passes and passes cut for no player point in its sector (status
 * watch=checks/ready/passes/nopoint:bytes, bytes = +0x28c and +0x1d0 per switched object: '10' = marked and
 * still off, '01' = on, '00' = rebuilt and off again). */
#include "determinism/attention/traffic_rows/c_shared_watch.h"
static void tp_watch_note(uint8_t stage, uint8_t ready) {
    if (!tp_watch_nobjects) {
        return;
    }
    const LONG at = InterlockedIncrement(&tp_watch_nevents) - 1;
    if (at >= (LONG)TP_WATCH_EVENTS) {
        return;
    }
    unsigned char on = 9, marked = 9;
    read_local(tp_watch_objects[0] + 0x1d0, &on, 1);
    read_local(tp_watch_objects[0] + 0x28c, &marked, 1);
    tp_watch_events[at] = (tp_watch_event){stats.issued, GetCurrentThreadId(), stage, on, marked, ready};
}
static void tp_watch_join(uint64_t tick) {
    (void)tick;
    if (tp_watch_network) {
        tp_watch_note(5, 0);
    }
}
static int tp_read_time(unsigned char *object, double *time) {
    return read_local(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, time, sizeof(*time));
}
static void tp_write_time(unsigned char *object, double time) {
    memcpy(object + X4_OFF_MASS_TRAFFIC_OBJECT_LAST_UPDATE_TIME, &time, sizeof(time));
}
static void tp_update(void *network, void *zone, void *view) {
    (tp_traffic_native ? tp_traffic_native : (tp_traffic_fn)(void *)(X4P(TP_TRAFFIC)))(network, zone, view);
}
static void tp_run_view(void *network, void *zone, void *view) {
    /* 'observe': the objects' last update times are put back, so the render pass runs as natively. */
    unsigned char *objects[128];
    double times[128];
    unsigned n = 0;
    if (tp_mode == TP_OBSERVE) {
        n = tq_objects(network, objects, 128);
        for (unsigned k = 0; k < n; k++) {
            tp_read_time(objects[k], &times[k]);
        }
    }
    tp_thread = GetCurrentThreadId();
    if (tp_mode == TP_OBSERVE) {
        tp_render_state.skip = (LONG64)(uintptr_t)&n; /* the pass's mark on its stack */
    } else {
        tp_render_state.only = (LONG64)(uintptr_t)&n;
    }
    if (tp_render_state.inside == network) {
        InterlockedIncrement64(&tp_render_state.met);
    }
    /* No render call in there and none begun until the end: what was kept back is the pass's own. */
    const LONG64 calls = tp_render_state.calls;
    const int alone = !tp_render_state.inside;
    const LONG64 kept = tp_render_state.kept;
    tp_update(network, zone, view);
    const LONG64 back = tp_render_state.kept - kept;
    if (alone && tp_render_state.calls == calls) {
        InterlockedExchangeAdd64(&tp_render_state.refused, back);
    }
    tp_render_state.skip = 0;
    tp_thread = 0;
    if (tp_mode == TP_VIEW) {
        tp_render_state.only = 1;
    }
    InterlockedIncrement64(&tp_calls);
    for (unsigned k = 0; k < n; k++) {
        tp_write_time(objects[k], times[k]);
    }
}
/* The render pass's traffic update of one zone for every view point in its sector. */
static void tp_pass(void *network, void *zone) {
    if (tp_mode == TP_OFF || !network || !zone || tp_thread) {
        return;
    }
    void *const sector = rc_ancestor(zone, 0x58);
    const LONG count = InterlockedCompareExchange(&rc_shape_count, 0, 0);
    const int watched = tp_watch_network && network == tp_watch_network;
    if (!sector || count <= 0) {
        if (watched) {
            InterlockedIncrement64(&tp_watch_nopoint);
        }
        return;
    }
    int any = 0;
    void *const camera = tp_camera();
    for (LONG i = 0; i < count && i < (LONG)VIEW_MAX; i++) {
        void *const point = rc_shape_points[i];
        if (!point || rc_shape_sectors[i] != sector) {
            continue;
        }
        if (watched) {
            InterlockedIncrement64(&tp_watch_passes);
            tp_watch_note(4, 0);
        }
        if (!any++) {
            InterlockedIncrement64(&tp_zones);
        }
        tp_view_t *const view = &tp_views[i];
        memset(view, 0, sizeof(*view));
        memset(tp_eyes[i], 0, sizeof(tp_eyes[i]));
        view->slot[0] = tp_eyes[i];
        view->slot[1] = point;
        view->slot[0x12] = camera;
        tp_run_view(network, zone, view);
    }
    if (watched && !any) {
        InterlockedIncrement64(&tp_watch_nopoint);
    }
    if (any) {
        tq_note(network, 0x10eu, &tp_grown);
    }
}

/* Traffic rows, part: the view buffers, pass state and test callbacks. */

static int tp_mode;
static volatile DWORD tp_thread; /* the thread inside the pass's own 0x82f1e0 call, else 0 */
/* The stubs' marks (x4/ui/traffic_hook.h): the thunk skips the observe pass. In view mode only the pass may
 * run the hook, start a window and write a time, with 1 meaning nobody between passes. The counters describe
 * render calls. */
static struct {
    volatile LONG64 skip, only;
    volatile LONG64 calls, held, full;
    volatile LONG64 kept; /* times the render pass did not write (the end stub) */
    volatile LONG64 own; /* times written there: the pass's own, the same number on every PC */
    volatile LONG64 refused; /* the pass's own writes kept back, seen while no render call was about: 0 */
    volatile LONG64 met; /* our pass began in a network the render pass was in */
    void *volatile inside; /* the network the render pass is in */
} tp_render_state;
/* X4MP_PICTURE_STILL: 2 = the render pass writes nothing into X4's objects, 0 = it holds their times and puts
 * them back (until 0.29.1). tp_stretch: tests only, milliseconds each of its updates takes longer. */
static int tp_still = 2;
static unsigned tp_stretch;
static __declspec(align(16)) unsigned char tp_eyes[VIEW_MAX][0x90];
static tp_view_t tp_views[VIEW_MAX];
static volatile LONG64 tp_zones, tp_calls, tp_late[2], tp_early[2], tp_place[2], tp_place_skipped,
        tp_filter[2], tp_filter_skipped, tp_draw_skipped, tp_relative, tp_grown, tp_near, tp_near_apart;
/* tests only: replace the native functions */
static tp_traffic_fn tp_traffic_native;
static tp_relative_fn tp_relative_native;
static tp_place_fn tp_place_native;
static tp_filter_fn tp_filter_native;
static tp_draw_fn tp_draw_native;
static tp_near_fn tp_near_native;
static unsigned char *(*tp_component_native)(uint64_t id);
/* This step's kept targets (any thread of the traffic pass), and what became of all of them (the thread that
 * releases the pathing pass; full: any). metres: the longest way one was wrong by; step: the last one's. */
static tp_kept_t tp_kept[TP_KEPT];
static volatile LONG tp_kept_count;
static LONG64 tp_turned_kept, tp_turned_righted, tp_turned_left, tp_turned_step;
static volatile LONG64 tp_turned_full;
static double tp_turned_metres;

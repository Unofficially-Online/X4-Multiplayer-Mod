/* A local device change must not alter the shared throttle or the rounding of rotation requests.
 * In a session restore the exact setpoint after the device switch and bypass controller
 * shaping. Observe mode records the difference without restoring it. Both entry points stay
 * pinned. */
#include "x4/input/controller.h"
enum {
    CTLS_OFF,
    CTLS_ON,
    CTLS_OBSERVE
};
static struct {
    int mode, installed, shaping_on;
    unsigned char shape_patched[5];
    volatile LONG64 shaped, shape_runs;
    ctls_shape_fn shape_original_test;
    const char *why;
    unsigned char *page;
    unsigned char patched[5];
    volatile LONG64 calls, changed, restored, flips;
    uint64_t last_tick;
    float last_before, last_after;
    ctls_fn original_test;
    float *setpoint_test;
    ctls_setter_fn setter_test;
    unsigned char *input_test;
} ctls = {.why = "off"};
static int view_cas_bytes(unsigned rva, const unsigned char *expected, const unsigned char *value,
                          unsigned n);   /* determinism/attention/view_points.h */
#include "players/input/start_hands.h"   /* player 1's hands at the first steps: the save's on every PC */
static float *ctls_setpoint(void) {
    return ctls.setpoint_test ? ctls.setpoint_test : ctls_image_setpoint();
}
/* Around X4's call: the setpoint as it was before it, while a session is live ('observe':
 * counted, X4's value kept). */
static void ctls_dispatch(unsigned char *client) {
    const ctls_fn original = ctls.original_test ? ctls.original_test : ctls_device_original(ctls.page);
    if (ctls.mode == CTLS_OFF || !stats.active) {
        original(client);
        return;
    }
    float *setpoint = ctls_setpoint();
    const float before = *setpoint;
    InterlockedIncrement64(&ctls.calls);
    original(client);
    const float after = *setpoint;
    if (!memcmp(&before, &after, sizeof(float))) {
        return;   /* bitwise: -0 against 0 is a change of the simulation's bytes */
    }
    InterlockedIncrement64(&ctls.changed);
    ctls.last_tick = stats.issued;
    ctls.last_before = before;
    ctls.last_after = after;
    if (ctls.mode != CTLS_ON) {
        return;
    }
    *setpoint = before;
    InterlockedIncrement64(&ctls.restored);
}
__attribute__((noinline)) static void ctls_entry(void *client) {
    ctls_dispatch(client);
    if (ctls.mode != CTLS_OFF) {
        shands_frame(ctls.mode == CTLS_ON);
    }
}
/* Around X4's shaping of a rotation request (simulation, every slot): none while a session is
 * live ('observe': X4's, counted). */
static void ctls_shape_dispatch(unsigned char *controller, float *request, float max, float exponent) {
    const ctls_shape_fn original =
            ctls.shape_original_test ? ctls.shape_original_test : ctls_shape_original(ctls.page);
    if (ctls.mode == CTLS_OFF || !stats.active) {
        original(controller, request, max, exponent);
        return;
    }
    InterlockedIncrement64(&ctls.shape_runs);
    if (ctls_shape_active(controller)) {
        InterlockedIncrement64(&ctls.shaped);
    }
    if (ctls.mode == CTLS_OBSERVE) {
        original(controller, request, max, exponent);
    }
}
__attribute__((noinline)) static void ctls_shape_entry(void *controller, float *request, float max,
                                                       float exponent) {
    ctls_shape_dispatch(controller, request, max, exponent);
}
/* gate.ctl_setpoint(mode): 1 on, 2 observe, 0 off. Before the first tick, on the frame thread
 * (GameClient::Move runs on it, so it is not inside the entry while the five bytes change;
 * the entry is one 16-byte block: one exchange). 1: as asked. */
static int ctls_arm(int mode) {
    if (mode == CTLS_OFF) {
        if (ctls.shaping_on && view_cas_bytes(CTLS_SHAPE, ctls.shape_patched, ctls_shape_pin, 5)) {
            ctls.shaping_on = 0;
        }
        if (ctls.installed && view_cas_bytes(CTLS_ENTRY, ctls.patched, ctls_pin_a, 5)) {
            ctls.installed = 0;
        }
        if (!shands_restore() || ctls.installed || ctls.shaping_on) {
            ctls.why = "restore";
            return 0;
        }
        ctls.why = "off";
        ctls.mode = CTLS_OFF;
        return 1;
    }
    ctls.mode = mode == CTLS_OBSERVE ? CTLS_OBSERVE : CTLS_ON;
    if (ctls.installed) {
        return shands_arm();
    }
    if (!ctls_pins()) {
        ctls.why = "pins";
        ctls.mode = CTLS_OFF;
        return 0;
    }
    if (!ctls.page && !(ctls.page = ctls_alloc_page())) {
        ctls.why = "page";
        ctls.mode = CTLS_OFF;
        return 0;
    }

    if (!ctls_prepare_entries(ctls.page, ctls.patched, ctls.shape_patched, ctls_entry, ctls_shape_entry)) {
        ctls.why = "page";
        ctls.mode = CTLS_OFF;
        return 0;
    }
    /* the shaping first (the simulation's thread may be in it: one 16-byte block, one exchange),
     * then the setpoint's */
    if (!view_cas_bytes(CTLS_SHAPE, ctls_shape_pin, ctls.shape_patched, 5)) {
        ctls.why = "shape_entry";
        ctls.mode = CTLS_OFF;
        return 0;
    }
    ctls.shaping_on = 1;
    if (!view_cas_bytes(CTLS_ENTRY, ctls_pin_a, ctls.patched, 5)) {
        if (view_cas_bytes(CTLS_SHAPE, ctls.shape_patched, ctls_shape_pin, 5)) {
            ctls.shaping_on = 0;
        }
        ctls.why = "entry";
        ctls.mode = CTLS_OFF;
        return 0;
    }
    ctls.installed = 1;
    if (!shands_arm()) {
        ctls_arm(CTLS_OFF);
        ctls.why = "start_hands";
        return 0;
    }
    ctls.why = "-";
    return 1;
}
/* 1 while the entry is ours (or the hook is off). */
static int ctls_intact(void) {
    return ctls_image_intact(ctls.installed, ctls.shaping_on, ctls.patched, ctls.shape_patched);
}
/* Test only (gate.pilot_ctl_flip(value)): X4's own setter of controller active on this client,
 * as its pad poll (1) or mouse update (0) calls it; no value: the other one. The new value,
 * -1 when refused. */
static int ctls_flip(int value) {
    unsigned char *input = ctls.input_test;
    if (!input && !ctls_image_input(&input)) {
        return -1;
    }
    if (!ctls.setter_test && !ctls_setter_pin()) {
        return -1;
    }
    unsigned char now = 0;
    if (!ctls_image_active(input, &now)) {
        return -1;
    }
    const unsigned char want = value < 0 ? (unsigned char)!now : (unsigned char)(value != 0);
    (ctls.setter_test ? ctls.setter_test : ctls_image_set)(input, want);
    InterlockedIncrement64(&ctls.flips);
    return input[CTLS_ACTIVE];
}
static int ctls_status(char *out, size_t capacity) {
    const int n = snprintf(out, capacity,
                           "mode=%s installed=%d intact=%d why=%s calls=%lld changed=%lld restored=%lld "
                           "last=%llu:%.6f/%.6f shaped=%lld shape_calls=%lld flips=%lld",
                           ctls.mode == CTLS_ON        ? "on"
                           : ctls.mode == CTLS_OBSERVE ? "observe"
                                                       : "off",
                           ctls.installed, ctls_intact(), ctls.why, (long long)ctls.calls,
                           (long long)ctls.changed, (long long)ctls.restored,
                           (unsigned long long)ctls.last_tick, ctls.last_before, ctls.last_after,
                           (long long)ctls.shaped, (long long)ctls.shape_runs, (long long)ctls.flips);
    return n > 0 && (size_t)n < capacity ? n : 0;
}

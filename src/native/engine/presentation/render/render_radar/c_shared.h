/* Measure the difference between Camera::GetOffset and the displayed bank by default.
 * native_gate_render_radar_bars = 'drawn' also corrects the hull and shield bars. */
#include "presentation/render/render_radar/bars_shared.h"
#include "presentation/render/render_radar/bars_status.h"

/* Render radar, part: the state, the pins and vtable slots checked, the failure, and an
 * object's vtable as an image offset. */

/* ---- State ---- */

/* The mode and the checks: the main thread at arming and at the gate tick. */
static int rradar_mode, rradar_armed, rradar_pending, rradar_pins_checked, rradar_restored = 1,
                                                                           rradar_lag_on = 1;
static volatile LONG rradar_active;
static volatile LONG64 rradar_failures;
static volatile int rradar_open;
static volatile DWORD rradar_open_thread;
static const char *rradar_stage = "off", *rradar_why = "-";
/* The banks written in this call: the MoveWorker inside slot 10. */
static rradar_camera rradar_cameras[RRADAR_CAMERAS];
static unsigned rradar_camera_count;
/* The last radar camera seen (the status names it). */
static struct {
    unsigned index, count, zone_at, chain_n;
    int model;
    unsigned char *camera, *anchor, *holomap, *zone, *ship;
    uint32_t anchor_vt, chain_vt[RRADAR_CHAIN_SHOWN];
    uint64_t focus, chain_id[RRADAR_CHAIN_SHOWN]; /* the chain's runtime IDs: whose cockpit the radar hangs in */
} rradar_seen;
/* Counters, maxima and residuals: the MoveWorker; the status reads them unlocked (diagnostic). */
static uint64_t rradar_calls, rradar_idle, rradar_found, rradar_no_focus, rradar_table, rradar_frame_miss,
        rradar_level, rradar_identity;
static uint64_t rradar_yaw, rradar_full_model, rradar_miss, rradar_rehung, rradar_written, rradar_restores,
        rradar_eye, rradar_foreign;
static uint64_t rradar_cached, rradar_full, rradar_nested, rradar_lag, rradar_refill, rradar_other,
        rradar_big, rradar_hung, rradar_hung_whole,
        rradar_map_turned; /* of rradar_hung: fitted by the camera in the map, which hangs turned in its cockpit */
static int rradar_whole = 1; /* a hung radar last turned by the whole rotation, not the heading alone */
static double rradar_lag_max, rradar_other_max, rradar_big_max;
static double rradar_residual_last, rradar_residual_max, rradar_centre_err_max, rradar_d_last, rradar_d_max;
static rdisp_stat rradar_d;

/* ---- Pins ---- */

static const struct {
    unsigned rva, size;
    const char *sha;
} rradar_pin_table[] = {
        {0xda1f50u, 0x458u,
         "a5a4e7394af3fbacec95c3273e9e8c93a0e3f2937362a50a79edb4e2280c4057"}, /* the controller's transform */
        {0x97a300u, 0x3dcu,
         "f494c5a2d068a5be0bdf2897a6def0ad99b378c609919e47a7fdc8452374950d"}, /* Camera::GetOffset */
        {0xdf9f10u, 0x106u,
         "2238f53ae3c3c181eb5ac455e289b3048a13f90e68dc9cf29c53bc5fcfb1f614"}, /* RadarBehavior vfunc13: the reference */
        {0xdfa040u, 0x33u,
         "7a9592c97fd7bca17e1cd828cdaea79b590849611202d1f979cf7123097921e4"}}; /* RadarBehavior vfunc24: the axis test */

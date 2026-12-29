/* Shared display sample state. Keep one instance for C and Rust. */

static int rdisp_walk_on, rdisp_walk_motion, rdisp_walk_last_valid;
static rdisp_xf rdisp_walk_last;
/* What hits this client's player shakes its picture (players/camera/pilot_walk_camera, own_shake::between): the
 * shake is no motion to be drawn on by s, each frame gets that of its own moment. rdisp_shaken: this step or the
 * one before; rdisp_walk_shaken: and it walks; rdisp_walk_rest: its camera in the room without the shake. */
static int rdisp_shaken, rdisp_walk_shaken;
static rdisp_xf rdisp_walk_rest;
static unsigned char *rdisp_walk_last_key, *rdisp_walk_last_anchor;
static double rdisp_walk_dp[3], rdisp_walk_w[3], rdisp_walk_m_max;
static uint64_t rdisp_walk_frames, rdisp_walk_resets, rdisp_walk_snaps, rdisp_walk_steps;
static int
rfoot_own_landing(void); /* presentation/render/render_foot.h: this client's own player landed at this step */
static int
rfoot_own_air(void); /* render_foot.h: in the air 1, on the ground 0, unknown -1 (after rfoot_own_landing) */
/* The own walk's prediction (players/on_foot/foot_predict.h, native_gate_foot_predict): the step's sample,
 * the frame's shown camera. */
#include "players/on_foot/foot_predict/forward.h"
static unsigned rdisp_far_count, rdisp_far_items;
static int rdisp_items_partial; /* the last sample stopped at RDISP_ITEMS */

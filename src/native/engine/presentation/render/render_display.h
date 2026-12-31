/* Render display: the camera and the moving objects are drawn moved on between the steps, display only.
 * Render-only and midstep frames draw no new simulation, so without this they would show the same picture.
 * Inside the render step it writes the camera's view bank and swaps in private pose blocks, then undoes both.
 * Stage 2 moves the player camera; stage 3 the moving objects of the camera's zone; other cameras follow.
 * Turn on: native_gate_render_camera and native_gate_render_motion = 'extrapolate' (on in every session;
 * the play overlay sets motion to 'interpolate'). Limits: no HUD, effects or other zones; stop reason 183.
 * History: docs/native/history/render_display.md */

#ifndef X4MP_RUST_RENDER_DISPLAY /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Each step frame's slot 10 entry samples the camera's view bank and the moving objects with their motion
 * from the step before. Every drawn frame has a display offset s (in steps) from its display clock: stage 2
 * writes the camera's bank moved on by s, stage 3 swaps private pose blocks moved on by s into the view
 * caches, and the other cameras hang under what they ride. Everything goes back after X4's render; a bank X4
 * replaced meanwhile stays X4's. */

/* Entry points (callers in core/gate.c unless named; the Lua surface is
 * presentation/render/lua/render_display_lua.h).
 *   rdisp_arm(camera, mode, started)    gate.render_camera and gate.render_motion: before the start
 *   rdisp_check()                       every gate tick: activates a pending arm after the pins; failure: 183
 *   rdisp_restore()                     at the stop
 *   rdisp_sample()                      render_rng.h: slot 10's entry of every call; a step frame's sample
 *   rdisp_enter(), rdisp_leave()        render_rng.h: around X4's render
 *   rdisp_follow_enter / _leave         render_rng.h: the camera follows the presented own ship
 *   rdisp_others_enter / _leave         render_rng.h: the other cameras follow what they hang from
 *   rpace_present(mid, now)             render_midstep.h rmid_present_mark: after every present (main thread)
 *   rdisp_clock_arm, rdisp_wide_arm, rdisp_status, rdisp_row_text, rdisp_wide_status, rpace_status
 *                                       the Lua surface, and render_midstep/render_midstep_lua.h
 * Hooks and helpers other modules use: rdisp_display_offset, rdisp_owns, rdisp_override, rdisp_claimed,
 * rdisp_clear_of, rdisp_far_zone; the pose arithmetic and the view-bank readers (rdisp_vc, rdisp_table, ...).
 */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_render_camera, native_gate_render_motion   'extrapolate' (default) | 'interpolate'
 *   native_gate_render_clock                                tuning: 'gap' (the probe's value) | 'steady'
 *   native_gate_render_wide                                 tuning: stage 3 beyond the camera's zone
 *   native_gate_render_display_rows                         diagnostic: RENDER_DISPLAY_ROW per drawn frame */

/* Parts, in include order (each needs only the ones above it):
 *   presentation/render/render_display/types.h    the X4 facts, tuning and types of every part
 *   presentation/render/render_display/state.h    modes, hooks, the call, stages 2 and 3, counters, pins
 *   presentation/render/render_display/pose.h     pose arithmetic (no X4)
 *   presentation/render/render_display/bank.h     view caches, view banks and the mark of a written bank
 *   presentation/render/render_display/sample.h   the walking camera, the step's sample of the camera
 *   presentation/render/render_display/wide.h     stage 3 beyond and below the camera's zone, the items
 *   presentation/render/render_display/glide.h    a ship a record set anew glides to its place in the picture
 *   presentation/render/render_display/clock.h    the frame's display offset, the clocks and the judder
 *   presentation/render/render_display/pace.h     RENDER_PACE (the frames as shown), the clock's arming
 *   presentation/render/render_display/apply.h    slot 10's entry and the swaps of stage 3
 *   presentation/render/render_display/camera.h   the camera's view bank, rdisp_enter and rdisp_leave
 *   presentation/render/render_display/follow.h   the camera follows the presented own ship
 *   presentation/render/render_display/others.h   the other cameras follow what they hang from
 *   presentation/render/render_display/control.h  arming, checks, the stop, rows, own predict's join */

#include "presentation/render/render_display/types.h"
#include "presentation/render/render_display/state.h"
#include "presentation/render/render_display/pose.h"
#include "presentation/render/render_display/bank.h"
#include "presentation/render/render_display/sample.h"
#include "presentation/render/render_display/wide.h"
#include "presentation/render/render_display/glide.h"
#include "presentation/render/render_display/clock.h"
#include "presentation/render/render_display/pace.h"
#include "presentation/render/render_display/apply.h"
#include "presentation/render/render_display/camera.h"
#include "presentation/render/render_display/follow.h"
#include "presentation/render/render_display/others.h"
#include "presentation/render/render_display/control.h"
#else
#include "presentation/render/render_display/rust.h"
#endif

# Render display (stages 2 and 3): history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/render/render_display.h`. Newest last.
Background: reports/LOCKSTEP-RENDER-FRAMES-20261101.txt (stages 2 and 3), docs/PIPELINING.md.

## 1 Nov: what the renderer reads (9.00, read in the binary, pinned)

- The view cache of a component for bank A (`object+0xe0+A*0x80`, A = `*0x38f4ee0` on the MoveWorker): +0x00 the
  cached parent; +0x10/+0x18 the children (begin/end of a vector of component pointers; PropagateCacheFlags 0x3d46b0
  -> CopyToViewCache 0x997be0, each entry holds a reference); +0x28 the pose block: a 0x70-byte, 16-byte aligned
  allocation (0x3d4845): +0x00 the translation, +0x10/+0x20/+0x30 the rotation rows (the local axes in the parent's
  frame), +0x40 the scale. The render walk 0x3de630 composes every model-view from these blocks (mulps from the block:
  aligned) and falls back to the component's own transform only when the pointer is NULL.
- The player camera's view bank for bank A (camera = `*(g_Universe 0x3d198f8)+0x3d0`, table = `camera+0x30+A*0x2b0`):
  +0x00 the anchor (camera+0x770, referenced); entries of 0x50 bytes {key, pad, translation row, three rotation rows}
  inline at +0x10 (capacity +0x290, inline while 8; otherwise +0x10 holds the heap pointer); count +0x2a0. The refill
  0x9799f0 (slot 3, write index, made the read index by the swap) writes entry 0 for the root (key 0), then the anchor
  and each live parent (+0x70) up the tree, each the camera's pose in that component's frame (Camera::GetOffset
  0x97a300). The reader 0x979ef0 composes a pose with the entry of the asked component, or with the anchor's entry and
  then the view caches (Component::GetWorldTransform 0x3dde10) for a component that has none (the cockpit below the
  ship). The render's eye 0x9835a0 is the entry of the scene's zone, stored inverted at camera+0x890 (0x40 bytes) for
  the frame.

So the camera relative to the cockpit, and every object relative to the cockpit through the pose blocks, decide the
picture; the zone-level entries decide the eye, culling and LOD.

All of it runs on the MoveWorker inside VBI slot 10 (render_rng's wrapper) and is undone before slot 10 returns, also on
an exception. No simulation slot, pass or job runs while it is in place: in a render-only frame only slot 10 runs; in a
step frame the pathing pass is joined before the slots, the mass traffic and region passes start after them, and slot
11 comes after slot 10. Nothing is ever written back.

## Timing: the display offset s

A step's picture is built in its slot 10 and presented by the next FrameTick: the start of the first render-only frame
of the gap (t_first). A render-only frame starting at t is presented by the FrameTick after it, at about
t + max(frame interval, measured frame period). So s = (t + max(interval, estimate) - t_first) / T, T = 1/tick_hz,
clamped to 0..1 (1 = the next step's presentation). The step frame is s 0.

- extrapolate: a render-only frame draws pose(N) advanced by s along the motion N-1 -> N (no delay; the step frame
  itself is the simulation's; overshoot on a change, gone at the next step).
- interpolate: every frame, the step frame included, draws pose(N-1) advanced by s (s - 1 relative to N): never off
  the simulated path between two steps, everything one step late.

Motion: position linear, rotation along the shortest arc (R(s) = Exp(s w) R_N, w = Log(R_N R_{N-1}^T), the local
rotation vector, pilot_predict's helpers). A step of more than 1000 m or 0.5 rad (a teleport, a highway or zone
change, a respawn) is drawn as simulated (`snaps=`).

## Stage 3: objects

In each step frame (slot 10 entry, before any presentation hook writes): the zone is the first view-bank entry from the
anchor up that is of class 0x6d (IsOfClass, vtable +0x11e8: the zone the camera's render takes). Its children for bank
A (at most 4096, `capped=`), each with its runtime ID (+8), its pose block pointer and the block's first 64 bytes,
matched with the previous step by pointer and ID (same cached parent). In a frame that draws an offset, every child
that moved gets a private block: the engine's 0x70 bytes copied, the pose written (w lanes kept), and the view cache's
+0x28 pointer swapped to it by compare-and-swap; after slot 10 the engine's pointer goes back by compare-and-swap. A
block whose pointer or pose is no longer the sampled one is left alone (`stale=`); one a predictor presents itself is
left alone (`owned=`). The children of a moved object (its turrets, cockpit, docked ships) follow through their parent.

## Stage 2: camera

In each step frame: the view bank (keys, poses) and, for each chain member, its pose block pointer and pose. C = the
camera's pose in the anchor's frame (entry 1); its motion N-1 -> N (same anchor, else reset) gives C' at the frame's
offset and D = C' C^-1, a change in the camera's own frame. Every entry X becomes D M_X: the camera moves, the world
does not. When a chain member K (the own ship) is drawn displaced (stage 3, an override or a predictor's swap: its block
pointer or pose differs from the sample), the entries above it follow it: with P its parent's entry,
M_P' = D M_K S'_K (S'_K its displayed pose), and every entry from P up (and the root) becomes G M_X, G = M_P' M_P^-1.
The written entries go back after slot 10 when the bank still is what was written; in a render-only frame the eye
camera+0x890 that slot 10 recomputed from them goes back too, so outside slot 10 everything is as stage 1 leaves it.
The table is written whenever stage 2 is on (D), or stage 3 is on and a chain member is displaced (G), in the frames
that draw an offset.

Not covered (visible, not desync sources): the HUD (slot 6 does not run in a render-only frame: brackets and the
crosshair stay at the step's projection; the HUD radar's camera is render_radar; bullets, which are in no zone's
children vector, are render_shots), particles and effects that are not components, objects outside the camera's zone,
the view-block cache of a step frame filled before slot 10 (interpolate mode; `cam_cached=`), and new input (applied at
the next step: the camera shows its own motion between the two last steps, not a mouse movement made since; a
non-consuming read of X4's pending input queue is an open item).

## The hook interface for a display predictor (own_predict)

All on the MoveWorker in slot 10:
- `rdisp_display_offset()`: the offset s the world is drawn at in this slot 10 call, in steps relative to the admitted
  step (step frame 0, interpolate -1..0, otherwise 0..1); 0 outside slot 10 or without render-only frames.
- `rdisp_owns`: a predictor's `int owns(const void *component)`: 1 = it swaps that component's pose itself in this
  call; stage 3 leaves it alone. Its swap must happen in predict_present_enter, which runs after rdisp_sample and before
  rdisp_enter: the camera bank then follows its displayed pose.
- `rdisp_override(c, pose)`: from rdisp_sample until rdisp_enter, up to 4 components per call, a pose (12 floats:
  translation, x, y, z rows, in the parent's frame) to draw instead, swapped and restored with stage 3's mechanism; the
  camera bank follows.

The join with the own-ship prediction (`opred_arm_joined`): without it each drew the own ship on its own, the
prediction at offset 0 while the camera and the world were drawn at s (one step is 8 m at 240 m/s), and stage 3 counted
its swap as stale (owned=0 stale=2068; with the join owned=2162 stale=0, census 0).

## Fail closed, and arming before the gate starts

A pose block pointer that does not hold what was written when it goes back, or a nested entry, stops the gate (183,
why=). Pins (the bank reader 0x979ef0, the refill 0x9799f0, the eye 0x9835a0, the render walk 0x3de630 and
PropagateCacheFlags 0x3d46b0, by .pdata extents) are checked on the gate's first tick, not at arm: the probe arms these
keys before gate.boot, when the gate has not verified X4.exe and `image` is still NULL; reading the pins there faulted
(0xC0000005) in the first live runs (1 Nov). The arm is recorded as pending; the first tick checks the pins and
activates it. finish() stops new entries; an open call restores in its own `__finally`.

## 3 Nov: the camera follows the presented own ship

Seen live: client 2's own pilot drawn from inside or just behind its head in 7 to 12 of 24 sampled frames whenever the
prediction presents (render-only frames or not); none without prediction, none with 'swap'. The predictor swaps the own
ship's pose block, but the camera's view bank above the ship (its zone, sector, the root) is slot 3's refill from the
live, simulated chain. X4 draws a character relative to the render's reference through those entries
(BodyClass::QueueRenderObjects 0x382a70: 0x3dde10, the camera through 0x979ef0), while the cockpit goes through the
entries inside the ship: the pilot in the own seat was drawn off by the lead (client 2's slot ship has an ordinary
character in its pilot seat; X4 draws no body for client 1's player). The eye, culling and LOD come from the same
zone-level entries. So, as stage 2 does for a displaced chain member: when a ship the predictor swapped in this call is
in the camera's chain (key k, its cached parent key k+1), every entry from k+1 up and the root becomes G M_X,
G = (M_k S'_k) M_(k+1)^-1: the camera hangs under the drawn ship. Written in this slot 10 call only, after rdisp_enter
(skipped when stage 2/3 wrote the bank in this call), put back after the original when the bank still is what was
written. In a render-only frame the eye goes back too; in a step frame it stays the drawn camera's (outside slot 10 it is
as client-local as the camera itself). Counted in OWN_PREDICT `follow=`.

## 23 Nov: the other cameras follow what they hang from

Seen live (a story call on the comm monitor while the caller's ship flew; 37 FPS: 45 single-frame flashes in 20 s over
the whole monitor, the caller's face lit from two directions and the view through her canopy jumping between two
pictures; none with her ship parked). Every camera of the universe's list (+0x2c0, count +0x3c0: the player camera
+0x3d0 and the cutscene cameras of the comm monitor, the briefings and full-screen cutscenes) has a view bank refilled
in the step's slot 3 (UniverseFrameUpdate 0x9fe573 -> 0x979ce0 -> 0x9799f0 for each camera; a cutscene shot's own
update 0x10d8bc6 runs from the cutscene manager's frame update 0x10f1930, called from 0x9fe413), never inside slot 10.
Stage 3 (and an override, and the own-ship predictor) draws a moving object at another pose than the simulated one, but
only the player camera's bank followed it. A cutscene camera mounted in that object kept the simulated chain above it,
so what X4 draws through the view caches (the characters, the world outside, the lighting) and what it draws through
the camera's entries inside the object (the cockpit) disagreed by the object's display offset, which changes between
step frames (s -1 in interpolate mode) and render-only frames (s about -0.5). So every other camera follows as the
player camera does (at most 8; RENDER_DISPLAY `others=`).

## 24 Nov: the display clock options

'gap' (the default): s as above, anchored at each step's presentation (the step frame 0, the first render-only frame of
its gap about 0.5, a second one 1.0, clamped). With the step cadence following the permits (0/1/2/3/4+ render-only
frames in 11/76/12/0.3/0.2% of the gaps, 99% of them late), the drawn time then advances by 0, 0.5 or 1 step between two
presented frames: everything moving relative to the camera judders by up to half a step's motion.
'steady': one display clock for every frame, step frames included: D = (P - base) / T with P the frame's presentation,
s = D - N clamped to 0..1, the base slewed by 2% of the error towards s = 0.5 per frame (the middle: a steady 2-frame
cadence draws 0.25 and 0.75), reset when more than 2 steps off or N jumped. A model of the permit-driven cadence put the
judder rms at 0.24-0.28 steps with 'gap' and 0.17-0.21 with 'steady'; the rest comes from the step frames starting
whenever their permit arrives (presentation intervals of 8 to 17 ms), which only a step frame waiting for the frame
cadence removes (rms 0.03-0.09 in that model). So 'steady' stayed an A/B. RENDER_DISPLAY counts the judder either way.

## 26-27 Nov: the walking camera

A walking player has no camera chain: the camera is the player's own pose (pilot_walk_camera), so entry 1 stays the same
from step to step and stage 2's motion is nil. The walk itself is the anchor's motion in its room, which only slot 3's
refill puts into the entries above it; in a render-only frame the camera stood still and moved a whole step at the next
step frame (walking looked stuttery). Now, while this client's own player walks, the step's sample also takes entry 2
(the camera in the anchor's parent, the room) and its motion N-1 -> N (same anchor and key, else none: `walk_resets=`;
more than 2 m or 0.5 rad in a step is drawn as simulated: `walk_snaps=`). In a frame that draws the camera at s:
M_2' = M_2 advanced by s, and every entry from 2 up and the root becomes G M_X, G = M_2' M_2^-1; entry 1 keeps stage 2's
own D, so what X4 draws relative to the anchor (the HUD's anchor scene, the walking UI) stays on the camera and the
world moves by the walk. A displaced chain member above it (a moving ship the player walks in) follows as stage 2 does.

A landing (27 Nov, the jump): at the step at which this client's own player lands, the walk's way along the floor is
kept but not its fall: the vertical part of the step's motion is not drawn on, so the frames after the landing step do
not take the eye on down past where X4 put it (measured before: up to 6.5 cm below the standing eye for a frame at each
landing of X4's 0.5 m jump, more after a longer fall).

## 1 Dec: the chain above the first displaced member

Inside a capital ship's sphere of influence, a player's own ship appeared to stutter when turning. X4 carries a small
ship in a capital's local space there: the own ship's cached parent is the capital, which stage 3 draws displaced too.
Every follower took only the first displaced member, so the capital's entry stayed as simulated while its mesh was
drawn at its displaced pose; the camera rode the simulated capital by the capital's display offset, and the capital,
and the world with it, jumped against the view at the step rate. Now every member above k that is drawn displaced in
this call carries the chain on (M'_(i+1) = M'_i D_i), and a member drawn as simulated keeps its place relative to the
one below (`rdisp_chain_above`, `chain_carried=`).

## 3 Dec: 'smooth' and 'auto' clocks; RENDER_PACE

'smooth' (opt-in; not better than gap): one clock for every frame at the steps' measured rate, not at the tick rate;
each frame advances D by its presentation's interval over that period, then pulls D toward N + 0.5 by 4% of the
difference. 'gap' anchors s at each step, so the drawn time per picture follows the step cadence: with steps 30 to 50 ms
apart a picture half a step on shows 13 to 33 ms of real time. 'steady' runs at the tick rate with a slow slew, so a
game slower than real time holds it at the clamp. 'auto': gap while the game keeps the tick, smooth while it is behind
(the last second's mean step period over 105% of the tick; back under 102%). Measured with RENDER_PACE: in a paced solo
battle gap drew speed p10/p90 0.95/1.05, the smooth clock 0.77/1.17 (its presentations are estimates); behind real time
gap advances a whole step a picture (0.61/0.98). The step frame's presentation estimate first carried the midstep's
timer lateness (0.73/1.27); it now uses the next step's pace deadline when no render-only frame fits before it.

RENDER_PACE (measurement, every client with render-only frames): every slot 10 call's drawn time D = N + s waits in a
queue for the present that shows it (rmid_present_mark), in drawing order: a midstep frame's for a midstep present, any
other for a FrameTick's present (a frame whose present never came is dropped and counted). Per shown frame: the drawn
advance a and the real interval i, both in steps; the judder a - i and the drawn speed a / i. An interval over 250 ms or
a jump of D starts anew. Calibration for the smooth clock: per kind (a step's picture, a render-only frame, a midstep)
a moving mean (1/8) of how late its real present came against the estimate, which the smooth clock adds.

## 4 Dec: the unit of a step's motion

With the tick as the unit, a session at 15 steps a second drew the whole step's motion in the first half of each period
and stood still in the second: every extra frame after it showed the same picture (a fast PC waiting for a slow one
draws most of its frames there). Under 'even' pacing the unit is the steps' measured period while the session runs more
than 2% below the tick rate (at most 8 ticks). A render-only frame's picture is shown for the NEXT step's period, which
with the pass stride is kept per phase (render_midstep).

## 4 Dec: stage 3 beyond the camera's zone and below it ('wide')

With the frames between the steps even, what still jumped once a step was what no display layer moved: first the ships
of the sector's other zones (a fight a few kilometres off is usually in a zone of its own). The step's sample can go on
after the camera's zone: the sector's other zones within 300 km, their children within 30 km of the camera join the
items with their own zone as parent (beyond 30 km a step's motion is under a pixel: 10 m at 30 km is a third of a
milliradian). The zones in reach are kept for the step for the bullets (render_shots). Below the camera's zone: the
children of the camera's own chain members (the people of the room a player walks in, the turrets of the ship it flies),
at most 1024 a member; a component another display layer draws itself is left to it (`rdisp_claimed`: the foot layer's
figures). The limbs of a walking figure stay X4's (slot 8 runs in step frames only).

## 5-6 Dec: 'wide' off

Off unless asked (native_gate_render_wide = true) since 5 Dec: with this stage on and the frame cap at 240, a two-client
test in rooms far apart had the runtime-ID word of the two clients apart in five short bursts (two people of a room spoke
their lines in the opposite order), clean with the stage off and with the cap at 60. The cause was not this stage
(6 Dec: character_play, "What a body draws for its looks"; docs/PIPELINING.md); off until its gain is measured again.

## 6 Dec: a camera bank X4 replaced is X4's

In a hand test, player 2 pressed the external view button and the gate stopped (184, own-ship prediction: follow written
9715, restored 9714). X4 had rebuilt the player camera's bank inside that slot 10 call (the new view's chain); the
followed entries held X4's bytes at the end, and that counted as a failure. A bank X4 replaced is X4's: it stays as a
whole (no entry of the old chain put into the new one, nothing written through the old pointers, the eye neither), the
call is counted (`foreign=`) and the next one starts from the bank as it is. Nothing to fail: the banks are this
client's drawing (every client has its own camera) and X4 refills them from the world in every step. The mark
(`rdisp_mark`) holds the bank as written: the camera, the entries' place, the anchor, and every entry's bytes, keys
included; kept means the camera is still the player's or in the universe's list (so it lives) and all of that reads
the same.

## The own-ship predictor's clearance test

`rdisp_clear_of` (own_predict, a lead at travel speed): 1 when no station, build storage or L/XL ship among the camera
zone's children of the last step sample lies within its class's reach (12 km, 6 km, 2.5 km, 1.5 km: generous bounds of
the class's extent around its origin, not shapes) plus the lead; -1 when the sample is not of that zone, partial or
missing (the caller caps then). Reads only.

## 16 Dec: the step sample ring and the picture tripwire (pic-redesign)
X4MP_PICTURE_RING=1 (default off until its two-client sync pair and the frame captures pass): the step's sample is
taken once a step at one fixed point, slot 10's entry on the MoveWorker for a step frame (render_rng, before the
stage's early picture may consume the call), with no other client's slot scope and no foreign presenting scope
open. rdisp_sample never samples with the ring on; it shifts the frame's offsets by the lag behind the newest
sample's step, so a picture drawn before its step's sample (the stage's helper call) shows its present time, and
holds a backward step of the shown time (ring_held). Rows: PIC-PREP ring_*. The tripwire (X4MP_PICTURE_TRIPWIRE,
on unless '0'): PIC-PREP trip_window / trip_swapped (pathing calls of a joined pass that found the display window
open / read a chain holding one of our private blocks), trip_open_paths / trip_open_synced (display windows opened
while the pathing pass or a synced traffic / region pass ran). All 0 when sound.
With the ring on and extra frames on, the stage's picture does not run in the path wait (perf/picture/wait:
park_ring_defer): the path wait is no presentation window (its overlays would sit in the published bank the pathing
jobs read); the picture stays slot 10's until the presentation window (slice 1c).

## 27 Dec: a shake is no motion
What hits the player shakes his camera 8 or 10 times a second. Stage 2 took that for motion and drew it on along the last
step, up to 2.6 times as far as X4's own. `rdisp_shaken`: the sample leaves the shake out of the walking camera
(`rdisp_walk_rest`), and each frame gets the shake of its own moment from pilot_walk_camera (own_shake::between, see
its history). Without a shake nothing differs.

# UI frames: history

What was found, and why the code is the way it is. The module: `src/native/engine/presentation/ui/ui_frames.h`. See also docs/PIPELINING.md, "The UI between the steps". Newest last.

## 1 Dec: the map at the step rate

On 0.24, about 60 frames a second were shown with the midstep frame, but the map's camera, its drag and its zoom moved
at the step rate (about 29 Hz, uneven when steps are busy). Measured: 28.9 steps a second with the map open, about 60
frames shown, the draw cost unchanged. The map and the menus took their state once a step.

## What X4 does (9.00, read in the binary)

- The map is a U::HoloMap (vtable 0x2c2cee0), a scene AddHoloMap 0x22c270 hangs into the player's room. The world tree
  moves it in slot 3 (UniverseFrameUpdate 0x9fdef0 -> [Universe+0x228] slot 674 -> Component/Positional::Move ->
  HoloMap slot 674 0xe18f30). That Move takes its own time step from X4's real time (0x6b60e40, which FrameTick
  advances by the fixed step: nothing between two steps) against holomap +0x2c8, at most 1 s, nothing under 1e-4 s:
  the pan from the cursor (0xe1d030: the cursor 0xe1c840 against the grab point +0x350, every frame), the map keys and
  the zoom target (0xe1d810), the focus, the camera's damped approach to its targets (0xe1e230: centre +0x320 to
  +0x330, rotation +0x360 to +0x390, distance +0x3dc), the behaviour's frame (slot 12), then Positional::Move of its
  children. StartPanMap, StopPanMap and ZoomMap (the Lua's mouse and wheel events) only set the grab point and the
  targets.
- The map's camera (U::HoloMapCameraMovementController 0x2c3fba0, controller +0x90 its holomap; slot 49 0xda25a0 reads
  the centre, rotation and distance) is in the universe's camera list (+0x2c0, count +0x3c0). Its view bank is refilled
  in slot 3 (0x9fe573 -> 0x979ce0 -> 0x9799f0 into the write bank, made the read bank by the swap at 0x9fe5a4) and drawn
  by slot 10 from the read bank (camera +0x30 + R * 0x2b0, R = *0x38f4ee0 on the MoveWorker; see render_display).
- The cursor X4 reads (XIn::Mouse, input +0x64a8: x +0x248, y +0x24c) is written by X4's window procedure 0x12aea30
  on the main thread at each mouse message: it is current in every frame. Buttons and the wheel become events in slot 4
  (XIn::Base::Move 0xdcc80) that the UI takes in slot 6 (UI::CUIController::Move 0xb3bad0: the message pump 0xae9880,
  then CXAnarkController::Move, every Lua onUpdate).

The midstep frame and the render-only frames run slot 10 only (render_frames, render_midstep), so between two steps
the map's camera stood still and no menu updated.

## The fix

In an extra frame (rf_frame_open: a render-only frame or the midstep), on the MoveWorker at the entry of slot 10's
wrapper (render_rng_move, before render_rng_execute: the camera pre-pass done, no display swap in place yet), with the
thread's word on the render stream (render_rng_state, as slot 10's draws), and only while a fullscreen menu is
displayed (0x8cd710, X4's own test; the map is one) or a map camera is listed:
1. The map: for every listed camera whose controller is a HoloMapCameraMovementController with a U::HoloMap, X4's own
   slot 674 of that holomap, run to the frame's display time instead of X4's step-quantized real time. The time it was
   last brought to (+0x2c8) is set so that its step is the frame's share (base + s T less that time; base the real
   time of the step the frame follows, s the frame's display offset: rmid_s, or the render-only frames' 'gap' clock,
   T one step), and afterwards to the frame's time, so the next Move (an extra frame's or the step's own slot 3) goes
   on from there: every step still adds up to one step of the map's motion. This runs in the client's view scope
   (rid_scope: what it makes takes local runtime IDs; what it asks of the attention model is the view's, view_points).
   Then that camera's view bank is refilled by X4's 0x9799f0 into the READ bank, which this frame's slot 10 draws (the
   next step's slot 3 refills the other bank and swaps as ever). A fault in the holomap's Move turns the map part off.
2. The UI, only while a fullscreen menu is displayed: slot 6's own entry (g_VbiTable[6], CUIController+8: vtable
   0x2bc07d0 slot 1, through the gate's wrappers: pres_ui_move with the presentation scope on clients 2..N and
   own-predict's HUD scope, the UI replay's depth), with uif_extra set. The probe then answers
   gate.ui_frames_extra() == 1 and its onUpdate does the chat's presentation only, never its per-step frame (records,
   captures, census, digest, every per-tick module). Everything else in slot 6 is what a step's slot 6 runs, and its
   guards are per call, not per tick: a world-changing call in a local phase is captured into the queue the next
   step's probe frame takes (uirep_take stamps the tick it takes them in) or refused (ui_guard); UI allocations take
   the UI list (the UI move's body on the stack); evaluations are blocked (view_ui slot 6); the UI's lazy container
   queries are blocked (ui_lazy: Lua or the map's display sites on the stack); UI holds never reach the traffic network
   (ui_holds); the HUD zone and gate-transit passes are presentation.

Not run: slot 4 (the input dispatch: its flight contexts and the stock capture are the step's) and slot 3 (the
world). So a click, a key or a wheel step still reaches the UI at the next step (at most one step later than X4 would),
while what follows the cursor (the drag, the hover, a slider) and what a step only starts (the zoom's and the pan's
approach, the menus' animations on X4's wall-clock time) move in every frame. The map's icons keep the step's view
caches (BuildCache runs in slot 3 only): they sit where the world is, and the camera moves over them.

## 2 Dec: the budget

Live with the map open at 150 ms, its Lua made the UI pass 6.5 ms. In a midstep the pass is the step's own MoveWorker
time, so it runs there only when the last step's own busy time (rmid_busy_us), the midstep's slot 10 (rf_slot10_r_us),
the pass's measured cost (a moving mean) and a 1 ms margin fit one tick and the steps are not behind (the midstep's own
rule). Otherwise the midstep does the map's part only (13 us: the map's camera still moves in that frame) and counts
skips=budget. A render-only frame runs in the step's idle time: always (its planner measures it).

## Measurement

Measured in every slot 10 call (also with 'observe', the A/B's other side): the first map camera's drawn bank entry
against the last drawn one (map= frames per kind step/render/mid, moved= frames whose map picture changed), the age of
the map's picture at its draw (age_us: now less the update it shows: this step's slot 3 for a step frame and for an
extra frame without the pass, the pass's refill otherwise), the UI updates (menu_steps: step frames with a fullscreen
menu; passes: extra-frame UI passes) and, per status window, the rates per second (map_fps_x10, ui_fps_x10).

Pins (at the first frame; a mismatch leaves the module off, why=pins): 0x8cd710, the holomap's Move 0xe18f30 and its
vtable slot 674, the refill 0x9799f0.

## 25 Dec: X4's map without its lists, the three rules for our own frames

Players of 0.29.2: after the second to fourth opening of the map no menu was whole, and it stayed so until X4 was closed
('Already displaying 21 tables', 8 of the 8 logs in which the map was opened four times or more; none in 0.26.5 to 0.29.0.3).
X4 keeps two sets of ready-made menu parts, 21 tables for menus and 2 for its top bar alone, and gives a closed frame's
tables back to the set in use at that moment. The name tags (new in 0.29.1) had a frame that asked for the small set.
While the map was up it changed nothing; the map closed, the tags stayed behind as the only menu, X4 changed to the small set
in that very picture, and the map's frames, whose closing is handled one after the other behind it, gave their tables to the
small set for good. X4 has a guard against that, but it counts its frames from layer 1 on, and the tags stand on layer 0.
Two PCs of one game with the same keys: tags on, tables lost; tags off, none.

The cure in the scripts (`native_gate_chat.lua`, X4LAN_VIEW_REST; chat, tags and sync view ask it): none of our frames
asks for the small set; one comes or goes only after 4 pictures in which X4 opened, closed or drew again nothing; one of
ours at a time. A test with X4's own functions for frames and tables and random menus (48 games of 2,000 pictures, six orders of
events): 0.29.2 loses tables in all 48, each rule alone still in some to all, the three together in none. The chat's empty
frame that held the small set open on foot went with it: on foot the lines are a frame again. Beside a menu that takes
clicks the tags are drawn anew twice a second at most (until 0.29.2 up to 30 times): X4 leaves out keys and clicks while a new frame waits.
Sign: row MENU_STATE at=minute, `views=` (changes of X4's view) and `waits=` (how often one of ours waited).

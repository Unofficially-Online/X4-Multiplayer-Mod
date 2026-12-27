# Render radar: history

What was found, and why the code is the way it is. The module:
`src/native/engine/presentation/render/render_radar.h`. Newest last. The math
uses the module's own names: O the radar camera's fixed offset, S the simulated pose, D the drawn pose, M_Z the
camera's view-bank entry for the ship's zone, Y(psi) the turn about the vertical by heading psi.

## 24 Nov: the radar stuttered while the ship turned

Found in player 2's log and X4.exe 9.00: the radar turned as if it updated too rarely.

How X4 draws it. The radar is drawn every frame in slot 10 (GameClient::vfunc2 0x122bfc0 renders every camera of the
universe's list +0x2c0, count +0x3c0) by a camera of that list whose movement controller (camera +0x20) is a
U::FixedOffsetHoloMapCameraMovementController (vtable 0x2c2fb80). Its +0x90 is its U::HoloMap (vtable 0x2c2cee0),
whose +0x2c0 is a U::RadarBehavior (vtable 0x2c2eca0) and +0x2e0 the focus's runtime ID (the ship the player sits in).

The controller's transform (vfunc49 0xda1f50): Find 0xced70 for the focus; the behavior's reference (vfunc13 0xdf9f10,
the focus's zone); the focus's transform in it at the game time (0x3db8a0), its translation replaced by the map centre
(holomap +0x320, x, y, z floats). Unless the behavior's axis is not (0, -1, 0) (vfunc24 0xdfa040), only the heading is
kept: psi = atan2(-z.x, z.z) of the z row (0x1a1a398), the frame Y(psi) with rows (cos, 0, sin), (0, 1, 0),
(-sin, 0, cos) (sincos 0x1750210 of -psi). The camera is the fixed offset O (controller +0xa0: translation and x, y, z
rows) in that frame: rows O.r Y, translation O.t Y + centre.

The camera's view bank (camera +0x30 + A * 0x2b0, as render_display reads the player camera's) is refilled from it in
slot 3 only (0x9799f0 -> Camera::GetOffset 0x97a300 -> the controller). So the radar turned with the SIMULATED heading,
in steps (30 Hz, 1 to 4 frames each), about 3 steps behind the drawn ship the own-ship predictor presents (lead mean
0.4 deg, max 6 deg), while the cockpit turned with the drawn ship in every frame. Its blips already saw the gate's
swaps: the radar projection reads the view caches at render time.

## The fix

In every slot 10 call that draws a ship displaced (the predictor's swap, a stage 3 swap or an override), after
`rdisp_others_enter` (every swap in place), for each radar camera of the list whose focus is such a ship (runtime IDs
equal; any slot's: client k's own ship is the ship of the slot it presents):
- the bank entry of the ship's cached parent (its zone) M_Z must hold the model: its rotation rows within
  RRADAR_MODEL_TOL of O.r Y(psi_S) for the simulated pose S (the yaw model) or of O.r R_S (the full model, X4's other
  branch); otherwise nothing is written (model=../miss);
- with F the model's frame of S and of D, dR = F_S^T F_D and c = t_Z - O.t F_S the centre the entry was made with:
  M_Z' = (R_Z dR, (t_Z - c) dR + c), which is what X4 makes from D;
- D_c = M_Z' N_Z^-1 is the camera's own change (N_Z the entry as it is now: M_Z, or G M_Z where rdisp_others re-hung
  this camera in this call; the model is checked on its saved entries), and every entry X of the bank becomes D_c X.
The written entries go back after the original when the bank still is what was written (else counted as `foreign`,
the whole bank left as X4's own, as rdisp_others does); in a render-only frame the eye (camera +0x890) that slot 10
recomputed goes back too. Nothing else is written: not the controller, the holomap or the behavior. No simulation work
reads the bank inside slot 10 (render_display). The status row names the camera and counts the model's verdicts, its
residual, the centre against holomap +0x320 and the turn per frame, so 'observe' measures exactly what would be written.

## 3 Dec: the lagged refill (0.25.1: radar icons popped in and out and jiggled)

The refill makes the entry from the ship's transform at its own moment in slot 3, and the published block S is not
always of that moment. Live (solo, release gate, a ship at rest in a fight) 60% of the calls missed the yaw model by
0.02 rad and were left at the refill's heading while the others turned to the drawn one. Ahead in a turn (the
predictor leads by up to 9 steps at 150 ms) the radar then swung between the two headings from frame to frame, and
every icon with it.

So the model is tested against the refill's own pose of the ship, S_R: the camera's entry in the ship (the key right
below the zone in its chain: the radar's holomap hangs in the ship's cockpit) and its entry in the zone come from one
refill pass over the same transforms, M_Z = M_ship S_R, so S_R = M_ship^-1 M_Z. The entry must be O.r Y(psi(S_R)) (or
O.r R_(S_R)) and then turns to the drawn heading as any other (`lag` counts the calls whose S_R is not S, with the
largest angle between them). Without the ship's entry below the zone only S is tested. 'rotate_sim' keeps the 0.25.1
model (S only) for an A/B.

## 3 Dec: players 2..N saw the radar mirrored (0.25.2)

On a third client at 150 ms the radar showed front as back whenever the ship flew level, for good after an
accelerator. 0.25.2 read the yaw frame from the entry alone, F_R = O.r^-1 R_Z, and turned any F_R that was a turn about
the vertical. On a client k >= 2 X4's holomap is not levelled in the zone for slot k's ship (it turns with the ship;
X4 levels it for its own player, slot 1 on every PC), so X4's picture is right but its zone entry is O.r Y(psi) R_S,
no model of the ship. For a level ship that is again a turn about the vertical, and 0.25.2 turned the radar camera by
the ship's whole heading (the turn per frame equalled that slot's sector yaw in every written frame, mean 2.99 rad).
Such an entry is a miss now (`other` = the calls 0.25.2 turned, and by how much), and no call turns a camera by more
than RRADAR_TURN_MAX (`big`, nothing written): near the vertical a small turn of the ship swings psi by up to pi, so
those stay X4's own. Nothing is kept from one call to the next.

## 6 Dec: the holomap hangs in the ship

Hand tests at 30 and 35 Hz (players 1 and 2) showed written=0 in whole games. The status rows' residuals against the
ship's logged attitude, in every resting pose (pitches from -0.62 to 1.08 rad, player 1's too), gave R_Z = O.r R_S R_S.
The levelling above had been inferred from a ship at heading 0; the first fix of the day (Y(psi_S) for the first R_S,
fitted to ships flying nearly level) held only for a level player 1 and for player 2 within 2 mrad of pitch.

So the camera in the SHIP, M_ship (its entry right below the zone's), is X4's camera, by the branch that keeps the
focus's whole rotation, O.r R_S. The re-hang (rdisp_others) turned the picture's frame to the drawn ship but left the
camera at the simulated rotation: in a turn the radar lagged the drawn ship by the whole lead and went on turning after
the view had stopped. Model 'hung' (`hung` = n / of them by the whole rotation) is tested first (a wrong yaw or full
hit near heading 0 would turn it in the zone's frame): M_ship.r within RRADAR_MODEL_TOL of O.r F, with F = R of S_R or,
X4's other branch, Y(psi(S_R)); a level ship fits both and takes the one last told apart. Then, about
c = t_ship - O.t F, M_ship' = O.r F_D, and every entry becomes D_c X with D_c = M_ship' M_ship^-1: X4's camera for the
drawn pose, turned by the lead only, never by the ship's whole rotation.

## 26 Dec: a map that hangs turned in its cockpit (a respawn out of a suit)

One test game of about 380 (both players' logs) had no fit at all from the first picture in the ship a player got by /respawn out of a
suit: residual 0.922 in 1,754 pictures, X4's own camera left alone, so the radar turned in the simulation's steps. The
number is exactly what comes out, at any tilt of the camera, when the map hangs in the new cockpit with the suit's last
turn, seen from the new ship (H = R_suit R_S^T): M_ship = M_map H with M_map = O.r F, X4's camera in the map. Camera and
map are turned together, so by this reading X4's own picture is right (nobody has compared pictures yet), but the camera
in the ship is no model of the ship.

So where the entry in the ship fits nothing, entry 1 (the camera in the map, X4's camera itself) is tested the same way
and turned the same way; every entry follows it. With an unturned map both say the same and the ship's entry is taken,
as before. `map_turned` counts the pictures that fit by the map's entry (a part of `hung`),
whether or not the ship turned in them. A ship in a docking bay stays
a miss: X4's reference is the station or the sector there, the refill's pose of the ship is the one in the bay.

## Pins

At the gate's first tick (a mismatch stops the gate, 230 why=pins): render_display's pins, the transform 0xda1f50,
GetOffset 0x97a300, RadarBehavior vfunc13 0xdf9f10 and vfunc24 0xdfa040 (.pdata extents), and the vtable slots that
lead to them (controller slot 49, behavior slots 13 and 24, HoloMap slot 674 -> 0xe18f30). A nested entry stops with 230.
